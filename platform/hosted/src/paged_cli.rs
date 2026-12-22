//! Dedicated counting-allocator wrapper for `bmllm paged-bench` (Phase 20F).
//! The main `bmllm` binary already installs its own global allocator in
//! `bench.rs` (owned by another workstream), so this second bin installs a
//! counting allocator over `System` and reports process peak heap around the
//! same streaming demo.

use benchmark::alloc_counter::CountingAlloc;
use std::process::ExitCode;

#[global_allocator]
static ALLOC: CountingAlloc<std::alloc::System> = CountingAlloc::new(std::alloc::System);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ALLOC.reset_peak();
    let result = if args.first().map(String::as_str) == Some("run") {
        platform_hosted::paged::run_paged_infer_cli(&args[1..])
    } else {
        platform_hosted::paged::run_cli(&args)
    };
    let peak = ALLOC.peak_bytes();
    let live = ALLOC.live_bytes();
    match result {
        Ok(()) => {
            println!(
                "counting_allocator: peak_heap_bytes={peak} live_heap_bytes_at_exit={live} alloc_calls={}",
                ALLOC.alloc_calls()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("bmllm paged-bench: {e}");
            ExitCode::from(2)
        }
    }
}
