//! Stage-1 "paint" boot for alioth: the first thing the phone runs.
//!
//! With the MMU off, all data accesses are Device-nGnRnE (non-cacheable,
//! strongly ordered), so writes reach DRAM directly without any cache
//! maintenance; this path therefore performs no `dc cvac`/`dsb ish` cache
//! clean of its own (only a final `dsb sy`). Only the two documented writable
//! ranges are touched, with explicit bounds assertions:
//! * continuous-splash framebuffer `[0x9c00_0000, 0x9c00_0000 + 0x0230_0000)`
//! * ramoops console zone `[0xb000_0000, 0xb000_0000 + 4 MiB)`
//!
//! No GIC, timer interrupts, PSCI, secondaries, watchdog writes or other MMIO.

use core::fmt;

use platform_api::{FramebufferInfo, Rect};
use tui::render::{BitmapFont, Canvas};

use crate::board::{
    framebuffer_format, CONT_SPLASH_BASE, CONT_SPLASH_SIZE, FB_HEIGHT, FB_STRIDE_BYTES, FB_WIDTH,
};
use crate::facts::{capture, Stage1Facts};
use crate::ramoops::{RamoopsLog, RAMOOPS_BASE, RAMOOPS_CONSOLE_SIZE, RAMOOPS_SIZE};

/// One 1080x2400 frame at stride 4320 bytes (4 B/px): 10,368,000 bytes.
const FB_FRAME_BYTES: usize = FB_STRIDE_BYTES as usize * FB_HEIGHT as usize;

/// Stack buffer for drawing/formatting one line without heap allocation.
struct LineBuf<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> LineBuf<N> {
    const fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("...")
    }
}

impl<const N: usize> fmt::Write for LineBuf<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for &b in s.as_bytes() {
            if self.len >= N {
                break;
            }
            if b.is_ascii() {
                self.bytes[self.len] = b;
                self.len += 1;
            } else {
                self.bytes[self.len] = b'?';
                self.len += 1;
            }
        }
        Ok(())
    }
}

fn format_line<const N: usize>(args: fmt::Arguments<'_>) -> LineBuf<N> {
    use fmt::Write;
    let mut buf = LineBuf::<N>::new();
    let _ = buf.write_fmt(args);
    buf
}

fn draw_line(
    canvas: &mut Canvas<'_>,
    font: BitmapFont,
    x: u32,
    y: u32,
    text: &str,
    fg: u32,
    bg: u32,
) {
    canvas.blit_text(font, x, y, text, fg, bg);
}

const _: () = assert!(FB_WIDTH == 1080 && FB_HEIGHT == 2400 && FB_STRIDE_BYTES == 4320);
const _: () = assert!(FB_FRAME_BYTES <= CONT_SPLASH_SIZE as usize);
const _: () = assert!(RAMOOPS_CONSOLE_SIZE <= RAMOOPS_SIZE);

/// Asserts the framebuffer frame stays inside the continuous-splash region.
fn assert_fb_bounds() {
    assert!(FB_FRAME_BYTES <= CONT_SPLASH_SIZE as usize);
    assert!(CONT_SPLASH_BASE + FB_FRAME_BYTES as u64 <= CONT_SPLASH_BASE + CONT_SPLASH_SIZE);
}

/// Asserts the ramoops console zone stays inside the 4 MiB ramoops region.
fn assert_ramoops_bounds(len: usize) {
    assert!(len <= RAMOOPS_CONSOLE_SIZE);
    assert!(RAMOOPS_BASE + len as u64 <= RAMOOPS_BASE + RAMOOPS_SIZE as u64);
}

fn format_el(el: u64) -> &'static str {
    match el {
        1 => "EL1",
        2 => "EL2",
        3 => "EL3",
        _ => "EL0/other",
    }
}

fn board_source(facts: &Stage1Facts) -> &'static str {
    if facts.dtb_parsed && facts.board_match {
        "DTB verified alioth/kona; constants match"
    } else if facts.dtb_magic_ok && facts.dtb_parsed {
        "DTB valid FDT but not alioth; built-in constants"
    } else {
        "built-in constants (no valid alioth FDT)"
    }
}

fn write_facts_to_ramoops(facts: &Stage1Facts) -> u32 {
    // SAFETY: `RAMOOPS_BASE..+RAMOOPS_CONSOLE_SIZE` is the reserved ramoops
    // console zone; stage 1 has the MMU off (non-cacheable Device accesses), so
    // this constructor disables cache maintenance.
    let mut log = unsafe { RamoopsLog::new_direct(RAMOOPS_BASE as usize, RAMOOPS_CONSOLE_SIZE) }
        .expect("ramoops console zone larger than its header");
    let preserved = log.open();
    let _ = log.write_fmt(format_args!(
        "\nBMLLM alioth stage1: start=0 existing_record_preserved={}\n",
        preserved
    ));
    let _ = log.write_fmt(format_args!(
        "BMLLM alioth stage1 facts: CurrentEL=0x{:x} ({}) x0=0x{:x} MIDR=0x{:016x} CNTFRQ={} Hz\n",
        facts.current_el,
        format_el(facts.current_el),
        facts.x0,
        facts.midr,
        facts.cntfrq
    ));
    let _ = log.write_fmt(format_args!(
            "BMLLM alioth stage1 dtb: magic=0x{:08x} magic_ok={} parsed={} board_match={} model=\"{}\" compatible=\"{}\"\n",
            facts.dtb_magic,
            facts.dtb_magic_ok,
            facts.dtb_parsed,
            facts.board_match,
            facts.model.as_str(),
            facts.compatible.as_str()
        ),
    );
    let _ = log.write_fmt(format_args!(
            "BMLLM alioth stage1 screen: painted 1080x2400 stride=4320 format={:?} source={} mode=RAM-only fastboot boot\n",
            framebuffer_format(),
            board_source(facts)
        ),
    );
    let _ = log.write_fmt(format_args!(
            "BMLLM alioth stage1 idle: WFE loop; GIC/timer/PSCI/secondaries/watchdog untouched (unless stage2 switch on)\n",
        ),
    );
    assert_ramoops_bounds(log.length() as usize);
    log.length()
}

/// Paints the full-screen test pattern and facts to the continuous-splash
/// framebuffer. The panel is already scanning out at ABL handoff.
fn paint_framebuffer(facts: &Stage1Facts) {
    assert_fb_bounds();
    let info = FramebufferInfo {
        width: FB_WIDTH,
        height: FB_HEIGHT,
        stride_bytes: FB_STRIDE_BYTES,
        format: framebuffer_format(),
    };
    // SAFETY: MMU is off and the framebuffer physical range
    // `CONT_SPLASH_BASE..+FB_FRAME_BYTES` lies inside the reserved
    // continuous-splash region (`assert_fb_bounds`). We own the scanout buffer
    // exclusively during stage 1; writes are volatile-style Device accesses
    // through the raw slice (no cacheable mapping exists yet).
    let pixels = unsafe {
        core::slice::from_raw_parts_mut(CONT_SPLASH_BASE as usize as *mut u8, FB_FRAME_BYTES)
    };
    let mut canvas = Canvas::new(pixels, info);

    // Background and header.
    canvas.fill_rect(
        Rect {
            x: 0,
            y: 0,
            w: FB_WIDTH,
            h: FB_HEIGHT,
        },
        0x000000,
    );
    draw_line(
        &mut canvas,
        BitmapFont::Spleen16x32,
        24,
        20,
        "BMLLM ALIOTH STAGE 1",
        0x00FF00,
        0x000000,
    );
    draw_line(
        &mut canvas,
        BitmapFont::Spleen12x24,
        24,
        64,
        "RAM-ONLY fastboot boot diagnostic screen (not a device capture)",
        0xFFFFFF,
        0x000000,
    );

    // Colour bars, each labelled with its intended colour name so channel
    // order (XRGB vs XBGR bytes) is readable from a photo either way.
    let bars: [(u32, u32, &str); 8] = [
        (0xFF0000, 0xFFFFFF, "RED    #FF0000  (intended: RED)"),
        (0x00FF00, 0x000000, "GREEN  #00FF00  (intended: GREEN)"),
        (0x0000FF, 0xFFFFFF, "BLUE   #0000FF  (intended: BLUE)"),
        (0xFFFFFF, 0x000000, "WHITE  #FFFFFF  (intended: WHITE)"),
        (0xFFFF00, 0x000000, "YELLOW #FFFF00  (intended: YELLOW)"),
        (0x00FFFF, 0x000000, "CYAN   #00FFFF  (intended: CYAN)"),
        (0xFF00FF, 0x000000, "MAGENTA #FF00FF (intended: MAGENTA)"),
        (0xFF8000, 0x000000, "ORANGE #FF8000  (intended: ORANGE)"),
    ];
    let bar_y0 = 100u32;
    let bar_h = 112u32;
    for (i, (rgb, label_fg, label)) in bars.iter().enumerate() {
        let y = bar_y0 + i as u32 * bar_h;
        canvas.fill_rect(
            Rect {
                x: 0,
                y,
                w: FB_WIDTH,
                h: bar_h,
            },
            *rgb,
        );
        draw_line(
            &mut canvas,
            BitmapFont::Spleen16x32,
            24,
            y + 40,
            label,
            *label_fg,
            *rgb,
        );
    }

    // Facts text block below the bars.
    let mut y = bar_y0 + bars.len() as u32 * bar_h + 16;
    let fg = 0xFFFFFFu32;
    let bg = 0x000000u32;
    let accent = 0xFFFF00u32;
    let font = BitmapFont::Spleen16x32;
    let line_h = 34u32;
    let mut emit = |canvas: &mut Canvas<'_>, text: &str, color: u32| {
        draw_line(canvas, font, 24, y, text, color, bg);
        y = y.saturating_add(line_h);
    };

    emit(
        &mut canvas,
        "FACTS RECORDED BEFORE ANY RISKY ACTION:",
        accent,
    );
    let l = format_line::<160>(format_args!(
        "CurrentEL = 0x{:x} ({})",
        facts.current_el,
        format_el(facts.current_el)
    ));
    emit(&mut canvas, l.as_str(), fg);
    let l = format_line::<160>(format_args!("x0 (DTB ptr) = 0x{:016x}", facts.x0));
    emit(&mut canvas, l.as_str(), fg);
    let l = format_line::<160>(format_args!(
        "MIDR_EL1 = 0x{:016x} (impl=0x{:02x} part=0x{:03x})",
        facts.midr,
        (facts.midr >> 24) & 0xff,
        (facts.midr >> 4) & 0xfff
    ));
    emit(&mut canvas, l.as_str(), fg);
    let l = format_line::<160>(format_args!("CNTFRQ_EL0 = {} Hz", facts.cntfrq));
    emit(&mut canvas, l.as_str(), fg);
    let l = format_line::<160>(format_args!(
        "DTB magic = 0x{:08x} (valid FDT: {})",
        facts.dtb_magic, facts.dtb_magic_ok
    ));
    emit(&mut canvas, l.as_str(), fg);
    let l = format_line::<160>(format_args!(
        "DTB parsed: {}   board match alioth/kona: {}",
        facts.dtb_parsed, facts.board_match
    ));
    emit(&mut canvas, l.as_str(), fg);
    let l = format_line::<160>(format_args!("DTB model: \"{}\"", facts.model.as_str()));
    emit(&mut canvas, l.as_str(), fg);
    let l = format_line::<160>(format_args!(
        "DTB compatible: \"{}\"",
        facts.compatible.as_str()
    ));
    emit(&mut canvas, l.as_str(), fg);
    let l = format_line::<160>(format_args!("Geometry source: {}", board_source(facts)));
    emit(&mut canvas, l.as_str(), accent);
    let l = format_line::<160>(format_args!(
        "Panel 1080x2400 stride 4320 format {:?}",
        framebuffer_format()
    ));
    emit(&mut canvas, l.as_str(), fg);
    emit(
        &mut canvas,
        "Color bars labelled above: RED GREEN BLUE WHITE",
        0xFFFFFF,
    );
    emit(
        &mut canvas,
        "YELLOW CYAN MAGENTA ORANGE. If RED looks BLUE",
        0xFFFFFF,
    );
    emit(
        &mut canvas,
        "the panel bytes are XBGR (report this in photo).",
        0xFFFFFF,
    );
    let l = format_line::<160>(format_args!(
        "Ramoops DBGC record appended at 0x{:x}",
        RAMOOPS_BASE
    ));
    emit(&mut canvas, l.as_str(), fg);
    emit(
        &mut canvas,
        "No GIC, timer IRQ, PSCI, SMP or watchdog access.",
        0x00FF00,
    );
    emit(
        &mut canvas,
        "Holding in WFE loop; hold Power 10-15 s to reset.",
        0x00FF00,
    );

    // Boot arguments as received in /chosen/bootargs (first lines) and the
    // stage-2 decision, so a missing `bmllm.stage=2` is visible on screen.
    y = y.saturating_add(line_h / 2);
    let mut emit = |canvas: &mut Canvas<'_>, text: &str, color: u32| {
        draw_line(canvas, font, 24, y, text, color, bg);
        y = y.saturating_add(line_h);
    };
    let requested = crate::facts::stage2_requested(facts);
    let l = format_line::<160>(format_args!(
        "stage 2 requested (bmllm.stage=2): {}",
        if requested { "YES" } else { "no" }
    ));
    emit(
        &mut canvas,
        l.as_str(),
        if requested { 0x00FFFF } else { accent },
    );
    match facts.bootargs.as_ref() {
        None => emit(&mut canvas, "bootargs: <none in /chosen>", fg),
        Some(args) => {
            let text = args.as_str();
            let l = format_line::<160>(format_args!("bootargs ({} bytes):", text.len()));
            emit(&mut canvas, l.as_str(), fg);
            let mut rest = text;
            for _ in 0..BOOTARGS_LINES {
                if rest.is_empty() {
                    break;
                }
                let mut cut = rest.len().min(BOOTARGS_COLS);
                while !rest.is_char_boundary(cut) {
                    cut -= 1;
                }
                emit(&mut canvas, &rest[..cut], 0xA0A0A0);
                rest = &rest[cut..];
            }
        }
    }
}

/// Lines and columns of `/chosen/bootargs` shown by stage 1.
const BOOTARGS_LINES: usize = 4;
const BOOTARGS_COLS: usize = 64;
/// Top of the stage-2 progress band (below the stage-1 facts and bootargs).
const STATUS_Y0: u32 = 1960;
const STATUS_LINE_H: u32 = 34;
const STATUS_ROWS: u32 = 12;

/// Draws one stage-2 progress line in the band at the bottom of the screen,
/// directly into the framebuffer (same physical range as stage 1). Valid with
/// the MMU off and after `mmu::init` (identity map, framebuffer Normal-NC),
/// so a stage-2 failure or hang before the screen console exists still
/// names its step. Rows outside the band are ignored.
pub fn status(row: u32, text: &str, color: u32) {
    if row >= STATUS_ROWS {
        return;
    }
    assert_fb_bounds();
    let info = FramebufferInfo {
        width: FB_WIDTH,
        height: FB_HEIGHT,
        stride_bytes: FB_STRIDE_BYTES,
        format: framebuffer_format(),
    };
    // SAFETY: same range and justification as `paint_framebuffer`: the
    // continuous-splash framebuffer `CONT_SPLASH_BASE..+FB_FRAME_BYTES`
    // (bounds asserted), owned exclusively by this kernel, accessed with the
    // MMU off (Device) or through the stage-2 identity Normal-NC mapping.
    // Only one CPU runs at this point (secondaries are not started).
    let pixels = unsafe {
        core::slice::from_raw_parts_mut(CONT_SPLASH_BASE as usize as *mut u8, FB_FRAME_BYTES)
    };
    let mut canvas = Canvas::new(pixels, info);
    let y = STATUS_Y0 + row * STATUS_LINE_H;
    canvas.fill_rect(
        Rect {
            x: 0,
            y,
            w: FB_WIDTH,
            h: STATUS_LINE_H,
        },
        0x000000,
    );
    draw_line(
        &mut canvas,
        BitmapFont::Spleen16x32,
        24,
        y,
        text,
        color,
        0x000000,
    );
}

/// Formats and draws a stage-2 progress line (see [`status`]).
pub fn status_fmt(row: u32, color: u32, args: fmt::Arguments<'_>) {
    let l = format_line::<160>(args);
    status(row, l.as_str(), color);
}

/// Runs the stage-1 sequence: record facts, check DTB, paint framebuffer,
/// append ramoops console record, then return the facts for the stage-2
/// decision. Does not idle (caller decides stage 2 vs WFE loop).
pub fn run(dtb: usize) -> Stage1Facts {
    let facts = capture(dtb);
    paint_framebuffer(&facts);
    let _ = write_facts_to_ramoops(&facts);
    // Ensure the framebuffer/ramoops stores are complete before idling.
    // SAFETY: DSB SY is a memory barrier; no cache maintenance is needed with
    // the MMU off because the accesses are Device-nGnRnE.
    unsafe {
        core::arch::asm!("dsb sy", options(nostack));
        core::arch::asm!("isb", options(nostack));
    }
    facts
}

/// Parks the boot core forever in a WFE loop (no interrupts armed).
pub fn idle_forever() -> ! {
    loop {
        // SAFETY: WFE waits for an event/interrupt; DAIF is masked and no
        // interrupts are routed to this core in stage 1.
        unsafe {
            core::arch::asm!("wfe", options(nostack));
        }
    }
}
