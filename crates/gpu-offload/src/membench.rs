//! Memory bandwidth of the CPU cores, of the GPU and of both at once, and
//! what synchronising costs. The same on Android and on bare metal; prints
//! `bmprof mem` and `bmprof sync` lines. `docs/phase27/PROFILING.md`.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Arguments;
use core::hint::black_box;
use core::time::Duration;

use gpu_runner::gpu::{load, Device, Job, Loaded, Runner};

use crate::sys::Mutex;

/// The pool's workers and its `run(tasks, f)`.
pub struct Pool<'a> {
    pub workers: usize,
    pub run: &'a Run<'a>,
}

/// `run(tasks, f)`: `f(0)` to `f(tasks - 1)` over the workers, then return.
pub type Run<'a> = dyn Fn(usize, &(dyn Fn(usize) + Sync)) + 'a;

impl core::fmt::Debug for Pool<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Pool of {}", self.workers)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Plan {
    /// Bytes the CPU reads or writes in a pass; a copy moves half of them.
    pub cpu_bytes: usize,
    /// Bytes of each of the GPU's buffers.
    pub gpu_bytes: usize,
    /// Measured passes; the median is printed.
    pub reps: usize,
    /// Rounds of each synchronisation cost.
    pub rounds: usize,
}

impl Default for Plan {
    fn default() -> Plan {
        Plan {
            cpu_bytes: 64 << 20,
            gpu_bytes: 16 << 20,
            reps: 9,
            rounds: 200,
        }
    }
}

/// Dispatches in the GPU's one submission.
const JOBS: usize = 32;
/// Fibers of the read kernel; a power of two, a multiple of its group of 64.
const FIBERS: usize = 1 << 12;

const KINDS: [&str; 3] = ["read", "write", "copy"];

fn median(mut v: Vec<u64>) -> (u64, u64, u64) {
    v.sort_unstable();
    match v.len() {
        0 => (0, 0, 0),
        n => (v[n / 2], v[0], v[n - 1]),
    }
}

/// MB/s, MB being a million bytes.
fn rate(bytes: u64, ns: u64) -> u64 {
    bytes.saturating_mul(1000) / ns.max(1)
}

fn words(n: usize) -> Result<Vec<u64>, String> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)
        .map_err(|_| format!("no memory for {} bytes", n * 8))?;
    v.resize(n, 1);
    Ok(v)
}

/// The CPU's buffers.
struct Buffers {
    a: Vec<u64>,
    b: Vec<u64>,
}

impl Buffers {
    fn new(bytes: usize) -> Result<Buffers, String> {
        Ok(Buffers {
            a: words(bytes / 16)?,
            b: words(bytes / 16)?,
        })
    }

    /// One pass of `kind` over the workers; the bytes it counts.
    fn pass(&mut self, pool: &Pool<'_>, kind: &str) -> u64 {
        let tasks = pool.workers.max(1);
        let chunk = self.a.len().div_ceil(tasks).max(1);
        let bytes = 8 * self.a.len() as u64;
        match kind {
            // Read both buffers, so the pass is as large as a write of both.
            "read" => {
                let (a, b) = (&self.a, &self.b);
                (pool.run)(tasks, &|t| {
                    for v in [a, b] {
                        let part = v.chunks(chunk).nth(t).unwrap_or_default();
                        let mut acc = [0u64; 8];
                        for line in black_box(part).chunks_exact(8) {
                            for (acc, &w) in acc.iter_mut().zip(line) {
                                *acc ^= w;
                            }
                        }
                        black_box(acc);
                    }
                });
                2 * bytes
            }
            "write" => {
                for v in [&mut self.a, &mut self.b] {
                    let parts: Vec<Mutex<&mut [u64]>> =
                        v.chunks_mut(chunk).map(Mutex::new).collect();
                    (pool.run)(parts.len(), &|t| {
                        black_box(&mut **parts[t].lock()).fill(t as u64);
                    });
                }
                2 * bytes
            }
            _ => {
                let from = &self.a;
                let parts: Vec<Mutex<&mut [u64]>> =
                    self.b.chunks_mut(chunk).map(Mutex::new).collect();
                (pool.run)(parts.len(), &|t| {
                    let mut to = parts[t].lock();
                    let n = to.len();
                    to.copy_from_slice(&black_box(from)[t * chunk..][..n]);
                    black_box(&mut **to);
                });
                bytes
            }
        }
    }
}

/// The CPU cores alone.
pub fn cpu(
    pool: &Pool<'_>,
    now: &dyn Fn() -> u64,
    plan: Plan,
    say: &mut dyn FnMut(Arguments<'_>),
) -> Result<(), String> {
    let mut buffers = Buffers::new(plan.cpu_bytes)?;
    for kind in KINDS {
        buffers.pass(pool, kind);
        let mut times = Vec::new();
        let mut bytes = 0;
        for _ in 0..plan.reps.max(1) {
            let start = now();
            bytes = buffers.pass(pool, kind);
            times.push(now().saturating_sub(start));
        }
        let (mid, _, _) = median(times);
        say(format_args!(
            "bmprof mem who=cpu what={kind} workers={} bytes={bytes} mb_s={}",
            pool.workers,
            rate(bytes, mid)
        ));
    }
    Ok(())
}

struct Kernel<B> {
    loaded: Loaded,
    scalars: Vec<u32>,
    groups: [u32; 3],
    buffers: Vec<(B, usize)>,
    /// Bytes one dispatch is counted as.
    bytes: u64,
}

impl<B: Copy> Kernel<B> {
    fn jobs(&self) -> Vec<Job<'_, B>> {
        (0..JOBS)
            .map(|_| Job {
                loaded: &self.loaded,
                scalars: &self.scalars,
                groups: self.groups,
                buffers: &self.buffers,
            })
            .collect()
    }
}

/// `read`: xor of the whole buffer by global loads (`stream_ldg`). `add`:
/// `c = a + b`, two reads and one write, counted as the bytes of one buffer.
fn kernels<D: Device>(run: &mut Runner<D>, bytes: usize) -> Result<[Kernel<D::Buf>; 2], String> {
    let vec4s = (bytes / 16).next_power_of_two().max(FIBERS * 8);
    let n = vec4s * 4;
    let a = run.dev.alloc(n)?;
    let b = run.dev.alloc(n)?;
    let c = run.dev.alloc(n)?;
    let out = run.dev.alloc_scratch(FIBERS)?;
    macro_rules! package {
        ($name:literal) => {
            load(
                $name,
                include_bytes!(concat!(
                    "../../../tools/adreno-compiler/artifacts/",
                    $name,
                    ".akp"
                )),
            )?
        };
    }
    Ok([
        Kernel {
            loaded: package!("stream_ldg"),
            // per, mask, pitch, step: every fiber sweeps one front.
            scalars: Vec::from([vec4s / FIBERS, vec4s - 1, 1, FIBERS].map(|v| v as u32)),
            groups: [(FIBERS / 64) as u32, 1, 1],
            buffers: Vec::from([(a, n), (out, FIBERS)]),
            bytes: 16 * vec4s as u64,
        },
        Kernel {
            loaded: package!("add_i32"),
            scalars: Vec::from([n as u32]),
            groups: [(n as u32).div_ceil(64), 1, 1],
            buffers: Vec::from([(a, n), (b, n), (c, n)]),
            bytes: 4 * n as u64,
        },
    ])
}

/// The GPU alone, then beside each CPU pass, and the cost of an empty
/// submission. `run` must record timestamps.
pub fn gpu<D: Device>(
    run: &mut Runner<D>,
    pool: &Pool<'_>,
    now: &dyn Fn() -> u64,
    plan: Plan,
    say: &mut dyn FnMut(Arguments<'_>),
) -> Result<(), String> {
    run.timestamps = true;
    run.spin = Duration::from_millis(10);
    let kernels = kernels(run, plan.gpu_bytes)?;
    let mut buffers = Buffers::new(plan.cpu_bytes)?;
    for (kernel, what) in kernels.iter().zip(["read", "add"]) {
        let jobs = kernel.jobs();
        let bytes = kernel.bytes * JOBS as u64;
        run.batch(&jobs)?;
        let (mut busy_ns, mut wall_ns) = (Vec::new(), Vec::new());
        for _ in 0..plan.reps.max(1) {
            let (start, before) = (now(), run.busy);
            run.batch(&jobs)?;
            wall_ns.push(now().saturating_sub(start));
            busy_ns.push((run.busy - before).as_nanos() as u64);
        }
        let busy = median(busy_ns).0;
        let alone = median(wall_ns).0;
        say(format_args!(
            "bmprof mem who=gpu what={what} bytes={bytes} busy_ns={busy} mb_s={}",
            rate(bytes, busy)
        ));
        // Both: the CPU passes for 90 % of the GPU's time alone, so its
        // window lies within the GPU's work.
        for kind in KINDS {
            let (mut cpu_rates, mut gpu_rates) = (Vec::new(), Vec::new());
            for _ in 0..plan.reps.max(1) {
                let before = run.busy;
                run.begin_batch(&jobs)?;
                let start = now();
                let mut moved = 0;
                let mut spent = 0;
                while spent < alone / 10 * 9 {
                    moved += buffers.pass(pool, kind);
                    spent = now().saturating_sub(start);
                }
                run.finish_batch()?;
                cpu_rates.push(rate(moved, spent));
                gpu_rates.push(rate(bytes, (run.busy - before).as_nanos() as u64));
            }
            say(format_args!(
                "bmprof mem who=both what={kind} gpu_what={what} cpu_mb_s={} gpu_mb_s={}",
                median(cpu_rates).0,
                median(gpu_rates).0
            ));
        }
    }
    empty_submissions(run, now, plan, say)
}

fn empty_submissions<D: Device>(
    run: &mut Runner<D>,
    now: &dyn Fn() -> u64,
    plan: Plan,
    say: &mut dyn FnMut(Arguments<'_>),
) -> Result<(), String> {
    let noop = load(
        "noop",
        include_bytes!("../../../tools/adreno-compiler/artifacts/noop.akp"),
    )?;
    let jobs = [Job {
        loaded: &noop,
        scalars: &[],
        groups: [1, 1, 1],
        buffers: &[],
    }];
    // Waiting by polling the fence, and by the wait ioctl (or interrupt).
    for (wait, spin) in [("poll", 10), ("sleep", 0)] {
        run.spin = Duration::from_millis(spin);
        run.batch(&jobs)?;
        let (mut submit, mut complete, mut busy) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..plan.rounds.max(1) {
            let (start, before) = (now(), run.busy);
            run.begin_batch(&jobs)?;
            let submitted = now();
            run.finish_batch()?;
            let done = now();
            submit.push(submitted.saturating_sub(start));
            complete.push(done.saturating_sub(submitted));
            busy.push((run.busy - before).as_nanos() as u64);
        }
        for (what, v) in [("submit", submit), ("wait", complete), ("gpu_busy", busy)] {
            line(what, wait, v, say);
        }
    }
    Ok(())
}

fn line(what: &str, state: &str, v: Vec<u64>, say: &mut dyn FnMut(Arguments<'_>)) {
    let n = v.len();
    let (mid, min, max) = median(v);
    say(format_args!(
        "bmprof sync what={what} state={state} n={n} median_ns={mid} min_ns={min} max_ns={max}"
    ));
}

/// A round of the worker pool with nothing to do: with the workers still
/// polling, and after 2 ms of quiet, when they sleep.
pub fn pool_rounds(
    pool: &Pool<'_>,
    now: &dyn Fn() -> u64,
    plan: Plan,
    say: &mut dyn FnMut(Arguments<'_>),
) {
    for (state, quiet) in [("warm", 0), ("idle", 2_000_000)] {
        let mut v = Vec::new();
        for _ in 0..plan.rounds.max(1) {
            let since = now();
            while now().saturating_sub(since) < quiet {
                core::hint::spin_loop();
            }
            let start = now();
            (pool.run)(pool.workers.max(1), &|t| {
                black_box(t);
            });
            v.push(now().saturating_sub(start));
        }
        line("pool_round", state, v, say);
    }
}
