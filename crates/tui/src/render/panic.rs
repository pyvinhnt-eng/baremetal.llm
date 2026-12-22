//! Allocation-free panic screen.
//!
//! Draws directly over a [`Framebuffer`] without allocating or using any
//! allocator-backed type, so it is safe to call from a panic handler.

use super::canvas::Canvas;
use super::font::BitmapFont;
use super::{Theme, ThemeId};
use platform_api::{Framebuffer, Rect};

fn draw_wrapped(
    canvas: &mut Canvas,
    font: BitmapFont,
    origin: (u32, u32),
    max_cells: (u32, u32),
    colors: (u32, u32),
    text: &str,
) {
    let (cols, max_rows) = max_cells;
    let (fg, bg) = colors;
    let mut col = 0u32;
    let mut row = 0u32;
    let fw = font.width();
    let fh = font.height();
    for ch in text.chars() {
        if row >= max_rows {
            break;
        }
        match ch {
            '\n' => {
                row += 1;
                col = 0;
            }
            '\r' => {}
            _ => {
                if super::font::is_zero_width(ch) {
                    continue;
                }
                let cells = super::font::char_cells(ch).max(1) as u32;
                if col + cells > cols {
                    row += 1;
                    col = 0;
                    if row >= max_rows {
                        break;
                    }
                }
                let x = origin.0.saturating_add(col.saturating_mul(fw));
                let y = origin.1.saturating_add(row.saturating_mul(fh));
                canvas.blit_glyph(font, x, y, ch, fg, bg);
                col += cells;
            }
        }
    }
}

/// Renders a panic message using no allocation. Any space left over is filled
/// with the theme background; the message is clipped to the framebuffer.
pub fn panic_screen(fb: &mut dyn Framebuffer, msg: &str) {
    let info = fb.info();
    let theme = Theme::get(ThemeId::PhosphorGreen);
    let font = if info.width >= 16 * 20 && info.height >= 32 * 8 {
        BitmapFont::Spleen16x32
    } else {
        BitmapFont::Spleen8x16
    };
    let fw = font.width();
    let fh = font.height();
    let cols = (info.width / fw).max(1);
    let rows = (info.height / fh).max(1);

    {
        let pixels = fb.pixels_mut();
        let mut canvas = Canvas::new(pixels, info);
        canvas.fill_rect(
            Rect {
                x: 0,
                y: 0,
                w: info.width,
                h: info.height,
            },
            theme.background,
        );
        let title_rows = 2u32.min(rows);
        draw_wrapped(
            &mut canvas,
            font,
            (0, 0),
            (cols, title_rows),
            (0xFFFFFF, theme.error),
            "PANIC",
        );
        let body_y = title_rows.saturating_mul(fh);
        let remaining = rows.saturating_sub(title_rows);
        if remaining > 0 {
            draw_wrapped(
                &mut canvas,
                font,
                (0, body_y),
                (cols, remaining.saturating_sub(1)),
                (theme.error, theme.background),
                msg,
            );
            if remaining >= 2 {
                let y = rows.saturating_sub(1).saturating_mul(fh);
                draw_wrapped(
                    &mut canvas,
                    font,
                    (0, y),
                    (cols, 1),
                    (theme.dim, theme.background),
                    "SYSTEM HALTED",
                );
            }
        }
    }
    fb.present(Rect {
        x: 0,
        y: 0,
        w: info.width,
        h: info.height,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use platform_api::{FramebufferInfo, PixelFormat, Rect};

    struct MemFb {
        info: FramebufferInfo,
        buf: alloc::vec::Vec<u8>,
        presents: usize,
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

    fn mem_fb(w: u32, h: u32) -> MemFb {
        let info = FramebufferInfo {
            width: w,
            height: h,
            stride_bytes: w * 4,
            format: PixelFormat::Xrgb8888,
        };
        MemFb {
            info,
            buf: alloc::vec![0u8; (w * h * 4) as usize],
            presents: 0,
        }
    }

    #[test]
    fn panic_screen_draws_without_panicking_on_any_size() {
        for (w, h) in [(320, 240), (1080, 2400), (16, 16), (1, 1), (0, 0)] {
            let mut fb = mem_fb(w.max(1), h.max(1));
            panic_screen(&mut fb, "something went wrong\nsecond line");
            assert_eq!(fb.presents, 1);
            assert!(fb.buf.iter().any(|&b| b != 0));
        }
    }

    #[test]
    fn panic_screen_handles_long_messages_and_invalid_stride() {
        let mut fb = mem_fb(64, 48);
        fb.info.stride_bytes = 8; // malformed stride, must not panic
        panic_screen(
            &mut fb,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        );
        assert_eq!(fb.presents, 1);
    }
}
