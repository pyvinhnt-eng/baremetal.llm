//! Runner tests with a tiny synthetic GGUF model (no external model files).

use backend_scalar::Scalar;
use benchmark::runner::{
    build_record, note_thermal_stop, run, run_with_eos, BenchPhase, BenchStepper, RecordMeta,
    RunEnv, StepOutcome, PREFILL_CHUNK_TOKENS,
};
use benchmark::{json, BenchConfig, EnergyMethod, EvidenceLevel, RunMeasurement};
use inference_core::{
    InferenceError, Model, Sampler, SamplerConfig, Session, SessionOptions, StepHook,
};
use model_format::{Gguf, Limits};
use platform_api::{BootEnvironment, Clock, CpuFrequency, InlinePool, ThermalSensor};
use std::cell::Cell;

fn push_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}
fn push_kv_header(out: &mut Vec<u8>, key: &str, ty: u32) {
    push_str(out, key);
    out.extend_from_slice(&ty.to_le_bytes());
}
fn push_str_kv(out: &mut Vec<u8>, key: &str, val: &str) {
    push_kv_header(out, key, 8);
    push_str(out, val);
}
fn push_u32_kv(out: &mut Vec<u8>, key: &str, val: u32) {
    push_kv_header(out, key, 4);
    out.extend_from_slice(&val.to_le_bytes());
}
fn push_f32_kv(out: &mut Vec<u8>, key: &str, val: f32) {
    push_kv_header(out, key, 6);
    out.extend_from_slice(&val.to_le_bytes());
}
fn push_tokens_kv(out: &mut Vec<u8>, vals: &[&str]) {
    push_kv_header(out, "tokenizer.ggml.tokens", 9);
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
    for v in vals {
        push_str(out, v);
    }
}

/// dim=2, hidden=4, 1 layer, vocab=4, tied embeddings, all F32.
fn tiny_gguf() -> Vec<u8> {
    struct T {
        name: &'static str,
        dims: [u64; 2],
        n_dims: u32,
        fill: f32,
    }
    let tensors = [
        T {
            name: "token_embd.weight",
            dims: [2, 4],
            n_dims: 2,
            fill: 0.02,
        },
        T {
            name: "output_norm.weight",
            dims: [2, 0],
            n_dims: 1,
            fill: 1.0,
        },
        T {
            name: "blk.0.attn_norm.weight",
            dims: [2, 0],
            n_dims: 1,
            fill: 1.0,
        },
        T {
            name: "blk.0.attn_q.weight",
            dims: [2, 2],
            n_dims: 2,
            fill: 0.03,
        },
        T {
            name: "blk.0.attn_k.weight",
            dims: [2, 2],
            n_dims: 2,
            fill: 0.03,
        },
        T {
            name: "blk.0.attn_v.weight",
            dims: [2, 2],
            n_dims: 2,
            fill: 0.03,
        },
        T {
            name: "blk.0.attn_output.weight",
            dims: [2, 2],
            n_dims: 2,
            fill: 0.03,
        },
        T {
            name: "blk.0.ffn_norm.weight",
            dims: [2, 0],
            n_dims: 1,
            fill: 1.0,
        },
        T {
            name: "blk.0.ffn_gate.weight",
            dims: [2, 4],
            n_dims: 2,
            fill: 0.03,
        },
        T {
            name: "blk.0.ffn_up.weight",
            dims: [2, 4],
            n_dims: 2,
            fill: 0.03,
        },
        T {
            name: "blk.0.ffn_down.weight",
            dims: [4, 2],
            n_dims: 2,
            fill: 0.03,
        },
    ];
    let mut kv = Vec::new();
    push_str_kv(&mut kv, "general.architecture", "llama");
    push_tokens_kv(&mut kv, &["<unk>", "<s>", "</s>", "a"]);
    push_u32_kv(&mut kv, "llama.embedding_length", 2);
    push_u32_kv(&mut kv, "llama.feed_forward_length", 4);
    push_u32_kv(&mut kv, "llama.block_count", 1);
    push_u32_kv(&mut kv, "llama.attention.head_count", 1);
    push_u32_kv(&mut kv, "llama.attention.head_count_kv", 1);
    push_u32_kv(&mut kv, "llama.context_length", 128);
    push_f32_kv(&mut kv, "llama.attention.layer_norm_rms_epsilon", 1e-5);
    push_u32_kv(&mut kv, "llama.rope.dimension_count", 2);
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    out.extend_from_slice(&10u64.to_le_bytes());
    out.extend_from_slice(&kv);
    let mut offset = 0u64;
    let mut sizes = Vec::new();
    for t in &tensors {
        push_str(&mut out, t.name);
        out.extend_from_slice(&t.n_dims.to_le_bytes());
        for d in t.dims.iter().take(t.n_dims as usize) {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&0u32.to_le_bytes()); // F32
        out.extend_from_slice(&offset.to_le_bytes());
        let elems: u64 = t.dims.iter().take(t.n_dims as usize).product();
        let bytes = elems * 4;
        sizes.push((elems, bytes, t.fill));
        offset = (offset + bytes).next_multiple_of(32);
    }
    while out.len() % 32 != 0 {
        out.push(0);
    }
    for (elems, bytes, fill) in sizes {
        for _ in 0..elems {
            out.extend_from_slice(&fill.to_le_bytes());
        }
        let pad = (bytes as usize).next_multiple_of(32) - bytes as usize;
        out.extend(std::iter::repeat_n(0u8, pad));
    }
    out
}

#[derive(Debug)]
struct StepClock {
    t: Cell<u64>,
    step: u64,
}
impl Clock for StepClock {
    fn now_ns(&self) -> u64 {
        let v = self.t.get();
        self.t.set(v + self.step);
        v
    }
}

#[derive(Debug)]
struct FixedThermal(i32);
impl ThermalSensor for FixedThermal {
    fn read_millicelsius(&self) -> Option<i32> {
        Some(self.0)
    }
}

#[derive(Debug)]
struct FixedFreq(u32);
impl CpuFrequency for FixedFreq {
    fn current_khz(&self, cpu: usize) -> Option<u32> {
        Some(self.0 + cpu as u32)
    }
    fn current_khz_this_core(&self) -> Option<u32> {
        Some(self.0)
    }
}

#[derive(Debug)]
struct CoreZeroOnlyFreq;
impl CpuFrequency for CoreZeroOnlyFreq {
    fn current_khz(&self, cpu: usize) -> Option<u32> {
        (cpu == 0).then_some(1_800_000)
    }
}

/// Emits a mid-run spike (second sample) and returns to the baseline for the
/// remaining samples; start and end alone would look clean.
#[derive(Debug)]
struct MidRunSpike {
    temperature_calls: Cell<u32>,
    frequency_calls: Cell<u32>,
}
impl ThermalSensor for MidRunSpike {
    fn read_millicelsius(&self) -> Option<i32> {
        let n = self.temperature_calls.get();
        self.temperature_calls.set(n + 1);
        Some(if n == 1 { 40_000 } else { 30_000 })
    }
}
impl CpuFrequency for MidRunSpike {
    fn current_khz(&self, _cpu: usize) -> Option<u32> {
        let n = self.frequency_calls.get();
        self.frequency_calls.set(n + 1);
        Some(if n == 1 { 2_400_000 } else { 1_800_000 })
    }
    fn current_khz_this_core(&self) -> Option<u32> {
        self.current_khz(0)
    }
}

fn config() -> BenchConfig {
    BenchConfig {
        prompt_tokens: vec![1, 2, 3],
        output_tokens: 4,
        context_len: 32,
        workers: 1,
        warmup_runs: 2,
        measured_runs: 3,
        sampler: SamplerConfig::GREEDY,
        stop_at_eos: false,
        ui_enabled: false,
    }
}

#[test]
fn runner_warmup_fixed_work_and_record() {
    let bytes = tiny_gguf();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let cfg = config();
    let clock = StepClock {
        t: Cell::new(0),
        step: 10,
    };
    let peak = || 1234u64;
    let reset_count = Cell::new(0u32);
    let reset = || reset_count.set(reset_count.get() + 1);
    let thermal = FixedThermal(31000);
    let freq = FixedFreq(1_800_000);
    let env = RunEnv {
        backend: &Scalar,
        pool: &InlinePool,
        clock: &clock,
        thermal: Some(&thermal),
        freq: Some(&freq),
        alloc_peak: Some(&peak),
        alloc_reset_peak: Some(&reset),
        largest_free_block: None,
    };
    let mut hook = inference_core::NoHook;
    let out = run(&model, &cfg, &env, &mut hook).unwrap();
    assert!(!out.cancelled);
    assert_eq!(out.runs.len(), 3, "warm-ups discarded");
    assert_eq!(reset_count.get(), 5);
    assert!(out.engine_init_ns.unwrap() > 0);
    assert_eq!(out.peak_engine_alloc_bytes, Some(1234));
    let probe = inference_core::Session::new(
        &model,
        inference_core::SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: cfg.context_len,
            max_bytes: u64::MAX,
        },
    )
    .unwrap();
    assert_eq!(out.kv_cache_bytes, probe.memory().kv_cache_bytes);
    assert_eq!(out.scratch_bytes, probe.memory().scratch_bytes);
    for m in &out.runs {
        assert_eq!(m.generated.len(), 4);
        assert_eq!(m.token_latencies_ns.len(), 3);
        assert!(m.prefill_ns > 0);
        assert!(m.ttft_ns >= m.prefill_ns);
        assert!(m.token_latencies_ns.iter().all(|&n| n > 0));
        assert_eq!(m.temperature_start_mc, Some(31000));
        assert_eq!(m.temperature_end_mc, Some(31000));
        assert_eq!(m.cpu_khz_start, Some(1_800_000));
        assert_eq!(m.cpu_khz_end, Some(1_800_000));
        assert!(!m.cancelled);
    }
    // Deterministic greedy sequences across reps.
    assert_eq!(out.runs[0].generated, out.runs[1].generated);

    // Fixed-work ignores EOS.
    let mut hook2 = inference_core::NoHook;
    let out_eos = run_with_eos(&model, &cfg, &env, &mut hook2, Some(0)).unwrap();
    for m in &out_eos.runs {
        assert_eq!(m.generated.len(), 4);
    }
    // stop_at_eos honours EOS id for the stopped token.
    let mut cfg_stop = cfg.clone();
    cfg_stop.stop_at_eos = true;
    let mut hook3 = inference_core::NoHook;
    let out_stop = run_with_eos(&model, &cfg_stop, &env, &mut hook3, Some(0)).unwrap();
    for m in &out_stop.runs {
        assert!(
            m.generated.is_empty(),
            "EOS id 0 is sampled first and stops the run"
        );
        assert!(m.token_latencies_ns.is_empty());
    }

    let meta = RecordMeta {
        device: "test-device".into(),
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
        quantization: "f32".into(),
        model_load_ns: Some(5),
        weight_bytes: model.weight_bytes(),
        system_available_bytes: None,
        energy_method: EnergyMethod::NotMeasured,
        energy_boundary: None,
        energy_joules: None,
        evidence: EvidenceLevel::HostDevelopment,
    };
    let mut rec = build_record(meta.clone(), &cfg, out);
    rec.backend = String::from("scalar");
    assert_eq!(
        rec.prompt_sha256,
        benchmark::prompt_sha256(&cfg.prompt_tokens)
    );
    assert_eq!(rec.schema_version, benchmark::SCHEMA_VERSION);
    assert_eq!(rec.schema_version, 2);
    assert_eq!(rec.failure, None);
    let j = json::to_json(&rec);
    assert!(j.contains("\"prompt_sha256\":\""));
    assert!(j.contains("\"output_tokens\":4"));
    assert!(j.contains("\"failure\":null"));

    // A frequency source that cannot identify the current core must record
    // null, never silently substitute CPU 0's clock.
    let zero_only = CoreZeroOnlyFreq;
    let env_no_core = RunEnv {
        backend: &Scalar,
        pool: &InlinePool,
        clock: &clock,
        thermal: Some(&thermal),
        freq: Some(&zero_only),
        alloc_peak: None,
        alloc_reset_peak: None,
        largest_free_block: None,
    };
    let out_no_core = run(&model, &cfg, &env_no_core, &mut hook).unwrap();
    for m in &out_no_core.runs {
        assert_eq!(m.cpu_khz_start, None);
        assert_eq!(m.cpu_khz_end, None);
    }
    let rec_no_core = build_record(meta, &cfg, out_no_core);
    let j_no_core = json::to_json(&rec_no_core);
    assert!(j_no_core.contains("\"cpu_khz_start\":null"));
    assert!(j_no_core.contains(
        "\"frequency_observations\":{\"status\":\"unavailable\",\"reason\":\"no CPU frequency samples were recorded during the measured runs\"}"
    ));
}

struct CancelOnNthVisit {
    visits: usize,
    cancel_at: usize,
}
impl StepHook for CancelOnNthVisit {
    fn between_layers(&mut self, _layer: usize) -> bool {
        self.visits += 1;
        self.visits < self.cancel_at
    }
}

#[test]
fn runner_cancellation_keeps_completed_runs() {
    let bytes = tiny_gguf();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let mut cfg = config();
    cfg.warmup_runs = 0;
    cfg.measured_runs = 3;
    let clock = StepClock {
        t: Cell::new(0),
        step: 10,
    };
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
    // One rep with 3 prompt tokens + 3 decode calls = 6 hook visits.
    // Cancel during the second rep (visit 8).
    let mut hook = CancelOnNthVisit {
        visits: 0,
        cancel_at: 8,
    };
    let out = run(&model, &cfg, &env, &mut hook).unwrap();
    assert!(out.cancelled);
    assert_eq!(out.runs.len(), 1);
    let meta = RecordMeta {
        device: "test".into(),
        hardware_variant: None,
        boot_env: BootEnvironment::QemuVirt,
        firmware: None,
        git_commit: "test".into(),
        build_id: "test".into(),
        compiler: "test".into(),
        target_features: "none".into(),
        cpu_features: Default::default(),
        model_sha256: "0".repeat(64),
        model_arch: "llama".into(),
        quantization: "f32".into(),
        model_load_ns: None,
        weight_bytes: 0,
        system_available_bytes: None,
        energy_method: EnergyMethod::NotMeasured,
        energy_boundary: None,
        energy_joules: None,
        evidence: EvidenceLevel::Emulated,
    };
    let rec = build_record(meta.clone(), &cfg, out);
    assert_eq!(rec.failure.as_deref(), Some("cancelled"));
    // A failure before any Session::new must not serialize a 0 duration.
    let early = build_record(meta, &cfg, benchmark::runner::RunOutput::default());
    assert_eq!(early.engine_init_ns, None);
    assert!(json::to_json(&early).contains("\"engine_init_ns\":null"));
    // A thermal stop reason replaces the generic cancellation marker in the
    // saved record; no reason leaves a normal run's failure untouched.
    let mut stopped = rec.clone();
    assert!(note_thermal_stop(&mut stopped, Some("OverTemperature")));
    assert_eq!(
        stopped.failure.as_deref(),
        Some("thermal stop: OverTemperature")
    );
    assert!(json::to_json(&stopped).contains("\"failure\":\"thermal stop: OverTemperature\""));
    let mut cancelled = rec.clone();
    assert!(!note_thermal_stop(&mut cancelled, None));
    assert_eq!(cancelled.failure.as_deref(), Some("cancelled"));
    let mut ok = rec.clone();
    ok.failure = None;
    assert!(!note_thermal_stop(&mut ok, Some("")));
    assert_eq!(ok.failure, None);
    let _ = RunMeasurement::default();
}

#[test]
fn runner_records_mid_run_min_max_samples_and_provenance() {
    let bytes = tiny_gguf();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let mut cfg = config();
    cfg.warmup_runs = 0;
    cfg.measured_runs = 1;
    cfg.output_tokens = 2;
    let clock = StepClock {
        t: Cell::new(0),
        step: 10,
    };
    let sensor = MidRunSpike {
        temperature_calls: Cell::new(0),
        frequency_calls: Cell::new(0),
    };
    let env = RunEnv {
        backend: &Scalar,
        pool: &InlinePool,
        clock: &clock,
        thermal: Some(&sensor),
        freq: Some(&sensor),
        alloc_peak: None,
        alloc_reset_peak: None,
        largest_free_block: None,
    };
    let mut hook = inference_core::NoHook;
    let out = run(&model, &cfg, &env, &mut hook).unwrap();
    assert_eq!(out.runs.len(), 1);
    let m = &out.runs[0];
    assert!(
        m.temperature_samples >= 5,
        "samples={}",
        m.temperature_samples
    );
    assert_eq!(m.temperature_start_mc, Some(30_000));
    assert_eq!(m.temperature_end_mc, Some(30_000));
    assert_eq!(m.temperature_min_mc, Some(30_000));
    assert_eq!(m.temperature_max_mc, Some(40_000));
    assert!(m.cpu_khz_samples >= 5);
    assert_eq!(m.cpu_khz_start, Some(1_800_000));
    assert_eq!(m.cpu_khz_end, Some(1_800_000));
    assert_eq!(m.cpu_khz_min, Some(1_800_000));
    assert_eq!(m.cpu_khz_max, Some(2_400_000));

    let meta = RecordMeta {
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
        quantization: "f32".into(),
        model_load_ns: None,
        weight_bytes: 0,
        system_available_bytes: None,
        energy_method: EnergyMethod::NotMeasured,
        energy_boundary: None,
        energy_joules: None,
        evidence: EvidenceLevel::HostDevelopment,
    };
    let rec = build_record(meta, &cfg, out);
    let j = json::to_json(&rec);
    assert!(j.contains("\"temperature_min_mc\":30000"));
    assert!(j.contains("\"temperature_max_mc\":40000"));
    assert!(j.contains("\"temperature_samples\":"));
    assert!(j.contains("\"cpu_khz_max\":2400000"));
    assert!(j.contains("\"cpu_khz_samples\":"));
    let thermal = rec
        .provenance
        .thermal_observations
        .value()
        .expect("thermal provenance measured");
    assert_eq!(thermal.min_mc, Some(30_000));
    assert_eq!(thermal.max_mc, Some(40_000));
    let freq = rec
        .provenance
        .frequency_observations
        .value()
        .expect("frequency provenance measured");
    assert_eq!(freq.min_khz, Some(1_800_000));
    assert_eq!(freq.max_khz, Some(2_400_000));
}

fn reference_generated(model: &Model<'_>, cfg: &BenchConfig) -> Vec<u32> {
    let mut session = Session::new(
        model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: cfg.context_len,
            max_bytes: u64::MAX,
        },
    )
    .unwrap();
    let mut sampler = Sampler::new(cfg.sampler, model.config.vocab_size);
    let mut hook = inference_core::NoHook;
    session
        .prefill(&cfg.prompt_tokens, &Scalar, &InlinePool, &mut hook)
        .unwrap();
    if cfg.output_tokens == 0 {
        return Vec::new();
    }
    let mut next = sampler.sample(session.logits());
    let mut generated = Vec::new();
    for i in 0..cfg.output_tokens {
        generated.push(next);
        if i + 1 == cfg.output_tokens {
            break;
        }
        session
            .decode(next, &Scalar, &InlinePool, &mut hook)
            .unwrap();
        next = sampler.sample(session.logits());
    }
    generated
}

fn drive_stepper(
    stepper: &mut BenchStepper<'_, '_>,
    env: &RunEnv<'_>,
    hook: &mut dyn StepHook,
) -> (
    Vec<benchmark::runner::StepProgress>,
    benchmark::runner::RunOutput,
) {
    let mut progress = Vec::new();
    loop {
        match stepper.step(env, hook).unwrap() {
            StepOutcome::InProgress(p) => progress.push(p),
            StepOutcome::Finished(out) => return (progress, out),
        }
    }
}

#[test]
fn stepper_matches_run_and_reference_tokens_progress() {
    let bytes = tiny_gguf();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let cfg = config();
    let expected = reference_generated(&model, &cfg);
    assert_eq!(expected.len(), cfg.output_tokens);

    let clock_a = StepClock {
        t: Cell::new(0),
        step: 10,
    };
    let env_a = RunEnv {
        backend: &Scalar,
        pool: &InlinePool,
        clock: &clock_a,
        thermal: None,
        freq: None,
        alloc_peak: None,
        alloc_reset_peak: None,
        largest_free_block: None,
    };
    let mut stepper = BenchStepper::new(&model, &cfg, None);
    let mut hook = inference_core::NoHook;
    let (progress, stepper_out) = drive_stepper(&mut stepper, &env_a, &mut hook);
    assert!(stepper.is_finished());

    let clock_b = StepClock {
        t: Cell::new(0),
        step: 10,
    };
    let env_b = RunEnv {
        backend: &Scalar,
        pool: &InlinePool,
        clock: &clock_b,
        thermal: None,
        freq: None,
        alloc_peak: None,
        alloc_reset_peak: None,
        largest_free_block: None,
    };
    let mut hook2 = inference_core::NoHook;
    let run_out = run(&model, &cfg, &env_b, &mut hook2).unwrap();
    assert_eq!(stepper_out, run_out, "stepper and run must be identical");
    assert_eq!(stepper_out.runs.len(), 3);
    for m in &stepper_out.runs {
        assert_eq!(m.generated, expected);
        assert_eq!(m.generated.len(), 4);
        assert_eq!(m.token_latencies_ns.len(), 3);
    }

    // Progress accounting: fixed-work total = reps * (prompt chunks + output).
    let chunks = cfg.prompt_tokens.len().div_ceil(PREFILL_CHUNK_TOKENS);
    let per_rep = chunks + cfg.output_tokens;
    let total = (cfg.warmup_runs + cfg.measured_runs) * per_rep;
    let mut last_completed = 0usize;
    let mut saw_prefill = false;
    let mut saw_decode = false;
    for p in &progress {
        assert_eq!(p.total, total);
        assert!(p.completed >= last_completed);
        assert!(p.completed <= total);
        last_completed = p.completed;
        assert!(p.total_reps == 5);
        if p.phase == BenchPhase::Prefill {
            saw_prefill = true;
        }
        if p.phase == BenchPhase::Decode {
            saw_decode = true;
        }
    }
    assert!(saw_prefill && saw_decode);
    let final_progress = stepper.progress();
    assert_eq!(final_progress.completed, total);
    assert_eq!(final_progress.phase, BenchPhase::Finished);

    // stop-at-EOS with EOS id 0: sampled first token is 0 in this synthetic
    // model, so no token is emitted and fewer units complete.
    let mut cfg_eos = cfg.clone();
    cfg_eos.stop_at_eos = true;
    cfg_eos.warmup_runs = 0;
    cfg_eos.measured_runs = 1;
    let clock_c = StepClock {
        t: Cell::new(0),
        step: 10,
    };
    let env_c = RunEnv {
        backend: &Scalar,
        pool: &InlinePool,
        clock: &clock_c,
        thermal: None,
        freq: None,
        alloc_peak: None,
        alloc_reset_peak: None,
        largest_free_block: None,
    };
    let mut stepper_eos = BenchStepper::new(&model, &cfg_eos, Some(0));
    let mut hook_eos = inference_core::NoHook;
    let (_, out_eos) = drive_stepper(&mut stepper_eos, &env_c, &mut hook_eos);
    assert_eq!(out_eos.runs.len(), 1);
    assert!(out_eos.runs[0].generated.is_empty());
    assert!(out_eos.runs[0].token_latencies_ns.is_empty());
    assert!(stepper_eos.progress().completed < stepper_eos.progress().total);
}

/// `with_prefill_batch`: a larger session chunk changes only the chunking
/// (fewer prefill steps, more scratch), never the generated tokens.
#[test]
fn stepper_prefill_batch_keeps_tokens_and_feeds_whole_chunks() {
    let bytes = tiny_gguf();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let mut cfg = config();
    cfg.prompt_tokens = (0..70u32).map(|i| i % 4).collect();
    cfg.context_len = 96;
    let expected = reference_generated(&model, &cfg);
    let mk_env = |clock| RunEnv {
        backend: &Scalar,
        pool: &InlinePool,
        clock,
        thermal: None,
        freq: None,
        alloc_peak: None,
        alloc_reset_peak: None,
        largest_free_block: None,
    };
    let clock_a = StepClock {
        t: Cell::new(0),
        step: 10,
    };
    let clock_b = StepClock {
        t: Cell::new(0),
        step: 10,
    };
    let mut hook = inference_core::NoHook;
    let mut plain = BenchStepper::new(&model, &cfg, None);
    let (_, plain_out) = drive_stepper(&mut plain, &mk_env(&clock_a), &mut hook);
    let mut big = BenchStepper::new(&model, &cfg, None).with_prefill_batch(64);
    let (progress, big_out) = drive_stepper(&mut big, &mk_env(&clock_b), &mut hook);
    let reps = cfg.warmup_runs + cfg.measured_runs;
    // 70 tokens: 3 steps of 32 by default, 2 steps (64 + 6) with chunk 64.
    assert_eq!(plain.progress().total, reps * (3 + cfg.output_tokens));
    assert_eq!(big.progress().total, reps * (2 + cfg.output_tokens));
    assert_eq!(big.progress().completed, big.progress().total);
    assert!(progress.iter().all(|p| p.total == big.progress().total));
    assert!(big_out.scratch_bytes > plain_out.scratch_bytes);
    for m in plain_out.runs.iter().chain(&big_out.runs) {
        assert_eq!(m.generated, expected);
    }
    // Out-of-range chunks are refused by the session, not silently clamped.
    let mut bad = BenchStepper::new(&model, &cfg, None).with_prefill_batch(4096);
    let clock_c = StepClock {
        t: Cell::new(0),
        step: 10,
    };
    assert!(bad.step(&mk_env(&clock_c), &mut hook).is_err());
}

struct CancelAfterVisits {
    visits: usize,
    cancel_at: usize,
}

impl StepHook for CancelAfterVisits {
    fn between_layers(&mut self, _layer: usize) -> bool {
        self.visits += 1;
        self.visits < self.cancel_at
    }
}

#[test]
fn stepper_cancels_mid_prefill_and_mid_decode() {
    let bytes = tiny_gguf();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let clock = StepClock {
        t: Cell::new(0),
        step: 10,
    };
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

    // Mid-prefill through the step hook: init step succeeds, prefill step
    // cancels and discards the incomplete rep.
    let mut cfg = config();
    cfg.warmup_runs = 0;
    cfg.measured_runs = 2;
    let mut stepper = BenchStepper::new(&model, &cfg, None);
    let mut noop = inference_core::NoHook;
    assert!(matches!(
        stepper.step(&env, &mut noop).unwrap(),
        StepOutcome::InProgress(_)
    ));
    let mut cancel_prefill = CancelAfterVisits {
        visits: 0,
        cancel_at: 1,
    };
    let out = stepper.step(&env, &mut cancel_prefill).unwrap();
    match out {
        StepOutcome::Finished(o) => {
            assert!(o.cancelled);
            assert!(o.runs.is_empty());
        }
        _ => panic!("expected finished cancellation"),
    }
    assert!(stepper.is_finished());

    // Mid-decode in the second rep: first measured rep is kept.
    let mut stepper2 = BenchStepper::new(&model, &cfg, None);
    let mut noop2 = inference_core::NoHook;
    // Init + prefill + 1 token decode in rep 0: 3 steps? init, prefill,
    // decode token0 (which also decodes), then retain rep 0 by driving until
    // the progress reports the next rep.
    loop {
        let p = stepper2.progress();
        if p.rep == 1 {
            break;
        }
        let _ = stepper2.step(&env, &mut noop2).unwrap();
    }
    // Run rep 1 init + prefill, then cancel on its first decode token via
    // between-step cancellation.
    loop {
        let p = stepper2.progress();
        if p.phase == BenchPhase::Decode && p.rep == 1 {
            break;
        }
        let _ = stepper2.step(&env, &mut noop2).unwrap();
    }
    stepper2.cancel();
    match stepper2.step(&env, &mut noop2).unwrap() {
        StepOutcome::Finished(o) => {
            assert!(o.cancelled);
            assert_eq!(o.runs.len(), 1);
            assert_eq!(o.runs[0].generated.len(), cfg.output_tokens);
        }
        _ => panic!("expected finished cancellation"),
    }

    // Between-step cancellation mid-prefill across two 32-token chunks.
    let mut cfg_long = cfg.clone();
    cfg_long.prompt_tokens = (0..40).map(|i| (i % 4) as u32).collect();
    cfg_long.context_len = 64;
    cfg_long.output_tokens = 2;
    cfg_long.measured_runs = 1;
    let mut stepper3 = BenchStepper::new(&model, &cfg_long, None);
    let mut noop3 = inference_core::NoHook;
    // init step
    assert!(matches!(
        stepper3.step(&env, &mut noop3).unwrap(),
        StepOutcome::InProgress(_)
    ));
    // first prefill chunk
    let p = match stepper3.step(&env, &mut noop3).unwrap() {
        StepOutcome::InProgress(p) => p,
        _ => panic!("expected first chunk in progress"),
    };
    assert_eq!(p.phase, BenchPhase::Prefill);
    assert_eq!(p.completed, 1);
    stepper3.cancel();
    match stepper3.step(&env, &mut noop3).unwrap() {
        StepOutcome::Finished(o) => {
            assert!(o.cancelled);
            assert!(o.runs.is_empty());
        }
        _ => panic!("expected finished cancellation"),
    }
}

#[test]
fn stepper_memory_budget_fails_cleanly() {
    let bytes = tiny_gguf();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let cfg = config();
    let clock = StepClock {
        t: Cell::new(0),
        step: 10,
    };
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
    let mut stepper = BenchStepper::new(&model, &cfg, None).with_max_bytes(1);
    let mut hook = inference_core::NoHook;
    assert_eq!(
        stepper.step(&env, &mut hook),
        Err(InferenceError::OutOfMemoryBudget {
            requested: stepper_memory_requested(&model)
        })
    );
}

fn stepper_memory_requested(model: &Model<'_>) -> u64 {
    Session::new(
        model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: 32,
            max_bytes: u64::MAX,
        },
    )
    .unwrap()
    .memory()
    .kv_cache_bytes
        + Session::new(
            model,
            SessionOptions {
                kv_type: inference_core::KvType::F32,
                context_len: 32,
                max_bytes: u64::MAX,
            },
        )
        .unwrap()
        .memory()
        .scratch_bytes
}
