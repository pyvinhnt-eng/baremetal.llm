//! Run the offline-compiled kernels of `tools/adreno-compiler` through
//! Android's KGSL driver, with the command stream the bare-metal driver
//! builds. Android only; it has never been run on a phone. See
//! `docs/phase26/REFERENCE-EXECUTION.md`.

#![cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]

mod bench;
mod gpu;
mod json;
mod limit;
#[cfg(test)]
#[path = "../../../crates/gpu-offload/tests/support/sim.rs"]
#[allow(dead_code)]
mod offload_sim;
mod reference;
mod sha256;
mod shapes;
#[cfg(test)]
mod sim;
mod suite;
mod table;
mod variants;
use gpu_runner::vectors;

use std::process::ExitCode;

const USAGE: &str =
    "usage: kgsl-run memwrite | suite [--out FILE] | probe [--out FILE] | bench [--max-clock] [--out FILE] | shapes [--max-clock] | variants [--max-clock] | limit [--max-clock]";

#[derive(Debug, PartialEq)]
enum Command {
    MemWrite,
    Suite(String),
    Probe(String),
    /// The report file, and whether `--max-clock` was given.
    Bench(String, bool),
    /// Whether `--max-clock` was given.
    Shapes(bool),
    Variants(bool),
    Limit(bool),
}

fn parse(args: &[String]) -> Result<Command, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["memwrite"] => Ok(Command::MemWrite),
        ["suite"] => Ok(Command::Suite("kgsl-suite.json".into())),
        ["suite", "--out", f] => Ok(Command::Suite(f.into())),
        ["probe"] => Ok(Command::Probe("kgsl-probe.json".into())),
        ["probe", "--out", f] => Ok(Command::Probe(f.into())),
        ["shapes"] => Ok(Command::Shapes(false)),
        ["shapes", "--max-clock"] => Ok(Command::Shapes(true)),
        ["variants"] => Ok(Command::Variants(false)),
        ["variants", "--max-clock"] => Ok(Command::Variants(true)),
        ["limit"] => Ok(Command::Limit(false)),
        ["limit", "--max-clock"] => Ok(Command::Limit(true)),
        ["bench"] => Ok(Command::Bench("kgsl-bench.json".into(), false)),
        ["bench", "--out", f] => Ok(Command::Bench(f.into(), false)),
        ["bench", "--max-clock"] => Ok(Command::Bench("kgsl-bench.json".into(), true)),
        ["bench", "--max-clock", "--out", f] => Ok(Command::Bench(f.into(), true)),
        _ => Err(USAGE.into()),
    }
}

#[cfg(target_os = "android")]
fn execute(command: Command) -> Result<bool, String> {
    let save = |path: &str, report: &json::Value| {
        std::fs::write(path, format!("{report}\n")).map_err(|e| format!("writing report: {e}"))
    };
    // A report that cannot be written is found before the GPU is used.
    if let Command::Suite(path) | Command::Probe(path) | Command::Bench(path, _) = &command {
        save(path, &json::Value::Null)?;
    }
    let dev = kgsl::device::Device::open(matches!(
        command,
        Command::Bench(_, true)
            | Command::Shapes(true)
            | Command::Variants(true)
            | Command::Limit(true)
    ))?;
    println!("chip_id {:#010x}", gpu::Device::chip_id(&dev));
    let mut run = gpu::Runner::new(dev)?;
    match command {
        Command::Shapes(max_clock) => at_clock(&mut run, max_clock, |run| {
            shapes::run(run, &shapes::phone_plan()).map(|()| true)
        }),
        Command::Limit(max_clock) => at_clock(&mut run, max_clock, |run| {
            limit::run(run, &limit::phone_plan())
        }),
        Command::Variants(max_clock) => at_clock(&mut run, max_clock, |run| {
            variants::run(run, &variants::phone_plan())
        }),
        Command::MemWrite => {
            suite::mem_write(&mut run)?;
            Ok(true)
        }
        Command::Suite(path) => {
            let outcome = suite::run(&mut run, &table::TABLE);
            save(&path, &outcome.report)?;
            Ok(outcome.passed)
        }
        Command::Probe(path) => {
            let rows = suite::probe_rows(&table::PROBES, &table::TABLE);
            let outcome = suite::probe(&mut run, &rows);
            save(&path, &outcome.report)?;
            Ok(outcome.passed)
        }
        Command::Bench(path, max_clock) => {
            let outcome = bench::run_at(&mut run, &table::TABLE, &bench::Plan::PHONE, max_clock)?;
            save(&path, &outcome.report)?;
            Ok(outcome.passed)
        }
    }
}

/// `work`, with the highest GPU power level requested for our context if
/// `max_clock`, released on every way out, as in `bench`.
#[cfg(target_os = "android")]
fn at_clock<D: gpu::Device>(
    run: &mut gpu::Runner<D>,
    max_clock: bool,
    work: impl FnOnce(&mut gpu::Runner<D>) -> Result<bool, String>,
) -> Result<bool, String> {
    if max_clock {
        if let Err(e) = run.dev.max_clock(true) {
            let _ = run.dev.max_clock(false);
            return Err(format!("--max-clock refused, nothing was run: {e}"));
        }
    }
    let result = work(run);
    if max_clock {
        run.dev.max_clock(false)?;
    }
    result
}

#[cfg(not(target_os = "android"))]
fn execute(_: Command) -> Result<bool, String> {
    Err("kgsl-run runs on Android only (aarch64-linux-android)".into())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // 0: passed. 1: the GPU failed a check or the run stopped. 2: not run.
    match parse(&args).and_then(execute) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("kgsl-run: {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands() {
        let p = |s: &[&str]| parse(&s.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(p(&["suite"]), Ok(Command::Suite("kgsl-suite.json".into())));
        assert_eq!(
            p(&["bench", "--out", "x"]),
            Ok(Command::Bench("x".into(), false))
        );
        assert_eq!(
            p(&["bench", "--max-clock", "--out", "x"]),
            Ok(Command::Bench("x".into(), true))
        );
        assert_eq!(p(&["variants", "--max-clock"]), Ok(Command::Variants(true)));
        // The option is bench's, shapes' and variants' alone.
        assert!(p(&["suite", "--max-clock"]).is_err());
        assert!(p(&[]).is_err());
        assert!(p(&["add", "meta", "shader.bin", "4"]).is_err());
    }
}
