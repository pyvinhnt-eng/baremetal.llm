mod common;

use common::*;
use compute::GgmlType;
use paged_weights::{CacheConfig, CancelToken, HeaderLimits, PagedError, PagedWeights, RowSpan};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use storage_api::StorageError;

fn limits() -> HeaderLimits {
    HeaderLimits::default()
}

fn open(bytes: Vec<u8>, budget: u64, frame: u32) -> (PagedWeights<'static>, SharedStore) {
    let store = SharedStore::new(vec![bytes]);
    let provider = PagedWeights::open(
        Box::new(store.clone()),
        CacheConfig {
            budget_bytes: budget,
            max_frame_bytes: frame,
        },
        &limits(),
    )
    .unwrap();
    (provider, store)
}

fn open_shards(
    shards: Vec<Vec<u8>>,
    budget: u64,
    frame: u32,
) -> (PagedWeights<'static>, SharedStore) {
    let store = SharedStore::new(shards);
    let provider = PagedWeights::open(
        Box::new(store.clone()),
        CacheConfig {
            budget_bytes: budget,
            max_frame_bytes: frame,
        },
        &limits(),
    )
    .unwrap();
    (provider, store)
}

fn span(id: paged_weights::TensorId, start: u32, end: u32) -> RowSpan {
    RowSpan {
        tensor: id,
        start_row: start,
        end_row: end,
    }
}

#[test]
fn row_ranges_hits_misses_and_rejections() {
    let bytes = small_llama();
    let (mut provider, store) = open(bytes.clone(), 2048, 1024);
    let m = provider.header().tensor_id("m").unwrap();
    let d = provider.header().desc(m).clone();
    let md = d.matrix.unwrap();
    assert_eq!((md.rows, md.cols, md.row_bytes), (8, 64, 36));
    let row_bytes = md.row_bytes as usize;
    let ref_bytes = &bytes[d.offset as usize..(d.offset + d.len) as usize];

    // Full tensor span: one miss, exact bytes.
    {
        let lease = provider.pin_rows(&[span(m, 0, 8)], &()).unwrap();
        assert_eq!(lease.len(), 1);
        assert_eq!(lease.row_offset(0), 0);
        assert_eq!(lease.span(0), span(m, 0, 8));
        let w = lease.matrix(0);
        assert_eq!(w.ty(), GgmlType::Q4_0);
        assert_eq!((w.rows(), w.cols()), (8, 64));
        assert_eq!(w.data(), ref_bytes);
    }
    let s = provider.stats();
    assert_eq!((s.hits, s.misses, s.reads), (0, 1, 1));
    assert_eq!(s.bytes_requested, 288);
    assert_eq!(s.bytes_read, 288);
    assert_eq!(s.max_read_bytes, 288);
    assert_eq!(s.cache_live_bytes, 288);
    assert_eq!(s.frames, 1);
    assert_eq!(s.pinned_bytes, 0);

    // Repeat hit: zero I/O and zero extra bytes read.
    {
        let lease = provider.pin_rows(&[span(m, 0, 8)], &()).unwrap();
        assert_eq!(lease.matrix(0).data(), ref_bytes);
    }
    let s = provider.stats();
    assert_eq!((s.hits, s.misses, s.reads), (1, 1, 1));
    assert_eq!(s.bytes_requested, 576);
    assert_eq!(s.bytes_read, 288);

    // Single-row and partial ranges are distinct exact frames.
    {
        let lease = provider
            .pin_rows(&[span(m, 0, 1), span(m, 4, 6)], &())
            .unwrap();
        let w0 = lease.matrix(0);
        assert_eq!(w0.rows(), 1);
        assert_eq!(w0.data(), &ref_bytes[0..row_bytes]);
        assert_eq!(lease.row_offset(1), 4);
        let w1 = lease.matrix(1);
        assert_eq!(w1.rows(), 2);
        assert_eq!(w1.data(), &ref_bytes[4 * row_bytes..6 * row_bytes]);
    }
    let s = provider.stats();
    assert_eq!(s.misses, 3);
    assert_eq!(s.bytes_requested, 576 + 36 + 72);

    // Invalid row ranges and non-2-D tensors touch neither store nor cache.
    let v = provider.header().tensor_id("v").unwrap();
    let reads_before = store.read_count();
    let err = provider.pin_rows(&[span(m, 2, 2)], &()).unwrap_err();
    assert_eq!(
        err,
        PagedError::InvalidRows {
            tensor: m.0,
            start: 2,
            end: 2,
            rows: 8
        }
    );
    let err = provider.pin_rows(&[span(m, 3, 2)], &()).unwrap_err();
    assert!(matches!(err, PagedError::InvalidRows { .. }));
    let err = provider.pin_rows(&[span(m, 0, 9)], &()).unwrap_err();
    assert!(matches!(err, PagedError::InvalidRows { .. }));
    let err = provider.pin_rows(&[span(v, 0, 1)], &()).unwrap_err();
    assert!(matches!(err, PagedError::InvalidRows { rows: 0, .. }));
    let err = provider
        .pin_rows(&[span(paged_weights::TensorId(999), 0, 1)], &())
        .unwrap_err();
    assert_eq!(err, PagedError::MissingTensor);
    assert_eq!(store.read_count(), reads_before);

    // Span larger than max_frame_bytes -> BudgetTooSmall; no partial read.
    let (mut tight, _) = open(bytes.clone(), 64, 32);
    let err = tight.pin_rows(&[span(m, 0, 1)], &()).unwrap_err();
    assert!(matches!(err, PagedError::BudgetTooSmall { .. }));
    assert_eq!(tight.stats().reads, 0);
    assert_eq!(tight.stats().pinned_bytes, 0);

    // Zero budget and budget < max_frame rejected at open.
    let store = SharedStore::new(vec![bytes.clone()]);
    let err = PagedWeights::open(
        Box::new(store),
        CacheConfig {
            budget_bytes: 0,
            max_frame_bytes: 1024,
        },
        &limits(),
    )
    .unwrap_err();
    assert!(matches!(err, PagedError::BudgetTooSmall { budget: 0, .. }));
    let store = SharedStore::new(vec![bytes]);
    let err = PagedWeights::open(
        Box::new(store),
        CacheConfig {
            budget_bytes: 128,
            max_frame_bytes: 1024,
        },
        &limits(),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        PagedError::BudgetTooSmall {
            needed: 1024,
            budget: 128
        }
    ));
}

#[test]
fn prefetch_counts_hits_and_misses_without_pinning() {
    let bytes = small_llama();
    let (mut provider, _store) = open(bytes, 4096, 4096);
    let m = provider.header().tensor_id("m").unwrap();
    provider.prefetch(span(m, 0, 2), &()).unwrap();
    let s = provider.stats();
    assert_eq!((s.hits, s.misses, s.reads), (0, 1, 1));
    assert_eq!(s.pinned_bytes, 0);
    assert_eq!(s.cache_live_bytes, 72);
    provider.prefetch(span(m, 0, 2), &()).unwrap();
    let s = provider.stats();
    assert_eq!((s.hits, s.misses, s.reads), (1, 1, 1));
    assert_eq!(s.bytes_requested, 144);
    assert_eq!(s.bytes_read, 72);
    // Prefetched frame is available to a later pin as a hit.
    {
        let lease = provider.pin_rows(&[span(m, 0, 2)], &()).unwrap();
        assert_eq!(lease.matrix(0).rows(), 2);
    }
    let s = provider.stats();
    assert_eq!(s.hits, 2);
    assert_eq!(s.reads, 1);
}

#[test]
fn pinning_eviction_protects_pinned_frames_and_rolls_back() {
    let bytes = small_llama();
    let m = {
        let (p, _) = open(bytes.clone(), 1024, 1024);
        p.header().tensor_id("m").unwrap()
    };
    let d = {
        let (p, _) = open(bytes.clone(), 1024, 1024);
        p.header().desc(m).clone()
    };
    let row = d.matrix.unwrap().row_bytes as u64;
    let ref_bytes = &bytes[d.offset as usize..(d.offset + d.len) as usize];

    // Budget = 2 single-row frames.
    let (mut provider, store) = open(bytes.clone(), row * 2, row as u32);
    // Prefetch an unpinned frame, then pin two more spans in one call. The
    // unpinned frame is evicted; the pinned span from the same call is not.
    provider.prefetch(span(m, 0, 1), &()).unwrap();
    assert_eq!(provider.stats().frames, 1);
    {
        let lease = provider
            .pin_rows(&[span(m, 1, 2), span(m, 2, 3)], &())
            .unwrap();
        assert_eq!(lease.len(), 2);
        assert_eq!(lease.matrix(0).data(), &ref_bytes[36..72]);
        assert_eq!(lease.matrix(1).data(), &ref_bytes[72..108]);
    }
    // Drop releases pins; bytes stay cached and unpinned.
    let s = provider.stats();
    assert_eq!(s.pinned_bytes, 0);
    assert_eq!(s.pinned_peak_bytes, 72);
    assert_eq!(s.cache_live_bytes, 72);
    assert_eq!(s.evictions, 1);
    assert_eq!(s.frames, 2);
    // A new frame now evicts an unpinned LRU frame.
    provider.prefetch(span(m, 3, 4), &()).unwrap();
    let s = provider.stats();
    assert_eq!(s.evictions, 2);
    assert_eq!(s.cache_live_bytes, 72);
    assert_eq!(s.frames, 2);
    assert!(s.pinned_bytes == 0);

    // All-pinned pressure: 3 spans with budget = 2 frames fails with Pinned,
    // keeps the 2 already-fetched frames (unpinned after rollback), evicts
    // nothing, and leaks no pins.
    let (mut provider, store2) = open(bytes.clone(), row * 2, row as u32);
    let reads_before = store2.read_count();
    let err = provider
        .pin_rows(&[span(m, 0, 1), span(m, 1, 2), span(m, 2, 3)], &())
        .unwrap_err();
    assert_eq!(
        err,
        PagedError::Pinned {
            needed: row * 3,
            pinned: row * 2,
            budget: row * 2
        }
    );
    let s = provider.stats();
    assert_eq!(s.pinned_bytes, 0);
    assert_eq!(s.evictions, 0);
    assert_eq!(s.frames, 2);
    assert_eq!(s.cache_live_bytes, row * 2);
    assert_eq!(store2.read_count() - reads_before, 2);
    // Eviction succeeds again after rollback released the pins.
    provider.pin_rows(&[span(m, 3, 4)], &()).unwrap();
    assert_eq!(provider.stats().evictions, 1);
    assert_eq!(provider.stats().pinned_bytes, 0);

    // Multi-span lease survives eviction pressure triggered by a later span
    // in the same pin_rows call (budget 3 rows: first 2 pinned + third fits,
    // evicting the prefetched unpinned row).
    let (mut provider, _) = open(bytes.clone(), row * 3, row as u32);
    provider.prefetch(span(m, 0, 1), &()).unwrap();
    {
        let lease = provider
            .pin_rows(&[span(m, 1, 2), span(m, 2, 3), span(m, 3, 4)], &())
            .unwrap();
        for (i, row_idx) in [1usize, 2, 3].iter().enumerate() {
            let at = row_idx * 36;
            assert_eq!(lease.matrix(i).data(), &ref_bytes[at..at + 36]);
        }
    }
    assert_eq!(provider.stats().pinned_peak_bytes, row * 3);
    assert_eq!(provider.stats().evictions, 1);

    // invalidate clears unpinned frames.
    provider.invalidate().unwrap();
    assert_eq!(provider.stats().frames, 0);
    assert_eq!(provider.stats().cache_live_bytes, 0);
    let _ = store;
    let _ = ref_bytes.len();
}

#[test]
fn fragmented_tensors_sequential_and_random_access() {
    let kvs = llama_kvs(8, 64, 32, 1, 2, 1);
    let mut tensors = Vec::new();
    for i in 0..24u8 {
        tensors.push(tensor(
            &format!("f{i}"),
            &[64, 4],
            2,
            q4_0_rows(64, 4, i.wrapping_mul(7).wrapping_add(3)),
        ));
    }
    let bytes = build_shard(&kvs, &tensors);
    let row = 36u64;
    let frame = 72u32; // 2 rows
    let budget = row * 3; // 3 frames max
    let (mut provider, _store) = open(bytes.clone(), budget, frame);
    let ids: Vec<_> = (0..24)
        .map(|i| provider.header().tensor_id(&format!("f{i}")).unwrap())
        .collect();

    // Sequential pass over every tensor, all rows.
    for &id in &ids {
        let d = provider.header().desc(id).clone();
        let rd = d.matrix.unwrap();
        let rb = rd.row_bytes as usize;
        for start in (0..rd.rows).step_by(2) {
            let end = (start + 2).min(rd.rows);
            let lease = provider.pin_rows(&[span(id, start, end)], &()).unwrap();
            let w = lease.matrix(0);
            let at = d.offset as usize + start as usize * rb;
            assert_eq!(w.data(), &bytes[at..at + (end - start) as usize * rb]);
            assert_eq!(lease.row_offset(0), start);
        }
        let s = provider.stats();
        assert!(s.cache_live_bytes <= budget);
        assert!(s.frames <= 3);
    }
    let s = provider.stats();
    assert!(s.evictions > 0, "fragmented sweep should evict frames");
    assert!(s.pinned_bytes == 0);

    // Deterministic pseudo-random requests over 3 fixed tiles (all fit the
    // 3-frame budget, so repeats must hit).
    let mut x = 0x1234_5678u32;
    for _ in 0..300 {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        let idx = (x as usize) % 3;
        let id = ids[idx];
        let d = provider.header().desc(id).clone();
        let rb = d.matrix.unwrap().row_bytes as usize;
        let start = (x >> 16) % 2;
        let end = start + 2;
        let lease = provider.pin_rows(&[span(id, start, end)], &()).unwrap();
        let w = lease.matrix(0);
        let at = d.offset as usize + start as usize * rb;
        assert_eq!(w.data(), &bytes[at..at + (end - start) as usize * rb]);
        drop(lease);
        let s = provider.stats();
        assert!(s.cache_live_bytes <= budget);
        assert!(s.frames <= 3);
    }
    assert!(provider.stats().hits > 0);
}

#[test]
fn split_shards_never_alias_in_cache() {
    let kvs0 = {
        let mut k = llama_kvs(8, 64, 32, 1, 2, 1);
        push_split(&mut k, 0, 2, 2);
        k
    };
    let kvs1 = {
        let mut k = llama_kvs(8, 64, 32, 1, 2, 1);
        push_split(&mut k, 1, 2, 2);
        k
    };
    let shards = vec![
        build_shard(&kvs0, &[tensor("a", &[64, 8], 2, q4_0_rows(64, 8, 21))]),
        build_shard(&kvs1, &[tensor("c", &[64, 8], 2, q4_0_rows(64, 8, 22))]),
    ];
    let (mut provider, _store) = open_shards(shards.clone(), 2 * 288, 288);
    let a = provider.header().tensor_id("a").unwrap();
    let c = provider.header().tensor_id("c").unwrap();
    let da = provider.header().desc(a).clone();
    let dc = provider.header().desc(c).clone();
    assert_eq!(da.offset, dc.offset);
    // Budget 2 frames: both shards cached simultaneously with distinct bytes.
    {
        let lease = provider
            .pin_rows(&[span(a, 0, 8), span(c, 0, 8)], &())
            .unwrap();
        assert_eq!(
            lease.matrix(0).data(),
            &shards[0][da.offset as usize..(da.offset + da.len) as usize]
        );
        assert_eq!(
            lease.matrix(1).data(),
            &shards[1][dc.offset as usize..(dc.offset + dc.len) as usize]
        );
        assert_ne!(lease.matrix(0).data(), lease.matrix(1).data());
    }
    assert_eq!(provider.stats().frames, 2);
    assert_eq!(provider.stats().misses, 2);
    assert_eq!(provider.stats().hits, 0);
    assert_eq!(provider.stats().reads, 2);
}

struct CountdownCancel {
    calls: AtomicUsize,
    allow: usize,
}

impl CancelToken for CountdownCancel {
    fn is_cancelled(&self) -> bool {
        let n = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
        n > self.allow
    }
}

#[test]
fn cancel_before_read_between_spans_and_mid_lease_releases_pins() {
    let bytes = small_llama();
    let m = {
        let (p, _) = open(bytes.clone(), 1024, 1024);
        p.header().tensor_id("m").unwrap()
    };
    // Always-cancelled token: no store read, no frame, no pin.
    let (mut provider, store) = open(bytes.clone(), 2048, 1024);
    let before = store.read_count();
    let cancel = CountdownCancel {
        calls: AtomicUsize::new(0),
        allow: 0,
    };
    assert_eq!(
        provider.pin_rows(&[span(m, 0, 1)], &cancel).unwrap_err(),
        PagedError::Cancelled
    );
    assert_eq!(store.read_count(), before);
    assert_eq!(provider.stats().frames, 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert_eq!(
        provider.prefetch(span(m, 0, 1), &cancel).unwrap_err(),
        PagedError::Cancelled
    );
    assert_eq!(store.read_count(), before);

    // Span 0 completes (4 cancel checks), span 1 sees the 5th -> Cancelled;
    // span 0's pin is released and only one store read occurred.
    let cancel = CountdownCancel {
        calls: AtomicUsize::new(0),
        allow: 4,
    };
    assert_eq!(
        provider
            .pin_rows(&[span(m, 0, 1), span(m, 1, 2)], &cancel)
            .unwrap_err(),
        PagedError::Cancelled
    );
    assert_eq!(store.read_count() - before, 1);
    let s = provider.stats();
    assert_eq!(s.pinned_bytes, 0);
    assert_eq!(s.frames, 1);
    assert_eq!(s.cache_live_bytes, 36);

    // Token flips when the store read happens: the fetched frame is not
    // inserted and the fetched-but-cancelled bytes are never visible.
    let (mut provider, store) = open(bytes, 2048, 1024);
    struct StoreReadCancel {
        state: Arc<std::sync::Mutex<TestStoreState>>,
        at: usize,
    }
    impl CancelToken for StoreReadCancel {
        fn is_cancelled(&self) -> bool {
            self.state.lock().unwrap().reads.len() >= self.at
        }
    }
    let token = StoreReadCancel {
        state: store.state.clone(),
        at: store.read_count() + 1,
    };
    let err = provider.pin_rows(&[span(m, 0, 1)], &token).unwrap_err();
    assert_eq!(err, PagedError::Cancelled);
    let s = provider.stats();
    assert_eq!(s.frames, 0);
    assert_eq!(s.pinned_bytes, 0);
    assert_eq!(s.cache_live_bytes, 0);
    assert_eq!(store.read_count(), token.at);
}

#[test]
fn io_failures_are_typed_coherent_and_roll_back_pins() {
    let bytes = small_llama();
    let (mut provider, store) = open(bytes.clone(), 2048, 1024);
    let m = provider.header().tensor_id("m").unwrap();
    let d = provider.header().desc(m).clone();
    let row_off = d.offset;
    let rb = 36u64;

    // Successful cached frame first.
    provider.prefetch(span(m, 0, 1), &()).unwrap();
    assert_eq!(provider.stats().frames, 1);

    // Device error on the next read: typed Io with shard/offset, no frame.
    {
        let mut st = store.state();
        st.fail_read_number = Some(st.reads.len() + 1);
        st.fail_error = Some(StorageError::Device("boom"));
    }
    let err = provider.pin_rows(&[span(m, 1, 2)], &()).unwrap_err();
    assert_eq!(
        err,
        PagedError::Io {
            shard: 0,
            offset: row_off + rb,
            error: StorageError::Device("boom")
        }
    );
    let s = provider.stats();
    assert_eq!(s.frames, 1);
    assert_eq!(s.cache_live_bytes, rb);
    assert_eq!(s.pinned_bytes, 0);
    store.state().fail_read_number = None;

    // Corrupt error surfaces as Io with Corrupt unchanged.
    {
        let mut st = store.state();
        st.fail_read_number = Some(st.reads.len() + 1);
        st.fail_error = Some(StorageError::Corrupt("media damage"));
    }
    let err = provider.pin_rows(&[span(m, 1, 2)], &()).unwrap_err();
    assert_eq!(
        err,
        PagedError::Io {
            shard: 0,
            offset: row_off + rb,
            error: StorageError::Corrupt("media damage")
        }
    );
    assert_eq!(provider.stats().frames, 1);
    store.state().fail_read_number = None;

    // Short read maps to Truncated.
    {
        let mut st = store.state();
        st.short_read_number = Some(st.reads.len() + 1);
    }
    let err = provider.pin_rows(&[span(m, 1, 2)], &()).unwrap_err();
    assert_eq!(
        err,
        PagedError::Truncated {
            shard: 0,
            offset: row_off + rb,
            wanted: rb,
            got: 0
        }
    );
    store.state().short_read_number = None;
    assert_eq!(provider.stats().frames, 1);

    // Error in a later span rolls back pins acquired for the earlier span.
    {
        let mut st = store.state();
        st.fail_read_number = Some(st.reads.len() + 2); // second read fails
        st.fail_error = Some(StorageError::Device("late"));
    }
    let err = provider
        .pin_rows(&[span(m, 2, 3), span(m, 3, 4)], &())
        .unwrap_err();
    assert!(matches!(err, PagedError::Io { .. }));
    let s = provider.stats();
    assert_eq!(s.pinned_bytes, 0);
    assert_eq!(s.frames, 2); // first span inserted unpinned, failed one absent
    store.state().fail_read_number = None;

    // Cache remains coherent: the previously failed spans now succeed.
    {
        let lease = provider
            .pin_rows(&[span(m, 2, 3), span(m, 3, 4)], &())
            .unwrap();
        assert_eq!(
            lease.matrix(0).data(),
            &bytes[d.offset as usize + 2 * 36..d.offset as usize + 3 * 36]
        );
        assert_eq!(
            lease.matrix(1).data(),
            &bytes[d.offset as usize + 3 * 36..d.offset as usize + 4 * 36]
        );
    }
    assert_eq!(provider.stats().pinned_bytes, 0);

    // File shrinks after open: last row read returns Truncated.
    let (mut provider, store) = open(bytes, 2048, 1024);
    let m = provider.header().tensor_id("m").unwrap();
    let d = provider.header().desc(m).clone();
    store.state().shards[0].truncate(d.offset as usize + 7 * 36);
    let err = provider.pin_rows(&[span(m, 7, 8)], &()).unwrap_err();
    assert!(matches!(err, PagedError::Truncated { shard: 0, .. }));
    assert_eq!(provider.stats().frames, 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
}

#[test]
fn small_tensors_read_as_f32_and_reported_separately() {
    let bytes = small_llama();
    let (mut provider, store) = open(bytes.clone(), 2048, 1024);
    let v = provider.header().tensor_id("v").unwrap();
    let m = provider.header().tensor_id("m").unwrap();
    let dv = provider.header().desc(v).clone();
    let before = store.read_count();
    let out = provider.read_small_f32(v).unwrap();
    assert_eq!(out.len(), 64);
    for (i, val) in out.iter().enumerate() {
        let want = f32::from_le_bytes(
            bytes[dv.offset as usize + i * 4..dv.offset as usize + i * 4 + 4]
                .try_into()
                .unwrap(),
        );
        assert_eq!(val.to_bits(), want.to_bits());
    }
    let s = provider.stats();
    assert_eq!(s.small_weight_bytes, 256);
    assert!(s.metadata_bytes > 0);
    let r = provider.resident_bytes();
    assert_eq!(r.metadata_bytes, s.metadata_bytes);
    assert_eq!(r.small_weight_bytes, 256);
    assert_eq!(r.cache_live_bytes, 0);
    assert_eq!(
        r.peak_resident_bytes,
        r.metadata_bytes + r.small_weight_bytes
    );
    assert!(store.read_count() > before);
    // Q4_0 matrix is refused by the small-tensor path.
    assert_eq!(
        provider.read_small_f32(m).unwrap_err(),
        PagedError::UnsupportedTensorType(2)
    );
    assert_eq!(provider.stats().small_weight_bytes, 256);

    // F16 small tensor decodes via f16_to_f32.
    let kvs = llama_kvs(8, 64, 32, 1, 2, 1);
    let mut f16_data = Vec::new();
    for h in [0x3C00u16, 0x4000, 0xBC00, 0x0000] {
        f16_data.extend_from_slice(&h.to_le_bytes());
    }
    let f16_bytes = build_shard(
        &kvs,
        &[
            tensor("m", &[64, 8], 2, q4_0_rows(64, 8, 1)),
            tensor("half", &[4], 1, f16_data),
        ],
    );
    let (mut provider, _) = open(f16_bytes, 2048, 1024);
    let half = provider.header().tensor_id("half").unwrap();
    let vals = provider.read_small_f32(half).unwrap();
    assert_eq!(vals, vec![1.0, 2.0, -1.0, 0.0]);
    assert_eq!(provider.stats().small_weight_bytes, 16);
}

#[test]
fn invalidate_and_reset_stats() {
    let bytes = small_llama();
    let (mut provider, _store) = open(bytes, 2048, 1024);
    let m = provider.header().tensor_id("m").unwrap();
    provider.prefetch(span(m, 0, 1), &()).unwrap();
    provider.prefetch(span(m, 1, 2), &()).unwrap();
    assert_eq!(provider.stats().frames, 2);
    provider.invalidate().unwrap();
    let s = provider.stats();
    assert_eq!(s.frames, 0);
    assert_eq!(s.cache_live_bytes, 0);
    assert_eq!(s.pinned_bytes, 0);
    assert_eq!(s.reads, 2);
    provider.reset_stats();
    let s = provider.stats();
    assert_eq!(s.reads, 0);
    assert_eq!(s.hits, 0);
    assert_eq!(s.misses, 0);
    assert_eq!(s.bytes_requested, 0);
    assert_eq!(s.bytes_read, 0);
    assert_eq!(s.evictions, 0);
    assert_eq!(s.frames, 0);
    assert_eq!(s.metadata_bytes, provider.header().metadata_bytes());
}

/// A dense decoder reads every row range once per token in the same order.
/// With a budget below the working set, LRU evicts the frame needed soonest
/// and never hits; MRU keeps early frames resident across passes. Both must
/// return the exact file bytes.
#[test]
fn mru_policy_hits_on_cyclic_scan_where_lru_never_does() {
    let bytes = small_llama();
    let hits_for = |policy: paged_weights::EvictionPolicy| {
        let (probe, _) = open(bytes.clone(), 1024, 1024);
        let m = probe.header().tensor_id("m").unwrap();
        let d = probe.header().desc(m).clone();
        let row = d.matrix.unwrap().row_bytes as u64;
        let ref_bytes = &bytes[d.offset as usize..(d.offset + d.len) as usize];
        let (mut provider, _store) = open(bytes.clone(), row * 2, row as u32);
        provider.set_eviction_policy(policy);
        assert_eq!(provider.eviction_policy(), policy);
        let r = row as usize;
        for _pass in 0..4 {
            for i in 0..4u32 {
                let lease = provider.pin_rows(&[span(m, i, i + 1)], &()).unwrap();
                let at = i as usize * r;
                assert_eq!(lease.matrix(0).data(), &ref_bytes[at..at + r]);
            }
        }
        let s = provider.stats();
        assert!(s.cache_live_bytes <= row * 2);
        assert_eq!(s.hits + s.misses, 16);
        s.hits
    };
    assert_eq!(hits_for(paged_weights::EvictionPolicy::Lru), 0);
    let mru = hits_for(paged_weights::EvictionPolicy::Mru);
    assert!(mru >= 3, "mru hits = {mru}");
}

#[test]
fn owned_pin_token_protects_frames_until_explicit_release() {
    let bytes = small_llama();
    let m = {
        let (p, _) = open(bytes.clone(), 1024, 1024);
        p.header().tensor_id("m").unwrap()
    };
    let d = {
        let (p, _) = open(bytes.clone(), 1024, 1024);
        p.header().desc(m).clone()
    };
    let row = d.matrix.unwrap().row_bytes as u64;
    let ref_bytes = &bytes[d.offset as usize..(d.offset + d.len) as usize];
    let (mut provider, _) = open(bytes.clone(), row * 2, (row * 2) as u32);

    let mut token = provider.pin_rows_owned(&[span(m, 0, 2)], &()).unwrap();
    assert_eq!(token.len(), 1);
    assert!(!token.is_empty());
    assert_eq!(token.span(0), span(m, 0, 2));
    assert_eq!(token.row_offset(0), 0);
    assert_eq!(token.expert_span(0), None);
    assert_eq!(provider.stats().pinned_bytes, row * 2);
    let matrix = provider.token_matrix(&token, 0).unwrap();
    assert_eq!(matrix.rows(), 2);
    assert_eq!(matrix.data(), &ref_bytes[..(row * 2) as usize]);
    assert!(provider.token_matrix(&token, 1).is_none());

    // While the owned token lives the frames are pinned: invalidation and a
    // new frame needing their budget both refuse with Pinned.
    assert_eq!(
        provider.invalidate().unwrap_err(),
        PagedError::Pinned {
            needed: 0,
            pinned: row * 2,
            budget: row * 2
        }
    );
    assert_eq!(
        provider.prefetch(span(m, 2, 3), &()).unwrap_err(),
        PagedError::Pinned {
            needed: row * 3,
            pinned: row * 2,
            budget: row * 2
        }
    );
    assert_eq!(provider.stats().pinned_bytes, row * 2);
    assert_eq!(provider.stats().frames, 1);

    // Explicit release unpins the frames and returns the token buffer to the
    // provider's deadline-free reusable pool (a second token reuses it).
    provider.release_owned_pins(&mut token);
    assert!(token.is_empty());
    assert_eq!(provider.stats().pinned_bytes, 0);
    provider.release_owned_pins(&mut token); // idempotent
    assert_eq!(provider.stats().pinned_bytes, 0);
    provider.invalidate().unwrap();
    assert_eq!(provider.stats().frames, 0);

    let token2 = provider.pin_rows_owned(&[span(m, 1, 2)], &()).unwrap();
    assert_eq!(token2.len(), 1);
    assert_eq!(provider.stats().pinned_bytes, row);
    let matrix = provider.token_matrix(&token2, 0).unwrap();
    assert_eq!(matrix.data(), &ref_bytes[36..72]);
}
