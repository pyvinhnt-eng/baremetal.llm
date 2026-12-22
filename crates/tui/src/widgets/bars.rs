//! Horizontal, segmented memory and progress bars (integer arithmetic).

use super::fill;
use crate::render::{Canvas, Theme};
use platform_api::Rect;

/// One coloured memory/data segment for [`segmented_bar`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarSegment {
    pub value: u64,
    pub color: u32,
}

fn fill_fraction(canvas: &mut Canvas, rect: Rect, value: u64, max: u64, color: u32) -> u32 {
    if rect.w == 0 || rect.h == 0 || max == 0 {
        return 0;
    }
    let clamped = value.min(max) as u128;
    let w = ((rect.w as u128 * clamped) / max as u128) as u32;
    let w = w.min(rect.w);
    if w > 0 {
        canvas.fill_rect(
            Rect {
                x: rect.x,
                y: rect.y,
                w,
                h: rect.h,
            },
            color,
        );
    }
    w
}

/// Simple horizontal bar scaled by `value / max`. `max == 0` renders only the
/// track and returns `false` (unknown ratio, caller displays N/A).
pub fn horizontal_bar(
    canvas: &mut Canvas,
    rect: Rect,
    value: u64,
    max: u64,
    theme: &Theme,
) -> bool {
    horizontal_bar_colored(canvas, rect, value, max, theme.surface, theme.graph_line)
}

/// Custom-coloured horizontal bar. Returns `false` when `max == 0`.
pub fn horizontal_bar_colored(
    canvas: &mut Canvas,
    rect: Rect,
    value: u64,
    max: u64,
    track: u32,
    fill_color: u32,
) -> bool {
    if rect.w == 0 || rect.h == 0 {
        return false;
    }
    fill(canvas, rect, track);
    if max == 0 {
        return false;
    }
    let _ = fill_fraction(canvas, rect, value, max, fill_color);
    true
}

/// Segmented bar (for example a memory breakdown). `total == 0` draws only
/// the track and returns `false`. Values are clamped to `total`.
pub fn segmented_bar(
    canvas: &mut Canvas,
    rect: Rect,
    segments: &[BarSegment],
    total: u64,
    theme: &Theme,
) -> bool {
    if rect.w == 0 || rect.h == 0 {
        return false;
    }
    fill(canvas, rect, theme.surface);
    if total == 0 || segments.is_empty() {
        return false;
    }
    let mut cum: u128 = 0;
    let total128 = total as u128;
    for seg in segments {
        if cum >= total128 {
            break;
        }
        let start = ((rect.w as u128 * cum) / total128) as u32;
        let next = cum.saturating_add(seg.value as u128).min(total128);
        let end = ((rect.w as u128 * next) / total128) as u32;
        let end = end.min(rect.w);
        if end > start {
            canvas.fill_rect(
                Rect {
                    x: rect.x.saturating_add(start),
                    y: rect.y,
                    w: end - start,
                    h: rect.h,
                },
                seg.color,
            );
        }
        cum = next;
    }
    true
}

/// Progress bar for a known `current / total`. Returns `false` when `total ==
/// 0` (unavailable progress); the track is still drawn.
pub fn progress_bar(
    canvas: &mut Canvas,
    rect: Rect,
    current: u64,
    total: u64,
    theme: &Theme,
) -> bool {
    horizontal_bar_colored(canvas, rect, current, total, theme.surface, theme.accent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ThemeId;
    use crate::widgets::{mem_canvas, pixel_at};
    use alloc::vec;

    fn count_color(pixels: &[u8], w: u32, h: u32, color: u32) -> usize {
        (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| pixel_at(pixels, w, x, y) == color)
            .count()
    }

    #[test]
    fn horizontal_bar_extremes_and_missing_total() {
        let theme = Theme::get(ThemeId::PhosphorGreen);
        let mut pixels = vec![0u8; 40 * 8 * 4];
        let rect = Rect {
            x: 0,
            y: 0,
            w: 40,
            h: 8,
        };
        {
            let mut c = mem_canvas(&mut pixels, 40, 8);
            assert!(!horizontal_bar(&mut c, rect, 10, 0, &theme));
        }
        assert_eq!(count_color(&pixels, 40, 8, theme.graph_line), 0);
        assert_eq!(count_color(&pixels, 40, 8, theme.surface), 40 * 8);
        pixels.fill(0);
        {
            let mut c = mem_canvas(&mut pixels, 40, 8);
            assert!(horizontal_bar(&mut c, rect, u64::MAX, 100, &theme));
        }
        assert_eq!(count_color(&pixels, 40, 8, theme.graph_line), 40 * 8);
        pixels.fill(0);
        {
            let mut c = mem_canvas(&mut pixels, 40, 8);
            assert!(horizontal_bar(&mut c, rect, 0, 100, &theme));
            // Zero-area rect is inert.
            assert!(!horizontal_bar(
                &mut c,
                Rect {
                    x: 0,
                    y: 0,
                    w: 0,
                    h: 8
                },
                1,
                2,
                &theme
            ));
        }
        assert_eq!(count_color(&pixels, 40, 8, theme.graph_line), 0);
    }

    #[test]
    fn segmented_bar_clamps_and_handles_overflow() {
        let theme = Theme::get(ThemeId::AmberTerminal);
        let mut pixels = vec![0u8; 50 * 6 * 4];
        let rect = Rect {
            x: 0,
            y: 0,
            w: 50,
            h: 6,
        };
        let segs = [
            BarSegment {
                value: 10,
                color: 0x111111,
            },
            BarSegment {
                value: 20,
                color: 0x222222,
            },
            BarSegment {
                value: u64::MAX,
                color: 0x333333,
            },
        ];
        {
            let mut c = mem_canvas(&mut pixels, 50, 6);
            assert!(segmented_bar(&mut c, rect, &segs, 100, &theme));
        }
        assert_eq!(count_color(&pixels, 50, 6, 0x111111), 5 * 6);
        assert_eq!(count_color(&pixels, 50, 6, 0x222222), 10 * 6);
        assert_eq!(count_color(&pixels, 50, 6, 0x333333), 35 * 6);
        // Empty segments and total 0: track only.
        pixels.fill(0);
        {
            let mut c = mem_canvas(&mut pixels, 50, 6);
            assert!(!segmented_bar(&mut c, rect, &[], 100, &theme));
        }
        assert_eq!(count_color(&pixels, 50, 6, theme.surface), 50 * 6);
        pixels.fill(0);
        {
            let mut c = mem_canvas(&mut pixels, 50, 6);
            assert!(!segmented_bar(&mut c, rect, &segs, 0, &theme));
        }
        assert_eq!(count_color(&pixels, 50, 6, theme.surface), 50 * 6);
    }

    #[test]
    fn progress_bar_tracks_ratio() {
        let theme = Theme::get(ThemeId::Monochrome);
        let mut pixels = vec![0u8; 20 * 4 * 4];
        let rect = Rect {
            x: 0,
            y: 0,
            w: 20,
            h: 4,
        };
        {
            let mut c = mem_canvas(&mut pixels, 20, 4);
            assert!(progress_bar(&mut c, rect, 5, 10, &theme));
        }
        assert_eq!(count_color(&pixels, 20, 4, theme.accent), 10 * 4);
        pixels.fill(0);
        {
            let mut c = mem_canvas(&mut pixels, 20, 4);
            assert!(progress_bar(&mut c, rect, 99, 10, &theme));
        }
        assert_eq!(count_color(&pixels, 20, 4, theme.accent), 20 * 4);
        pixels.fill(0);
        {
            let mut c = mem_canvas(&mut pixels, 20, 4);
            assert!(progress_bar(&mut c, rect, 0, 10, &theme));
        }
        assert_eq!(count_color(&pixels, 20, 4, theme.accent), 0);
        {
            let mut c = mem_canvas(&mut pixels, 20, 4);
            assert!(!progress_bar(&mut c, rect, 0, 0, &theme));
        }
    }
}
