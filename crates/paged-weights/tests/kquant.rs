//! Phase 21 Q5: K-quant (`Q4_K`/`Q5_K`/`Q6_K`) 256-element block sizing,
//! row spans, frame budgets and typed corruption/truncation failures.

mod common;

use common::*;
use compute::GgmlType;
use paged_weights::{
    CacheConfig, ExpertMatrixDesc, HeaderLimits, HeaderModel, PagedError, PagedWeights, RowSpan,
};
use storage_api::StorageError;

fn limits() -> HeaderLimits {
    HeaderLimits::default()
}

fn open(bytes: Vec<u8>, budget: u64, frame: u32) -> PagedWeights<'static> {
    let store = SharedStore::new(vec![bytes]);
    PagedWeights::open(
        Box::new(store),
        CacheConfig {
            budget_bytes: budget,
            max_frame_bytes: frame,
        },
        &limits(),
    )
    .unwrap()
}

fn k_rows(ty_id: u32, cols: usize, rows: usize, seed: u8) -> Vec<u8> {
    let ty = GgmlType::from_id(ty_id).unwrap();
    let rb = ty.row_bytes(cols).unwrap();
    pattern(seed, rb * rows)
}

#[test]
fn header_descriptors_and_expert_stacks_for_256_weight_blocks() {
    let kvs = llama_kvs(8, 64, 32, 1, 2, 1);
    for (ty_id, ty, block_bytes) in [
        (12u32, GgmlType::Q4_K, 144usize),
        (13, GgmlType::Q5_K, 176),
        (14, GgmlType::Q6_K, 210),
    ] {
        // 2-D matrices: one 256-element block per row and a multi-block row.
        let rows = 5usize;
        let cols = 1024usize;
        let row_bytes = cols / 256 * block_bytes;
        let data = k_rows(ty_id, cols, rows, 0x21);
        let bytes = build_shard(
            &kvs,
            &[
                tensor("kweight", &[cols as u64, rows as u64], ty_id, data.clone()),
                expert_tensor("kexps", 2, 3, 256, ty_id, 0x55),
            ],
        );
        let store = SharedStore::new(vec![bytes.clone()]);
        let header = HeaderModel::open(&mut store.clone(), &limits()).unwrap();
        let id = header.tensor_id("kweight").unwrap();
        let desc = header.desc(id);
        assert_eq!(desc.ty, ty);
        assert_eq!(desc.n_dims, 2);
        assert_eq!(desc.dims[0], cols as u64);
        assert_eq!(desc.dims[1], rows as u64);
        assert_eq!(desc.len, (rows * row_bytes) as u64);
        assert_eq!(desc.row_bytes, Some(row_bytes as u64));
        let matrix = desc.matrix.expect("2-D K descriptor");
        assert_eq!(matrix.rows, rows as u32);
        assert_eq!(matrix.cols, cols as u32);
        assert_eq!(matrix.ty, ty);
        assert_eq!(matrix.row_bytes, row_bytes as u32);
        assert_eq!(header.expert_desc(id), None);

        // 3-D expert stack: one 256-element block per row, 3 rows/expert.
        let eid = header.tensor_id("kexps").unwrap();
        let edesc = header.desc(eid);
        assert_eq!(edesc.matrix, None);
        assert_eq!(edesc.row_bytes, Some(block_bytes as u64));
        assert_eq!(edesc.len, (2 * 3 * block_bytes) as u64);
        assert_eq!(
            header.expert_desc(eid),
            Some(ExpertMatrixDesc {
                n_expert: 2,
                rows: 3,
                cols: 256,
                ty,
                row_bytes: block_bytes as u32,
                slice_bytes: (3 * block_bytes) as u64,
            })
        );

        // Provider row spans use exact row_bytes and byte-exact frame data.
        let row_bytes = matrix.row_bytes as usize;
        let frame = (4 * row_bytes) as u32;
        let budget = (8 * row_bytes) as u64;
        let mut provider = open(bytes, budget, frame);
        let pid = provider.header().tensor_id("kweight").unwrap();
        for (start, end) in [(0u32, 1u32), (1, 5), (0, 4), (4, 5)] {
            let lease = provider
                .pin_rows(
                    &[RowSpan {
                        tensor: pid,
                        start_row: start,
                        end_row: end,
                    }],
                    &(),
                )
                .unwrap();
            let m = lease.matrix(0);
            let expected = &data[start as usize * row_bytes..end as usize * row_bytes];
            assert_eq!(m.ty(), ty);
            assert_eq!(m.rows(), (end - start) as usize);
            assert_eq!(m.cols(), cols);
            assert_eq!(m.data(), expected);
        }
        let stats = provider.stats();
        assert_eq!(stats.pinned_bytes, 0);
        assert!(stats.cache_live_bytes <= budget);
        assert!(stats.max_read_bytes <= frame as u64);
        // Span larger than the frame reports a typed budget error, not a short read.
        let err = provider
            .pin_rows(
                &[RowSpan {
                    tensor: pid,
                    start_row: 0,
                    end_row: 5,
                }],
                &(),
            )
            .unwrap_err();
        assert_eq!(
            err,
            PagedError::BudgetTooSmall {
                needed: (5 * row_bytes) as u64,
                budget: frame as u64,
            }
        );
    }
}

#[test]
fn one_row_frame_for_256_block_tensor_and_invalid_rows_are_typed() {
    for (ty_id, ty, block_bytes) in [
        (12u32, GgmlType::Q4_K, 144usize),
        (13, GgmlType::Q5_K, 176),
        (14, GgmlType::Q6_K, 210),
    ] {
        let row_bytes = block_bytes;
        let bytes = build_shard(
            &llama_kvs(8, 64, 32, 1, 2, 1),
            &[tensor(
                "kweight",
                &[256, 2],
                ty_id,
                k_rows(ty_id, 256, 2, 0x33),
            )],
        );
        // max_frame exactly one 256-block row: a single row is accepted and a
        // two-row span is refused with BudgetTooSmall (no partial frame).
        let mut provider = open(bytes.clone(), (2 * row_bytes) as u64, row_bytes as u32);
        let id = provider.header().tensor_id("kweight").unwrap();
        let d = provider.header().desc(id).clone();
        assert_eq!(d.matrix.unwrap().ty, ty);
        {
            let lease = provider
                .pin_rows(
                    &[RowSpan {
                        tensor: id,
                        start_row: 1,
                        end_row: 2,
                    }],
                    &(),
                )
                .unwrap();
            assert_eq!(lease.matrix(0).data().len(), row_bytes);
        }
        let err = provider
            .pin_rows(
                &[RowSpan {
                    tensor: id,
                    start_row: 0,
                    end_row: 2,
                }],
                &(),
            )
            .unwrap_err();
        assert_eq!(
            err,
            PagedError::BudgetTooSmall {
                needed: (2 * row_bytes) as u64,
                budget: row_bytes as u64,
            }
        );
        let err = provider
            .pin_rows(
                &[RowSpan {
                    tensor: id,
                    start_row: 2,
                    end_row: 3,
                }],
                &(),
            )
            .unwrap_err();
        assert!(matches!(err, PagedError::InvalidRows { rows: 2, .. }));
        assert_eq!(provider.stats().pinned_bytes, 0);
    }
}

#[test]
fn corrupted_or_truncated_k_tensors_give_typed_errors() {
    let kvs = llama_kvs(8, 64, 32, 1, 2, 1);
    for (ty_id, ty) in [
        (12u32, GgmlType::Q4_K),
        (13, GgmlType::Q5_K),
        (14, GgmlType::Q6_K),
    ] {
        // Columns not a multiple of 256: rejected at header parse.
        let bad_shape = build_shard(
            &kvs,
            &[tensor("bad", &[128, 4], ty_id, pattern(1, 128 * 4))],
        );
        let mut store = SharedStore::new(vec![bad_shape]);
        assert_eq!(
            HeaderModel::open(&mut store, &limits()).unwrap_err(),
            PagedError::BadHeader("tensor shape")
        );

        // Valid header but tensor payload shorter than dims imply: typed
        // out-of-bounds error at open, before any frame read.
        let full = build_shard(
            &kvs,
            &[tensor(
                "trunc",
                &[256, 2],
                ty_id,
                k_rows(ty_id, 256, 2, 0x44),
            )],
        );
        let mut store = SharedStore::new(vec![full[..full.len() - 1].to_vec()]);
        assert!(matches!(
            HeaderModel::open(&mut store, &limits()).unwrap_err(),
            PagedError::OutOfBounds { shard: 0, .. }
        ));

        // A shard that shrinks after open maps a row read to Truncated, and
        // leaves no pinned frame behind.
        let bytes = build_shard(
            &kvs,
            &[tensor(
                "late",
                &[256, 2],
                ty_id,
                k_rows(ty_id, 256, 2, 0x66),
            )],
        );
        let store = SharedStore::new(vec![bytes]);
        let mut provider = PagedWeights::open(
            Box::new(store.clone()),
            CacheConfig {
                budget_bytes: 4096,
                max_frame_bytes: 4096,
            },
            &limits(),
        )
        .unwrap();
        let id = provider.header().tensor_id("late").unwrap();
        let desc = provider.header().desc(id).clone();
        let rb = GgmlType::from_id(ty_id).unwrap().row_bytes(256).unwrap();
        store.state().shards[0].truncate(desc.offset as usize + rb);
        let err = provider
            .pin_rows(
                &[RowSpan {
                    tensor: id,
                    start_row: 1,
                    end_row: 2,
                }],
                &(),
            )
            .unwrap_err();
        assert!(
            matches!(err, PagedError::Truncated { shard: 0, .. }),
            "{ty:?}: {err:?}"
        );
        assert_eq!(provider.stats().pinned_bytes, 0);
        assert_eq!(provider.stats().frames, 0);
    }
    let _ = StorageError::Unsupported;
}
