//! Line/area sparkline from a bounded [`telemetry::Ring`].
//!
//! Missing data is rendered explicitly as `N/A`; an empty ring never draws a
//! simulated line.

use super::{draw_text_in, fill, Align};
use crate::render::font::BitmapFont;
use crate::render::{intersect, Canvas, Theme};
use platform_api::Rect;
use telemetry::Ring;

/// Sample types accepted by [`sparkline`].
pub trait SparkSample: Copy {
    fn to_i128(self) -> i128;
}

impl SparkSample for u16 {
    fn to_i128(self) -> i128 {
        self as i128
    }
}
impl SparkSample for u32 {
    fn to_i128(self) -> i128 {
        self as i128
    }
}
impl SparkSample for u64 {
    fn to_i128(self) -> i128 {
        self as i128
    }
}
impl SparkSample for i16 {
    fn to_i128(self) -> i128 {
        self as i128
    }
}
impl SparkSample for i32 {
    fn to_i128(self) -> i128 {
        self as i128
    }
}
impl SparkSample for i64 {
    fn to_i128(self) -> i128 {
        self as i128
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SparklineMode {
    #[default]
    Line,
    Area,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SparklineOptions {
    pub mode: SparklineMode,
    /// Include zero in the y-range (useful for throughput/memory graphs).
    pub include_zero: bool,
}

fn map_y(v: i128, lo: i128, hi: i128, top: i64, bottom: i64) -> i64 {
    if hi <= lo {
        return (top + bottom) / 2;
    }
    let span = hi - lo;
    let h = (bottom - top) as i128;
    let off = ((v - lo).clamp(0, span) * h / span) as i64;
    bottom - off
}

fn point_x(rect: Rect, i: usize, n: usize) -> i64 {
    if n <= 1 || rect.w <= 1 {
        rect.x as i64 + rect.w as i64 / 2
    } else {
        rect.x as i64 + (i as i128 * (rect.w as i128 - 1) / (n as i128 - 1)) as i64
    }
}

fn y_for(v: i128, lo: i128, hi: i128, rect: Rect) -> i64 {
    let top = rect.y as i64;
    let bottom = rect.y as i64 + rect.h as i64 - 1;
    map_y(v, lo, hi, top, bottom)
}

fn line_px(canvas: &mut Canvas, x0: i64, y0: i64, x1: i64, y1: i64, color: u32) {
    let mut x = x0;
    let mut y = y0;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        if x >= 0 && y >= 0 {
            canvas.put_pixel(x as u32, y as u32, color);
        }
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// Draws a line sparkline of `ring` inside `rect`. Returns `false` when the
/// ring has no samples (the widget then renders `N/A` instead of a line).
pub fn sparkline<T: SparkSample + Default, const N: usize>(
    canvas: &mut Canvas,
    rect: Rect,
    ring: &Ring<T, N>,
    font: BitmapFont,
    theme: &Theme,
    options: SparklineOptions,
) -> bool {
    if rect.w == 0 || rect.h == 0 {
        return false;
    }
    fill(canvas, rect, theme.background);
    if ring.is_empty() {
        // Explicit unavailable state: no graph line is drawn.
        draw_text_in(
            canvas,
            font,
            rect,
            "N/A",
            theme.text_dim,
            theme.background,
            Align::Center,
        );
        return false;
    }
    let old_clip = canvas.clip();
    let Some(new_clip) = intersect(old_clip, rect) else {
        return false;
    };
    canvas.set_clip(new_clip);

    let n = ring.len();
    let mut lo = ring.get(0).map(|v| v.to_i128()).unwrap_or(0);
    let mut hi = lo;
    for v in ring.iter() {
        let v = v.to_i128();
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if options.include_zero {
        lo = lo.min(0);
        hi = hi.max(0);
    }
    if options.mode == SparklineMode::Area && rect.w > 0 && rect.h > 0 {
        let plot_h = rect.h as i64;
        let bottom = rect.y as i64 + plot_h;
        if n == 1 {
            let v = ring.get(0).map(|x| x.to_i128()).unwrap_or(0);
            let y = y_for(v, lo, hi, rect);
            let x = point_x(rect, 0, 1);
            canvas.fill_rect(
                Rect {
                    x: x as u32,
                    y: y.min(bottom) as u32,
                    w: 1,
                    h: (bottom - y).max(0) as u32,
                },
                theme.graph_fill,
            );
        } else {
            let denom = rect.w as i128 - 1;
            for dx in 0..rect.w {
                let x = rect.x + dx;
                let num = dx as i128 * (n as i128 - 1);
                let i = (num / denom) as usize;
                let frac = num % denom;
                let v = if i >= n - 1 {
                    ring.get(n - 1).map(|x| x.to_i128()).unwrap_or(lo)
                } else {
                    let a = ring.get(i).map(|x| x.to_i128()).unwrap_or(lo);
                    let b = ring.get(i + 1).map(|x| x.to_i128()).unwrap_or(lo);
                    a + (b - a) * frac / denom
                };
                let y = y_for(v, lo, hi, rect);
                let y = y.clamp(rect.y as i64, bottom);
                let h = (bottom - y).max(0) as u32;
                if h > 0 {
                    canvas.fill_rect(
                        Rect {
                            x,
                            y: y as u32,
                            w: 1,
                            h,
                        },
                        theme.graph_fill,
                    );
                }
            }
        }
    }

    if n == 1 {
        let v = ring.get(0).map(|x| x.to_i128()).unwrap_or(0);
        let y = y_for(v, lo, hi, rect);
        let x = point_x(rect, 0, 1);
        let dot = if rect.w >= 2 && rect.h >= 2 { 2 } else { 1 };
        canvas.fill_rect(
            Rect {
                x: (x as u32).min(rect.x + rect.w - dot),
                y: (y as u32).min(rect.y + rect.h - dot),
                w: dot,
                h: dot,
            },
            theme.graph_line,
        );
    } else {
        let mut prev_x = point_x(rect, 0, n);
        let mut prev_y = y_for(ring.get(0).map(|x| x.to_i128()).unwrap_or(lo), lo, hi, rect);
        for i in 1..n {
            let v = ring.get(i).map(|x| x.to_i128()).unwrap_or(lo);
            let x = point_x(rect, i, n);
            let y = y_for(v, lo, hi, rect);
            line_px(canvas, prev_x, prev_y, x, y, theme.graph_line);
            prev_x = x;
            prev_y = y;
        }
    }
    canvas.set_clip(old_clip);
    true
}

/// Convenience wrapper using line mode.
pub fn sparkline_with<T: SparkSample + Default, const N: usize>(
    canvas: &mut Canvas,
    rect: Rect,
    ring: &Ring<T, N>,
    font: BitmapFont,
    theme: &Theme,
) -> bool {
    sparkline(canvas, rect, ring, font, theme, SparklineOptions::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ThemeId;
    use crate::widgets::{mem_canvas, pixel_at};
    use alloc::vec;

    #[test]
    fn empty_ring_renders_explicit_na_and_no_graph_line() {
        let theme = Theme::get(ThemeId::PhosphorGreen);
        let mut pixels = vec![0u8; 80 * 32 * 4];
        let ring: Ring<u32, 16> = Ring::default();
        {
            let mut c = mem_canvas(&mut pixels, 80, 32);
            let drawn = sparkline(
                &mut c,
                Rect {
                    x: 0,
                    y: 0,
                    w: 80,
                    h: 32,
                },
                &ring,
                BitmapFont::Spleen8x16,
                &theme,
                SparklineOptions::default(),
            );
            assert!(!drawn);
        }
        let mut graph_line_pixels = 0;
        let mut na_pixels = 0;
        for y in 0..32 {
            for x in 0..80 {
                let p = pixel_at(&pixels, 80, x, y);
                if p == theme.graph_line {
                    graph_line_pixels += 1;
                }
                if p == theme.text_dim {
                    na_pixels += 1;
                }
            }
        }
        assert_eq!(graph_line_pixels, 0, "must not draw a fake graph line");
        assert!(na_pixels > 0, "N/A label should be visible");
    }

    #[test]
    fn single_sample_draws_only_a_point_not_a_line() {
        let theme = Theme::get(ThemeId::PhosphorGreen);
        let mut pixels = vec![0u8; 80 * 32 * 4];
        let mut ring: Ring<u32, 16> = Ring::default();
        ring.push(42);
        {
            let mut c = mem_canvas(&mut pixels, 80, 32);
            assert!(sparkline(
                &mut c,
                Rect {
                    x: 0,
                    y: 0,
                    w: 80,
                    h: 32
                },
                &ring,
                BitmapFont::Spleen8x16,
                &theme,
                SparklineOptions::default()
            ));
        }
        let count = (0..32)
            .flat_map(|y| (0..80).map(move |x| (x, y)))
            .filter(|&(x, y)| pixel_at(&pixels, 80, x, y) == theme.graph_line)
            .count();
        assert!((1..=4).contains(&count), "single sample must be a point");
    }

    #[test]
    fn line_and_area_handle_extreme_values_and_tiny_rects() {
        let theme = Theme::get(ThemeId::Cyberpunk);
        let mut pixels = vec![0u8; 64 * 24 * 4];
        let mut ring: Ring<u32, 4> = Ring::default();
        ring.push(0);
        ring.push(u32::MAX);
        ring.push(u32::MAX / 2);
        ring.push(1);
        for mode in [SparklineMode::Line, SparklineMode::Area] {
            {
                let mut c = mem_canvas(&mut pixels, 64, 24);
                assert!(sparkline(
                    &mut c,
                    Rect {
                        x: 0,
                        y: 0,
                        w: 64,
                        h: 24
                    },
                    &ring,
                    BitmapFont::Spleen8x16,
                    &theme,
                    SparklineOptions {
                        mode,
                        include_zero: true
                    }
                ));
            }
            let graph = (0..24)
                .flat_map(|y| (0..64).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    let p = pixel_at(&pixels, 64, x, y);
                    p == theme.graph_line || p == theme.graph_fill
                })
                .count();
            assert!(graph > 0);
        }
        // Zero/huge rects never panic.
        let mut c = mem_canvas(&mut pixels, 64, 24);
        assert!(!sparkline(
            &mut c,
            Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 0
            },
            &ring,
            BitmapFont::Spleen8x16,
            &theme,
            SparklineOptions::default()
        ));
        let mut signed: Ring<i32, 4> = Ring::default();
        signed.push(i32::MIN);
        signed.push(i32::MAX);
        assert!(sparkline(
            &mut c,
            Rect {
                x: 1,
                y: 1,
                w: 10,
                h: 10
            },
            &signed,
            BitmapFont::Spleen8x16,
            &theme,
            SparklineOptions::default()
        ));
    }
}
