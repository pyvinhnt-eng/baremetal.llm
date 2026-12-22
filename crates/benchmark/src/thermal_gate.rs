//! Thermal safety policy for the bare-metal benchmark/TUI.
//!
//! Bare metal has no OS thermal governor, no cpufreq cooling and no thermal
//! trip handling. This module implements a small, allocation-free gate with
//! two layers of protection:
//!
//! 1. **Admission** - without a validated temperature reading (`ThermalSensor`
//!    absent, disabled TSENS, or `None` reading), only short bounded runs are
//!    allowed (`<= 256` generated tokens and `<= 30 s`). Sustained runs are
//!    refused.
//! 2. **Runtime cancellation** - while a run is active, `between_layers` (the
//!    `StepHook` implementation) checks elapsed time and, at most once per
//!    `poll_interval_ns`, reads the sensor. The run is cancelled with a
//!    [`ThermalStop`] reason when:
//!      * temperature reaches `max_millicelsius` (default **70_000 mc /
//!        70 °C**),
//!      * temperature rises by `max_rise_millicelsius` (default 8 °C) within
//!        `rise_window_ns` (default 10 s),
//!      * a previously valid sensor returns `None` (sensor lost),
//!      * the admitted time or token budget is exhausted.
//! 3. **Cool-down** - after each repetition the gate reports how long to wait
//!    before the next one: a fixed `cool_down_ns` (default 60 s) and, if the
//!    sensor still reads above `resume_below_millicelsius` (55 °C), at least
//!    one poll interval.
//!
//! Why 70 °C: mainline `sm8250.dtsi` thermal trips are 90 °C / 95 °C passive
//! and 110 °C critical, while the vendor alioth DTB has a passive cpufreq trip
//! at 75 °C (hysteresis 5 °C). Stopping at 70 °C leaves margin below the
//! earliest vendor trip. The exact CPU/skin response on bare metal is
//! unverified; the policy is deliberately conservative.
//!
//! The gate is pure logic over `platform_api::{Clock, ThermalSensor}` and is
//! host-tested with fake implementations.

use core::fmt;
use inference_core::StepHook;
use platform_api::{Clock, ThermalSensor};

/// Default stop temperature: 70 °C.
pub const DEFAULT_MAX_MILLICELSIUS: i32 = 70_000;
/// Default maximum rise within the window: 8 °C.
pub const DEFAULT_MAX_RISE_MILLICELSIUS: i32 = 8_000;
/// Default rise measurement window: 10 s.
pub const DEFAULT_RISE_WINDOW_NS: u64 = 10_000_000_000;
/// Default sensor poll interval: 1 s.
pub const DEFAULT_POLL_INTERVAL_NS: u64 = 1_000_000_000;
/// Default cool-down between repetitions: 60 s.
pub const DEFAULT_COOL_DOWN_NS: u64 = 60_000_000_000;
/// Temperature below which a run may resume after cool-down: 55 °C.
pub const DEFAULT_RESUME_BELOW_MILLICELSIUS: i32 = 55_000;
/// Maximum generated tokens for a run admitted without a valid sensor.
pub const NO_SENSOR_MAX_TOKENS: usize = 256;
/// Maximum duration for a run admitted without a valid sensor: 30 s.
pub const NO_SENSOR_MAX_NS: u64 = 30_000_000_000;

/// Configurable policy thresholds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThermalLimits {
    pub max_millicelsius: i32,
    pub max_rise_millicelsius: i32,
    pub rise_window_ns: u64,
    pub poll_interval_ns: u64,
    pub cool_down_ns: u64,
    pub resume_below_millicelsius: i32,
    pub no_sensor_max_tokens: usize,
    pub no_sensor_max_ns: u64,
}

impl Default for ThermalLimits {
    fn default() -> Self {
        Self {
            max_millicelsius: DEFAULT_MAX_MILLICELSIUS,
            max_rise_millicelsius: DEFAULT_MAX_RISE_MILLICELSIUS,
            rise_window_ns: DEFAULT_RISE_WINDOW_NS,
            poll_interval_ns: DEFAULT_POLL_INTERVAL_NS,
            cool_down_ns: DEFAULT_COOL_DOWN_NS,
            resume_below_millicelsius: DEFAULT_RESUME_BELOW_MILLICELSIUS,
            no_sensor_max_tokens: NO_SENSOR_MAX_TOKENS,
            no_sensor_max_ns: NO_SENSOR_MAX_NS,
        }
    }
}

/// Why a run was refused before starting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThermalRefusal {
    /// No validated sensor reading and the requested run exceeds the short
    /// bounded envelope (tokens or time).
    NoValidatedSensor,
    /// Sensor already reads at/above `max_millicelsius`.
    OverTemperature,
}

/// Admission result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    Allowed {
        /// `true` when the run was only admitted under the short bounded
        /// no-sensor envelope.
        bounded: bool,
        max_tokens: usize,
        max_ns: u64,
    },
    Refused(ThermalRefusal),
}

impl Admission {
    pub fn is_allowed(self) -> bool {
        matches!(self, Self::Allowed { .. })
    }
}

/// Reason a running inference was cancelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThermalStop {
    OverTemperature,
    RapidRise,
    SensorLost,
    TimeBudget,
    TokenBudget,
}

/// Thermal policy gate and `StepHook` adapter.
pub struct ThermalGate<'a> {
    limits: ThermalLimits,
    thermal: Option<&'a dyn ThermalSensor>,
    clock: &'a dyn Clock,
    running: bool,
    started_ns: u64,
    deadline_ns: u64,
    token_limit: usize,
    tokens_generated: usize,
    last_poll_ns: u64,
    sensor_valid: bool,
    last_temp_mc: Option<i32>,
    has_baseline: bool,
    baseline_ns: u64,
    baseline_temp_mc: i32,
    last_rep_end_ns: Option<u64>,
    stop: Option<ThermalStop>,
}

impl fmt::Debug for ThermalGate<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThermalGate")
            .field("limits", &self.limits)
            .field("running", &self.running)
            .field("tokens_generated", &self.tokens_generated)
            .field("token_limit", &self.token_limit)
            .field("last_temp_mc", &self.last_temp_mc)
            .field("stop", &self.stop)
            .finish_non_exhaustive()
    }
}

impl<'a> ThermalGate<'a> {
    pub fn new(
        limits: ThermalLimits,
        thermal: Option<&'a dyn ThermalSensor>,
        clock: &'a dyn Clock,
    ) -> Self {
        Self {
            limits,
            thermal,
            clock,
            running: false,
            started_ns: 0,
            deadline_ns: 0,
            token_limit: 0,
            tokens_generated: 0,
            last_poll_ns: 0,
            sensor_valid: false,
            last_temp_mc: None,
            has_baseline: false,
            baseline_ns: 0,
            baseline_temp_mc: 0,
            last_rep_end_ns: None,
            stop: None,
        }
    }

    pub fn limits(&self) -> ThermalLimits {
        self.limits
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn stop_reason(&self) -> Option<ThermalStop> {
        self.stop
    }

    pub fn last_temperature_mc(&self) -> Option<i32> {
        self.last_temp_mc
    }

    pub fn generated_tokens(&self) -> usize {
        self.tokens_generated
    }

    fn read_temp(&mut self, now_ns: u64) -> Option<i32> {
        self.last_poll_ns = now_ns;
        let value = self.thermal.and_then(|t| t.read_millicelsius());
        self.last_temp_mc = value;
        value
    }

    fn admit_at(&mut self, now_ns: u64, tokens: usize, duration_ns: u64) -> Admission {
        let temp = self.read_temp(now_ns);
        self.sensor_valid = temp.is_some();
        self.has_baseline = false;
        match temp {
            None => {
                if tokens <= self.limits.no_sensor_max_tokens
                    && duration_ns <= self.limits.no_sensor_max_ns
                {
                    Admission::Allowed {
                        bounded: true,
                        max_tokens: self.limits.no_sensor_max_tokens,
                        max_ns: self.limits.no_sensor_max_ns,
                    }
                } else {
                    Admission::Refused(ThermalRefusal::NoValidatedSensor)
                }
            }
            Some(t) if t >= self.limits.max_millicelsius => {
                Admission::Refused(ThermalRefusal::OverTemperature)
            }
            Some(t) => {
                self.baseline_temp_mc = t;
                self.baseline_ns = now_ns;
                self.has_baseline = true;
                Admission::Allowed {
                    bounded: false,
                    max_tokens: tokens,
                    max_ns: duration_ns,
                }
            }
        }
    }

    /// Checks whether a run with the requested token/time budget may start,
    /// without arming the gate. Uses the current clock/sensor.
    pub fn admit(&mut self, tokens: usize, duration_ns: u64) -> Admission {
        let now = self.clock.now_ns();
        self.admit_at(now, tokens, duration_ns)
    }

    /// Admits and arms the gate for a run. The admitted token/time budget is
    /// capped by the no-sensor envelope when no validated reading exists.
    pub fn begin_run(
        &mut self,
        now_ns: u64,
        requested_tokens: usize,
        requested_ns: u64,
    ) -> Admission {
        self.running = false;
        self.stop = None;
        self.tokens_generated = 0;
        let admission = self.admit_at(now_ns, requested_tokens, requested_ns);
        if let Admission::Allowed {
            bounded,
            max_tokens,
            max_ns,
        } = admission
        {
            self.running = true;
            self.started_ns = now_ns;
            self.deadline_ns = now_ns.saturating_add(max_ns);
            self.token_limit = max_tokens;
            self.last_poll_ns = now_ns;
            if bounded {
                self.sensor_valid = false;
            }
        }
        admission
    }

    /// Convenience: starts a run using the gate's clock at the current time.
    pub fn begin_run_now(&mut self, requested_tokens: usize, requested_ns: u64) -> Admission {
        let now = self.clock.now_ns();
        self.begin_run(now, requested_tokens, requested_ns)
    }

    /// Records one generated token. Returns `false` once the token budget is
    /// exceeded (and latches `ThermalStop::TokenBudget`).
    pub fn note_token(&mut self) -> bool {
        if !self.running {
            return true;
        }
        self.tokens_generated = self.tokens_generated.saturating_add(1);
        if self.tokens_generated > self.token_limit {
            self.stop = Some(ThermalStop::TokenBudget);
            return false;
        }
        true
    }

    /// Runtime check at `now_ns`. Returns `false` when the run must stop.
    pub fn check(&mut self, now_ns: u64) -> bool {
        if !self.running {
            return true;
        }
        if self.stop.is_some() {
            return false;
        }
        if now_ns >= self.deadline_ns {
            self.stop = Some(ThermalStop::TimeBudget);
            return false;
        }
        if self.tokens_generated > self.token_limit {
            self.stop = Some(ThermalStop::TokenBudget);
            return false;
        }
        if self.sensor_valid
            && now_ns.saturating_sub(self.last_poll_ns) >= self.limits.poll_interval_ns
        {
            match self.read_temp(now_ns) {
                None => {
                    self.stop = Some(ThermalStop::SensorLost);
                    return false;
                }
                Some(t) => {
                    if t >= self.limits.max_millicelsius {
                        self.stop = Some(ThermalStop::OverTemperature);
                        return false;
                    }
                    if !self.has_baseline {
                        self.has_baseline = true;
                        self.baseline_temp_mc = t;
                        self.baseline_ns = now_ns;
                    } else if now_ns.saturating_sub(self.baseline_ns) >= self.limits.rise_window_ns
                    {
                        if t.saturating_sub(self.baseline_temp_mc)
                            >= self.limits.max_rise_millicelsius
                        {
                            self.stop = Some(ThermalStop::RapidRise);
                            return false;
                        }
                        self.baseline_temp_mc = t;
                        self.baseline_ns = now_ns;
                    }
                }
            }
        }
        true
    }

    /// Marks the current run finished for cool-down scheduling.
    pub fn end_run(&mut self, now_ns: u64) {
        if self.running {
            self.running = false;
            self.last_rep_end_ns = Some(now_ns);
        }
    }

    /// How long to wait before the next repetition given the current reading.
    /// Zero means ready.
    pub fn cooldown_remaining_ns(&self, now_ns: u64, temp_mc: Option<i32>) -> u64 {
        let Some(end) = self.last_rep_end_ns else {
            return 0;
        };
        let elapsed = now_ns.saturating_sub(end);
        let time_left = self.limits.cool_down_ns.saturating_sub(elapsed);
        if time_left == 0 && temp_mc.is_some_and(|t| t > self.limits.resume_below_millicelsius) {
            self.limits.poll_interval_ns
        } else {
            time_left
        }
    }

    /// True when cool-down has elapsed and the sensor (if any) is cool enough.
    pub fn ready_for_next_rep(&self, now_ns: u64) -> bool {
        let temp = self.thermal.and_then(|t| t.read_millicelsius());
        if temp.is_some_and(|t| t >= self.limits.max_millicelsius) {
            return false;
        }
        self.cooldown_remaining_ns(now_ns, temp) == 0
    }

    /// Resets all run/timing state (not the sensor or limits).
    pub fn reset(&mut self) {
        let limits = self.limits;
        let thermal = self.thermal;
        let clock = self.clock;
        *self = Self::new(limits, thermal, clock);
    }
}

impl StepHook for ThermalGate<'_> {
    /// Called by `inference-core` between layers; returns `false` to cancel
    /// inference when a thermal/time/token limit has been reached.
    fn between_layers(&mut self, _layer: usize) -> bool {
        let now = self.clock.now_ns();
        self.check(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;

    struct FakeClock {
        now: Cell<u64>,
    }

    impl FakeClock {
        fn new(now: u64) -> Self {
            Self {
                now: Cell::new(now),
            }
        }
        fn set(&self, now: u64) {
            self.now.set(now);
        }
    }

    impl Clock for FakeClock {
        fn now_ns(&self) -> u64 {
            self.now.get()
        }
    }

    struct FakeSensor {
        value: Cell<Option<i32>>,
        reads: Cell<u32>,
    }

    impl FakeSensor {
        fn new(value: Option<i32>) -> Self {
            Self {
                value: Cell::new(value),
                reads: Cell::new(0),
            }
        }
        fn set(&self, value: Option<i32>) {
            self.value.set(value);
        }
        fn reads(&self) -> u32 {
            self.reads.get()
        }
    }

    impl ThermalSensor for FakeSensor {
        fn read_millicelsius(&self) -> Option<i32> {
            self.reads.set(self.reads.get() + 1);
            self.value.get()
        }
    }

    #[test]
    fn no_sensor_allows_only_short_bounded_runs() {
        let clock = FakeClock::new(0);
        let mut gate = ThermalGate::new(ThermalLimits::default(), None, &clock);
        assert_eq!(
            gate.admit(256, NO_SENSOR_MAX_NS),
            Admission::Allowed {
                bounded: true,
                max_tokens: 256,
                max_ns: NO_SENSOR_MAX_NS
            }
        );
        assert_eq!(
            gate.admit(257, 1_000),
            Admission::Refused(ThermalRefusal::NoValidatedSensor)
        );
        assert_eq!(
            gate.admit(1, NO_SENSOR_MAX_NS + 1),
            Admission::Refused(ThermalRefusal::NoValidatedSensor)
        );

        let admission = gate.begin_run(0, 100, 10_000_000_000);
        assert_eq!(
            admission,
            Admission::Allowed {
                bounded: true,
                max_tokens: 256,
                max_ns: NO_SENSOR_MAX_NS
            }
        );
        // Bounded time is enforced even without a sensor.
        assert!(gate.check(29_000_000_000));
        assert!(!gate.check(30_000_000_000));
        assert_eq!(gate.stop_reason(), Some(ThermalStop::TimeBudget));
        assert!(!StepHook::between_layers(&mut gate, 0));
    }

    #[test]
    fn hot_sensor_refuses_admission() {
        let clock = FakeClock::new(0);
        let sensor = FakeSensor::new(Some(71_000));
        let mut gate = ThermalGate::new(ThermalLimits::default(), Some(&sensor), &clock);
        assert_eq!(
            gate.admit(10_000, 60_000_000_000),
            Admission::Refused(ThermalRefusal::OverTemperature)
        );
        sensor.set(Some(69_999));
        assert!(gate.admit(10_000, 60_000_000_000).is_allowed());
    }

    #[test]
    fn cancels_when_temperature_exceeds_limit_via_step_hook() {
        let clock = FakeClock::new(0);
        let sensor = FakeSensor::new(Some(40_000));
        let mut gate = ThermalGate::new(ThermalLimits::default(), Some(&sensor), &clock);
        assert!(gate.begin_run(0, 1_000, 60_000_000_000).is_allowed());
        clock.set(1_000_000_000);
        assert!(StepHook::between_layers(&mut gate, 0));
        sensor.set(Some(70_000));
        clock.set(2_000_000_000);
        assert!(!StepHook::between_layers(&mut gate, 0));
        assert_eq!(gate.stop_reason(), Some(ThermalStop::OverTemperature));
        // Once stopped it stays stopped.
        assert!(!gate.check(2_100_000_000));
    }

    #[test]
    fn cancels_on_fast_temperature_rise() {
        let clock = FakeClock::new(0);
        let sensor = FakeSensor::new(Some(40_000));
        let mut gate = ThermalGate::new(ThermalLimits::default(), Some(&sensor), &clock);
        assert!(gate.begin_run(0, 1_000, 60_000_000_000).is_allowed());

        // 40 -> 47 over 10 s: below the 8 C rise threshold; baseline resets.
        sensor.set(Some(47_000));
        clock.set(10_000_000_000);
        assert!(gate.check(10_000_000_000));
        assert_eq!(gate.stop_reason(), None);

        // 47 -> 49 over 10 s: fine.
        sensor.set(Some(49_000));
        clock.set(20_000_000_000);
        assert!(gate.check(20_000_000_000));

        // 49 -> 58 over 10 s: 9 C >= threshold -> cancel.
        sensor.set(Some(58_000));
        clock.set(30_000_000_000);
        assert!(!gate.check(30_000_000_000));
        assert_eq!(gate.stop_reason(), Some(ThermalStop::RapidRise));
    }

    #[test]
    fn cancels_when_sensor_is_lost_mid_run() {
        let clock = FakeClock::new(0);
        let sensor = FakeSensor::new(Some(40_000));
        let mut gate = ThermalGate::new(ThermalLimits::default(), Some(&sensor), &clock);
        assert!(gate.begin_run(0, 1_000, 60_000_000_000).is_allowed());
        sensor.set(None);
        clock.set(1_000_000_000);
        assert!(!gate.check(1_000_000_000));
        assert_eq!(gate.stop_reason(), Some(ThermalStop::SensorLost));
    }

    #[test]
    fn sensor_reads_are_throttled_by_poll_interval() {
        let clock = FakeClock::new(0);
        let sensor = FakeSensor::new(Some(40_000));
        let mut gate = ThermalGate::new(ThermalLimits::default(), Some(&sensor), &clock);
        assert!(gate.begin_run(0, 1_000, 60_000_000_000).is_allowed());
        assert_eq!(sensor.reads(), 1);
        clock.set(500_000_000);
        assert!(gate.check(500_000_000));
        assert_eq!(sensor.reads(), 1);
        clock.set(999_999_999);
        assert!(gate.check(999_999_999));
        assert_eq!(sensor.reads(), 1);
        clock.set(1_000_000_000);
        assert!(gate.check(1_000_000_000));
        assert_eq!(sensor.reads(), 2);
    }

    #[test]
    fn token_budget_is_enforced() {
        let clock = FakeClock::new(0);
        let mut gate = ThermalGate::new(ThermalLimits::default(), None, &clock);
        assert!(gate.begin_run(0, 100, 10_000_000_000).is_allowed());
        for i in 0..256 {
            assert!(gate.note_token(), "token {i}");
        }
        assert!(!gate.note_token());
        assert_eq!(gate.stop_reason(), Some(ThermalStop::TokenBudget));
        clock.set(1_000);
        assert!(!gate.check(1_000));
    }

    #[test]
    fn cooldown_waits_fixed_time_and_respects_resume_temperature() {
        let clock = FakeClock::new(0);
        let sensor = FakeSensor::new(Some(40_000));
        let mut gate = ThermalGate::new(ThermalLimits::default(), Some(&sensor), &clock);
        assert!(gate.begin_run(0, 10, 1_000_000_000).is_allowed());
        gate.end_run(100_000_000_000);

        // 30 s after end: 30 s left, regardless of temperature.
        assert_eq!(
            gate.cooldown_remaining_ns(130_000_000_000, Some(60_000)),
            30_000_000_000
        );
        // 60 s after end and 60 C: still warm -> wait one poll interval.
        assert_eq!(
            gate.cooldown_remaining_ns(160_000_000_000, Some(60_000)),
            DEFAULT_POLL_INTERVAL_NS
        );
        // 60 s after end and cool: ready.
        assert_eq!(gate.cooldown_remaining_ns(160_000_000_000, Some(50_000)), 0);
        sensor.set(Some(50_000));
        clock.set(160_000_000_000);
        assert!(gate.ready_for_next_rep(160_000_000_000));
        sensor.set(Some(60_000));
        assert!(!gate.ready_for_next_rep(160_000_000_000));
        sensor.set(Some(40_000));
        clock.set(130_000_000_000);
        assert!(!gate.ready_for_next_rep(130_000_000_000));
    }

    #[test]
    fn reset_clears_timing_and_stop_state() {
        let clock = FakeClock::new(0);
        let sensor = FakeSensor::new(Some(71_000));
        let mut gate = ThermalGate::new(ThermalLimits::default(), Some(&sensor), &clock);
        assert!(!gate.begin_run(0, 10, 100).is_allowed());
        gate.reset();
        sensor.set(Some(30_000));
        assert!(gate.begin_run_now(10, 100).is_allowed());
        assert_eq!(gate.stop_reason(), None);
    }
}
