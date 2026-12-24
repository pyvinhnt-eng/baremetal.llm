//! Lb-4: `run` from inside a task of the same pool used to block for ever on
//! the pool's non-reentrant lock. It must panic instead, and leave the pool
//! usable. A watchdog turns a regression into a failure rather than a hang.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use platform_api::WorkerPool;
use platform_hosted::ThreadPool;

fn within_a_minute(body: impl FnOnce() + Send + 'static) {
    let (done, finished) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        body();
        done.send(()).unwrap();
    });
    match finished.recv_timeout(Duration::from_secs(60)) {
        Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => thread.join().unwrap(),
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("nested run hung"),
    }
}

#[test]
fn nested_run_panics_and_the_pool_survives() {
    for workers in [1, 4] {
        within_a_minute(move || {
            let pool = ThreadPool::new(workers);
            let nested = catch_unwind(AssertUnwindSafe(|| {
                pool.run(16, &|_| pool.run(2, &|_| {}));
            }));
            let payload = nested.expect_err("nested run must panic");
            let message = payload.downcast_ref::<&str>().copied().unwrap_or("");
            assert!(message.contains("not re-entrant"), "got {message:?}");

            let ran = AtomicUsize::new(0);
            pool.run(16, &|_| {
                ran.fetch_add(1, Ordering::Relaxed);
            });
            assert_eq!(ran.load(Ordering::Relaxed), 16);
        });
    }
}

#[test]
fn a_task_may_use_another_pool() {
    within_a_minute(|| {
        let outer = ThreadPool::new(2);
        let inner = ThreadPool::new(2);
        let ran = AtomicUsize::new(0);
        outer.run(4, &|_| {
            inner.run(4, &|_| {
                ran.fetch_add(1, Ordering::Relaxed);
            });
        });
        assert_eq!(ran.load(Ordering::Relaxed), 16);
    });
}
