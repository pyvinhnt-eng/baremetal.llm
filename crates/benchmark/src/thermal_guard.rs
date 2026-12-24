//! Fail-closed thermal safety state machine shared by all inference modes.
//!
//! `no_std`, allocation-free, pure logic over `platform_api::{Clock,
//! ThermalSensor}`. The guard is the replacement for relying on an OS thermal
//! governor (bare metal has none):
//!
//! * **Plausibility:** readings outside `min_valid_millicelsius ..
//!   = max_valid_millicelsius` (-20..=125 °C by default) are rejected and
//!   counted as invalid. A sensor read error or an unavailable reading on a
//!   configured sensor is rejected immediately.
//! * **Fail-closed admission:** by default a missing sensor (`None`) refuses
//!   to start (`ThermalRefusal::NoSensor`). A bounded allowance exists only
//!   when the caller explicitly selects
//!   [`NoSensorPolicy::AllowBounded`] (or `bmllm.thermal=allow-nosensor`),
//!   and it is bounded in tokens and
//!   nanoseconds.
//! * **Runtime stops:** `EmergencyStop` on `>= max_millicelsius` or a rapid
//!   rise, `SensorFault` on sensor loss/invalid readings, plus optional token
//!   and time budgets.
//! * **Brake (opt-in):** a platform that controls its clocks may install
//!   [`BrakeHooks`]; a rapid rise below the throttle temperature then enters
//!   `Braking` (lowest row) before any emergency stop. See [`crate::brake`].
//! * **Cooldown:** a normally-ended or emergency-stopped run enters
//!   `Cooldown`; a later admission requires both `cool_down_ns` elapsed and a
//!   validated reading `<= resume_below_millicelsius`. With
//!   `resume_at_once_below_millicelsius` a run that no emergency stop ended may
//!   be followed at once by the next, given a reading below that.
//! * **Telemetry:** last temperature, min/max, sample count, invalid count,
//!   throttle events and termination reason are exposed read-only.
//!
//! The guard state is read-only visible to modes through [`ThermalGuard::state`],
//! [`ThermalGuard::reason`], [`ThermalGuard::telemetry`] and
//! [`ThermalGuard::stop_reason`].

use crate::brake::{
    Brake, BrakeEvent, BrakeEventKind, BrakeHooks, ClockReadback, BRAKE_POLL_NS, NO_CAP,
};
use core::fmt;
use inference_core::StepHook;
use platform_api::{Clock, ThermalSensor, CPU_TEMP_MAX_MILLICELSIUS, CPU_TEMP_MIN_MILLICELSIUS};

pub const DEFAULT_WARN_MILLICELSIUS: i32 = 60_000;
pub const DEFAULT_THROTTLE_MILLICELSIUS: i32 = 65_000;
pub const DEFAULT_MAX_MILLICELSIUS: i32 = 70_000;
pub const DEFAULT_MAX_RISE_MILLICELSIUS: i32 = 8_000;
pub const DEFAULT_RISE_WINDOW_NS: u64 = 10_000_000_000;
pub const DEFAULT_POLL_INTERVAL_NS: u64 = 1_000_000_000;
pub const DEFAULT_COOL_DOWN_NS: u64 = 60_000_000_000;
pub const DEFAULT_RESUME_BELOW_MILLICELSIUS: i32 = 55_000;
pub const DEFAULT_MIN_VALID_MILLICELSIUS: i32 = CPU_TEMP_MIN_MILLICELSIUS;
pub const DEFAULT_MAX_VALID_MILLICELSIUS: i32 = CPU_TEMP_MAX_MILLICELSIUS;
pub const DEFAULT_MAX_CONSECUTIVE_FAILURES: u32 = 3;
// Enough for the current poll plus all previous polls at the default cadence.
const RISE_HISTORY_LEN: usize = (DEFAULT_RISE_WINDOW_NS / DEFAULT_POLL_INTERVAL_NS) as usize + 1;
pub const NO_SENSOR_MAX_TOKENS: usize = 256;
pub const NO_SENSOR_MAX_NS: u64 = 30_000_000_000;
/// Explicit no-sensor policy bootarg (`bmllm.thermal=allow-nosensor` or
/// `bmllm.thermal=refuse-nosensor`).
pub const THERMAL_POLICY_BOOTARG: &str = "bmllm.thermal=";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ThermalState {
    Ok,
    Warning,
    Throttled,
    EmergencyStop,
    Cooldown,
    SensorFault,
    /// Recoverable: the clock is held low or stepping back up after a rapid
    /// rise. Only reachable with [`BrakeHooks`] installed.
    Braking,
}

impl ThermalState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "Ok",
            Self::Warning => "Warning",
            Self::Throttled => "Throttled",
            Self::EmergencyStop => "EmergencyStop",
            Self::Cooldown => "Cooldown",
            Self::SensorFault => "SensorFault",
            Self::Braking => "Braking",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThermalReason {
    StartOk,
    Warm,
    Throttled,
    Cooled,
    OverTemperature,
    RapidRise,
    RunEnded,
    CooldownComplete,
    InvalidReading,
    SensorLost,
    UnexpectedSensorError,
    NoSensor,
    NoSensorBounded,
    TokenBudget,
    TimeBudget,
    Reset,
    Braking,
    BrakeRecovering,
    BrakeReleased,
    BrakeUnconfirmed,
    BrakeClockLost,
    BrakeOvershoot,
    BrakeStillRising,
    BrakeHot,
}

impl ThermalReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StartOk => "StartOk",
            Self::Warm => "Warm",
            Self::Throttled => "Throttled",
            Self::Cooled => "Cooled",
            Self::OverTemperature => "OverTemperature",
            Self::RapidRise => "RapidRise",
            Self::RunEnded => "RunEnded",
            Self::CooldownComplete => "CooldownComplete",
            Self::InvalidReading => "InvalidReading",
            Self::SensorLost => "SensorLost",
            Self::UnexpectedSensorError => "UnexpectedSensorError",
            Self::NoSensor => "NoSensor",
            Self::NoSensorBounded => "NoSensorBounded",
            Self::TokenBudget => "TokenBudget",
            Self::TimeBudget => "TimeBudget",
            Self::Reset => "Reset",
            Self::Braking => "Braking",
            Self::BrakeRecovering => "BrakeRecovering",
            Self::BrakeReleased => "BrakeReleased",
            Self::BrakeUnconfirmed => "BrakeUnconfirmed",
            Self::BrakeClockLost => "BrakeClockLost",
            Self::BrakeOvershoot => "BrakeOvershoot",
            Self::BrakeStillRising => "BrakeStillRising",
            Self::BrakeHot => "BrakeHot",
        }
    }
}

impl fmt::Display for ThermalReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Sensor read error. `Unavailable` is `ThermalSensor::read_millicelsius()`
/// returning `None`; `BusFault` models an unexpected driver failure (a panic
/// is not possible in `no_std` without aborting).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SensorError {
    Unavailable,
    BusFault,
}

/// Explicit no-sensor policy. The default is fail-closed `Refuse`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoSensorPolicy {
    Refuse,
    AllowBounded { max_tokens: usize, max_ns: u64 },
}

impl NoSensorPolicy {
    pub const BOUNDED_DEFAULT: Self = Self::AllowBounded {
        max_tokens: NO_SENSOR_MAX_TOKENS,
        max_ns: NO_SENSOR_MAX_NS,
    };

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Refuse => "refuse",
            Self::AllowBounded { .. } => "allow-bounded",
        }
    }

    pub const fn is_allowed(self) -> bool {
        matches!(self, Self::AllowBounded { .. })
    }

    pub const fn max_tokens(self) -> Option<usize> {
        match self {
            Self::Refuse => None,
            Self::AllowBounded { max_tokens, .. } => Some(max_tokens),
        }
    }

    pub const fn max_ns(self) -> Option<u64> {
        match self {
            Self::Refuse => None,
            Self::AllowBounded { max_ns, .. } => Some(max_ns),
        }
    }
}

/// The pause before the next message of a chat, of which `left_ns` remains:
/// none once the phone is below `below_mc`, the whole one after an emergency
/// stop or without a reading.
pub fn chat_pause_ns(left_ns: u64, after_stop: bool, temp_mc: Option<i32>, below_mc: i32) -> u64 {
    if !after_stop && temp_mc.is_some_and(|t| t < below_mc) {
        0
    } else {
        left_ns
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThermalPolicy {
    pub warn_millicelsius: i32,
    pub throttle_millicelsius: i32,
    pub max_millicelsius: i32,
    pub max_rise_millicelsius: i32,
    pub rise_window_ns: u64,
    pub poll_interval_ns: u64,
    pub cool_down_ns: u64,
    pub resume_below_millicelsius: i32,
    /// Below this the cool-down after a normal run need not elapse.
    pub resume_at_once_below_millicelsius: Option<i32>,
    pub min_valid_millicelsius: i32,
    pub max_valid_millicelsius: i32,
    pub max_consecutive_failures: u32,
    pub no_sensor: NoSensorPolicy,
}

impl ThermalPolicy {
    pub const fn with_no_sensor(mut self, policy: NoSensorPolicy) -> Self {
        self.no_sensor = policy;
        self
    }
}

impl Default for ThermalPolicy {
    fn default() -> Self {
        Self {
            warn_millicelsius: DEFAULT_WARN_MILLICELSIUS,
            throttle_millicelsius: DEFAULT_THROTTLE_MILLICELSIUS,
            max_millicelsius: DEFAULT_MAX_MILLICELSIUS,
            max_rise_millicelsius: DEFAULT_MAX_RISE_MILLICELSIUS,
            rise_window_ns: DEFAULT_RISE_WINDOW_NS,
            poll_interval_ns: DEFAULT_POLL_INTERVAL_NS,
            cool_down_ns: DEFAULT_COOL_DOWN_NS,
            resume_below_millicelsius: DEFAULT_RESUME_BELOW_MILLICELSIUS,
            resume_at_once_below_millicelsius: None,
            min_valid_millicelsius: DEFAULT_MIN_VALID_MILLICELSIUS,
            max_valid_millicelsius: DEFAULT_MAX_VALID_MILLICELSIUS,
            max_consecutive_failures: DEFAULT_MAX_CONSECUTIVE_FAILURES,
            no_sensor: NoSensorPolicy::Refuse,
        }
    }
}

/// Requires explicit opt-in to bounded operation without a sensor.
pub fn policy_for_bootargs(bootargs: Option<&str>) -> ThermalPolicy {
    let last = bootargs.and_then(|args| {
        args.split_whitespace()
            .filter_map(|arg| arg.strip_prefix(THERMAL_POLICY_BOOTARG))
            .next_back()
    });
    let no_sensor = match last {
        Some("allow-nosensor" | "bounded") => NoSensorPolicy::BOUNDED_DEFAULT,
        _ => NoSensorPolicy::Refuse,
    };
    ThermalPolicy::default().with_no_sensor(no_sensor)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThermalRefusal {
    NoSensor,
    SensorFault(SensorError),
    InvalidReading(i32),
    OverTemperature(i32),
    Cooldown(u64),
    Faulted(ThermalState),
}

impl ThermalRefusal {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::NoSensor => "NoSensor",
            Self::SensorFault(SensorError::Unavailable) => "SensorLost",
            Self::SensorFault(SensorError::BusFault) => "UnexpectedSensorError",
            Self::InvalidReading(_) => "InvalidReading",
            Self::OverTemperature(_) => "OverTemperature",
            Self::Cooldown(_) => "Cooldown",
            Self::Faulted(ThermalState::SensorFault) => "SensorFault",
            Self::Faulted(ThermalState::EmergencyStop) => "EmergencyStop",
            Self::Faulted(_) => "Faulted",
        }
    }
}

/// Read-only telemetry snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThermalTelemetry {
    pub last_temp_mc: Option<i32>,
    pub min_temp_mc: Option<i32>,
    pub max_temp_mc: Option<i32>,
    pub samples: u32,
    pub invalid: u32,
    pub throttle_events: u32,
    /// Brakes engaged (see [`crate::brake`]).
    pub brakes: u32,
    pub termination: Option<ThermalReason>,
}

/// Shortest time between two trace samples.
pub const TRACE_INTERVAL_NS: u64 = 1_000_000_000;

/// One line of the optional temperature trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraceSample {
    /// Since the run was admitted.
    pub elapsed_ns: u64,
    pub temp_mc: i32,
    pub state: ThermalState,
    /// Tokens generated so far in this run.
    pub tokens: usize,
}

/// Fail-closed thermal guard and `StepHook` adapter.
pub struct ThermalGuard<'a> {
    policy: ThermalPolicy,
    sensor: Option<&'a dyn ThermalSensor>,
    clock: &'a dyn Clock,
    state: ThermalState,
    reason: ThermalReason,
    active: bool,
    halted: bool,
    no_sensor_active: bool,
    tokens: usize,
    token_limit: usize,
    deadline_ns: Option<u64>,
    last_poll_ns: u64,
    cooldown_start_ns: Option<u64>,
    /// The cool-down follows an emergency stop: it always runs its time.
    cooldown_after_stop: bool,
    rise_history: [Option<(u64, i32)>; RISE_HISTORY_LEN],
    next_sample: usize,
    consecutive_failures: u32,
    telemetry: ThermalTelemetry,
    state_observer: Option<fn(ThermalState)>,
    brake_hooks: Option<BrakeHooks>,
    brake: Option<Brake>,
    run_brakes: u32,
    trace_hook: Option<fn(TraceSample)>,
    run_start_ns: u64,
    last_trace_ns: Option<u64>,
}

impl fmt::Debug for ThermalGuard<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThermalGuard")
            .field("policy", &self.policy)
            .field("state", &self.state)
            .field("reason", &self.reason)
            .field("active", &self.active)
            .field("halted", &self.halted)
            .field("tokens", &self.tokens)
            .field("token_limit", &self.token_limit)
            .field("deadline_ns", &self.deadline_ns)
            .field("telemetry", &self.telemetry)
            .finish_non_exhaustive()
    }
}

impl<'a> ThermalGuard<'a> {
    pub fn new(
        policy: ThermalPolicy,
        sensor: Option<&'a dyn ThermalSensor>,
        clock: &'a dyn Clock,
    ) -> Self {
        Self {
            policy,
            sensor,
            clock,
            state: ThermalState::Ok,
            reason: ThermalReason::Reset,
            active: false,
            halted: false,
            no_sensor_active: false,
            tokens: 0,
            token_limit: 0,
            deadline_ns: None,
            last_poll_ns: 0,
            cooldown_start_ns: None,
            cooldown_after_stop: false,
            rise_history: [None; RISE_HISTORY_LEN],
            next_sample: 0,
            consecutive_failures: 0,
            telemetry: ThermalTelemetry::default(),
            state_observer: None,
            brake_hooks: None,
            brake: None,
            run_brakes: 0,
            trace_hook: None,
            run_start_ns: 0,
            last_trace_ns: None,
        }
    }

    pub fn policy(&self) -> ThermalPolicy {
        self.policy
    }

    /// Reports each state transition to the platform frequency guard.
    pub fn set_state_observer(&mut self, observer: fn(ThermalState)) {
        self.state_observer = Some(observer);
    }

    /// Opts in to braking on a rapid rise. Only a platform that can lower its
    /// clock and read it back may call this.
    pub fn set_brake_hooks(&mut self, hooks: BrakeHooks) {
        self.brake_hooks = Some(hooks);
    }

    /// Reports at most one valid sample per [`TRACE_INTERVAL_NS`] of an
    /// active run. It is called from the polling mode, never from an
    /// interrupt, and changes no decision.
    pub fn set_trace_hook(&mut self, hook: fn(TraceSample)) {
        self.trace_hook = Some(hook);
    }

    fn trace(&mut self, now_ns: u64, sample: Result<i32, SensorError>) {
        let (Some(hook), Ok(temp_mc)) = (self.trace_hook, sample) else {
            return;
        };
        let due = self
            .last_trace_ns
            .is_none_or(|last| now_ns.saturating_sub(last) >= TRACE_INTERVAL_NS);
        if !self.active || !due || !self.plausible(temp_mc) {
            return;
        }
        self.last_trace_ns = Some(now_ns);
        hook(TraceSample {
            elapsed_ns: now_ns.saturating_sub(self.run_start_ns),
            temp_mc,
            state: self.state,
            tokens: self.tokens,
        });
    }

    pub fn is_braking(&self) -> bool {
        self.brake.is_some() && self.state == ThermalState::Braking
    }

    /// Read-only guard state for modes and diagnostics.
    pub fn state(&self) -> ThermalState {
        self.state
    }

    /// Last explicit state-transition reason.
    pub fn reason(&self) -> ThermalReason {
        self.reason
    }

    pub fn telemetry(&self) -> ThermalTelemetry {
        self.telemetry
    }

    pub fn stop_reason(&self) -> Option<ThermalReason> {
        self.telemetry.termination
    }

    pub fn last_temperature_mc(&self) -> Option<i32> {
        self.telemetry.last_temp_mc
    }

    pub fn generated_tokens(&self) -> usize {
        self.tokens
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn is_no_sensor_active(&self) -> bool {
        self.no_sensor_active
    }

    pub fn is_halted(&self) -> bool {
        self.active
            && (self.halted
                || matches!(
                    self.state,
                    ThermalState::EmergencyStop | ThermalState::SensorFault
                ))
    }

    pub fn cooldown_remaining_ns(&self, now_ns: u64) -> u64 {
        if self.state != ThermalState::Cooldown {
            return 0;
        }
        let Some(start) = self.cooldown_start_ns else {
            return 0;
        };
        self.policy
            .cool_down_ns
            .saturating_sub(now_ns.saturating_sub(start))
    }

    fn cool_enough(&self, temp_mc: i32) -> bool {
        !self.cooldown_after_stop
            && self
                .policy
                .resume_at_once_below_millicelsius
                .is_some_and(|limit| temp_mc < limit)
    }

    fn plausible(&self, temp_mc: i32) -> bool {
        temp_mc >= self.policy.min_valid_millicelsius
            && temp_mc <= self.policy.max_valid_millicelsius
    }

    fn read_sample(&self) -> Result<i32, SensorError> {
        match self.sensor.and_then(|s| s.read_millicelsius()) {
            Some(value) => Ok(value),
            None => Err(SensorError::Unavailable),
        }
    }

    fn record_valid(&mut self, temp_mc: i32) {
        self.telemetry.samples = self.telemetry.samples.saturating_add(1);
        self.telemetry.last_temp_mc = Some(temp_mc);
        self.telemetry.min_temp_mc = Some(match self.telemetry.min_temp_mc {
            Some(prev) => prev.min(temp_mc),
            None => temp_mc,
        });
        self.telemetry.max_temp_mc = Some(match self.telemetry.max_temp_mc {
            Some(prev) => prev.max(temp_mc),
            None => temp_mc,
        });
    }

    fn record_invalid(&mut self) {
        self.telemetry.samples = self.telemetry.samples.saturating_add(1);
        self.telemetry.invalid = self.telemetry.invalid.saturating_add(1);
    }

    fn set_state(&mut self, state: ThermalState, reason: ThermalReason) {
        if state != self.state {
            if let Some(observe) = self.state_observer {
                observe(state);
            }
        }
        self.state = state;
        self.reason = reason;
    }

    fn rapid_rise(&mut self, now_ns: u64, temp_mc: i32) -> bool {
        let rapid = self.rise_history.iter().flatten().any(|&(at_ns, old_mc)| {
            now_ns.saturating_sub(at_ns) <= self.policy.rise_window_ns
                && temp_mc.saturating_sub(old_mc) >= self.policy.max_rise_millicelsius
        });
        self.rise_history[self.next_sample] = Some((now_ns, temp_mc));
        self.next_sample = (self.next_sample + 1) % RISE_HISTORY_LEN;
        rapid
    }

    fn fault(&mut self, reason: ThermalReason) {
        self.set_state(ThermalState::SensorFault, reason);
        self.halted = true;
        self.telemetry.termination = Some(reason);
    }

    fn classify_temp(&self, temp_mc: i32) -> (ThermalState, ThermalReason) {
        if temp_mc >= self.policy.throttle_millicelsius {
            (ThermalState::Throttled, ThermalReason::Throttled)
        } else if temp_mc >= self.policy.warn_millicelsius {
            (ThermalState::Warning, ThermalReason::Warm)
        } else {
            (ThermalState::Ok, ThermalReason::StartOk)
        }
    }

    fn check_budgets(&mut self, now_ns: u64) -> bool {
        if let Some(deadline) = self.deadline_ns {
            if now_ns >= deadline {
                self.halted = true;
                self.reason = ThermalReason::TimeBudget;
                self.telemetry.termination = Some(ThermalReason::TimeBudget);
                return false;
            }
        }
        if self.tokens > self.token_limit {
            self.halted = true;
            self.reason = ThermalReason::TokenBudget;
            self.telemetry.termination = Some(ThermalReason::TokenBudget);
            return false;
        }
        true
    }

    fn reset_run_fields(&mut self, now_ns: u64) {
        self.active = false;
        self.halted = false;
        self.no_sensor_active = false;
        self.tokens = 0;
        self.token_limit = 0;
        self.deadline_ns = None;
        self.last_poll_ns = now_ns;
        self.rise_history.fill(None);
        self.next_sample = 0;
        self.brake = None;
        self.run_brakes = 0;
        self.run_start_ns = now_ns;
        self.last_trace_ns = None;
        if let Some(hooks) = self.brake_hooks {
            (hooks.set_row_cap)(NO_CAP);
        }
    }

    /// Admits a run at `now_ns` using an explicit sample. Pure entry point for
    /// tests and for callers that already read the sensor (errors are modeled
    /// as `Err`).
    pub fn begin_at(
        &mut self,
        now_ns: u64,
        requested_tokens: usize,
        requested_ns: u64,
        sample: Result<i32, SensorError>,
    ) -> Result<(), ThermalRefusal> {
        if self.sensor.is_none() {
            match self.policy.no_sensor {
                NoSensorPolicy::Refuse => {
                    self.set_state(ThermalState::SensorFault, ThermalReason::NoSensor);
                    self.telemetry.termination = Some(ThermalReason::NoSensor);
                    return Err(ThermalRefusal::NoSensor);
                }
                NoSensorPolicy::AllowBounded { max_tokens, max_ns } => {
                    if requested_tokens > max_tokens || (requested_ns != 0 && requested_ns > max_ns)
                    {
                        self.set_state(ThermalState::SensorFault, ThermalReason::NoSensor);
                        self.telemetry.termination = Some(ThermalReason::NoSensor);
                        return Err(ThermalRefusal::NoSensor);
                    }
                    if self.state == ThermalState::Cooldown {
                        let remaining = self.cooldown_remaining_ns(now_ns);
                        if remaining > 0 {
                            return Err(ThermalRefusal::Cooldown(remaining));
                        }
                        self.set_state(ThermalState::Ok, ThermalReason::CooldownComplete);
                        self.cooldown_start_ns = None;
                    }
                    self.reset_run_fields(now_ns);
                    self.active = true;
                    self.no_sensor_active = true;
                    self.token_limit = requested_tokens;
                    let duration = if requested_ns == 0 {
                        max_ns
                    } else {
                        requested_ns
                    };
                    self.deadline_ns = Some(now_ns.saturating_add(duration));
                    self.set_state(ThermalState::Warning, ThermalReason::NoSensorBounded);
                    self.telemetry.termination = None;
                    return Ok(());
                }
            }
        }

        if self.state == ThermalState::SensorFault {
            return Err(ThermalRefusal::Faulted(ThermalState::SensorFault));
        }
        if self.state == ThermalState::EmergencyStop {
            return Err(ThermalRefusal::Faulted(ThermalState::EmergencyStop));
        }

        match sample {
            Err(SensorError::Unavailable) => {
                self.record_invalid();
                self.fault(ThermalReason::SensorLost);
                Err(ThermalRefusal::SensorFault(SensorError::Unavailable))
            }
            Err(SensorError::BusFault) => {
                self.record_invalid();
                self.fault(ThermalReason::UnexpectedSensorError);
                Err(ThermalRefusal::SensorFault(SensorError::BusFault))
            }
            Ok(temp_mc) if !self.plausible(temp_mc) => {
                self.record_invalid();
                self.consecutive_failures = self.consecutive_failures.saturating_add(1);
                self.fault(ThermalReason::InvalidReading);
                Err(ThermalRefusal::InvalidReading(temp_mc))
            }
            Ok(temp_mc) => {
                self.record_valid(temp_mc);
                self.consecutive_failures = 0;
                if temp_mc >= self.policy.max_millicelsius {
                    self.set_state(ThermalState::EmergencyStop, ThermalReason::OverTemperature);
                    self.telemetry.termination = Some(ThermalReason::OverTemperature);
                    return Err(ThermalRefusal::OverTemperature(temp_mc));
                }
                if self.state == ThermalState::Cooldown {
                    let remaining = self.cooldown_remaining_ns(now_ns);
                    if remaining > 0 && !self.cool_enough(temp_mc) {
                        return Err(ThermalRefusal::Cooldown(remaining));
                    }
                    if temp_mc > self.policy.resume_below_millicelsius {
                        return Err(ThermalRefusal::Cooldown(self.policy.poll_interval_ns));
                    }
                    self.set_state(ThermalState::Ok, ThermalReason::CooldownComplete);
                    self.cooldown_start_ns = None;
                }
                self.reset_run_fields(now_ns);
                self.active = true;
                self.token_limit = requested_tokens;
                if requested_ns > 0 {
                    self.deadline_ns = Some(now_ns.saturating_add(requested_ns));
                }
                self.rapid_rise(now_ns, temp_mc);
                let (state, reason) = self.classify_temp(temp_mc);

                if state == ThermalState::Throttled {
                    self.telemetry.throttle_events =
                        self.telemetry.throttle_events.saturating_add(1);
                }
                self.set_state(state, reason);
                self.telemetry.termination = None;
                self.trace(now_ns, Ok(temp_mc));
                Ok(())
            }
        }
    }

    pub fn begin_now(
        &mut self,
        requested_tokens: usize,
        requested_ns: u64,
    ) -> Result<(), ThermalRefusal> {
        let now_ns = self.clock.now_ns();
        let sample = self.read_sample();
        self.begin_at(now_ns, requested_tokens, requested_ns, sample)
    }

    fn observe_cooldown(&mut self, now_ns: u64, sample: Result<i32, SensorError>) {
        if self.state != ThermalState::Cooldown {
            return;
        }
        match sample {
            Err(_) => {
                self.record_invalid();
                self.fault(ThermalReason::SensorLost);
            }
            Ok(temp_mc) if !self.plausible(temp_mc) => {
                self.record_invalid();
                self.consecutive_failures = self.consecutive_failures.saturating_add(1);
                if self.consecutive_failures >= self.policy.max_consecutive_failures {
                    self.fault(ThermalReason::InvalidReading);
                }
            }
            Ok(temp_mc) => {
                self.record_valid(temp_mc);
                self.consecutive_failures = 0;
                if now_ns.saturating_sub(self.cooldown_start_ns.unwrap_or(now_ns))
                    >= self.policy.cool_down_ns
                    && temp_mc <= self.policy.resume_below_millicelsius
                {
                    self.set_state(ThermalState::Ok, ThermalReason::CooldownComplete);
                    self.cooldown_start_ns = None;
                }
            }
        }
    }

    fn emergency(&mut self, reason: ThermalReason) -> bool {
        self.set_state(ThermalState::EmergencyStop, reason);
        self.halted = true;
        self.telemetry.throttle_events = self.telemetry.throttle_events.saturating_add(1);
        self.telemetry.termination = Some(reason);
        false
    }

    fn brake_event(hooks: &BrakeHooks, kind: BrakeEventKind, temp_mc: i32, row_cap: u32) {
        (hooks.event)(BrakeEvent {
            kind,
            temp_mc,
            row_cap,
        });
    }

    /// Enters the brake instead of stopping. `false` when the platform has not
    /// opted in, does not control its clocks, the chip is already at the
    /// throttle temperature, or the per-run cap is used up.
    fn engage_brake(&mut self, now_ns: u64, temp_mc: i32) -> bool {
        let Some(hooks) = self.brake_hooks else {
            return false;
        };
        if temp_mc >= self.policy.throttle_millicelsius
            || self.run_brakes >= hooks.limits.max_per_run
            || (hooks.readback)() == ClockReadback::Uncontrolled
        {
            return false;
        }
        self.run_brakes += 1;
        self.telemetry.brakes = self.telemetry.brakes.saturating_add(1);
        self.brake = Some(Brake::new(now_ns, temp_mc));
        (hooks.set_row_cap)(0);
        self.set_state(ThermalState::Braking, ThermalReason::Braking);
        Self::brake_event(&hooks, BrakeEventKind::Engaged, temp_mc, 0);
        true
    }

    /// One valid sample below the stop temperature while braking.
    fn brake_sample(&mut self, now_ns: u64, temp_mc: i32) -> bool {
        let (Some(hooks), Some(mut brake)) = (self.brake_hooks, self.brake) else {
            return self.emergency(ThermalReason::RapidRise);
        };
        if temp_mc >= self.policy.throttle_millicelsius {
            return self.emergency(ThermalReason::BrakeHot);
        }
        let ClockReadback::Controlled { low, top_row } = (hooks.readback)() else {
            return self.emergency(ThermalReason::BrakeClockLost);
        };
        let limits = hooks.limits;
        if brake.recovering {
            // A short flat window can end the hold early; the overshoot stop
            // still covers the whole `flat_ns` after entry.
            if now_ns.saturating_sub(brake.entry_ns) < limits.flat_ns
                && temp_mc.saturating_sub(brake.entry_mc) >= limits.overshoot_mc
            {
                return self.emergency(ThermalReason::BrakeOvershoot);
            }
            // Recovery is a ramp under the ordinary rise rule.
            if self.rapid_rise(now_ns, temp_mc) {
                self.brake = None;
                return self.engage_brake(now_ns, temp_mc)
                    || self.emergency(ThermalReason::RapidRise);
            }
            let low_mc = self
                .rise_history
                .iter()
                .flatten()
                .filter(|(at, _)| now_ns.saturating_sub(*at) <= self.policy.rise_window_ns)
                .fold(temp_mc, |low, &(_, mc)| low.min(mc));
            let rise = temp_mc.saturating_sub(low_mc);
            if rise >= limits.down_at_mc {
                brake.row_cap = brake.row_cap.saturating_sub(cpufreq_policy::THROTTLE_STEP);
                brake.last_step_ns = now_ns;
                (hooks.set_row_cap)(brake.row_cap);
            } else if temp_mc >= limits.cool_from_mc
                && now_ns.saturating_sub(brake.last_step_ns) >= limits.cool_step_ns
            {
                brake.row_cap = brake.row_cap.saturating_sub(1);
                brake.last_step_ns = now_ns;
                (hooks.set_row_cap)(brake.row_cap);
            } else if rise < limits.up_below_mc
                // No step up in the warn band, like the ordinary clock policy.
                && temp_mc < self.policy.warn_millicelsius.min(limits.climb_below_mc)
                && now_ns.saturating_sub(brake.last_step_ns) >= limits.step_ns
            {
                brake.row_cap = brake.row_cap.saturating_add(limits.step_rows);
                brake.last_step_ns = now_ns;
                (hooks.set_row_cap)(brake.row_cap);
            }
            if brake.row_cap >= top_row {
                self.brake = None;
                (hooks.set_row_cap)(NO_CAP);
                let (state, _) = self.classify_temp(temp_mc);
                self.set_state(state, ThermalReason::BrakeReleased);
                Self::brake_event(&hooks, BrakeEventKind::Released, temp_mc, NO_CAP);
            } else {
                self.brake = Some(brake);
            }
            return true;
        }

        let elapsed = now_ns.saturating_sub(brake.entry_ns);
        if temp_mc.saturating_sub(brake.entry_mc) >= limits.overshoot_mc {
            return self.emergency(ThermalReason::BrakeOvershoot);
        }
        if brake.confirmed {
            if !low {
                return self.emergency(ThermalReason::BrakeClockLost);
            }
        } else if low {
            // The readback is judged before the time: a poll that comes late
            // still confirms a brake that did take effect.
            brake.confirmed = true;
            Self::brake_event(&hooks, BrakeEventKind::Confirmed, temp_mc, 0);
        } else if elapsed >= limits.confirm_ns {
            return self.emergency(ThermalReason::BrakeUnconfirmed);
        }
        if temp_mc > brake.flat_low_mc.saturating_add(limits.flat_tolerance_mc) {
            brake.flat_since_ns = now_ns;
            brake.flat_low_mc = temp_mc;
        } else {
            brake.flat_low_mc = brake.flat_low_mc.min(temp_mc);
        }
        let flat_for = now_ns.saturating_sub(brake.flat_since_ns);
        brake.settled |= flat_for >= limits.flat_ns;
        if !brake.settled && elapsed >= limits.settle_ns {
            return self.emergency(ThermalReason::BrakeStillRising);
        }
        if brake.confirmed
            && flat_for >= limits.recover_flat_ns
            && temp_mc <= brake.entry_mc - limits.hysteresis_mc
        {
            // A recovery that starts early has also settled.
            brake.recovering = true;
            // Never a jump in the warn band.
            let jump_below = limits.resume_below_mc.min(self.policy.warn_millicelsius);
            brake.row_cap = if temp_mc < jump_below {
                limits.resume_row
            } else {
                0
            };
            brake.last_step_ns = now_ns;
            self.rise_history.fill(None);
            self.next_sample = 0;
            self.rapid_rise(now_ns, temp_mc);
            self.set_state(ThermalState::Braking, ThermalReason::BrakeRecovering);
            (hooks.set_row_cap)(brake.row_cap);
            Self::brake_event(&hooks, BrakeEventKind::Recovering, temp_mc, brake.row_cap);
        }
        self.brake = Some(brake);
        true
    }

    /// Polls at `now_ns` with an explicit sample. Returns `false` when the
    /// guard has halted the active run. Enforces throttle only through the
    /// caller (`check_now`); this pure entry point processes every sample.
    pub fn poll_at(&mut self, now_ns: u64, sample: Result<i32, SensorError>) -> bool {
        let running = self.process_sample(now_ns, sample);
        self.trace(now_ns, sample);
        running
    }

    fn process_sample(&mut self, now_ns: u64, sample: Result<i32, SensorError>) -> bool {
        if !self.active {
            self.observe_cooldown(now_ns, sample);
            return !self.is_halted();
        }
        if self.halted {
            return false;
        }
        if !self.check_budgets(now_ns) {
            return false;
        }
        if self.no_sensor_active {
            return true;
        }
        match sample {
            Err(SensorError::Unavailable) => {
                self.record_invalid();
                self.fault(ThermalReason::SensorLost);
                return false;
            }
            Err(SensorError::BusFault) => {
                self.record_invalid();
                self.fault(ThermalReason::UnexpectedSensorError);
                return false;
            }
            Ok(temp_mc) if !self.plausible(temp_mc) => {
                self.record_invalid();
                self.consecutive_failures = self.consecutive_failures.saturating_add(1);
                if self.brake.is_some()
                    || self.consecutive_failures >= self.policy.max_consecutive_failures
                {
                    self.fault(ThermalReason::InvalidReading);
                    return false;
                }
                self.set_state(ThermalState::Warning, ThermalReason::InvalidReading);
                return true;
            }
            Ok(temp_mc) => {
                self.record_valid(temp_mc);
                self.consecutive_failures = 0;
                self.last_poll_ns = now_ns;
                if temp_mc >= self.policy.max_millicelsius {
                    self.set_state(ThermalState::EmergencyStop, ThermalReason::OverTemperature);
                    self.halted = true;
                    self.telemetry.throttle_events =
                        self.telemetry.throttle_events.saturating_add(1);
                    self.telemetry.termination = Some(ThermalReason::OverTemperature);
                    return false;
                }
                if self.brake.is_some() {
                    return self.brake_sample(now_ns, temp_mc) && self.check_budgets(now_ns);
                }
                if self.rapid_rise(now_ns, temp_mc) {
                    if !self.engage_brake(now_ns, temp_mc) {
                        return self.emergency(ThermalReason::RapidRise);
                    }
                    return self.check_budgets(now_ns);
                }
                if temp_mc >= self.policy.throttle_millicelsius {
                    if self.state != ThermalState::Throttled {
                        self.telemetry.throttle_events =
                            self.telemetry.throttle_events.saturating_add(1);
                    }
                    self.set_state(ThermalState::Throttled, ThermalReason::Throttled);
                } else if temp_mc >= self.policy.warn_millicelsius {
                    self.set_state(ThermalState::Warning, ThermalReason::Warm);
                } else {
                    self.set_state(ThermalState::Ok, ThermalReason::Cooled);
                }
            }
        }
        self.check_budgets(now_ns)
    }

    /// Polls the configured sensor when the poll interval has elapsed, and
    /// always enforces the token/time budgets. Returns `false` to stop.
    pub fn check_now(&mut self) -> bool {
        let now_ns = self.clock.now_ns();
        if !self.active {
            if self.state == ThermalState::Cooldown
                && now_ns.saturating_sub(self.last_poll_ns) >= self.policy.poll_interval_ns
            {
                self.last_poll_ns = now_ns;
                let sample = self.read_sample();
                if self.sensor.is_some() {
                    self.observe_cooldown(now_ns, sample);
                } else if self.cooldown_remaining_ns(now_ns) == 0 {
                    self.set_state(ThermalState::Ok, ThermalReason::CooldownComplete);
                    self.cooldown_start_ns = None;
                }
            }
            return !self.is_halted();
        }
        if self.halted {
            return false;
        }
        if !self.check_budgets(now_ns) {
            return false;
        }
        if self.no_sensor_active {
            return true;
        }
        let interval = if self.brake.is_some_and(|b| !b.recovering) {
            self.policy.poll_interval_ns.min(BRAKE_POLL_NS)
        } else {
            self.policy.poll_interval_ns
        };
        if now_ns.saturating_sub(self.last_poll_ns) >= interval {
            self.last_poll_ns = now_ns;
            let sample = self.read_sample();
            return self.poll_at(now_ns, sample);
        }
        true
    }

    /// Records one generated token. Returns `false` once the token budget is
    /// exceeded or the run is halted.
    pub fn note_token(&mut self) -> bool {
        if !self.active {
            return true;
        }
        if self.halted {
            return false;
        }
        self.tokens = self.tokens.saturating_add(1);
        if self.tokens > self.token_limit {
            self.halted = true;
            self.reason = ThermalReason::TokenBudget;
            self.telemetry.termination = Some(ThermalReason::TokenBudget);
            return false;
        }
        true
    }

    /// Ends the active run. Normal and emergency-stopped runs enter
    /// `Cooldown`; `SensorFault` stays latched until [`ThermalGuard::reset`].
    pub fn end_run(&mut self, now_ns: u64) {
        if !self.active && self.state != ThermalState::EmergencyStop {
            return;
        }
        self.active = false;
        self.halted = false;
        self.no_sensor_active = false;
        // A row cap left by a brake stays until the next admission.
        self.brake = None;
        if self.state == ThermalState::SensorFault {
            return;
        }
        self.cooldown_after_stop = self.state == ThermalState::EmergencyStop;
        self.set_state(ThermalState::Cooldown, ThermalReason::RunEnded);
        self.cooldown_start_ns = Some(now_ns);
        if self.telemetry.termination.is_none() {
            self.telemetry.termination = Some(ThermalReason::RunEnded);
        }
    }

    pub fn finish_now(&mut self) {
        let now_ns = self.clock.now_ns();
        self.end_run(now_ns);
    }

    /// Ready when the previous run's cool-down elapsed; admission still
    /// requires a fresh validated reading `<= resume_below_millicelsius`.
    pub fn ready_for_next_rep(&self, now_ns: u64) -> bool {
        if self.state == ThermalState::Cooldown {
            self.cooldown_remaining_ns(now_ns) == 0
        } else {
            !matches!(
                self.state,
                ThermalState::SensorFault | ThermalState::EmergencyStop
            )
        }
    }

    /// Clears all run/timing state and telemetry, retaining policy/sensor.
    pub fn reset(&mut self) {
        let observer = self.state_observer;
        let hooks = self.brake_hooks;
        let trace = self.trace_hook;
        *self = Self::new(self.policy, self.sensor, self.clock);
        self.state_observer = observer;
        self.brake_hooks = hooks;
        self.trace_hook = trace;
    }

    /// One-line stop diagnostic body (`reason=... temp=...`).
    pub fn stop_fields(&self) -> (Option<ThermalReason>, Option<i32>) {
        (self.stop_reason(), self.telemetry.last_temp_mc)
    }
}

impl StepHook for ThermalGuard<'_> {
    fn between_layers(&mut self, _layer: usize) -> bool {
        self.check_now()
    }
}

/// Pure CPU-frequency thermal policy shared by `platform/alioth/src/cpufreq.rs`
/// and host tests. It never invents a frequency: every returned index is a
/// LUT row index bounded by `lut_len` read from the hardware LUT.
pub mod cpufreq_policy {
    use super::{SensorError, ThermalState};

    pub const THROTTLE_C: i32 = 85;
    pub const RESTORE_C: i32 = 75;
    pub const CRITICAL_C: i32 = 100;
    pub const THROTTLE_STEP: u32 = 3;
    pub const LUT_ROWS: usize = 40;
    pub const MIN_VALID_MC: i32 = super::DEFAULT_MIN_VALID_MILLICELSIUS;
    pub const MAX_VALID_MC: i32 = super::DEFAULT_MAX_VALID_MILLICELSIUS;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum FreqReason {
        Hold,
        Throttle,
        Restore,
        Critical,
        SensorFault,
        ImplausibleTemp,
        GuardStop,
        InvalidLut,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct FreqDecision {
        /// Valid LUT row index to write, or `None` to hold.
        pub index: Option<u32>,
        /// Request the failsafe reset (critical temperature).
        pub reset: bool,
        pub reason: FreqReason,
    }

    pub const HOLD: FreqDecision = FreqDecision {
        index: None,
        reset: false,
        reason: FreqReason::Hold,
    };

    /// A frequency request requires a plausible reading below the restore point.
    pub fn can_request_frequency(sample: Result<i32, SensorError>) -> bool {
        matches!(sample, Ok(mc) if (MIN_VALID_MC..RESTORE_C * 1_000).contains(&mc))
    }

    /// Maps `probe` / `max` / numeric bootarg to a valid LUT row of a domain
    /// with `lut_len` hardware-read rows. A zero-length LUT yields `None`
    /// (nothing is ever written).
    pub fn target_index(mode: &str, lut_len: usize) -> Option<u32> {
        let top = lut_len.checked_sub(1)? as u32;
        match mode {
            "probe" => None,
            "max" => Some(top),
            other => other.parse::<u32>().ok().map(|i| i.min(top)),
        }
    }

    /// True when the shared guard state must force the frequency to the
    /// lowest LUT row.
    pub fn guard_stops_frequency(state: ThermalState) -> bool {
        matches!(
            state,
            ThermalState::SensorFault | ThermalState::EmergencyStop
        )
    }

    /// Pure tick decision for one EPSS domain.
    pub fn decide(
        temp_mc: Result<i32, SensorError>,
        current_index: u32,
        target_index: u32,
        lut_len: usize,
    ) -> FreqDecision {
        if lut_len == 0 {
            return FreqDecision {
                index: None,
                reset: false,
                reason: FreqReason::InvalidLut,
            };
        }
        let top = (lut_len - 1) as u32;
        let target = target_index.min(top);
        let temp_mc = match temp_mc {
            Ok(mc) => mc,
            Err(_) => {
                return FreqDecision {
                    index: Some(0),
                    reset: false,
                    reason: FreqReason::SensorFault,
                };
            }
        };
        if !(MIN_VALID_MC..=MAX_VALID_MC).contains(&temp_mc) {
            return FreqDecision {
                index: Some(0),
                reset: false,
                reason: FreqReason::ImplausibleTemp,
            };
        }
        let temp_c = temp_mc / 1000;
        if temp_c >= CRITICAL_C {
            return FreqDecision {
                index: Some(0),
                reset: true,
                reason: FreqReason::Critical,
            };
        }
        if current_index > top {
            return FreqDecision {
                index: Some(0),
                reset: false,
                reason: FreqReason::GuardStop,
            };
        }
        let current = current_index;
        if temp_c >= THROTTLE_C {
            let next = current.saturating_sub(THROTTLE_STEP).min(top);
            return FreqDecision {
                index: if next != current { Some(next) } else { None },
                reset: false,
                reason: FreqReason::Throttle,
            };
        }
        if temp_c < RESTORE_C && current < target {
            let next = current.saturating_add(1).min(target).min(top);
            return FreqDecision {
                index: Some(next),
                reset: false,
                reason: FreqReason::Restore,
            };
        }
        HOLD
    }

    /// Samples in the rise window: the guard's 10 s at one tick check per 0.5 s.
    pub const RAMP_WINDOW: usize = 20;
    /// Rise within the window below which the ramp may speed up.
    pub const RAMP_UP_BELOW_MC: i32 = 3_000;
    /// Rise within the window at which the ramp slows down, well before the
    /// guard stops the run at [`super::DEFAULT_MAX_RISE_MILLICELSIUS`].
    pub const RAMP_DOWN_AT_MC: i32 = 5_000;
    /// Checks between two upward steps (1 s).
    pub const RAMP_UP_CHECKS: u32 = 2;

    /// Opt-in upper bound on the LUT index that warms the chip up gradually.
    /// It only ever lowers what [`decide_with_guard_state`] allows.
    #[derive(Clone, Copy, Debug)]
    pub struct RiseRamp {
        history: [i32; RAMP_WINDOW],
        len: usize,
        next: usize,
        since_up: u32,
        cap: u32,
    }

    impl Default for RiseRamp {
        fn default() -> Self {
            Self::new()
        }
    }

    impl RiseRamp {
        pub const fn new() -> Self {
            Self {
                history: [0; RAMP_WINDOW],
                len: 0,
                next: 0,
                since_up: 0,
                cap: 0,
            }
        }

        /// Back to the lowest row for a new run. Keeps the temperature history,
        /// so heat from before the run still counts.
        pub fn restart(&mut self) {
            self.cap = 0;
            self.since_up = 0;
        }

        pub fn cap(&self) -> u32 {
            self.cap
        }

        /// One tick check. A missing or implausible reading only holds the cap
        /// (the main policy already forces the lowest row for those).
        pub fn update(&mut self, sample: Result<i32, SensorError>) -> u32 {
            let Ok(mc) = sample else { return self.cap };
            if !(MIN_VALID_MC..=MAX_VALID_MC).contains(&mc) {
                return self.cap;
            }
            self.history[self.next] = mc;
            self.next = (self.next + 1) % RAMP_WINDOW;
            self.len = (self.len + 1).min(RAMP_WINDOW);
            let low = self.history[..self.len].iter().fold(mc, |a, &b| a.min(b));
            let rise = mc - low;
            self.since_up = self.since_up.saturating_add(1);
            if rise >= RAMP_DOWN_AT_MC {
                self.cap = self.cap.saturating_sub(THROTTLE_STEP);
                self.since_up = 0;
            } else if rise < RAMP_UP_BELOW_MC && self.since_up >= RAMP_UP_CHECKS {
                self.cap = (self.cap + 1).min(LUT_ROWS as u32 - 1);
                self.since_up = 0;
            }
            self.cap
        }
    }

    /// Wraps [`decide`] with the shared guard's terminal states: `SensorFault`
    /// or `EmergencyStop` always forces the lowest LUT row (index 0) when a
    /// usable LUT exists.
    pub fn decide_with_guard_state(
        guard_state: ThermalState,
        temp_mc: Result<i32, SensorError>,
        current_index: u32,
        target_index: u32,
        lut_len: usize,
    ) -> FreqDecision {
        let decision = decide(temp_mc, current_index, target_index, lut_len);
        if lut_len == 0
            || matches!(
                decision.reason,
                FreqReason::Critical | FreqReason::SensorFault | FreqReason::ImplausibleTemp
            )
        {
            return decision;
        }
        if guard_stops_frequency(guard_state) {
            return FreqDecision {
                index: Some(0),
                reset: false,
                reason: FreqReason::GuardStop,
            };
        }
        if guard_state == ThermalState::Throttled && decision.reason != FreqReason::GuardStop {
            let index = current_index.saturating_sub(THROTTLE_STEP);
            return FreqDecision {
                index: (index != current_index).then_some(index),
                reset: false,
                reason: FreqReason::Throttle,
            };
        }
        // Braking may restore: the brake's own row cap bounds it.
        if decision.reason == FreqReason::Restore
            && !matches!(guard_state, ThermalState::Ok | ThermalState::Braking)
        {
            return HOLD;
        }
        decision
    }
}

#[cfg(test)]
mod tests {
    use super::cpufreq_policy::*;
    use super::*;
    use core::cell::Cell;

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
        reads: Cell<u32>,
    }

    impl MockSensor {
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

    impl ThermalSensor for MockSensor {
        fn read_millicelsius(&self) -> Option<i32> {
            self.reads.set(self.reads.get() + 1);
            self.value.get()
        }
    }

    fn guard_with<'a>(
        policy: ThermalPolicy,
        sensor: Option<&'a MockSensor>,
        clock: &'a MockClock,
    ) -> ThermalGuard<'a> {
        let thermal: Option<&'a dyn ThermalSensor> = sensor.map(|s| s as &'a dyn ThermalSensor);
        ThermalGuard::new(policy, thermal, clock)
    }

    #[test]
    fn ramp_rises_slowly_when_flat_and_backs_off_before_the_guard_limit() {
        let mut r = RiseRamp::new();
        for _ in 0..20 {
            r.update(Ok(40_000));
        }
        assert_eq!(r.cap(), 10);
        // Between the two thresholds: hold.
        assert_eq!(r.update(Ok(44_000)), 10);
        // Fast rise: step down, still 3 C before the guard's stop.
        const { assert!(RAMP_DOWN_AT_MC < DEFAULT_MAX_RISE_MILLICELSIUS) };
        assert_eq!(r.update(Ok(45_000)), 10 - THROTTLE_STEP);
        for _ in 0..10 {
            r.update(Ok(46_000));
        }
        assert_eq!(r.cap(), 0);
        // Bad readings hold; a restart drops to the lowest row.
        assert_eq!(r.update(Err(SensorError::Unavailable)), 0);
        for _ in 0..60 {
            r.update(Ok(46_000));
        }
        assert!(r.cap() > 5);
        let held = r.cap();
        assert_eq!(r.update(Ok(i32::MAX)), held);
        r.restart();
        assert_eq!(r.cap(), 0);
    }

    #[test]
    fn missing_sensor_refuses_by_default_and_needs_explicit_bounded_opt_in() {
        let clock = MockClock::new(0);
        let mut guard = guard_with(ThermalPolicy::default(), None, &clock);
        assert_eq!(
            guard.begin_at(0, 64, 0, Err(SensorError::Unavailable)),
            Err(ThermalRefusal::NoSensor)
        );
        assert_eq!(guard.state(), ThermalState::SensorFault);
        assert_eq!(guard.stop_reason(), Some(ThermalReason::NoSensor));

        let mut bounded = guard_with(
            ThermalPolicy::default().with_no_sensor(NoSensorPolicy::BOUNDED_DEFAULT),
            None,
            &clock,
        );
        assert_eq!(
            bounded.begin_at(0, 257, 0, Err(SensorError::Unavailable)),
            Err(ThermalRefusal::NoSensor)
        );
        let mut bounded = guard_with(
            ThermalPolicy::default().with_no_sensor(NoSensorPolicy::BOUNDED_DEFAULT),
            None,
            &clock,
        );
        assert!(bounded
            .begin_at(0, 64, 0, Err(SensorError::Unavailable))
            .is_ok());
        assert_eq!(bounded.state(), ThermalState::Warning);
        assert_eq!(bounded.reason(), ThermalReason::NoSensorBounded);
        assert!(bounded.is_no_sensor_active());
        assert!(bounded.note_token());
        assert!(bounded.check_now()); // budget not due
        clock.set(NO_SENSOR_MAX_NS);
        assert!(!bounded.check_now());
        assert_eq!(bounded.stop_reason(), Some(ThermalReason::TimeBudget));
    }

    #[test]
    fn bootargs_require_explicit_bounded_opt_in() {
        assert_eq!(policy_for_bootargs(None).no_sensor, NoSensorPolicy::Refuse);
        let opt_in = policy_for_bootargs(Some("bmllm.mode=infer bmllm.thermal=allow-nosensor"));
        assert_eq!(opt_in.no_sensor, NoSensorPolicy::BOUNDED_DEFAULT);
        for args in [
            "bmllm.thermal=allow-nosensor bmllm.thermal=refuse-nosensor",
            "bmllm.thermal=allow-nosensor bmllm.thermal=typo",
        ] {
            assert_eq!(
                policy_for_bootargs(Some(args)).no_sensor,
                NoSensorPolicy::Refuse
            );
        }
    }

    #[test]
    fn invalid_sensor_at_start_is_refused() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(200_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert_eq!(
            guard.begin_now(10, 0),
            Err(ThermalRefusal::InvalidReading(200_000))
        );
        assert_eq!(guard.state(), ThermalState::SensorFault);
        assert_eq!(guard.telemetry().invalid, 1);
        assert_eq!(guard.telemetry().samples, 1);
        assert_eq!(guard.stop_reason(), Some(ThermalReason::InvalidReading));
        // Out-of-range low is also refused.
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert_eq!(
            guard.begin_at(0, 10, 0, Ok(-20_001)),
            Err(ThermalRefusal::InvalidReading(-20_001))
        );
    }

    #[test]
    fn repeated_invalid_readings_during_run_fault_after_configured_count() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(40_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(100, 60_000_000_000).is_ok());
        assert!(guard.poll_at(1_000_000_000, Ok(300_000)));
        assert_eq!(guard.state(), ThermalState::Warning);
        assert_eq!(guard.telemetry().invalid, 1);
        assert!(guard.poll_at(2_000_000_000, Ok(-50_000)));
        assert_eq!(guard.telemetry().invalid, 2);
        assert!(!guard.poll_at(3_000_000_000, Ok(180_000)));
        assert_eq!(guard.state(), ThermalState::SensorFault);
        assert_eq!(guard.stop_reason(), Some(ThermalReason::InvalidReading));
        assert_eq!(guard.telemetry().invalid, 3);
        // Last/min/max only reflect valid readings.
        assert_eq!(guard.telemetry().last_temp_mc, Some(40_000));
        assert_eq!(guard.telemetry().max_temp_mc, Some(40_000));
        assert_eq!(guard.telemetry().min_temp_mc, Some(40_000));
    }

    #[test]
    fn sensor_lost_mid_run_is_sensor_fault_and_stops() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(42_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(100, 60_000_000_000).is_ok());
        sensor.set(Some(43_000));
        clock.set(1_000_000_000);
        assert!(guard.check_now());
        sensor.set(None);
        clock.set(2_000_000_000);
        assert!(!guard.check_now());
        assert_eq!(guard.state(), ThermalState::SensorFault);
        assert_eq!(guard.stop_reason(), Some(ThermalReason::SensorLost));
        assert!(!guard.between_layers(0));
        assert_eq!(guard.telemetry().samples, 3);
        assert_eq!(guard.telemetry().invalid, 1);
    }

    #[test]
    fn unexpected_sensor_error_is_modeled_as_err_and_faults_fail_closed() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(40_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(4, 60_000_000_000).is_ok());
        assert!(!guard.poll_at(1_000_000_000, Err(SensorError::BusFault)));
        assert_eq!(guard.state(), ThermalState::SensorFault);
        assert_eq!(
            guard.stop_reason(),
            Some(ThermalReason::UnexpectedSensorError)
        );
        assert_eq!(guard.telemetry().invalid, 1);
        // SensorFault is latched until reset.
        clock.set(2_000_000_000);
        guard.end_run(2_000_000_000);
        assert_eq!(guard.state(), ThermalState::SensorFault);
        assert_eq!(
            guard.begin_now(4, 0),
            Err(ThermalRefusal::Faulted(ThermalState::SensorFault))
        );
    }

    #[test]
    fn hot_sensor_admission_refusal_is_emergency_stop_for_cpufreq_observer() {
        use core::sync::atomic::{AtomicU8, Ordering};
        static OBSERVED: AtomicU8 = AtomicU8::new(0);
        fn observe(state: ThermalState) {
            OBSERVED.store(state as u8, Ordering::SeqCst);
        }
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(72_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        guard.set_state_observer(observe);
        assert_eq!(
            guard.begin_now(16, 0),
            Err(ThermalRefusal::OverTemperature(72_000))
        );
        assert_eq!(guard.state(), ThermalState::EmergencyStop);
        assert_eq!(guard.stop_reason(), Some(ThermalReason::OverTemperature));
        assert_eq!(
            OBSERVED.load(Ordering::SeqCst),
            ThermalState::EmergencyStop as u8
        );
        // After end_run the guard enters cooldown and stays cool-down gated.
        guard.end_run(0);
        assert_eq!(guard.state(), ThermalState::Cooldown);
        sensor.set(Some(45_000));
        assert_eq!(
            guard.begin_now(16, 0),
            Err(ThermalRefusal::Cooldown(DEFAULT_COOL_DOWN_NS))
        );
    }

    #[test]
    fn a_chat_waits_only_while_warm_after_a_stop_or_without_a_reading() {
        let left = 60_000_000_000;
        assert_eq!(chat_pause_ns(left, false, Some(49_999), 50_000), 0);
        assert_eq!(chat_pause_ns(left, false, Some(50_000), 50_000), left);
        assert_eq!(chat_pause_ns(left, true, Some(30_000), 50_000), left);
        assert_eq!(chat_pause_ns(left, false, None, 50_000), left);
        assert_eq!(chat_pause_ns(0, true, None, 50_000), 0);
    }

    #[test]
    fn a_cool_phone_may_go_on_at_once_but_not_after_a_stop() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(49_000));
        let policy = ThermalPolicy {
            resume_at_once_below_millicelsius: Some(50_000),
            ..ThermalPolicy::default()
        };
        let mut guard = guard_with(policy, Some(&sensor), &clock);
        assert!(guard.begin_now(16, 0).is_ok());
        guard.end_run(0);
        sensor.set(Some(50_000));
        assert_eq!(
            guard.begin_now(16, 0),
            Err(ThermalRefusal::Cooldown(DEFAULT_COOL_DOWN_NS))
        );
        sensor.set(Some(49_999));
        assert!(guard.begin_now(16, 0).is_ok());
        // An emergency stop is followed by the whole cool-down.
        sensor.set(Some(72_000));
        clock.set(1_000_000_000);
        assert!(!guard.check_now());
        guard.end_run(1_000_000_000);
        sensor.set(Some(40_000));
        assert_eq!(
            guard.begin_now(16, 0),
            Err(ThermalRefusal::Cooldown(DEFAULT_COOL_DOWN_NS))
        );
        clock.set(61_000_000_000);
        assert!(guard.begin_now(16, 0).is_ok());
        // Without the option the time always counts.
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(16, 0).is_ok());
        guard.end_run(61_000_000_000);
        assert!(guard.begin_now(16, 0).is_err());
    }

    #[test]
    fn excessive_temperature_emergency_stops_and_telemetry_records_it() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(58_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(100, 60_000_000_000).is_ok());
        assert_eq!(guard.state(), ThermalState::Ok);
        sensor.set(Some(61_000));
        clock.set(1_000_000_000);
        assert!(guard.check_now());
        assert_eq!(guard.state(), ThermalState::Warning);
        sensor.set(Some(65_500));
        clock.set(2_000_000_000);
        assert!(guard.check_now());
        assert_eq!(guard.state(), ThermalState::Throttled);
        sensor.set(Some(70_000));
        clock.set(3_000_000_000);
        assert!(!guard.check_now());
        assert_eq!(guard.state(), ThermalState::EmergencyStop);
        assert_eq!(guard.stop_reason(), Some(ThermalReason::OverTemperature));
        let t = guard.telemetry();
        assert_eq!(t.last_temp_mc, Some(70_000));
        assert_eq!(t.min_temp_mc, Some(58_000));
        assert_eq!(t.max_temp_mc, Some(70_000));
        assert_eq!(t.samples, 4);
        assert_eq!(t.invalid, 0);
        assert!(t.throttle_events >= 2);
        assert_eq!(t.termination, Some(ThermalReason::OverTemperature));
    }

    #[test]
    fn rapid_rise_stops_before_ceiling() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(40_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(100, 60_000_000_000).is_ok());
        sensor.set(Some(45_000));
        clock.set(1_000_000_000);
        assert!(guard.check_now());
        sensor.set(Some(49_000)); // 9 C above baseline, still below 60 C warn
        clock.set(2_000_000_000);
        assert!(!guard.check_now());
        assert_eq!(guard.state(), ThermalState::EmergencyStop);
        assert_eq!(guard.stop_reason(), Some(ThermalReason::RapidRise));
    }

    #[test]
    fn slow_warm_survives_as_old_samples_expire() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(40_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(100, 60_000_000_000).is_ok());
        sensor.set(Some(47_000));
        clock.set(10_000_000_000);
        assert!(guard.check_now());
        assert_eq!(guard.state(), ThermalState::Ok);
        sensor.set(Some(50_000));
        clock.set(20_000_000_000);
        assert!(guard.check_now());
        assert_eq!(guard.state(), ThermalState::Ok);
    }

    #[test]
    fn rapid_rise_uses_lowest_recent_sample_across_window_boundary() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(45_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(100, 0).is_ok());
        for (second, temp) in [(9, 40_000), (10, 45_000), (11, 48_000)] {
            sensor.set(Some(temp));
            clock.set(second * 1_000_000_000);
            assert_eq!(guard.check_now(), second != 11);
        }
        assert_eq!(guard.stop_reason(), Some(ThermalReason::RapidRise));
    }

    #[test]
    fn cooldown_then_cool_recovery_allows_next_run() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(40_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(100, 60_000_000_000).is_ok());
        sensor.set(Some(72_000));
        clock.set(1_000_000_000);
        assert!(!guard.check_now());
        assert_eq!(guard.state(), ThermalState::EmergencyStop);
        guard.end_run(1_000_000_000);
        assert_eq!(guard.state(), ThermalState::Cooldown);
        assert_eq!(guard.cooldown_remaining_ns(31_000_000_000), 30_000_000_000);
        // Still in cool-down: refused even if cool.
        sensor.set(Some(40_000));
        clock.set(31_000_000_000);
        assert_eq!(
            guard.begin_now(10, 0),
            Err(ThermalRefusal::Cooldown(30_000_000_000))
        );
        // Cool-down elapsed but still warm: refused with one poll interval.
        clock.set(61_000_000_000);
        sensor.set(Some(60_000));
        assert_eq!(
            guard.begin_now(10, 0),
            Err(ThermalRefusal::Cooldown(DEFAULT_POLL_INTERVAL_NS))
        );
        // Cool-down elapsed and cool: recovers to Ok and admits.
        sensor.set(Some(45_000));
        assert_eq!(guard.begin_now(10, 0), Ok(()));
        assert_eq!(guard.state(), ThermalState::Ok);
        assert_eq!(guard.reason(), ThermalReason::StartOk);
    }

    #[test]
    fn cooldown_observes_poll_and_can_recover_without_new_admission() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(40_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(10, 0).is_ok());
        guard.end_run(0);
        assert_eq!(guard.state(), ThermalState::Cooldown);
        sensor.set(Some(40_000));
        clock.set(30_000_000_000);
        assert!(guard.check_now());
        assert_eq!(guard.state(), ThermalState::Cooldown);
        clock.set(60_000_000_000);
        assert!(guard.check_now());
        assert_eq!(guard.state(), ThermalState::Ok);
        assert_eq!(guard.reason(), ThermalReason::CooldownComplete);
        assert!(guard.ready_for_next_rep(60_000_000_000));
    }

    #[test]
    fn token_and_time_budgets_halt_the_run() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(40_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(2, 1_000).is_ok());
        assert!(guard.note_token());
        assert!(guard.note_token());
        assert!(!guard.note_token());
        assert_eq!(guard.stop_reason(), Some(ThermalReason::TokenBudget));
        assert_eq!(guard.generated_tokens(), 3);

        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_at(0, 10, 5_000, Ok(40_000)).is_ok());
        assert!(guard.poll_at(4_999, Ok(40_000)));
        assert!(!guard.poll_at(5_000, Ok(40_000)));
        assert_eq!(guard.stop_reason(), Some(ThermalReason::TimeBudget));
    }

    #[test]
    fn poll_interval_throttles_sensor_reads() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(40_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(100, 60_000_000_000).is_ok());
        assert_eq!(sensor.reads(), 1);
        clock.set(500_000_000);
        assert!(guard.check_now());
        assert_eq!(sensor.reads(), 1);
        clock.set(1_000_000_000);
        assert!(guard.check_now());
        assert_eq!(sensor.reads(), 2);
    }

    #[test]
    fn reset_clears_fault_and_telemetry() {
        let clock = MockClock::new(0);
        let sensor = MockSensor::new(Some(40_000));
        let mut guard = guard_with(ThermalPolicy::default(), Some(&sensor), &clock);
        assert!(guard.begin_now(10, 0).is_ok());
        assert!(!guard.poll_at(1_000_000_000, Err(SensorError::BusFault)));
        assert_eq!(guard.state(), ThermalState::SensorFault);
        guard.reset();
        assert_eq!(guard.state(), ThermalState::Ok);
        assert_eq!(guard.telemetry(), ThermalTelemetry::default());
        sensor.set(Some(35_000));
        assert_eq!(guard.begin_now(10, 0), Ok(()));
    }

    #[test]
    fn cpufreq_target_index_only_uses_hardware_lut_rows() {
        assert_eq!(target_index("probe", 40), None);
        assert_eq!(target_index("max", 40), Some(39));
        assert_eq!(target_index("0", 40), Some(0));
        assert_eq!(target_index("12", 10), Some(9));
        assert_eq!(target_index("999", 10), Some(9));
        assert_eq!(target_index("max", 0), None);
        assert_eq!(target_index("3", 0), None);
        assert_eq!(target_index("bogus", 40), None);
    }

    #[test]
    fn cpufreq_boot_requires_a_cool_plausible_reading() {
        assert!(can_request_frequency(Ok(74_999)));
        assert!(!can_request_frequency(Ok(75_000)));
        assert!(!can_request_frequency(Ok(-20_001)));
        assert!(!can_request_frequency(Err(SensorError::Unavailable)));
    }

    #[test]
    fn cpufreq_mode_throttle_holds_and_critical_reset_takes_priority() {
        let warm = decide_with_guard_state(ThermalState::Throttled, Ok(65_000), 10, 39, 40);
        assert_eq!(warm.index, Some(7));
        assert_eq!(warm.reason, FreqReason::Throttle);
        let cooldown = decide_with_guard_state(ThermalState::Cooldown, Ok(50_000), 0, 39, 40);
        assert_eq!(cooldown, HOLD);
        for state in [ThermalState::EmergencyStop, ThermalState::SensorFault] {
            let critical = decide_with_guard_state(state, Ok(100_000), 99, 39, 40);
            assert_eq!(critical.index, Some(0));
            assert_eq!(critical.reason, FreqReason::Critical);
            assert!(critical.reset);
        }
    }

    #[test]
    fn cpufreq_throttle_recover_and_fault_drop() {
        // At 85 C step down 3 rows, never below 0 or above LUT top.
        let d = decide(Ok(85_000), 39, 39, 40);
        assert_eq!(d.index, Some(36));
        assert_eq!(d.reason, FreqReason::Throttle);
        assert_eq!(decide(Ok(86_000), 2, 39, 40).index, Some(0));
        assert_eq!(decide(Ok(86_000), 0, 39, 40).index, None);
        // Below 75 C restore +1 toward target.
        let d = decide(Ok(70_000), 10, 39, 40);
        assert_eq!(d.index, Some(11));
        assert_eq!(d.reason, FreqReason::Restore);
        assert_eq!(decide(Ok(80_000), 10, 39, 40), HOLD);
        // Above 100 C drop lowest and request failsafe reset.
        let d = decide(Ok(100_000), 39, 39, 40);
        assert_eq!(d.index, Some(0));
        assert!(d.reset);
        assert_eq!(d.reason, FreqReason::Critical);
        // Sensor failure / implausible temperature drops to lowest row.
        assert_eq!(
            decide(Err(SensorError::Unavailable), 39, 39, 40).reason,
            FreqReason::SensorFault
        );
        assert_eq!(
            decide(Err(SensorError::Unavailable), 39, 39, 40).index,
            Some(0)
        );
        assert_eq!(
            decide(Ok(200_000), 39, 39, 40).reason,
            FreqReason::ImplausibleTemp
        );
        assert_eq!(decide(Ok(-40_000), 39, 39, 40).index, Some(0));
        // Corrupt current index above top is dropped to 0; empty LUT never writes.
        assert_eq!(decide(Ok(40_000), 99, 39, 40).index, Some(0));
        assert_eq!(decide(Ok(40_000), 10, 39, 0).index, None);
    }

    #[test]
    fn cpufreq_guard_sensor_fault_and_emergency_stop_drop_to_lowest_row() {
        assert!(guard_stops_frequency(ThermalState::SensorFault));
        assert!(guard_stops_frequency(ThermalState::EmergencyStop));
        assert!(!guard_stops_frequency(ThermalState::Ok));
        assert!(!guard_stops_frequency(ThermalState::Warning));
        assert!(!guard_stops_frequency(ThermalState::Throttled));
        assert!(!guard_stops_frequency(ThermalState::Cooldown));
        for state in [ThermalState::SensorFault, ThermalState::EmergencyStop] {
            let d = decide_with_guard_state(state, Ok(40_000), 39, 39, 40);
            assert_eq!(d.index, Some(0));
            assert_eq!(d.reason, FreqReason::GuardStop);
            let d = decide_with_guard_state(state, Ok(40_000), 39, 39, 0);
            assert_eq!(d.index, None);
        }
        assert_eq!(
            decide_with_guard_state(ThermalState::Ok, Ok(40_000), 10, 39, 40).index,
            Some(11)
        );
    }
}
