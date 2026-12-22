//! Regression tests for F16-07: a panicking task in the hosted ThreadPool
//! must not hang the caller, must not let a worker touch a dead stack frame
//! after the caller unwinds, and must be propagated only after every worker
//! has finished with the job.
use platform_api::WorkerPool;
use platform_hosted::ThreadPool;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        String::from("<non-string panic>")
    }
}

fn run_bounded<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, ()> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(Duration::from_secs(10)).map_err(|_| ())
}

#[test]
fn panicking_tasks_propagate_without_hang_and_pool_stays_usable() {
    let pool = Arc::new(ThreadPool::new(4));
    let ran = Arc::new(AtomicUsize::new(0));
    let task_pool = Arc::clone(&pool);
    let task_ran = Arc::clone(&ran);
    // Every task panics, so both caller and worker tasks exercise containment.
    let result = run_bounded(move || {
        let pool = task_pool;
        let ran = task_ran;
        catch_unwind(AssertUnwindSafe(|| {
            pool.run(16, &|i| {
                ran.fetch_add(1, Ordering::Relaxed);
                panic!("pool task {i} exploded");
            });
        }))
    })
    .expect("pool.run hung after a panicking task");
    let payload = result.expect_err("task panic must reach the caller");
    let msg = panic_message(payload.as_ref());
    assert!(msg.contains("pool task"), "unexpected panic payload: {msg}");
    assert_eq!(ran.load(Ordering::Relaxed), 16);

    // The pool is not poisoned: a normal parallel run still works.
    let sum = AtomicUsize::new(0);
    pool.run(64, &|i| {
        sum.fetch_add(i, Ordering::Relaxed);
    });
    assert_eq!(sum.load(Ordering::Relaxed), (0..64).sum::<usize>());

    // Single-worker path contains and propagates panics the same way.
    let single = ThreadPool::new(1);
    let result = catch_unwind(AssertUnwindSafe(|| {
        single.run(4, &|i| {
            if i == 2 {
                panic!("single task exploded");
            }
        });
    }));
    let payload = result.expect_err("single-worker task panic must propagate");
    assert!(panic_message(payload.as_ref()).contains("single task exploded"));
    let hits = AtomicUsize::new(0);
    single.run(8, &|_| {
        hits.fetch_add(1, Ordering::Relaxed);
    });
    assert_eq!(hits.load(Ordering::Relaxed), 8);
}

#[test]
fn panic_is_propagated_only_after_other_tasks_finish() {
    // A borrow of a caller-stack atomic is used by every task. The panicking
    // task must not unwind the caller while another task is still running
    // with that borrow; the counter is checked after `run` resumes the panic.
    let pool = Arc::new(ThreadPool::new(4));
    let completed = Arc::new(AtomicUsize::new(0));
    let task_pool = Arc::clone(&pool);
    let task_completed = Arc::clone(&completed);
    let result = run_bounded(move || {
        let stack_counter = AtomicUsize::new(0);
        catch_unwind(AssertUnwindSafe(|| {
            task_pool.run(8, &|i| {
                if i == 0 {
                    thread::sleep(Duration::from_millis(20));
                    panic!("task 0 exploded");
                }
                thread::sleep(Duration::from_millis(20));
                stack_counter.fetch_add(1, Ordering::Relaxed);
                task_completed.fetch_add(1, Ordering::Relaxed);
            });
        }))
    })
    .expect("pool.run hung after a panicking task");
    assert!(result.is_err());
    assert_eq!(completed.load(Ordering::Relaxed), 7);
}
