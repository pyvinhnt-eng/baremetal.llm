mod common;

use common::*;
use compute::GgmlType;
use paged_weights::{
    CacheConfig, CancelToken, EvictionPolicy, ExpertMatrixDesc, ExpertRowSpan, HeaderLimits,
    HeaderModel, PagedError, PagedWeights, RowSpan, TensorId,
};
use std::sync::atomic::{AtomicUsize, Ordering};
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

fn espan(tensor: TensorId, expert: u32, start: u32, end: u32) -> ExpertRowSpan {
    ExpertRowSpan {
        tensor,
        expert,
        start_row: start,
        end_row: end,
    }
}

#[test]
fn expert_descriptors_validate_3d_stacks_and_reject_bad_shapes() {
    let f32_bytes = expert_gguf(4, 8, 16, 0, 11);
    let mut store = SharedStore::new(vec![f32_bytes]);
    let header = HeaderModel::open(&mut store, &limits()).unwrap();
    let id = header.tensor_id("exps").unwrap();
    let d = header.desc(id);
    assert_eq!(d.n_dims, 3);
    assert_eq!(d.matrix, None);
    assert_eq!(d.row_bytes, Some(64));
    assert_eq!(
        header.expert_desc(id),
        Some(ExpertMatrixDesc {
            n_expert: 4,
            rows: 8,
            cols: 16,
            ty: GgmlType::F32,
            row_bytes: 64,
            slice_bytes: 512,
        })
    );

    let q8_bytes = expert_gguf(3, 4, 32, 8, 12);
    let mut store = SharedStore::new(vec![q8_bytes]);
    let header = HeaderModel::open(&mut store, &limits()).unwrap();
    let id = header.tensor_id("exps").unwrap();
    let d = header.desc(id);
    assert_eq!(d.matrix, None);
    assert_eq!(d.row_bytes, Some(34));
    assert_eq!(
        header.expert_desc(id),
        Some(ExpertMatrixDesc {
            n_expert: 3,
            rows: 4,
            cols: 32,
            ty: GgmlType::Q8_0,
            row_bytes: 34,
            slice_bytes: 136,
        })
    );

    // 2-D and 1-D tensors carry no expert descriptor.
    let mixed = build_shard(
        &[],
        &[
            expert_tensor("exps", 2, 4, 16, 0, 1),
            tensor("m", &[16, 4], 0, pattern(2, 4 * 16 * 4)),
            tensor("v", &[16], 0, pattern(3, 16 * 4)),
        ],
    );
    let mut store = SharedStore::new(vec![mixed]);
    let header = HeaderModel::open(&mut store, &limits()).unwrap();
    let m = header.tensor_id("m").unwrap();
    let v = header.tensor_id("v").unwrap();
    assert!(header.expert_desc(m).is_none());
    assert!(header.desc(m).matrix.is_some());
    assert!(header.expert_desc(v).is_none());

    // Q8_0 columns not a whole number of blocks: rejected before any read.
    let bad = build_shard(
        &[],
        &[tensor("exps", &[48, 4, 2], 8, pattern(4, 34 * 4 * 2))],
    );
    let mut store = SharedStore::new(vec![bad]);
    assert!(matches!(
        HeaderModel::open(&mut store, &limits()),
        Err(PagedError::BadHeader("tensor shape"))
    ));

    // Zero expert count (zero dim) is rejected at header parse.
    let bad = build_shard(&[], &[tensor("exps", &[16, 4, 0], 0, Vec::new())]);
    let mut store = SharedStore::new(vec![bad]);
    assert!(matches!(
        HeaderModel::open(&mut store, &limits()),
        Err(PagedError::BadHeader("zero dim"))
    ));

    // Tensor payload shorter than dims imply: bounds check at open.
    let bad = build_shard(
        &[],
        &[tensor(
            "exps",
            &[16, 8, 4],
            0,
            pattern(5, 4 * 8 * 16 * 4 - 1),
        )],
    );
    let mut store = SharedStore::new(vec![bad]);
    assert!(matches!(
        HeaderModel::open(&mut store, &limits()),
        Err(PagedError::OutOfBounds { .. })
    ));

    // 4-D tensors have no expert or matrix descriptor and are rejected by
    // both span APIs with InvalidRows { rows: 0 }.
    let four_d = build_shard(
        &[],
        &[tensor(
            "q",
            &[16, 4, 2, 2],
            0,
            pattern(6, 16 * 4 * 2 * 2 * 4),
        )],
    );
    let (mut provider, store) = open(four_d, 4096, 4096);
    let q = provider.header().tensor_id("q").unwrap();
    let reads = store.read_count();
    assert_eq!(
        provider
            .pin_rows(
                &[RowSpan {
                    tensor: q,
                    start_row: 0,
                    end_row: 1
                }],
                &()
            )
            .unwrap_err(),
        PagedError::InvalidRows {
            tensor: q.0,
            start: 0,
            end: 1,
            rows: 0
        }
    );
    assert_eq!(
        provider
            .pin_expert_rows(&[espan(q, 0, 0, 1)], &())
            .unwrap_err(),
        PagedError::InvalidRows {
            tensor: q.0,
            start: 0,
            end: 1,
            rows: 0
        }
    );
    assert_eq!(store.read_count(), reads);
}

#[test]
fn expert_spans_never_alias_and_match_exact_file_bytes() {
    for (ty_id, ty, n_expert, rows, cols) in [
        (0u32, GgmlType::F32, 4u32, 8u32, 16u32),
        (8u32, GgmlType::Q8_0, 4u32, 4u32, 32u32),
    ] {
        let bytes = expert_gguf(n_expert, rows, cols, ty_id, 21);
        let row_bytes = ty.row_bytes(cols as usize).unwrap();
        let slice_bytes = rows as usize * row_bytes;
        let (mut provider, store) = open(
            bytes.clone(),
            (n_expert as usize * slice_bytes) as u64,
            slice_bytes as u32,
        );
        let open_reads = store.read_count();
        let id = provider.header().tensor_id("exps").unwrap();
        let d = provider.header().desc(id).clone();
        let exp = provider.header().expert_desc(id).unwrap();
        assert_eq!(exp.slice_bytes as usize, slice_bytes);
        let file = &bytes[d.offset as usize..(d.offset + d.len) as usize];

        // Every expert slice is exact file bytes, each stored in its own frame.
        for e in 0..n_expert {
            let span = espan(id, e, 0, rows);
            let lease = provider.pin_expert_rows(&[span], &()).unwrap();
            assert_eq!(lease.len(), 1);
            assert_eq!(lease.expert_span(0), Some(span));
            assert_eq!(lease.row_offset(0), 0);
            let w = lease.matrix(0);
            assert_eq!(w.ty(), ty);
            assert_eq!(w.rows(), rows as usize);
            assert_eq!(w.cols(), cols as usize);
            let at = e as usize * slice_bytes;
            assert_eq!(w.data(), &file[at..at + slice_bytes]);
            if e > 0 {
                assert_ne!(w.data(), &file[0..slice_bytes]);
            }
        }
        let s = provider.stats();
        assert_eq!(s.misses, u64::from(n_expert));
        assert_eq!(s.hits, 0);
        assert_eq!(s.reads, u64::from(n_expert));
        assert_eq!(s.bytes_read, n_expert as u64 * slice_bytes as u64);
        assert_eq!(s.frames, n_expert as usize);
        assert_eq!(s.pinned_bytes, 0);

        // Repeat access to expert 0 is a hit, zero I/O.
        let e0 = espan(id, 0, 0, rows);
        {
            let lease = provider.pin_expert_rows(&[e0], &()).unwrap();
            assert_eq!(lease.matrix(0).data(), &file[0..slice_bytes]);
        }
        let s = provider.stats();
        assert_eq!(s.hits, 1);
        assert_eq!(s.reads, u64::from(n_expert));
        assert_eq!(s.frames, n_expert as usize);

        // Partial row range inside expert 1 is exact and distinct from the
        // full-slice frame and from the same rows of expert 0.
        let partial = espan(id, 1, 1, rows - 1);
        let partial_len = (rows as usize - 2) * row_bytes;
        let partial_data = {
            let lease = provider.pin_expert_rows(&[partial], &()).unwrap();
            assert_eq!(lease.row_offset(0), 1);
            assert_eq!(lease.expert_span(0), Some(partial));
            let at = slice_bytes + row_bytes;
            assert_eq!(lease.matrix(0).data(), &file[at..at + partial_len]);
            lease.matrix(0).data().to_vec()
        };
        {
            let same_rows_e0 = espan(id, 0, 1, rows - 1);
            let lease0 = provider.pin_expert_rows(&[same_rows_e0], &()).unwrap();
            assert_eq!(
                lease0.matrix(0).data(),
                &file[row_bytes..row_bytes + partial_len]
            );
            assert_ne!(lease0.matrix(0).data(), partial_data.as_slice());
        }
        let s = provider.stats();
        assert_eq!(s.misses, u64::from(n_expert) + 2);
        let budget = n_expert as u64 * slice_bytes as u64;
        assert!(s.cache_live_bytes <= budget);
        assert!(s.evictions >= 1);
        assert!(s.frames <= n_expert as usize + 1);
        assert_eq!(store.read_count(), open_reads + n_expert as usize + 2);

        // Rejections: expert out of range, empty/inverted/out-of-range rows,
        // 2-D RowSpan on a 3-D tensor, missing tensor. None touch the store.
        let before_reads = store.read_count();
        let before_frames = provider.stats().frames;
        let err = provider
            .pin_expert_rows(&[espan(id, n_expert, 0, 1)], &())
            .unwrap_err();
        assert_eq!(
            err,
            PagedError::InvalidRows {
                tensor: id.0,
                start: n_expert,
                end: n_expert + 1,
                rows: n_expert
            }
        );
        assert!(matches!(
            provider
                .pin_expert_rows(&[espan(id, 0, 2, 2)], &())
                .unwrap_err(),
            PagedError::InvalidRows { rows: r, .. } if r == rows
        ));
        assert!(matches!(
            provider
                .pin_expert_rows(&[espan(id, 0, 3, 2)], &())
                .unwrap_err(),
            PagedError::InvalidRows { rows: r, .. } if r == rows
        ));
        assert!(matches!(
            provider
                .pin_expert_rows(&[espan(id, 0, 0, rows + 1)], &())
                .unwrap_err(),
            PagedError::InvalidRows { rows: r, .. } if r == rows
        ));
        assert_eq!(
            provider
                .pin_rows(
                    &[RowSpan {
                        tensor: id,
                        start_row: 0,
                        end_row: 1
                    }],
                    &()
                )
                .unwrap_err(),
            PagedError::InvalidRows {
                tensor: id.0,
                start: 0,
                end: 1,
                rows: 0
            }
        );
        assert_eq!(
            provider
                .pin_expert_rows(&[espan(TensorId(999), 0, 0, 1)], &())
                .unwrap_err(),
            PagedError::MissingTensor
        );
        assert_eq!(store.read_count(), before_reads);
        assert_eq!(provider.stats().frames, before_frames);
        assert_eq!(provider.stats().pinned_bytes, 0);
    }

    // ExpertRowSpan on a 2-D tensor is rejected with rows: 0.
    let mixed = build_shard(
        &[],
        &[
            expert_tensor("exps", 2, 4, 16, 0, 1),
            tensor("m", &[16, 4], 0, pattern(2, 4 * 16 * 4)),
        ],
    );
    let (mut provider, store) = open(mixed, 4096, 4096);
    let m = provider.header().tensor_id("m").unwrap();
    let reads = store.read_count();
    assert_eq!(
        provider
            .pin_expert_rows(&[espan(m, 0, 0, 1)], &())
            .unwrap_err(),
        PagedError::InvalidRows {
            tensor: m.0,
            start: 0,
            end: 1,
            rows: 0
        }
    );
    assert_eq!(
        provider
            .prefetch_expert_rows(&[espan(m, 0, 0, 1)], &())
            .unwrap_err(),
        PagedError::InvalidRows {
            tensor: m.0,
            start: 0,
            end: 1,
            rows: 0
        }
    );
    assert_eq!(store.read_count(), reads);
}

#[test]
fn expert_pins_eviction_policy_and_budget_refusal() {
    // F32: 4 experts, 4 rows, 16 cols -> row = 64 B, slice = 256 B.
    let bytes = expert_gguf(4, 4, 16, 0, 31);
    let row = 64u64;
    let (mut provider, store) = open(bytes.clone(), row * 2, row as u32);
    let open_reads = store.read_count();
    let id = provider.header().tensor_id("exps").unwrap();
    let d = provider.header().desc(id).clone();
    let file = &bytes[d.offset as usize..(d.offset + d.len) as usize];
    assert_eq!(provider.eviction_policy(), EvictionPolicy::Lru);

    // Two single-row expert frames fit; a third pinned span fails with Pinned,
    // rolls back all pins, evicts nothing, and leaves two unpinned frames.
    let err = provider
        .pin_expert_rows(
            &[espan(id, 0, 0, 1), espan(id, 1, 0, 1), espan(id, 2, 0, 1)],
            &(),
        )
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
    assert_eq!(s.frames, 2);
    assert_eq!(s.evictions, 0);
    assert_eq!(store.read_count() - open_reads, 2);

    // A later expert span evicts an unpinned frame; exact bytes still match.
    {
        let lease = provider
            .pin_expert_rows(&[espan(id, 3, 0, 1)], &())
            .unwrap();
        assert_eq!(lease.expert_span(0), Some(espan(id, 3, 0, 1)));
        assert_eq!(lease.matrix(0).data(), &file[3 * 256..3 * 256 + 64]);
    }
    assert_eq!(provider.stats().evictions, 1);
    assert_eq!(provider.stats().pinned_bytes, 0);

    // Pinned frames are never evicted even under later-span pressure inside
    // the same multi-span call (budget 2 rows; prefetched row 0 evicted).
    let (mut provider, _) = open(bytes.clone(), row * 2, row as u32);
    provider
        .prefetch_expert_rows(&[espan(id, 0, 0, 1)], &())
        .unwrap();
    {
        let lease = provider
            .pin_expert_rows(&[espan(id, 1, 0, 1), espan(id, 2, 0, 1)], &())
            .unwrap();
        assert_eq!(lease.len(), 2);
        assert_eq!(lease.matrix(0).data(), &file[256..320]);
        assert_eq!(lease.matrix(1).data(), &file[512..576]);
    }
    let s = provider.stats();
    assert_eq!(s.evictions, 1);
    assert_eq!(s.pinned_peak_bytes, row * 2);
    assert_eq!(s.pinned_bytes, 0);

    // EvictionPolicy: LRU evicts the oldest expert frame; MRU evicts the most
    // recently used one. MoE callers should keep the default LRU.
    let hits_reads = |policy: EvictionPolicy| -> (u64, u64, u64) {
        let (mut provider, _store) = open(bytes.clone(), row * 2, row as u32);
        provider.set_eviction_policy(policy);
        provider
            .prefetch_expert_rows(&[espan(id, 0, 0, 1)], &())
            .unwrap();
        provider
            .prefetch_expert_rows(&[espan(id, 1, 0, 1)], &())
            .unwrap();
        provider
            .prefetch_expert_rows(&[espan(id, 2, 0, 1)], &())
            .unwrap();
        {
            let lease = provider
                .pin_expert_rows(&[espan(id, 0, 0, 1)], &())
                .unwrap();
            assert_eq!(lease.matrix(0).data(), &file[0..64]);
        }
        let s = provider.stats();
        (s.hits, s.reads, s.evictions)
    };
    let (lru_hits, lru_reads, lru_evictions) = hits_reads(EvictionPolicy::Lru);
    assert_eq!(lru_reads, 4, "LRU evicted expert 0; pin must miss");
    assert_eq!(lru_hits, 0);
    assert_eq!(lru_evictions, 2);
    let (mru_hits, mru_reads, mru_evictions) = hits_reads(EvictionPolicy::Mru);
    assert_eq!(mru_reads, 3, "MRU evicted expert 1; expert 0 still cached");
    assert_eq!(mru_hits, 1);
    assert_eq!(mru_evictions, 1);

    // Budget refusal: a span larger than max_frame_bytes fails before I/O.
    let (mut provider, store) = open(bytes.clone(), row * 2, row as u32);
    let before = store.read_count();
    let err = provider
        .pin_expert_rows(&[espan(id, 0, 0, 2)], &())
        .unwrap_err();
    assert_eq!(
        err,
        PagedError::BudgetTooSmall {
            needed: row * 2,
            budget: row
        }
    );
    let err = provider
        .prefetch_expert_rows(&[espan(id, 0, 0, 2)], &())
        .unwrap_err();
    assert_eq!(
        err,
        PagedError::BudgetTooSmall {
            needed: row * 2,
            budget: row
        }
    );
    assert_eq!(store.read_count(), before);
    assert_eq!(provider.stats().frames, 0);
    assert_eq!(provider.stats().pinned_bytes, 0);

    // Prefetch never pins, hits are counted, and rows are addressable one by one.
    let (mut provider, _) = open(bytes.clone(), 4096, 256);
    provider
        .prefetch_expert_rows(
            &[espan(id, 0, 0, 4), espan(id, 1, 0, 2), espan(id, 1, 2, 4)],
            &(),
        )
        .unwrap();
    let s = provider.stats();
    assert_eq!(s.pinned_bytes, 0);
    assert_eq!(s.misses, 3);
    assert_eq!(s.reads, 3);
    assert_eq!(s.frames, 3);
    provider
        .prefetch_expert_rows(&[espan(id, 0, 0, 4)], &())
        .unwrap();
    assert_eq!(provider.stats().hits, 1);
    let lease = provider
        .pin_expert_rows(&[espan(id, 1, 0, 2), espan(id, 1, 2, 4)], &())
        .unwrap();
    assert_eq!(lease.len(), 2);
    assert_eq!(lease.matrix(0).data(), &file[256..256 + 128]);
    assert_eq!(lease.matrix(1).data(), &file[256 + 128..512]);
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
fn expert_cancel_and_io_faults_are_typed_and_roll_back_pins() {
    // F32: 4 experts, 8 rows, 16 cols -> row = 64 B, slice = 512 B.
    let bytes = expert_gguf(4, 8, 16, 0, 41);
    let row = 64u64;
    let slice = 512u64;
    let (mut provider, store) = open(bytes.clone(), 4096, 1024);
    let open_reads = store.read_count();
    let id = provider.header().tensor_id("exps").unwrap();
    let d = provider.header().desc(id).clone();
    let file = &bytes[d.offset as usize..(d.offset + d.len) as usize];

    // Always-cancelled: no store read, no frame, no pin.
    let cancel = CountdownCancel {
        calls: AtomicUsize::new(0),
        allow: 0,
    };
    assert_eq!(
        provider
            .pin_expert_rows(&[espan(id, 0, 0, 2)], &cancel)
            .unwrap_err(),
        PagedError::Cancelled
    );
    assert_eq!(
        provider
            .prefetch_expert_rows(&[espan(id, 0, 0, 2)], &cancel)
            .unwrap_err(),
        PagedError::Cancelled
    );
    assert_eq!(store.read_count(), open_reads);
    assert_eq!(provider.stats().frames, 0);
    assert_eq!(provider.stats().pinned_bytes, 0);

    // First span succeeds (4 cancellation checks), second cancels: first pin
    // is released, only one read occurred, and one unpinned frame remains.
    let cancel = CountdownCancel {
        calls: AtomicUsize::new(0),
        allow: 4,
    };
    assert_eq!(
        provider
            .pin_expert_rows(&[espan(id, 0, 0, 1), espan(id, 1, 0, 1)], &cancel)
            .unwrap_err(),
        PagedError::Cancelled
    );
    assert_eq!(store.read_count(), open_reads + 1);
    let s = provider.stats();
    assert_eq!(s.pinned_bytes, 0);
    assert_eq!(s.frames, 1);
    assert_eq!(s.cache_live_bytes, row);

    // I/O device error on an expert read: typed with absolute shard/offset,
    // no frame inserted, no pins leaked.
    let (mut provider, store2) = open(bytes.clone(), 4096, 1024);
    let bad_span = espan(id, 1, 2, 4);
    let want_offset = d.offset + slice + 2 * row;
    {
        let mut st = store2.state();
        st.fail_read_number = Some(st.reads.len() + 1);
        st.fail_error = Some(StorageError::Device("expert boom"));
    }
    let err = provider.pin_expert_rows(&[bad_span], &()).unwrap_err();
    assert_eq!(
        err,
        PagedError::Io {
            shard: 0,
            offset: want_offset,
            error: StorageError::Device("expert boom")
        }
    );
    let s = provider.stats();
    assert_eq!(s.frames, 0);
    assert_eq!(s.cache_live_bytes, 0);
    assert_eq!(s.pinned_bytes, 0);
    store2.state().fail_read_number = None;

    // Prefetch surfaces the same typed error without inserting a frame.
    {
        let mut st = store2.state();
        st.fail_read_number = Some(st.reads.len() + 1);
        st.fail_error = Some(StorageError::Corrupt("expert damage"));
    }
    let err = provider.prefetch_expert_rows(&[bad_span], &()).unwrap_err();
    assert_eq!(
        err,
        PagedError::Io {
            shard: 0,
            offset: want_offset,
            error: StorageError::Corrupt("expert damage")
        }
    );
    assert_eq!(provider.stats().frames, 0);
    store2.state().fail_read_number = None;

    // Error on the second span releases the first span's pin; cache coherent.
    {
        let mut st = store2.state();
        st.fail_read_number = Some(st.reads.len() + 2);
        st.fail_error = Some(StorageError::Device("second span"));
    }
    let err = provider
        .pin_expert_rows(&[espan(id, 0, 0, 1), espan(id, 1, 0, 1)], &())
        .unwrap_err();
    assert!(matches!(err, PagedError::Io { .. }));
    let s = provider.stats();
    assert_eq!(s.pinned_bytes, 0);
    assert_eq!(s.frames, 1);
    assert_eq!(s.cache_live_bytes, row);
    store2.state().fail_read_number = None;

    {
        let lease = provider
            .pin_expert_rows(&[espan(id, 0, 0, 1), espan(id, 1, 0, 1)], &())
            .unwrap();
        assert_eq!(lease.matrix(0).data(), &file[0..64]);
        assert_eq!(lease.matrix(1).data(), &file[512..576]);
    }
    assert_eq!(provider.stats().pinned_bytes, 0);

    // Truncated read maps to Truncated and inserts no frame.
    let (mut provider, store3) = open(bytes, 4096, 1024);
    {
        let mut st = store3.state();
        st.short_read_number = Some(st.reads.len() + 1);
    }
    let err = provider
        .pin_expert_rows(&[espan(id, 0, 0, 1)], &())
        .unwrap_err();
    assert_eq!(
        err,
        PagedError::Truncated {
            shard: 0,
            offset: d.offset,
            wanted: row,
            got: 0
        }
    );
    assert_eq!(provider.stats().frames, 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    store3.state().short_read_number = None;
}
