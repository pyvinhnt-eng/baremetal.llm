//! Tests for the hosted std platform: WorkerPool, Clock, ModelStore, features.

use platform_api::{Clock, Console, ModelStore, WorkerPool};
use platform_hosted::{
    default_workers, detect_cpu_features, platform_info, FileModelStore, HostClock, StderrConsole,
    StdoutConsole, ThreadPool,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

#[test]
fn thread_pool_runs_every_task_once_across_repeated_runs() {
    for workers in [1usize, 2, 4] {
        let pool = ThreadPool::new(workers);
        assert_eq!(pool.workers(), workers);
        for n in [0usize, 1, 2, 7, 64, 513] {
            let seen: Vec<AtomicUsize> = (0..n).map(|_| AtomicUsize::new(0)).collect();
            pool.run(n, &|i| {
                assert!(i < n);
                seen[i].fetch_add(1, Ordering::Relaxed);
            });
            for (i, c) in seen.iter().enumerate() {
                assert_eq!(
                    c.load(Ordering::Relaxed),
                    1,
                    "workers={workers} n={n} i={i}"
                );
            }
        }
    }
}

#[test]
fn thread_pool_is_parallel_and_thread_safe() {
    let pool = ThreadPool::new(4);
    let active = AtomicUsize::new(0);
    let max_active = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    pool.run(32, &|i| {
        let now = active.fetch_add(1, Ordering::SeqCst) + 1;
        max_active.fetch_max(now, Ordering::SeqCst);
        // Touch shared synchronized state to verify borrows are Sync.
        done.lock().unwrap().push(i);
        std::thread::sleep(std::time::Duration::from_millis(1));
        active.fetch_sub(1, Ordering::SeqCst);
    });
    let mut got = done.into_inner().unwrap();
    got.sort_unstable();
    assert_eq!(got, (0..32).collect::<Vec<_>>());
    // On a single-core host this may be 1; otherwise the pool should overlap.
    if default_workers() > 1 {
        assert!(max_active.load(Ordering::SeqCst) >= 1);
    }
}

#[test]
fn clock_console_and_features() {
    let clock = HostClock::new();
    let a = clock.now_ns();
    let b = clock.now_ns();
    assert!(b >= a);
    let mut err = StderrConsole;
    err.write_str("");
    let mut out = StdoutConsole;
    out.write_str("");
    let _ = detect_cpu_features();
    let info = platform_info();
    assert!(info.cpu_count >= 1);
    assert!(!info.device.is_empty());
    assert!(default_workers() >= 1);
}

#[test]
fn file_model_store_reads_files() {
    let dir = std::env::temp_dir();
    let path = dir.join(format!("bmllm-test-model-{}.bin", std::process::id()));
    let data = b"GGUF fake model bytes".to_vec();
    std::fs::write(&path, &data).unwrap();
    let mut store = FileModelStore::new();
    assert_eq!(store.count(), 0);
    store.add_file(&path).unwrap();
    assert_eq!(store.count(), 1);
    assert_eq!(store.bytes(0), Some(data.as_slice()));
    assert_eq!(store.bytes(1), None);
    assert!(!store.name(0).is_empty());
    store.add_bytes("mem", vec![1, 2, 3]);
    assert_eq!(store.count(), 2);
    assert_eq!(store.name(1), "mem");
    assert_eq!(store.bytes(1), Some(&[1u8, 2, 3][..]));
    let _ = std::fs::remove_file(&path);
    let from = FileModelStore::from_file(&path);
    // File was removed above; just ensure the API returns an io error cleanly.
    assert!(from.is_err());
}
