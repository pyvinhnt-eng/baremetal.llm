//! Allocation-failure injection for the split GGUF paths: parse_shards,
//! validate_split_headers and load_split_file must return typed allocation
//! errors instead of aborting when `try_reserve` fails. Own test binary
//! (global allocator).
mod support;

use model_format::{Gguf, GgufError, Limits};
use model_store::{
    load_split_file, validate_split_headers, InspectLimits, MemoryBudget, ModelError,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use support::{split_gguf_bytes, synthetic_model, MemFileStore};

thread_local! {
    static ALLOCS_BEFORE_FAILURE: Cell<Option<usize>> = const { Cell::new(None) };
}

fn reject_allocation() -> bool {
    ALLOCS_BEFORE_FAILURE
        .try_with(|remaining| match remaining.take() {
            Some(0) => true,
            Some(n) => {
                remaining.set(Some(n - 1));
                false
            }
            None => false,
        })
        .unwrap_or(false)
}

struct FailingAlloc;

// SAFETY: forwards unchanged to the system allocator, except it may return
// null when the test thread has armed a failure point (an allowed
// `GlobalAlloc` outcome).
unsafe impl GlobalAlloc for FailingAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if reject_allocation() {
            return std::ptr::null_mut();
        }
        // SAFETY: same layout contract as the caller's.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: `p`/`l` came from `alloc` above.
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if reject_allocation() {
            return std::ptr::null_mut();
        }
        // SAFETY: same layout contract as the caller's.
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if reject_allocation() {
            return std::ptr::null_mut();
        }
        // SAFETY: forwarded unchanged.
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static ALLOC: FailingAlloc = FailingAlloc;

fn shard_paths(base: &str, count: usize) -> Vec<String> {
    (1..=count)
        .map(|i| format!("models/{base}-{i:05}-of-{count:05}.gguf"))
        .collect()
}

#[test]
fn split_paths_return_alloc_errors_instead_of_aborting() {
    let full = synthetic_model();
    let shards = split_gguf_bytes(&full, 3);
    let paths = shard_paths("alloc", 3);
    let mut store = MemFileStore::new();
    for (path, bytes) in paths.iter().zip(&shards) {
        store.insert(path, bytes.clone());
    }
    let refs: Vec<&[u8]> = shards.iter().map(|s| s.as_slice()).collect();
    let limits = Limits::default();

    // Gguf::parse_shards.
    let mut points = 0usize;
    loop {
        ALLOCS_BEFORE_FAILURE.set(Some(points));
        let result = Gguf::parse_shards(&refs, &limits);
        let leftover = ALLOCS_BEFORE_FAILURE.take();
        match result {
            Ok(g) => {
                assert!(
                    leftover.is_some(),
                    "parse_shards succeeded without reaching point"
                );
                assert_eq!(
                    g.tensors().len(),
                    Gguf::parse(&full, &limits).unwrap().tensors().len()
                );
                break;
            }
            Err(error) => {
                assert_eq!(error, GgufError::AllocFailed, "parse_shards point {points}");
                assert_eq!(leftover, None, "fault point {points} not reached");
                points += 1;
                assert!(points < 2048, "parse_shards sweep did not terminate");
            }
        }
    }
    assert!(
        points >= 4,
        "expected several parse_shards allocation points, got {points}"
    );

    // validate_split_headers (bounded header reads and name tables).
    let mut points = 0usize;
    loop {
        ALLOCS_BEFORE_FAILURE.set(Some(points));
        let result = validate_split_headers(&mut store, &paths, &InspectLimits::default());
        let leftover = ALLOCS_BEFORE_FAILURE.take();
        match result {
            Ok(summary) => {
                assert!(leftover.is_some(), "validate_split_headers succeeded early");
                assert_eq!(summary.shard_count, 3);
                break;
            }
            Err(error) => {
                assert!(
                    matches!(error, ModelError::AllocFailed { .. }),
                    "validate_split_headers point {points}: {error:?}"
                );
                assert_eq!(leftover, None, "fault point {points} not reached");
                points += 1;
                assert!(points < 2048, "validate sweep did not terminate");
            }
        }
    }
    assert!(
        points >= 4,
        "expected validate header allocation points, got {points}"
    );

    // Full split load (loaded buffers, LoadedShards::parse_gguf and parse_shards).
    let mut points = 0usize;
    loop {
        ALLOCS_BEFORE_FAILURE.set(Some(points));
        let result = load_split_file(
            &mut store,
            &paths,
            MemoryBudget::new(shards.iter().map(|s| s.len() as u64 + 64).sum(), 0),
        );
        let leftover = ALLOCS_BEFORE_FAILURE.take();
        match result {
            Ok(loaded) => {
                assert!(leftover.is_some(), "load_split_file succeeded early");
                assert_eq!(loaded.len(), 3);
                break;
            }
            Err(error) => {
                assert!(
                    matches!(error, ModelError::AllocFailed { .. }),
                    "load_split_file point {points}: {error:?}"
                );
                assert_eq!(leftover, None, "fault point {points} not reached");
                points += 1;
                assert!(points < 4096, "split load sweep did not terminate");
            }
        }
    }
    assert!(
        points >= 8,
        "expected split load allocation points, got {points}"
    );
}
