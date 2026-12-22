//! Step 6: thermal-sensor failure simulation through the benchmark
//! `ThermalGate` (`thermal_guard.rs` is not in this base; Agent A owns it).
//! A scripted temperature timeline drives a real inference loop: the gate is
//! the `StepHook`, so a thermal stop must actually cancel `Session::decode`.

use backend_scalar::Scalar;
use benchmark::thermal_gate::{
    Admission, ThermalGate, ThermalLimits, ThermalRefusal, ThermalStop, NO_SENSOR_MAX_TOKENS,
};
use inference_core::{InferenceError, NoHook, StepHook};
use platform_api::{Clock, InlinePool, ThermalSensor};
use reliability::Fixture;
use std::cell::Cell;

/// Manually advanced clock.
struct TestClock(Cell<u64>);
impl Clock for TestClock {
    fn now_ns(&self) -> u64 {
        self.0.get()
    }
}

/// Sensor whose reading is a pure function of the clock (a scripted timeline).
struct Scripted<'c> {
    clock: &'c TestClock,
    f: fn(u64) -> Option<i32>,
}
impl ThermalSensor for Scripted<'_> {
    fn read_millicelsius(&self) -> Option<i32> {
        (self.f)(self.clock.now_ns())
    }
}

const S: u64 = 1_000_000_000;

/// Advances the clock by `dt` per layer callback, then asks the gate.
struct Ticking<'g, 'a> {
    gate: &'g mut ThermalGate<'a>,
    clock: &'a TestClock,
    dt: u64,
}
impl StepHook for Ticking<'_, '_> {
    fn between_layers(&mut self, layer: usize) -> bool {
        self.clock.0.set(self.clock.0.get() + self.dt);
        self.gate.between_layers(layer)
    }
}

/// Decodes until the gate stops it (or `max` tokens). Returns (tokens done,
/// terminal error). The session must stay consistent either way.
fn run_decode<'a>(
    fx: &Fixture<'_>,
    gate: &mut ThermalGate<'a>,
    clock: &'a TestClock,
    dt: u64,
    max: usize,
) -> (usize, Option<InferenceError>) {
    let mut s = fx.session(512);
    let pool = InlinePool;
    s.prefill(&[1, 2, 3], &Scalar, &pool, &mut NoHook).unwrap();
    let mut done = 0;
    while done < max {
        let r = s.decode(
            (done as u32 % 7) + 1,
            &Scalar,
            &pool,
            &mut Ticking { gate, clock, dt },
        );
        match r {
            Ok(()) => {
                done += 1;
                assert_eq!(s.position(), 3 + done);
                if !gate.note_token() {
                    return (done, None);
                }
            }
            Err(e) => {
                assert_eq!(s.position(), 3 + done, "interrupted token must not commit");
                return (done, Some(e));
            }
        }
    }
    (done, None)
}

#[test]
fn missing_sensor_is_bounded() {
    let clock = TestClock(Cell::new(0));
    let mut gate = ThermalGate::new(ThermalLimits::default(), None, &clock);
    // Sustained run refused outright.
    assert_eq!(
        gate.begin_run_now(10_000, 600 * S),
        Admission::Refused(ThermalRefusal::NoValidatedSensor)
    );
    assert!(!gate.is_running());
    // Short run admitted under the bounded envelope, token budget enforced.
    let adm = gate.begin_run_now(100, 10 * S);
    assert!(matches!(adm, Admission::Allowed { bounded: true, .. }));
    let mut allowed = 0;
    while gate.note_token() {
        allowed += 1;
        assert!(allowed <= NO_SENSOR_MAX_TOKENS + 1);
    }
    assert_eq!(allowed, NO_SENSOR_MAX_TOKENS);
    assert_eq!(gate.stop_reason(), Some(ThermalStop::TokenBudget));
    assert!(!gate.check(0), "latched stop keeps refusing");
}

#[test]
fn sensor_lost_mid_run_cancels_inference() {
    let Some(bytes) = reliability::model_bytes(reliability::TINY) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let clock = TestClock(Cell::new(0));
    // Valid for 5 s, then gone.
    let sensor = Scripted {
        clock: &clock,
        f: |t| (t < 5 * S).then_some(40_000),
    };
    let mut gate = ThermalGate::new(ThermalLimits::default(), Some(&sensor), &clock);
    assert!(gate.begin_run_now(1000, 600 * S).is_allowed());
    let layers = fx.model.config.n_layers as u64;
    // ~1 token per `layers*dt`; reach 5 s well inside 1000 tokens.
    let dt = 5 * S / (layers * 20);
    let (done, err) = run_decode(&fx, &mut gate, &clock, dt, 1000);
    assert_eq!(err, Some(InferenceError::Cancelled));
    assert!((15..30).contains(&done), "stopped after {done} tokens");
    assert_eq!(gate.stop_reason(), Some(ThermalStop::SensorLost));
}

#[test]
fn over_temperature_stops_and_refuses_hot_admission() {
    let Some(bytes) = reliability::model_bytes(reliability::TINY) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let clock = TestClock(Cell::new(0));
    // Slow ramp 40 C at 0.5 C/s (+5 C per 10 s window: below the rapid-rise
    // limit), reaching 70 C after 60 s.
    let sensor = Scripted {
        clock: &clock,
        f: |t| Some(40_000 + (t / (S / 1000) / 2) as i32),
    };
    let mut gate = ThermalGate::new(ThermalLimits::default(), Some(&sensor), &clock);
    assert!(gate.begin_run_now(100_000, 600 * S).is_allowed());
    let layers = fx.model.config.n_layers as u64;
    let (_, err) = run_decode(&fx, &mut gate, &clock, S / (layers * 2), 100_000);
    assert_eq!(err, Some(InferenceError::Cancelled));
    assert_eq!(gate.stop_reason(), Some(ThermalStop::OverTemperature));
    assert!(gate.last_temperature_mc().unwrap() >= 70_000);
    gate.end_run(clock.now_ns());
    // Still hot: a new run is refused and the gate is not ready.
    assert_eq!(
        gate.begin_run_now(10, S),
        Admission::Refused(ThermalRefusal::OverTemperature)
    );
    assert!(!gate.ready_for_next_rep(clock.now_ns() + 3600 * S));
}

#[test]
fn rapid_rise_below_max_stops() {
    let Some(bytes) = reliability::model_bytes(reliability::TINY) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let clock = TestClock(Cell::new(0));
    // +12 C in 10 s starting at 30 C: peaks at 42 C, far below 70 C.
    let sensor = Scripted {
        clock: &clock,
        f: |t| Some(30_000 + (t.min(10 * S) / (S / 1000) * 12 / 10) as i32),
    };
    let mut gate = ThermalGate::new(ThermalLimits::default(), Some(&sensor), &clock);
    assert!(gate.begin_run_now(100_000, 600 * S).is_allowed());
    let layers = fx.model.config.n_layers as u64;
    let (_, err) = run_decode(&fx, &mut gate, &clock, S / (layers * 2), 100_000);
    assert_eq!(err, Some(InferenceError::Cancelled));
    assert_eq!(gate.stop_reason(), Some(ThermalStop::RapidRise));
    assert!(gate.last_temperature_mc().unwrap() < 70_000);
}

#[test]
fn healthy_run_completes_and_cooldown_is_enforced() {
    let Some(bytes) = reliability::model_bytes(reliability::TINY) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let clock = TestClock(Cell::new(0));
    let sensor = Scripted {
        clock: &clock,
        f: |_| Some(45_000),
    };
    let limits = ThermalLimits::default();
    let mut gate = ThermalGate::new(limits, Some(&sensor), &clock);
    assert!(gate.begin_run_now(20, 600 * S).is_allowed());
    let (done, err) = run_decode(&fx, &mut gate, &clock, 1_000_000, 20);
    assert_eq!((done, err), (20, None));
    assert_eq!(gate.stop_reason(), None);
    gate.end_run(clock.now_ns());
    assert!(!gate.ready_for_next_rep(clock.now_ns() + limits.cool_down_ns / 2));
    assert!(gate.ready_for_next_rep(clock.now_ns() + limits.cool_down_ns));
    // Reset clears a latched stop so the next run starts clean.
    gate.reset();
    assert_eq!(gate.stop_reason(), None);
    assert!(gate.begin_run_now(5, S).is_allowed());
}

#[test]
fn sensor_that_never_validates_then_appears_is_not_trusted_mid_run() {
    // Admitted under the bounded no-sensor envelope: a sensor appearing during
    // the run does not extend the budget.
    let clock = TestClock(Cell::new(0));
    let sensor = Scripted {
        clock: &clock,
        f: |t| (t > 2 * S).then_some(40_000),
    };
    let mut gate = ThermalGate::new(ThermalLimits::default(), Some(&sensor), &clock);
    let adm = gate.begin_run_now(100, 10 * S);
    assert!(matches!(adm, Admission::Allowed { bounded: true, .. }));
    clock.0.set(3 * S);
    assert!(gate.check(3 * S));
    // The bounded envelope is the fixed 30 s cap (not the requested 10 s).
    clock.0.set(31 * S);
    assert!(!gate.check(31 * S));
    assert_eq!(gate.stop_reason(), Some(ThermalStop::TimeBudget));
}
