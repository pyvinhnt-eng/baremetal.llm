//! Step 2: worker pool stress. 1/2/4/8 workers, many small jobs, random sizes,
//! repeated create/drop; every result bit-identical to the 1-worker result.

use platform_api::WorkerPool;
use platform_hosted::ThreadPool;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Deterministic xorshift64* PRNG (no external crates).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

/// Order-independent per-task result: pure function of the task index and job.
fn task_value(job: u64, i: usize) -> u64 {
    let mut x = (job << 20) ^ i as u64 ^ 0x9E37_79B9_7F4A_7C15;
    for _ in 0..16 {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        x ^= x >> 29;
    }
    x & !1 // Leave u64::MAX available as an unwritten slot marker.
}

/// Runs `jobs` jobs with sizes from the seeded generator and returns one
/// checksum per job (slot-wise writes, so schedule-independent).
fn run_jobs(pool: &dyn WorkerPool, jobs: usize, seed: u64) -> Vec<u64> {
    let mut rng = Rng(seed);
    let mut sums = Vec::with_capacity(jobs);
    for job in 0..jobs {
        // Mostly tiny jobs, occasionally 0 or large, to hit every dispatch path.
        let n = match rng.next() % 16 {
            0 => 0,
            1 => 1,
            15 => 1000 + (rng.next() % 3000) as usize,
            _ => 2 + (rng.next() % 64) as usize,
        };
        let slots: Vec<AtomicU64> = (0..n).map(|_| AtomicU64::new(u64::MAX)).collect();
        let calls = AtomicU64::new(0);
        let invalid_dispatch = AtomicBool::new(false);
        pool.run(n, &|i| {
            calls.fetch_add(1, Ordering::Relaxed);
            if let Some(slot) = slots.get(i) {
                if slot.swap(task_value(job as u64, i), Ordering::Relaxed) == u64::MAX {
                    return;
                }
            }
            invalid_dispatch.store(true, Ordering::Relaxed);
        });
        assert_eq!(calls.load(Ordering::Relaxed), n as u64, "job {job} n={n}");
        assert!(
            !invalid_dispatch.load(Ordering::Relaxed),
            "job {job} dispatched a duplicate or out-of-range task"
        );
        let sum = slots.iter().enumerate().fold(0u64, |a, (i, s)| {
            let value = s.load(Ordering::Relaxed);
            assert_eq!(value, task_value(job as u64, i), "job {job} task {i}");
            a ^ value.rotate_left(i as u32 % 63)
        });
        sums.push(sum);
    }
    sums
}

fn job_count() -> usize {
    if reliability::long() {
        200_000
    } else {
        10_000
    }
}

#[test]
fn ten_thousand_jobs_bit_identical_across_worker_counts() {
    let jobs = job_count();
    let reference = run_jobs(&ThreadPool::new(1), jobs, 42);
    for workers in [2usize, 4, 8] {
        let pool = ThreadPool::new(workers);
        assert_eq!(pool.workers(), workers);
        let got = run_jobs(&pool, jobs, 42);
        assert_eq!(got, reference, "{workers} workers differ from 1 worker");
    }
}

#[test]
fn repeated_create_drop() {
    let rounds = if reliability::long() { 1000 } else { 100 };
    let reference = run_jobs(&ThreadPool::new(1), 20, 7);
    for r in 0..rounds {
        let workers = [1usize, 2, 4, 8][r % 4];
        let pool = ThreadPool::new(workers);
        assert_eq!(
            run_jobs(&pool, 20, 7),
            reference,
            "round {r} workers {workers}"
        );
        drop(pool);
    }
}

#[test]
fn concurrent_callers_are_serialised() {
    // Several threads sharing one pool: run() must stay exactly-once per call.
    let pool = ThreadPool::new(4);
    std::thread::scope(|s| {
        for t in 0..4u64 {
            let pool = &pool;
            s.spawn(move || {
                let want = run_jobs(&ThreadPool::new(1), 500, 100 + t);
                assert_eq!(run_jobs(pool, 500, 100 + t), want, "caller {t}");
            });
        }
    });
}

#[test]
fn run_chunked_matches_inline() {
    let pool1 = ThreadPool::new(1);
    let pool8 = ThreadPool::new(8);
    let fill = |pool: &ThreadPool, chunk: usize| {
        let mut data = vec![0f32; chunk * 8 + (chunk - 1)]; // remainder < chunk, untouched
        pool.run_chunked(&mut data, chunk, &|i, c| {
            for (j, v) in c.iter_mut().enumerate() {
                *v = (i * 1000 + j) as f32;
            }
        });
        data
    };
    for chunk in [1usize, 7, 64] {
        let a = fill(&pool1, chunk);
        let b = fill(&pool8, chunk);
        assert_eq!(a, b);
        assert!(a[chunk * 8..].iter().all(|v| *v == 0.0));
    }
}
