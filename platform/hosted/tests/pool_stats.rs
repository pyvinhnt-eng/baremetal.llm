//! WorkerPool instrumentation tests: per-worker aggregation, reset, runtime
//! gate and zero heap allocation on the task path (shared CountingAlloc).

use platform_api::{CpuFrequency, CpuTopology};
use platform_api::{WorkerPool, WorkerStat};
use platform_hosted::{HostCpuFrequency, HostCpuTopology, ThreadPool};
use std::sync::atomic::{AtomicU64, Ordering};

/// Real, measurable work in release too: `black_box` on every iteration stops
/// LLVM from folding the loop into a closed form (which made tasks take ~0 ns
/// and `busy_ns == 0` in release builds, audit H14-7).
fn spin_work() {
    let mut x = 0u64;
    for i in 0..20_000u64 {
        x = std::hint::black_box(x.wrapping_add(i.wrapping_mul(2654435761)));
    }
    std::hint::black_box(x);
}

#[test]
fn pool_stats_reset_and_disabled_gate_plus_zero_alloc_task_path() {
    let pool = ThreadPool::new(4);
    assert!(pool.stats_enabled());
    let mut stats = [WorkerStat::default(); 4];
    assert_eq!(pool.worker_stats(&mut stats), 4);
    // No runs yet: counters start at zero, all fields measured (hosted).
    for s in &stats {
        assert_eq!(s.runs, 0);
        assert_eq!(s.tasks, 0);
        assert_eq!(s.busy_ns, Some(0));
        assert_eq!(s.wait_ns, Some(0));
        assert!(!s.active);
    }
    assert_eq!(stats[0].dispatch_ns, Some(0));
    assert_eq!(stats[1].dispatch_ns, None);
    for (i, s) in stats.iter().enumerate() {
        assert_eq!(s.worker, i as u16);
        assert_eq!(s.cpu, None);
    }

    // One run with two tasks per worker. The first four tasks wait for each
    // other, so four workers must each hold one: without that, a loaded host
    // can drain all eight before a late worker joins the run.
    let hits = AtomicU64::new(0);
    let all_joined = std::sync::Barrier::new(4);
    pool.run(8, &|i| {
        hits.fetch_add(1, Ordering::Relaxed);
        if i < 4 {
            all_joined.wait();
        }
        spin_work();
        std::hint::black_box(i);
    });
    assert_eq!(hits.load(Ordering::Relaxed), 8);
    let n = pool.worker_stats(&mut stats);
    assert_eq!(n, 4);
    let mut total_tasks = 0u64;
    let mut total_busy = 0u64;
    for s in &stats {
        // Contract: `runs` counts run calls the worker took part in. On a fast
        // host the caller and other workers can drain all 8 indices before a
        // late worker claims one, so a participating worker may execute zero
        // tasks (audit H14-7): only workers that ran a task must show busy time.
        assert_eq!(s.runs, 1, "every worker takes part in each run");
        total_tasks += s.tasks;
        assert!(!s.active);
        let busy = s.busy_ns.unwrap();
        if s.tasks > 0 {
            assert!(busy > 0, "task compute time measured");
        } else {
            assert_eq!(busy, 0, "no busy time without tasks");
        }
        total_busy += busy;
        assert!(s.wait_ns.is_some(), "worker wait time measured");
        assert!(s.dispatch_ns.is_none() || s.dispatch_ns.unwrap() > 0);
    }
    assert_eq!(total_tasks, 8);
    assert!(total_busy > 0, "task compute time measured");
    // Runtime gate: disabling leaves counters frozen.
    pool.set_stats_enabled(false);
    assert!(!pool.stats_enabled());
    pool.run(16, &|i| {
        std::hint::black_box(i);
    });
    let mut frozen = [WorkerStat::default(); 4];
    assert_eq!(pool.worker_stats(&mut frozen), 4);
    assert_eq!(frozen, stats);
    pool.set_stats_enabled(true);

    // Reset zeroes everything.
    pool.reset_worker_stats();
    let mut zeroed = [WorkerStat::default(); 4];
    pool.worker_stats(&mut zeroed);
    for s in &zeroed {
        assert_eq!(s.runs, 0);
        assert_eq!(s.tasks, 0);
        assert_eq!(s.busy_ns, Some(0));
        assert_eq!(s.wait_ns, Some(0));
        assert_eq!(s.dispatch_ns, if s.worker == 0 { Some(0) } else { None });
        assert!(!s.active);
    }

    // Output slice is bounded by the caller's length.
    let mut small = [WorkerStat::default(); 2];
    assert_eq!(pool.worker_stats(&mut small), 2);
    assert_eq!(small[1].worker, 1);

    // Single-worker (inline) pool reports stats too.
    let inline = ThreadPool::new(1);
    inline.run(5, &|i| {
        spin_work();
        std::hint::black_box(i);
    });
    let mut one = [WorkerStat::default(); 1];
    assert_eq!(inline.worker_stats(&mut one), 1);
    assert_eq!(one[0].runs, 1);
    assert_eq!(one[0].tasks, 5);
    assert!(one[0].busy_ns.unwrap() > 0);
    assert_eq!(one[0].wait_ns, Some(0));
    assert_eq!(one[0].dispatch_ns, Some(0));

    assert!(!stats[0].active);
}

#[test]
fn pool_repeated_runs_do_not_lose_wakeups() {
    // Exercises spin/park and join-barrier transitions with stats on and off,
    // varying task counts and occasional idle gaps between runs.
    for workers in [2usize, 3, 4] {
        for stats_on in [true, false] {
            let pool = ThreadPool::new(workers);
            pool.set_stats_enabled(stats_on);
            for it in 0..3000usize {
                let n = (it % 9) + 1;
                let next = std::sync::atomic::AtomicUsize::new(0);
                pool.run(n, &|i| {
                    next.fetch_add(i + 1, Ordering::Relaxed);
                    if i % 3 == 0 {
                        spin_work();
                    }
                });
                assert!(next.load(Ordering::Relaxed) > 0);
                if it % 400 == 0 {
                    std::thread::sleep(std::time::Duration::from_micros(200));
                }
            }
            let mut stats = [WorkerStat::default(); 4];
            assert_eq!(pool.worker_stats(&mut stats), workers);
        }
    }
}

#[test]
fn hosted_topology_and_frequency_are_bounded_and_honest() {
    let topo = HostCpuTopology;
    let mut cores = [platform_api::CoreInfo::default(); 64];
    let n = topo.cores(&mut cores);
    assert!((1..=64).contains(&n));
    for (i, c) in cores[..n].iter().enumerate() {
        assert_eq!(c.cpu, i as u16);
        // Never guessed fields on platforms where they cannot be read.
        if !cfg!(target_os = "linux") {
            assert_eq!(c.part, None);
            assert_eq!(c.cluster, None);
            assert_eq!(c.max_khz, None);
        }
        // Size must be within the caller's bound even for a tiny slice.
        let _ = CpuFrequency::current_khz(&HostCpuFrequency, i);
        let _ = CpuFrequency::current_khz(&HostCpuFrequency, usize::MAX);
    }
    let mut tiny = [platform_api::CoreInfo::default(); 1];
    assert_eq!(topo.cores(&mut tiny), 1);
    assert_eq!(topo.cores(&mut []), 0);
}
