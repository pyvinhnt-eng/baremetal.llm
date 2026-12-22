//! Virtual keyboard rendering and accessibility presentation.
//!
//! Layout and hit testing live in `crate::input::keyboard::VirtualKeyboard`;
//! `KeyCap` is the contract with the input layer. `render_keycaps` draws each
//! cap inside the exact `KeyCap::rect` that hit testing uses. Active caps
//! (engaged Shift/Caps Lock, or the currently pressed key) are rendered with
//! high-contrast inversion and a thicker outline, so state is never conveyed
//! by colour alone.
//!
//! Touch-target sizing is re-exported here for the layout owner:
//! `min_touch_target_px`, `keyboard_min_target_px`, `large_targets_for_font`
//! and `KeyboardConfig`.

use super::{draw_text, Layout};
use crate::input::KeyCap;
use crate::render::Canvas;
use alloc::vec::Vec;
use platform_api::Rect;

pub use crate::input::keyboard::{
    keyboard_min_target_px, large_targets_for_font, min_touch_target_px, KeyboardConfig,
};

const ROWS: [&[(&str, f32)]; 4] = [
    &[
        ("q", 1.0),
        ("w", 1.0),
        ("e", 1.0),
        ("r", 1.0),
        ("t", 1.0),
        ("y", 1.0),
        ("u", 1.0),
        ("i", 1.0),
        ("o", 1.0),
        ("p", 1.0),
    ],
    &[
        ("a", 1.0),
        ("s", 1.0),
        ("d", 1.0),
        ("f", 1.0),
        ("g", 1.0),
        ("h", 1.0),
        ("j", 1.0),
        ("k", 1.0),
        ("l", 1.0),
    ],
    &[
        ("SHIFT", 1.5),
        ("z", 1.0),
        ("x", 1.0),
        ("c", 1.0),
        ("v", 1.0),
        ("b", 1.0),
        ("n", 1.0),
        ("m", 1.0),
        ("DEL", 1.5),
    ],
    &[("?123", 1.5), ("SPACE", 5.0), ("ENTER", 2.0)],
];

/// Builds the stub QWERTY key caps inside `rect` (the keyboard area).
pub fn stub_keycaps(layout: &Layout, rect: Rect) -> Vec<KeyCap> {
    let gap = (layout.font_h / 8).max(2);
    let margin = gap;
    let total_rows = ROWS.len() as u32;
    let usable_h = rect
        .h
        .saturating_sub(gap.saturating_mul(total_rows + 1))
        .max(total_rows);
    let key_h = (usable_h / total_rows).max(1);
    let mut caps = Vec::new();
    for (row_idx, row) in ROWS.iter().enumerate() {
        let n = row.len() as u32;
        let usable_w = rect.w.saturating_sub(
            margin
                .saturating_mul(2)
                .saturating_add(gap.saturating_mul(n.saturating_sub(1))),
        );
        let total_weight: f32 = row.iter().map(|(_, w)| *w).sum();
        let y = rect
            .y
            .saturating_add(gap)
            .saturating_add((row_idx as u32).saturating_mul(key_h + gap));
        if y.saturating_add(key_h) > rect.y.saturating_add(rect.h) {
            break;
        }
        let mut x = rect.x.saturating_add(margin);
        for (label, weight) in row.iter() {
            let w = ((usable_w as f32) * (*weight / total_weight)) as u32;
            let w = w.max(1);
            caps.push(KeyCap {
                rect: Rect { x, y, w, h: key_h },
                label,
                active: false,
            });
            x = x.saturating_add(w).saturating_add(gap);
        }
    }
    caps
}

/// Draws the supplied key caps into the keyboard region.
///
/// Each key is drawn inside its `KeyCap::rect` (the same rectangle used by
/// `VirtualKeyboard::hit`). Active caps use inverted colours and a thicker
/// border; normal caps use the background fill, foreground label and a dim
/// single outline. The outline is drawn after the label so glyph background
/// cells cannot erase the border.
pub fn render_keycaps(app_keycaps: &[KeyCap], canvas: &mut Canvas, layout: &Layout) {
    let theme = layout.theme;
    let base_thickness = (layout.font_h / 16).max(1);
    for cap in app_keycaps {
        let (bg, fg, border, thickness) = if cap.active {
            (
                theme.accent,
                theme.background,
                theme.foreground,
                base_thickness.saturating_mul(2).max(2),
            )
        } else {
            (
                theme.background,
                theme.foreground,
                theme.dim,
                base_thickness,
            )
        };
        canvas.fill_rect(cap.rect, bg);
        let chars = cap.label.chars().count() as u32;
        let text_w = chars.saturating_mul(layout.font_w);
        let max_cols = (cap.rect.w / layout.font_w).max(1);
        let x = if cap.rect.w > text_w {
            cap.rect.x.saturating_add((cap.rect.w - text_w) / 2)
        } else {
            cap.rect.x
        };
        let y = if cap.rect.h > layout.font_h {
            cap.rect.y.saturating_add((cap.rect.h - layout.font_h) / 2)
        } else {
            cap.rect.y
        };
        draw_text(
            canvas,
            layout,
            (x, y),
            max_cols.min(chars),
            cap.label,
            fg,
            bg,
        );
        canvas.rect_outline(cap.rect, thickness, border);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::FontChoice;
    use crate::render::{Theme, ThemeId};
    use alloc::vec;
    use platform_api::{FramebufferInfo, PixelFormat};

    #[test]
    fn stub_keycaps_fit_inside_keyboard_rect() {
        for (w, h) in [(1080u32, 2400u32), (1024, 768), (320, 240)] {
            let info = FramebufferInfo {
                width: w,
                height: h,
                stride_bytes: w * 4,
                format: PixelFormat::Xrgb8888,
            };
            let layout = Layout::new(info, FontChoice::Auto);
            let kb = Rect {
                x: 0,
                y: h.saturating_sub(layout.status.h)
                    .saturating_sub(layout.font_h * 4),
                w,
                h: layout.font_h * 4,
            };
            let caps = stub_keycaps(&layout, kb);
            assert!(!caps.is_empty());
            for cap in caps {
                assert!(cap.rect.x + cap.rect.w <= w);
                assert!(cap.rect.y + cap.rect.h <= h);
                assert!(cap.rect.w > 0 && cap.rect.h > 0);
            }
        }
    }

    fn pixel(buf: &[u8], info: FramebufferInfo, x: u32, y: u32) -> u32 {
        let i = (y * info.stride_bytes + x * 4) as usize;
        let b = buf[i] as u32;
        let g = buf[i + 1] as u32;
        let r = buf[i + 2] as u32;
        (r << 16) | (g << 8) | b
    }

    #[test]
    fn render_keycaps_uses_cap_rect_and_active_state_is_not_colour_only() {
        let info = FramebufferInfo {
            width: 120,
            height: 70,
            stride_bytes: 120 * 4,
            format: PixelFormat::Xrgb8888,
        };
        let layout = Layout::new(info, FontChoice::Small);
        let cap = KeyCap {
            rect: Rect {
                x: 10,
                y: 10,
                w: 80,
                h: 48,
            },
            label: "A",
            active: false,
        };
        let theme = layout.theme;
        let mut normal = vec![0u8; (info.stride_bytes * info.height) as usize];
        {
            let mut canvas = Canvas::new(&mut normal, info);
            render_keycaps(&[cap], &mut canvas, &layout);
        }
        let active_cap = KeyCap {
            active: true,
            ..cap
        };
        let mut active = vec![0u8; (info.stride_bytes * info.height) as usize];
        {
            let mut canvas = Canvas::new(&mut active, info);
            render_keycaps(&[active_cap], &mut canvas, &layout);
        }
        // Normal: thin 1 px dim outline and theme-background interior.
        assert_eq!(pixel(&normal, info, cap.rect.x, cap.rect.y), theme.dim);
        assert_eq!(
            pixel(&normal, info, cap.rect.x + 1, cap.rect.y + 1),
            theme.background
        );
        assert_eq!(
            pixel(&normal, info, cap.rect.x + 5, cap.rect.y + 5),
            theme.background
        );
        // Active: inverted accent fill plus a thicker (2 px) bright outline,
        // so the state differs in both geometry and luminance, not only hue.
        assert_eq!(
            pixel(&active, info, cap.rect.x, cap.rect.y),
            theme.foreground
        );
        assert_eq!(
            pixel(&active, info, cap.rect.x + 1, cap.rect.y + 1),
            theme.foreground
        );
        assert_eq!(
            pixel(&active, info, cap.rect.x + 5, cap.rect.y + 5),
            theme.accent
        );
        // Inside the cap rect no pixel outside the rectangle was touched.
        assert_eq!(pixel(&normal, info, cap.rect.x + cap.rect.w, cap.rect.y), 0);
        assert_eq!(pixel(&active, info, cap.rect.x + cap.rect.w, cap.rect.y), 0);
    }

    #[test]
    fn every_drawn_key_outline_matches_its_hit_rect() {
        use crate::input::VirtualKeyboard;
        let info = FramebufferInfo {
            width: 1024,
            height: 288,
            stride_bytes: 1024 * 4,
            format: PixelFormat::Xrgb8888,
        };
        let layout = Layout::new(info, FontChoice::Small);
        let kb = VirtualKeyboard::new(Rect {
            x: 0,
            y: 0,
            w: 1024,
            h: 288,
        });
        let caps = kb.keycaps();
        let mut buf = vec![0u8; (info.stride_bytes * info.height) as usize];
        {
            let mut canvas = Canvas::new(&mut buf, info);
            render_keycaps(caps, &mut canvas, &layout);
        }
        for (i, cap) in caps.iter().enumerate() {
            let r = cap.rect;
            // Drawn outline lies exactly on the hit rectangle corners.
            assert_eq!(
                pixel(&buf, info, r.x, r.y),
                Theme::get(ThemeId::PhosphorGreen).dim,
                "{cap:?}"
            );
            assert_eq!(
                pixel(&buf, info, r.x + r.w - 1, r.y),
                Theme::get(ThemeId::PhosphorGreen).dim,
                "{cap:?}"
            );
            assert_eq!(
                pixel(&buf, info, r.x, r.y + r.h - 1),
                Theme::get(ThemeId::PhosphorGreen).dim,
                "{cap:?}"
            );
            assert_eq!(
                pixel(&buf, info, r.x + r.w - 1, r.y + r.h - 1),
                Theme::get(ThemeId::PhosphorGreen).dim,
                "{cap:?}"
            );
            // Hit testing agrees on all four corners and the centre.
            assert_eq!(kb.hit(r.x, r.y), Some(i), "{cap:?}");
            assert_eq!(kb.hit(r.x + r.w - 1, r.y), Some(i), "{cap:?}");
            assert_eq!(kb.hit(r.x, r.y + r.h - 1), Some(i), "{cap:?}");
            assert_eq!(kb.hit(r.x + r.w - 1, r.y + r.h - 1), Some(i), "{cap:?}");
            assert_eq!(kb.hit(r.x + r.w / 2, r.y + r.h / 2), Some(i), "{cap:?}");
        }
    }

    #[test]
    fn pressed_keycap_from_virtual_keyboard_renders_active() {
        use crate::input::{KeyboardConfig, VirtualKeyboard};
        let info = FramebufferInfo {
            width: 320,
            height: 160,
            stride_bytes: 320 * 4,
            format: PixelFormat::Xrgb8888,
        };
        let layout = Layout::new(info, FontChoice::Small);
        let mut kb = VirtualKeyboard::with_config(
            Rect {
                x: 0,
                y: 0,
                w: 320,
                h: 160,
            },
            KeyboardConfig::DEFAULT,
        );
        let cap = *kb.keycaps().iter().find(|c| c.label == "a").expect("a key");
        let cx = cap.rect.x + cap.rect.w / 2;
        let cy = cap.rect.y + cap.rect.h / 2;
        assert!(kb.press_start(cx, cy, 0));
        let caps = kb.keycaps().to_vec();
        let pressed = caps.iter().find(|c| c.label == "a").unwrap();
        assert!(pressed.active);
        let mut buf = vec![0u8; (info.stride_bytes * info.height) as usize];
        {
            let mut canvas = Canvas::new(&mut buf, info);
            render_keycaps(&caps, &mut canvas, &layout);
        }
        // Thick inverted border is visible at the pressed key's edge.
        assert_eq!(
            pixel(&buf, info, pressed.rect.x + 1, pressed.rect.y + 1),
            Theme::get(ThemeId::PhosphorGreen).foreground
        );
    }
}
