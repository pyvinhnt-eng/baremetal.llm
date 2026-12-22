//! Host performance measurement for the Phase 14 renderer.
//!
//! Measures, separately, at 1080x2400 and 1024x768 in `--release`:
//! * full-screen redraw;
//! * partial redraw of one dirty row (status bar clock change);
//! * partial redraw of one streamed token append (non-scrolling);
//! * token append while the conversation is scroll-full (grid scrolls);
//! * sparkline/graph update (synthetic renderer fixture, not telemetry);
//! * prompt-edit invalidation (insert/backspace one prompt character).
//!
//! Prints median and p95 (nearest-rank) per workload. Writes no files.
//! Host-only (`HostDevelopment`) numbers; physical display timings remain
//! unverified.

use std::hint::black_box;
use std::time::Instant;

use platform_api::{
    BootEnvironment, CpuFeatures, Framebuffer, FramebufferInfo, PixelFormat, PlatformInfo, Rect,
};
use telemetry::Ring;
use tui::app::{App, AppConfig, Screen};
use tui::engine::{
    BenchRequest, BenchRunner, BenchStatus, Engine, EngineError, EngineStats, EngineStep,
};
use tui::input::UiAction;
use tui::render::{BitmapFont, Canvas, Theme, ThemeId};
use tui::widgets::{sparkline, SparklineMode, SparklineOptions};

const ITERS: usize = 200;

struct MemFb {
    info: FramebufferInfo,
    buf: Vec<u8>,
    dirty_rects: Vec<Rect>,
    presents: usize,
}

impl MemFb {
    fn new(width: u32, height: u32) -> Self {
        let info = FramebufferInfo {
            width,
            height,
            stride_bytes: width * 4,
            format: PixelFormat::Xrgb8888,
        };
        Self {
            buf: vec![0u8; (width * height * 4) as usize],
            info,
            dirty_rects: Vec::new(),
            presents: 0,
        }
    }

    fn clear_dirty(&mut self) {
        self.dirty_rects.clear();
        self.presents = 0;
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
        self.dirty_rects.push(dirty);
        self.presents += 1;
    }
}

struct PerfEngine {
    active: bool,
    steps: usize,
    token: &'static str,
    stats: EngineStats,
}

impl Engine for PerfEngine {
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
        self.stats.decode_tok_s = Some(10.0);
        // Synthetic streaming fixture (not a model measurement).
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

fn platform() -> PlatformInfo {
    PlatformInfo {
        device: "qemu-virt",
        boot_env: BootEnvironment::QemuVirt,
        cpu_features: CpuFeatures::default(),
        cpu_count: 4,
        ram_total_bytes: Some(1024 * 1024 * 1024),
    }
}

const FILL_TOKEN: &str =
    "The quick brown fox jumps over the lazy dog while the engine streams tokens. ";
const SHORT_TOKEN: &str = "t ";

fn new_app(token: &'static str) -> App {
    let mut cfg = AppConfig::new(
        platform(),
        Box::new(PerfEngine {
            active: false,
            steps: 0,
            token,
            stats: EngineStats {
                context_limit: 512,
                engine_memory_bytes: Some(3 * 1024 * 1024),
                ..EngineStats::default()
            },
        }),
        Box::new(NoBench),
    );
    cfg.backend_name = String::from("scalar");
    cfg.engine_version = String::from("0.1.0");
    cfg.model_name = String::from("perf-model.gguf");
    App::new(cfg)
}

fn median_us(mut samples: Vec<u64>) -> u64 {
    samples.sort_unstable();
    samples[samples.len() / 2] / 1000
}

fn p95_us(mut samples: Vec<u64>) -> u64 {
    samples.sort_unstable();
    let rank = (samples.len() * 95).div_ceil(100).max(1);
    samples[rank.min(samples.len()) - 1] / 1000
}

fn fill_chat(app: &mut App, fb: &mut MemFb) {
    app.navigate(Screen::Chat);
    app.render(fb);
    for ch in "render performance test".chars() {
        app.on_action(UiAction::Insert(ch));
    }
    app.on_action(UiAction::Submit);
    // Synthetic streaming fixture: fill many wrapped conversation rows.
    for i in 0..160u64 {
        app.tick(10_000_000_000 + i * 1_000);
    }
    app.render(fb);
    fb.presents = 0;
}

fn bench_resolution(width: u32, height: u32) {
    let mut fb = MemFb::new(width, height);
    let mut app = new_app(FILL_TOKEN);
    fill_chat(&mut app, &mut fb);

    // 1. Full-screen redraw.
    let mut full = Vec::with_capacity(ITERS);
    for _ in 0..ITERS {
        fb.clear_dirty();
        app.invalidate_all();
        let start = Instant::now();
        app.render(&mut fb);
        full.push(start.elapsed().as_nanos() as u64);
    }
    let full_dirty = fb.dirty_rects.clone();

    // 2. Partial redraw: one dirty row (status bar clock tick only).
    let mut partial_row_app = new_app(SHORT_TOKEN);
    partial_row_app.navigate(Screen::Chat);
    let mut partial_fb = MemFb::new(width, height);
    partial_row_app.render(&mut partial_fb);
    partial_fb.presents = 0;
    let mut one_row = Vec::with_capacity(ITERS);
    for i in 0..ITERS {
        partial_fb.clear_dirty();
        partial_row_app.tick(1_000_000_000 + i as u64 * 1_000_000_000);
        let start = Instant::now();
        partial_row_app.render(&mut partial_fb);
        one_row.push(start.elapsed().as_nanos() as u64);
    }
    let one_row_dirty = partial_fb.dirty_rects.clone();

    // 3. Partial redraw: one streamed token append (fresh short conversation
    // so the viewport does not scroll during the measurement).
    let mut token_app = new_app(SHORT_TOKEN);
    let mut token_fb = MemFb::new(width, height);
    token_app.navigate(Screen::Chat);
    token_fb.presents = 0;
    token_app.render(&mut token_fb);
    token_app.on_action(UiAction::Insert('x'));
    token_app.on_action(UiAction::Submit);
    let mut token = Vec::with_capacity(ITERS);
    let mut now = 20_000_000_000u64;
    for _ in 0..ITERS {
        token_fb.clear_dirty();
        now += 1_000;
        token_app.tick(now);
        let start = Instant::now();
        token_app.render(&mut token_fb);
        token.push(start.elapsed().as_nanos() as u64);
    }
    let token_dirty = token_fb.dirty_rects.clone();
    // 3b. Token append while the conversation is scroll-full (the grid scrolls,
    // so every viewport row changes and is repainted).
    let mut scrolled = Vec::with_capacity(ITERS);
    let mut now = 30_000_000_000u64;
    for _ in 0..ITERS {
        fb.clear_dirty();
        now += 1_000;
        app.tick(now);
        let start = Instant::now();
        app.render(&mut fb);
        scrolled.push(start.elapsed().as_nanos() as u64);
    }
    let scrolled_dirty = fb.dirty_rects.clone();

    // 4. Sparkline/graph update: synthetic renderer fixture (not telemetry)
    // drawn into a fixed graph rectangle on a 1080x2400-sized buffer.
    let theme = Theme::get(ThemeId::PhosphorGreen);
    let graph_rect = Rect {
        x: 24,
        y: 320,
        w: 432.min(width.saturating_sub(48)).max(1),
        h: 128.min(height.saturating_sub(340)).max(1),
    };
    let mut ring: Ring<u32, 120> = Ring::default();
    for i in 0..120u32 {
        // Deterministic synthetic waveform for renderer timing only.
        ring.push(1000 + ((i * 37) % 700) + (i % 5) * 150);
    }
    let mut graph = Vec::with_capacity(ITERS);
    for _ in 0..ITERS {
        let info = fb.info;
        let pixels = fb.buf.as_mut_slice();
        let start = Instant::now();
        let mut canvas = Canvas::new(pixels, info);
        canvas.set_clip(graph_rect);
        black_box(sparkline(
            &mut canvas,
            graph_rect,
            &ring,
            BitmapFont::Spleen16x32,
            &theme,
            SparklineOptions {
                mode: SparklineMode::Area,
                include_zero: false,
            },
        ));
        graph.push(start.elapsed().as_nanos() as u64);
    }

    // 5. Prompt-edit invalidation (insert/backspace one prompt char).
    let mut prompt = Vec::with_capacity(ITERS);
    for i in 0..ITERS {
        fb.clear_dirty();
        if i % 2 == 0 {
            app.on_action(UiAction::Insert('x'));
        } else {
            app.on_action(UiAction::Backspace);
        }
        let start = Instant::now();
        app.render(&mut fb);
        prompt.push(start.elapsed().as_nanos() as u64);
    }
    let prompt_dirty = fb.dirty_rects.clone();

    println!("framebuffer: {}x{} Xrgb8888", width, height);
    println!("{:<28} {:>12} {:>12}", "workload (us)", "median", "p95");
    println!(
        "{:<28} {:>12} {:>12}",
        "full redraw",
        median_us(full.clone()),
        p95_us(full)
    );
    println!(
        "{:<28} {:>12} {:>12}",
        "partial: one dirty row",
        median_us(one_row.clone()),
        p95_us(one_row)
    );
    println!(
        "{:<28} {:>12} {:>12}",
        "partial: one token append",
        median_us(token.clone()),
        p95_us(token)
    );
    println!(
        "{:<28} {:>12} {:>12}",
        "token append (scroll-full)",
        median_us(scrolled.clone()),
        p95_us(scrolled)
    );
    println!(
        "{:<28} {:>12} {:>12}",
        "sparkline/graph update",
        median_us(graph.clone()),
        p95_us(graph)
    );
    println!(
        "{:<28} {:>12} {:>12}",
        "prompt-edit invalidation",
        median_us(prompt.clone()),
        p95_us(prompt)
    );
    println!("dirty rects full ({}): {:?}", full_dirty.len(), full_dirty);
    println!(
        "dirty rects one-row ({}): {:?}",
        one_row_dirty.len(),
        one_row_dirty
    );
    println!(
        "dirty rects token-append ({}): {:?}",
        token_dirty.len(),
        token_dirty
    );
    println!(
        "dirty rects scrolled-token ({}): {:?}",
        scrolled_dirty.len(),
        scrolled_dirty
    );
    println!(
        "dirty rects prompt-edit ({}): {:?}",
        prompt_dirty.len(),
        prompt_dirty
    );
    println!(
        "graph fixture: {:?} {}x{} synthetic renderer input (not telemetry)",
        graph_rect, graph_rect.w, graph_rect.h
    );
    println!();
}

fn main() {
    for (w, h) in [(1080u32, 2400u32), (1024, 768)] {
        bench_resolution(w, h);
    }
}
