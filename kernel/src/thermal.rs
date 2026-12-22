//! Shared kernel glue for the fail-closed `benchmark::thermal_guard`.
//!
//! Every inference mode (`infer`, `chat`, `bench`, `soak`, and the TUI owned
//! by another workstream) builds its guard here so the policy, the refusal
//! line and the stop line are identical:
//!
//! * `BMLLM: THERMAL REFUSED mode=<m> reason=<r> ...`
//! * `BMLLM: THERMAL STOP mode=<m> reason=<r> temp=<mC|N/A>`
//!
//! TUI usage (Agent E): `let mut g = thermal::begin(platform, "tui", tokens,
//! 0)?;` then `g.check_now()` once per loop/token (or pass `&mut g` as the
//! `StepHook`) and call `g.note_token()` per generated token. Stop on `false`
//! and call `thermal::finish(&mut g, "tui")` to log the outcome. Keep a guard
//! from `new_guard` and use `admit` each turn to enforce cooldown across turns.

use crate::board::KernelPlatform;
use benchmark::thermal_guard::{policy_for_bootargs, ThermalGuard, ThermalState};
use core::fmt;

pub fn new_guard(platform: &KernelPlatform) -> ThermalGuard<'_> {
    let policy = policy_for_bootargs(platform.bootargs());
    let guard = ThermalGuard::new(policy, platform.thermal, &platform.clock);
    #[cfg(feature = "alioth")]
    let guard = {
        let mut guard = guard;
        guard.set_state_observer(crate::board::cpufreq::set_guard_state);
        guard
    };
    guard
}

/// Admits one run, preserving any prior cooldown or sensor fault.
pub fn admit(guard: &mut ThermalGuard<'_>, mode: &str, tokens: usize, max_ns: u64) -> bool {
    #[cfg(feature = "alioth")]
    crate::board::cpufreq::run_starting();
    let policy = guard.policy();
    match guard.begin_now(tokens, max_ns) {
        Ok(()) => {
            println!(
                "BMLLM: THERMAL ok mode={} state={} reason={} no_sensor_policy={} temp={}",
                mode,
                guard.state().as_str(),
                guard.reason(),
                policy.no_sensor.as_str(),
                Temp(guard.last_temperature_mc())
            );
            true
        }
        Err(refusal) => {
            println!(
                "BMLLM: THERMAL REFUSED mode={} reason={} state={} temp={} no_sensor_policy={}",
                mode,
                refusal.reason(),
                guard.state().as_str(),
                Temp(guard.last_temperature_mc()),
                policy.no_sensor.as_str()
            );
            if guard.state() == ThermalState::EmergencyStop {
                guard.finish_now();
            }
            false
        }
    }
}

pub fn begin<'a>(
    platform: &'a KernelPlatform,
    mode: &str,
    tokens: usize,
    max_ns: u64,
) -> Option<ThermalGuard<'a>> {
    let mut guard = new_guard(platform);
    admit(&mut guard, mode, tokens, max_ns).then_some(guard)
}

struct Temp(Option<i32>);

impl fmt::Display for Temp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(value) => value.fmt(f),
            None => f.write_str("N/A"),
        }
    }
}

/// Prints the uniform stop line.
pub fn report_stop(guard: &ThermalGuard<'_>, mode: &str) {
    let (reason, temp) = guard.stop_fields();
    println!(
        "BMLLM: THERMAL STOP reason={} temp={} state={} mode={}",
        reason.map(|r| r.as_str()).unwrap_or("Unknown"),
        Temp(temp),
        guard.state().as_str(),
        mode
    );
}

/// Logs a thermal stop if present, ends the run, and records telemetry.
pub fn finish(guard: &mut ThermalGuard<'_>, mode: &str) {
    if guard.is_halted() {
        report_stop(guard, mode);
    }
    guard.finish_now();
    let t = guard.telemetry();
    println!(
        "BMLLM: THERMAL summary mode={} last={} min={} max={} samples={} invalid={} throttle_events={} termination={}",
        mode,
        Temp(t.last_temp_mc),
        Temp(t.min_temp_mc),
        Temp(t.max_temp_mc),
        t.samples,
        t.invalid,
        t.throttle_events,
        t.termination.map(|r| r.as_str()).unwrap_or("none")
    );
}
