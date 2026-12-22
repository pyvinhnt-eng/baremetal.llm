//! Reusable, allocation-free telemetry and control widgets for the TUI.
//!
//! All widgets are `no_std`, use integer arithmetic only and avoid per-frame
//! heap allocation. Coordinates are framebuffer pixels; drawing is clipped to
//! the canvas clip and the widget rect.

pub mod bars;
pub mod controls;
pub mod sparkline;

pub use bars::{horizontal_bar, horizontal_bar_colored, progress_bar, segmented_bar, BarSegment};
pub use controls::{border_box, button, contains, thin_border_box, value_tile, ButtonState};
pub use sparkline::{sparkline, sparkline_with, SparkSample, SparklineMode, SparklineOptions};

use crate::render::font::{self, BitmapFont};
use crate::render::{intersect, Canvas};

pub(crate) enum Align {
    Left,
    Center,
    Right,
}

/// Draws a single line of text inside `rect`, clipped to `rect` and the
/// current canvas clip, without allocating. Returns true if anything drawn.
pub(crate) fn draw_text_in(
    canvas: &mut Canvas,
    font: BitmapFont,
    rect: platform_api::Rect,
    text: &str,
    fg: u32,
    bg: u32,
    align: Align,
) -> bool {
    if rect.w < font.width() || rect.h == 0 {
        return false;
    }
    let old_clip = canvas.clip();
    let Some(new_clip) = intersect(old_clip, rect) else {
        return false;
    };
    canvas.set_clip(new_clip);
    let cell_w = font.width();
    let max_cells = (rect.w / cell_w) as usize;
    let mut total_cells = 0usize;
    for ch in text.chars() {
        if font::is_zero_width(ch) {
            continue;
        }
        let c = font::char_cells(ch);
        if total_cells + c > max_cells {
            break;
        }
        total_cells += c;
    }
    let total_w = (total_cells as u32).saturating_mul(cell_w);
    let mut x = match align {
        Align::Left => rect.x,
        Align::Center => rect.x.saturating_add(rect.w.saturating_sub(total_w) / 2),
        Align::Right => rect.x.saturating_add(rect.w.saturating_sub(total_w)),
    };
    let mut used = 0usize;
    let mut drew = false;
    for ch in text.chars() {
        if font::is_zero_width(ch) {
            continue;
        }
        let c = font::char_cells(ch);
        if used + c > max_cells {
            break;
        }
        canvas.blit_glyph(font, x, rect.y, ch, fg, bg);
        x = x.saturating_add(cell_w.saturating_mul(c as u32));
        used += c;
        drew = true;
    }
    canvas.set_clip(old_clip);
    drew
}

/// Fills `rect` with `color` if it has non-zero area. Returns Canvas result.
pub(crate) fn fill(canvas: &mut Canvas, rect: platform_api::Rect, color: u32) -> bool {
    if rect.w == 0 || rect.h == 0 {
        false
    } else {
        canvas.fill_rect(rect, color)
    }
}

#[cfg(test)]
pub(crate) fn mem_canvas(pixels: &mut [u8], w: u32, h: u32) -> Canvas<'_> {
    Canvas::new(
        pixels,
        platform_api::FramebufferInfo {
            width: w,
            height: h,
            stride_bytes: w * 4,
            format: platform_api::PixelFormat::Xrgb8888,
        },
    )
}

#[cfg(test)]
pub(crate) fn pixel_at(pixels: &[u8], w: u32, x: u32, y: u32) -> u32 {
    let i = ((y * w + x) * 4) as usize;
    // Xrgb8888 bytes are B,G,R,X.
    ((pixels[i + 2] as u32) << 16) | ((pixels[i + 1] as u32) << 8) | pixels[i] as u32
}
