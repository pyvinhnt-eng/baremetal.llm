//! Brake tests. Everything driven by `SimChip` is SIMULATED, not phone data.

use super::*;
use crate::governor::tests::SimChip;
use crate::thermal_guard::cpufreq_policy::{decide_with_guard_state, LUT_ROWS};
use crate::thermal_guard::{SensorError, ThermalGuard, ThermalPolicy, ThermalReason, ThermalState};
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use platform_api::{Clock, ThermalSensor};
extern crate std;
use std::{println, thread_local};

const S: u64 = 1_000_000_000;
const MS: u64 = 1_000_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Clocks {
    Real,
    Uncontrolled,
    NeverLow,
}

thread_local! {
    static CLOCKS: Cell<Clocks> = const { Cell::new(Clocks::Real) };
    /// Row the simulated hardware runs at.
    static ROW: Cell<u32> = const { Cell::new(0) };
    static CAP: Cell<u32> = const { Cell::new(NO_CAP) };
    static TOP: Cell<u32> = const { Cell::new(10) };
    static EVENTS: RefCell<Vec<BrakeEvent>> = const { RefCell::new(Vec::new()) };
}

fn readback() -> ClockReadback {
    match CLOCKS.get() {
        Clocks::Uncontrolled => ClockReadback::Uncontrolled,
        clocks => ClockReadback::Controlled {
            low: clocks == Clocks::Real && ROW.get() == 0,
            top_row: TOP.get(),
        },
    }
}

fn hooks(limits: BrakeLimits) -> BrakeHooks {
    CLOCKS.set(Clocks::Real);
    ROW.set(0);
    CAP.set(NO_CAP);
    TOP.set(10);
    EVENTS.with_borrow_mut(Vec::clear);
    BrakeHooks {
        readback,
        set_row_cap: |cap| CAP.set(cap),
        event: |e| EVENTS.with_borrow_mut(|v| v.push(e)),
        limits,
    }
}

fn kinds() -> Vec<BrakeEventKind> {
    EVENTS.with_borrow(|v| v.iter().map(|e| e.kind).collect())
}

struct TestClock(Cell<u64>);
impl Clock for TestClock {
    fn now_ns(&self) -> u64 {
        self.0.get()
    }
}
struct TestSensor(Cell<Option<i32>>);
impl ThermalSensor for TestSensor {
    fn read_millicelsius(&self) -> Option<i32> {
        self.0.get()
    }
}

struct Rig {
    clock: TestClock,
    sensor: TestSensor,
}

impl Rig {
    fn new() -> Self {
        Self {
            clock: TestClock(Cell::new(0)),
            sensor: TestSensor(Cell::new(Some(40_000))),
        }
    }

    fn guard(&self, policy: ThermalPolicy) -> ThermalGuard<'_> {
        ThermalGuard::new(policy, Some(&self.sensor), &self.clock)
    }

    /// Admitted at 40 C, then a rapid rise to 48 C at t = 1 s. Clocks read
    /// low from then on unless a test says otherwise.
    fn braked(&self, limits: BrakeLimits, policy: ThermalPolicy) -> ThermalGuard<'_> {
        let mut g = self.guard(policy);
        g.set_brake_hooks(hooks(limits));
        g.begin_at(0, 1_000, 0, Ok(40_000)).unwrap();
        ROW.set(10);
        assert!(g.poll_at(S, Ok(48_000)));
        assert_eq!(g.state(), ThermalState::Braking);
        assert_eq!(CAP.get(), 0);
        ROW.set(0);
        g
    }

    fn default_braked(&self) -> ThermalGuard<'_> {
        self.braked(BrakeLimits::DEFAULT, ThermalPolicy::default())
    }
}

/// Feeds `(milliseconds, temperature)` samples; returns the stop reason.
fn feed(g: &mut ThermalGuard<'_>, samples: &[(u64, i32)]) -> Option<ThermalReason> {
    for &(ms, mc) in samples {
        if !g.poll_at(ms * MS, Ok(mc)) {
            return g.stop_reason();
        }
    }
    None
}

/// 48 C entry at 1 s, then flat at 46.5 C until recovery starts.
const COOL_HOLD: [(u64, i32); 3] = [(1_500, 46_500), (3_000, 46_500), (4_500, 46_500)];

#[test]
fn without_hooks_a_rapid_rise_stops_exactly_as_before() {
    let rig = Rig::new();
    let mut g = rig.guard(ThermalPolicy::default());
    g.begin_at(0, 8, 0, Ok(40_000)).unwrap();
    assert!(!g.poll_at(S, Ok(48_000)));
    assert_eq!(g.state(), ThermalState::EmergencyStop);
    assert_eq!(g.stop_reason(), Some(ThermalReason::RapidRise));
    assert_eq!(g.telemetry().brakes, 0);
}

#[test]
fn uncontrolled_clocks_stop_immediately() {
    let rig = Rig::new();
    let mut g = rig.guard(ThermalPolicy::default());
    g.set_brake_hooks(hooks(BrakeLimits::DEFAULT));
    CLOCKS.set(Clocks::Uncontrolled);
    g.begin_at(0, 8, 0, Ok(40_000)).unwrap();
    assert!(!g.poll_at(S, Ok(48_000)));
    assert_eq!(g.stop_reason(), Some(ThermalReason::RapidRise));
    assert!(kinds().is_empty());
}

#[test]
fn entry_is_refused_at_the_throttle_temperature() {
    for (mc, brakes) in [(64_999, 1), (65_000, 0)] {
        let rig = Rig::new();
        let mut g = rig.guard(ThermalPolicy::default());
        g.set_brake_hooks(hooks(BrakeLimits::DEFAULT));
        g.begin_at(0, 8, 0, Ok(56_000)).unwrap();
        assert_eq!(g.poll_at(S, Ok(mc)), brakes == 1, "{mc}");
        assert_eq!(g.telemetry().brakes, brakes);
    }
}

#[test]
fn confirm_deadline_boundaries() {
    // Entry at 1 s; the deadline is 3 s.
    let rig = Rig::new();
    let mut g = rig.default_braked();
    assert_eq!(feed(&mut g, &[(3_000, 47_000)]), None);
    assert!(kinds().contains(&BrakeEventKind::Confirmed));

    let mut g = rig.default_braked();
    CLOCKS.set(Clocks::NeverLow);
    assert_eq!(feed(&mut g, &[(2_999, 47_000)]), None);
    assert_eq!(
        feed(&mut g, &[(3_000, 47_000)]),
        Some(ThermalReason::BrakeUnconfirmed)
    );

    // A late first poll that reads low confirms: a long engine step must not
    // turn a brake that took effect into a stop.
    let mut g = rig.default_braked();
    assert_eq!(feed(&mut g, &[(3_001, 47_000)]), None);
    assert!(kinds().contains(&BrakeEventKind::Confirmed));

    // Late and not low still stops.
    let mut g = rig.default_braked();
    CLOCKS.set(Clocks::NeverLow);
    assert_eq!(
        feed(&mut g, &[(9_000, 47_000)]),
        Some(ThermalReason::BrakeUnconfirmed)
    );
}

#[test]
fn a_clock_that_leaves_the_low_row_stops() {
    let rig = Rig::new();
    let mut g = rig.default_braked();
    assert_eq!(feed(&mut g, &[(1_500, 47_000)]), None);
    ROW.set(3);
    assert_eq!(
        feed(&mut g, &[(2_000, 47_000)]),
        Some(ThermalReason::BrakeClockLost)
    );

    let mut g = rig.default_braked();
    CLOCKS.set(Clocks::Uncontrolled);
    assert_eq!(
        feed(&mut g, &[(1_500, 47_000)]),
        Some(ThermalReason::BrakeClockLost)
    );
}

#[test]
fn overshoot_boundary() {
    let rig = Rig::new();
    let mut g = rig.default_braked();
    assert_eq!(feed(&mut g, &[(1_500, 50_999)]), None);
    assert_eq!(
        feed(&mut g, &[(2_000, 51_000)]),
        Some(ThermalReason::BrakeOvershoot)
    );
    assert_eq!(g.state(), ThermalState::EmergencyStop);
}

#[test]
fn the_throttle_temperature_stops_a_brake() {
    for recovering in [false, true] {
        let rig = Rig::new();
        let mut g = rig.default_braked();
        if recovering {
            assert_eq!(feed(&mut g, &COOL_HOLD), None);
        }
        assert_eq!(
            feed(&mut g, &[(5_000, 65_000)]),
            Some(ThermalReason::BrakeHot)
        );
    }
}

#[test]
fn settle_deadline_boundaries() {
    // Rises 0.6 C every 2 s: never flat for 3 s, never 3 C above entry.
    let creep = [(2_000, 48_600), (4_000, 49_200), (6_000, 49_800)];
    let rig = Rig::new();
    let mut g = rig.default_braked();
    assert_eq!(feed(&mut g, &creep), None);
    assert_eq!(feed(&mut g, &[(6_999, 49_800)]), None);
    assert_eq!(
        feed(&mut g, &[(7_000, 49_800)]),
        Some(ThermalReason::BrakeStillRising)
    );
}

#[test]
fn flat_and_hysteresis_boundaries() {
    let rig = Rig::new();
    // 1 C below entry and flat for exactly 3 s from t = 1.5 s: recovers.
    let mut g = rig.default_braked();
    feed(&mut g, &[(1_500, 47_000), (3_999, 47_000)]);
    assert!(!kinds().contains(&BrakeEventKind::Recovering));
    feed(&mut g, &[(4_000, 47_000)]);
    assert!(kinds().contains(&BrakeEventKind::Recovering));

    // 0.999 C below entry is not enough, however long it stays flat.
    let mut g = rig.default_braked();
    assert_eq!(
        feed(
            &mut g,
            &[(1_500, 47_001), (4_500, 47_001), (60_000, 47_001)]
        ),
        None
    );
    assert!(!kinds().contains(&BrakeEventKind::Recovering));
    assert_eq!(CAP.get(), 0);

    // +501 mC over the low point restarts the flat window; +500 does not.
    for (bump, recovered) in [(46_500, true), (46_501, false)] {
        let mut g = rig.default_braked();
        feed(&mut g, &[(1_500, 46_000), (2_000, bump), (4_500, bump)]);
        assert_eq!(
            kinds().contains(&BrakeEventKind::Recovering),
            recovered,
            "{bump}"
        );
    }
}

#[test]
fn recovery_steps_one_row_at_a_time_and_releases_at_the_top_row() {
    let rig = Rig::new();
    let mut g = rig.default_braked();
    TOP.set(4);
    assert_eq!(feed(&mut g, &COOL_HOLD), None);
    assert_eq!(CAP.get(), 0);
    // No step before a full second.
    feed(&mut g, &[(5_499, 46_500)]);
    assert_eq!(CAP.get(), 0);
    for (i, ms) in [5_500, 6_500, 7_500].into_iter().enumerate() {
        feed(&mut g, &[(ms, 46_500)]);
        assert_eq!(CAP.get(), i as u32 + 1);
        assert_eq!(g.state(), ThermalState::Braking);
    }
    feed(&mut g, &[(8_500, 46_500)]);
    assert_eq!(CAP.get(), NO_CAP);
    assert_eq!(g.state(), ThermalState::Ok);
    assert!(!g.is_braking());
    assert_eq!(
        kinds(),
        [
            BrakeEventKind::Engaged,
            BrakeEventKind::Confirmed,
            BrakeEventKind::Recovering,
            BrakeEventKind::Released
        ]
    );
}

#[test]
fn recovery_holds_and_steps_down_on_rise_and_brakes_again() {
    let rig = Rig::new();
    let mut g = rig.default_braked();
    feed(&mut g, &COOL_HOLD);
    feed(
        &mut g,
        &[
            (5_500, 46_500),
            (6_500, 46_500),
            (7_500, 46_500),
            (8_500, 46_500),
        ],
    );
    assert_eq!(CAP.get(), 4);
    feed(&mut g, &[(9_500, 49_500)]); // +3 C: hold
    assert_eq!(CAP.get(), 4);
    feed(&mut g, &[(10_500, 51_500)]); // +5 C: down three
    assert_eq!(CAP.get(), 1);
    feed(&mut g, &[(11_500, 54_500)]); // +8 C: brake again
    assert_eq!(CAP.get(), 0);
    assert_eq!(g.telemetry().brakes, 2);
}

#[test]
fn the_brake_cap_per_run_stops_the_next_rapid_rise() {
    let limits = BrakeLimits::DEFAULT;
    let rig = Rig::new();
    let mut g = rig.default_braked();
    let mut t = 1_000;
    let mut entry = 48_000;
    for n in 1..=limits.max_per_run {
        assert_eq!(g.telemetry().brakes, n);
        let base = entry - 8_000;
        for dt in [500, 2_000, 3_500] {
            assert_eq!(feed(&mut g, &[(t + dt, base)]), None);
        }
        t += 5_000;
        entry = base + 8_000;
        ROW.set(0);
        let stop = feed(&mut g, &[(t, entry)]);
        assert_eq!(
            stop,
            (n == limits.max_per_run).then_some(ThermalReason::RapidRise),
            "brake {n}"
        );
    }
}

#[test]
fn sensor_loss_or_a_single_bad_reading_during_a_brake_stops() {
    for (sample, reason) in [
        (Err(SensorError::Unavailable), ThermalReason::SensorLost),
        (
            Err(SensorError::BusFault),
            ThermalReason::UnexpectedSensorError,
        ),
        (Ok(200_000), ThermalReason::InvalidReading),
    ] {
        for recovering in [false, true] {
            let rig = Rig::new();
            let mut g = rig.default_braked();
            if recovering {
                feed(&mut g, &COOL_HOLD);
            }
            assert!(!g.poll_at(5 * S, sample));
            assert_eq!(g.state(), ThermalState::SensorFault);
            assert_eq!(g.stop_reason(), Some(reason));
            assert_eq!(CAP.get(), 0, "the clock stays capped after the stop");
        }
    }
}

#[test]
fn seventy_degrees_always_stops_at_once() {
    let lax = BrakeLimits {
        confirm_ns: u64::MAX,
        overshoot_mc: i32::MAX,
        settle_ns: u64::MAX,
        max_per_run: u32::MAX,
        ..BrakeLimits::DEFAULT
    };
    for recovering in [false, true] {
        let rig = Rig::new();
        let mut g = rig.braked(lax, ThermalPolicy::default());
        if recovering {
            feed(&mut g, &COOL_HOLD);
        }
        assert!(!g.poll_at(5 * S, Ok(70_000)));
        assert_eq!(g.stop_reason(), Some(ThermalReason::OverTemperature));
    }
}

/// Mutation check: each sample script stops with the shipped bounds and runs on
/// when only the named condition is disabled, so none of them is redundant.
#[test]
fn every_stop_condition_is_needed() {
    let d = BrakeLimits::DEFAULT;
    let lax_throttle = ThermalPolicy {
        throttle_millicelsius: 70_000,
        ..ThermalPolicy::default()
    };
    let normal = ThermalPolicy::default();
    type Case = (
        &'static str,
        ThermalReason,
        BrakeLimits,
        ThermalPolicy,
        Clocks,
        &'static [(u64, i32)],
    );
    let cases: [Case; 4] = [
        (
            "confirm",
            ThermalReason::BrakeUnconfirmed,
            BrakeLimits {
                confirm_ns: u64::MAX,
                ..d
            },
            normal,
            Clocks::NeverLow,
            &[(3_000, 46_000)],
        ),
        (
            "overshoot",
            ThermalReason::BrakeOvershoot,
            BrakeLimits {
                overshoot_mc: i32::MAX,
                ..d
            },
            normal,
            Clocks::Real,
            &[(1_500, 51_000)],
        ),
        (
            "settle",
            ThermalReason::BrakeStillRising,
            BrakeLimits {
                settle_ns: u64::MAX,
                ..d
            },
            normal,
            Clocks::Real,
            &[(2_000, 48_600), (4_000, 49_200), (7_000, 49_800)],
        ),
        (
            "throttle",
            ThermalReason::BrakeHot,
            d,
            lax_throttle,
            Clocks::Real,
            &[(1_500, 65_000)],
        ),
    ];
    for (name, reason, mutated, mutated_policy, clocks, script) in cases {
        let rig = Rig::new();
        let mut g = rig.default_braked();
        CLOCKS.set(clocks);
        assert_eq!(feed(&mut g, script), Some(reason), "{name}");

        // For the throttle case only the policy differs; keep the overshoot
        // rule out of its way so the throttle rule alone is under test.
        let limits = if name == "throttle" {
            BrakeLimits {
                overshoot_mc: i32::MAX,
                ..mutated
            }
        } else {
            mutated
        };
        let mut g = rig.braked(limits, mutated_policy);
        CLOCKS.set(clocks);
        assert_eq!(feed(&mut g, script), None, "{name} disabled");
    }

    // Without hysteresis the clock would step up while still at entry heat.
    let rig = Rig::new();
    for (hysteresis_mc, recovered) in [(d.hysteresis_mc, false), (0, true)] {
        let mut g = rig.braked(BrakeLimits { hysteresis_mc, ..d }, normal);
        feed(&mut g, &[(1_500, 48_000), (4_500, 48_000)]);
        assert_eq!(kinds().contains(&BrakeEventKind::Recovering), recovered);
    }
}

#[test]
fn check_now_polls_faster_while_holding_the_brake() {
    let rig = Rig::new();
    let mut g = rig.guard(ThermalPolicy::default());
    g.set_brake_hooks(hooks(BrakeLimits::DEFAULT));
    g.begin_at(0, 8, 0, Ok(40_000)).unwrap();
    rig.sensor.0.set(Some(48_000));
    rig.clock.0.set(S);
    assert!(g.check_now() && g.is_braking());
    let samples = g.telemetry().samples;
    rig.clock.0.set(S + BRAKE_POLL_NS - 1);
    assert!(g.check_now());
    assert_eq!(g.telemetry().samples, samples);
    rig.clock.0.set(S + BRAKE_POLL_NS);
    assert!(g.check_now());
    assert_eq!(g.telemetry().samples, samples + 1);
}

struct SimRun {
    state: ThermalState,
    reason: Option<ThermalReason>,
    brakes: u32,
    ticks: u32,
    work: u64,
    peak_mc: i32,
}

/// One guarded turn on the simulated chip. Each 0.5 s step the cpufreq tick
/// acts on the guard state of the *previous* check, then the chip heats, then
/// the guard checks. Work is MHz x 0.5 s units (300 + 45 per row). SIMULATED.
fn sim_turn(
    rig: &Rig,
    g: &mut ThermalGuard<'_>,
    chip: &mut SimChip,
    target: u32,
    work_wanted: u64,
) -> SimRun {
    rig.sensor.0.set(Some(chip.reading_mc()));
    g.begin_now(100_000, 0).unwrap();
    let mut row = target;
    let (mut ticks, mut work, mut peak) = (0, 0, chip.reading_mc());
    let brakes_before = g.telemetry().brakes;
    TOP.set(target);
    while work < work_wanted && ticks < 2_000 {
        let decision =
            decide_with_guard_state(g.state(), Ok(chip.reading_mc()), row, target, LUT_ROWS);
        row = decision.index.unwrap_or(row).min(CAP.get());
        ROW.set(row);
        chip.step_tick(row);
        work += 300 + 45 * u64::from(row);
        ticks += 1;
        rig.clock.0.set(rig.clock.0.get() + S / 2);
        rig.sensor.0.set(Some(chip.reading_mc()));
        peak = peak.max(chip.reading_mc());
        if !g.check_now() {
            break;
        }
    }
    let run = SimRun {
        state: g.state(),
        reason: g.is_halted().then(|| g.stop_reason()).flatten(),
        brakes: g.telemetry().brakes - brakes_before,
        ticks,
        work,
        peak_mc: peak,
    };
    g.finish_now();
    run
}

/// About 30 s of work at row 10.
const TURN_WORK: u64 = 60 * 750;

#[test]
fn simulated_cold_chat_turn_that_used_to_stop_now_completes() {
    let rig = Rig::new();
    let mut plain = rig.guard(ThermalPolicy::default());
    CAP.set(NO_CAP);
    let before = sim_turn(
        &rig,
        &mut plain,
        &mut SimChip::new(44_000, 44_000),
        10,
        TURN_WORK,
    );
    assert_eq!(before.reason, Some(ThermalReason::RapidRise));
    assert!(before.work < TURN_WORK);

    let mut g = rig.guard(ThermalPolicy::default());
    g.set_brake_hooks(hooks(BrakeLimits::DEFAULT));
    let after = sim_turn(
        &rig,
        &mut g,
        &mut SimChip::new(44_000, 44_000),
        10,
        TURN_WORK,
    );
    println!(
        "SIMULATED cold turn: without brake stop at {:.1} s, {} units; with brake {:.1} s, {} units, {} brakes, peak {} mC",
        before.ticks as f64 / 2.0,
        before.work,
        after.ticks as f64 / 2.0,
        after.work,
        after.brakes,
        after.peak_mc
    );
    assert_eq!(after.reason, None, "{}", after.state.as_str());
    assert!(after.work >= TURN_WORK);
    assert!(after.brakes >= 1);
    assert!(after.peak_mc < 65_000);
}

#[test]
fn simulated_cooling_failure_still_stops() {
    let rig = Rig::new();
    let mut g = rig.guard(ThermalPolicy::default());
    g.set_brake_hooks(hooks(BrakeLimits::DEFAULT));
    let mut chip = SimChip::new(50_000, 50_000);
    chip.dissipation_scale = 0.0;
    let run = sim_turn(&rig, &mut g, &mut chip, 10, u64::MAX);
    println!(
        "SIMULATED cooling failure: {:?} after {:.1} s, peak {} mC, {} brakes",
        run.reason.map(|r| r.as_str()),
        run.ticks as f64 / 2.0,
        run.peak_mc,
        run.brakes
    );
    assert_eq!(run.state, ThermalState::EmergencyStop);
    assert!(run.reason.is_some());
    assert!(run.peak_mc < 70_000);
}

#[test]
fn simulated_repeated_turns_each_get_a_fresh_brake_budget() {
    let rig = Rig::new();
    let mut g = rig.guard(ThermalPolicy::default());
    g.set_brake_hooks(hooks(BrakeLimits::DEFAULT));
    for turn in 0..6 {
        let mut chip = SimChip::new(44_000, 44_000);
        let run = sim_turn(&rig, &mut g, &mut chip, 10, TURN_WORK);
        assert_eq!(run.reason, None, "turn {turn}");
        assert!((1..=BRAKE_MAX_PER_RUN).contains(&run.brakes), "turn {turn}");
        assert_eq!(g.state(), ThermalState::Cooldown);
        // Past the 60 s cool-down, chip cold again.
        rig.clock.0.set(rig.clock.0.get() + 120 * S);
    }
}

#[test]
fn braking_may_restore_but_never_past_the_target() {
    let at = |state, mc, row| decide_with_guard_state(state, Ok(mc), row, 10, LUT_ROWS).index;
    assert_eq!(at(ThermalState::Braking, 50_000, 3), Some(4));
    assert_eq!(at(ThermalState::Braking, 50_000, 10), None);
    assert_eq!(at(ThermalState::Braking, 75_000, 3), None);
    assert_eq!(at(ThermalState::Braking, 85_000, 9), Some(6));
    assert_eq!(at(ThermalState::Warning, 50_000, 3), None);
}

#[test]
fn recovery_does_not_step_up_in_the_warn_band() {
    for (mc, cap) in [(59_999, 1), (60_000, 0)] {
        let rig = Rig::new();
        let mut g = rig.guard(ThermalPolicy::default());
        g.set_brake_hooks(hooks(BrakeLimits::DEFAULT));
        g.begin_at(0, 8, 0, Ok(55_000)).unwrap();
        assert!(g.poll_at(S, Ok(63_000)));
        ROW.set(0);
        feed(
            &mut g,
            &[(1_500, mc), (3_000, mc), (4_500, mc), (5_500, mc)],
        );
        assert!(g.is_braking());
        assert_eq!(CAP.get(), cap, "{mc}");
    }
}

/// The platform's `final row = min(governor cap, policy row, brake cap)`.
#[test]
fn simulated_cold_turn_with_governor_and_brake() {
    use crate::governor::{Governor, Phase, TickInput};
    let rig = Rig::new();
    let mut g = rig.guard(ThermalPolicy::default());
    g.set_brake_hooks(hooks(BrakeLimits::DEFAULT));
    TOP.set(10);
    let mut chip = SimChip::new(44_000, 44_000);
    rig.sensor.0.set(Some(chip.reading_mc()));
    g.begin_now(100_000, 0).unwrap();
    let mut governor = Governor::new();
    let (mut row, mut work, mut ticks, mut peak) = (0u32, 0u64, 0u64, 0);
    while work < TURN_WORK && ticks < 2_000 {
        let mc = chip.reading_mc();
        let decision = decide_with_guard_state(g.state(), Ok(mc), row, 10, LUT_ROWS);
        let proposal = governor.tick(TickInput {
            now_ns: rig.clock.0.get(),
            sample: Ok(mc),
            guard_state: g.state(),
            phase: Phase::Decode,
            bandwidth_demand_mb_s: None,
            utilization_permille: None,
        });
        row = decision
            .index
            .unwrap_or(row)
            .min(proposal.row_cap)
            .min(CAP.get());
        ROW.set(row);
        chip.step_tick(row);
        work += 300 + 45 * u64::from(row);
        ticks += 1;
        rig.clock.0.set(rig.clock.0.get() + S / 2);
        rig.sensor.0.set(Some(chip.reading_mc()));
        peak = peak.max(chip.reading_mc());
        assert!(g.check_now(), "{:?}", g.stop_reason().map(|r| r.as_str()));
    }
    println!(
        "SIMULATED cold turn, governor on: {:.1} s, {} units, {} brakes, peak {} mC",
        ticks as f64 / 2.0,
        work,
        g.telemetry().brakes,
        peak
    );
    assert!(work >= TURN_WORK);
    assert!(peak < 65_000);
}

/// Step 2 tunes only the recovery path.
#[test]
fn the_fast_recovery_keeps_every_stop_bound() {
    let (f, d) = (BrakeLimits::FAST, BrakeLimits::DEFAULT);
    assert_eq!(
        (f.confirm_ns, f.overshoot_mc, f.settle_ns, f.flat_ns),
        (d.confirm_ns, d.overshoot_mc, d.settle_ns, d.flat_ns)
    );
    assert_eq!(
        (f.flat_tolerance_mc, f.max_per_run),
        (d.flat_tolerance_mc, d.max_per_run)
    );
    let scripts: [(ThermalReason, &[(u64, i32)]); 3] = [
        (ThermalReason::BrakeOvershoot, &[(1_500, 51_000)]),
        (
            ThermalReason::BrakeStillRising,
            &[(2_000, 48_600), (4_000, 49_200), (7_000, 49_800)],
        ),
        (ThermalReason::BrakeHot, &[(1_500, 65_000)]),
    ];
    for (reason, script) in scripts {
        let rig = Rig::new();
        let mut g = rig.braked(f, ThermalPolicy::default());
        assert_eq!(feed(&mut g, script), Some(reason));
    }
    let rig = Rig::new();
    let mut g = rig.braked(f, ThermalPolicy::default());
    CLOCKS.set(Clocks::NeverLow);
    assert_eq!(
        feed(&mut g, &[(3_000, 46_000)]),
        Some(ThermalReason::BrakeUnconfirmed)
    );
}

#[test]
fn fast_recovery_resumes_at_a_row_only_when_cool_enough() {
    for (entry, mc, row) in [(63_000, 54_999, 5), (63_000, 55_000, 0)] {
        let rig = Rig::new();
        let mut g = rig.guard(ThermalPolicy::default());
        g.set_brake_hooks(hooks(BrakeLimits::FAST));
        g.begin_at(0, 8, 0, Ok(55_000)).unwrap();
        assert!(g.poll_at(S, Ok(entry)));
        ROW.set(0);
        feed(&mut g, &[(1_500, mc), (2_000, mc)]);
        assert!(kinds().contains(&BrakeEventKind::Recovering), "{mc}");
        assert_eq!(CAP.get(), row, "{mc}");
    }
    // Half a second of flat is enough to start, a shorter window is not.
    let rig = Rig::new();
    let mut g = rig.braked(BrakeLimits::FAST, ThermalPolicy::default());
    feed(&mut g, &[(1_100, 46_500), (1_499, 46_500)]);
    assert!(!kinds().contains(&BrakeEventKind::Recovering));
    feed(&mut g, &[(1_500, 46_500)]);
    assert!(kinds().contains(&BrakeEventKind::Recovering));
}

#[test]
fn tuned_governor_boundaries() {
    use crate::governor::{Governor, Phase, TickInput};
    let tick = |g: &mut Governor, t: u64, mc: i32, phase| {
        g.tick(TickInput {
            now_ns: t * S / 2,
            sample: Ok(mc),
            guard_state: ThermalState::Ok,
            phase,
            bandwidth_demand_mb_s: None,
            utilization_permille: None,
        })
        .row_cap
    };
    for (mc, cap) in [
        (44_999, LUT_ROWS as u32 - 1),
        (45_000, 2),
        (51_999, 2),
        (52_000, 0),
    ] {
        assert_eq!(
            tick(&mut Governor::tuned(), 0, mc, Phase::Idle),
            cap,
            "{mc}"
        );
        assert_eq!(
            tick(&mut Governor::new(), 0, mc, Phase::Idle),
            2,
            "old {mc}"
        );
    }
    // Settle cap: from 62 C a long run is held at row 6, below it at 8.
    for (mc, cap) in [(61_999, 8), (62_000, 6)] {
        let mut g = Governor::tuned();
        tick(&mut g, 0, 40_000, Phase::Idle);
        assert_eq!(tick(&mut g, 100, mc, Phase::Decode), cap, "{mc}");
    }
    // A load that just began ignores its own onset jump, then watches again.
    let mut g = Governor::tuned();
    tick(&mut g, 0, 40_000, Phase::Idle);
    assert_eq!(tick(&mut g, 1, 49_000, Phase::Decode), 24);
    assert_eq!(tick(&mut g, 3, 49_000, Phase::Decode), 24);
    assert_eq!(tick(&mut g, 4, 56_500, Phase::Decode), 6);
}

#[test]
fn the_trace_gives_at_most_one_line_a_second_and_changes_nothing() {
    use crate::thermal_guard::TraceSample;
    thread_local! {
        static TRACE: RefCell<Vec<TraceSample>> = const { RefCell::new(Vec::new()) };
    }
    let rig = Rig::new();
    let mut g = rig.guard(ThermalPolicy::default());
    g.set_brake_hooks(hooks(BrakeLimits::DEFAULT));
    g.set_trace_hook(|s| TRACE.with_borrow_mut(|v| v.push(s)));
    g.begin_at(0, 8, 0, Ok(40_000)).unwrap();
    for ms in [999, 1_000, 1_250, 1_500, 2_000] {
        assert!(g.poll_at(ms * MS, Ok(48_000)), "{ms}");
        ROW.set(0);
    }
    TRACE.with_borrow(|v| {
        let at: Vec<u64> = v.iter().map(|s| s.elapsed_ns / MS).collect();
        assert_eq!(at, [0, 1_000, 2_000]);
        assert_eq!(v[0].state, ThermalState::Ok);
        assert_eq!(v[1].state, ThermalState::Braking);
    });
    // Idle polls after the run add nothing.
    g.end_run(3 * S);
    g.poll_at(5 * S, Ok(45_000));
    TRACE.with_borrow(|v| assert_eq!(v.len(), 3));
}

#[test]
fn an_early_recovery_keeps_the_overshoot_stop_for_three_seconds() {
    // Entry 48 C at 1 s; recovery starts at 1.5 s.
    for (ms, stops) in [(3_999, true), (4_000, false)] {
        let rig = Rig::new();
        let mut g = rig.braked(BrakeLimits::FAST, ThermalPolicy::default());
        feed(&mut g, &[(1_100, 46_500), (1_500, 46_500)]);
        assert!(kinds().contains(&BrakeEventKind::Recovering));
        assert_eq!(
            feed(&mut g, &[(ms, 51_000)]) == Some(ThermalReason::BrakeOvershoot),
            stops,
            "{ms}"
        );
    }
}

/// The 2026-12-22 30-minute phone soak sat at row 5 and crept to the 65 C stop.
#[test]
fn a_warm_recovery_steps_down_before_the_throttle_temperature() {
    let recovering = |limits| {
        let rig = Rig::new();
        let mut g = rig.guard(ThermalPolicy::default());
        g.set_brake_hooks(hooks(limits));
        g.begin_at(0, 8, 0, Ok(52_000)).unwrap();
        assert!(g.poll_at(S, Ok(61_000)));
        ROW.set(0);
        assert_eq!(feed(&mut g, &[(1_500, 54_000), (2_000, 54_000)]), None);
        assert_eq!(CAP.get(), 5);
        // Slow warming: no step up in the warn band, no rapid rise.
        let warm: Vec<_> = (0..12).map(|i| (3_000 + i * 1_000, 60_000)).collect();
        assert_eq!(feed(&mut g, &warm), None);
        let at = CAP.get();
        assert_eq!(feed(&mut g, &[(20_000, 62_999)]), None);
        assert_eq!(CAP.get(), at);
        assert_eq!(feed(&mut g, &[(21_000, 63_000)]), None);
        let first = CAP.get();
        assert_eq!(feed(&mut g, &[(25_999, 63_000)]), None);
        assert_eq!(CAP.get(), first, "one step per 5 s");
        assert_eq!(feed(&mut g, &[(26_000, 63_000)]), None);
        let second = CAP.get();
        for i in 0..20 {
            assert_eq!(feed(&mut g, &[(31_000 + i * 5_000, 64_900)]), None);
        }
        let floor = CAP.get();
        assert_eq!(
            feed(&mut g, &[(200_000, 65_000)]),
            Some(ThermalReason::BrakeHot)
        );
        (at, first, second, floor)
    };
    let (at, first, second, floor) = recovering(BrakeLimits::FAST);
    assert_eq!((first, second, floor), (at - 1, at - 2, 0));
    let old = BrakeLimits {
        cool_from_mc: i32::MAX,
        ..BrakeLimits::FAST
    };
    let (at, first, second, floor) = recovering(old);
    assert_eq!((first, second, floor), (at, at, at));
}
