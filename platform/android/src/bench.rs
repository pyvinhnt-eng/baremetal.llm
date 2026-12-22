//! Benchmark adapter. Calls crates/benchmark's frozen runner API when Agent F
//! has landed; before that, returns a clear error that the UI presents
//! gracefully instead of fabricating results.

pub struct BenchParams {
    pub context_len: usize,
    pub workers: usize,
    pub backend: String,
    pub prompt_tokens: usize,
    pub output_tokens: usize,
    pub warmup_runs: usize,
    pub measured_runs: usize,
    pub temperature: f32,
    pub top_k: usize,
    pub top_p: f32,
    pub seed: u64,
    pub stop_at_eos: bool,
    pub device: String,
    pub hardware_variant: String,
    pub firmware: String,
    pub is_emulator: bool,
    pub system_available_bytes: Option<u64>,
}

#[cfg(has_agent_f_runner)]
mod imp {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, Ordering};

    use benchmark::prompt::build_prompt;
    use benchmark::provenance::ProvenanceField;
    use benchmark::runner::{build_record, run_with_prefill_batch, RecordMeta, RunEnv, RunOutput};
    use benchmark::{BenchConfig, EnergyMethod, EnvironmentClass, EvidenceLevel};
    use inference_core::{CancelFlag, SamplerConfig};
    use jni::objects::{GlobalRef, JObject};
    use jni::{JNIEnv, JavaVM};
    use platform_api::{BootEnvironment, CpuFrequency, ThermalSensor};
    use platform_hosted::{detect_cpu_features, HostClock, ThreadPool, HOSTED_PREFILL_BATCH};

    use super::BenchParams;
    use crate::engine::{
        append_execution_provenance, execution_provenance_json, BackendImpl, BackendKind,
        ModelHandle,
    };

    static BENCH_CANCEL: AtomicBool = AtomicBool::new(false);

    pub fn cancel() {
        BENCH_CANCEL.store(true, Ordering::SeqCst);
    }

    struct JniThermal {
        vm: JavaVM,
        provider: GlobalRef,
    }

    impl ThermalSensor for JniThermal {
        fn read_millicelsius(&self) -> Option<i32> {
            let mut env = self.vm.get_env().ok()?;
            let call = env.call_method(
                self.provider.as_obj(),
                "batteryTempMillicelsius",
                "()I",
                &[],
            );
            match call {
                Ok(value) => {
                    let value = value.i().ok()?;
                    if value < 0 {
                        None
                    } else {
                        Some(value)
                    }
                }
                Err(_) => {
                    // Thermal data is optional supplementary evidence: clear a
                    // provider exception instead of failing the benchmark.
                    let _ = env.exception_clear();
                    None
                }
            }
        }
    }

    /// Minimum plausible CPU0 clock for a running Android device (100 MHz).
    /// The Android emulator's sysfs reports synthetic 1-2 kHz values; both
    /// those and any other implausible reading are recorded as N/A (`null`),
    /// matching the System screen's `cpuFrequencyDisplay` policy (H14-2).
    const MIN_PLAUSIBLE_CPU_KHZ: u32 = 100_000;

    struct ProcCpuFrequency {
        is_emulator: bool,
    }

    impl CpuFrequency for ProcCpuFrequency {
        fn current_khz(&self, cpu: usize) -> Option<u32> {
            if self.is_emulator {
                return None;
            }
            let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpufreq/scaling_cur_freq");
            let khz = std::fs::read_to_string(path)
                .ok()
                .and_then(|s| s.trim().parse::<u32>().ok())?;
            if khz < MIN_PLAUSIBLE_CPU_KHZ {
                None
            } else {
                Some(khz)
            }
        }
    }

    const CORPUS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../benchmarks/prompts/benchmark_corpus.txt"
    ));

    fn target_features() -> String {
        let mut f = Vec::new();
        if cfg!(target_feature = "neon") {
            f.push("neon");
        }
        if cfg!(target_feature = "fp16") {
            f.push("fp16");
        }
        if cfg!(target_feature = "dotprod") {
            f.push("dotprod");
        }
        if cfg!(target_feature = "i8mm") {
            f.push("i8mm");
        }
        if cfg!(target_feature = "sve") {
            f.push("sve");
        }
        if f.is_empty() {
            "none".to_string()
        } else {
            f.join(",")
        }
    }

    fn opt_string(s: &str) -> Option<String> {
        if s.is_empty() {
            None
        } else {
            Some(s.to_string())
        }
    }

    /// Real weight layout of the loaded model: rewrite `q4_0` -> `q4_0x4`
    /// and `q8_0` -> `q8_0x4` when that load-time repack ran, otherwise keep
    /// the plain GGUF quantization layout.
    fn weight_layout_name(quantization: &str, q4_repacked: bool, q8_repacked: bool) -> String {
        if quantization.is_empty() {
            return "unknown".to_string();
        }
        let mut out = String::new();
        for (i, part) in quantization.split(',').enumerate() {
            if i != 0 {
                out.push(',');
            }
            match part {
                "q4_0" if q4_repacked => out.push_str("q4_0x4"),
                "q8_0" if q8_repacked => out.push_str("q8_0x4"),
                other => out.push_str(other),
            }
        }
        out
    }

    pub fn run_benchmark(
        env: &mut JNIEnv,
        model: &ModelHandle,
        p: &BenchParams,
        thermal: &JObject,
    ) -> Result<String, String> {
        let kind = BackendKind::parse(&p.backend)?;
        if p.prompt_tokens == 0 {
            return Err("prompt tokens must be >= 1".to_string());
        }
        if p.context_len == 0 {
            return Err("context length must be >= 1".to_string());
        }
        if p.output_tokens == 0 {
            return Err("output tokens must be >= 1".to_string());
        }
        if p.measured_runs == 0 {
            return Err("measured runs must be >= 1".to_string());
        }
        let mut corpus_tokens = Vec::new();
        let max_corpus_tokens = CORPUS.len().saturating_mul(8).saturating_add(64);
        model
            .tokenizer
            .encode(CORPUS, false, max_corpus_tokens, &mut corpus_tokens)
            .map_err(|e| format!("corpus tokenize error: {e:?}"))?;
        if corpus_tokens.is_empty() {
            return Err("benchmark corpus tokenized to zero tokens".to_string());
        }
        let bos = if model.tokenizer.add_bos {
            model.tokenizer.bos
        } else {
            None
        };
        let prompt_tokens = build_prompt(&corpus_tokens, bos, p.prompt_tokens);
        let needed = prompt_tokens.len().saturating_add(p.output_tokens);
        if needed > p.context_len {
            return Err(format!(
                "prompt_tokens ({}) + output_tokens ({}) exceeds context ({})",
                prompt_tokens.len(),
                p.output_tokens,
                p.context_len
            ));
        }
        let cfg = BenchConfig {
            prompt_tokens,
            output_tokens: p.output_tokens,
            context_len: p.context_len,
            workers: p.workers.max(1),
            warmup_runs: p.warmup_runs,
            measured_runs: p.measured_runs,
            sampler: SamplerConfig {
                temperature: p.temperature,
                top_k: p.top_k,
                top_p: p.top_p,
                seed: p.seed,
            },
            stop_at_eos: p.stop_at_eos,
            ui_enabled: false,
        };
        let backend = BackendImpl::new(kind);
        let pool = ThreadPool::new(p.workers.max(1));
        let clock = HostClock::new();
        let vm = env
            .get_java_vm()
            .map_err(|e| format!("cannot get JavaVM: {e}"))?;
        let provider = env
            .new_global_ref(thermal)
            .map_err(|e| format!("cannot reference thermal provider: {e}"))?;
        let thermal_sensor = JniThermal { vm, provider };
        let freq = ProcCpuFrequency {
            is_emulator: p.is_emulator,
        };
        let baseline = Cell::new(0u64);
        let reset = || {
            crate::ALLOCATOR.reset_peak();
            baseline.set(crate::ALLOCATOR.live_bytes());
        };
        let peak = || crate::ALLOCATOR.peak_bytes().saturating_sub(baseline.get());
        let run_env = RunEnv {
            backend: backend.as_backend(),
            pool: &pool,
            clock: &clock,
            thermal: Some(&thermal_sensor),
            freq: Some(&freq),
            alloc_peak: Some(&peak),
            alloc_reset_peak: Some(&reset),
            largest_free_block: None,
        };
        BENCH_CANCEL.store(false, Ordering::SeqCst);
        let mut hook = CancelFlag(&BENCH_CANCEL);
        let features = detect_cpu_features();
        let sha = model
            .model_sha256
            .clone()
            .ok_or_else(|| "model sha256 unavailable".to_string())?;
        let meta = RecordMeta {
            device: p.device.clone(),
            hardware_variant: opt_string(&p.hardware_variant),
            boot_env: BootEnvironment::AndroidHosted,
            firmware: opt_string(&p.firmware),
            git_commit: benchmark::git_commit().to_string(),
            build_id: benchmark::build_id().to_string(),
            compiler: benchmark::compiler_version().to_string(),
            target_features: target_features(),
            cpu_features: features,
            model_sha256: sha,
            model_arch: "llama".to_string(),
            quantization: model.quantization.clone(),
            model_load_ns: Some(model.model_load_ns),
            weight_bytes: model.model.weight_bytes(),
            system_available_bytes: p.system_available_bytes,
            energy_method: EnergyMethod::NotMeasured,
            energy_boundary: None,
            energy_joules: None,
            evidence: if p.is_emulator {
                EvidenceLevel::Emulated
            } else {
                EvidenceLevel::PhysicalDevice
            },
        };
        // `open_model` repacks Q4_0 and Q8_0 matrices in place on DotProd
        // CPUs before `Model::load`; otherwise they keep the plain GGUF
        // layout. The accelerator backend keeps Q8_0 plain.
        let weight_layout = weight_layout_name(
            &model.quantization,
            model.q4_repack_ns.is_some(),
            model.q8_repack_ns.is_some(),
        );
        // Same prefill chunk as the app's CPU session (`engine.rs`).
        let mut record = match run_with_prefill_batch(
            &model.model,
            &cfg,
            &run_env,
            &mut hook,
            model.tokenizer.eos,
            HOSTED_PREFILL_BATCH,
        ) {
            Ok(out) => build_record(meta, &cfg, out),
            Err(e) => {
                let mut r = build_record(meta, &cfg, RunOutput::default());
                r.failure = Some(format!("{e:?}"));
                r
            }
        };
        // Always the CPU backend that really ran: this runner attaches no
        // accelerator, even when "ounpu" was requested.
        let effective_backend = backend.as_backend().name().to_string();
        record.backend = effective_backend.clone();
        record
            .provenance
            .set_environment_class(Some(if p.is_emulator {
                EnvironmentClass::AndroidEmulator
            } else {
                EnvironmentClass::AndroidPhysicalUserspace
            }));
        let fingerprint = record.model_sha256.clone();
        record.provenance.set_model_fingerprint(Some(&fingerprint));
        record
            .provenance
            .set_prompt_token_ids(&record.config.prompt_tokens);
        record
            .provenance
            .set_context_len(Some(record.config.context_len as u64));
        record.provenance.set_workers(Some(record.config.workers));
        record.provenance.set_backend(Some(&effective_backend));
        record.provenance.set_backend_fallback(Some(
            p.backend == "aarch64" && effective_backend == "aarch64-scalar",
        ));
        record.provenance.set_weight_layout(Some(&weight_layout));
        record.provenance.cpu_affinity = ProvenanceField::unavailable(
            "Android hosted benchmark threads are scheduled by the OS; this path sets no CPU affinity",
        );
        record.provenance.set_thermal_sensor(Some(
            "android:battery-temp (BatteryManager EXTRA_TEMPERATURE via NativeBridge.ThermalProvider)",
        ));
        record.provenance.set_thermal_boundary(Some(
            "battery temperature sampled by the JNI ThermalProvider at repetition start, each bounded prefill/decode step boundary before timed work, and repetition end",
        ));
        // The frozen benchmark runner creates plain CPU sessions and does not
        // attach an accelerator, so no adapter device class, accelerator op
        // count or fallback exists for this record.
        let provenance = execution_provenance_json(
            Some(&p.backend),
            Some(&effective_backend),
            None,
            (0, 0, 0),
            None,
            None,
        );
        let json = benchmark::json::to_json(&record);
        Ok(append_execution_provenance(&json, &provenance))
    }
}

#[cfg(not(has_agent_f_runner))]
mod imp {
    use jni::objects::JObject;
    use jni::JNIEnv;

    use super::BenchParams;
    use crate::engine::ModelHandle;

    pub fn cancel() {}

    pub fn run_benchmark(
        _env: &mut JNIEnv,
        _model: &ModelHandle,
        _p: &BenchParams,
        _thermal: &JObject,
    ) -> Result<String, String> {
        Err("benchmark runner unavailable: crates/benchmark runner (Agent F) is not merged in this build".to_string())
    }
}

pub use imp::{cancel, run_benchmark};
