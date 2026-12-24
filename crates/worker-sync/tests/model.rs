//! Loom model of the worker-pool protocol. Every interleaving of the listed
//! threads is explored (preemption bound where noted). The job descriptor is
//! a loom `UnsafeCell`: destroying it while a worker may still read it fails
//! the model, as does a missing release/acquire edge.
//!
//! This models the protocol words, not `wfe`/`sev` or AArch64 itself.

use loom::cell::UnsafeCell;
use loom::sync::atomic::{AtomicU64, Ordering};
use loom::sync::Arc;
use loom::thread;
use worker_sync::{Busy, PoolState, Word};

#[derive(Debug)]
struct Loom(AtomicU64);

impl Word for Loom {
    fn load(&self, order: Ordering) -> u64 {
        self.0.load(order)
    }
    fn store(&self, value: u64, order: Ordering) {
        self.0.store(value, order);
    }
    fn fetch_or(&self, value: u64, order: Ordering) -> u64 {
        self.0.fetch_or(value, order)
    }
    fn compare_exchange(
        &self,
        current: u64,
        new: u64,
        success: Ordering,
        failure: Ordering,
    ) -> Result<u64, u64> {
        self.0.compare_exchange(current, new, success, failure)
    }
}

struct Pool {
    state: PoolState<Loom>,
    /// Stands for the stack `Job`: written to build and to destroy it.
    job: UnsafeCell<u64>,
}

fn word() -> Loom {
    Loom(AtomicU64::new(0))
}

fn pool() -> Arc<Pool> {
    Arc::new(Pool {
        state: PoolState::from_words(
            word(),
            word(),
            word(),
            word(),
            word(),
            word(),
            word(),
            word(),
        ),
        job: UnsafeCell::new(0),
    })
}

fn wait(mut ready: impl FnMut() -> bool) {
    while !ready() {
        thread::yield_now();
    }
}

fn admit_free(p: &Pool, mask: u64) {
    p.state.try_config().expect("lock is free").admit(mask);
}

/// One submission with job value `value`, as `WorkerPool::run` does it.
fn run(p: &Pool, value: u64) -> u64 {
    let mut lock = None;
    wait(|| match p.state.try_run() {
        Ok(taken) => {
            lock = Some(taken);
            true
        }
        Err(busy) => {
            assert_eq!(busy, Busy::Configuring, "no other run exists here");
            false
        }
    });
    let mut lock = lock.unwrap();
    // SAFETY: model cell; loom checks that the access is exclusive.
    p.job.with_mut(|job| unsafe { *job = value });
    let mask = lock.publish();
    wait(|| p.state.all_idle(mask));
    // The stack frame goes away.
    // SAFETY: model cell, as above.
    p.job.with_mut(|job| unsafe { *job = 0 });
    mask
}

/// Waits for the next submission and serves it as `job_loop` does. Returns
/// the job value read, or `None` if this core was not a participant.
fn serve(p: &Pool, watcher: &mut worker_sync::Watcher, core: usize) -> Option<u64> {
    let mut takes_part = false;
    wait(|| match p.state.poll(watcher, core) {
        Some(part) => {
            takes_part = part;
            true
        }
        None => false,
    });
    takes_part.then(|| {
        // SAFETY: model cell; loom checks no writer is concurrent.
        let value = p.job.with(|job| unsafe { *job });
        p.state.acknowledge(core);
        value
    })
}

/// Publishes a submission and leaves it, for tests that only ask whether a
/// worker can see it. No job, so nothing to wait for.
fn publish(p: &Pool) -> u64 {
    p.state.try_run().expect("lock is free").publish()
}

// The two tests below have no wait loops. After `yield_now` loom does not
// explore every schedule, and with loops they passed on the old orderings.
// One check instead lets loom take both answers; the `covered` flag (a std
// atomic, invisible to loom) fails the test if the positive one never ran.

/// Lb-6: a run submitted as soon as a core is seen ready is new to that core.
#[test]
fn first_run_after_ready_is_not_missed() {
    let covered = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen_ready = covered.clone();
    loom::model(move || {
        let p = pool();
        let q = p.clone();
        let worker = thread::spawn(move || q.state.join(1));
        let ready = p.state.is_ready(1);
        if ready {
            seen_ready.store(true, std::sync::atomic::Ordering::Relaxed);
            admit_free(&p, 0b11);
            assert_eq!(publish(&p), 0b10);
        }
        let mut watcher = worker.join().unwrap();
        if ready {
            assert_eq!(
                p.state.poll(&mut watcher, 1),
                Some(true),
                "first run missed"
            );
        }
    });
    assert!(covered.load(std::sync::atomic::Ordering::Relaxed));
}

/// The same race on the old caller after `handoff`: the new caller submits as
/// soon as it learns of the handoff.
#[test]
fn first_run_after_handoff_is_not_missed() {
    let covered = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let submitted = covered.clone();
    loom::model(move || {
        let p = pool();
        p.state.join(1);
        admit_free(&p, 0b11);
        let handoff = Arc::new(AtomicU64::new(0));
        let (q, h) = (p.clone(), handoff.clone());
        let new_caller = thread::spawn(move || {
            let told = h.load(Ordering::Acquire) != 0;
            if told {
                assert_eq!(q.state.caller(), 1);
                assert_eq!(publish(&q), 0b01);
            }
            told
        });
        let mut watcher = p.state.try_config().unwrap().handoff(1).unwrap();
        handoff.store(1, Ordering::Release);
        if new_caller.join().unwrap() {
            submitted.store(true, std::sync::atomic::Ordering::Relaxed);
            assert_eq!(
                p.state.poll(&mut watcher, 0),
                Some(true),
                "first run missed"
            );
        }
    });
    assert!(covered.load(std::sync::atomic::Ordering::Relaxed));
}

/// A whole first run: the worker reads the live job and the caller destroys
/// it only after the acknowledgement.
#[test]
fn run_completes_with_the_job_alive() {
    loom::model(|| {
        let p = pool();
        let q = p.clone();
        let mut watcher = p.state.join(1);
        admit_free(&p, 0b11);
        let worker = thread::spawn(move || {
            assert_eq!(serve(&q, &mut watcher, 1), Some(7));
        });
        assert_eq!(run(&p, 7), 0b10);
        worker.join().unwrap();
    });
}

/// Lb-7: another core restricts the pool while runs are submitted. Every
/// participant sees the live job; an excluded core never touches it.
#[test]
fn participant_change_during_a_run() {
    let mut model = loom::model::Builder::new();
    // Three threads that wait in yield loops: a bound of 3 did not finish in
    // ten minutes. 2 still covers each step of the change against each step
    // of the run.
    model.preemption_bound = Some(2);
    model.check(|| {
        let p = pool();
        let q = p.clone();
        let mut watcher = p.state.join(1);
        admit_free(&p, 0b11);
        let worker = thread::spawn(move || {
            // Sees the submission published while it may be excluded.
            if let Some(value) = serve(&q, &mut watcher, 1) {
                assert_eq!(value, 5);
            }
        });
        let r = p.clone();
        // One attempt: loom places it before, during (refused) and after the
        // run. The platform only repeats this attempt until it succeeds.
        let configurator = thread::spawn(move || match r.state.try_config() {
            Ok(mut config) => {
                config.set_participants(0);
            }
            Err(busy) => assert_eq!(busy, Busy::Running),
        });
        let mask = run(&p, 5);
        assert!(mask == 0b10 || mask == 0);
        configurator.join().unwrap();
        worker.join().unwrap();
    });
}

/// A core outside one submission and inside the next reads only the next.
#[test]
fn excluded_core_skips_and_rejoins() {
    let mut model = loom::model::Builder::new();
    model.preemption_bound = Some(3);
    model.check(|| {
        let p = pool();
        let q = p.clone();
        let mut watcher = p.state.join(1);
        admit_free(&p, 0b11);
        p.state.try_config().unwrap().set_participants(0);
        let worker = thread::spawn(move || loop {
            match serve(&q, &mut watcher, 1) {
                Some(value) => {
                    assert_eq!(value, 2);
                    break;
                }
                None => thread::yield_now(),
            }
        });
        assert_eq!(run(&p, 1), 0);
        p.state.try_config().unwrap().set_participants(0b10);
        assert_eq!(run(&p, 2), 0b10);
        worker.join().unwrap();
    });
}

/// A second run while one is active is refused at once; a configuration
/// lock is reported as such, so a run waits for it instead.
#[test]
fn lock_reports_who_holds_it() {
    loom::model(|| {
        let p = pool();
        let run_lock = p.state.try_run().unwrap();
        assert_eq!(p.state.try_run().unwrap_err(), Busy::Running);
        assert_eq!(p.state.try_config().unwrap_err(), Busy::Running);
        drop(run_lock);
        let config = p.state.try_config().unwrap();
        assert_eq!(p.state.try_run().unwrap_err(), Busy::Configuring);
        drop(config);
        drop(p.state.try_run().unwrap());
    });
}

/// A core that becomes ready after bring-up gave up on it is never included,
/// and a second admit keeps the first.
#[test]
fn late_core_stays_out() {
    loom::model(|| {
        let p = pool();
        p.state.join(1);
        admit_free(&p, 0b011);
        p.state.join(2); // late
        admit_free(&p, 0b001); // second bring-up that found nothing new
        assert_eq!(p.state.admitted(), 0b011);
        let mut config = p.state.try_config().unwrap();
        assert_eq!(config.set_participants(0xff), 0b010);
        assert!(config.handoff(2).is_none());
        assert!(config.handoff(0).is_none());
    });
}
