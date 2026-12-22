//! Regression test for a lost wake-up at the ThreadPool join barrier: the
//! caller parks on `cv_done` while a background worker is still busy, with
//! several pools running concurrently. Before the SeqCst fix this hung
//! nondeterministically on AArch64 hosts. (With the time-based join spin
//! the park path is now rare here; `pool_park_stress.rs` forces it.)
use platform_api::WorkerPool;
use platform_hosted::ThreadPool;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

fn hammer(pool: &ThreadPool, runs: usize) -> usize {
    let total = AtomicUsize::new(0);
    for r in 0..runs {
        let n = 1 + r % 7;
        pool.run(n, &|i| {
            // Make the last task slow on some runs so the caller exhausts
            // its join spin budget and parks while a worker is still busy.
            if i + 1 == n && r % 3 == 0 {
                let mut x = 0u64;
                for k in 0..20_000u64 {
                    x = x.wrapping_mul(6364136223846793005).wrapping_add(k);
                }
                std::hint::black_box(x);
            }
            total.fetch_add(1, Ordering::Relaxed);
        });
    }
    total.load(Ordering::Relaxed)
}

#[test]
fn concurrent_pools_never_lose_join_wakeups() {
    let (tx, rx) = mpsc::channel();
    for _ in 0..4 {
        let tx = tx.clone();
        thread::spawn(move || {
            let pool = ThreadPool::new(4);
            let runs = 20_000;
            let got = hammer(&pool, runs);
            let want: usize = (0..runs).map(|r| 1 + r % 7).sum();
            tx.send(got == want).unwrap();
        });
    }
    drop(tx);
    for _ in 0..4 {
        let ok = rx
            .recv_timeout(Duration::from_secs(120))
            .expect("ThreadPool join deadlocked (no completion within 120 s)");
        assert!(ok, "every task index must run exactly once");
    }
}
