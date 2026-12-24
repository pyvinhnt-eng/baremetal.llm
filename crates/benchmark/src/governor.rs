//! Pure, allocation-free CPU workload governor (Phase 22 E1).
//!
//! The governor is a proposal-only companion to [`crate::thermal_guard`] and
//! its `cpufreq_policy` module. It never programs a register: every tick it
//! returns an upper bound (`row_cap`) on the CPU LUT row and whether the fast
//! memory clock is wanted. The platform keeps the final authority:
//!
//! ```text
//! final_row = min(governor.row_cap, cpufreq_policy row)
//! ```
//!
//! A sensor error, implausible reading, guard stop or fault always forces row
//! 0 and releases fast memory immediately. The governor can only lower the
//! policy's row, never raise it, hide an error, or delay a stop.
//!
//! Temperature history is kept across runs and idle gaps. A short turn after
//! an idle window known to be flat may start at [`ROW_SHORT_JUMP`]; every
//! other start climbs one row at a time. A chip with no history is unknown,
//! not flat. The jump is small because the phone's guard stopped runs that
//! started directly at row 10 (phase21-hardware/2026-12-19-memclk).

use crate::thermal_guard::cpufreq_policy::{LUT_ROWS, RAMP_UP_BELOW_MC};
use crate::thermal_guard::{
    SensorError, ThermalState, DEFAULT_MAX_MILLICELSIUS, DEFAULT_MAX_RISE_MILLICELSIUS,
    DEFAULT_MAX_VALID_MILLICELSIUS, DEFAULT_MIN_VALID_MILLICELSIUS,
    DEFAULT_RESUME_BELOW_MILLICELSIUS, DEFAULT_RISE_WINDOW_NS, DEFAULT_THROTTLE_MILLICELSIUS,
    DEFAULT_WARN_MILLICELSIUS,
};

/// Cadence of governor ticks (0.5 s, the cpufreq timer tick).
pub const TICK_NS: u64 = 500_000_000;

/// Number of history samples needed to cover the guard's rise window at the
/// default 0.5 s tick cadence, including both endpoints.
const HISTORY_LEN: usize = (DEFAULT_RISE_WINDOW_NS / TICK_NS) as usize + 1;

/// Base row cap per phase. These are upper bounds, never requests.
pub const ROW_IDLE: u32 = 2;
pub const ROW_COOLDOWN: u32 = ROW_IDLE;
/// Highest row a short turn may start at without climbing.
pub const ROW_SHORT_JUMP: u32 = 5;
/// Ceiling of a short interactive turn on a cool chip.
pub const ROW_SHORT_START: u32 = 16;
/// Ceiling of a short interactive turn on a warm chip.
pub const ROW_SHORT_WARM: u32 = 12;
pub const ROW_PREFILL: u32 = 30;
pub const ROW_DECODE: u32 = 24;
pub const ROW_SUSTAINED: u32 = 20;
/// Temperature-band caps. Boundaries use the guard's own constants.
pub const ROW_WARN_CAP: u32 = 8;
pub const ROW_THROTTLE_CAP: u32 = 4;
/// Rise-band caps, decreasing before the guard's 8 C in 10 s stop.
pub const ROW_RISE_FLAT_CAP: u32 = 14;
pub const ROW_RISE_MID_CAP: u32 = 10;
pub const ROW_RISE_SOFT_CAP: u32 = 4;
pub const ROW_STOP: u32 = 0;

/// Rise bands derived from the guard's limit, never copied as literals.
/// `RISE_SOFT` leaves a quarter of the guard limit as margin.
pub const RISE_FLAT_MILLICELSIUS: i32 = DEFAULT_MAX_RISE_MILLICELSIUS / 4;
pub const RISE_MID_MILLICELSIUS: i32 = DEFAULT_MAX_RISE_MILLICELSIUS / 2;
pub const RISE_SOFT_MILLICELSIUS: i32 =
    DEFAULT_MAX_RISE_MILLICELSIUS - DEFAULT_MAX_RISE_MILLICELSIUS / 4;

/// Maximum time fast memory stays requested after leaving an active phase.
pub const FAST_MEMORY_HOLD_NS: u64 = 2_000_000_000;

/// Measured bandwidth demand at which fast memory is wanted (MB/s).
pub const FAST_MEMORY_DEMAND_MB_S: u32 = 6_000;
/// Measured memory utilization at which fast memory is wanted (per mille).
pub const FAST_MEMORY_UTILIZATION_PERMILLE: u16 = 700;
/// Upward slew: at most one LUT row per governor tick, and none while the
/// rise is at least `RAMP_UP_BELOW_MC`.
pub const UP_STEP_ROWS: u32 = 1;

const _: () = {
    assert!(ROW_SHORT_START < LUT_ROWS as u32);
    assert!(ROW_RISE_FLAT_CAP < LUT_ROWS as u32);
    assert!(RISE_FLAT_MILLICELSIUS < RISE_SOFT_MILLICELSIUS);
    assert!(RISE_SOFT_MILLICELSIUS < DEFAULT_MAX_RISE_MILLICELSIUS);
};

/// Workload phase supplied by the mode. The governor may downgrade it to
/// `SensorFault` or `EmergencyStop`; it never upgrades a terminal phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    /// No inference: low row, fast memory released after a bounded hold.
    Idle,
    /// Short interactive turn: medium row when cool and flat, lower when warm.
    ShortInteractive,
    /// Prompt prefill: highest active row cap, still thermal/rise limited.
    Prefill,
    /// Token decode: medium-high row cap, fast memory if measured demand asks.
    Decode,
    /// Long sustained load: moderate row cap, tracks slow body heat.
    Sustained,
    /// Guard cool-down: low row, fast memory released after a bounded hold.
    Cooldown,
    /// Sensor error, implausible reading or latched fault: row 0, no fast
    /// memory, until [`Governor::clear_fault`].
    SensorFault,
    /// Over-temperature or guard stop: row 0, no fast memory.
    EmergencyStop,
    /// Reading, verifying and unpacking a model. No row cap of its own: the
    /// policy row, under the same temperature and rise caps as any load. What
    /// it did to the temperature does not count against the run that follows.
    Loading,
}

impl Phase {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::ShortInteractive => "ShortInteractive",
            Self::Prefill => "Prefill",
            Self::Decode => "Decode",
            Self::Sustained => "Sustained",
            Self::Cooldown => "Cooldown",
            Self::SensorFault => "SensorFault",
            Self::EmergencyStop => "EmergencyStop",
            Self::Loading => "Loading",
        }
    }

    pub const fn is_active(self) -> bool {
        matches!(
            self,
            Self::ShortInteractive | Self::Prefill | Self::Decode | Self::Sustained | Self::Loading
        )
    }
}

/// The values Phase 25B step 2 tuned. [`GovernorTuning::PHASE22`] is the
/// original behaviour; neither touches a guard limit, and the governor can
/// still only lower the policy's row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GovernorTuning {
    /// Cap while idle or cooling down, and so the row a turn starts from:
    /// the first `(below temperature, row)` that matches, else
    /// `hot_idle_row`. A warm chip must start low, because the onset jump of a
    /// high row could carry it past the 65 C brake ceiling.
    pub idle_rows: [(i32, u32); 2],
    pub hot_idle_row: u32,
    /// Rise ignores samples taken before this long after a load begins: the
    /// die jumps several degrees at once at any load.
    pub onset_ns: u64,
    /// Rise bands `(projected rise, cap)`, highest first.
    pub rise_caps: [(i32, u32); 3],
    /// No upward step at or above this projected rise.
    pub up_below_mc: i32,
    /// Upward rows per tick.
    pub up_rows: u32,
    /// An extra `(temperature, cap)` below the throttle band, so a long run
    /// settles instead of climbing into it.
    pub settle_cap: (i32, u32),
}

impl GovernorTuning {
    pub const PHASE22: Self = Self {
        idle_rows: [(i32::MAX, ROW_IDLE), (i32::MAX, ROW_IDLE)],
        hot_idle_row: ROW_IDLE,
        onset_ns: 0,
        rise_caps: [
            (RISE_SOFT_MILLICELSIUS, ROW_RISE_SOFT_CAP),
            (RISE_MID_MILLICELSIUS, ROW_RISE_MID_CAP),
            (RISE_FLAT_MILLICELSIUS, ROW_RISE_FLAT_CAP),
        ],
        up_below_mc: RAMP_UP_BELOW_MC,
        up_rows: UP_STEP_ROWS,
        settle_cap: (i32::MAX, LUT_ROWS as u32 - 1),
    };
    pub const TUNED: Self = Self {
        idle_rows: [(45_000, LUT_ROWS as u32 - 1), (52_000, ROW_IDLE)],
        hot_idle_row: ROW_STOP,
        onset_ns: 1_000_000_000,
        rise_caps: [(7_500, 6), (7_000, 8), (6_500, 10)],
        up_below_mc: 6_500,
        up_rows: UP_STEP_ROWS,
        settle_cap: (62_000, 6),
    };
}

/// Inputs for one 0.5 s governor tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickInput {
    /// Monotonic timestamp in nanoseconds.
    pub now_ns: u64,
    /// Plausible temperature in milli-Celsius, or a sensor error.
    pub sample: Result<i32, SensorError>,
    /// Current state reported by the real `ThermalGuard`.
    pub guard_state: ThermalState,
    /// Phase requested by the running mode.
    pub phase: Phase,
    /// Measured memory bandwidth demand in MB/s. `None` means unknown; no
    /// value is assumed.
    pub bandwidth_demand_mb_s: Option<u32>,
    /// Measured memory utilization in per mille (0..=1000). `None` means
    /// unknown; no value is assumed.
    pub utilization_permille: Option<u16>,
}

/// The governor's proposal for one tick. Always an upper bound only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GovernorProposal {
    /// Upper bound on the CPU LUT row (0 = lowest). Never above `LUT_ROWS - 1`.
    pub row_cap: u32,
    /// Whether the fast memory clock is wanted on this tick.
    pub fast_memory: bool,
    /// Effective phase after fault/stop/guard downgrades.
    pub phase: Phase,
    /// Current rise over the guard window (milli-Celsius), 0 when invalid.
    pub rise_millicelsius: i32,
    /// Rise projected for the next tick (rise plus positive last step).
    pub projected_rise_millicelsius: i32,
}

/// Pure workload governor. Contains fixed-size state only; no allocation.
#[derive(Clone, Debug)]
pub struct Governor {
    history: [Option<(u64, i32)>; HISTORY_LEN],
    next: usize,
    last_temp: Option<i32>,
    last_valid_ns: Option<u64>,
    cap: u32,
    last_phase: Option<Phase>,
    fault_latched: bool,
    last_fast_ns: Option<u64>,
    tuning: GovernorTuning,
    /// Samples older than this do not count towards the rise.
    rise_from_ns: u64,
}

impl Default for Governor {
    fn default() -> Self {
        Self::new()
    }
}

impl Governor {
    /// The governor the platform runs.
    pub const fn tuned() -> Self {
        Self::with_tuning(GovernorTuning::TUNED)
    }

    pub const fn new() -> Self {
        Self::with_tuning(GovernorTuning::PHASE22)
    }

    pub const fn with_tuning(tuning: GovernorTuning) -> Self {
        Self {
            tuning,
            rise_from_ns: 0,
            history: [None; HISTORY_LEN],
            next: 0,
            last_temp: None,
            last_valid_ns: None,
            cap: 0,
            last_phase: None,
            fault_latched: false,
            last_fast_ns: None,
        }
    }

    /// Current internal cap (the last returned `row_cap`).
    pub const fn row_cap(&self) -> u32 {
        self.cap
    }

    /// True while a sensor fault is latched. Row 0 is forced until
    /// [`Governor::clear_fault`] is called.
    pub const fn fault_latched(&self) -> bool {
        self.fault_latched
    }

    /// Clears a latched sensor fault after the platform has independently
    /// reset the guard. Temperature history is kept, so a hot chip is still
    /// recognised as hot; the next plausible tick ramps from row 0.
    pub fn clear_fault(&mut self) {
        self.fault_latched = false;
    }

    fn plausible(mc: i32) -> bool {
        (DEFAULT_MIN_VALID_MILLICELSIUS..=DEFAULT_MAX_VALID_MILLICELSIUS).contains(&mc)
    }

    /// Returns the rise, projected rise, span and age of the oldest sample,
    /// all within the guard's window.
    fn record_history(&mut self, now_ns: u64, temp_mc: i32) -> (i32, i32, i32, u64) {
        self.history[self.next] = Some((now_ns, temp_mc));
        self.next = (self.next + 1) % HISTORY_LEN;
        let mut min = temp_mc;
        let mut max = temp_mc;
        let mut covered_ns = 0;
        for entry in self.history.iter().flatten() {
            let (at_ns, mc) = *entry;
            let age = now_ns.saturating_sub(at_ns);
            if age <= DEFAULT_RISE_WINDOW_NS && at_ns >= self.rise_from_ns.min(now_ns) {
                covered_ns = covered_ns.max(age);
                min = min.min(mc);
                max = max.max(mc);
            }
        }
        let delta = match (self.last_temp, self.last_valid_ns) {
            (Some(prev), Some(prev_ns))
                if now_ns.saturating_sub(prev_ns) <= DEFAULT_RISE_WINDOW_NS =>
            {
                temp_mc.saturating_sub(prev).max(0)
            }
            _ => 0,
        };
        self.last_temp = Some(temp_mc);
        self.last_valid_ns = Some(now_ns);
        let rise = temp_mc.saturating_sub(min);
        let projected = rise.saturating_add(delta);
        (rise, projected, max - min, covered_ns)
    }

    fn latch_fault(&mut self) -> GovernorProposal {
        self.fault_latched = true;
        self.cap = ROW_STOP;
        self.last_phase = Some(Phase::SensorFault);
        self.last_fast_ns = None;
        GovernorProposal {
            row_cap: ROW_STOP,
            fast_memory: false,
            phase: Phase::SensorFault,
            rise_millicelsius: 0,
            projected_rise_millicelsius: 0,
        }
    }

    /// Evaluates one tick. Never raises a policy limit and never hides an
    /// error: an invalid sample always latches `SensorFault` with row 0.
    pub fn tick(&mut self, input: TickInput) -> GovernorProposal {
        let TickInput {
            now_ns,
            sample,
            guard_state,
            phase,
            bandwidth_demand_mb_s,
            utilization_permille,
        } = input;

        if self.fault_latched
            || phase == Phase::SensorFault
            || guard_state == ThermalState::SensorFault
        {
            return self.latch_fault();
        }
        let temp_mc = match sample {
            Ok(mc) if Self::plausible(mc) => mc,
            _ => return self.latch_fault(),
        };

        // A run that follows loading is a new load, with or without an idle
        // tick between them.
        let new_load = self.last_phase.is_none_or(|last| {
            !last.is_active() || (last == Phase::Loading && phase != Phase::Loading)
        });
        if self.tuning.onset_ns > 0 && phase.is_active() && new_load {
            self.rise_from_ns = now_ns.saturating_add(self.tuning.onset_ns);
        }
        // During the onset itself there is no earlier sample to compare with.
        if now_ns < self.rise_from_ns {
            self.last_temp = None;
        }
        let (rise, projected, span, covered_ns) = self.record_history(now_ns, temp_mc);

        if phase == Phase::EmergencyStop
            || guard_state == ThermalState::EmergencyStop
            || temp_mc >= DEFAULT_MAX_MILLICELSIUS
        {
            self.cap = ROW_STOP;
            self.last_phase = Some(Phase::EmergencyStop);
            self.last_fast_ns = None;
            return GovernorProposal {
                row_cap: ROW_STOP,
                fast_memory: false,
                phase: Phase::EmergencyStop,
                rise_millicelsius: rise,
                projected_rise_millicelsius: projected,
            };
        }

        let effective_phase = if guard_state == ThermalState::Cooldown || phase == Phase::Cooldown {
            Phase::Cooldown
        } else {
            phase
        };
        let previous_phase = self.last_phase;
        self.last_phase = Some(effective_phase);

        if matches!(effective_phase, Phase::Idle | Phase::Cooldown) {
            self.cap = self
                .tuning
                .idle_rows
                .iter()
                .find(|&&(below_mc, _)| temp_mc < below_mc)
                .map_or(self.tuning.hot_idle_row, |&(_, row)| row);
            let hot =
                temp_mc >= DEFAULT_THROTTLE_MILLICELSIUS || guard_state == ThermalState::Throttled;
            let held = !hot
                && self
                    .last_fast_ns
                    .is_some_and(|at| now_ns.saturating_sub(at) <= FAST_MEMORY_HOLD_NS);
            if !held {
                self.last_fast_ns = None;
            }
            return GovernorProposal {
                row_cap: self.cap,
                fast_memory: held,
                phase: effective_phase,
                rise_millicelsius: rise,
                projected_rise_millicelsius: projected,
            };
        }

        // Thermal and rise limits. These only ever lower a phase base cap.
        let mut limit = LUT_ROWS as u32 - 1;
        if temp_mc >= DEFAULT_THROTTLE_MILLICELSIUS || guard_state == ThermalState::Throttled {
            limit = limit.min(ROW_THROTTLE_CAP);
        } else if temp_mc >= DEFAULT_WARN_MILLICELSIUS || guard_state == ThermalState::Warning {
            limit = limit.min(ROW_WARN_CAP);
        }
        if temp_mc >= self.tuning.settle_cap.0 {
            limit = limit.min(self.tuning.settle_cap.1);
        }
        if let Some(&(_, cap)) = self
            .tuning
            .rise_caps
            .iter()
            .find(|&&(rise_mc, _)| projected >= rise_mc)
        {
            limit = limit.min(cap);
        }

        let flat = covered_ns + 2 * TICK_NS >= DEFAULT_RISE_WINDOW_NS
            && span <= RISE_FLAT_MILLICELSIUS
            && projected <= RISE_FLAT_MILLICELSIUS;
        let cool = temp_mc <= DEFAULT_RESUME_BELOW_MILLICELSIUS;
        let phase_base = match effective_phase {
            Phase::ShortInteractive => {
                if cool {
                    ROW_SHORT_START
                } else {
                    ROW_SHORT_WARM
                }
            }
            Phase::Prefill => ROW_PREFILL,
            Phase::Decode => ROW_DECODE,
            Phase::Sustained => ROW_SUSTAINED,
            Phase::Loading => LUT_ROWS as u32 - 1,
            Phase::Idle | Phase::Cooldown | Phase::SensorFault | Phase::EmergencyStop => ROW_IDLE,
        };
        let desired = phase_base.min(limit);

        let new_short_turn =
            effective_phase == Phase::ShortInteractive && previous_phase == Some(Phase::Idle);
        if desired <= self.cap {
            self.cap = desired;
        } else if new_short_turn && flat {
            self.cap = desired.min(ROW_SHORT_JUMP.max(self.cap));
        } else if projected < self.tuning.up_below_mc {
            self.cap = self.cap.saturating_add(self.tuning.up_rows).min(desired);
        }
        if self.cap > limit {
            self.cap = limit;
        }

        let fast_wanted = temp_mc < DEFAULT_THROTTLE_MILLICELSIUS
            && guard_state != ThermalState::Throttled
            && (bandwidth_demand_mb_s.is_some_and(|mb_s| mb_s >= FAST_MEMORY_DEMAND_MB_S)
                || utilization_permille.is_some_and(|u| u >= FAST_MEMORY_UTILIZATION_PERMILLE));
        if fast_wanted {
            self.last_fast_ns = Some(now_ns);
        }

        GovernorProposal {
            row_cap: self.cap,
            fast_memory: fast_wanted,
            phase: effective_phase,
            rise_millicelsius: rise,
            projected_rise_millicelsius: projected,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::thermal_guard::cpufreq_policy::{
        decide_with_guard_state, FreqDecision, FreqReason, RiseRamp, LUT_ROWS,
    };
    use crate::thermal_guard::{
        SensorError, ThermalGuard, ThermalPolicy, ThermalReason, ThermalState,
    };
    use alloc::vec::Vec;
    use core::cell::Cell;
    use platform_api::{Clock, ThermalSensor};
    extern crate std;
    use std::println;

    struct MockClock {
        now: Cell<u64>,
    }

    impl MockClock {
        fn new(now: u64) -> Self {
            Self {
                now: Cell::new(now),
            }
        }
        fn set(&self, now: u64) {
            self.now.set(now);
        }
    }

    impl Clock for MockClock {
        fn now_ns(&self) -> u64 {
            self.now.get()
        }
    }

    struct MockSensor {
        value: Cell<Option<i32>>,
    }

    impl MockSensor {
        fn new(value: Option<i32>) -> Self {
            Self {
                value: Cell::new(value),
            }
        }
        fn set(&self, value: Option<i32>) {
            self.value.set(value);
        }
    }

    impl ThermalSensor for MockSensor {
        fn read_millicelsius(&self) -> Option<i32> {
            self.value.get()
        }
    }

    const TARGET_ROW: u32 = (LUT_ROWS - 1) as u32;

    /// Deterministic simulated chip: one fast die node and one slow body node.
    ///
    /// Constants are fitted by hand to two phone results: a fixed row 10 is
    /// stopped by the rapid-rise rule (2026-12-19-memclk), and row 10 reached
    /// through `RiseRamp` runs 10 minutes near 65 C (phase21 REPORT).
    /// Assumptions (not hardware data): ambient 30 C; power is a linear
    /// function of LUT row; first-order RC heat flow die -> body -> ambient;
    /// the temperature sensor reads the die node, rounded to mC. There is no
    /// voltage/leakage nonlinearity, no fan, and no board gradient. Results
    /// are SIMULATED and must not be presented as hardware measurements.
    #[derive(Clone, Debug)]
    pub(crate) struct SimChip {
        pub(crate) die_mc: f64,
        body_mc: f64,
        pub(crate) dissipation_scale: f64,
    }

    impl SimChip {
        const AMBIENT_MC: f64 = 30_000.0;
        const C_DIE_J_PER_K: f64 = 1.2;
        const C_BODY_J_PER_K: f64 = 15.0;
        const G_DIE_BODY_W_PER_K: f64 = 1.0;
        const G_BODY_AMBIENT_W_PER_K: f64 = 0.4;
        const BASE_POWER_W: f64 = 0.8;
        const POWER_PER_ROW_W: f64 = 0.9;

        pub(crate) fn new(die_mc: i32, body_mc: i32) -> Self {
            Self {
                die_mc: die_mc as f64,
                body_mc: body_mc as f64,
                dissipation_scale: 1.0,
            }
        }

        pub(crate) fn reading_mc(&self) -> i32 {
            self.die_mc.round() as i32
        }

        pub(crate) fn step_tick(&mut self, row: u32) {
            let dt = TICK_NS as f64 / 1_000_000_000.0;
            let power_w = Self::BASE_POWER_W + Self::POWER_PER_ROW_W * row as f64;
            let t_die = self.die_mc / 1000.0;
            let t_body = self.body_mc / 1000.0;
            let ambient = Self::AMBIENT_MC / 1000.0;
            let flow_db = Self::G_DIE_BODY_W_PER_K * (t_die - t_body);
            let flow_ba =
                Self::G_BODY_AMBIENT_W_PER_K * self.dissipation_scale * (t_body - ambient);
            let next_die = t_die + (power_w - flow_db) / Self::C_DIE_J_PER_K * dt;
            let next_body = t_body + (flow_db - flow_ba) / Self::C_BODY_J_PER_K * dt;
            self.die_mc = next_die * 1000.0;
            self.body_mc = next_body * 1000.0;
        }
    }

    /// Simulated frequency for a LUT row: 300 MHz at row 0, 45 MHz per row.
    /// Work is accumulated as MHz x 0.5 s tick units (SIMULATED).
    fn row_mhz(row: u32) -> u64 {
        300 + 45 * row as u64
    }

    fn guard_for<'a>(sensor: &'a MockSensor, clock: &'a MockClock) -> ThermalGuard<'a> {
        ThermalGuard::new(ThermalPolicy::default(), Some(sensor), clock)
    }

    fn tick_input(
        now_ns: u64,
        sample: Result<i32, SensorError>,
        guard_state: ThermalState,
        phase: Phase,
    ) -> TickInput {
        TickInput {
            now_ns,
            sample,
            guard_state,
            phase,
            bandwidth_demand_mb_s: None,
            utilization_permille: None,
        }
    }

    /// Applies the real policy decision and returns the final row as the
    /// platform must compute it: `min(governor cap, policy row)`.
    fn decide_and_apply(
        governor: &mut Governor,
        input: TickInput,
        current_row: &mut u32,
    ) -> (GovernorProposal, FreqDecision, u32) {
        let proposal = governor.tick(input);
        let decision = decide_with_guard_state(
            input.guard_state,
            input.sample,
            *current_row,
            TARGET_ROW,
            LUT_ROWS,
        );
        let policy_row = decision.index.unwrap_or(*current_row);
        let final_row = policy_row.min(proposal.row_cap);
        assert!(final_row <= proposal.row_cap);
        assert!(final_row <= policy_row);
        *current_row = final_row;
        (proposal, decision, final_row)
    }

    struct SimOutcome {
        work_units: u64,
        proposals: Vec<GovernorProposal>,
        rows: Vec<u32>,
        stopped_by_guard: bool,
        stop_reason: Option<ThermalReason>,
        peak_mc: i32,
    }

    fn simulate_governor_run(
        chip: &mut SimChip,
        phase: Phase,
        ticks: usize,
        bandwidth: Option<u32>,
        utilization: Option<u16>,
    ) -> SimOutcome {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(chip.reading_mc()));
        let mut guard = guard_for(&sensor, &clock);
        let mut governor = Governor::new();
        let mut current_row = TARGET_ROW;
        let mut proposals = Vec::with_capacity(ticks);
        let mut rows = Vec::with_capacity(ticks);
        let mut work_units = 0u64;
        let mut stopped_by_guard = false;
        let mut stop_reason = None;
        let mut peak_mc = chip.reading_mc();

        assert!(guard.begin_now(usize::MAX / 4, 0).is_ok());

        for i in 0..ticks {
            let now_ns = i as u64 * TICK_NS;
            clock.set(now_ns);
            let reading = chip.reading_mc();
            sensor.set(Some(reading));
            peak_mc = peak_mc.max(reading);
            if i > 0 && !guard.check_now() {
                stopped_by_guard = true;
                stop_reason = guard.stop_reason();
                // Record the governor's fail-closed proposal at the stop.
                let input = TickInput {
                    now_ns,
                    sample: Ok(reading),
                    guard_state: guard.state(),
                    phase,
                    bandwidth_demand_mb_s: bandwidth,
                    utilization_permille: utilization,
                };
                let (proposal, _decision, final_row) =
                    decide_and_apply(&mut governor, input, &mut current_row);
                proposals.push(proposal);
                rows.push(final_row);
                break;
            }
            let input = TickInput {
                now_ns,
                sample: Ok(reading),
                guard_state: guard.state(),
                phase,
                bandwidth_demand_mb_s: bandwidth,
                utilization_permille: utilization,
            };
            let (proposal, _decision, final_row) =
                decide_and_apply(&mut governor, input, &mut current_row);
            proposals.push(proposal);
            rows.push(final_row);
            chip.step_tick(final_row);
            work_units += row_mhz(final_row);
        }
        SimOutcome {
            work_units,
            proposals,
            rows,
            stopped_by_guard,
            stop_reason,
            peak_mc,
        }
    }

    fn simulate_rise_ramp_turn(chip: &mut SimChip, ticks: usize) -> (u64, Vec<u32>) {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(chip.reading_mc()));
        let mut guard = guard_for(&sensor, &clock);
        let mut ramp = RiseRamp::new();
        let mut current_row = TARGET_ROW;
        let mut rows = Vec::with_capacity(ticks);
        let mut work_units = 0u64;
        assert!(guard.begin_now(usize::MAX / 4, 0).is_ok());
        ramp.restart();
        for i in 0..ticks {
            let now_ns = i as u64 * TICK_NS;
            clock.set(now_ns);
            let reading = chip.reading_mc();
            sensor.set(Some(reading));
            if i > 0 && !guard.check_now() {
                break;
            }
            let sample = Ok(reading);
            let cap = ramp.update(sample);
            let decision =
                decide_with_guard_state(guard.state(), sample, current_row, TARGET_ROW, LUT_ROWS);
            let policy_row = decision.index.unwrap_or(current_row);
            let final_row = policy_row.min(cap);
            current_row = final_row;
            rows.push(final_row);
            chip.step_tick(final_row);
            work_units += row_mhz(final_row);
        }
        (work_units, rows)
    }

    #[test]
    fn phase_policy_documents_row_and_memory_per_phase() {
        // Direct policy checks: terminal phases force row 0 and no fast memory.
        let mut gov = Governor::new();
        let stop = gov.tick(TickInput {
            now_ns: 0,
            sample: Ok(40_000),
            guard_state: ThermalState::Ok,
            phase: Phase::EmergencyStop,
            bandwidth_demand_mb_s: Some(10_000),
            utilization_permille: Some(900),
        });
        assert_eq!(stop.row_cap, ROW_STOP);
        assert_eq!(stop.phase, Phase::EmergencyStop);
        assert!(!stop.fast_memory);

        let mut gov = Governor::new();
        let fault = gov.tick(TickInput {
            now_ns: 0,
            sample: Err(SensorError::Unavailable),
            guard_state: ThermalState::Ok,
            phase: Phase::Prefill,
            bandwidth_demand_mb_s: Some(10_000),
            utilization_permille: Some(900),
        });
        assert_eq!(fault.row_cap, ROW_STOP);
        assert_eq!(fault.phase, Phase::SensorFault);
        assert!(!fault.fast_memory);
        assert!(gov.fault_latched());

        // Idle and Cooldown use a low row; fast memory is held bounded then
        // released.
        let mut gov = Governor::new();
        let mut active = gov.tick(TickInput {
            now_ns: 0,
            sample: Ok(40_000),
            guard_state: ThermalState::Ok,
            phase: Phase::Decode,
            bandwidth_demand_mb_s: Some(FAST_MEMORY_DEMAND_MB_S),
            utilization_permille: Some(FAST_MEMORY_UTILIZATION_PERMILLE),
        });
        assert!(active.fast_memory);
        for i in 1..=10u64 {
            active = gov.tick(TickInput {
                now_ns: i * TICK_NS,
                sample: Ok(40_000),
                guard_state: ThermalState::Ok,
                phase: Phase::Decode,
                bandwidth_demand_mb_s: Some(FAST_MEMORY_DEMAND_MB_S),
                utilization_permille: Some(FAST_MEMORY_UTILIZATION_PERMILLE),
            });
            assert!(active.fast_memory);
        }
        assert!(active.row_cap > ROW_IDLE);
        let last_active_ns = 10 * TICK_NS;
        let idle_held = gov.tick(TickInput {
            now_ns: last_active_ns + TICK_NS,
            sample: Ok(40_000),
            guard_state: ThermalState::Ok,
            phase: Phase::Idle,
            bandwidth_demand_mb_s: None,
            utilization_permille: None,
        });
        assert_eq!(idle_held.phase, Phase::Idle);
        assert_eq!(idle_held.row_cap, ROW_IDLE);
        assert!(idle_held.fast_memory);
        let idle_expired = gov.tick(TickInput {
            now_ns: last_active_ns + TICK_NS + FAST_MEMORY_HOLD_NS + 1,
            sample: Ok(40_000),
            guard_state: ThermalState::Ok,
            phase: Phase::Idle,
            bandwidth_demand_mb_s: None,
            utilization_permille: None,
        });
        assert_eq!(idle_expired.row_cap, ROW_IDLE);
        assert!(!idle_expired.fast_memory);

        let mut gov = Governor::new();
        let _ = gov.tick(TickInput {
            now_ns: 0,
            sample: Ok(40_000),
            guard_state: ThermalState::Ok,
            phase: Phase::ShortInteractive,
            bandwidth_demand_mb_s: Some(FAST_MEMORY_DEMAND_MB_S),
            utilization_permille: None,
        });
        let cd = gov.tick(TickInput {
            now_ns: TICK_NS,
            sample: Ok(40_000),
            guard_state: ThermalState::Cooldown,
            phase: Phase::Cooldown,
            bandwidth_demand_mb_s: Some(FAST_MEMORY_DEMAND_MB_S),
            utilization_permille: Some(900),
        });
        assert_eq!(cd.phase, Phase::Cooldown);
        assert_eq!(cd.row_cap, ROW_COOLDOWN);
        assert!(cd.fast_memory);
    }

    #[test]
    fn unknown_and_measured_memory_inputs_are_not_assumed() {
        let mut gov = Governor::new();
        let unknown = gov.tick(tick_input(0, Ok(40_000), ThermalState::Ok, Phase::Decode));
        assert!(!unknown.fast_memory, "None must not be assumed as demand");

        let low = gov.tick(TickInput {
            now_ns: TICK_NS,
            sample: Ok(40_000),
            guard_state: ThermalState::Ok,
            phase: Phase::Decode,
            bandwidth_demand_mb_s: Some(FAST_MEMORY_DEMAND_MB_S - 1),
            utilization_permille: Some(FAST_MEMORY_UTILIZATION_PERMILLE - 1),
        });
        assert!(!low.fast_memory);

        let hi_bw = gov.tick(TickInput {
            now_ns: 2 * TICK_NS,
            sample: Ok(40_000),
            guard_state: ThermalState::Ok,
            phase: Phase::Decode,
            bandwidth_demand_mb_s: Some(FAST_MEMORY_DEMAND_MB_S),
            utilization_permille: None,
        });
        assert!(hi_bw.fast_memory);

        let hi_util = gov.tick(TickInput {
            now_ns: 3 * TICK_NS,
            sample: Ok(40_000),
            guard_state: ThermalState::Ok,
            phase: Phase::Decode,
            bandwidth_demand_mb_s: None,
            utilization_permille: Some(FAST_MEMORY_UTILIZATION_PERMILLE),
        });
        assert!(hi_util.fast_memory);

        // Unknown one channel with a low known channel is still unknown, not
        // promoted.
        let mixed = gov.tick(TickInput {
            now_ns: 4 * TICK_NS,
            sample: Ok(40_000),
            guard_state: ThermalState::Ok,
            phase: Phase::Decode,
            bandwidth_demand_mb_s: None,
            utilization_permille: Some(10),
        });
        assert!(!mixed.fast_memory);
    }

    #[test]
    fn exact_boundaries_at_60_65_70_c_and_8_c_in_10_s() {
        // Governor temperature boundaries: a fresh flat history at each
        // value isolates the temperature band from the rise band.
        for (mc, expected_cap, expected_phase) in [
            (59_999, ROW_SHORT_WARM, Phase::ShortInteractive),
            (60_000, ROW_WARN_CAP, Phase::ShortInteractive),
            (64_999, ROW_WARN_CAP, Phase::ShortInteractive),
            (65_000, ROW_THROTTLE_CAP, Phase::ShortInteractive),
            (69_999, ROW_THROTTLE_CAP, Phase::ShortInteractive),
            (70_000, ROW_STOP, Phase::EmergencyStop),
        ] {
            let (mut gov, mut now) = settled(mc);
            let mut tick = || {
                now += TICK_NS;
                let input = tick_input(now, Ok(mc), ThermalState::Ok, Phase::ShortInteractive);
                gov.tick(input)
            };
            assert!(
                tick().row_cap <= expected_cap.min(ROW_SHORT_JUMP),
                "temp {mc}"
            );
            let proposal = (0..LUT_ROWS).map(|_| tick()).last().unwrap();
            assert_eq!(proposal.row_cap, expected_cap, "temp {mc}");
            assert_eq!(proposal.phase, expected_phase, "temp {mc}");
        }

        // Real guard exact boundaries.
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(40_000));
        for (mc, expected_start, expected_state) in [
            (59_999, true, ThermalState::Ok),
            (60_000, true, ThermalState::Warning),
            (64_999, true, ThermalState::Warning),
            (65_000, true, ThermalState::Throttled),
            (69_999, true, ThermalState::Throttled),
            (70_000, false, ThermalState::EmergencyStop),
        ] {
            let mut guard = guard_for(&sensor, &clock);
            let result = guard.begin_at(0, 10, 0, Ok(mc));
            assert_eq!(result.is_ok(), expected_start, "temp {mc}");
            assert_eq!(guard.state(), expected_state, "temp {mc}");
        }

        // Exact 8 C in 10 s: the guard stops at >= 8 C, survives 7.999 C.
        for (rise_mc, should_stop) in [(7_999, false), (8_000, true)] {
            let clock = MockClock::new(0);
            let sensor = MockSensor::new(Some(40_000));
            let mut guard = guard_for(&sensor, &clock);
            assert!(guard.begin_at(0, 10, 0, Ok(40_000)).is_ok());
            let alive = guard.poll_at(DEFAULT_RISE_WINDOW_NS, Ok(40_000 + rise_mc));
            assert_eq!(!alive, should_stop, "rise {rise_mc}");
            if should_stop {
                assert_eq!(guard.stop_reason(), Some(ThermalReason::RapidRise));
            } else {
                assert_eq!(guard.state(), ThermalState::Ok);
            }
        }

        // Governor backs off at its soft rise band, below 8 C in 10 s.
        let mut gov = Governor::new();
        let base = gov.tick(tick_input(
            0,
            Ok(40_000),
            ThermalState::Ok,
            Phase::ShortInteractive,
        ));
        assert!(base.row_cap > 0);
        let at_soft = gov.tick(TickInput {
            now_ns: DEFAULT_RISE_WINDOW_NS,
            sample: Ok(40_000 + RISE_SOFT_MILLICELSIUS),
            guard_state: ThermalState::Ok,
            phase: Phase::ShortInteractive,
            bandwidth_demand_mb_s: None,
            utilization_permille: None,
        });
        const { assert!(RISE_SOFT_MILLICELSIUS < DEFAULT_MAX_RISE_MILLICELSIUS) };
        assert!(at_soft.row_cap <= ROW_RISE_SOFT_CAP);
        // One milli-Celsius below soft (with a flat previous sample so there
        // is no positive projection): only the mid band applies.
        let mut gov = Governor::new();
        let _ = gov.tick(tick_input(
            0,
            Ok(40_000),
            ThermalState::Ok,
            Phase::ShortInteractive,
        ));
        let _ = gov.tick(tick_input(
            TICK_NS,
            Ok(40_000 + RISE_SOFT_MILLICELSIUS - 1),
            ThermalState::Ok,
            Phase::ShortInteractive,
        ));
        let just_below = gov.tick(tick_input(
            2 * TICK_NS,
            Ok(40_000 + RISE_SOFT_MILLICELSIUS - 1),
            ThermalState::Ok,
            Phase::ShortInteractive,
        ));
        assert!(just_below.row_cap <= ROW_RISE_MID_CAP);
        assert!(just_below.row_cap > 0);
    }

    #[test]
    fn simulated_idle_holds_low_row_and_releases_fast_memory() {
        let mut chip = SimChip::new(45_000, 45_000);
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(chip.reading_mc()));
        let mut guard = guard_for(&sensor, &clock);
        let mut governor = Governor::new();
        let mut current_row = TARGET_ROW;
        assert!(guard.begin_now(usize::MAX / 4, 0).is_ok());

        // One active tick with measured demand latches the bounded fast
        // memory hold.
        let (active, _, _) = decide_and_apply(
            &mut governor,
            TickInput {
                now_ns: 0,
                sample: Ok(chip.reading_mc()),
                guard_state: guard.state(),
                phase: Phase::Decode,
                bandwidth_demand_mb_s: Some(FAST_MEMORY_DEMAND_MB_S),
                utilization_permille: Some(FAST_MEMORY_UTILIZATION_PERMILLE),
            },
            &mut current_row,
        );
        assert!(active.fast_memory);
        let mut held_until = 0u64;
        let mut released_at = None;
        for i in 1..=40 {
            let now = i as u64 * TICK_NS;
            clock.set(now);
            let reading = chip.reading_mc();
            sensor.set(Some(reading));
            if !guard.check_now() {
                break;
            }
            let (proposal, _, row) = decide_and_apply(
                &mut governor,
                TickInput {
                    now_ns: now,
                    sample: Ok(reading),
                    guard_state: guard.state(),
                    phase: Phase::Idle,
                    bandwidth_demand_mb_s: Some(FAST_MEMORY_DEMAND_MB_S),
                    utilization_permille: Some(FAST_MEMORY_UTILIZATION_PERMILLE),
                },
                &mut current_row,
            );
            assert_eq!(proposal.phase, Phase::Idle);
            assert_eq!(proposal.row_cap, ROW_IDLE);
            assert_eq!(row, ROW_IDLE);
            if proposal.fast_memory {
                held_until = now;
            } else if released_at.is_none() {
                released_at = Some(now);
            }
            chip.step_tick(row);
        }
        assert!(held_until <= FAST_MEMORY_HOLD_NS);
        let released_at = released_at.expect("fast memory must be released in idle");
        assert!(released_at > FAST_MEMORY_HOLD_NS);
        assert_eq!(released_at, FAST_MEMORY_HOLD_NS + TICK_NS);
        assert!(chip.reading_mc() <= 45_000, "idle should not heat the chip");
    }

    #[test]
    fn kept_history_prevents_a_warm_short_turn_from_jumping() {
        let mut gov = Governor::new();
        // Flat, cool history for more than the rise window.
        let mut now = 0u64;
        for _ in 0..23 {
            let _ = gov.tick(tick_input(now, Ok(50_000), ThermalState::Ok, Phase::Idle));
            now += TICK_NS;
        }
        // Recent low sample is still inside the 10 s window.
        let _ = gov.tick(tick_input(now, Ok(58_000), ThermalState::Ok, Phase::Idle));
        now += TICK_NS;
        now += TICK_NS; // still inside window
        let turn = gov.tick(tick_input(
            now,
            Ok(58_000),
            ThermalState::Ok,
            Phase::ShortInteractive,
        ));
        assert!(turn.rise_millicelsius >= RISE_SOFT_MILLICELSIUS);
        assert!(turn.row_cap <= ROW_RISE_SOFT_CAP);
        assert!(
            turn.row_cap > 0,
            "history keeps a non-zero floor, not a full reset"
        );
        assert!(turn.row_cap < ROW_SHORT_WARM);
        // Once the old low sample ages out, a flat turn may jump.
        let (mut gov, now) = settled(40_000);
        let start = gov.tick(tick_input(
            now,
            Ok(40_000),
            ThermalState::Ok,
            Phase::ShortInteractive,
        ));
        assert_eq!(start.row_cap, ROW_SHORT_JUMP);
    }

    #[test]
    fn simulated_short_turn_without_history_climbs_from_the_bottom() {
        let mut chip = SimChip::new(30_000, 30_000);
        let outcome = simulate_governor_run(&mut chip, Phase::ShortInteractive, 60, None, None);
        assert!(
            !outcome.stopped_by_guard,
            "guard must not stop: {:?}",
            outcome.stop_reason
        );
        assert_eq!(outcome.proposals[0].phase, Phase::ShortInteractive);
        assert_eq!(outcome.proposals[0].row_cap, UP_STEP_ROWS);
        assert!(outcome.rows.windows(2).all(|w| w[1] <= w[0] + UP_STEP_ROWS));
        // Thermal backoff engages quickly on the fast die and stays below the
        // guard's stop limits.
        assert!(outcome
            .proposals
            .iter()
            .all(|p| p.row_cap < LUT_ROWS as u32));
        assert!(outcome.rows.iter().all(|&r| r <= ROW_SHORT_START));
        assert!(outcome.peak_mc < DEFAULT_MAX_MILLICELSIUS);
        assert!(outcome.work_units > 0);
        println!(
            "SIMULATED short turn: peak={} mC work={} units",
            outcome.peak_mc, outcome.work_units
        );
    }

    #[test]
    fn simulated_ten_repeated_short_turns_keep_history() {
        let mut chip = SimChip::new(30_000, 30_000);
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(chip.reading_mc()));
        let mut guard = guard_for(&sensor, &clock);
        let mut governor = Governor::new();
        let mut current_row = TARGET_ROW;
        let mut now = 0u64;

        let mut start_caps = Vec::new();
        let mut first_rows = Vec::new();
        let mut guard_stops = 0;

        for turn in 0..10 {
            assert!(guard.begin_now(usize::MAX / 4, 0).is_ok(), "turn {turn}");
            let mut first = true;
            for _ in 0..20 {
                // 10 s short turn at 0.5 s ticks.
                clock.set(now);
                let reading = chip.reading_mc();
                sensor.set(Some(reading));
                if !first && !guard.check_now() {
                    guard_stops += 1;
                    break;
                }
                let (proposal, _, row) = decide_and_apply(
                    &mut governor,
                    tick_input(now, Ok(reading), guard.state(), Phase::ShortInteractive),
                    &mut current_row,
                );
                if first {
                    start_caps.push(proposal.row_cap);
                    first_rows.push(row);
                    first = false;
                }
                chip.step_tick(row);
                now += TICK_NS;
            }
            guard.end_run(now);
            // Idle gap: 65 s so the real guard's 60 s cool-down completes
            // before the next turn is admitted.
            for _ in 0..130 {
                clock.set(now);
                let reading = chip.reading_mc();
                sensor.set(Some(reading));
                let _ = guard.check_now();
                let (proposal, _, row) = decide_and_apply(
                    &mut governor,
                    tick_input(now, Ok(reading), guard.state(), Phase::Idle),
                    &mut current_row,
                );
                assert_eq!(proposal.row_cap, ROW_IDLE);
                chip.step_tick(row);
                now += TICK_NS;
            }
            assert!(guard.ready_for_next_rep(now));
        }
        assert_eq!(guard_stops, 0, "governor must back off before guard stops");
        assert_eq!(start_caps.len(), 10);
        // Every repeated turn starts above row 0 (RiseRamp::restart would
        // start each at row 0), using the kept temperature history.
        assert!(start_caps.iter().all(|&cap| cap > 0));
        assert_eq!(start_caps[0], UP_STEP_ROWS);
        assert!(start_caps[1..].iter().all(|&cap| cap == ROW_SHORT_JUMP));
        assert!(first_rows[1..].iter().all(|&row| row > ROW_IDLE));
        println!(
            "SIMULATED ten short turns: start caps={:?} peak={} mC",
            start_caps, chip.die_mc
        );
    }

    #[test]
    fn simulated_ten_minute_sustained_load() {
        let mut chip = SimChip::new(30_000, 30_000);
        let ticks = 10 * 60 * 2; // 10 minutes at 0.5 s
        let outcome = simulate_governor_run(
            &mut chip,
            Phase::Sustained,
            1200,
            Some(FAST_MEMORY_DEMAND_MB_S),
            Some(FAST_MEMORY_UTILIZATION_PERMILLE),
        );
        assert_eq!(ticks, 1200);
        assert!(
            !outcome.stopped_by_guard,
            "sustained stop: {:?}",
            outcome.stop_reason
        );
        assert!(outcome.rows.iter().all(|&r| r <= ROW_SUSTAINED));
        assert!(outcome.rows.iter().all(|&r| r < LUT_ROWS as u32));
        assert!(outcome.peak_mc < DEFAULT_MAX_MILLICELSIUS);
        // Slow body heat raises the die past the 60 C warning band, so the
        // governor's warm cap engages while the guard stays below 65 C.
        assert!(outcome.peak_mc >= DEFAULT_WARN_MILLICELSIUS);
        assert!(
            outcome.proposals.iter().any(|p| p.row_cap <= ROW_WARN_CAP),
            "warm band cap must engage during sustained load"
        );
        assert!(chip.body_mc > SimChip::AMBIENT_MC);
        assert!(outcome.rows.last().copied().unwrap() > 0);
        println!(
            "SIMULATED 10 min sustained: peak={} mC body={} mC work={}",
            outcome.peak_mc, chip.body_mc, outcome.work_units
        );
    }

    #[test]
    fn simulated_hot_start() {
        // Hot but below the 70 C stop: row cap must be low immediately.
        let mut chip = SimChip::new(66_000, 62_000);
        let outcome = simulate_governor_run(&mut chip, Phase::Prefill, 20, None, None);
        assert!(!outcome.stopped_by_guard);
        assert!(outcome.proposals[0].row_cap <= ROW_THROTTLE_CAP);
        assert!(outcome.rows[0] <= ROW_THROTTLE_CAP);
        assert!(!outcome.proposals[0].fast_memory);
        assert!(outcome.rows.iter().all(|&r| r <= ROW_THROTTLE_CAP));

        // At or above 70 C the guard refuses admission and the governor
        // proposes row 0.
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(71_000));
        let mut guard = guard_for(&sensor, &clock);
        assert!(guard.begin_at(0, 10, 0, Ok(71_000)).is_err());
        assert_eq!(guard.state(), ThermalState::EmergencyStop);
        let mut gov = Governor::new();
        let proposal = gov.tick(TickInput {
            now_ns: 0,
            sample: Ok(71_000),
            guard_state: guard.state(),
            phase: Phase::ShortInteractive,
            bandwidth_demand_mb_s: Some(FAST_MEMORY_DEMAND_MB_S),
            utilization_permille: Some(900),
        });
        assert_eq!(proposal.row_cap, ROW_STOP);
        assert_eq!(proposal.phase, Phase::EmergencyStop);
        assert!(!proposal.fast_memory);
    }

    #[test]
    fn simulated_sensor_dropout_mid_run_and_recovery() {
        let mut chip = SimChip::new(35_000, 35_000);
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(chip.reading_mc()));
        let mut guard = guard_for(&sensor, &clock);
        let mut governor = Governor::new();
        let mut current_row = TARGET_ROW;
        assert!(guard.begin_now(usize::MAX / 4, 0).is_ok());

        let mut now = 0u64;
        let mut dropped = false;
        for i in 0..40 {
            now = i as u64 * TICK_NS;
            clock.set(now);
            let reading = chip.reading_mc();
            let dropout = i == 20; // t = 10 s, on a guard poll tick
            if dropout {
                sensor.set(None);
            } else {
                sensor.set(Some(reading));
            }
            if i > 0 && !guard.check_now() {
                assert!(dropout);
                let (proposal, _, row) = decide_and_apply(
                    &mut governor,
                    tick_input(
                        now,
                        Err(SensorError::Unavailable),
                        guard.state(),
                        Phase::ShortInteractive,
                    ),
                    &mut current_row,
                );
                assert_eq!(guard.state(), ThermalState::SensorFault);
                assert_eq!(guard.stop_reason(), Some(ThermalReason::SensorLost));
                assert_eq!(proposal.phase, Phase::SensorFault);
                assert_eq!(proposal.row_cap, ROW_STOP);
                assert_eq!(row, 0);
                assert!(!proposal.fast_memory);
                assert!(governor.fault_latched());
                dropped = true;
                break;
            }
            let (_, _, row) = decide_and_apply(
                &mut governor,
                tick_input(now, Ok(reading), guard.state(), Phase::ShortInteractive),
                &mut current_row,
            );
            chip.step_tick(row);
        }
        assert!(dropped, "sensor dropout must stop the run");

        // Guard reset alone does not clear the governor latch: still row 0.
        sensor.set(Some(chip.reading_mc()));
        guard.reset();
        clock.set(now + TICK_NS);
        let still_faulted = governor.tick(tick_input(
            now + TICK_NS,
            Ok(chip.reading_mc()),
            guard.state(),
            Phase::ShortInteractive,
        ));
        assert_eq!(still_faulted.phase, Phase::SensorFault);
        assert_eq!(still_faulted.row_cap, ROW_STOP);

        governor.clear_fault();
        assert!(!governor.fault_latched());
        assert!(guard.begin_now(usize::MAX / 4, 0).is_ok());
        let mut recovered_cap = 0;
        for _ in 0..20 {
            now += TICK_NS;
            clock.set(now);
            let reading = chip.reading_mc();
            sensor.set(Some(reading));
            let _ = guard.check_now();
            let (proposal, _, row) = decide_and_apply(
                &mut governor,
                tick_input(now, Ok(reading), guard.state(), Phase::ShortInteractive),
                &mut current_row,
            );
            recovered_cap = recovered_cap.max(proposal.row_cap);
            chip.step_tick(row);
        }
        assert!(
            recovered_cap > 0,
            "governor must recover after explicit reset"
        );
        assert!(recovered_cap <= ROW_SHORT_START);
    }

    #[test]
    fn simulated_implausible_readings_fail_closed() {
        // First implausible reading: guard has not latched yet on the first
        // active poll, but governor immediately forces row 0 and latches.
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(40_000));
        let mut guard = guard_for(&sensor, &clock);
        let mut governor = Governor::new();
        let mut current_row = TARGET_ROW;
        assert!(guard.begin_now(usize::MAX / 4, 0).is_ok());
        sensor.set(Some(200_000));
        clock.set(1_000_000_000);
        assert!(guard.check_now()); // guard counts invalid #1, still Warning
        assert_eq!(guard.state(), ThermalState::Warning);
        assert_eq!(guard.telemetry().invalid, 1);
        let (proposal, decision, row) = decide_and_apply(
            &mut governor,
            TickInput {
                now_ns: 1_000_000_000,
                sample: Ok(200_000),
                guard_state: guard.state(),
                phase: Phase::Decode,
                bandwidth_demand_mb_s: Some(FAST_MEMORY_DEMAND_MB_S),
                utilization_permille: Some(900),
            },
            &mut current_row,
        );
        assert_eq!(decision.reason, FreqReason::ImplausibleTemp);
        assert_eq!(proposal.phase, Phase::SensorFault);
        assert_eq!(proposal.row_cap, ROW_STOP);
        assert_eq!(row, 0);
        assert!(!proposal.fast_memory);
        assert!(governor.fault_latched());

        // Negative implausible and the valid-range edges.
        for (mc, plausible) in [
            (-20_001, false),
            (-20_000, true),
            (125_000, true),
            (125_001, false),
        ] {
            let mut g = Governor::new();
            let p = g.tick(tick_input(0, Ok(mc), ThermalState::Ok, Phase::Prefill));
            if plausible {
                assert_ne!(p.phase, Phase::SensorFault, "temp {mc}");
            } else {
                assert_eq!(p.phase, Phase::SensorFault, "temp {mc}");
                assert_eq!(p.row_cap, ROW_STOP, "temp {mc}");
                assert!(!p.fast_memory, "temp {mc}");
            }
        }

        // Three consecutive implausible readings make the real guard latch
        // SensorFault; governor stays at row 0 throughout.
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(40_000));
        let mut guard = guard_for(&sensor, &clock);
        assert!(guard.begin_now(usize::MAX / 4, 0).is_ok());
        let mut now = 0u64;
        let mut faulted = false;
        for i in 0..3 {
            now += 1_000_000_000;
            clock.set(now);
            let alive = guard.poll_at(now, Ok(if i == 0 { 200_000 } else { -50_000 }));
            let mut g = Governor::new();
            let p = g.tick(tick_input(
                now,
                Ok(if i == 0 { 200_000 } else { -50_000 }),
                guard.state(),
                Phase::Prefill,
            ));
            assert_eq!(p.row_cap, ROW_STOP);
            assert_eq!(p.phase, Phase::SensorFault);
            if !alive {
                faulted = true;
                break;
            }
        }
        assert!(faulted);
        assert_eq!(guard.state(), ThermalState::SensorFault);
        assert_eq!(guard.stop_reason(), Some(ThermalReason::InvalidReading));
        assert_eq!(guard.telemetry().invalid, 3);
    }

    #[test]
    fn simulated_cooling_failure_guard_still_stops() {
        let mut chip = SimChip::new(55_000, 52_000);
        chip.dissipation_scale = 0.01; // cooling failure: almost no heat out
        let outcome = simulate_governor_run(
            &mut chip,
            Phase::Sustained,
            4000,
            Some(FAST_MEMORY_DEMAND_MB_S),
            Some(FAST_MEMORY_UTILIZATION_PERMILLE),
        );
        assert!(
            outcome.stopped_by_guard,
            "guard must still stop on overheating"
        );
        assert!(matches!(
            outcome.stop_reason,
            Some(ThermalReason::OverTemperature | ThermalReason::RapidRise)
        ));
        let last = outcome.proposals.last().copied().unwrap();
        assert_eq!(last.row_cap, ROW_STOP);
        assert_eq!(last.phase, Phase::EmergencyStop);
        assert!(!last.fast_memory);
        assert_eq!(*outcome.rows.last().unwrap(), 0);
        assert!(outcome.peak_mc >= DEFAULT_MAX_MILLICELSIUS);
    }

    #[test]
    fn simulated_30s_turn_work_compared_with_rise_ramp_prints_both() {
        let ticks = 30 * 2; // 30 s at 0.5 s ticks
        let mut gov_chip = SimChip::new(30_000, 30_000);
        let gov = simulate_governor_run(&mut gov_chip, Phase::ShortInteractive, ticks, None, None);
        assert!(
            !gov.stopped_by_guard,
            "governor stop: {:?}",
            gov.stop_reason
        );

        let mut ramp_chip = SimChip::new(30_000, 30_000);
        let (ramp_work, ramp_rows) = simulate_rise_ramp_turn(&mut ramp_chip, ticks);
        assert_eq!(ramp_rows.len(), ticks);
        assert!(!ramp_rows.is_empty());
        assert!(ramp_rows[0] == 0, "RiseRamp restarts at row 0");

        println!(
            "SIMULATED 30 s short turn work: governor={} units (MHz*0.5s), rise_ramp={} units (MHz*0.5s); SIMULATED, not hardware",
            gov.work_units, ramp_work
        );
        println!(
            "SIMULATED 30 s turn peak die: governor={} mC, rise_ramp={} mC",
            gov.peak_mc,
            ramp_chip.reading_mc()
        );
        assert!(gov.work_units > ramp_work);
        assert!(gov.rows.iter().all(|&r| r <= ROW_SHORT_START));
        assert!(ramp_work > 0);
    }

    /// A governor that has watched `mc` for a full idle window.
    fn settled(mc: i32) -> (Governor, u64) {
        let mut gov = Governor::new();
        let mut now = 0;
        for _ in 0..HISTORY_LEN {
            let _ = gov.tick(tick_input(now, Ok(mc), ThermalState::Ok, Phase::Idle));
            now += TICK_NS;
        }
        (gov, now)
    }

    #[test]
    fn simulator_reproduces_the_phone_stop_and_the_ramped_pass() {
        let run = |ramped: bool, ticks: u64| {
            let mut chip = SimChip::new(40_000, 40_000);
            let clock = MockClock::new(0);
            let sensor = MockSensor::new(Some(chip.reading_mc()));
            let mut guard = guard_for(&sensor, &clock);
            let mut ramp = RiseRamp::new();
            assert!(guard.begin_now(usize::MAX / 4, 0).is_ok());
            for i in 0..ticks {
                clock.set(i * TICK_NS);
                sensor.set(Some(chip.reading_mc()));
                if i > 0 && !guard.check_now() {
                    return (guard.stop_reason(), chip.reading_mc());
                }
                let cap = ramp.update(Ok(chip.reading_mc()));
                chip.step_tick(if ramped { cap.min(10) } else { 10 });
            }
            (None, chip.reading_mc())
        };
        assert_eq!(run(false, 40).0, Some(ThermalReason::RapidRise));
        let (stop, end_mc) = run(true, 1200);
        assert_eq!(stop, None);
        assert!((60_000..=67_000).contains(&end_mc), "{end_mc}");
    }

    #[test]
    fn only_a_known_flat_idle_chip_may_jump() {
        let short = |now| tick_input(now, Ok(40_000), ThermalState::Ok, Phase::ShortInteractive);
        // Unknown history climbs from row 0.
        assert_eq!(Governor::new().tick(short(0)).row_cap, UP_STEP_ROWS);
        let (mut gov, now) = settled(40_000);
        assert_eq!(gov.tick(short(now)).row_cap, ROW_SHORT_JUMP);
        // A cleared fault also climbs, even with a flat history behind it.
        let (mut gov, now) = settled(40_000);
        let mut bad = short(now);
        bad.sample = Err(SensorError::Unavailable);
        assert_eq!(gov.tick(bad).row_cap, ROW_STOP);
        gov.clear_fault();
        assert_eq!(gov.tick(short(now + TICK_NS)).row_cap, UP_STEP_ROWS);
    }

    #[test]
    fn hot_idle_chip_drops_fast_memory_at_once() {
        for (mc, held) in [(50_000, true), (DEFAULT_THROTTLE_MILLICELSIUS, false)] {
            let (mut gov, now) = settled(50_000);
            let mut active = tick_input(now, Ok(50_000), ThermalState::Ok, Phase::Decode);
            active.bandwidth_demand_mb_s = Some(FAST_MEMORY_DEMAND_MB_S);
            assert!(gov.tick(active).fast_memory);
            let idle = tick_input(now + TICK_NS, Ok(mc), ThermalState::Ok, Phase::Idle);
            assert_eq!(gov.tick(idle).fast_memory, held, "{mc}");
        }
    }

    fn at(g: &mut Governor, half_s: u64, mc: i32, phase: Phase) -> GovernorProposal {
        g.tick(TickInput {
            now_ns: half_s * TICK_NS,
            sample: Ok(mc),
            guard_state: ThermalState::Ok,
            phase,
            bandwidth_demand_mb_s: None,
            utilization_permille: None,
        })
    }

    #[test]
    fn loading_is_capped_only_by_temperature_and_rise() {
        // A steady warm chip that would idle at row 2 climbs to the top.
        let mut g = Governor::tuned();
        assert_eq!(at(&mut g, 0, 47_000, Phase::Idle).row_cap, ROW_IDLE);
        let mut cap = 0;
        for t in 1..40 {
            cap = at(&mut g, t, 47_000, Phase::Loading).row_cap;
        }
        assert_eq!(cap, LUT_ROWS as u32 - 1);
        // The rise and temperature caps of any load still apply.
        assert_eq!(at(&mut g, 40, 54_600, Phase::Loading).row_cap, 6);
        for (mc, most) in [
            (60_000, ROW_WARN_CAP),
            (62_000, 6),
            (65_000, 4),
            (70_000, 0),
        ] {
            let mut g = Governor::tuned();
            for t in 0..40 {
                cap = at(&mut g, t, mc, Phase::Loading).row_cap;
            }
            assert!(cap <= most, "{mc} {cap}");
        }
        let mut g = Governor::tuned();
        let mut bad = TickInput {
            now_ns: 0,
            sample: Err(SensorError::Unavailable),
            guard_state: ThermalState::Ok,
            phase: Phase::Loading,
            bandwidth_demand_mb_s: None,
            utilization_permille: None,
        };
        assert_eq!(g.tick(bad).row_cap, ROW_STOP);
        bad.sample = Ok(40_000);
        assert_eq!(g.tick(bad).phase, Phase::SensorFault);
    }

    #[test]
    fn the_rise_from_loading_does_not_count_against_the_first_prompt() {
        // Loading takes the chip from 40 to 55 C. The prompt follows, with
        // and without an idle tick in between.
        for idle_between in [false, true] {
            let mut g = Governor::tuned();
            for t in 0..30 {
                at(&mut g, t, 40_000 + 500 * t as i32, Phase::Loading);
            }
            let mut t = 30;
            if idle_between {
                at(&mut g, t, 55_000, Phase::Idle);
                t += 1;
            }
            let first = at(&mut g, t, 55_000, Phase::Prefill);
            assert_eq!(first.rise_millicelsius, 0, "{idle_between}");
            // Past the onset, only what happened since then counts.
            let later = at(&mut g, t + 3, 57_000, Phase::Prefill);
            assert_eq!(later.rise_millicelsius, 0, "{idle_between}");
            assert_eq!(
                at(&mut g, t + 4, 58_000, Phase::Decode).rise_millicelsius,
                1_000
            );
        }
        // Loading is not a guarded run: the guard's rise history starts at
        // admission, so an 8 C climb during loading cannot brake the prompt.
        let clock = MockClock::new(0);
        let sensor = MockSensor {
            value: Cell::new(Some(40_000)),
        };
        let mut guard = ThermalGuard::new(ThermalPolicy::default(), Some(&sensor), &clock);
        for s in 0..10 {
            guard.poll_at(s * 1_000_000_000, Ok(40_000 + 1_500 * s as i32));
        }
        clock.set(10_000_000_000);
        sensor.value.set(Some(53_500));
        guard.begin_now(100, 0).unwrap();
        for s in 11..20 {
            assert!(guard.poll_at(s * 1_000_000_000, Ok(56_000)), "{s}");
        }
        assert_eq!(guard.telemetry().brakes, 0);
        assert_eq!(guard.stop_reason(), None);
    }
}
