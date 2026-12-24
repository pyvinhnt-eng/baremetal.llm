//! `bmllm profile-mem`: `gpu_offload::membench` on this system, the GPU's part
//! through KGSL (Android). `docs/phase27/PROFILING.md`.

use gpu_offload::membench::{self, Plan, Pool};
use platform_api::{Clock, WorkerPool};
use platform_hosted::gpu::GpuOptions;
use platform_hosted::{HostClock, ThreadPool};

pub fn run(gpu: &GpuOptions, workers: Option<usize>) -> Result<(), String> {
    // Fast cores and one worker each, as a run would have them.
    let workers = gpu.place(cfg!(target_os = "android"), workers);
    let pool = ThreadPool::new(workers);
    let dispatch = |n: usize, f: &(dyn Fn(usize) + Sync)| pool.run(n, f);
    let pool = Pool {
        workers,
        run: &dispatch,
    };
    let clock = HostClock::new();
    let now = || clock.now_ns();
    let plan = Plan::default();
    let mut say = |line: std::fmt::Arguments<'_>| println!("{line}");
    say(format_args!(
        "bmprof run system={} backend=membench workers={workers}",
        std::env::consts::OS
    ));
    membench::cpu(&pool, &now, plan, &mut say)?;
    membench::pool_rounds(&pool, &now, plan, &mut say);
    gpu_part(gpu.max_clock, &pool, &now, plan, &mut say)
}

#[cfg(all(unix, target_pointer_width = "64"))]
fn gpu_part(
    max_clock: bool,
    pool: &Pool<'_>,
    now: &dyn Fn() -> u64,
    plan: Plan,
    say: &mut dyn FnMut(std::fmt::Arguments<'_>),
) -> Result<(), String> {
    use kgsl::device::Device;
    use kgsl::gpu::Device as _;

    let opened = Device::open(max_clock)
        .and_then(|dev| kgsl::gpu::Runner::new(dev).map_err(|e| e.to_string()));
    let mut runner = match opened {
        Ok(r) => r,
        Err(e) => {
            eprintln!("profile-mem: no GPU part: {e}");
            return Ok(());
        }
    };
    if max_clock {
        runner.dev.max_clock(true).map_err(|e| e.to_string())?;
    }
    let done = membench::gpu(&mut runner, pool, now, plan, say);
    if max_clock {
        let _ = runner.dev.max_clock(false);
    }
    done
}

#[cfg(not(all(unix, target_pointer_width = "64")))]
fn gpu_part(
    _: bool,
    _: &Pool<'_>,
    _: &dyn Fn() -> u64,
    _: Plan,
    _: &mut dyn FnMut(std::fmt::Arguments<'_>),
) -> Result<(), String> {
    Ok(())
}
