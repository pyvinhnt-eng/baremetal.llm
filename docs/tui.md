# TUI, font rendering and framebuffer drivers (Agent B)

`no_std + alloc`, no `unsafe` in `crates/tui`. Draws only through
`platform_api::Framebuffer`; input arrives as `Gesture`/`UiAction` from Agent C.
The `fb-drivers` crate is `no_std`; its `unsafe` blocks are inventoried
one-per-block in `docs/unsafe-inventory.md` (Agent B rows B1-B11, B-T1..B-T3).

## Integration state

The TUI is linked into kernel TUI mode (`bmllm.mode=tui`). An Emulated
`tools/qemu-tui-shot.sh` run passes on the integrated kernel (ramfb +
virtio-tablet/keyboard; headless screendumps), and the Phase 16 E
event-driven alioth loop, input-backend abstraction (`InputBackend`,
`SerialInput`, optional touch `SourceBackend`), thermal guard and 9-step
serial demo are implemented in
`kernel/src/tui_mode.rs`, `crates/tui/src/input/source.rs`,
`platform/alioth/src/touch.rs` and `tools/alioth-tui-demo.py`. Physical alioth
TUI and touch were verified on 2026-12-16 (`docs/phase16/touch-support-matrix.md`).

## Modules

| Path | Contents |
|---|---|
| `crates/tui/src/render/font.rs`, `font_data.rs` | Spleen bitmap fonts (8x16, 12x24, 16x32) + bounded Unicode table |
| `crates/tui/src/render/canvas.rs` | Bounds-checked canvas, format conversion, fill/glyph primitives |
| `crates/tui/src/render/text_grid.rs` | `TextGrid`: cells, wrapping, bounded scrollback, dirty rows |
| `crates/tui/src/render/panic.rs` | `render::panic_screen(fb, msg)` (allocation-free) |
| `crates/tui/src/screens/` | Phase 14 screens `chat`, `benchmark`, `system` (Overview + Diagnostics), `config`, plus `keyboard` (Agent F) |
| `crates/tui/src/engine.rs` | `Engine` trait, `CoreEngine` adapter, `BenchRunner` trait + `NullBenchRunner` |
| `crates/tui/src/app.rs` | `App` state machine, input dispatch, dirty-region rendering |
| `crates/tui/src/layout.rs` | Phase 14 pure responsive layout planner (`LayoutRequest` -> disjoint `LayoutPlan` rects; portrait/landscape split) |
| `crates/tui/src/commands.rs` | Phase 14 structured `/command` parser producing typed `Command` / `CommandError` (no shell) |
| `crates/tui/examples/screens.rs` | Renders visibly marked `SYNTHETIC FIXTURE` PPM fixtures (`-synthetic` suffix; 4 screens, 4 themes, landscape split, Unicode/CJK) |
| `crates/tui/examples/perf.rs` | Host full-redraw vs dirty-row-redraw benchmark |
| `drivers/framebuffer/` | `fb-drivers`: `Ramfb` (QEMU fw_cfg DMA) and `SimpleFb` |
| `tools/gen-spleen-font.py` | Generator for `font_data.rs` |
| `docs/licenses/SPLEEN-LICENSE.txt` | Spleen BSD-2-Clause licence text |

`crates/tui/src/input/*` is Agent C's (gesture recognizer, virtual keyboard,
queue, transforms); `App` consumes its `Gesture`, `UiAction`, `KeyCap` types.

## Font

* Spleen 2.1.0 by Frederic Cambus, BSD-2-Clause (see
  `docs/licenses/SPLEEN-LICENSE.txt` and `docs/provenance.md`). The bounded
  Unicode coverage (Latin-1, punctuation, box drawing, block elements and
  U+FFFD replacement) is documented in the Phase 14 section below; anything
  else falls back to the U+FFFD replacement glyph.
* Three sizes: `BitmapFont::Spleen8x16` (8x16), `BitmapFont::Spleen12x24`
  (12x24) and `BitmapFont::Spleen16x32` (16x32). Data is generated const
  tables (`font_data.rs`) produced by `tools/gen-spleen-font.py` from the
  release BDF files:
  `python3 tools/gen-spleen-font.py spleen-8x16.bdf spleen-12x24.bdf spleen-16x32.bdf > crates/tui/src/render/font_data.rs`.
  The optional non-default `cjk` feature adds bounded CJK glyphs from Fusion
  Pixel 12px Mono (SIL OFL 1.1).
* `FontChoice::Auto` selects 16x32 when the framebuffer is at least
  640x384, otherwise 8x16. Target cell counts with 16x32:
  * 1080x2400 portrait: 67x75 cells.
  * 1024x768: 64x24 cells.
  * 800x1280 portrait: 50x40 cells.
  * 320x240 falls back to 8x16: 40x15 cells.

## Canvas

`Canvas` borrows `Framebuffer::pixels_mut()` plus `FramebufferInfo`.
`Xrgb8888` (memory B,G,R,X), `Xbgr8888` (R,G,B,X) and `Rgb565` are converted on
write by `convert_pixel`. Every operation clips against the screen, the active
clip rectangle, the `stride_bytes` row geometry and the real byte slice length
with checked/saturating arithmetic; malformed strides (`stride < width*bpp`,
short buffers, enormous rects) never panic and never touch bytes outside the
slice. Padding bytes beyond `width*bpp` in a row are left untouched.
`fill_rect`, `put_pixel`, `blit_glyph`, `blit_text` and `rect_outline` are the
primitives used by screens.

## TextGrid

`TextGrid` holds `cols * rows` visible cells `(char, fg, bg)` plus a
`history_rows`-capacity scrollback ring. Memory is bounded to
`cols * (rows + history_rows)` cells: scrolling moves the popped top row into
history and recycles the evicted history row as the new blank screen row.
Behaviour:

* `write_str`/`write_styled` word-wrap at spaces (hard-breaking only words
  wider than a line), count wide glyphs as 2 cells, handle `\n`, `\t`
  (4-column stops) and preserve per-cell RGB attributes; `write_bytes` accepts
  streaming byte chunks through a UTF-8 decoder at the render boundary.
* `scroll_up`/`scroll_down`/`scroll_to_bottom` view the ring; writes return the
  view to live output.
* `dirty` is per viewport row. `render(canvas, rect, font)` draws only dirty
  rows intersecting the canvas clip, returns the union of rows drawn, and
  clears a row's flag only if the full row rect was inside the clip. Rows
  outside the clip stay dirty.
* `invalidate()` marks every row dirty (used on full-screen redraws after the
  background fill would overwrite the grid area).
* Double buffering is delegated to the platform through the `Framebuffer`
  contract: rendering writes into `pixels_mut()` (a back buffer or scanout
  buffer) and then calls `present(dirty_rect)`. `App::render` calls `present`
  with each accumulated dirty rectangle (separate clipped rects since Phase 14
  Wave 2), and skips `present` entirely when nothing changed.

## Screens and theme

`Theme::DEFAULT` is black background, muted green foreground, dim green, amber
accent and red error. Common status bar layout: device, backend, tokens/s
(decode rate, falling back to prefill rate, else `N/A`), engine memory, temp
(`N/A` without a `ThermalSensor`) and clock. The clock is the monotonic platform
clock formatted as elapsed `HH:MM:SS` (there is no wall-clock source in
`platform_api`).

* **Home**: device/boot env, CPUs, RAM, CPU feature flags, backend, engine
  version, models list, menu to Chat/Benchmark/Settings/Diagnostics (tap or
  ScrollUp/Down + Submit).
* **Chat**: model/quant/backend, metrics line (`ctx used/limit`, prefill and
  decode tok/s, TTFT, engine memory, temperature/`N/A`), scrollable `TextGrid`
  conversation, prompt line with inverted cursor and editing actions,
  streaming tokens, Stop/Cancel, Clear, Back, virtual keyboard area rendering
  `App::keycaps()` (`App::set_keycaps` overrides the stub layout; hit-testing is
  Agent C's). Drag inside the conversation scrolls scrollback.
* **Benchmark**: model, context, prompt/output tokens, workers, backend, reps,
  warm-up, stop-at-EOS/UI flags; Run, Cancel, View Results, Export buttons and
  status text. `BenchRunner` is a trait; `NullBenchRunner` reports `N/A`
  instead of fabricating results, and `platform/hosted`/`benchmark` provide the
  real benchmark engine outside this crate.
* **Settings**: sampling (temperature, top-k, top-p, seed), engine (context
  length, workers), display (font auto/8x16/16x32), measurement (warm-up,
  measured reps, prompt tokens, output tokens, stop at EOS, render UI during
  benchmark). Tap `<`/`>`, select a row, or use CursorLeft/Right; sampler
  changes are pushed to `Engine::set_sampler`.
* **Diagnostics**: platform info and CPU features, memory map summary supplied
  by `AppConfig::memory_map` (or `N/A` if the platform provided none), engine
  memory/KV/scratch/weights, context usage and a bounded 128-line event log.

All unavailable telemetry renders `N/A`.

## App state machine and engine

`App::new(AppConfig)` takes `PlatformInfo`, platform strings/models, `Box<dyn
Engine>`, `Box<dyn BenchRunner>`, optional `ThermalSensor` and optional
`ResultSink`. Input enters only via `App::on_gesture(Gesture)` and
`App::on_action(UiAction)`. `App::tick(now_ns)` advances the clock/temperature
and performs **at most one** bounded step: one `Engine::step` when a generation
is active, otherwise one `BenchRunner::step` when a benchmark is running.
`EngineStep` is `Idle | Progress | Token(String) | Done | Error(EngineError)`.
`EngineStats` carries TTFT, prefill/decode tok/s, context used/limit, engine
memory (total/KV/scratch), weight bytes and generated token count.

`CoreEngine<C: Clock>` adapts the implemented `inference-core`/`tokenizer`
crates: tokenizer encode/piece bytes with `Utf8Stream`, `Session::prefill` in
bounded chunks of 32 tokens per step, one `Session::decode` per step, `Sampler`
sampling, and stats from `Session::{position, context_len, memory}`.
`CoreEngine::new` takes platform-owned `&'static Model<'static>`, `Tokenizer`,
the platform clock (`clock: C`, e.g. the architected timer), backend/pool,
session options and sampler config; it leaks no memory. `CoreEngine::start`
encodes prompts with `Tokenizer::add_bos` rather than hardcoding BOS;
regression tests in `engine.rs` build a synthetic SPM tokenizer with
`add_bos = true/false` and assert the encoded ids include/omit BOS accordingly.

Statistics are measured with the platform clock, never from a single tick
timestamp: TTFT is the elapsed time from `start` (submit) to the first emitted
token text; prefill tok/s is `prompt_tokens /` the sum of wall-clock spans
measured around `Session::prefill` calls; decode tok/s is the number of
`Session::decode` steps divided by the sum of spans measured around those
decode calls only (UI idle time between ticks is excluded). Every value stays
`None` (rendered `N/A`) until a non-zero span has actually been observed, and
`format_ttft` shows sub-0.1 ms values with two decimals instead of rounding to
`0ms`. `cancel` stops generation but keeps the KV-cache position and measured
timing so the Chat screen still shows `ctx used/limit` and rates after Stop;
`start`/`reset` (and Chat Clear) clear the session. Unit tests
`timing_uses_measured_prefill_and_decode_spans_only`,
`timing_stays_na_without_nonzero_measured_span` and
`timing_ttft_waits_for_first_emitted_token` use a fake clock that advances per
call.

`App::render(&mut dyn Framebuffer)` merges explicit invalidations with the
grid's dirty-row bounds, clips drawing to the dirty rectangle, clears only the
drawn dirty region and calls `present(dirty)`. Full redraws invalidate all grid
rows first. `App::invalidate_all()` is available for platform resume/expose.
Host unit tests drive `App` with `FakeEngine`/`FakeBenchRunner` and test
`CoreEngine`'s tokenizer selection and timing logic directly; the end-to-end
`CoreEngine` + `App` + ramfb path is exercised by the Emulated QEMU run below
(model files are not fetched by host unit tests).

## Thermal cool-down (H-A10)

`App::set_thermal_cooldown(remaining_ns)` records the platform thermal gate's
cool-down deadline; `App::thermal_notice()` renders `cooling down (N s)` in the
Chat metrics line and status bar, and `App::thermal_prompt_queued()` is true
while a prompt is waiting. Submitting during cool-down keeps the prompt in the
input line and queues it instead of cancelling it; `App::tick` runs it
automatically when the deadline expires. The kernel TUI wiring calls
`set_thermal_cooldown` from `ThermalGuard::cooldown_remaining_ns` each loop and
ends the gate when `App::is_generating()` becomes false, so the cool-down
starts at generation completion. Regression test
`thermal_cooldown_queues_prompt_and_runs_after_expiry` covers queueing, the
visible notice/countdown and automatic execution.

## Framebuffer drivers (`fb-drivers`)

`SimpleFb` takes a **mandatory** `CacheCleanFn = fn(start: usize, end: usize)`
over the byte range `[start, end)` matching
`platform_qemu_virt::mmu::clean_range(start, end)`. `Ramfb` takes both a
`CacheCleanFn` and a `CacheInvalidateFn`: `clean` makes CPU writes visible
before the device reads (descriptor/config and dirty pixel rows), and
`invalidate` drops stale CPU lines before the CPU reads the device-written DMA
status word. `noop_cache_clean`/`noop_cache_invalidate` are only valid for
Normal-NC/coherent buffers. On WB mappings use `dc cvac`/`dc civac` as
appropriate on aarch64.

* **`Ramfb<'a>`**:
  `unsafe fn Ramfb::new(mmio_base, dma, pixels, info, clean, invalidate)`.
  Uses the fw_cfg MMIO interface (QEMU `virt` base `0x0902_0000`): selector at
  `base+8`, data at `base+0`, 64-bit big-endian DMA address register at
  `base+16` (written as MSB then LSB 32-bit halves, LSB triggers). It scans
  `FW_CFG_FILE_DIR` (key `0x19`) through the MMIO data register for
  `"etc/ramfb"`, then writes a 28-byte big-endian `RAMFBCfg`
  (`addr: u64, fourcc: XR24 = 0x34325258, flags: 0, width, height, stride`)
  through the fw_cfg DMA write op (`control = SELECT|WRITE`, length 28,
  address) and polls the descriptor control word with a bounded spin.
  Requires `Xrgb8888`, width/height >= 16 (QEMU's limit), `stride >= width*4`,
  `dma.len() >= 48` 8-byte aligned, 4-byte-aligned pixel buffer.
  **Cache contract:** `dma` and `pixels` must be identity-mapped DMA-able
  memory; `dma` must be Normal-NC (or coherent), and `pixels` must be Normal-NC
  or Normal-WB cleaned by the hooks. The driver calls
  `clean([dma_addr, dma_addr+48))` before triggering,
  `invalidate([dma_addr, dma_addr+16))` after the trigger and before polling
  the device-written control word, and `present(dirty)` calls
  `clean([row_addr, row_addr+row_bytes))` for each dirty row. Under QEMU,
  guest RAM is coherent so no-op hooks are valid; this driver is QEMU-only.
* **`SimpleFb`**:
  `unsafe fn SimpleFb::new(base_addr, size_bytes, info, clean)`.
  Supports all three pixel formats, validates stride/size, and implements
  `Framebuffer` over the physical/CPU-visible region. **Cache contract:** the
  region must be mapped Normal-NC, or Normal-WB with the mandatory `clean`
  hook performing range maintenance before display scanout. `present(dirty)`
  clips the rect to the screen and calls `clean(row_addr, row_addr + w*bpp)`
  once per dirty row using checked arithmetic inside `[base, base + size)`.
  Intended for the Alioth `simple-framebuffer` continuous-splash buffer.

References (read as documentation, no GPL code copied; see
`docs/provenance.md`): QEMU v9.2.0 commit
`ae35f033b874c627d81d51070187fbf55f0bf1a7`, files `docs/specs/fw_cfg.rst`,
`hw/display/ramfb.c`, `hw/nvram/fw_cfg.c`, `include/hw/nvram/fw_cfg.h`; Linux
v6.12 commit `adc218676eef25575469234709c2d87185ca223a`,
`Documentation/devicetree/bindings/display/simple-framebuffer.yaml`.

## Host verification

Commands run on the workspace host (Apple M5, macOS Darwin 25.6.0 arm64,
rustc 1.94.1) after merging `integration` — counts below are a dated snapshot;
Phase 16 added the event-driven input/TUI tests (see the current `cargo test --workspace` output):

```
cargo fmt --all -- --check
# PASS

cargo clippy --workspace --all-targets -- -D warnings
# PASS (workspace clean; the earlier compute clippy note is obsolete)

cargo test -p tui -p fb-drivers
# dated run: tui 74 passed, fb-drivers 6 passed (current tree has more tests;
# Agent E reported `cargo test -p tui --lib`: 176 passed in Phase 16)

cargo test --workspace
# PASS

cargo build --release --target aarch64-unknown-none -p tui -p fb-drivers
# PASS

tools/verify.sh
# PASS 12/12 (fmt, workspace clippy, workspace tests, no_std core, kernel
# clippy/build, qemu-virt clippy, alioth clippy/build, tools guard, qemu smoke,
# qemu inference parity, Android lib where cargo-ndk is available)

cargo run -p tui --example screens
# writes target/tui-screens/{home,chat,benchmark,settings,diagnostics}-{1080x2400,1024x768}.ppm
# (10 P6 PPM files, no external crates). Example engine/runner data is
# explicitly labelled synthetic demo data, not measurements.

BMLLM_MODEL_PATH=<shared stories15M-q4_0.gguf> tools/qemu-tui-shot.sh
# Emulated (QEMU virt, ramfb, virtio keyboard/tablet): PASS; wrote
# target/qemu-shots/home.ppm and target/qemu-shots/chat.ppm. The kernel
# call-site changes are the minimal H-A10/H-S12 wiring approved by the
# coordinator (kernel/src/tui_mode.rs Ramfb clean+invalidate and
# set_thermal_cooldown/is_generating calls).
```

The QEMU `chat.ppm` screenshot shows the user line `> Once upon a time` in the
conversation followed by the streamed assistant text ending `[stopped]`, live
metrics `ctx 21/128 pre 92.8t/s dec 102.4t/s ttft 57ms mem 1.9MiB T N/A`, and
the status bar with device/backend/tokens/memory/temp/clock; long backend
values are shortened with `...` (for example `aarch64-neon-dot...`) rather
than cut mid-word, and the metrics line fits without truncation at 1024x768.

### Partial-redraw fix

A regression found by the QEMU loop (which renders after every input event)
was that `App::render` unions dirty rectangles (metrics + changed grid row +
status), fills the background over that union, and the `TextGrid` previously
skipped clean rows inside the clip, erasing the already-rendered prompt line.
`TextGrid::render` now repaints every row intersecting the present clip while
still reporting/clearing only dirty-row unions. The regression test
`virtual_keyboard_prompt_is_echoed_in_conversation` drives the virtual
keyboard with a render/tick after every tap and asserts that both the prompt
row and the assistant row contain visible pixels.

## Host performance measurement

See "Host rendering performance (Phase 14)" below for the current six-workload
measurement, fresh host numbers and the real dirty-rect lists after the
multi-rect dirty-region change.

## Verified vs unverified

* **Verified `HostDevelopment`**: unit tests, PPM screen renders at 1080x2400
  and 1024x768, dirty-region behavior, synthetic-tokenizer `add_bos` tests,
  fake-clock timing tests, mandatory cache-hook behavior on `SimpleFb`, host
  performance numbers above.
* **Verified `Emulated` (QEMU 11.1.4 virt + ramfb + virtio input)**: TUI Home
  and Chat flow via `tools/qemu-tui-shot.sh` (using the temporary kernel
  adaptation described above): prompt echoing, streaming tokens, Stop/Cancel
  preserving context position, measured TTFT/prefill/decode rates and
  ellipsized fields in `target/qemu-shots/chat.ppm`. QEMU timings are
  functional evidence only, never a hardware claim.
* **Verified build**: `tui` and `fb-drivers` compile for `aarch64-unknown-none`;
  workspace fmt/clippy/tests pass.
* **Not covered by the emulated run**: any
  physical-device metrics, and the back-to-back thermal cool-down timing on
  QEMU/device (the queue/notice/countdown/auto-run logic is unit-tested; the
  QEMU shot exercises one prompt).


## Notes / limitations

* Font coverage is the bounded Phase 14 Unicode set (see below); unsupported
  scalars render as the U+FFFD replacement glyph, and combining marks are
  zero-width (ignored by `TextGrid`, retained by the `wrap` helper).
* The Chat grid uses word-aware wrapping (see the Phase 14 section below).
* `Settings` context length and workers feed benchmark requests and display;
  `Engine::reconfigure` (`crates/tui/src/engine.rs`) applies context, worker
  and backend changes transactionally (`Applied` / `SessionRebuilt` or a
  refusal such as `WouldDiscardHistory`), so session options are no longer
  fixed at construction. The 9-step alioth serial replay is `tools/alioth-tui-demo.py`.
* `CoreEngine` expects the platform to keep the loaded `Model`/`Tokenizer`
  alive for the engine's `'static` lifetime (from `'static` model bytes); it
  does not copy weights or leak metadata. Kernel TUI loads an embedded model
  or a disk model (`bmllm.model=`, `kernel/src/model_store.rs`) leaked for
  that lifetime.
* No rotation is performed by the TUI; `FramebufferInfo` has no rotation field
  and coordinates are in framebuffer pixels (input is expected pre-transformed).


## Phase 14 renderer: themes, Unicode, wrapping, widgets and perf (Agent B)

All items below are host-verified (`HostDevelopment`) unless stated otherwise;
physical-device display timings remain unverified. The frozen `Framebuffer`
contract and the DMA/cache-coherency hooks in `drivers/framebuffer` are
unchanged.

### Themes

`render::ThemeId::{PhosphorGreen, AmberTerminal, Monochrome, Cyberpunk}`
(default `PhosphorGreen`), `ThemeId::ALL/name/next/prev` and
`Theme::get(ThemeId)`. `Theme` carries named roles `background`, `surface`,
`border`, `text`, `text_dim`, `accent`, `user_prompt`, `warning`, `error`,
`graph_line`, `graph_fill`, `pressed` (plus wave-1 compatibility aliases
`foreground = text`, `dim = text_dim`). Colour themes keep amber for
`user_prompt`/`warning` and red for `error`; Monochrome keeps all roles
grayscale. Changing a theme only selects a colour table and never touches
inference or conversation state. `Theme::DEFAULT` remains an alias for
`Theme::get(ThemeId::PhosphorGreen)` so app.rs/screens keep compiling; the one
hard-coded `Theme::DEFAULT` inside `render/panic.rs` was replaced with
`Theme::get(ThemeId::PhosphorGreen)`. Screens/app still reference the
compatibility alias and should take `&Theme` or `ThemeId` in wave 2.

### Unicode, glyph lookup and font coverage

* `render::utf8::Utf8Decoder` is a no-allocation streaming UTF-8 decoder with
  bounded 4-byte pending state; malformed leads/continuations and truncated
  tails emit U+FFFD and never panic. `TextGrid::write_bytes` /
  `TextGrid::finish_bytes` feed it at the render boundary. It is independent
  of `tokenizer::Utf8Stream` (tests: `decodes_ascii_and_multibyte_across_chunks`,
  `malformed_and_truncated_sequences_become_replacement_chars`,
  `fuzz_like_random_bytes_never_panic`,
  `lossy_decode_matches_rust_for_representative_cases`).
* `font::glyph(ch) -> Glyph { width_cells: 1|2, bitmap: GlyphBitmap }` and
  `BitmapFont::glyph(ch)` resolve glyphs independently from the tokenizer.
  `font::char_cells(ch)` returns 0 for combining/format marks, 1 narrow, 2
  wide; `font::is_east_asian_wide` reserves 2 cells for wide scalars even when
  the optional CJK pack is disabled. `GlyphBitmap` exposes width/height/packed
  big-endian rows and bounds-checked `row_bits`/`pixel`.
* Spleen attribution (`docs/licenses/SPLEEN-LICENSE.txt`, header of
  `font_data.rs`, `docs/provenance.md`, `NOTICE`) is preserved. Datasheets:
  369 codepoints; Spleen 8x16/12x24/16x32 tables total 47,232 bytes of glyph
  rows. U+2010..=U+2015 dashes absent from Spleen 2.1.0 and U+FFFD are
  project-authored shapes derived from Spleen's ASCII hyphen, U+2500 rule and
  `?` glyph.
* Optional CJK packs were investigated against their published licences:
  GNU Unifont (GPLv2+ with font exception / OFL depending on release),
  WenQuanYi bitmap (GPL, unsuitable for Apache-2.0), Zpix, Ark Pixel, Cubic 11
  and Fusion Pixel (OFL 1.1). Fusion Pixel 12px Mono `2026.11.10` was chosen
  because its download includes BDF sources under OFL 1.1 for the CJK
  variants. Only a bounded subset compiled from
  `fusion-pixel-12px-monospaced-zh_hans.bdf` is embedded in the non-default
  `cjk` cargo feature (`tools/gen-cjk-font.py` -> `font_data_cjk.rs`):
  GB2312 level-1 hanzi 3755, Hiragana/Katakana 176, KS X 1001 Hangul 2350 =
  6281 glyphs (150,744 glyph bytes + 12,562-byte code-point table =
  163,306 bytes of static data). Licence text:
  `docs/licenses/FUSION-PIXEL-OFL.txt`; attribution in `NOTICE`,
  `docs/provenance.md` and the generated file header.
* Size added to the kernel image (HostDevelopment build measurement, not a
  runtime claim): built `bmllm-kernel` for `aarch64-unknown-none` with
  `--features embed-model` and `BMLLM_MODEL_PATH` pointing at the shared
  `stories15M-q4_0.gguf` (so the TUI path stays linked), first with default
  `tui` features then with `--features embed-model,tui/cjk`. ELF
  `__image_size` grew from 19,596,720 to 19,760,568 bytes (+163,848 bytes,
  +160.0 KiB; `.rodata` +163,304, `.text` +428). The default build does not
  compile the CJK table.

| Block / subset | Code points | Default Spleen build | Optional `cjk` feature |
|---|---|---|---|
| Basic Latin | U+0020..=U+007E (95) | yes | inherited (Spleen wins) |
| Latin-1 Supplement (punct + accented) | U+00A0..=U+00FF (96) | yes | inherited |
| General Punctuation common set | U+2010..=U+2016, U+2018/19, U+201C/1D, U+2022, U+2026, U+2039/3A, U+203C, U+20AC (17) | yes (dashes synthetic) | inherited |
| Box Drawing | U+2500..=U+257F (128) | yes (full block) | inherited |
| Block Elements | U+2580..=U+259F (32) | yes (full block) | inherited |
| Replacement | U+FFFD | yes (project glyph) | yes |
| GB2312 level-1 hanzi (Simplified Chinese) | 3755 | no -> U+FFFD (2-cell wide placeholder) | yes, 12x12 source scaled to 2-cell box |
| Hiragana + Katakana (Japanese) | U+3041..=U+3096 + U+30A1..=U+30FA (176) | no -> fallback | yes |
| KS X 1001 Hangul syllables (Korean) | 2350 | no -> fallback | yes |
| Traditional Chinese / other CJK / emoji | outside subset | no -> fallback | no -> fallback |

Coverage is deliberately bounded: this is not complete SC/TC/JP/KR coverage,
no additional TC/JP/KR packs are embedded, and multilingual input-method work
is out of scope. Wide glyphs occupy 2 cells in `TextGrid` (continuation cell)
and `Canvas::blit_glyph`/`blit_text`; CJK source bitmaps are nearest-neighbour
scaled to the active font's 2-cell box, while unsupported wide scalars reserve
2 cells and draw the narrow U+FFFD fallback in the first cell.

### Word-aware wrapping

* `render::wrap::{wrap_line, wrap_text, wrap_to_vec, display_width}` is the
  reusable helper; `TextGrid::write_styled`/`write_bytes` implement the same
  rules incrementally without per-frame allocation. Breaks happen at spaces,
  words longer than the line hard-break, wide glyphs count 2 cells, combining
  marks count 0 (kept with the base in `wrap`, ignored for cell placement in
  `TextGrid`), and control/odd input never panics. Empty input produces one
  empty line.
* `TextGrid::resize` (used on width/font changes) joins soft-wrapped rows back
  into logical lines (including consumed break spaces) and re-wraps them,
  while explicit newlines remain hard boundaries: resize 5 -> 11 -> 5 columns
  round-trips `"hello world again"` to `["hello","world","again"]`.
  Tests: `wraps_at_spaces_instead_of_mid_word`,
  `only_words_longer_than_line_hard_break`,
  `wide_glyphs_count_two_cells_and_text_round_trips`,
  `combining_marks_and_odd_controls_are_ignored_by_width`,
  `resize_reflows_soft_wrapped_lines_stably`, plus `wrap::tests::*`.

### Reusable widgets (`crates/tui/src/widgets/`)

`no_std`, integer arithmetic only, no per-frame heap allocation, all drawing
clipped to the canvas clip and widget rect:

* `sparkline<T: SparkSample + Default, const N: usize>(canvas, rect,
  &Ring<T,N>, font, &Theme, SparklineOptions) -> bool` and `sparkline_with(...)`;
  `SparklineOptions { mode: SparklineMode::{Line, Area}, include_zero }`.
  Empty rings render an explicit `N/A` and return `false` (never a fake line);
  one sample draws only a point; extreme values use `i128` scaling.
* `horizontal_bar(canvas, rect, value, max, &Theme) -> bool`,
  `horizontal_bar_colored(..., track, fill) -> bool`, `segmented_bar(canvas,
  rect, &[BarSegment { value, color }], total, &Theme) -> bool`, and
  `progress_bar(canvas, rect, current, total, &Theme) -> bool`. Missing totals
  (`max/total == 0`) draw only the track and return `false`; values clamp and
  saturate without overflow.
* `value_tile(canvas, rect, font, &Theme, label, value) -> Rect` (thin border
  + surface, dim label, bright value; empty/`N/A` renders dim `N/A`; two-row or
  compact single-row layout).
* `button(canvas, rect, font, &Theme, label, ButtonState::{Normal, Pressed,
  Disabled}) -> Rect`: pressed uses `theme.pressed` + accent border; returns
  the hit rectangle. `contains(rect, x, y)` and `clipped_hit_rect` are provided
  for hit testing.
* `thin_border_box(canvas, rect, &Theme) -> Rect` (1 px border + surface fill,
  returns inner rect) and generic `border_box(canvas, rect, thickness, fill,
  color)`.
* Tests cover empty/missing data, extreme values (`u32::MAX`, `i64`/`i32`
  range, `u64::MAX` segments), zero-area rects, pressed state, hit rect and
  N/A rendering.

### Host rendering performance (Phase 14)

`crates/tui/examples/perf.rs` measures six workloads separately at 1080x2400
and 1024x768 (`Xrgb8888`, release, 200 iterations each; p95 is nearest-rank;
sparkline input is a deterministic synthetic renderer fixture, not telemetry).
It records and prints the complete list of dirty rects presented by the last
iteration of each App workload:

```
cargo build --release -p tui --example perf
./target/release/examples/perf
```

Host snapshot (Apple M5, Darwin 25.6.0 arm64, rustc 1.94.1, `--release`;
shared host, exact values vary with load; one run on 2026-12-15):
`HostDevelopment`.

| Workload (µs) | 1080x2400 median / p95 | 1024x768 median / p95 |
|---|---:|---:|
| full redraw | 1917 / 1942 | 458 / 477 |
| partial: one dirty row (status clock) | 47 / 48 | 44 / 45 |
| partial: one token append (non-scrolling) | 156 / 161 | 111 / 123 |
| token append (scroll-full conversation) | 1586 / 1666 | 173 / 176 |
| sparkline/graph update (432x128 synthetic fixture) | 97 / 139 | 112 / 127 |
| prompt-edit invalidation | 57 / 59 | 36 / 37 |

Dirty rects actually presented by the last iteration (from the same run):

| Workload | 1080x2400 | 1024x768 |
|---|---|---|
| full redraw | 1: `0,0,1080,2400` | 1: `0,0,1024,768` |
| one dirty row | 1: `0,0,1080,32` | 1: `0,0,1024,32` |
| token append | 3: `0,288,1080,32` (grid row), `0,32,1080,64` (perf strip), `0,0,1080,32` (status) | 3: `0,192,615,32` (split chat grid row), `0,32,615,64` (perf strip), `0,0,1024,32` (status) |
| scroll-full token | 3: `0,96,1080,1536` (all viewport rows), `0,32,1080,64`, `0,0,1080,32` | 3: `0,96,615,128`, `0,32,615,64`, `0,0,1024,32` |
| prompt-edit invalidation | 1: `0,1644,1080,108` (composer band incl. buttons) | 1: `0,236,615,76` (landscape split composer band) |

Findings / limits:

* The token-append path presents **three separate rects** (changed conversation
  rows, compact perf strip, status strip), never a full-width union covering
  the screen. The scroll-full workload repaints just the conversation viewport
  plus those two small bands (3 presents).
* Prompt edits invalidate the composer band, not a 1080x32 single prompt row:
  the composer now contains five touch-sized buttons (108 px tall in portrait;
  615x76 px in the 1024x768 landscape split column).
* The sparkline workload draws into a fixed 432x128 synthetic renderer fixture
  (not telemetry); it is not an App screen update.
* Full redraw remains dominated by per-cell glyph blits; `TextGrid::render`
  fills each row background once and blits glyph foreground masks directly
  into row slices (`Canvas::blit_glyph_fg`). `TextGrid` scrollback stays
  bounded (`history_rows`) and `examples/perf` uses the no-op host `MemFb`.
* Allocation per frame/token is measured separately in
  `crates/tui/examples/responsiveness.rs` (the current render path does allocate
  per frame/token; it is bounded and freed each frame).

Host test summary for owned render/widgets code: `cargo test -p tui --lib`
passes; `--features cjk` also passes; workspace clippy/fmt pass. Wave 2
integration is documented below.

## Phase 14 Wave 2 integration (Agent A)

The Wave 2 TUI is integrated on top of the merged wave-1 modules from B/F/D/E/G.

### Information architecture

* Four persistent bottom tabs: **Chat**, **Benchmark**, **System**, **Config**
  (`app::Screen`). Old Home is folded into System → Overview; Diagnostics is
  System → Diagnostics; Settings is Config. Screen changes never reset the
  conversation or KV cache.
* `App::render` builds `screens::Layout::build` from the actual framebuffer
  size, the active font cell (8x16/12x24/16x32 selection) and Agent F's
  `min_touch_target_px(width, height, dpi)`, using `layout::compute_layout`.
  Layouts are recomputed on size, font, keyboard visibility/physical keyboard,
  telemetry panel expand/collapse, split-pane and theme changes.
* Theme is threaded everywhere (`Theme::get(settings.theme)` in
  `screens::Layout::theme`); app and screens contain no `Theme::DEFAULT` reads.
  Switching theme rebuilds the conversation grid with role colours and marks a
  full present; it does not call the engine, sampler, benchmark runner or reset
  KV/history (covered by `theme_switch_repaints_and_never_touches_engine_state`).
* `crates/tui/src/screens/keyboard.rs` (Agent F) needed one minimal call-site
  edit: `render_keycaps` now reads `layout.theme` instead of `Theme::DEFAULT`
  (its tests use `Theme::get(ThemeId::PhosphorGreen)`).

### Chat

* Two-row compact perf strip (header: model/quant/backend/context/generation
  state; second row: prefill/decode/TTFT/ITL/memory/temperature or the
  honest thermal/pacing notice). Narrow landscape split columns use a compact
  two-line variant instead of truncating every field.
* Conversation uses Agent B's word-aware `TextGrid` with user prompts in
  `theme.user_prompt` (amber), assistant text in `theme.text`, neutral `meta`
  labels and errors only in `theme.error` (red).
* Streaming follows output only when the user is already at the bottom: the
  grid scroll offset is saved/restored across token writes and stable while
  reading history. Long conversations are covered by a 300-token scrollback
  test and bounded history/transcript caps.
* End-of-generation labels are neutral `[end: EOS]`, `[end: limit N]` and
  `[cancelled]`; cancel uses `Engine::last_cancel_outcome()`: `CommittedPartial`
  shows `[cancelled — kept N tokens]`, while `RolledBack` shows
  `[cancelled during prompt — not sent]` and greys/strikes the unsent user
  prompt so the transcript matches model memory. Only genuine `EngineError`
  failures render red `error: ...`.
* The toolbar above the composer has New, History and More; More holds Clear
  (tap twice) and Details (the telemetry panel). One button is Send, and Stop
  during a reply. A second tap within 400 ms of Send is not a Stop. The prompt
  box grows to four lines. "Latest" appears when the chat is scrolled up.
  The virtual keyboard is hidden when dismissed (HIDE key), or when a physical
  keyboard is active; tapping the prompt shows it again.
* Saved chats: [`phase27/CHAT-HISTORY.md`](phase27/CHAT-HISTORY.md).
* `app::telemetry_expanded` toggles the collapsible telemetry panel on Chat;
  the landscape split right column hosts the perf monitor plus telemetry.

### Commands

Composer input starting with `/` is parsed by `commands::parse` and dispatched
only through typed App/Engine interfaces: `/help` prints `HELP_TEXT`, `/stats`
and `/memory` open System Overview, `/diag` opens System Diagnostics, `/bench`
opens Benchmark, `/theme` switches presentation only, `/ctx` `/threads`
`/backend` `/temp` go through `Engine::reconfigure`, `/new` resets the engine
and clears the conversation, `/clear` requires a second `/clear` confirmation
within `CONFIRM_TIMEOUT_NS`, and `/model` lists models actually provided in
`AppConfig::models` (with one model it reports that switching is unavailable;
with multiple it selects the benchmark model while reporting that the active
chat engine model is unchanged, since `Engine` has no model-swap contract).
Unknown commands, `/shell`, `/ctx banana`, etc. report clear `CommandError`
text as warning lines; no shell or code execution exists.

### Config and reconfiguration

`Config` edits every engine field (`context_len`, `max_new_tokens`, `workers`,
`backend` index, `temperature`, `top_k`, `top_p`, `seed`) through
`Engine::reconfigure` and shows the engine's ACTIVE config from
`Engine::config()` separately from pending/desired values, plus the
`ReconfigOutcome` / `ReconfigError` message. `WouldDiscardHistory` keeps the
pending value and shows "reset required (New Conversation)"; New Conversation
resets the engine and applies the pending config. `OutOfMemory`, `Invalid`,
`ExceedsModelLimit` and `Busy` restore the previous settings and show the
rejection with "previous config kept". UI-only settings are theme, font,
telemetry refresh interval, pacing interval, large keyboard targets and
landscape split pane. Benchmark rows edit every `BenchRequest` field
(`model_name`, `backend`, context, prompt/output tokens, workers, measured
reps, warm-up runs, stop-at-EOS, UI-enabled, sampler) and feed `BenchRequest`.

### Telemetry and System

* `App::refresh_telemetry` uses Agent C's `telemetry::Sampler` at
  `settings.telemetry_refresh_ms` (default 500 ms), independently of chat
  steps. It pre-fills `InferenceMetrics` from `Engine::metrics` (with measured
  `EngineStats` fallback only for fields the engine reports), pre-fills engine
  memory fields and optional `AppConfig::memory_extra`, then calls
  `Sampler::sample(PlatformSources { pool, topology, frequency, thermal,
  memory, cooling_down }, ...)` to fill a bounded `Snapshot` and
  `[telemetry::CoreView; MAX_CORES]`. `AppConfig::memory_source` feeds live
  platform memory fields (kernel runtime, firmware reserved, framebuffer,
  heap free/total); kernel TUI mode passes C's QEMU `QemuCpuTopology` and
  `QemuMemorySource` plus the PSCI worker pool. Bounded `telemetry::History`
  rings record only measured, non-duplicate samples (decode/ITL only while
  generating; temperature and memory only when the measured value changes).
  Missing values stay `None` → `N/A`; no synthetic samples are generated.
* System → Overview is drag-scrollable (and never draws a partial row under
  the bottom nav); it shows 8 value tiles (prefill, decode compute, e2e, TTFT,
  ITL p50/p95, generated, context); four tall sparklines (six text rows per
  plot in portrait System, filling the column height in the landscape perf
  monitor) with `max`/`min` scale labels in the plot corners; empty histories
  render a single centred `N/A`; a single sample renders its value only (no
  flat line/dot); memory breakdown lines and a segmented bar only when a total
  memory is reported (otherwise "N/A"); per-core rows from `CoreView` headed
  "ENGINE WORKER ACTIVITY" with "(engine worker busy fraction = busy/(busy+wait),
  not system CPU utilisation)", per-core part/cluster/frequency/max or N/A,
  matched worker stats (busy/wait/dispatch/tasks/runs and C's
  `worker_utilisation_permille`) or N/A when the pool reports no stats for a
  CPU; thermal lines; and Diagnostics with platform/memory map/active
  config/event log. The landscape split perf monitor lays out a tiles row,
  sparklines filling the remaining height (each plot at least three cell rows
  tall where space allows), then a memory bar + compact engine-worker summary
  below only if height remains.
* Thermal honesty: temperature is `N/A` without a `ThermalSensor` reading and
  the notice says `pacing N s` for a fixed pacing interval; `cooling down (N s)`
  is used only when a real sensor has a reading. Pacing interval is a Config
  setting (`0 = off`, 5/10/30/60/120/300 s). Default is **0 s (off) on
  sensorless platforms such as QEMU** and **60 s** when a thermal sensor is
  present; the kernel rebuilds its idle `ThermalGate` with
  `App::pacing_interval_ns()` so the measured gate honours the setting.

### Dirty rectangles and rendering

`App` accumulates a small list of separate clipped dirty rectangles instead of
one union. A streaming token marks only the changed conversation grid row band,
the small perf strip and the status strip as separate presents; telemetry
refreshes mark only their own telemetry/system regions; a full render/theme/
font/layout change presents once. Overlapping rects coalesce only when they
actually overlap, never merely because they are adjacent. `render` returns
without calling `present` when no rect is dirty (`token_append_dirty_rects_...`
and `tick_never_presents_when_idle...` tests).

### Kernel wiring and QEMU

`kernel/src/tui_mode.rs` now passes `worker_pool`, `cpu_frequency`, thermal
sensor and the existing `SerialResultSink`/`RealBenchRunner`/`CoreEngine` v2
into `AppConfig`, records physical key activity with `PhysicalKeyboardState`,
and rebuilds the thermal gate with the Config pacing interval. The default
theme is Phosphor Green. `tools/qemu-tui-shot.sh` was updated only for the new
persistent bottom nav/split layout tap coordinates (tab Chat at 128,730 and
the composer Stop at 263,274 for 1024x768); it still parses keycaps from the
kernel serial `KEYCAP` lines. `BMLLM_MODEL_PATH=<shared stories15M-q4_0.gguf>
tools/qemu-tui-shot.sh` passes (Emulated/QEMU, 1024x768) and writes
`target/qemu-shots/{home,chat}.ppm`.

### Synthetic host fixtures

`cargo run -p tui --example screens` (and `--features cjk`) writes visibly
marked `SYNTHETIC FIXTURE` PPMs with the `-synthetic` suffix to
`target/tui-screens/`; they were converted losslessly with `tools/ppm2png.py`
into `docs/screenshots/phase14/host-synthetic/`:

* `chat-portrait-1080x2400-synthetic.png`
* `benchmark-portrait-1080x2400-synthetic.png`
* `system-portrait-1080x2400-synthetic.png`
* `config-portrait-1080x2400-synthetic.png`
* `chat-landscape-split-2400x1080-synthetic.png`
* `theme-{Phosphor-Green,Amber-Terminal,Monochrome,Cyberpunk}-chat-1080x2400-synthetic.png`
* `unicode-portrait-1080x2400-synthetic.png` (box drawing, punctuation,
  replacement glyph and CJK fallback without the feature)
* `unicode-cjk-portrait-1080x2400-synthetic.png` (with `--features cjk`)

These are demo fixtures only, never evidence of real inference/telemetry.

### Host verification (Wave 2 Part 1)

```
cargo fmt --all -- --check                                    # PASS
cargo clippy --workspace --all-targets -- -D warnings         # PASS
cargo clippy -p tui --all-targets --features cjk -- -D warnings # PASS
cargo test -p tui --lib                                       # 155 passed (default)
cargo test -p tui --lib --features cjk                        # 156 passed
cargo build --release --target aarch64-unknown-none -p tui    # PASS
cd kernel && cargo clippy --release -- -D warnings            # PASS
tools/verify.sh                                               # 12/12 PASS
BMLLM_MODEL_PATH=<shared stories15M-q4_0.gguf> tools/qemu-tui-shot.sh # PASS (Emulated QEMU)
```
