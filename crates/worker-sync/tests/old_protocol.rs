//! Negative controls: the orderings `worker.rs` had at 10ed6d1, transcribed
//! onto loom atomics. Each test passes only if loom finds the fault, which
//! shows that the model in `model.rs` is able to see this kind of fault.

use loom::cell::UnsafeCell;
use loom::sync::atomic::{AtomicU64, Ordering};
use loom::sync::Arc;
use loom::thread;

/// Lb-6: `secondary_main` set `ONLINE_MASK`, then `job_loop` read `EPOCH`.
#[test]
#[should_panic(expected = "first run missed")]
fn old_bring_up_order_loses_the_first_run() {
    loom::model(|| {
        let online = Arc::new(AtomicU64::new(0));
        let epoch = Arc::new(AtomicU64::new(0));
        let (o, e) = (online.clone(), epoch.clone());
        let secondary = thread::spawn(move || {
            o.fetch_or(2, Ordering::Release);
            e.load(Ordering::Acquire) // `seen`
        });
        while online.load(Ordering::Acquire) == 0 {
            thread::yield_now();
        }
        epoch.fetch_add(1, Ordering::AcqRel); // first run
        let seen = secondary.join().unwrap();
        assert_ne!(seen, epoch.load(Ordering::Acquire), "first run missed");
    });
}

/// Lb-7: `run` waited for the participants it had read, while a newly added
/// core read the live mask and the job pointer.
#[test]
#[should_panic(expected = "Causality violation")]
fn old_live_mask_reads_a_destroyed_job() {
    loom::model(|| {
        let participants = Arc::new(AtomicU64::new(0));
        let epoch = Arc::new(AtomicU64::new(0));
        let job = Arc::new(UnsafeCell::new(1u64));
        let (p, e, j) = (participants.clone(), epoch.clone(), job.clone());
        let secondary = thread::spawn(move || {
            if e.load(Ordering::Acquire) != 0 && p.load(Ordering::Acquire) & 2 != 0 {
                // SAFETY: model cell; the fault is what loom reports.
                j.with(|job| unsafe { *job });
            }
        });
        let snapshot = participants.load(Ordering::Acquire); // empty
        epoch.fetch_add(1, Ordering::AcqRel);
        participants.store(2, Ordering::Release); // set_participants

        // The snapshot is empty, so there is nothing to wait for.
        assert_eq!(snapshot, 0);
        // SAFETY: model cell, as above.
        job.with_mut(|job| unsafe { *job = 0 }); // `run` returns
        secondary.join().unwrap();
    });
}
