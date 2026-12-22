//! Host profiling-overhead harness: runs the same fixed greedy workload as
//! `bmllm bench` with the Profiler runtime switch off or on, reporting raw
//! per-repetition timings (the shell wrapper reverses order between rounds).
//!
//! Build/run:
//!   cargo run --release -p telemetry --example profile_overhead -- \
//!     --model models/smollm2-135m-q4_0.gguf --profile on --json out.json
//! Add `--no-default-features` to the cargo invocation to compile the
//! profiler out (compiled_in=false); all Profiler calls become no-ops.

use std::io::Write;
use std::time::Instant;

use backend_aarch64::Aarch64;
use inference_core::{Model, Sampler, SamplerConfig, Session, SessionOptions, StepHook};
use model_format::{Gguf, Limits, MetaValue};
use platform_api::{Clock, CpuFeatures, InlinePool, WorkerPool};
use telemetry::{LayerTimer, Profiler};

/// Local host clock so the example has no dependency that would re-enable the
/// profiler feature during `--no-default-features` builds.
#[derive(Debug)]
struct HostClock {
    start: Instant,
}

impl HostClock {
    fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Clock for HostClock {
    fn now_ns(&self) -> u64 {
        self.start.elapsed().as_nanos() as u64
    }
}

fn detect_cpu_features() -> CpuFeatures {
    #[cfg(target_arch = "aarch64")]
    {
        CpuFeatures {
            neon: std::arch::is_aarch64_feature_detected!("neon"),
            fp16: std::arch::is_aarch64_feature_detected!("fp16"),
            dotprod: std::arch::is_aarch64_feature_detected!("dotprod"),
            i8mm: std::arch::is_aarch64_feature_detected!("i8mm"),
            sve: std::arch::is_aarch64_feature_detected!("sve"),
        }
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        CpuFeatures::default()
    }
}

const CORPUS: &str = include_str!("../../../benchmarks/prompts/benchmark_corpus.txt");

#[derive(Debug)]
struct ProfileHook<'a> {
    timer: LayerTimer<'a>,
    clock: &'a HostClock,
}

impl StepHook for ProfileHook<'_> {
    fn between_layers(&mut self, layer: usize) -> bool {
        if self.timer.is_enabled() {
            let now = self.clock.now_ns();
            self.timer.before_layer(layer, now);
        }
        true
    }
}

struct Opts {
    model: String,
    prompt_tokens: usize,
    gen: usize,
    ctx: Option<usize>,
    workers: usize,
    reps: usize,
    warmup: usize,
    profile: bool,
    json: Option<String>,
}

fn parse_opts() -> Result<Opts, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut o = Opts {
        model: String::new(),
        prompt_tokens: 32,
        gen: 16,
        ctx: None,
        workers: 4,
        reps: 5,
        warmup: 1,
        profile: true,
        json: None,
    };
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].as_str();
        let mut take = || -> Result<String, String> {
            i += 1;
            args.get(i)
                .cloned()
                .ok_or_else(|| format!("missing value for {a}"))
        };
        match a {
            "--model" | "-m" => o.model = take()?,
            "--prompt-tokens" => {
                o.prompt_tokens = take()?.parse().map_err(|_| "bad --prompt-tokens")?
            }
            "--gen" => o.gen = take()?.parse().map_err(|_| "bad --gen")?,
            "--ctx" => o.ctx = Some(take()?.parse().map_err(|_| "bad --ctx")?),
            "--workers" => o.workers = take()?.parse().map_err(|_| "bad --workers")?,
            "--reps" => o.reps = take()?.parse().map_err(|_| "bad --reps")?,
            "--warmup" => o.warmup = take()?.parse().map_err(|_| "bad --warmup")?,
            "--profile" => match take()?.as_str() {
                "on" | "1" | "true" => o.profile = true,
                "off" | "0" | "false" => o.profile = false,
                other => return Err(format!("bad --profile {other} (use on|off)")),
            },
            "--json" => o.json = Some(take()?),
            "-h" | "--help" => {
                println!("profile_overhead --model M [--profile on|off] [--prompt-tokens N] [--gen N] [--ctx N] [--workers N] [--reps N] [--warmup N] [--json OUT]");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
        i += 1;
    }
    if o.model.is_empty() {
        return Err("missing --model".into());
    }
    Ok(o)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("profile_overhead: {e}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let o = parse_opts()?;
    let clock = HostClock::new();
    let t_load = Instant::now();
    let bytes = std::fs::read(&o.model).map_err(|e| format!("read {}: {e}", o.model))?;
    let gguf = Gguf::parse(&bytes, &Limits::default()).map_err(|e| format!("gguf: {e:?}"))?;
    let arch = match gguf.get("general.architecture") {
        Some(MetaValue::Str(s)) => s.to_string(),
        _ => "llama".to_string(),
    };
    let tokenizer =
        tokenizer::Tokenizer::from_gguf(&gguf).map_err(|e| format!("tokenizer: {e:?}"))?;
    let model = Model::load(&gguf).map_err(|e| format!("model: {e:?}"))?;
    let load_ms = t_load.elapsed().as_secs_f64() * 1000.0;

    let mut corpus_tokens = Vec::new();
    let max_tokens = CORPUS.len().saturating_mul(8).saturating_add(64);
    tokenizer
        .encode(CORPUS, false, max_tokens, &mut corpus_tokens)
        .map_err(|e| format!("tokenize: {e:?}"))?;
    let bos = if tokenizer.add_bos {
        tokenizer.bos
    } else {
        None
    };
    let prompt_tokens = benchmark_prompt(&corpus_tokens, bos, o.prompt_tokens);
    let context_len = o.ctx.unwrap_or(model.config.max_seq_len);
    // InlinePool keeps this example dependency-free and single-threaded; the
    // measured hook overhead is the per-layer timer cost, independent of pool size.
    let pool = InlinePool;
    let workers = pool.workers();
    let _ = o.workers;
    let backend = Aarch64::new(detect_cpu_features());
    let mut prof = Profiler::new(o.profile);

    let mut prefill_ns = Vec::new();
    let mut ttft_ns = Vec::new();
    let mut decode_ns = Vec::new();
    let mut peak_profiled_layer_ns = 0u64;
    for rep in 0..(o.warmup + o.reps) {
        let mut session = Session::new(
            &model,
            SessionOptions {
                kv_type: inference_core::KvType::F32,
                context_len,
                max_bytes: u64::MAX,
            },
        )
        .map_err(|e| format!("session: {e:?}"))?;
        let mut sampler = Sampler::new(SamplerConfig::GREEDY, model.config.vocab_size);
        if o.profile {
            prof.reset();
        }
        // Warm-up repetitions are timed too so all order effects are visible;
        // the wrapper keeps only measured entries after warm-up count.
        let t_prefill = clock.now_ns();
        let mut hook = ProfileHook {
            timer: LayerTimer::new(&mut prof),
            clock: &clock,
        };
        session
            .prefill(&prompt_tokens, &backend, &pool, &mut hook)
            .map_err(|e| format!("prefill: {e:?}"))?;
        if hook.timer.is_enabled() {
            hook.timer.finish(clock.now_ns());
        }
        let prefill_elapsed = clock.now_ns().saturating_sub(t_prefill);
        let mut next = sampler.sample(session.logits());
        let t_ttft = clock.now_ns().saturating_sub(t_prefill);
        let mut dec_ns = 0u64;
        let mut generated = Vec::with_capacity(o.gen);
        for k in 0..o.gen {
            generated.push(next);
            if k + 1 < o.gen {
                let d0 = clock.now_ns();
                let mut hook = ProfileHook {
                    timer: LayerTimer::new(&mut prof),
                    clock: &clock,
                };
                session
                    .decode(next, &backend, &pool, &mut hook)
                    .map_err(|e| format!("decode: {e:?}"))?;
                if hook.timer.is_enabled() {
                    hook.timer.finish(clock.now_ns());
                }
                dec_ns = dec_ns.saturating_add(clock.now_ns().saturating_sub(d0));
                next = sampler.sample(session.logits());
            }
        }
        let profiled = prof.snapshot();
        peak_profiled_layer_ns = peak_profiled_layer_ns.max(profiled.layer_ns.iter().sum());
        if rep >= o.warmup {
            prefill_ns.push(prefill_elapsed);
            ttft_ns.push(t_ttft);
            decode_ns.push(dec_ns);
            let _ = generated;
        }
    }

    let compiled_in = Profiler::compiled_in();
    let mut out = String::new();
    out.push_str("{\"compiled_in\":");
    out.push_str(if compiled_in { "true" } else { "false" });
    out.push_str(",\"profile_requested\":");
    out.push_str(if o.profile { "true" } else { "false" });
    out.push_str(&format!(
        ",\"model\":\"{}\",\"model_arch\":\"{}\",\"prompt_tokens\":{},\"gen\":{},\"context_len\":{},\"workers\":{},\"reps\":{},\"warmup\":{},\"model_load_ms\":{:.3},\"prefill_ns\":{:?},\"ttft_ns\":{:?},\"decode_ns\":{:?},\"sum_layer_ns_last\":{}}}",
        escape(&o.model),
        escape(&arch),
        prompt_tokens.len(),
        o.gen,
        context_len,
        workers,
        o.reps,
        o.warmup,
        load_ms,
        prefill_ns,
        ttft_ns,
        decode_ns,
        peak_profiled_layer_ns
    ));
    if let Some(path) = &o.json {
        std::fs::write(path, format!("{out}\n")).map_err(|e| format!("write {path}: {e}"))?;
    }
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{out}").map_err(|e| e.to_string())?;
    Ok(())
}

// Kept local so this example has no dependency on benchmark's allocator/schema.
fn benchmark_prompt(cycle: &[u32], bos: Option<u32>, target_len: usize) -> Vec<u32> {
    let mut out = Vec::with_capacity(target_len);
    if target_len == 0 {
        return out;
    }
    if let Some(b) = bos {
        out.push(b);
    }
    if cycle.is_empty() {
        return out;
    }
    let mut i = 0usize;
    while out.len() < target_len {
        out.push(cycle[i]);
        i += 1;
        if i == cycle.len() {
            i = 0;
        }
    }
    out
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
