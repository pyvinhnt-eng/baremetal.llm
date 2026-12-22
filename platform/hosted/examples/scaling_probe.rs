//! Multicore scaling probe: attributes decode wall time to worker compute,
//! synchronisation wait and caller dispatch using `WorkerPool::worker_stats`.
//!
//! Hosted development utility (not a benchmark record writer). Example:
//!   cargo run --release -p platform-hosted --example scaling_probe -- \
//!     --model models/stories15M-q4_0.gguf --workers 4 --ctx 128 \
//!     --prompt-tokens 32 --gen 64 --reps 3 --stats on

use backend_aarch64::Aarch64;
use backend_scalar::Scalar;
use benchmark::prompt::build_prompt;
use compute::Backend;
use inference_core::{Model, NoHook, Sampler, SamplerConfig, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::{Clock, WorkerPool, WorkerStat};
use platform_hosted::{detect_cpu_features, HostClock, ThreadPool};
use tokenizer::Tokenizer;

const CORPUS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../benchmarks/prompts/benchmark_corpus.txt"
));
const MAX_WORKERS: usize = 16;

struct Opts {
    model: String,
    workers: usize,
    ctx: usize,
    prompt_tokens: usize,
    gen: usize,
    reps: usize,
    stats: bool,
    backend: String,
}

fn parse_opts() -> Result<Opts, String> {
    let mut model = None;
    let mut workers = 1usize;
    let mut ctx = 512usize;
    let mut prompt_tokens = 64usize;
    let mut gen = 32usize;
    let mut reps = 3usize;
    let mut stats = true;
    let mut backend = if cfg!(target_arch = "aarch64") {
        "aarch64".to_string()
    } else {
        "scalar".to_string()
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0usize;
    while i < args.len() {
        let flag = args[i].as_str();
        let mut next = || -> Result<String, String> {
            i += 1;
            args.get(i)
                .cloned()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag {
            "--model" | "-m" => model = Some(next()?),
            "--workers" | "-t" => workers = next()?.parse().map_err(|_| "workers")?,
            "--ctx" => ctx = next()?.parse().map_err(|_| "ctx")?,
            "--prompt-tokens" => prompt_tokens = next()?.parse().map_err(|_| "prompt-tokens")?,
            "--gen" | "-n" => gen = next()?.parse().map_err(|_| "gen")?,
            "--reps" => reps = next()?.parse().map_err(|_| "reps")?,
            "--stats" => stats = next()? == "on",
            "--backend" => backend = next()?,
            other => return Err(format!("unknown option {other}")),
        }
        i += 1;
    }
    Ok(Opts {
        model: model.ok_or("missing --model")?,
        workers: workers.max(1),
        ctx,
        prompt_tokens,
        gen,
        reps: reps.max(1),
        stats,
        backend,
    })
}

#[derive(Clone, Copy, Default)]
struct Totals {
    runs: u64,
    tasks: u64,
    busy_ns: u64,
    wait_ns: u64,
    dispatch_ns: u64,
}

fn main() -> Result<(), String> {
    let o = parse_opts()?;
    let bytes = std::fs::read(&o.model).map_err(|e| format!("read {}: {e}", o.model))?;
    let gguf = Gguf::parse(&bytes, &Limits::default()).map_err(|e| format!("{e:?}"))?;
    let tokenizer = Tokenizer::from_gguf(&gguf).map_err(|e| format!("{e:?}"))?;
    let model = Model::load(&gguf).map_err(|e| format!("{e:?}"))?;
    let cfg = model.config;
    let mut corpus_tokens = Vec::new();
    tokenizer
        .encode(CORPUS, false, CORPUS.len() * 8 + 64, &mut corpus_tokens)
        .map_err(|e| format!("{e:?}"))?;
    let bos = if tokenizer.add_bos {
        tokenizer.bos
    } else {
        None
    };
    let prompt = build_prompt(&corpus_tokens, bos, o.prompt_tokens);

    let scalar = Scalar;
    let aarch64 = Aarch64::new(detect_cpu_features());
    let backend: &dyn Backend = match o.backend.as_str() {
        "scalar" => &scalar,
        "aarch64" => &aarch64,
        other => return Err(format!("unknown backend {other}")),
    };
    let pool = ThreadPool::new(o.workers);
    pool.set_stats_enabled(o.stats);
    let clock = HostClock::new();
    let sampler_cfg = SamplerConfig::GREEDY;

    let mut prefill_ns = 0u64;
    let mut decode_totals_ns = 0u64;
    let mut decode_steps = 0u64;
    let mut per_worker = [Totals::default(); MAX_WORKERS];
    let mut worker_count = 0usize;

    for _ in 0..o.reps {
        let mut session = Session::new(
            &model,
            SessionOptions {
                kv_type: inference_core::KvType::F32,
                context_len: o.ctx,
                max_bytes: u64::MAX,
            },
        )
        .map_err(|e| format!("{e:?}"))?;
        let t0 = clock.now_ns();
        session
            .prefill(&prompt, backend, &pool, &mut NoHook)
            .map_err(|e| format!("{e:?}"))?;
        prefill_ns = prefill_ns.saturating_add(clock.now_ns().saturating_sub(t0));
        let mut sampler = Sampler::new(sampler_cfg, cfg.vocab_size);
        let mut next = sampler.sample(session.logits());
        // Warm one decode step so caches/pools are hot; it is not counted in
        // either the timed loop or the worker stats.
        session
            .decode(next, backend, &pool, &mut NoHook)
            .map_err(|e| format!("{e:?}"))?;
        next = sampler.sample(session.logits());

        pool.reset_worker_stats();
        let d0 = clock.now_ns();
        for _ in 1..o.gen {
            session
                .decode(next, backend, &pool, &mut NoHook)
                .map_err(|e| format!("{e:?}"))?;
            next = sampler.sample(session.logits());
            decode_steps += 1;
        }
        decode_totals_ns = decode_totals_ns.saturating_add(clock.now_ns().saturating_sub(d0));
        let mut rep_stats = [WorkerStat::default(); MAX_WORKERS];
        let n = pool.worker_stats(&mut rep_stats).min(MAX_WORKERS);
        worker_count = worker_count.max(n);
        for (i, slot) in per_worker.iter_mut().enumerate().take(n) {
            let s = rep_stats[i];
            slot.runs = slot.runs.saturating_add(s.runs);
            slot.tasks = slot.tasks.saturating_add(s.tasks);
            slot.busy_ns = slot.busy_ns.saturating_add(s.busy_ns.unwrap_or(0));
            slot.wait_ns = slot.wait_ns.saturating_add(s.wait_ns.unwrap_or(0));
            slot.dispatch_ns = slot.dispatch_ns.saturating_add(s.dispatch_ns.unwrap_or(0));
        }
    }

    let steps = decode_steps.max(1);
    let decode_tok_s = decode_steps as f64 / (decode_totals_ns as f64 / 1e9);
    let prefill_tok_s = (prompt.len() * o.reps) as f64 / (prefill_ns as f64 / 1e9);
    println!(
        "probe model={} workers={} ctx={} prompt={} gen={} reps={} stats={} backend={}",
        o.model,
        o.workers,
        o.ctx,
        prompt.len(),
        o.gen,
        o.reps,
        if o.stats { "on" } else { "off" },
        backend.name()
    );
    println!(
        "prefill_tok_s={:.1} decode_tok_s={:.1} decode_ns_per_step={:.1}",
        prefill_tok_s,
        decode_tok_s,
        decode_totals_ns as f64 / decode_steps.max(1) as f64
    );
    if o.stats {
        let workers = worker_count.max(1);
        let runs = per_worker[0].runs;
        let mut tasks = 0u64;
        let mut busy = 0u64;
        let mut wait = 0u64;
        let mut dispatch = 0u64;
        for s in per_worker.iter().take(worker_count) {
            tasks = tasks.saturating_add(s.tasks);
            busy = busy.saturating_add(s.busy_ns);
            wait = wait.saturating_add(s.wait_ns);
            dispatch = dispatch.saturating_add(s.dispatch_ns);
        }
        let runs_max = runs.max(1);
        let total = busy.saturating_add(wait).saturating_add(dispatch).max(1);
        println!(
            "runs_total={} runs_per_token={:.2} tasks_total={} tasks_per_run={:.2}",
            runs,
            runs as f64 / steps as f64,
            tasks,
            tasks as f64 / runs_max as f64
        );
        println!(
            "sum_busy_ms={:.3} sum_wait_ms={:.3} sum_dispatch_ms={:.3} share_busy={:.3} share_wait={:.3} share_dispatch={:.3}",
            busy as f64 / 1e6,
            wait as f64 / 1e6,
            dispatch as f64 / 1e6,
            busy as f64 / total as f64,
            wait as f64 / total as f64,
            dispatch as f64 / total as f64
        );
        println!(
            "per_worker: {}",
            per_worker[..worker_count]
                .iter()
                .enumerate()
                .map(|(i, s)| format!(
                    "w{}[runs={} tasks={} busy_ms={:.3} wait_ms={:.3} dispatch_ms={:.3}]",
                    i,
                    s.runs,
                    s.tasks,
                    s.busy_ns as f64 / 1e6,
                    s.wait_ns as f64 / 1e6,
                    s.dispatch_ns as f64 / 1e6
                ))
                .collect::<Vec<_>>()
                .join(" ")
        );
        println!(
            "per_run_ns: busy_per_worker={:.0} wait_per_worker={:.0} dispatch_caller={:.0} busy_per_task_ns={:.0}",
            busy as f64 / (runs_max as f64 * workers as f64),
            wait as f64 / (runs_max as f64 * workers as f64),
            dispatch as f64 / runs_max as f64,
            busy as f64 / tasks.max(1) as f64
        );
    }
    Ok(())
}
