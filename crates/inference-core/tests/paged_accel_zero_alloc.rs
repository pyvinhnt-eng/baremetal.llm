//! Zero host heap allocation per decoded token for a paged model executing
//! through the exact-f32 region-prepared accelerator path.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

use backend_api::{
    AcceleratorBackend, Alignment, BackendError, BackendKind, BufferRequest, Capabilities, DType,
    ExecutionReport, FallbackPolicy, FenceId, FenceState, GraphIo, GraphOp, MatMulActivation,
    OpGraph, OpKind, PreparedRegionRequest, Submission, TensorHandle, Timeout, WeightRequest,
};
use backend_scalar::Scalar;
use inference_core::memory::BackendMemory;
use inference_core::{
    AcceleratorConfig, BackendCosts, KvType, Model, NoHook, OpTimingSample, PlacementCosts,
    PlacementMode, PlacementPhaseCosts, PlacementPolicy, Session, SessionOptions,
};
use paged_weights::{CacheConfig, HeaderLimits, PagedWeights, ShardStore};
use platform_api::InlinePool;
use storage_api::StorageError;

static ALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
static LIVE_BYTES: AtomicU64 = AtomicU64::new(0);

struct CountingAlloc;

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

// SAFETY: every method forwards to `System` with unchanged arguments and only
// updates bookkeeping atomics.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: layout is forwarded unchanged to the system allocator.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: layout is forwarded unchanged to the system allocator.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: ptr/layout come from a matching allocation in this wrapper.
        unsafe { System.dealloc(ptr, layout) };
        LIVE_BYTES.fetch_sub(layout.size() as u64, Ordering::Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: ptr/layout/new_size are forwarded unchanged to `System`.
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            LIVE_BYTES.fetch_sub(layout.size() as u64, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        }
        new_ptr
    }
}

#[derive(Clone, Copy)]
struct Slot {
    offset: u64,
    len: u64,
    generation: u32,
    live: bool,
}

struct FixedBackend {
    slots: Vec<Slot>,
    arena: Vec<u8>,
    bump: u64,
    next_fence: u32,
}

impl FixedBackend {
    fn new() -> Self {
        let mut slots = Vec::with_capacity(4096);
        slots.push(Slot {
            offset: 0,
            len: 0,
            generation: 0,
            live: false,
        });
        Self {
            slots,
            arena: vec![0u8; 8 << 20],
            bump: 0,
            next_fence: 0,
        }
    }

    fn slot(&self, handle: TensorHandle) -> Result<Slot, BackendError> {
        let slot = *self
            .slots
            .get(handle.slot as usize)
            .ok_or(BackendError::InvalidHandle)?;
        if !slot.live || slot.generation != handle.generation {
            return Err(BackendError::InvalidHandle);
        }
        Ok(slot)
    }
}

impl AcceleratorBackend for FixedBackend {
    fn capabilities(&self) -> Capabilities {
        let mut caps = Capabilities::cpu_reference("fixed-exact-f32", 8 << 20, 1 << 20);
        caps.kind = BackendKind::Accelerator;
        caps.ops = OpKind::MatMul.bit();
        caps.weight_dtypes = DType::F32.bit();
        caps.activation_dtypes = DType::F32.bit();
        caps.q8_0_f32_activation = false;
        caps.supports_device_buffers = true;
        caps.accepts_whole_graph = true;
        caps.asynchronous = false;
        caps.host_alignment = Alignment::BYTE;
        caps.max_graph_ops = 4096;
        caps
    }

    fn allocate(&mut self, request: BufferRequest) -> Result<TensorHandle, BackendError> {
        if request.len_bytes == 0 {
            return Err(BackendError::InvalidArgument("zero-length buffer"));
        }
        let end = self
            .bump
            .checked_add(request.len_bytes)
            .ok_or(BackendError::ExceedsLimit {
                requested: u64::MAX,
                limit: self.arena.len() as u64,
            })?;
        if end > self.arena.len() as u64 {
            return Err(BackendError::OutOfMemory {
                requested: request.len_bytes,
                available: self.bump,
            });
        }
        let mut reused = None;
        for (i, slot) in self.slots.iter().enumerate().skip(1) {
            if !slot.live {
                reused = Some(i);
                break;
            }
        }
        let (index, generation) = if let Some(i) = reused {
            let g = self.slots[i].generation.wrapping_add(1).max(1);
            (i, g)
        } else {
            (self.slots.len(), 1)
        };
        let slot = Slot {
            offset: self.bump,
            len: request.len_bytes,
            generation,
            live: true,
        };
        self.bump = end;
        if index == self.slots.len() {
            self.slots.push(slot);
        } else {
            self.slots[index] = slot;
        }
        Ok(TensorHandle {
            slot: index as u32,
            generation,
            len_bytes: request.len_bytes,
            alignment: request.alignment,
        })
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        let slot = *self
            .slots
            .get(handle.slot as usize)
            .ok_or(BackendError::InvalidHandle)?;
        if !slot.live || slot.generation != handle.generation {
            return Err(BackendError::InvalidHandle);
        }
        self.slots[handle.slot as usize].live = false;
        self.slots[handle.slot as usize].generation = slot.generation.wrapping_add(1).max(1);
        Ok(())
    }

    fn write(&mut self, handle: TensorHandle, offset: u64, src: &[u8]) -> Result<(), BackendError> {
        let slot = self.slot(handle)?;
        let start = usize::try_from(offset).map_err(|_| BackendError::OutOfBounds {
            offset,
            len: src.len() as u64,
            capacity: slot.len,
        })?;
        let end = start
            .checked_add(src.len())
            .filter(|&e| e as u64 <= slot.len)
            .ok_or(BackendError::OutOfBounds {
                offset,
                len: src.len() as u64,
                capacity: slot.len,
            })?;
        let dst = slot.offset as usize + start;
        self.arena[dst..dst + (end - start)].copy_from_slice(src);
        Ok(())
    }

    fn read(&self, handle: TensorHandle, offset: u64, dst: &mut [u8]) -> Result<(), BackendError> {
        let slot = self.slot(handle)?;
        let start = usize::try_from(offset).map_err(|_| BackendError::OutOfBounds {
            offset,
            len: dst.len() as u64,
            capacity: slot.len,
        })?;
        let end = start
            .checked_add(dst.len())
            .filter(|&e| e as u64 <= slot.len)
            .ok_or(BackendError::OutOfBounds {
                offset,
                len: dst.len() as u64,
                capacity: slot.len,
            })?;
        let src = slot.offset as usize + start;
        dst.copy_from_slice(&self.arena[src..src + (end - start)]);
        Ok(())
    }

    fn submit_graph(
        &mut self,
        _graph: &OpGraph<'_>,
        _io: &mut dyn GraphIo,
        _policy: FallbackPolicy,
    ) -> Result<Submission, BackendError> {
        Err(BackendError::UnsupportedCapability(
            "single-op prepared path only",
        ))
    }

    fn submit_op(
        &mut self,
        op: &GraphOp,
        _io: &mut dyn GraphIo,
        _policy: FallbackPolicy,
    ) -> Result<Submission, BackendError> {
        let GraphOp::MatMulPrepared {
            weight,
            weight_ty,
            activation,
            rows,
            cols,
            row_start,
            row_end,
            tokens,
            x,
            q8,
            out,
        } = *op
        else {
            return Err(BackendError::UnsupportedOp {
                op: op.kind(),
                op_index: 0,
            });
        };
        if weight_ty != DType::F32 || activation != MatMulActivation::F32 || q8.is_some() {
            return Err(BackendError::UnsupportedDType(weight_ty));
        }
        if tokens == 0 || rows == 0 || cols == 0 || row_start >= row_end || row_end > rows {
            return Err(BackendError::InvalidArgument("bad prepared matmul shape"));
        }
        let w = self.slot(weight)?;
        let x_slot = self.slot(x)?;
        let o = self.slot(out)?;
        let cols = cols as usize;
        let tokens = tokens as usize;
        let row_count = (row_end - row_start) as usize;
        let needed_w = u64::from(rows) * cols as u64 * 4;
        let needed_x = tokens as u64 * cols as u64 * 4;
        let needed_o = tokens as u64 * row_count as u64 * 4;
        if w.len < needed_w || x_slot.len < needed_x || o.len < needed_o {
            return Err(BackendError::InvalidArgument("buffer too small"));
        }
        let w_off = w.offset as usize;
        let x_off = x_slot.offset as usize;
        let o_off = o.offset as usize;
        for t in 0..tokens {
            for r in row_start as usize..row_end as usize {
                let mut s = 0f32;
                for c in 0..cols {
                    let wo = w_off + (r * cols + c) * 4;
                    let xo = x_off + (t * cols + c) * 4;
                    let wv = f32::from_le_bytes([
                        self.arena[wo],
                        self.arena[wo + 1],
                        self.arena[wo + 2],
                        self.arena[wo + 3],
                    ]);
                    let xv = f32::from_le_bytes([
                        self.arena[xo],
                        self.arena[xo + 1],
                        self.arena[xo + 2],
                        self.arena[xo + 3],
                    ]);
                    s += wv * xv;
                }
                let oo = o_off + (t * row_count + (r - row_start as usize)) * 4;
                let bytes = s.to_le_bytes();
                self.arena[oo..oo + 4].copy_from_slice(&bytes);
            }
        }
        self.next_fence = self.next_fence.wrapping_add(1).max(1);
        Ok(Submission {
            fence: FenceId(self.next_fence),
            report: ExecutionReport {
                dispositions: Vec::new(),
                backend_ops: 1,
                fallback_ops: 0,
                numerical_change: false,
            },
        })
    }

    fn poll(&self, _fence: FenceId) -> Result<FenceState, BackendError> {
        Ok(FenceState::Complete)
    }

    fn wait(&mut self, _fence: FenceId, _timeout: Timeout) -> Result<(), BackendError> {
        Ok(())
    }

    fn prepared_weight_bytes(&self, request: &WeightRequest) -> Result<u64, BackendError> {
        request.validate_for(&self.capabilities())?;
        Ok(request.source_len_bytes)
    }

    fn prepare_weight(
        &mut self,
        request: &WeightRequest,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        request.validate_for(&self.capabilities())?;
        if data.len() as u64 != request.source_len_bytes {
            return Err(BackendError::InvalidArgument("weight length mismatch"));
        }
        let handle = self.allocate(BufferRequest {
            dtype: request.weight_ty,
            len_bytes: request.source_len_bytes,
            alignment: Alignment::BYTE,
        })?;
        self.write(handle, 0, data)?;
        Ok(handle)
    }

    fn prepared_region_bytes(&self, request: &PreparedRegionRequest) -> Result<u64, BackendError> {
        request.validate_for(&self.capabilities())?;
        Ok(request.source_len_bytes)
    }

    fn prepare_weight_region(
        &mut self,
        request: &PreparedRegionRequest,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        request.validate_for(&self.capabilities())?;
        if data.len() as u64 != request.source_len_bytes {
            return Err(BackendError::InvalidArgument("region length mismatch"));
        }
        let handle = self.allocate(BufferRequest {
            dtype: request.weight_ty,
            len_bytes: request.source_len_bytes,
            alignment: Alignment::BYTE,
        })?;
        self.write(handle, 0, data)?;
        Ok(handle)
    }
}

struct SimpleMemory;

impl BackendMemory for SimpleMemory {
    fn admit_and_charge(&mut self, _bytes: u64) -> bool {
        true
    }
    fn release(&mut self, _bytes: u64) {}
}

#[derive(Clone)]
struct MemStore {
    bytes: std::sync::Arc<Vec<u8>>,
}

impl ShardStore for MemStore {
    fn shard_count(&self) -> u32 {
        1
    }
    fn size(&mut self, shard: u32) -> Result<u64, StorageError> {
        if shard == 0 {
            Ok(self.bytes.len() as u64)
        } else {
            Err(StorageError::BadPath)
        }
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
        let start = offset as usize;
        let end = start.saturating_add(buf.len());
        if end > self.bytes.len() {
            return Err(StorageError::Corrupt("short read"));
        }
        buf.copy_from_slice(&self.bytes[start..end]);
        Ok(())
    }
}

const VOCAB: usize = 16;
const DIM: usize = 64;
const HIDDEN: usize = 96;
const N_HEADS: usize = 2;
const N_KV_HEADS: usize = 1;
const HEAD_DIM: usize = DIM / N_HEADS;
const MAX_SEQ: usize = 64;
const KV_DIM: usize = N_KV_HEADS * HEAD_DIM;

fn gen_f32(seed: u64, n: usize) -> Vec<f32> {
    let mut x = seed;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let u = ((x >> 33) as u32) as f32 / (u32::MAX as f32 * 0.5) - 1.0;
        out.push(u * 0.25);
    }
    out
}

fn build_llama() -> Vec<u8> {
    struct Entry {
        name: String,
        dims: Vec<u64>,
        data: Vec<u8>,
    }
    let mut entries = Vec::new();
    let push = |entries: &mut Vec<Entry>, name: String, cols: usize, rows: usize, seed: u64| {
        entries.push(Entry {
            name,
            dims: vec![cols as u64, rows as u64],
            data: gen_f32(seed, rows * cols)
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        });
    };
    let push_norm = |entries: &mut Vec<Entry>, name: String, dim: usize, seed: u64| {
        entries.push(Entry {
            name,
            dims: vec![dim as u64],
            data: gen_f32(seed, dim)
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        });
    };
    push(&mut entries, "token_embd.weight".into(), DIM, VOCAB, 1);
    push_norm(&mut entries, "output_norm.weight".into(), DIM, 2);
    push(&mut entries, "output.weight".into(), DIM, VOCAB, 3);
    let mut seed = 10u64;
    push_norm(&mut entries, "blk.0.attn_norm.weight".into(), DIM, seed);
    seed += 1;
    push_norm(&mut entries, "blk.0.ffn_norm.weight".into(), DIM, seed);
    seed += 1;
    for (suffix, rows, cols) in [
        ("attn_q.weight", DIM, DIM),
        ("attn_k.weight", KV_DIM, DIM),
        ("attn_v.weight", KV_DIM, DIM),
        ("attn_output.weight", DIM, DIM),
        ("ffn_gate.weight", HIDDEN, DIM),
        ("ffn_up.weight", HIDDEN, DIM),
        ("ffn_down.weight", DIM, HIDDEN),
    ] {
        push(&mut entries, format!("blk.0.{suffix}"), cols, rows, seed);
        seed += 1;
    }
    let mut offsets = Vec::with_capacity(entries.len());
    let mut off = 0u64;
    for e in &entries {
        offsets.push(off);
        off += e.data.len() as u64;
        off = off.div_ceil(32) * 32;
    }
    let push_str = |out: &mut Vec<u8>, s: &str| {
        out.extend_from_slice(&(s.len() as u64).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    };
    let kv_str = |out: &mut Vec<u8>, k: &str, v: &str| {
        push_str(out, k);
        out.extend_from_slice(&8u32.to_le_bytes());
        push_str(out, v);
    };
    let kv_u32 = |out: &mut Vec<u8>, k: &str, v: u32| {
        push_str(out, k);
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&v.to_le_bytes());
    };
    let kv_f32 = |out: &mut Vec<u8>, k: &str, v: f32| {
        push_str(out, k);
        out.extend_from_slice(&6u32.to_le_bytes());
        out.extend_from_slice(&v.to_le_bytes());
    };
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    out.extend_from_slice(&11u64.to_le_bytes());
    let mut kv = Vec::new();
    kv_str(&mut kv, "general.architecture", "llama");
    push_str(&mut kv, "tokenizer.ggml.tokens");
    kv.extend_from_slice(&9u32.to_le_bytes());
    kv.extend_from_slice(&8u32.to_le_bytes());
    kv.extend_from_slice(&(VOCAB as u64).to_le_bytes());
    for i in 0..VOCAB {
        push_str(&mut kv, &format!("t{i}"));
    }
    kv_u32(&mut kv, "llama.embedding_length", DIM as u32);
    kv_u32(&mut kv, "llama.feed_forward_length", HIDDEN as u32);
    kv_u32(&mut kv, "llama.block_count", 1);
    kv_u32(&mut kv, "llama.attention.head_count", N_HEADS as u32);
    kv_u32(&mut kv, "llama.attention.head_count_kv", N_KV_HEADS as u32);
    kv_u32(&mut kv, "llama.context_length", MAX_SEQ as u32);
    kv_f32(&mut kv, "llama.rope.freq_base", 10_000.0);
    kv_f32(&mut kv, "llama.attention.layer_norm_rms_epsilon", 1e-5);
    kv_u32(&mut kv, "llama.rope.dimension_count", HEAD_DIM as u32);
    out.extend_from_slice(&kv);
    for (e, offset) in entries.iter().zip(offsets.iter()) {
        push_str(&mut out, &e.name);
        out.extend_from_slice(&(e.dims.len() as u32).to_le_bytes());
        for d in &e.dims {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
    }
    while !out.len().is_multiple_of(32) {
        out.push(0);
    }
    let data_start = out.len();
    for (e, offset) in entries.iter().zip(offsets.iter()) {
        let want = data_start + *offset as usize;
        if out.len() < want {
            out.resize(want, 0);
        }
        out.extend_from_slice(&e.data);
    }
    out
}

#[test]
fn paged_accelerated_decode_allocates_nothing_per_token() {
    let bytes = build_llama();
    let store = MemStore {
        bytes: std::sync::Arc::new(bytes),
    };
    let mut provider = PagedWeights::open(
        Box::new(store),
        CacheConfig {
            budget_bytes: 1024 * 1024,
            max_frame_bytes: 64 * 1024,
        },
        &HeaderLimits::default(),
    )
    .unwrap();
    let model = Model::load_paged(&mut provider).unwrap();
    let opts = SessionOptions {
        context_len: 16,
        max_bytes: u64::MAX,
        kv_type: KvType::F32,
    };
    let config = AcceleratorConfig {
        allow_f32_matmul: true,
        allow_numeric_change: true,
        fallback: FallbackPolicy::DISABLED,
        max_wait_ticks: 1000,
        ..AcceleratorConfig::default()
    };
    let mut costs = PlacementCosts::default();
    let phase = PlacementPhaseCosts {
        cpu: {
            let mut b = BackendCosts::default();
            b.timing[OpKind::MatMul.index()] = Some(OpTimingSample::new(4_000, 1));
            b
        },
        accelerator: {
            let mut b = BackendCosts::default();
            b.timing[OpKind::MatMul.index()] = Some(OpTimingSample::new(1_000, 1));
            b
        },
    };
    costs.prefill = phase;
    costs.decode = phase;
    let policy = PlacementPolicy {
        prefill: PlacementMode::HybridAutomatic,
        decode: PlacementMode::HybridAutomatic,
        costs,
        ..PlacementPolicy::default()
    };
    let mut session = Session::new(&model, opts).unwrap();
    session
        .attach_accelerator_with_policy(
            Box::new(FixedBackend::new()),
            config,
            Box::new(SimpleMemory),
            policy,
        )
        .unwrap();
    session
        .prefill_paged(&[1, 2, 3], &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    session
        .decode_paged(4, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    let calls_before = ALLOC_CALLS.load(Ordering::Relaxed);
    let live_before = LIVE_BYTES.load(Ordering::Relaxed);
    for _ in 0..8 {
        session
            .decode_paged(4, &Scalar, &InlinePool, &mut NoHook, &mut provider)
            .unwrap();
    }
    let calls_after = ALLOC_CALLS.load(Ordering::Relaxed);
    let live_after = LIVE_BYTES.load(Ordering::Relaxed);
    assert_eq!(
        calls_after,
        calls_before,
        "paged accelerated decode performed {} allocations",
        calls_after - calls_before
    );
    assert_eq!(live_after, live_before);
    assert!(session.paged_accel_retained_regions() > 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert_eq!(
        session.detach_accelerator().unwrap().outcome,
        inference_core::AcceleratorDetachOutcome::Released
    );
}
