//! Host responsiveness / UI overhead measurements (HostDevelopment only).
//!
//! Measures real inference through `CoreEngine` in two modes:
//! * headless: direct `Engine::start` / `Engine::step` loop, no UI;
//! * ui: `App` driven by the normal `tick` + `render` loop with an in-memory
//!   1080x2400 Xrgb8888 framebuffer (portrait, default on-screen keyboard).
//!
//! Configurations match benchmarks/results/phase14-baseline:
//! stories15M Q4_0 ctx128 p32/g64 and SmolLM2-135M Q4_0 ctx512 p64/g64, each
//! at 1 and 4 workers, aarch64 backend, greedy, 1 warm-up + 5 measured reps.
//!
//! Raw JSON is written to benchmarks/results/phase14-ui/host-ui-responsiveness.json.

use std::alloc::System;
use std::hint::black_box;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Instant;

use backend_aarch64::Aarch64;
use benchmark::alloc_counter::CountingAlloc;
use benchmark::prompt::build_prompt;
use compute::Backend;
use inference_core::{Model, SamplerConfig, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::{Clock, Framebuffer, FramebufferInfo, PixelFormat, Rect, WorkerPool};
use platform_hosted::{detect_cpu_features, platform_info, ThreadPool};
use tokenizer::{Tokenizer, Utf8Stream};
use tui::app::{App, AppConfig, Screen};
use tui::engine::{
    BenchRequest, BenchRunner, BenchStatus, CoreEngine, Engine, EngineError, EngineStats,
    EngineStep,
};
use tui::input::UiAction;

#[global_allocator]
static ALLOC: CountingAlloc<System> = CountingAlloc::new(System);

const CORPUS: &str = include_str!("../../../benchmarks/prompts/benchmark_corpus.txt");
const FB_WIDTH: u32 = 1080;
const FB_HEIGHT: u32 = 2400;
const FB_BYTES: usize = (FB_WIDTH as usize) * (FB_HEIGHT as usize) * 4;

struct ExampleClock;
fn start_instant() -> &'static Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now)
}
impl Clock for ExampleClock {
    fn now_ns(&self) -> u64 {
        start_instant().elapsed().as_nanos() as u64
    }
}

struct MemFb {
    info: FramebufferInfo,
    buf: Vec<u8>,
    presents: usize,
    dirty_rects: Vec<Rect>,
}

impl MemFb {
    fn new() -> Self {
        Self {
            info: FramebufferInfo {
                width: FB_WIDTH,
                height: FB_HEIGHT,
                stride_bytes: FB_WIDTH * 4,
                format: PixelFormat::Xrgb8888,
            },
            buf: vec![0u8; FB_BYTES],
            presents: 0,
            dirty_rects: Vec::new(),
        }
    }
}

impl Framebuffer for MemFb {
    fn info(&self) -> FramebufferInfo {
        self.info
    }
    fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.buf
    }
    fn present(&mut self, dirty: Rect) {
        self.presents += 1;
        self.dirty_rects.push(dirty);
    }
}

#[derive(Clone, Copy)]
struct Spec {
    model_label: &'static str,
    model_path: &'static str,
    ctx: usize,
    prompt_tokens: usize,
    gen_tokens: usize,
    workers: usize,
}

struct RepResult {
    wall_ns: u64,
    generated_tokens: usize,
    wall_tok_s: f64,
    engine_prefill_tok_s: Option<f32>,
    engine_decode_tok_s: Option<f32>,
    render_ns_total: u64,
    render_ns_per_token: u64,
    presents_total: usize,
    renders: usize,
    max_dirty_rect_area: u64,
    min_dirty_rect_area: u64,
    ui_presents_per_token: f64,
    render_alloc_calls_total: u64,
    render_alloc_bytes_total: u64,
    tick_alloc_calls_total: u64,
    tick_alloc_bytes_total: u64,
}

fn median_f64(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if v.is_empty() {
        0.0
    } else {
        v[v.len() / 2]
    }
}

fn median_u64(mut v: Vec<u64>) -> u64 {
    v.sort_unstable();
    if v.is_empty() {
        0
    } else {
        v[v.len() / 2]
    }
}

fn load_model(
    path: &str,
) -> Result<
    (
        &'static Gguf<'static>,
        &'static Model<'static>,
        &'static dyn Backend,
    ),
    String,
> {
    let bytes: &'static [u8] = Box::leak(
        std::fs::read(path)
            .map_err(|e| format!("read {path}: {e}"))?
            .into_boxed_slice(),
    );
    let gguf: &'static Gguf<'static> = Box::leak(Box::new(
        Gguf::parse(bytes, &Limits::default()).map_err(|e| format!("{e:?}"))?,
    ));
    let model = Model::load(gguf).map_err(|e| format!("{e:?}"))?;
    let model: &'static Model<'static> = Box::leak(Box::new(model));
    let backend: &'static dyn Backend = Box::leak(Box::new(Aarch64::new(detect_cpu_features())));
    Ok((gguf, model, backend))
}

fn build_prompt_text(gguf: &Gguf<'_>, prompt_tokens: usize) -> Result<String, String> {
    let tokenizer = Tokenizer::from_gguf(gguf).map_err(|e| format!("{e:?}"))?;
    let mut corpus = Vec::new();
    tokenizer
        .encode(CORPUS, false, CORPUS.len() * 8 + 64, &mut corpus)
        .map_err(|e| format!("{e:?}"))?;
    let bos = if tokenizer.add_bos {
        tokenizer.bos
    } else {
        None
    };
    let ids = build_prompt(&corpus, bos, prompt_tokens);
    let mut text = String::new();
    let mut utf8 = Utf8Stream::default();
    for id in &ids {
        let mut piece = Vec::new();
        tokenizer.piece_bytes(*id, &mut piece);
        utf8.push(&piece, &mut |s| text.push_str(s));
    }
    // UiAction::Insert treats newlines as Submit/not-insertable; keep the
    // same token text with line breaks flattened to spaces.
    let text: String = text
        .chars()
        .map(|c| {
            if c == '\n' || c == '\r' || c == '\t' {
                ' '
            } else {
                c
            }
        })
        .collect();
    Ok(text)
}

#[allow(clippy::too_many_arguments)]
fn run_headless_reps(
    gguf: &Gguf<'_>,
    model: &'static Model<'static>,
    backend: &'static dyn Backend,
    pool: &'static dyn WorkerPool,
    spec: &Spec,
    prompt: &str,
    reps: usize,
    warmup: usize,
) -> Result<Vec<RepResult>, String> {
    let backends = [backend];
    let tokenizer = Tokenizer::from_gguf(gguf).map_err(|e| format!("{e:?}"))?;
    let mut engine = CoreEngine::new(
        model,
        tokenizer,
        &backends,
        0,
        pool,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: spec.ctx,
            max_bytes: u64::MAX,
        },
        SamplerConfig::GREEDY,
        None,
        spec.gen_tokens,
        ExampleClock,
    )
    .map_err(|e| format!("engine: {}", e.message()))?;
    let mut out = Vec::new();
    for rep in 0..(warmup + reps) {
        engine.reset();
        let t0 = Instant::now();
        engine
            .start(prompt, ExampleClock.now_ns())
            .map_err(|e| format!("start: {}", e.message()))?;
        loop {
            match engine.step(ExampleClock.now_ns()) {
                EngineStep::Done => break,
                EngineStep::Error(e) => return Err(format!("step: {}", e.message())),
                _ => {}
            }
        }
        let wall_ns = t0.elapsed().as_nanos() as u64;
        let stats = engine.stats();
        if rep < warmup {
            continue;
        }
        let generated = stats.generated_tokens.max(1);
        out.push(RepResult {
            wall_ns,
            generated_tokens: stats.generated_tokens,
            wall_tok_s: stats.generated_tokens as f64 / (wall_ns as f64 / 1e9),
            engine_prefill_tok_s: stats.prefill_tok_s,
            engine_decode_tok_s: stats.decode_tok_s,
            render_ns_total: 0,
            render_ns_per_token: 0,
            presents_total: 0,
            renders: 0,
            max_dirty_rect_area: 0,
            min_dirty_rect_area: 0,
            ui_presents_per_token: 0.0,
            render_alloc_calls_total: 0,
            render_alloc_bytes_total: 0,
            tick_alloc_calls_total: 0,
            tick_alloc_bytes_total: 0,
        });
        let _ = generated;
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn run_ui_reps(
    gguf: &Gguf<'_>,
    model: &'static Model<'static>,
    backend: &'static dyn Backend,
    pool: &'static dyn WorkerPool,
    spec: &Spec,
    prompt: &str,
    reps: usize,
    warmup: usize,
    measure_memory: bool,
) -> Result<(Vec<RepResult>, MemorySample), String> {
    let backends = [backend];
    let tokenizer = Tokenizer::from_gguf(gguf).map_err(|e| format!("{e:?}"))?;
    let engine = CoreEngine::new(
        model,
        tokenizer,
        &backends,
        0,
        pool,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: spec.ctx,
            max_bytes: u64::MAX,
        },
        SamplerConfig::GREEDY,
        None,
        spec.gen_tokens,
        ExampleClock,
    )
    .map_err(|e| format!("engine: {}", e.message()))?;
    let mut info = platform_info();
    info.cpu_count = pool.workers();
    let mut cfg = AppConfig::new(
        info,
        Box::new(engine),
        Box::new(tui::bench::RealBenchRunner::new(
            info,
            Box::leak(Box::new(ExampleClock)),
            pool,
        )),
    );
    cfg.backend_name = String::from(backend.name());
    cfg.engine_version = String::from("responsiveness-harness");
    cfg.model_name = String::from(spec.model_label);
    cfg.model_quant = Some(String::from("Q4_0"));
    cfg.models = vec![String::from(spec.model_label)];
    cfg.worker_pool = Some(pool);
    let before_ui = ALLOC.live_bytes();
    let mut fb = MemFb::new();
    let after_fb = ALLOC.live_bytes();
    let mut app = App::new(cfg);
    let after_app_new = ALLOC.live_bytes();
    app.tick(ExampleClock.now_ns());
    app.navigate(Screen::Chat);
    app.render(&mut fb);
    let after_first_render = ALLOC.live_bytes();
    let memory = MemorySample {
        ui_total_alloc_delta_bytes: after_first_render.saturating_sub(before_ui),
        framebuffer_bytes: after_fb.saturating_sub(before_ui),
        app_alloc_after_new_bytes: after_app_new.saturating_sub(after_fb),
        app_alloc_after_render_bytes: after_first_render.saturating_sub(after_fb),
        measured: measure_memory,
    };
    // Pre-reserve after the memory sample so the harness's own present()
    // records never count as TUI render allocations during measured reps and
    // the framebuffer/App memory delta stays comparable across runs.
    fb.dirty_rects.reserve(16384);

    let mut out = Vec::new();
    for rep in 0..(warmup + reps) {
        if rep > 0 {
            // /new resets engine conversation/KV without recreating the App.
            for ch in "/new".chars() {
                app.on_action(UiAction::Insert(ch));
            }
            app.on_action(UiAction::Submit);
            app.tick(ExampleClock.now_ns());
            app.render(&mut fb);
        }
        for ch in prompt.chars() {
            app.on_action(UiAction::Insert(ch));
        }
        fb.presents = 0;
        fb.dirty_rects.clear();
        let t0 = Instant::now();
        app.on_action(UiAction::Submit);
        let mut render_ns_total = 0u64;
        let mut renders = 0usize;
        let mut max_area = 0u64;
        let mut min_area = u64::MAX;
        let mut render_alloc_calls_total = 0u64;
        let mut render_alloc_bytes_total = 0u64;
        let mut tick_alloc_calls_total = 0u64;
        let mut tick_alloc_bytes_total = 0u64;
        let mut guard = 0u64;
        while app.is_generating() && guard < 1_000_000 {
            guard += 1;
            let now = ExampleClock.now_ns();
            let tick_before = alloc_now();
            app.tick(now);
            let tick_after = alloc_now();
            tick_alloc_calls_total =
                tick_alloc_calls_total.saturating_add(tick_after.calls - tick_before.calls);
            tick_alloc_bytes_total =
                tick_alloc_bytes_total.saturating_add(tick_after.bytes - tick_before.bytes);
            let r0 = Instant::now();
            app.render(&mut fb);
            render_ns_total = render_ns_total.saturating_add(r0.elapsed().as_nanos() as u64);
            let render_after = alloc_now();
            render_alloc_calls_total =
                render_alloc_calls_total.saturating_add(render_after.calls - tick_after.calls);
            render_alloc_bytes_total =
                render_alloc_bytes_total.saturating_add(render_after.bytes - tick_after.bytes);
            renders += 1;
            if app.stats().generated_tokens > 0 {
                // Final dirty rects from the last render call.
                if let Some(rect) = fb.dirty_rects.last() {
                    let area = rect.w as u64 * rect.h as u64;
                    max_area = max_area.max(area);
                    min_area = min_area.min(area);
                }
            }
        }
        let wall_ns = t0.elapsed().as_nanos() as u64;
        // Flush any final render after idle transition.
        if renders == 0 {
            app.render(&mut fb);
        }
        let stats = app.stats();
        if rep < warmup {
            continue;
        }
        let generated = stats.generated_tokens.max(1) as u64;
        out.push(RepResult {
            wall_ns,
            generated_tokens: stats.generated_tokens,
            wall_tok_s: stats.generated_tokens as f64 / (wall_ns as f64 / 1e9),
            engine_prefill_tok_s: stats.prefill_tok_s,
            engine_decode_tok_s: stats.decode_tok_s,
            render_ns_total,
            render_ns_per_token: render_ns_total / generated,
            presents_total: fb.presents,
            renders,
            max_dirty_rect_area: max_area,
            min_dirty_rect_area: if min_area == u64::MAX { 0 } else { min_area },
            ui_presents_per_token: fb.presents as f64 / generated as f64,
            render_alloc_calls_total,
            render_alloc_bytes_total,
            tick_alloc_calls_total,
            tick_alloc_bytes_total,
        });
    }
    Ok((out, memory))
}

#[derive(Clone, Copy)]
struct AllocCounts {
    calls: u64,
    bytes: u64,
}

fn alloc_now() -> AllocCounts {
    AllocCounts {
        calls: ALLOC.alloc_calls(),
        bytes: ALLOC.allocated_bytes(),
    }
}

struct FixtureEngine {
    active: bool,
    steps: usize,
    token: &'static str,
    stats: EngineStats,
}

impl FixtureEngine {
    fn new(token: &'static str) -> Self {
        Self {
            active: false,
            steps: 0,
            token,
            stats: EngineStats {
                context_limit: 512,
                engine_memory_bytes: Some(3 * 1024 * 1024),
                ..EngineStats::default()
            },
        }
    }
}

impl Engine for FixtureEngine {
    fn start(&mut self, _prompt: &str, _now_ns: u64) -> Result<(), EngineError> {
        self.active = true;
        self.steps = 0;
        Ok(())
    }
    fn step(&mut self, _now_ns: u64) -> EngineStep {
        if !self.active {
            return EngineStep::Idle;
        }
        self.steps += 1;
        self.stats.generated_tokens = self.steps;
        self.stats.context_used = self.steps;
        EngineStep::Token(String::from(self.token))
    }
    fn cancel(&mut self) {
        self.active = false;
    }
    fn reset(&mut self) {}
    fn stats(&self) -> EngineStats {
        self.stats
    }
}

struct NoBench;

impl BenchRunner for NoBench {
    fn start(&mut self, _request: &BenchRequest) -> Result<(), String> {
        Err(String::from("N/A"))
    }
    fn step(&mut self, _now_ns: u64) -> BenchStatus {
        BenchStatus::Idle
    }
    fn cancel(&mut self) {}
}

const PROBE_TOKEN: &str = " the";
const PROBE_STEPS: usize = 200;

/// Deterministic allocation probe: synthetic one-token-per-tick App (no model
/// inference). Separates the fixture engine's token String allocation from the
/// TUI token-append tick and the subsequent frame render.
struct AllocProbe {
    steps: usize,
    engine_calls_per_token: f64,
    engine_bytes_per_token: f64,
    token_append_calls_per_token: f64,
    token_append_bytes_per_token: f64,
    render_calls_per_frame: f64,
    render_bytes_per_frame: f64,
}

fn measure_allocation_probe() -> AllocProbe {
    // Baseline: FixtureEngine::step allocates one String for the token piece.
    let mut engine = FixtureEngine::new(PROBE_TOKEN);
    let _ = engine.start("probe", 0);
    let e0 = alloc_now();
    for _ in 0..PROBE_STEPS {
        black_box(engine.step(0));
    }
    let e1 = alloc_now();
    let engine_calls = e1.calls - e0.calls;
    let engine_bytes = e1.bytes - e0.bytes;

    let mut info = platform_info();
    info.cpu_count = 1;
    let mut cfg = AppConfig::new(
        info,
        Box::new(FixtureEngine::new(PROBE_TOKEN)),
        Box::new(NoBench),
    );
    cfg.backend_name = String::from("fixture");
    cfg.engine_version = String::from("allocation-probe");
    cfg.model_name = String::from("synthetic-one-token");
    let mut app = App::new(cfg);
    let mut fb = MemFb::new();
    app.tick(1_000_000_000);
    app.navigate(Screen::Chat);
    app.render(&mut fb);
    app.on_action(UiAction::Insert('x'));
    app.on_action(UiAction::Submit);

    let mut tick_calls = 0u64;
    let mut tick_bytes = 0u64;
    let mut render_calls = 0u64;
    let mut render_bytes = 0u64;
    let mut now = 1_000_000_000u64;
    for _ in 0..PROBE_STEPS {
        now += 100_000;
        let a0 = alloc_now();
        app.tick(now);
        let a1 = alloc_now();
        app.render(&mut fb);
        let a2 = alloc_now();
        tick_calls += a1.calls - a0.calls;
        tick_bytes += a1.bytes - a0.bytes;
        render_calls += a2.calls - a1.calls;
        render_bytes += a2.bytes - a1.bytes;
    }
    let steps = PROBE_STEPS as f64;
    AllocProbe {
        steps: PROBE_STEPS,
        engine_calls_per_token: engine_calls as f64 / steps,
        engine_bytes_per_token: engine_bytes as f64 / steps,
        token_append_calls_per_token: (tick_calls.saturating_sub(engine_calls)) as f64 / steps,
        token_append_bytes_per_token: (tick_bytes.saturating_sub(engine_bytes)) as f64 / steps,
        render_calls_per_frame: render_calls as f64 / steps,
        render_bytes_per_frame: render_bytes as f64 / steps,
    }
}

struct MemorySample {
    ui_total_alloc_delta_bytes: u64,
    framebuffer_bytes: u64,
    app_alloc_after_new_bytes: u64,
    app_alloc_after_render_bytes: u64,
    measured: bool,
}

fn json_opt(v: Option<f32>) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{x:.3}"),
        _ => String::from("null"),
    }
}

fn write_results(
    path: &PathBuf,
    results: &[(SpecResult, MemorySample)],
    reps: usize,
    probe: &AllocProbe,
) -> std::io::Result<()> {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str("  \"schema\": \"phase14-ui-responsiveness-v1\",\n");
    s.push_str("  \"evidence\": \"HostDevelopment\",\n");
    s.push_str("  \"device\": \"hosted-macos\",\n");
    s.push_str("  \"backend\": \"aarch64\",\n");
    s.push_str("  \"sampler\": \"greedy\",\n");
    s.push_str("  \"framebuffer\": {\"width\": 1080, \"height\": 2400, \"format\": \"Xrgb8888\", \"keyboard_visible\": true},\n");
    s.push_str(&format!(
        "  \"warmup_reps\": 1,\n  \"measured_reps\": {reps},\n"
    ));
    s.push_str("  \"note\": \"HostDevelopment only, not a physical-device claim; baseline configs p32/g64/c128 and p64/g64/c512.\",\n");
    s.push_str("  \"configs\": [\n");
    for (ci, (res, mem)) in results.iter().enumerate() {
        let spec = &res.spec;
        s.push_str("    {\n");
        s.push_str(&format!("      \"model\": \"{}\",\n", spec.model_label));
        s.push_str(&format!("      \"context_len\": {},\n", spec.ctx));
        s.push_str(&format!(
            "      \"prompt_tokens_requested\": {},\n",
            spec.prompt_tokens
        ));
        s.push_str(&format!(
            "      \"output_tokens_requested\": {},\n",
            spec.gen_tokens
        ));
        s.push_str(&format!("      \"workers\": {},\n", spec.workers));
        s.push_str(&format!("      \"prompt_chars\": {},\n", res.prompt_chars));
        s.push_str(&format!(
            "      \"generated_tokens\": {},\n",
            res.generated_tokens
        ));
        s.push_str("      \"memory\": {");
        s.push_str(&format!("\"measured\": {}", mem.measured));
        s.push_str(&format!(
            ", \"ui_total_alloc_delta_bytes\": {}",
            mem.ui_total_alloc_delta_bytes
        ));
        s.push_str(&format!(
            ", \"framebuffer_bytes\": {}",
            mem.framebuffer_bytes
        ));
        s.push_str(&format!(
            ", \"app_alloc_after_new_bytes\": {}",
            mem.app_alloc_after_new_bytes
        ));
        s.push_str(&format!(
            ", \"app_alloc_after_render_bytes\": {}}}",
            mem.app_alloc_after_render_bytes
        ));
        s.push_str(",\n");
        let modes = [("headless", &res.headless), ("ui", &res.ui)];
        s.push_str("      \"modes\": {\n");
        for (mi, (name, reps_list)) in modes.iter().enumerate() {
            let tok_s: Vec<f64> = reps_list.iter().map(|r| r.wall_tok_s).collect();
            let wall_ns: Vec<u64> = reps_list.iter().map(|r| r.wall_ns).collect();
            let render_per_tok: Vec<u64> =
                reps_list.iter().map(|r| r.render_ns_per_token).collect();
            s.push_str(&format!("        \"{}\": {{\n", name));
            s.push_str(&format!(
                "          \"wall_tok_s_median\": {:.3},\n",
                median_f64(tok_s.clone())
            ));
            s.push_str(&format!(
                "          \"wall_ns_median\": {},\n",
                median_u64(wall_ns)
            ));
            if *name == "ui" {
                s.push_str(&format!(
                    "          \"render_ns_per_token_median\": {},\n",
                    median_u64(render_per_tok)
                ));
                let presents: Vec<f64> =
                    reps_list.iter().map(|r| r.ui_presents_per_token).collect();
                s.push_str(&format!(
                    "          \"presents_per_token_median\": {:.3},\n",
                    median_f64(presents)
                ));
                let render_pct: Vec<f64> = reps_list
                    .iter()
                    .map(|r| {
                        if r.wall_ns > 0 {
                            100.0 * r.render_ns_total as f64 / r.wall_ns as f64
                        } else {
                            0.0
                        }
                    })
                    .collect();
                s.push_str(&format!(
                    "          \"render_percent_of_turn_median\": {:.3},\n",
                    median_f64(render_pct)
                ));
                let render_alloc_per_frame: Vec<f64> = reps_list
                    .iter()
                    .map(|r| r.render_alloc_calls_total as f64 / r.renders.max(1) as f64)
                    .collect();
                s.push_str(&format!(
                    "          \"render_alloc_calls_per_frame_median\": {:.3},\n",
                    median_f64(render_alloc_per_frame)
                ));
                let render_alloc_bytes_per_frame: Vec<f64> = reps_list
                    .iter()
                    .map(|r| r.render_alloc_bytes_total as f64 / r.renders.max(1) as f64)
                    .collect();
                s.push_str(&format!(
                    "          \"render_alloc_bytes_per_frame_median\": {:.3},\n",
                    median_f64(render_alloc_bytes_per_frame)
                ));
                let render_alloc_per_token: Vec<f64> = reps_list
                    .iter()
                    .map(|r| r.render_alloc_calls_total as f64 / r.generated_tokens.max(1) as f64)
                    .collect();
                s.push_str(&format!(
                    "          \"render_alloc_calls_per_token_median\": {:.3},\n",
                    median_f64(render_alloc_per_token)
                ));
                let render_alloc_bytes_per_token: Vec<f64> = reps_list
                    .iter()
                    .map(|r| r.render_alloc_bytes_total as f64 / r.generated_tokens.max(1) as f64)
                    .collect();
                s.push_str(&format!(
                    "          \"render_alloc_bytes_per_token_median\": {:.3},\n",
                    median_f64(render_alloc_bytes_per_token)
                ));
                let tick_alloc_per_token: Vec<f64> = reps_list
                    .iter()
                    .map(|r| r.tick_alloc_calls_total as f64 / r.generated_tokens.max(1) as f64)
                    .collect();
                s.push_str(&format!(
                    "          \"tick_alloc_calls_per_token_median\": {:.3},\n",
                    median_f64(tick_alloc_per_token)
                ));
                let tick_alloc_bytes_per_token: Vec<f64> = reps_list
                    .iter()
                    .map(|r| r.tick_alloc_bytes_total as f64 / r.generated_tokens.max(1) as f64)
                    .collect();
                s.push_str(&format!(
                    "          \"tick_alloc_bytes_per_token_median\": {:.3},\n",
                    median_f64(tick_alloc_bytes_per_token)
                ));
            }
            s.push_str("          \"reps\": [\n");
            for (ri, r) in reps_list.iter().enumerate() {
                s.push_str(&format!(
                    "            {{\"wall_ns\": {}, \"generated_tokens\": {}, \"wall_tok_s\": {:.3}, \"engine_prefill_tok_s\": {}, \"engine_decode_tok_s\": {}, \"render_ns_total\": {}, \"render_ns_per_token\": {}, \"presents_total\": {}, \"renders\": {}, \"max_dirty_rect_area\": {}, \"min_dirty_rect_area\": {}, \"render_alloc_calls_total\": {}, \"render_alloc_bytes_total\": {}, \"tick_alloc_calls_total\": {}, \"tick_alloc_bytes_total\": {}}}{}\n",
                    r.wall_ns,
                    r.generated_tokens,
                    r.wall_tok_s,
                    json_opt(r.engine_prefill_tok_s),
                    json_opt(r.engine_decode_tok_s),
                    r.render_ns_total,
                    r.render_ns_per_token,
                    r.presents_total,
                    r.renders,
                    r.max_dirty_rect_area,
                    r.min_dirty_rect_area,
                    r.render_alloc_calls_total,
                    r.render_alloc_bytes_total,
                    r.tick_alloc_calls_total,
                    r.tick_alloc_bytes_total,
                    if ri + 1 == reps_list.len() { "" } else { "," }
                ));
            }
            s.push_str("          ]\n");
            s.push_str(&format!(
                "        }}{}\n",
                if mi + 1 == modes.len() { "" } else { "," }
            ));
        }
        s.push_str("      }\n");
        s.push_str(&format!(
            "    }}{}\n",
            if ci + 1 == results.len() { "" } else { "," }
        ));
    }
    s.push_str("  ],\n");
    s.push_str("  \"tui_allocation_probe\": {\n");
    s.push_str("    \"fixture\": \"synthetic one-token-per-tick App, not a model run\",\n");
    s.push_str(&format!("    \"steps\": {},\n", probe.steps));
    s.push_str(&format!(
        "    \"fixture_engine_token_string_calls_per_token\": {:.3},\n",
        probe.engine_calls_per_token
    ));
    s.push_str(&format!(
        "    \"fixture_engine_token_string_bytes_per_token\": {:.3},\n",
        probe.engine_bytes_per_token
    ));
    s.push_str(&format!(
        "    \"token_append_calls_per_token\": {:.3},\n",
        probe.token_append_calls_per_token
    ));
    s.push_str(&format!(
        "    \"token_append_bytes_per_token\": {:.3},\n",
        probe.token_append_bytes_per_token
    ));
    s.push_str(&format!(
        "    \"render_calls_per_frame\": {:.3},\n",
        probe.render_calls_per_frame
    ));
    s.push_str(&format!(
        "    \"render_bytes_per_frame\": {:.3}\n",
        probe.render_bytes_per_frame
    ));
    s.push_str("  }\n}\n");
    std::fs::write(path, s)
}

struct SpecResult {
    spec: Spec,
    headless: Vec<RepResult>,
    ui: Vec<RepResult>,
    prompt_chars: usize,
    generated_tokens: usize,
}

fn main() -> Result<(), String> {
    let mut out = PathBuf::from("benchmarks/results/phase14-ui/host-ui-responsiveness.json");
    let mut reps = 5usize;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => {
                out = PathBuf::from(args.next().ok_or("missing --out value")?);
            }
            "--reps" => {
                reps = args
                    .next()
                    .ok_or("missing --reps value")?
                    .parse()
                    .map_err(|_| "--reps must be a number")?;
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let specs = [
        Spec {
            model_label: "stories15M-q4_0",
            model_path: "models/stories15M-q4_0.gguf",
            ctx: 128,
            prompt_tokens: 32,
            gen_tokens: 64,
            workers: 1,
        },
        Spec {
            model_label: "stories15M-q4_0",
            model_path: "models/stories15M-q4_0.gguf",
            ctx: 128,
            prompt_tokens: 32,
            gen_tokens: 64,
            workers: 4,
        },
        Spec {
            model_label: "smollm2-135m-q4_0",
            model_path: "models/smollm2-135m-q4_0.gguf",
            ctx: 512,
            prompt_tokens: 64,
            gen_tokens: 64,
            workers: 1,
        },
        Spec {
            model_label: "smollm2-135m-q4_0",
            model_path: "models/smollm2-135m-q4_0.gguf",
            ctx: 512,
            prompt_tokens: 64,
            gen_tokens: 64,
            workers: 4,
        },
    ];
    let mut loaded: Vec<(
        &'static str,
        &'static Gguf<'static>,
        &'static Model<'static>,
        &'static dyn Backend,
    )> = Vec::new();
    for spec in &specs {
        if !loaded.iter().any(|(p, _, _, _)| *p == spec.model_path) {
            let (gguf, model, backend) = load_model(spec.model_path)?;
            loaded.push((spec.model_path, gguf, model, backend));
        }
    }
    let mut results = Vec::new();
    for spec in &specs {
        let (path, gguf, model, backend) = *loaded
            .iter()
            .find(|(p, _, _, _)| *p == spec.model_path)
            .ok_or("model not loaded")?;
        let _ = path;
        let prompt = build_prompt_text(gguf, spec.prompt_tokens)?;
        let pool: &'static dyn WorkerPool = Box::leak(Box::new(ThreadPool::new(spec.workers)));
        let headless = run_headless_reps(gguf, model, backend, pool, spec, &prompt, reps, 1)?;
        let (ui, memory) = run_ui_reps(gguf, model, backend, pool, spec, &prompt, reps, 1, true)?;
        let generated = headless.first().map(|r| r.generated_tokens).unwrap_or(0);
        let h_med = median_f64(headless.iter().map(|r| r.wall_tok_s).collect());
        let u_med = median_f64(ui.iter().map(|r| r.wall_tok_s).collect());
        let rpt = median_u64(ui.iter().map(|r| r.render_ns_per_token).collect());
        println!(
            "{} ctx={} w{} prompt_chars={} generated={}: headless {:.2} tok/s, UI {:.2} tok/s, render {} ns/tok, UI alloc delta {} bytes",
            spec.model_label,
            spec.ctx,
            spec.workers,
            prompt.chars().count(),
            generated,
            h_med,
            u_med,
            rpt,
            memory.ui_total_alloc_delta_bytes
        );
        results.push((
            SpecResult {
                spec: Spec { ..*spec },
                headless,
                ui,
                prompt_chars: prompt.chars().count(),
                generated_tokens: generated,
            },
            memory,
        ));
    }
    let probe = measure_allocation_probe();
    println!(
        "allocation probe ({} tokens, fixture): token append {:.3} calls / {:.3} bytes per token, render {:.3} calls / {:.3} bytes per frame (fixture engine String {:.3} calls / {:.3} bytes per token excluded from append)",
        probe.steps,
        probe.token_append_calls_per_token,
        probe.token_append_bytes_per_token,
        probe.render_calls_per_frame,
        probe.render_bytes_per_frame,
        probe.engine_calls_per_token,
        probe.engine_bytes_per_token
    );
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir: {e}"))?;
    }
    write_results(&out, &results, reps, &probe).map_err(|e| format!("write: {e}"))?;
    println!("wrote {}", out.display());
    Ok(())
}
