//! Verifies the hosted ThreadPool task path (run/worker_stats/reset) performs
//! zero heap allocations after pool construction, with statistics enabled and
//! disabled. Single test in its own binary so CountingAlloc sees no concurrent
//! test-harness allocations.

use benchmark::alloc_counter::CountingAlloc;
use platform_api::{WorkerPool, WorkerStat};
use platform_hosted::ThreadPool;
use std::alloc::System;
use std::sync::atomic::{AtomicU64, Ordering};

#[global_allocator]
static ALLOC: CountingAlloc<System> = CountingAlloc::new(System);

fn spin_work() {
    let mut x = 0u64;
    for i in 0..20_000u64 {
        x = x.wrapping_add(i.wrapping_mul(2654435761));
    }
    std::hint::black_box(x);
}

#[test]
fn pool_task_path_does_not_allocate() {
    for stats_on in [true, false] {
        let pool = ThreadPool::new(4);
        pool.set_stats_enabled(stats_on);
        // Warm up threads, condvar state and allocator internals, including
        // forcing workers to park (idle gap) and wake before measuring.
        for _ in 0..3 {
            pool.run(16, &|i| {
                spin_work();
                std::hint::black_box(i);
            });
            std::thread::sleep(std::time::Duration::from_micros(500));
        }
        let mut stats = [WorkerStat::default(); 4];
        pool.worker_stats(&mut stats);
        pool.reset_worker_stats();
        let hits = AtomicU64::new(0);
        let live_before = ALLOC.live_bytes();
        let mut last_live = live_before;
        for it in 0..64 {
            pool.run(16, &|i| {
                hits.fetch_add(1, Ordering::Relaxed);
                spin_work();
                std::hint::black_box(i);
            });
            let after_run = ALLOC.live_bytes();
            assert_eq!(
                last_live, after_run,
                "alloc in run it={it} stats_on={stats_on}"
            );
            pool.worker_stats(&mut stats);
            let after_stats = ALLOC.live_bytes();
            assert_eq!(
                after_run, after_stats,
                "alloc in worker_stats it={it} stats_on={stats_on}"
            );
            pool.reset_worker_stats();
            let after_reset = ALLOC.live_bytes();
            assert_eq!(
                after_stats, after_reset,
                "alloc in reset it={it} stats_on={stats_on}"
            );
            last_live = after_reset;
        }
        let live_after = ALLOC.live_bytes();
        assert!(hits.load(Ordering::Relaxed) > 0);
        assert_eq!(
            live_before,
            live_after,
            "pool task path (stats_on={stats_on}) allocated {} net bytes",
            live_after as i128 - live_before as i128
        );
    }
}
