//! Step 7: benchmark interruption and recovery. A run interrupted mid-
//! repetition (by a hook, by a thermal stop, or between steps) must yield a
//! record marked incomplete holding only fully completed repetitions, and the
//! next run must be clean and bit-identical to an uninterrupted one.

use backend_scalar::Scalar;
use benchmark::runner::{
    build_record, run, BenchStepper, RecordMeta, RunEnv, RunOutput, StepOutcome,
};
use benchmark::thermal_gate::{ThermalGate, ThermalLimits, ThermalStop};
use benchmark::{json, BenchConfig, BenchRecord, EnergyMethod, EvidenceLevel};
use inference_core::{NoHook, SamplerConfig, StepHook};
use platform_api::{BootEnvironment, Clock, InlinePool, ThermalSensor};
use reliability::Fixture;
use std::cell::Cell;

#[derive(Debug)]
struct StepClock(Cell<u64>);
impl Clock for StepClock {
    fn now_ns(&self) -> u64 {
        let v = self.0.get();
        self.0.set(v + 10);
        v
    }
}

fn cfg() -> BenchConfig {
    BenchConfig {
        prompt_tokens: vec![1, 2, 3, 4, 5],
        output_tokens: 6,
        context_len: 64,
        workers: 1,
        warmup_runs: 1,
        measured_runs: 3,
        sampler: SamplerConfig::GREEDY,
        stop_at_eos: false,
        ui_enabled: false,
    }
}

fn meta() -> RecordMeta {
    RecordMeta {
        device: "test".into(),
        hardware_variant: None,
        boot_env: BootEnvironment::MacosHosted,
        firmware: None,
        git_commit: "test".into(),
        build_id: "test".into(),
        compiler: "test".into(),
        target_features: "none".into(),
        cpu_features: Default::default(),
        model_sha256: "0".repeat(64),
        model_arch: "llama".into(),
        quantization: "q4_0".into(),
        model_load_ns: None,
        weight_bytes: 0,
        system_available_bytes: None,
        energy_method: EnergyMethod::NotMeasured,
        energy_boundary: None,
        energy_joules: None,
        evidence: EvidenceLevel::HostDevelopment,
    }
}

fn record(cfg: &BenchConfig, out: RunOutput) -> BenchRecord {
    build_record(meta(), cfg, out)
}

struct CancelAtVisit {
    visits: usize,
    at: usize,
}
impl StepHook for CancelAtVisit {
    fn between_layers(&mut self, _l: usize) -> bool {
        self.visits += 1;
        self.visits < self.at
    }
}

fn assert_runs_complete(rec: &BenchRecord) {
    for (i, r) in rec.runs.iter().enumerate() {
        assert_eq!(r.generated.len(), rec.config.output_tokens, "run {i}");
        // First token comes from the prefill logits: one fewer decode latency.
        assert_eq!(r.token_latencies_ns.len(), rec.config.output_tokens - 1);
        assert!(!r.cancelled, "run {i} marked cancelled but kept");
    }
}

#[test]
fn interrupt_at_every_point_marks_incomplete_and_next_run_is_clean() {
    let Some(bytes) = reliability::model_bytes(reliability::TINY) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let cfg = cfg();
    let clock = StepClock(Cell::new(0));
    let env = RunEnv {
        backend: &Scalar,
        pool: &InlinePool,
        clock: &clock,
        thermal: None,
        freq: None,
        alloc_peak: None,
        alloc_reset_peak: None,
        largest_free_block: None,
    };
    let reference = run(&fx.model, &cfg, &env, &mut NoHook).unwrap();
    assert!(!reference.cancelled);
    assert_eq!(reference.runs.len(), cfg.measured_runs);
    let want = &reference.runs[0].generated;
    assert!(reference.runs.iter().all(|r| &r.generated == want));

    // Count total hook visits of an uninterrupted run to sweep every point.
    let mut count = CancelAtVisit {
        visits: 0,
        at: usize::MAX,
    };
    run(&fx.model, &cfg, &env, &mut count).unwrap();
    let total = count.visits;
    assert!(total > 100);
    let step = (total / 30).max(1); // ~30 interruption points, fast default
    let step = if reliability::long() { 1 } else { step };

    let mut at = 1;
    let mut seen_partial = [false; 3];
    while at <= total {
        let out = run(&fx.model, &cfg, &env, &mut CancelAtVisit { visits: 0, at }).unwrap();
        assert!(out.cancelled, "at={at}");
        assert!(out.runs.len() < cfg.measured_runs);
        seen_partial[out.runs.len()] = true;
        let rec = record(&cfg, out);
        assert_eq!(rec.failure.as_deref(), Some("cancelled"), "at={at}");
        assert_runs_complete(&rec);
        for r in &rec.runs {
            assert_eq!(&r.generated, want, "completed rep differs, at={at}");
        }
        // Serialised form carries the marker too.
        let js = json::to_json(&rec);
        assert!(
            js.contains("\"failure\":\"cancelled\""),
            "at={at}: {js:.200}"
        );

        // Following run on the same model/env is clean and identical.
        let next = run(&fx.model, &cfg, &env, &mut NoHook).unwrap();
        assert!(!next.cancelled, "at={at}");
        assert_eq!(next.runs.len(), cfg.measured_runs);
        assert!(next.runs.iter().all(|r| &r.generated == want), "at={at}");
        let rec2 = record(&cfg, next);
        assert_eq!(rec2.failure, None);
        at += step;
    }
    assert!(
        seen_partial.iter().all(|s| *s),
        "sweep did not cover 0..=2 completed reps: {seen_partial:?}"
    );
}

#[test]
fn stepper_cancel_between_steps_then_fresh_stepper_is_clean() {
    let Some(bytes) = reliability::model_bytes(reliability::TINY) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let cfg = cfg();
    let clock = StepClock(Cell::new(0));
    let env = RunEnv {
        backend: &Scalar,
        pool: &InlinePool,
        clock: &clock,
        thermal: None,
        freq: None,
        alloc_peak: None,
        alloc_reset_peak: None,
        largest_free_block: None,
    };
    let mut st = BenchStepper::new(&fx.model, &cfg, None);
    // Run through warm-up and into the first measured rep, then cancel.
    let mut steps = 0;
    while st.progress().rep < 2 {
        assert!(matches!(
            st.step(&env, &mut NoHook).unwrap(),
            StepOutcome::InProgress(_)
        ));
        steps += 1;
        assert!(steps < 10_000);
    }
    st.cancel();
    let StepOutcome::Finished(out) = st.step(&env, &mut NoHook).unwrap() else {
        panic!("cancel must finish the run");
    };
    assert!(out.cancelled);
    assert_eq!(out.runs.len(), 1, "only the first measured rep completed");
    assert!(st.is_finished());
    // Terminal state is sticky and idempotent.
    let StepOutcome::Finished(again) = st.step(&env, &mut NoHook).unwrap() else {
        panic!("finished stays finished");
    };
    assert_eq!(again, out);

    let mut fresh = BenchStepper::new(&fx.model, &cfg, None);
    let done = loop {
        if let StepOutcome::Finished(o) = fresh.step(&env, &mut NoHook).unwrap() {
            break o;
        }
    };
    assert!(!done.cancelled);
    assert_eq!(done.runs.len(), cfg.measured_runs);
    assert_eq!(done.runs[0].generated, out.runs[0].generated);
}

#[derive(Debug)]
struct Hot<'c>(&'c Cell<i32>);
impl ThermalSensor for Hot<'_> {
    fn read_millicelsius(&self) -> Option<i32> {
        Some(self.0.get())
    }
}

#[test]
fn thermal_stop_interrupts_run_then_clean_rerun() {
    let Some(bytes) = reliability::model_bytes(reliability::TINY) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let cfg = cfg();
    // The benchmark clock is the gate's clock: 1 s per read, so the gate
    // polls every callback.
    let clock = StepClock(Cell::new(0));
    let temp = Cell::new(40_000);
    let sensor = Hot(&temp);
    let env = RunEnv {
        backend: &Scalar,
        pool: &InlinePool,
        clock: &clock,
        thermal: Some(&sensor),
        freq: None,
        alloc_peak: None,
        alloc_reset_peak: None,
        largest_free_block: None,
    };
    let limits = ThermalLimits {
        poll_interval_ns: 1,
        ..ThermalLimits::default()
    };
    let mut gate = ThermalGate::new(limits, Some(&sensor), &clock);
    assert!(gate.begin_run_now(1_000_000, u64::MAX / 2).is_allowed());

    // Heat up after a while: flip the sensor over the limit from inside the
    // hook once the first measured rep is under way.
    struct HeatAfter<'g, 'a, 'c> {
        gate: &'g mut ThermalGate<'a>,
        temp: &'c Cell<i32>,
        visits: usize,
        at: usize,
    }
    impl StepHook for HeatAfter<'_, '_, '_> {
        fn between_layers(&mut self, l: usize) -> bool {
            self.visits += 1;
            if self.visits == self.at {
                self.temp.set(75_000);
            }
            self.gate.between_layers(l)
        }
    }
    let mut hook = HeatAfter {
        gate: &mut gate,
        temp: &temp,
        visits: 0,
        // With per-layer (not per-token/layer) prefill hook calls each rep is
        // 2 prefill + 10 decode visits; visit 15 is inside measured rep 0.
        at: 15,
    };
    let out = run(&fx.model, &cfg, &env, &mut hook).unwrap();
    assert!(out.cancelled);
    let rec = record(&cfg, out);
    assert_eq!(rec.failure.as_deref(), Some("cancelled"));
    assert_runs_complete(&rec);
    assert_eq!(gate.stop_reason(), Some(ThermalStop::OverTemperature));

    // Cool down, reset the gate, run again: complete and clean.
    gate.end_run(clock.now_ns());
    temp.set(40_000);
    gate.reset();
    assert!(gate.begin_run_now(1_000_000, u64::MAX / 2).is_allowed());
    let mut ok_hook = HeatAfter {
        gate: &mut gate,
        temp: &temp,
        visits: 0,
        at: usize::MAX,
    };
    let out2 = run(&fx.model, &cfg, &env, &mut ok_hook).unwrap();
    assert!(!out2.cancelled);
    assert_eq!(out2.runs.len(), cfg.measured_runs);
    assert_eq!(record(&cfg, out2).failure, None);
}
