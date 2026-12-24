//! SIMULATED alioth phone for the Phase 25B tuning work. Not a measurement.
//!
//! The chip is three first-order heat stages above an idle reading of 40 C: a
//! hotspot (reacts within a second), the package (seconds) and the body
//! (minutes). The loop runs the real `ThermalGuard`, clock policy, `RiseRamp`,
//! `Governor` and brake in the order the phone does: the cpufreq tick every
//! 0.5 s applies `min(governor, ramp, brake, policy)`, and the mode checks the
//! guard between steps.

use crate::brake::{BrakeEvent, BrakeEventKind, BrakeHooks, BrakeLimits, ClockReadback, NO_CAP};
use crate::governor::{Governor, GovernorTuning, Phase, TickInput};
use crate::thermal_guard::cpufreq_policy::{decide_with_guard_state, RiseRamp, LUT_ROWS};
use crate::thermal_guard::{ThermalGuard, ThermalPolicy, ThermalReason, ThermalState};
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use platform_api::{Clock, ThermalSensor};
extern crate std;
use std::thread_local;

pub const MS: u64 = 1_000_000;
/// Simulation step.
const DT_MS: u64 = 25;
/// The boot argument `bmllm.cpufreq=10` of every phone run.
pub const TARGET: u32 = 10;

/// Gold cluster MHz for LUT rows 0..=10, as the phone printed them.
const GOLD_MHZ: [f64; 11] = [
    710.0, 825.0, 940.0, 1056.0, 1171.0, 1286.0, 1382.0, 1478.0, 1574.0, 1670.0, 1766.0,
];
/// Qwen3.5 Q4_K_M decode speed by row, relative to row 10 (rp-km-r1 soak,
/// 2026-12-19, ratios of the per-iteration rates).
const SPEED: [f64; 11] = [
    0.40, 0.45, 0.51, 0.57, 0.66, 0.70, 0.76, 0.84, 0.89, 0.94, 1.0,
];
/// Row 10 decode and prefill rates on the phone, 2026-12-22.
const DECODE_TOK_S: f64 = 32.35;
const PREFILL_TOK_S: f64 = 102.0;

/// Heat of the 2026-12-22 kernel (1.0) and the slower 2026-12-19 one.
pub const INTENSITY_2026_12_22: f64 = 1.0;
pub const INTENSITY_2026_12_19: f64 = 0.55;

#[derive(Clone, Copy, Debug)]
pub struct Chip {
    ambient_mc: f64,
    hot: f64,
    package: f64,
    body: f64,
    intensity: f64,
    /// Above 1.0 models worse cooling: more degrees per watt in the body.
    pub body_scale: f64,
}

impl Chip {
    /// `start_mc` is the idle reading at admission.
    pub fn new(start_mc: i32, intensity: f64) -> Self {
        Self {
            ambient_mc: 40_000.0,
            hot: 0.0,
            package: 0.0,
            body: (start_mc - 40_000) as f64,
            intensity,
            body_scale: 1.0,
        }
    }

    pub fn poor_cooling(mut self) -> Self {
        self.body_scale = 2.0;
        self
    }

    pub fn reading_mc(&self) -> i32 {
        (self.ambient_mc + self.hot + self.package + self.body).round() as i32
    }

    fn step(&mut self, row: u32, busy: bool) {
        let dt = DT_MS as f64 / 1000.0;
        let mhz = GOLD_MHZ[row.min(10) as usize];
        let load = if busy {
            0.35 + 0.65 * (mhz - 710.0) / 1056.0
        } else {
            0.0
        };
        let approach = |value: &mut f64, goal: f64, tau: f64| *value += (goal - *value) * dt / tau;
        approach(&mut self.hot, 16_000.0 * load * self.intensity, 0.3);
        approach(&mut self.package, 4_000.0 * load * self.intensity, 6.0);
        // A warm body cools back towards ambient even between turns.
        approach(&mut self.body, 10_000.0 * load * self.body_scale, 120.0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// `cpufreq=10` alone: no brake.
    Off,
    FixedBrake(BrakeLimits),
    RampBrake(BrakeLimits),
    /// Phase 22 governor with the given brake.
    GovernorPhase22(BrakeLimits),
    GovernorTuned(BrakeLimits),
}

thread_local! {
    static ROW: Cell<u32> = const { Cell::new(0) };
    static CAP: Cell<u32> = const { Cell::new(NO_CAP) };
    static EVENTS: RefCell<Vec<BrakeEvent>> = const { RefCell::new(Vec::new()) };
}

struct SimClock(Cell<u64>);
impl Clock for SimClock {
    fn now_ns(&self) -> u64 {
        self.0.get()
    }
}
struct SimSensor(Cell<i32>);
impl ThermalSensor for SimSensor {
    fn read_millicelsius(&self) -> Option<i32> {
        Some(self.0.get())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Turn {
    pub stop: Option<ThermalReason>,
    pub tokens: u32,
    pub decode_tok_s: f64,
    pub seconds: f64,
    pub peak_mc: i32,
    pub brakes: u32,
}

/// Phone state that survives between turns.
pub struct Phone {
    mode: Mode,
    pub chip: Chip,
    now_ms: u64,
    row: u32,
    governor: Governor,
    ramp: RiseRamp,
}

impl Phone {
    pub fn new(mode: Mode, chip: Chip) -> Self {
        Self::with_tuning(mode, chip, None)
    }

    pub fn with_tuning(mode: Mode, chip: Chip, tuning: Option<GovernorTuning>) -> Self {
        let governor = match (tuning, mode) {
            (Some(tuning), _) => Governor::with_tuning(tuning),
            (None, Mode::GovernorTuned(_)) => Governor::tuned(),
            _ => Governor::new(),
        };
        let row = match mode {
            Mode::Off | Mode::FixedBrake(_) => TARGET,
            _ => 0,
        };
        let mut phone = Self {
            mode,
            chip,
            now_ms: 0,
            row,
            governor,
            ramp: RiseRamp::new(),
        };
        CAP.set(NO_CAP);
        EVENTS.with_borrow_mut(Vec::clear);
        // Boot and model load: the tick has been running for a while.
        // The start temperature is what the phone has been reading, so hold
        // it while idle.
        for _ in 0..40 {
            phone.idle(500, ThermalState::Ok);
            phone.chip.body = chip.body;
        }
        phone
    }

    fn tick(&mut self, state: ThermalState, phase: Phase) {
        let mc = self.chip.reading_mc();
        let ramp = match self.mode {
            Mode::RampBrake(_) => self.ramp.update(Ok(mc)),
            _ => u32::MAX,
        };
        let governor = match self.mode {
            Mode::GovernorPhase22(_) | Mode::GovernorTuned(_) => {
                self.governor
                    .tick(TickInput {
                        now_ns: self.now_ms * MS,
                        sample: Ok(mc),
                        guard_state: state,
                        phase,
                        bandwidth_demand_mb_s: None,
                        utilization_permille: None,
                    })
                    .row_cap
            }
            _ => u32::MAX,
        };
        let decision = decide_with_guard_state(state, Ok(mc), self.row, TARGET, LUT_ROWS);
        self.row = decision
            .index
            .unwrap_or(self.row)
            .min(ramp)
            .min(governor)
            .min(CAP.get());
        ROW.set(self.row);
    }

    /// No load between turns; the guard state stays as the last turn left it.
    pub fn idle(&mut self, ms: u64, state: ThermalState) {
        for _ in 0..ms / DT_MS {
            if self.now_ms.is_multiple_of(500) {
                self.tick(state, Phase::Idle);
            }
            self.chip.step(self.row, false);
            self.now_ms += DT_MS;
        }
    }

    /// One guarded turn of `prompt` prefill and `tokens` decode steps.
    pub fn turn(&mut self, prompt: u32, tokens: u32) -> Turn {
        self.turn_for(prompt, tokens, 1_200_000)
    }

    /// As [`Self::turn`], ending after `limit_ms` if the tokens are not done.
    pub fn turn_for(&mut self, prompt: u32, tokens: u32, limit_ms: u64) -> Turn {
        let clock = SimClock(Cell::new(self.now_ms * MS));
        let sensor = SimSensor(Cell::new(self.chip.reading_mc()));
        let mut guard = ThermalGuard::new(ThermalPolicy::default(), Some(&sensor), &clock);
        let limits = match self.mode {
            Mode::Off => None,
            Mode::FixedBrake(l)
            | Mode::RampBrake(l)
            | Mode::GovernorPhase22(l)
            | Mode::GovernorTuned(l) => Some(l),
        };
        if let Some(limits) = limits {
            guard.set_brake_hooks(BrakeHooks {
                readback: || ClockReadback::Controlled {
                    low: ROW.get() == 0,
                    top_row: TARGET,
                },
                set_row_cap: |cap| CAP.set(cap),
                event: |e| EVENTS.with_borrow_mut(|v| v.push(e)),
                limits,
            });
        }
        self.ramp.restart();
        ROW.set(self.row);
        let start = self.now_ms;
        let mut peak = sensor.0.get();
        if guard.begin_now(100_000, 0).is_err() {
            return Turn {
                stop: guard.stop_reason(),
                tokens: 0,
                decode_tok_s: 0.0,
                seconds: 0.0,
                peak_mc: peak,
                brakes: 0,
            };
        }
        let (mut prefilled, mut decoded) = (0.0f64, 0.0f64);
        let mut decode_start = None;
        while decoded < f64::from(tokens) && self.now_ms - start < limit_ms {
            let phase = if prefilled < f64::from(prompt) {
                Phase::Prefill
            } else {
                Phase::Decode
            };
            if self.now_ms.is_multiple_of(500) {
                self.tick(guard.state(), phase);
            }
            let speed = SPEED[self.row.min(10) as usize] * DT_MS as f64 / 1000.0;
            if phase == Phase::Prefill {
                prefilled += PREFILL_TOK_S * speed;
            } else {
                decode_start.get_or_insert(self.now_ms);
                decoded += DECODE_TOK_S * speed;
            }
            self.chip.step(self.row, true);
            self.now_ms += DT_MS;
            sensor.0.set(self.chip.reading_mc());
            clock.0.set(self.now_ms * MS);
            peak = peak.max(sensor.0.get());
            if !guard.check_now() {
                break;
            }
        }
        let decode_s = decode_start.map_or(0, |d| self.now_ms - d) as f64 / 1000.0;
        let turn = Turn {
            stop: guard.is_halted().then(|| guard.stop_reason()).flatten(),
            tokens: decoded as u32,
            decode_tok_s: if decode_s > 0.0 {
                decoded / decode_s
            } else {
                0.0
            },
            seconds: (self.now_ms - start) as f64 / 1000.0,
            peak_mc: peak,
            brakes: guard.telemetry().brakes,
        };
        guard.finish_now();
        turn
    }

    pub fn events(&self) -> Vec<(BrakeEventKind, i32)> {
        EVENTS.with_borrow(|v| v.iter().map(|e| (e.kind, e.temp_mc)).collect())
    }
}
