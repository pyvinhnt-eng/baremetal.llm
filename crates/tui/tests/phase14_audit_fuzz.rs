//! Agent H Phase 14 audit repro tests (read-only production code):
//! * malformed-UTF-8 / random-rect renderer fuzz (no panic, no writes outside
//!   the screen/padding);
//! * layout containment at extreme sizes (including 1x1, 16x16, 4096x4096);
//! * out-of-range touch coordinates;
//! * incremental dirty-rect render vs. full-redraw pixel oracle to catch
//!   stale regions that were never presented.

use platform_api::{
    BootEnvironment, CpuFeatures, Framebuffer, FramebufferInfo, PixelFormat, PlatformInfo, Rect,
};
use tui::app::{App, AppConfig, Screen, Settings};
use tui::engine::{
    BenchRequest, BenchRunner, BenchStatus, Engine, EngineConfig, EngineError, EngineStats,
    EngineStep, ReconfigError, ReconfigOutcome,
};
use tui::input::{Gesture, UiAction};
use tui::layout::{compute_layout, LayoutRequest};
use tui::render::{BitmapFont, Canvas, TextGrid, Theme, ThemeId, Utf8Decoder};

struct MemFb {
    info: FramebufferInfo,
    buf: Vec<u8>,
    presents: usize,
}

impl MemFb {
    fn new(width: u32, height: u32, format: PixelFormat) -> Self {
        let bpp = format.bytes_per_pixel() as u32;
        let stride = width * bpp;
        let len = (stride as usize) * (height as usize);
        Self {
            info: FramebufferInfo {
                width,
                height,
                stride_bytes: stride,
                format,
            },
            buf: vec![0u8; len],
            presents: 0,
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
    fn present(&mut self, _dirty: Rect) {
        self.presents += 1;
    }
}

struct FakeEngine {
    active: bool,
    steps: usize,
    done_after: usize,
    stats: EngineStats,
    config: EngineConfig,
    backends: Vec<&'static str>,
    counter: usize,
}

impl FakeEngine {
    fn new(done_after: usize) -> Self {
        Self {
            active: false,
            steps: 0,
            done_after,
            stats: EngineStats {
                context_limit: 512,
                ..EngineStats::default()
            },
            config: EngineConfig {
                context_len: 512,
                max_new_tokens: 64,
                workers: 2,
                backend: 0,
                sampler: Settings::default_for(&platform()).sampler_config(),
            },
            backends: vec!["scalar"],
            counter: 0,
        }
    }
}

impl Engine for FakeEngine {
    fn start(&mut self, _prompt: &str, _now_ns: u64) -> Result<(), EngineError> {
        if self.active {
            return Err(EngineError::Busy);
        }
        self.active = true;
        self.steps = 0;
        self.stats.generated_tokens = 0;
        self.stats.prefill_tok_s = Some(123.0);
        self.stats.decode_tok_s = Some(45.0);
        self.stats.ttft_ms = Some(1.25);
        Ok(())
    }
    fn step(&mut self, _now_ns: u64) -> EngineStep {
        if !self.active {
            return EngineStep::Idle;
        }
        self.steps += 1;
        if self.steps > self.done_after {
            self.active = false;
            return EngineStep::Done;
        }
        self.counter += 1;
        self.stats.generated_tokens = self.steps;
        self.stats.context_used += 2;
        self.stats.decode_tok_s = Some(45.0 + self.steps as f32);
        EngineStep::Token(if self.steps.is_multiple_of(7) {
            String::from("long-token-wrap ")
        } else {
            String::from("tok ")
        })
    }
    fn cancel(&mut self) {
        self.active = false;
    }
    fn reset(&mut self) {
        self.active = false;
        self.steps = 0;
        self.stats = EngineStats {
            context_limit: 512,
            ..EngineStats::default()
        };
    }
    fn stats(&self) -> EngineStats {
        self.stats
    }
    fn backends(&self) -> &[&'static str] {
        &self.backends
    }
    fn config(&self) -> Option<EngineConfig> {
        Some(self.config)
    }
    fn reconfigure(&mut self, next: &EngineConfig) -> Result<ReconfigOutcome, ReconfigError> {
        let old = self.config;
        if next.context_len == 0 {
            return Err(ReconfigError::Invalid("context_len must be > 0"));
        }
        self.config = *next;
        if next.context_len != old.context_len {
            Ok(ReconfigOutcome::SessionRebuilt {
                history_restored: false,
            })
        } else {
            Ok(ReconfigOutcome::Applied)
        }
    }
    fn chat_template(&self) -> &'static str {
        "raw"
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
        device: "audit-host",
        boot_env: BootEnvironment::MacosHosted,
        cpu_features: CpuFeatures::default(),
        cpu_count: 4,
        ram_total_bytes: Some(2 * 1024 * 1024 * 1024),
    }
}

fn new_app(done_after: usize) -> App {
    let mut cfg = AppConfig::new(
        platform(),
        Box::new(FakeEngine::new(done_after)),
        Box::new(NoBench),
    );
    cfg.backend_name = String::from("scalar");
    cfg.engine_version = String::from("0.1.0-audit");
    cfg.model_name = String::from("audit-model.gguf");
    cfg.model_quant = Some(String::from("Q4_0"));
    cfg.models = vec![String::from("audit-model.gguf")];
    App::new(cfg)
}

fn assert_same_pixels(inc: &MemFb, full: &MemFb, ctx: &str) {
    if inc.buf.len() != full.buf.len() {
        panic!("{ctx}: buffer length mismatch");
    }
    if inc.buf != full.buf {
        let bpp = inc.info.format.bytes_per_pixel();
        let stride = inc.info.stride_bytes as usize;
        let mut diffs = 0usize;
        let mut first = None;
        let mut min_x = u32::MAX;
        let mut max_x = 0u32;
        let mut min_y = u32::MAX;
        let mut max_y = 0u32;
        for (i, (a, b)) in inc.buf.iter().zip(full.buf.iter()).enumerate() {
            if a != b {
                diffs += 1;
                let row = (i / stride.max(1)) as u32;
                let col = ((i % stride.max(1)) / bpp.max(1)) as u32;
                min_x = min_x.min(col);
                max_x = max_x.max(col);
                min_y = min_y.min(row);
                max_y = max_y.max(row);
                if first.is_none() {
                    first = Some((i, col, row, *a, *b));
                }
            }
        }
        panic!(
            "{ctx}: stale pixels: {diffs} bytes, bbox x={min_x}..={max_x} y={min_y}..={max_y} first={first:?}"
        );
    }
}

fn incremental_vs_full(app: &mut App, fb_inc: &mut MemFb, ctx: &str) {
    app.render(fb_inc);
    let mut fb_full = MemFb::new(fb_inc.info.width, fb_inc.info.height, fb_inc.info.format);
    app.invalidate_all();
    app.render(&mut fb_full);
    assert_same_pixels(fb_inc, &fb_full, ctx);
}

fn check_incremental_eq_full(app: &mut App, fb_inc: &mut MemFb, ctx: &str) {
    app.render(fb_inc);
    let mut fb_full = MemFb::new(fb_inc.info.width, fb_inc.info.height, fb_inc.info.format);
    app.invalidate_all();
    app.render(&mut fb_full);
    assert_same_pixels(fb_inc, &fb_full, ctx);
}

#[test]
fn incremental_render_matches_full_redraw_for_basic_interactions() {
    let mut app = new_app(64);
    let mut fb = MemFb::new(320, 480, PixelFormat::Xrgb8888);
    let mut now = 0u64;

    app.navigate(Screen::Chat);
    check_incremental_eq_full(&mut app, &mut fb, "chat initial");

    for (i, ch) in "hello world".chars().enumerate() {
        app.on_action(UiAction::Insert(ch));
        check_incremental_eq_full(&mut app, &mut fb, &format!("type {i} {ch}"));
    }
    app.on_action(UiAction::Submit);
    check_incremental_eq_full(&mut app, &mut fb, "submit");

    for i in 0..6 {
        now += 1_000_000;
        app.tick(now);
        check_incremental_eq_full(&mut app, &mut fb, &format!("token tick {i}"));
    }
    app.on_action(UiAction::ScrollUp);
    check_incremental_eq_full(&mut app, &mut fb, "scroll up");
    app.on_action(UiAction::ScrollDown);
    check_incremental_eq_full(&mut app, &mut fb, "scroll down");
    app.set_theme(ThemeId::AmberTerminal);
    check_incremental_eq_full(&mut app, &mut fb, "theme switch");
    app.set_telemetry_expanded(true);
    check_incremental_eq_full(&mut app, &mut fb, "telemetry expand");
    app.on_action(UiAction::ToggleKeyboard);
    check_incremental_eq_full(&mut app, &mut fb, "keyboard toggle");

    app.navigate(Screen::System);
    check_incremental_eq_full(&mut app, &mut fb, "system overview");
    app.on_action(UiAction::CursorRight); // Diagnostics
    check_incremental_eq_full(&mut app, &mut fb, "system diagnostics");
    app.navigate(Screen::Config);
    check_incremental_eq_full(&mut app, &mut fb, "config");
    app.on_action(UiAction::CursorRight);
    check_incremental_eq_full(&mut app, &mut fb, "config adjust");
    app.navigate(Screen::Benchmark);
    check_incremental_eq_full(&mut app, &mut fb, "benchmark");
    app.on_action(UiAction::Submit); // NoBench -> Failed status
    check_incremental_eq_full(&mut app, &mut fb, "benchmark start failure");
}

fn composer_state_app(done_after: usize) -> (App, MemFb, u64) {
    let mut app = new_app(done_after);
    let fb = MemFb::new(320, 480, PixelFormat::Xrgb8888);
    app.navigate(Screen::Chat);
    (app, fb, 0u64)
}

/// Repro H-P14-3: after generation ends, the composer Send/Stop enabled
/// visuals change but `handle_engine_step(Done/Error)` and `cancel_generation`
/// never mark the composer dirty; an incremental present leaves stale pixels
/// until some unrelated prompt edit or full redraw.
#[test]
fn repro_composer_button_state_stale_after_generation_done() {
    let (mut app, mut fb, mut now) = composer_state_app(2);
    app.on_action(UiAction::Insert('x'));
    app.on_action(UiAction::Submit);
    // Render the "generating" composer state.
    app.render(&mut fb);
    for _ in 0..3 {
        now += 1_000_000;
        app.tick(now);
    }
    // Done step: incremental render vs. full redraw must match.
    check_incremental_eq_full(&mut app, &mut fb, "after Done");
}

/// Repro H-P14-4: System -> Diagnostics prints `app.stats` (context/generated
/// tokens), but token steps only mark Chat metrics and the status strip, so
/// Diagnostics stays stale across increments until the 500 ms telemetry
/// refresh or another full redraw.
#[test]
fn repro_system_diagnostics_stale_while_generating() {
    let (mut app, mut fb, mut now) = composer_state_app(64);
    app.on_action(UiAction::Insert('x'));
    app.on_action(UiAction::Submit);
    app.navigate(Screen::System);
    app.on_action(UiAction::CursorLeft);
    app.on_action(UiAction::CursorRight);
    // Force the first telemetry sample so the sampler interval starts.
    app.tick(now);
    check_incremental_eq_full(&mut app, &mut fb, "diagnostics baseline");
    now += 1_000_000;
    app.tick(now); // emits one token; sampler not due yet
    check_incremental_eq_full(&mut app, &mut fb, "diagnostics after token");
}

#[test]
fn out_of_range_touch_coordinates_do_not_panic() {
    let mut app = new_app(4);
    let mut fb = MemFb::new(320, 480, PixelFormat::Xrgb8888);
    app.navigate(Screen::Chat);
    app.render(&mut fb);
    for (x, y) in [
        (u32::MAX, u32::MAX),
        (u32::MAX, 0),
        (0, u32::MAX),
        (319, 479),
        (320, 480),
    ] {
        app.on_gesture(Gesture::Tap { x, y });
        app.on_gesture(Gesture::Drag {
            x,
            y,
            dx: 0,
            dy: i32::MAX,
        });
        app.on_gesture(Gesture::Drag {
            x,
            y,
            dx: i32::MIN,
            dy: i32::MIN,
        });
        app.on_gesture(Gesture::LongPress { x, y });
        app.on_gesture(Gesture::DragEnd);
        incremental_vs_full(&mut app, &mut fb, &format!("gesture {x},{y}"));
    }
}

#[test]
fn extreme_framebuffer_sizes_render_without_panic() {
    for (w, h) in [(1u32, 1u32), (16, 16), (320, 480), (1080, 2400)] {
        let mut app = new_app(3);
        let mut fb = MemFb::new(w, h, PixelFormat::Xrgb8888);
        for screen in [
            Screen::Chat,
            Screen::Benchmark,
            Screen::System,
            Screen::Config,
        ] {
            app.navigate(screen);
            app.tick(1_000_000_000);
            app.render(&mut fb);
            app.invalidate_all();
            app.render(&mut fb);
        }
        app.on_gesture(Gesture::Tap {
            x: u32::MAX,
            y: u32::MAX,
        });
        app.render(&mut fb);
    }
    // 4096x4096 is the maximum accepted kernel framebuffer size.
    let mut app = new_app(2);
    let mut fb = MemFb::new(4096, 4096, PixelFormat::Xrgb8888);
    app.navigate(Screen::Chat);
    app.render(&mut fb);
    app.on_action(UiAction::Insert('x'));
    app.render(&mut fb);
}

fn layout_rect_inside(inner: Rect, outer: Rect) -> bool {
    let ox2 = outer.x as u64 + outer.w as u64;
    let oy2 = outer.y as u64 + outer.h as u64;
    inner.x as u64 >= outer.x as u64
        && inner.y as u64 >= outer.y as u64
        && inner.x as u64 + inner.w as u64 <= ox2
        && inner.y as u64 + inner.h as u64 <= oy2
}

fn overlap(a: Rect, b: Rect) -> bool {
    if a.w == 0 || a.h == 0 || b.w == 0 || b.h == 0 {
        return false;
    }
    a.x as u64 + a.w as u64 > b.x as u64
        && b.x as u64 + b.w as u64 > a.x as u64
        && a.y as u64 + a.h as u64 > b.y as u64
        && b.y as u64 + b.h as u64 > a.y as u64
}

#[test]
fn layout_extreme_sizes_are_contained_and_disjoint() {
    for &(w, h) in &[
        (1u32, 1u32),
        (16, 16),
        (320, 480),
        (480, 320),
        (1080, 2400),
        (2400, 1080),
        (4096, 4096),
        (4096, 16),
        (16, 4096),
    ] {
        for &(cw, ch) in &[(0u32, 0u32), (1, 1), (8, 16), (12, 24), (16, 32)] {
            for &kb in &[false, true] {
                for &split in &[false, true] {
                    for &tel in &[false, true] {
                        let req = LayoutRequest::new(w, h, cw, ch, 48)
                            .with_keyboard(kb)
                            .with_telemetry(tel)
                            .with_split_pane(split);
                        let plan = compute_layout(&req);
                        let screen = Rect { x: 0, y: 0, w, h };
                        assert!(layout_rect_inside(plan.screen, screen));
                        let mut rects = alloc_vec(plan.regions());
                        for r in &rects {
                            assert!(layout_rect_inside(*r, screen), "{w}x{h} {r:?}");
                        }
                        for i in 0..rects.len() {
                            for j in (i + 1)..rects.len() {
                                assert!(
                                    !overlap(rects[i], rects[j]),
                                    "{w}x{h} {cw}x{ch} kb={kb} split={split} tel={tel}: {:?} vs {:?}",
                                    rects[i],
                                    rects[j]
                                );
                            }
                        }
                        for item in plan.nav_items {
                            assert!(layout_rect_inside(item, plan.nav));
                            for r in &rects {
                                if *r != plan.nav {
                                    assert!(!overlap(item, *r), "{w}x{h}: nav {item:?} vs {r:?}");
                                }
                            }
                        }
                        rects.clear();
                    }
                }
            }
        }
    }
}

fn alloc_vec<T: Copy>(arr: [T; 8]) -> Vec<T> {
    arr.to_vec()
}

struct XorShift(u64);
impl XorShift {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn u32(&mut self, max: u32) -> u32 {
        if max == 0 {
            0
        } else {
            (self.next() % (max as u64)) as u32
        }
    }
}

#[test]
fn malformed_utf8_renderer_fuzz_respects_bounds() {
    let fonts = BitmapFont::ALL;
    let mut rng = XorShift(0x9E37_79B9_7F4A_7C15);
    for iter in 0..300u32 {
        let cols = (rng.u32(40) + 1) as usize;
        let rows = (rng.u32(16) + 1) as usize;
        let hist = rng.u32(8) as usize;
        let fg = 0x00FF00;
        let bg = 0x000000;
        let mut grid = TextGrid::new(cols, rows, hist, fg, bg);
        let chunk_count = rng.u32(4) + 1;
        for _ in 0..chunk_count {
            let len = rng.u32(64) as usize;
            let mut bytes = Vec::with_capacity(len);
            for _ in 0..len {
                // Mix fully random bytes with valid multi-byte UTF-8, box
                // drawing and CJK sequences.
                let b = match rng.u32(10) {
                    0..=4 => (rng.next() & 0xFF) as u8,
                    5..=6 => 0xE2,
                    7 => 0x94,
                    8 => 0x80,
                    _ => (0x20 + rng.u32(0x5E)) as u8,
                };
                bytes.push(b);
            }
            // Occasionally feed through the streaming UTF-8 decoder instead.
            if iter % 3 == 0 {
                let mut dec = Utf8Decoder::new();
                let mut out = String::new();
                dec.decode(&bytes, &mut |c| out.push(c));
                dec.finish(&mut |c| out.push(c));
                grid.write_styled(&out, fg, bg);
            } else {
                grid.write_bytes(&bytes, fg, bg);
                if iter % 2 == 0 {
                    grid.finish_bytes(fg, bg);
                }
            }
        }
        // Random scroll/resize.
        if iter % 5 == 0 {
            grid.scroll_up(rng.u32(5) as usize);
        }
        if iter % 7 == 0 {
            grid.resize(
                (rng.u32(20) + 1) as usize,
                (rng.u32(8) + 1) as usize,
                rng.u32(4) as usize,
            );
        }

        let font = fonts[(rng.next() as usize) % fonts.len()];
        let bpp = match rng.u32(3) {
            0 => PixelFormat::Xrgb8888,
            1 => PixelFormat::Xbgr8888,
            _ => PixelFormat::Rgb565,
        };
        let width = rng.u32(128) + 1;
        let height = rng.u32(96) + 1;
        let bpp_u32 = bpp.bytes_per_pixel() as u32;
        // Deliberately malformed strides (smaller than a row, zero, huge) and
        // short buffers.
        let stride = match rng.u32(5) {
            0 => 0,
            1 => width * bpp_u32 / 2,
            2 => width * bpp_u32 + 8,
            3 => u32::MAX / 2,
            _ => width * bpp_u32,
        };
        let row_capacity = (stride as usize).saturating_mul(height as usize);
        let buf_len = match rng.u32(4) {
            0 => row_capacity / 2,
            1 => row_capacity.saturating_add(32),
            _ => row_capacity,
        }
        .min(2_000_000);
        let mut buf = vec![0xA5u8; buf_len];
        let info = FramebufferInfo {
            width,
            height,
            stride_bytes: stride,
            format: bpp,
        };
        {
            let mut canvas = Canvas::new(&mut buf, info);
            if iter % 4 == 0 {
                canvas.set_clip(Rect {
                    x: rng.u32(width + 8),
                    y: rng.u32(height + 8),
                    w: rng.u32(width + 16),
                    h: rng.u32(height + 16),
                });
            }
            // Random primitives with extreme coordinates.
            for _ in 0..6 {
                let huge = rng.u32(4) == 0;
                let rx = if huge {
                    u32::MAX - rng.u32(8)
                } else {
                    rng.u32(width + 8)
                };
                let ry = if huge {
                    u32::MAX - rng.u32(8)
                } else {
                    rng.u32(height + 8)
                };
                let rw = if huge { u32::MAX } else { rng.u32(width + 8) };
                let rh = if huge { u32::MAX } else { rng.u32(height + 8) };
                let rect = Rect {
                    x: rx,
                    y: ry,
                    w: rw,
                    h: rh,
                };
                match rng.u32(3) {
                    0 => {
                        canvas.fill_rect(rect, 0x123456);
                    }
                    1 => {
                        canvas.put_pixel(rx, ry, 0x654321);
                    }
                    _ => {
                        if !huge {
                            canvas.rect_outline(rect, rng.u32(4), 0x00FF00);
                        }
                    }
                }
            }
            let gx = rng.u32(width + 16);
            let gy = rng.u32(height + 16);
            let tx = if rng.u32(2) == 0 {
                "ok \u{FFFD} ─│┌ 中文 \u{1F600} \u{0301}"
            } else {
                "plain"
            };
            canvas.blit_text(font, gx, gy, tx, 0xFFAA00, 0x000011);
            let grid_rect = Rect {
                x: gx % (width.saturating_add(1)),
                y: gy % (height.saturating_add(1)),
                w: rng.u32(width + 16),
                h: rng.u32(height + 16),
            };
            let _ = grid.render(&mut canvas, grid_rect, font);
            let _ = canvas.blit_glyph_cells(font, gx, gy, '中', 0xFFFFFF, 0);
            let _ = canvas.blit_glyph_fg(font, gx, gy, '\u{FFFD}', 0xFF0000);
        }
        // Padding bytes inside a row (beyond width*bpp) must never be touched
        // when the backing buffer covers the full stride*height geometry.
        if stride == width * bpp_u32 && buf_len == row_capacity {
            let row_bytes = (width * bpp_u32) as usize;
            // There is no extra padding here; instead check that the last row
            // and first bytes stayed within the slice (no panic above) and
            // that a larger-stride case below preserves padding.
            let _ = row_bytes;
        }
        if stride == width * bpp_u32 + 8 && buf_len == row_capacity {
            let padding_start = (width * bpp_u32) as usize;
            let stride_usize = stride as usize;
            for y in 0..height as usize {
                let base = y * stride_usize + padding_start;
                assert_eq!(
                    &buf[base..base + 8],
                    &[0xA5u8; 8],
                    "iter {iter}: padding modified in row {y}"
                );
            }
        }
    }
}

/// Repro H-P14-2: `Canvas::rect_outline` computes `rect.y + rect.h - t` and
/// `rect.x + rect.w - t` without checked arithmetic, so an enormous rect
/// panics in debug (overflow) despite the canvas contract that enormous rects
/// never panic; release wraps but still clips in `fill_rect`.
#[test]
fn repro_rect_outline_huge_rect_panics() {
    let mut buf = vec![0u8; 64 * 64 * 4];
    let info = FramebufferInfo {
        width: 64,
        height: 64,
        stride_bytes: 64 * 4,
        format: PixelFormat::Xrgb8888,
    };
    let mut canvas = Canvas::new(&mut buf, info);
    canvas.rect_outline(
        Rect {
            x: u32::MAX - 3,
            y: 0,
            w: u32::MAX,
            h: 10,
        },
        1,
        0xFFFFFF,
    );
}

#[test]
fn glyph_and_theme_bounds_smoke() {
    for font in BitmapFont::ALL {
        for cp in [
            0u32, 0x20, 0x7E, 0x7F, 0x80, 0x301, 0xFFFD, 0x4E2D, 0x1F600, 0x10FFFF,
        ] {
            if let Some(ch) = char::from_u32(cp) {
                let g = font.glyph(ch);
                assert!(g.width_cells <= 2);
                assert!(g.bitmap.width > 0 && g.bitmap.height > 0);
                assert!(!g.bitmap.pixel(g.bitmap.width as u32, 0));
                assert!(!g.bitmap.pixel(0, g.bitmap.height as u32));
            }
        }
    }
    for id in ThemeId::ALL {
        let theme = Theme::get(id);
        let _ = theme;
    }
}
