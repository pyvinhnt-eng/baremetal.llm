//! SIMULATED. The first two tests tie the model to the phone logs; the rest
//! compare tunings on it. None of this is a phone measurement.

use crate::brake::{BrakeEventKind, BrakeLimits};
use crate::phone_sim::*;
use crate::thermal_guard::{ThermalReason, ThermalState};
extern crate std;
use std::println;

const OLD: BrakeLimits = BrakeLimits::DEFAULT;
const FAST: BrakeLimits = BrakeLimits::FAST;
const GOV_OLD: Mode = Mode::GovernorPhase22(OLD);
const GOV_NEW: Mode = Mode::GovernorTuned(FAST);
const FIXED: Mode = Mode::FixedBrake(FAST);
const RAMP: Mode = Mode::RampBrake(FAST);
/// Idle reading at admission in the 2026-12-22 governor run.
const COLD: i32 = 39_900;

fn phone(mode: Mode, start_mc: i32) -> Phone {
    Phone::new(mode, Chip::new(start_mc, INTENSITY_2026_12_22))
}

#[test]
fn reproduces_the_2026_12_22_runs() {
    // Off: RapidRise after 27 tokens at 57.0 C, from 41.1 C.
    let off = phone(Mode::Off, 41_100).turn(20, 256);
    assert_eq!(off.stop, Some(ThermalReason::RapidRise));
    assert!((17..=37).contains(&off.tokens), "{off:?}");
    assert!((55_000..=59_000).contains(&off.peak_mc), "{off:?}");

    // Governor: 256 tokens at 14.63 tok/s, one brake (engaged 48.8,
    // confirmed 46.9, recovering 45.7), peak 50.4 C.
    let mut p = phone(GOV_OLD, COLD);
    let on = p.turn(20, 256);
    println!("SIMULATED 2026-12-22 governor run: {on:?} {:?}", p.events());
    assert_eq!((on.stop, on.tokens, on.brakes), (None, 256, 1));
    // The model is about 2 tok/s optimistic here.
    assert!((13.5..=17.5).contains(&on.decode_tok_s), "{on:?}");
    assert!((49_000..=52_500).contains(&on.peak_mc), "{on:?}");
    for ((kind, mc), (want, phone_mc)) in p.events().into_iter().zip([
        (BrakeEventKind::Engaged, 48_800),
        (BrakeEventKind::Confirmed, 46_900),
        (BrakeEventKind::Recovering, 45_700),
    ]) {
        assert_eq!(kind, want);
        assert!((mc - phone_mc).abs() <= 1_000, "{kind:?} {mc}");
    }
}

#[test]
fn reproduces_the_2026_12_19_runs() {
    // Fixed row 10 soaks from 43.0, 44.9 and 46.9 C: RapidRise in seconds.
    for start in [43_000, 44_900, 46_900] {
        let mut p = Phone::new(Mode::Off, Chip::new(start, INTENSITY_2026_12_19));
        let t = p.turn_for(20, 1_000_000, 60_000);
        assert_eq!(t.stop, Some(ThermalReason::RapidRise), "{start}");
        assert!(t.seconds < 6.0, "{start} {t:?}");
    }
    // With the ramp: 60 s peaks 55 to 57 C, 600 s ends at the 65 C throttle.
    for (ms, low, high) in [(60_000, 50_000, 58_000), (600_000, 58_000, 65_500)] {
        let mut p = Phone::new(RAMP, Chip::new(38_000, INTENSITY_2026_12_19));
        let t = p.turn_for(20, 1_000_000, ms);
        println!("SIMULATED 2026-12-19 ramp {} s: {t:?}", ms / 1000);
        assert_eq!((t.stop, t.brakes), (None, 0));
        assert!((low..=high).contains(&t.peak_mc), "{t:?}");
    }
}

#[test]
fn simulated_comparison() {
    for (name, mode) in [
        ("fixed row 10 + brake", FIXED),
        ("ramp + brake", RAMP),
        ("governor old", GOV_OLD),
        ("governor new", GOV_NEW),
    ] {
        let show = |case: &str, t: Turn| {
            println!(
                "SIMULATED {name:<20} {case:<12} {:>4.1} tok/s peak {:>5} mC brakes {} {:>5.0} s {}",
                t.decode_tok_s,
                t.peak_mc,
                t.brakes,
                t.seconds,
                t.stop.map_or("-", |r| r.as_str())
            );
        };
        show("cold", phone(mode, COLD).turn(20, 256));
        show("warm 50 C", phone(mode, 50_000).turn(20, 256));
        let mut p = phone(mode, COLD);
        for turn in 0..5 {
            show(
                ["turn 1", "turn 2", "turn 3", "turn 4", "turn 5"][turn],
                p.turn(20, 256),
            );
            p.idle(70_000, ThermalState::Cooldown);
        }
        show(
            "10 minutes",
            phone(mode, COLD).turn_for(20, 1_000_000, 600_000),
        );
        let mut p = Phone::new(mode, Chip::new(COLD, 1.0).poor_cooling());
        show("poor cooling", p.turn_for(20, 1_000_000, 600_000));
    }
}

#[test]
fn simulated_tuned_governor_is_faster_and_never_adds_a_stop() {
    let old = phone(GOV_OLD, COLD).turn(20, 256);
    let new = phone(GOV_NEW, COLD).turn(20, 256);
    // The goal was 25 tok/s; the model reaches about 23.
    assert!(new.decode_tok_s > 22.0 && new.decode_tok_s > old.decode_tok_s + 5.0);
    for heat in [0.85, 1.0, 1.15] {
        for start in (38_000..=58_000).step_by(1_000) {
            let turn = |mode| Phone::new(mode, Chip::new(start, heat)).turn(20, 256);
            let (old, new) = (turn(GOV_OLD), turn(GOV_NEW));
            assert!(new.peak_mc < 70_000);
            if old.stop.is_none() {
                assert_eq!(new.stop, None, "heat {heat} start {start} {new:?}");
                // Above the 55 C resume point a turn can touch the 65 C
                // throttle with either tuning.
                let limit = if start <= 55_000 { 65_000 } else { 66_000 };
                assert!(new.peak_mc < limit, "heat {heat} start {start} {new:?}");
                // A warm chip starts lower: at worst slightly slower.
                let allowed = if start < 52_000 { 0.1 } else { 1.5 };
                assert!(
                    new.decode_tok_s > old.decode_tok_s - allowed,
                    "heat {heat} start {start} {old:?} {new:?}"
                );
            }
        }
    }
    let long = phone(GOV_NEW, COLD).turn_for(20, 1_000_000, 600_000);
    assert_eq!(long.stop, None);
    assert!(
        long.peak_mc < 65_000,
        "settles below the throttle: {long:?}"
    );
}

#[test]
fn simulated_five_turns_and_cooling_failure() {
    for mode in [FIXED, RAMP, GOV_NEW] {
        let mut p = phone(mode, COLD);
        for turn in 0..5 {
            let t = p.turn(20, 256);
            assert_eq!(t.stop, None, "{mode:?} {turn}");
            assert!(t.peak_mc < 65_000);
            p.idle(70_000, ThermalState::Cooldown);
        }
    }
    // No cooling to speak of: whatever the tuning, the guard holds the line.
    for mode in [FIXED, RAMP, GOV_NEW] {
        let mut chip = Chip::new(45_000, 1.0).poor_cooling();
        chip.body_scale = 6.0;
        let t = Phone::new(mode, chip).turn_for(20, 1_000_000, 600_000);
        assert!(t.stop.is_some(), "{mode:?} {t:?}");
        assert!(t.peak_mc < 71_000, "{mode:?} {t:?}");
    }
}

/// SIMULATED. A long run from a warm phone with worse cooling: the old
/// recovery creeps to the 65 C stop, the new one slows down and finishes.
#[test]
fn a_long_warm_run_slows_down_instead_of_stopping() {
    let old = BrakeLimits {
        cool_from_mc: i32::MAX,
        ..BrakeLimits::FAST
    };
    let mut rescued = 0;
    for start in [46_000, 50_000, 52_000, 54_000] {
        for scale in [1.0, 1.3, 1.6, 2.0] {
            let run = |limits| {
                let mut chip = Chip::new(start, INTENSITY_2026_12_22);
                chip.body_scale = scale;
                Phone::new(Mode::GovernorTuned(limits), chip).turn_for(2, u32::MAX, 1_800_000)
            };
            let (before, after) = (run(old), run(BrakeLimits::FAST));
            println!("SIMULATED 30 min start={start} cooling={scale}: before {before:?}; after {after:?}");
            assert_eq!(after.stop, None);
            if before.stop.is_some() {
                rescued += 1;
            } else {
                assert_eq!(
                    after.tokens, before.tokens,
                    "no cost where it was not needed"
                );
            }
        }
    }
    assert!(rescued >= 3);
}
