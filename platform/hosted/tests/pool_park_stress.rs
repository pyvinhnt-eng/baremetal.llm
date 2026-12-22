//! Exercises the ThreadPool's park paths, which the time-based spin budgets
//! (500 us worker / 5 ms join) make rare in normal runs:
//! * workers asleep at dispatch, so the caller may finish every task alone
//!   and must return without waiting for them (`active` refcount);
//! * a worker that wakes after the job was retracted must not run it;
//! * the caller parking at the join barrier on a slow task.
//!
//! Every task index must run exactly once per run, with no deadlock.
use platform_api::WorkerPool;
use platform_hosted::ThreadPool;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

fn run_checked(pool: &ThreadPool, n: usize, slow: Option<Duration>) {
    let hits: Vec<AtomicU32> = (0..n).map(|_| AtomicU32::new(0)).collect();
    pool.run(n, &|i| {
        if let (Some(d), true) = (slow, i + 1 == n) {
            thread::sleep(d);
        }
        hits[i].fetch_add(1, Ordering::Relaxed);
    });
    for (i, h) in hits.iter().enumerate() {
        assert_eq!(h.load(Ordering::Relaxed), 1, "task {i} of {n}");
    }
}

#[test]
fn park_paths_run_each_task_once() {
    let (tx, rx) = mpsc::channel();
    for t in 0..3usize {
        let tx = tx.clone();
        thread::spawn(move || {
            let pool = ThreadPool::new(4);
            for r in 0..400usize {
                let n = 1 + (r + t) % 9;
                match r % 4 {
                    // Idle long enough that every worker parks first.
                    0 => thread::sleep(Duration::from_millis(2)),
                    // Caller parks at the join barrier (slow last task).
                    1 => {
                        run_checked(&pool, n, Some(Duration::from_millis(7)));
                        continue;
                    }
                    // Idle near the worker spin budget (spin/park race).
                    2 => thread::sleep(Duration::from_micros(450 + (r % 7) as u64 * 20)),
                    _ => {}
                }
                run_checked(&pool, n, None);
            }
            tx.send(()).unwrap();
        });
    }
    drop(tx);
    for _ in 0..3 {
        rx.recv_timeout(Duration::from_secs(120))
            .expect("ThreadPool deadlocked on a park path");
    }
}

#[test]
fn caller_does_not_wait_for_sleeping_workers() {
    let pool = ThreadPool::new(8);
    // Let all 7 background workers park.
    thread::sleep(Duration::from_millis(20));
    let ran = AtomicUsize::new(0);
    // One tiny task: the caller usually claims it before any worker wakes.
    for _ in 0..1000 {
        pool.run(1, &|_| {
            ran.fetch_add(1, Ordering::Relaxed);
        });
    }
    assert_eq!(ran.load(Ordering::Relaxed), 1000);
    drop(pool); // shutdown must still join every worker
}
