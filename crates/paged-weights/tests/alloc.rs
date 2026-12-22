mod common;

use common::*;
use paged_weights::{
    CacheConfig, ExpertRowSpan, HeaderLimits, PagedError, PagedWeights, RowSpan, ShardStore,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use storage_api::StorageError;

struct Counting;

static ALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
static FAIL_AT_OR_ABOVE: AtomicUsize = AtomicUsize::new(usize::MAX);
static FAIL_ARMED: AtomicBool = AtomicBool::new(false);

// SAFETY: forwards every call to `System` with unchanged arguments and only
// updates bookkeeping counters; returning null on failure is allowed.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if FAIL_ARMED.load(Ordering::SeqCst)
            && layout.size() >= FAIL_AT_OR_ABOVE.load(Ordering::SeqCst)
        {
            return std::ptr::null_mut();
        }
        // SAFETY: unchanged layout forwarded to the system allocator.
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            let n = layout.size() as u64;
            let live = LIVE.fetch_add(n, Ordering::Relaxed) + n;
            PEAK.fetch_max(live, Ordering::Relaxed);
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        }
        p
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if FAIL_ARMED.load(Ordering::SeqCst)
            && layout.size() >= FAIL_AT_OR_ABOVE.load(Ordering::SeqCst)
        {
            return std::ptr::null_mut();
        }
        // SAFETY: unchanged layout forwarded to the system allocator.
        let p = unsafe { System.alloc_zeroed(layout) };
        if !p.is_null() {
            let n = layout.size() as u64;
            let live = LIVE.fetch_add(n, Ordering::Relaxed) + n;
            PEAK.fetch_max(live, Ordering::Relaxed);
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
        // SAFETY: ptr/layout came from this allocator via `System`.
        unsafe { System.dealloc(ptr, layout) };
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if FAIL_ARMED.load(Ordering::SeqCst) && new_size >= FAIL_AT_OR_ABOVE.load(Ordering::SeqCst)
        {
            return std::ptr::null_mut();
        }
        // SAFETY: unchanged arguments forwarded to the system allocator.
        let p = unsafe { System.realloc(ptr, layout, new_size) };
        if !p.is_null() {
            LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
            let n = new_size as u64;
            let live = LIVE.fetch_add(n, Ordering::Relaxed) + n;
            PEAK.fetch_max(live, Ordering::Relaxed);
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        }
        p
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

#[test]
fn repeated_hit_path_allocates_zero_and_alloc_failure_is_fallible() {
    let bytes = small_llama();
    let store = SharedStore::new(vec![bytes]);
    let mut provider = PagedWeights::open(
        Box::new(store),
        CacheConfig {
            budget_bytes: 2048,
            max_frame_bytes: 1024,
        },
        &HeaderLimits::default(),
    )
    .unwrap();
    let m = provider.header().tensor_id("m").unwrap();

    // Warm the frame-cache bookkeeping capacity and reusable lease storage.
    provider
        .prefetch(
            RowSpan {
                tensor: m,
                start_row: 0,
                end_row: 4,
            },
            &(),
        )
        .unwrap();
    provider.invalidate().unwrap();
    let warm = RowSpan {
        tensor: m,
        start_row: 0,
        end_row: 8,
    };
    {
        let lease = provider.pin_rows(&[warm], &()).unwrap();
        assert_eq!(lease.matrix(0).rows(), 8);
    }

    // Repeated hit path: pin_rows + lease matrix access allocates nothing.
    let before = ALLOC_CALLS.load(Ordering::SeqCst);
    for _ in 0..64 {
        let lease = provider.pin_rows(&[warm], &()).unwrap();
        let w = lease.matrix(0);
        assert_eq!(w.rows(), 8);
        assert_eq!(lease.row_offset(0), 0);
    }
    let after = ALLOC_CALLS.load(Ordering::SeqCst);
    assert_eq!(after, before, "repeated hit path must not allocate");
    assert_eq!(provider.stats().hits, 64);
    assert_eq!(provider.stats().reads, 2);

    // Arm the allocator to fail frame-sized allocations: a miss must return
    // AllocFailed (never abort/panic) and leave no pin or partial frame.
    FAIL_AT_OR_ABOVE.store(100, Ordering::SeqCst);
    FAIL_ARMED.store(true, Ordering::SeqCst);
    let miss = RowSpan {
        tensor: m,
        start_row: 0,
        end_row: 4,
    };
    let err = provider.pin_rows(&[miss], &()).unwrap_err();
    FAIL_ARMED.store(false, Ordering::SeqCst);
    assert_eq!(err, PagedError::AllocFailed { needed: 144 });
    let s = provider.stats();
    assert_eq!(s.pinned_bytes, 0);
    assert_eq!(s.frames, 1);
    assert_eq!(s.cache_live_bytes, 288);

    // After disarming, the same miss succeeds and the cache stays coherent.
    {
        let lease = provider.pin_rows(&[miss], &()).unwrap();
        assert_eq!(lease.matrix(0).rows(), 4);
    }
    assert_eq!(provider.stats().frames, 2);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert!(PEAK.load(Ordering::Relaxed) > 0);
    assert!(LIVE.load(Ordering::Relaxed) > 0);

    // Expert-stack hit path: a warm cached expert slice pins and returns its
    // matrix without allocating (same lease pool and cache lookup path).
    let expert_bytes = expert_gguf(4, 4, 16, 0, 5);
    let mut expert_provider = PagedWeights::open(
        Box::new(SharedStore::new(vec![expert_bytes])),
        CacheConfig {
            budget_bytes: 4096,
            max_frame_bytes: 256,
        },
        &HeaderLimits::default(),
    )
    .unwrap();
    let exps = expert_provider.header().tensor_id("exps").unwrap();
    let esp = ExpertRowSpan {
        tensor: exps,
        expert: 0,
        start_row: 0,
        end_row: 4,
    };
    {
        let lease = expert_provider.pin_expert_rows(&[esp], &()).unwrap();
        assert_eq!(lease.expert_span(0), Some(esp));
    }
    let before_expert = ALLOC_CALLS.load(Ordering::SeqCst);
    for _ in 0..64 {
        let lease = expert_provider.pin_expert_rows(&[esp], &()).unwrap();
        let w = lease.matrix(0);
        assert_eq!(w.rows(), 4);
        assert_eq!(w.cols(), 16);
        assert_eq!(w.data().len(), 256);
        assert_eq!(lease.expert_span(0), Some(esp));
    }
    let after_expert = ALLOC_CALLS.load(Ordering::SeqCst);
    assert_eq!(
        after_expert, before_expert,
        "repeated expert hit path must not allocate"
    );
    assert_eq!(expert_provider.stats().hits, 64);
    assert_eq!(expert_provider.stats().reads, 1);
    assert_eq!(expert_provider.stats().pinned_bytes, 0);

    // Arm the allocator to fail an expert-sized miss: the error is a typed
    // AllocFailed and leaves no pin or partial frame.
    let miss = ExpertRowSpan {
        tensor: exps,
        expert: 1,
        start_row: 0,
        end_row: 4,
    };
    FAIL_AT_OR_ABOVE.store(100, Ordering::SeqCst);
    FAIL_ARMED.store(true, Ordering::SeqCst);
    let err = expert_provider.pin_expert_rows(&[miss], &()).unwrap_err();
    FAIL_ARMED.store(false, Ordering::SeqCst);
    assert_eq!(err, PagedError::AllocFailed { needed: 256 });
    assert_eq!(expert_provider.stats().pinned_bytes, 0);
    assert_eq!(expert_provider.stats().frames, 1);

    hostile_small_tensor_descriptors_are_rejected_without_allocation();
}

fn expect_rejected_without_alloc(
    provider: &mut PagedWeights<'static>,
    id: paged_weights::TensorId,
    want: PagedError,
) {
    let calls = ALLOC_CALLS.load(Ordering::SeqCst);
    let live = LIVE.load(Ordering::SeqCst);
    let err = match provider.read_small_f32(id) {
        Ok(_) => panic!("hostile small tensor must be rejected"),
        Err(e) => e,
    };
    assert_eq!(err, want);
    assert_eq!(
        ALLOC_CALLS.load(Ordering::SeqCst),
        calls,
        "rejected small tensor read must not allocate"
    );
    assert_eq!(
        LIVE.load(Ordering::SeqCst),
        live,
        "rejected small tensor read must leave live bytes unchanged"
    );
}

/// Minimal single-tensor GGUF header for hostile descriptor tests; the store
/// reports a huge file size so the header parses without materializing data.
fn hostile_header(dims: &[u64], ty_id: u32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&1u64.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&4u64.to_le_bytes());
    out.extend_from_slice(b"huge");
    out.extend_from_slice(&(dims.len() as u32).to_le_bytes());
    for d in dims {
        out.extend_from_slice(&d.to_le_bytes());
    }
    out.extend_from_slice(&ty_id.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    let data_start = out.len().div_ceil(32) * 32;
    out.resize(data_start, 0);
    out
}

struct HugeStore {
    header: Vec<u8>,
    size: u64,
    reads: Arc<AtomicUsize>,
}

impl ShardStore for HugeStore {
    fn shard_count(&self) -> u32 {
        1
    }

    fn size(&mut self, _shard: u32) -> Result<u64, StorageError> {
        Ok(self.size)
    }

    fn read_exact_at(
        &mut self,
        shard: u32,
        offset: u64,
        buf: &mut [u8],
    ) -> Result<(), StorageError> {
        if shard != 0 {
            return Err(StorageError::BadPath);
        }
        self.reads.fetch_add(1, Ordering::SeqCst);
        let end = offset
            .checked_add(buf.len() as u64)
            .ok_or(StorageError::Corrupt(paged_weights::SHORT_READ))?;
        if end > self.size {
            return Err(StorageError::Corrupt(paged_weights::SHORT_READ));
        }
        buf.fill(0);
        if offset < self.header.len() as u64 {
            let start = offset as usize;
            let n = buf.len().min(self.header.len() - start);
            buf[..n].copy_from_slice(&self.header[start..start + n]);
        }
        Ok(())
    }
}

fn hostile_small_tensor_descriptors_are_rejected_without_allocation() {
    // Real fixtures: 2-D F32 / F16 tensors above the byte cap (1024), a 1-D
    // tensor just above it, and a conv-sized 2-D F32 tensor below it.
    let conv_vals: Vec<f32> = (0..64).map(|i| i as f32 + 0.25).collect();
    let mut conv_data = Vec::new();
    for v in &conv_vals {
        conv_data.extend_from_slice(&v.to_le_bytes());
    }
    let bytes = build_shard(
        &[],
        &[
            tensor("mat32", &[2, 129], 0, pattern(1, 1032)),
            tensor("mat16", &[2, 257], 1, pattern(2, 1028)),
            tensor("over", &[257], 0, pattern(3, 1028)),
            tensor("conv", &[4, 16], 0, conv_data),
        ],
    );
    let store = SharedStore::new(vec![bytes]);
    let mut provider = PagedWeights::open(
        Box::new(store.clone()),
        CacheConfig {
            budget_bytes: 1024,
            max_frame_bytes: 1024,
        },
        &HeaderLimits::default(),
    )
    .unwrap();
    let mat32 = provider.header().tensor_id("mat32").unwrap();
    let mat16 = provider.header().tensor_id("mat16").unwrap();
    let over = provider.header().tensor_id("over").unwrap();
    let conv = provider.header().tensor_id("conv").unwrap();
    let reads_before = store.read_count();
    expect_rejected_without_alloc(
        &mut provider,
        mat32,
        PagedError::BudgetTooSmall {
            needed: 1032,
            budget: 1024,
        },
    );
    expect_rejected_without_alloc(
        &mut provider,
        mat16,
        PagedError::BudgetTooSmall {
            needed: 1028,
            budget: 1024,
        },
    );
    expect_rejected_without_alloc(
        &mut provider,
        over,
        PagedError::BudgetTooSmall {
            needed: 1028,
            budget: 1024,
        },
    );
    assert_eq!(store.read_count(), reads_before);
    assert_eq!(provider.stats().small_weight_bytes, 0);
    let got = provider.read_small_f32(conv).unwrap();
    assert_eq!(got, conv_vals);
    assert_eq!(provider.stats().small_weight_bytes, 256);

    // Synthetic huge descriptors: len near usize::MAX (F32) and a payload
    // size whose len*elem_size overflows u64 (F16) parse as valid headers
    // against a huge reported file size but are refused before allocation.
    let huge_size = u64::MAX;
    let f32_dims = [u64::MAX / 4 - 64];
    let f32_len = f32_dims[0] * 4;
    let f32_reads = Arc::new(AtomicUsize::new(0));
    {
        let store = HugeStore {
            header: hostile_header(&f32_dims, 0),
            size: huge_size,
            reads: f32_reads.clone(),
        };
        let mut provider = PagedWeights::open(
            Box::new(store),
            CacheConfig {
                budget_bytes: 1024,
                max_frame_bytes: 1024,
            },
            &HeaderLimits::default(),
        )
        .unwrap();
        let id = provider.header().tensor_id("huge").unwrap();
        let reads_at_open = f32_reads.load(Ordering::SeqCst);
        expect_rejected_without_alloc(
            &mut provider,
            id,
            PagedError::BudgetTooSmall {
                needed: f32_len,
                budget: 1024,
            },
        );
        assert_eq!(f32_reads.load(Ordering::SeqCst), reads_at_open);
    }

    let f16_dims = [u64::MAX / 2 - 64];
    let f16_reads = Arc::new(AtomicUsize::new(0));
    {
        let store = HugeStore {
            header: hostile_header(&f16_dims, 1),
            size: huge_size,
            reads: f16_reads.clone(),
        };
        let mut provider = PagedWeights::open(
            Box::new(store),
            CacheConfig {
                budget_bytes: 1024,
                max_frame_bytes: 1024,
            },
            &HeaderLimits::default(),
        )
        .unwrap();
        let id = provider.header().tensor_id("huge").unwrap();
        let reads_at_open = f16_reads.load(Ordering::SeqCst);
        expect_rejected_without_alloc(
            &mut provider,
            id,
            PagedError::AllocFailed { needed: u64::MAX },
        );
        assert_eq!(f16_reads.load(Ordering::SeqCst), reads_at_open);
    }
}
