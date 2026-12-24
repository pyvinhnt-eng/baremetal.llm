//! Opt-in brake: the recoverable step before a `RapidRise` emergency stop
//! (Phase 25B). The state machine lives in [`crate::thermal_guard`]; this file
//! holds the constants, the platform interface and the run state.
//!
//! A guard without [`BrakeHooks`] (the default) stops on `RapidRise` exactly
//! as before. The evidence for every constant is in
//! `docs/phase25/THERMAL.md`.

use crate::thermal_guard::cpufreq_policy::{RAMP_DOWN_AT_MC, RAMP_UP_BELOW_MC};
use crate::thermal_guard::DEFAULT_WARN_MILLICELSIUS;

/// The clock must read back low within this long (four 0.5 s cpufreq ticks).
pub const BRAKE_CONFIRM_NS: u64 = 2_000_000_000;
/// Stop when the temperature rises this far above the brake-entry reading.
pub const BRAKE_OVERSHOOT_MC: i32 = 3_000;
/// Stop when no flat window was seen this long after brake entry.
pub const BRAKE_SETTLE_NS: u64 = 6_000_000_000;
/// Length of a flat or falling window.
pub const BRAKE_FLAT_NS: u64 = 3_000_000_000;
/// Rise above the window's low point that still counts as flat.
pub const BRAKE_FLAT_TOLERANCE_MC: i32 = 500;
/// The clock steps up only once the chip is this far below the entry reading.
pub const BRAKE_HYSTERESIS_MC: i32 = 1_000;
/// Brakes per run; the next rapid rise stops the run.
pub const BRAKE_MAX_PER_RUN: u32 = 3;
/// Time between two upward row steps during recovery.
pub const BRAKE_STEP_NS: u64 = 1_000_000_000;
/// Sensor poll interval while holding the brake.
pub const BRAKE_POLL_NS: u64 = 250_000_000;
/// Row cap value that means "no cap".
pub const NO_CAP: u32 = u32::MAX;

/// The tunable bounds. Platforms use [`BrakeLimits::DEFAULT`]; the separate
/// fields let tests show that each stop condition is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrakeLimits {
    pub confirm_ns: u64,
    pub overshoot_mc: i32,
    pub settle_ns: u64,
    pub flat_ns: u64,
    pub flat_tolerance_mc: i32,
    pub hysteresis_mc: i32,
    pub max_per_run: u32,
    pub step_ns: u64,
    /// Flat window that starts recovery. `flat_ns` still drives the
    /// [`Self::settle_ns`] stop.
    pub recover_flat_ns: u64,
    /// Row cap the recovery starts from (the clock policy still climbs one
    /// row per tick).
    pub resume_row: u32,
    /// The resume row applies only below this temperature; a warm chip
    /// starts its recovery from row 0.
    pub resume_below_mc: i32,
    /// No upward step at or above this temperature (never above the 60 C
    /// warn band).
    pub climb_below_mc: i32,
    /// Rows added per step.
    pub step_rows: u32,
    /// Recovery steps up only below this rise over the guard window.
    pub up_below_mc: i32,
    /// Recovery steps down from this rise over the guard window.
    pub down_at_mc: i32,
    /// Recovery also steps down, one row per [`Self::cool_step_ns`], at or
    /// above this temperature. Without it a recovery that cannot climb (60 C
    /// and up) can creep to the 65 C stop at a fixed row.
    pub cool_from_mc: i32,
    pub cool_step_ns: u64,
}

impl BrakeLimits {
    pub const DEFAULT: Self = Self {
        confirm_ns: BRAKE_CONFIRM_NS,
        overshoot_mc: BRAKE_OVERSHOOT_MC,
        settle_ns: BRAKE_SETTLE_NS,
        flat_ns: BRAKE_FLAT_NS,
        flat_tolerance_mc: BRAKE_FLAT_TOLERANCE_MC,
        hysteresis_mc: BRAKE_HYSTERESIS_MC,
        max_per_run: BRAKE_MAX_PER_RUN,
        step_ns: BRAKE_STEP_NS,
        recover_flat_ns: BRAKE_FLAT_NS,
        resume_row: 0,
        resume_below_mc: DEFAULT_WARN_MILLICELSIUS,
        climb_below_mc: DEFAULT_WARN_MILLICELSIUS,
        step_rows: 1,
        up_below_mc: RAMP_UP_BELOW_MC,
        down_at_mc: RAMP_DOWN_AT_MC,
        cool_from_mc: i32::MAX,
        cool_step_ns: 5_000_000_000,
    };

    /// What the platform runs (Phase 25B step 2). Only the recovery path
    /// differs from [`Self::DEFAULT`]: every stop bound is the same.
    pub const FAST: Self = Self {
        recover_flat_ns: 500_000_000,
        resume_row: 5,
        resume_below_mc: 55_000,
        climb_below_mc: DEFAULT_WARN_MILLICELSIUS,
        up_below_mc: 6_000,
        down_at_mc: 7_000,
        cool_from_mc: 63_000,
        ..Self::DEFAULT
    };
}

/// What the platform can say about its clocks right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockReadback {
    /// Clocks are not under this kernel's control, or a write did not stick.
    Uncontrolled,
    Controlled {
        /// Every CPU cluster was requested at its lowest row and the hardware
        /// reports it running no faster than that row.
        low: bool,
        /// Highest target row of any CPU cluster; recovery ends there.
        top_row: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrakeEventKind {
    Engaged,
    Confirmed,
    Recovering,
    Released,
}

/// Reported at most once per kind per brake, so logging is bounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrakeEvent {
    pub kind: BrakeEventKind,
    pub temp_mc: i32,
    /// Row cap in force after the event.
    pub row_cap: u32,
}

/// Platform interface. Installing it is the opt-in.
#[derive(Clone, Copy, Debug)]
pub struct BrakeHooks {
    pub readback: fn() -> ClockReadback,
    /// Upper bound on the CPU LUT row ([`NO_CAP`] releases it).
    pub set_row_cap: fn(u32),
    pub event: fn(BrakeEvent),
    pub limits: BrakeLimits,
}

/// State of one active brake.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Brake {
    pub recovering: bool,
    pub entry_ns: u64,
    pub entry_mc: i32,
    pub confirmed: bool,
    pub settled: bool,
    pub flat_since_ns: u64,
    pub flat_low_mc: i32,
    pub row_cap: u32,
    pub last_step_ns: u64,
}

impl Brake {
    pub(crate) fn new(now_ns: u64, temp_mc: i32) -> Self {
        Self {
            recovering: false,
            entry_ns: now_ns,
            entry_mc: temp_mc,
            confirmed: false,
            settled: false,
            flat_since_ns: now_ns,
            flat_low_mc: temp_mc,
            row_cap: 0,
            last_step_ns: now_ns,
        }
    }
}

#[cfg(test)]
#[path = "brake_tests.rs"]
mod tests;
