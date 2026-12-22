//! Buttons, labelled value tiles, thin border boxes and hit rectangles.

use super::{draw_text_in, fill, Align};
use crate::render::font::BitmapFont;
use crate::render::{intersect, Canvas, Theme};
use platform_api::Rect;

/// Button visual state; pressed state is drawn with `theme.pressed` and an
/// accent border.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ButtonState {
    #[default]
    Normal,
    Pressed,
    Disabled,
}

/// Thin 1-pixel border box filled with `theme.surface`. Returns the inner
/// content rectangle (inset by the 1-pixel border) clipped to `rect`.
pub fn thin_border_box(canvas: &mut Canvas, rect: Rect, theme: &Theme) -> Rect {
    border_box(canvas, rect, 1, Some(theme.surface), theme.border)
}

/// Border box with configurable thickness/fill. Returns the inner rectangle.
pub fn border_box(
    canvas: &mut Canvas,
    rect: Rect,
    thickness: u32,
    fill_color: Option<u32>,
    color: u32,
) -> Rect {
    if rect.w == 0 || rect.h == 0 {
        return Rect::default();
    }
    if let Some(c) = fill_color {
        fill(canvas, rect, c);
    }
    if thickness > 0 {
        canvas.rect_outline(rect, thickness, color);
    }
    let t = thickness.min(rect.w / 2).min(rect.h / 2);
    Rect {
        x: rect.x.saturating_add(t),
        y: rect.y.saturating_add(t),
        w: rect.w.saturating_sub(t.saturating_mul(2)),
        h: rect.h.saturating_sub(t.saturating_mul(2)),
    }
}

/// Draws a labelled value tile: thin border + surface fill, dim label and
/// bright value (missing/empty value renders `N/A` dimmed). Returns `rect`.
pub fn value_tile(
    canvas: &mut Canvas,
    rect: Rect,
    font: BitmapFont,
    theme: &Theme,
    label: &str,
    value: &str,
) -> Rect {
    if rect.w == 0 || rect.h == 0 {
        return rect;
    }
    let inner = thin_border_box(canvas, rect, theme);
    if inner.w == 0 || inner.h == 0 {
        return rect;
    }
    let unit = (font.height() / 16).max(1);
    let pad = unit;
    let content_x = inner.x.saturating_add(pad);
    let content_w = inner.w.saturating_sub(pad.saturating_mul(2));
    let label_rect = Rect {
        x: content_x,
        y: inner.y.saturating_add(pad),
        w: content_w,
        h: font.height(),
    };
    let show_value = if value.is_empty() { "N/A" } else { value };
    let value_dim = value.is_empty() || value == "N/A";
    let value_color = if value_dim {
        theme.text_dim
    } else {
        theme.text
    };
    let two_rows = inner.h
        >= font
            .height()
            .saturating_mul(2)
            .saturating_add(pad.saturating_mul(2));
    if two_rows {
        draw_text_in(
            canvas,
            font,
            label_rect,
            label,
            theme.text_dim,
            theme.surface,
            Align::Left,
        );
        let value_rect = Rect {
            x: content_x,
            y: label_rect.y.saturating_add(font.height()),
            w: content_w,
            h: font.height(),
        };
        draw_text_in(
            canvas,
            font,
            value_rect,
            show_value,
            value_color,
            theme.surface,
            Align::Left,
        );
    } else {
        // Single-row tile: label on the left, value right-aligned if room.
        let half = content_w / 2;
        let label_rect = Rect {
            x: content_x,
            y: inner
                .y
                .saturating_add((inner.h.saturating_sub(font.height())) / 2),
            w: half,
            h: font.height(),
        };
        draw_text_in(
            canvas,
            font,
            label_rect,
            label,
            theme.text_dim,
            theme.surface,
            Align::Left,
        );
        let value_rect = Rect {
            x: content_x.saturating_add(half),
            y: label_rect.y,
            w: content_w.saturating_sub(half),
            h: font.height(),
        };
        draw_text_in(
            canvas,
            font,
            value_rect,
            show_value,
            value_color,
            theme.surface,
            Align::Right,
        );
    }
    rect
}

/// Draws a button with normal/pressed/disabled feedback and returns its hit
/// rectangle (the clipped `rect`).
pub fn button(
    canvas: &mut Canvas,
    rect: Rect,
    font: BitmapFont,
    theme: &Theme,
    label: &str,
    state: ButtonState,
) -> Rect {
    if rect.w == 0 || rect.h == 0 {
        return Rect::default();
    }
    let (face, border, fg) = match state {
        ButtonState::Normal => (theme.surface, theme.border, theme.text),
        ButtonState::Pressed => (theme.pressed, theme.accent, theme.accent),
        ButtonState::Disabled => (theme.surface, theme.border, theme.text_dim),
    };
    let inner = border_box(canvas, rect, 1, Some(face), border);
    if inner.w > 0 && inner.h > 0 {
        let text_rect = Rect {
            x: inner.x,
            y: inner
                .y
                .saturating_add(inner.h.saturating_sub(font.height()) / 2),
            w: inner.w,
            h: font.height().min(inner.h),
        };
        draw_text_in(canvas, font, text_rect, label, fg, face, Align::Center);
    }
    rect
}

/// Point-in-rectangle hit test with checked arithmetic.
pub fn contains(rect: Rect, x: u32, y: u32) -> bool {
    let Some(x2) = rect.x.checked_add(rect.w) else {
        return false;
    };
    let Some(y2) = rect.y.checked_add(rect.h) else {
        return false;
    };
    x >= rect.x && x < x2 && y >= rect.y && y < y2
}

/// Clips `rect` to `bounds` (helper for callers registering hit regions).
pub fn clipped_hit_rect(rect: Rect, bounds: Rect) -> Option<Rect> {
    intersect(rect, bounds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ThemeId;
    use crate::widgets::{mem_canvas, pixel_at};
    use alloc::vec;

    #[test]
    fn button_pressed_state_and_hit_rect() {
        let theme = Theme::get(ThemeId::PhosphorGreen);
        let mut pixels = vec![0u8; 120 * 48 * 4];
        let rect = Rect {
            x: 4,
            y: 4,
            w: 100,
            h: 32,
        };
        {
            let mut c = mem_canvas(&mut pixels, 120, 48);
            let hit = button(
                &mut c,
                rect,
                BitmapFont::Spleen8x16,
                &theme,
                "Send",
                ButtonState::Pressed,
            );
            assert_eq!(hit, rect);
            assert!(contains(hit, 50, 20));
            assert!(!contains(hit, 3, 20));
            assert!(!contains(hit, 104, 20));
        }
        assert_eq!(pixel_at(&pixels, 120, 4, 4), theme.accent);
        assert_eq!(pixel_at(&pixels, 120, 10, 10), theme.pressed);
        {
            let mut c = mem_canvas(&mut pixels, 120, 48);
            button(
                &mut c,
                rect,
                BitmapFont::Spleen8x16,
                &theme,
                "Send",
                ButtonState::Normal,
            );
            let empty = button(
                &mut c,
                Rect {
                    x: 0,
                    y: 0,
                    w: 0,
                    h: 0,
                },
                BitmapFont::Spleen8x16,
                &theme,
                "x",
                ButtonState::Normal,
            );
            assert_eq!(empty, Rect::default());
        }
        assert_eq!(pixel_at(&pixels, 120, 10, 10), theme.surface);
        {
            let mut c = mem_canvas(&mut pixels, 120, 48);
            button(
                &mut c,
                rect,
                BitmapFont::Spleen8x16,
                &theme,
                "Send",
                ButtonState::Disabled,
            );
        }
        assert_eq!(pixel_at(&pixels, 120, 10, 10), theme.surface);
    }

    #[test]
    fn thin_border_box_draws_edges_and_inner_rect() {
        let theme = Theme::get(ThemeId::Cyberpunk);
        let mut pixels = vec![0u8; 40 * 20 * 4];
        let rect = Rect {
            x: 2,
            y: 2,
            w: 30,
            h: 14,
        };
        let inner;
        let zero;
        {
            let mut c = mem_canvas(&mut pixels, 40, 20);
            inner = thin_border_box(&mut c, rect, &theme);
            zero = thin_border_box(
                &mut c,
                Rect {
                    x: 0,
                    y: 0,
                    w: 0,
                    h: 0,
                },
                &theme,
            );
        }
        assert_eq!(
            inner,
            Rect {
                x: 3,
                y: 3,
                w: 28,
                h: 12
            }
        );
        assert_eq!(pixel_at(&pixels, 40, 2, 2), theme.border);
        assert_eq!(pixel_at(&pixels, 40, 31, 15), theme.border);
        assert_eq!(pixel_at(&pixels, 40, 10, 10), theme.surface);
        assert_eq!(zero, Rect::default());
    }

    #[test]
    fn value_tile_handles_missing_and_extreme_labels() {
        let theme = Theme::get(ThemeId::AmberTerminal);
        let mut pixels = vec![0u8; 160 * 80 * 4];
        let rect = Rect {
            x: 0,
            y: 0,
            w: 150,
            h: 60,
        };
        {
            let mut c = mem_canvas(&mut pixels, 160, 80);
            value_tile(
                &mut c,
                rect,
                BitmapFont::Spleen16x32,
                &theme,
                "decode tok/s",
                "",
            );
        }
        // Tile border and surface present; N/A text drawn in dim colour.
        assert_eq!(pixel_at(&pixels, 160, 0, 0), theme.border);
        assert_eq!(pixel_at(&pixels, 160, 20, 20), theme.surface);
        let dim_pixels = (0..60)
            .flat_map(|y| (0..150).map(move |x| (x, y)))
            .filter(|&(x, y)| pixel_at(&pixels, 160, x, y) == theme.text_dim)
            .count();
        assert!(dim_pixels > 0);
        {
            // Single-row tile and tiny/zero rects never panic.
            let mut c = mem_canvas(&mut pixels, 160, 80);
            value_tile(
                &mut c,
                Rect {
                    x: 0,
                    y: 60,
                    w: 150,
                    h: 18,
                },
                BitmapFont::Spleen8x16,
                &theme,
                "very long label that is clipped",
                "1234567890123456789012345",
            );
            value_tile(
                &mut c,
                Rect {
                    x: 0,
                    y: 0,
                    w: 0,
                    h: 0,
                },
                BitmapFont::Spleen8x16,
                &theme,
                "l",
                "v",
            );
        }
    }
}
