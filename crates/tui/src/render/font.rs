//! Embedded bitmap fonts and bounded Unicode glyph lookup.
//!
//! * Spleen 2.1.0 by Frederic Cambus (BSD-2-Clause, see
//!   `docs/licenses/SPLEEN-LICENSE.txt`): 8x16, 12x24 and 16x32 sizes over a
//!   bounded set: Basic Latin, Latin-1 Supplement, common General Punctuation,
//!   Box Drawing U+2500..257F and Block Elements U+2580..259F.
//! * Optional `cjk` cargo feature: Fusion Pixel 12px Mono (SIL OFL 1.1, see
//!   `docs/licenses/FUSION-PIXEL-OFL.txt`), bounded subset of GB2312 level-1
//!   hanzi, kana and KS X 1001 Hangul syllables as 2-cell-wide glyphs.
//! * PC 8x8 (IBM PC VGA 8x8 glyphs via `font8x8` by Daniel Hepper, public
//!   domain): printable ASCII only, drawn integer-scaled into 16x16
//!   ([`BitmapFont::Pc8x8x2`]) or 24x24 ([`BitmapFont::Pc8x8x3`]) cells;
//!   other scalars fall back to Spleen 8x16 / 12x24 at their native size.
//! * U+FFFD is the replacement glyph for unsupported/malformed input.
//!
//! Glyph lookup is independent from the tokenizer. Generated tables live in
//! `font_data.rs` / `font_data_cjk.rs`; see `tools/gen-spleen-font.py` and
//! `tools/gen-cjk-font.py`.

use super::font_data::{
    FALLBACK_INDEX, GLYPH_CODEPOINTS, GLYPH_COUNT, SPLEEN_12X24, SPLEEN_16X32, SPLEEN_8X16,
};
#[cfg(feature = "cjk")]
use super::font_data_cjk::{
    CJK_CODEPOINTS, CJK_GLYPHS, CJK_GLYPH_COUNT, CJK_HEIGHT, CJK_ROW_BYTES, CJK_WIDTH,
};
use super::font_data_pc8x8::{PC8X8, PC8X8_FIRST, PC8X8_LAST};

/// An embedded fixed-width bitmap font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitmapFont {
    /// Spleen 8x16: 8 pixels wide, 16 rows high (small scale).
    Spleen8x16,
    /// Spleen 12x24: 12 pixels wide, 24 rows high (medium scale).
    Spleen12x24,
    /// Spleen 16x32: 16 pixels wide, 32 rows high (large/default scale).
    Spleen16x32,
    /// IBM PC 8x8 glyphs scaled 2x into 16x16 cells (retro look).
    Pc8x8x2,
    /// IBM PC 8x8 glyphs scaled 3x into 24x24 cells (retro look).
    Pc8x8x3,
}

/// Resolved pixel mask for a glyph at its stored resolution.
///
/// Rows are packed big-endian, MSB leftmost, padded to whole bytes; bit
/// `width - 1` of [`GlyphBitmap::row_bits`] is the leftmost pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlyphBitmap {
    pub width: u16,
    pub height: u16,
    pub rows: &'static [u8],
}

impl GlyphBitmap {
    fn row_bytes(&self) -> usize {
        (self.width as usize).div_ceil(8)
    }

    /// Returns row `y` as a value whose bit `width - 1` is the leftmost pixel.
    pub fn row_bits(&self, y: u32) -> u32 {
        if y >= self.height as u32 {
            return 0;
        }
        let rb = self.row_bytes();
        let start = y as usize * rb;
        if start + rb > self.rows.len() {
            return 0;
        }
        let mut v = 0u32;
        for &b in &self.rows[start..start + rb] {
            v = (v << 8) | b as u32;
        }
        v
    }

    /// Returns whether pixel `(x, y)` is set.
    pub fn pixel(&self, x: u32, y: u32) -> bool {
        if x >= self.width as u32 || y >= self.height as u32 {
            return false;
        }
        let bits = self.row_bits(y);
        let shift = self.width as u32 - 1 - x;
        (bits >> shift) & 1 != 0
    }
}

/// A resolved glyph: cell width plus bitmap.
///
/// `width_cells` is 1 for narrow glyphs and 2 for East-Asian wide glyphs
/// (from the CJK pack or reserved wide fallback cells).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub width_cells: u8,
    pub bitmap: GlyphBitmap,
}

const ROW_BYTES_8X16: usize = 1;
const ROW_BYTES_12X24: usize = 2;
const ROW_BYTES_16X32: usize = 2;

fn spleen_lookup(ch: char) -> Option<usize> {
    let cp = ch as u32;
    // Fast path for printable ASCII (first 95 table entries).
    if (0x20..=0x7E).contains(&cp) {
        let idx = (cp - 0x20) as usize;
        if idx < GLYPH_COUNT && GLYPH_CODEPOINTS[idx] == cp {
            return Some(idx);
        }
    }
    GLYPH_CODEPOINTS.binary_search_by_key(&cp, |&c| c).ok()
}

#[cfg(feature = "cjk")]
fn cjk_lookup(ch: char) -> Option<usize> {
    let cp = ch as u32;
    if cp > 0xFFFF {
        return None;
    }
    let idx = CJK_CODEPOINTS
        .binary_search_by_key(&(cp as u16), |&c| c)
        .ok()?;
    debug_assert!(idx < CJK_GLYPH_COUNT);
    Some(idx)
}

/// True for Unicode scalar ranges considered East-Asian wide/ambiguous-wide
/// for terminal cell allocation. Bounded to the blocks Phase 14 cares about.
pub fn is_east_asian_wide(ch: char) -> bool {
    let cp = ch as u32;
    const WIDE: &[(u32, u32)] = &[
        (0x1100, 0x115F),
        (0x2329, 0x232A),
        (0x2E80, 0x303E),
        (0x3041, 0x33FF),
        (0x3400, 0x4DBF),
        (0x4E00, 0x9FFF),
        (0xA000, 0xA4CF),
        (0xA960, 0xA97F),
        (0xAC00, 0xD7A3),
        (0xF900, 0xFAFF),
        (0xFE10, 0xFE19),
        (0xFE30, 0xFE6F),
        (0xFF00, 0xFF60),
        (0xFFE0, 0xFFE6),
        (0x1F300, 0x1FAFF),
        (0x20000, 0x3FFFD),
    ];
    WIDE.iter().any(|&(lo, hi)| cp >= lo && cp <= hi)
}

/// Zero-width combining/format marks are kept with the previous cell by the
/// wrapping helpers and skipped by the grid renderer.
pub fn is_zero_width(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200B..=0x200F
            | 0x202A..=0x202E
            | 0x2060..=0x206F
            | 0x20D0..=0x20FF
            | 0xFE20..=0xFE2F
            | 0xFEFF
    )
}

/// Number of terminal cells occupied by `ch`: 0 for combining/format marks,
/// 1 for narrow glyphs, 2 for wide glyphs/fallback wide cells.
pub fn char_cells(ch: char) -> usize {
    if is_zero_width(ch) {
        return 0;
    }
    glyph(ch).width_cells as usize
}

fn fallback_bitmap(font: BitmapFont) -> GlyphBitmap {
    match font {
        BitmapFont::Pc8x8x2 => fallback_bitmap(BitmapFont::Spleen8x16),
        BitmapFont::Pc8x8x3 => fallback_bitmap(BitmapFont::Spleen12x24),
        BitmapFont::Spleen8x16 => GlyphBitmap {
            width: 8,
            height: 16,
            rows: &SPLEEN_8X16
                [FALLBACK_INDEX * 16 * ROW_BYTES_8X16..(FALLBACK_INDEX + 1) * 16 * ROW_BYTES_8X16],
        },
        BitmapFont::Spleen12x24 => GlyphBitmap {
            width: 12,
            height: 24,
            rows: &SPLEEN_12X24[FALLBACK_INDEX * 24 * ROW_BYTES_12X24
                ..(FALLBACK_INDEX + 1) * 24 * ROW_BYTES_12X24],
        },
        BitmapFont::Spleen16x32 => GlyphBitmap {
            width: 16,
            height: 32,
            rows: &SPLEEN_16X32[FALLBACK_INDEX * 32 * ROW_BYTES_16X32
                ..(FALLBACK_INDEX + 1) * 32 * ROW_BYTES_16X32],
        },
    }
}

/// Resolves a glyph independently of any font size: Spleen glyphs are
/// returned at 16x32, optional CJK glyphs at their 12x12 source resolution,
/// and unsupported characters as the U+FFFD replacement glyph (reserving 2
/// cells when the scalar is in an East-Asian wide range).
pub fn glyph(ch: char) -> Glyph {
    if let Some(idx) = spleen_lookup(ch) {
        let start = idx * 32 * ROW_BYTES_16X32;
        let end = start + 32 * ROW_BYTES_16X32;
        return Glyph {
            width_cells: 1,
            bitmap: GlyphBitmap {
                width: 16,
                height: 32,
                rows: &SPLEEN_16X32[start..end],
            },
        };
    }
    #[cfg(feature = "cjk")]
    if let Some(idx) = cjk_lookup(ch) {
        let start = idx * (CJK_HEIGHT as usize) * CJK_ROW_BYTES;
        let end = start + (CJK_HEIGHT as usize) * CJK_ROW_BYTES;
        return Glyph {
            width_cells: 2,
            bitmap: GlyphBitmap {
                width: CJK_WIDTH,
                height: CJK_HEIGHT,
                rows: &CJK_GLYPHS[start..end],
            },
        };
    }
    let width_cells = if is_east_asian_wide(ch) { 2 } else { 1 };
    Glyph {
        width_cells,
        bitmap: fallback_bitmap(BitmapFont::Spleen16x32),
    }
}

impl BitmapFont {
    pub const ALL: [Self; 3] = [Self::Spleen8x16, Self::Spleen12x24, Self::Spleen16x32];

    pub const fn width(self) -> u32 {
        match self {
            Self::Spleen8x16 => 8,
            Self::Spleen12x24 => 12,
            Self::Spleen16x32 => 16,
            Self::Pc8x8x2 => 16,
            Self::Pc8x8x3 => 24,
        }
    }

    pub const fn height(self) -> u32 {
        match self {
            Self::Spleen8x16 => 16,
            Self::Spleen12x24 => 24,
            Self::Spleen16x32 => 32,
            Self::Pc8x8x2 => 16,
            Self::Pc8x8x3 => 24,
        }
    }

    /// Integer scale applied to stored glyph pixels (1 for Spleen).
    pub const fn pixel_scale(self) -> u32 {
        match self {
            Self::Pc8x8x2 => 2,
            Self::Pc8x8x3 => 3,
            _ => 1,
        }
    }

    /// Resolves `ch` at this font's native cell size. Unsupported scalars use
    /// the U+FFFD replacement bitmap; wide scalars reserve 2 cells.
    pub fn glyph(self, ch: char) -> Glyph {
        match self {
            Self::Pc8x8x2 | Self::Pc8x8x3 => {
                let cp = ch as u32;
                if (PC8X8_FIRST..=PC8X8_LAST).contains(&cp) {
                    let start = (cp - PC8X8_FIRST) as usize * 8;
                    return Glyph {
                        width_cells: 1,
                        bitmap: GlyphBitmap {
                            width: 8,
                            height: 8,
                            rows: &PC8X8[start..start + 8],
                        },
                    };
                }
                let base = if self == Self::Pc8x8x2 {
                    Self::Spleen8x16
                } else {
                    Self::Spleen12x24
                };
                return base.glyph(ch);
            }
            _ => {}
        }
        if let Some(idx) = spleen_lookup(ch) {
            let (width, height, row_bytes, table): (u16, u16, usize, &'static [u8]) = match self {
                Self::Spleen8x16 => (8, 16, ROW_BYTES_8X16, &SPLEEN_8X16),
                Self::Spleen12x24 => (12, 24, ROW_BYTES_12X24, &SPLEEN_12X24),
                Self::Spleen16x32 | Self::Pc8x8x2 | Self::Pc8x8x3 => {
                    (16, 32, ROW_BYTES_16X32, &SPLEEN_16X32)
                }
            };
            let glyph_len = height as usize * row_bytes;
            let start = idx * glyph_len;
            return Glyph {
                width_cells: 1,
                bitmap: GlyphBitmap {
                    width,
                    height,
                    rows: &table[start..start + glyph_len],
                },
            };
        }
        #[cfg(feature = "cjk")]
        if let Some(idx) = cjk_lookup(ch) {
            let glyph_len = CJK_HEIGHT as usize * CJK_ROW_BYTES;
            let start = idx * glyph_len;
            return Glyph {
                width_cells: 2,
                bitmap: GlyphBitmap {
                    width: CJK_WIDTH,
                    height: CJK_HEIGHT,
                    rows: &CJK_GLYPHS[start..start + glyph_len],
                },
            };
        }
        let width_cells = if is_east_asian_wide(ch) { 2 } else { 1 };
        Glyph {
            width_cells,
            bitmap: fallback_bitmap(self),
        }
    }

    /// Returns the bitmask for row `row` of glyph `ch` (compatibility helper;
    /// missing/wide glyphs resolve through [`BitmapFont::glyph`]).
    pub fn row_bits(self, ch: char, row: u32) -> u16 {
        self.glyph(ch).bitmap.row_bits(row) as u16
    }

    /// Returns whether pixel `(x, y)` of glyph `ch` is set. Out-of-range
    /// coordinates return `false`.
    pub fn glyph_pixel(self, ch: char, x: u32, y: u32) -> bool {
        self.glyph(ch).bitmap.pixel(x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::font_data::GLYPH_COUNT;

    fn glyph_bytes(font: BitmapFont) -> usize {
        match font {
            BitmapFont::Spleen8x16 => 16,
            BitmapFont::Spleen12x24 => 24 * 2,
            BitmapFont::Spleen16x32 => 32 * 2,
            BitmapFont::Pc8x8x2 | BitmapFont::Pc8x8x3 => 8,
        }
    }

    #[test]
    fn pc8x8_scaled_glyphs() {
        for (font, s) in [(BitmapFont::Pc8x8x2, 2), (BitmapFont::Pc8x8x3, 3)] {
            assert_eq!(font.pixel_scale(), s);
            assert_eq!((font.width(), font.height()), (8 * s, 8 * s));
            let a = font.glyph('A');
            assert_eq!((a.width_cells, a.bitmap.width, a.bitmap.height), (1, 8, 8));
            // IBM 'A': row 0 is 0x30 (two pixels, columns 2-3).
            assert_eq!(a.bitmap.row_bits(0), 0x30);
            assert!(font.glyph(' ').bitmap.rows.iter().all(|&r| r == 0));
            // Non-ASCII falls back to Spleen at native size.
            assert!(font.glyph('é').bitmap.height > 8);
        }
        assert_eq!(PC8X8.len(), 95 * 8);
    }

    #[test]
    fn metrics_and_tables_match() {
        assert_eq!(
            BitmapFont::Spleen8x16.width() * BitmapFont::Spleen8x16.height(),
            128
        );
        assert_eq!(
            BitmapFont::Spleen12x24.width() * BitmapFont::Spleen12x24.height(),
            288
        );
        assert_eq!(
            BitmapFont::Spleen16x32.width() * BitmapFont::Spleen16x32.height(),
            512
        );
        assert_eq!(
            SPLEEN_8X16.len(),
            GLYPH_COUNT * glyph_bytes(BitmapFont::Spleen8x16)
        );
        assert_eq!(
            SPLEEN_12X24.len(),
            GLYPH_COUNT * glyph_bytes(BitmapFont::Spleen12x24)
        );
        assert_eq!(
            SPLEEN_16X32.len(),
            GLYPH_COUNT * glyph_bytes(BitmapFont::Spleen16x32)
        );
        assert_eq!(GLYPH_COUNT, 369);
    }

    #[test]
    fn printable_glyphs_are_present_and_space_is_blank() {
        for font in BitmapFont::ALL {
            for y in 0..font.height() {
                assert_eq!(font.row_bits(' ', y), 0);
            }
            let mut set = 0;
            for y in 0..font.height() {
                set += font.row_bits('A', y).count_ones();
            }
            assert!(set > 0, "glyph A should not be blank");
        }
    }

    #[test]
    fn unicode_punctuation_box_and_blocks_are_covered() {
        for ch in [
            'é', '«', '»', '°', '·', '—', '–', '‘', '’', '“', '”', '…', '•', '€', '─', '│', '┌',
            '┐', '└', '┘', '├', '┤', '┬', '┴', '┼', '╭', '╮', '╯', '╰', '█', '▓', '▒', '░', '▁',
            '▂', '▃', '▄', '▅', '▆', '▇', '▉', '▊', '▋', '▌', '▍', '▎', '▏',
        ] {
            assert!(
                GLYPH_CODEPOINTS.binary_search(&(ch as u32)).is_ok(),
                "U+{:04X} should be embedded",
                ch as u32
            );
            for font in BitmapFont::ALL {
                let g = font.glyph(ch);
                assert_eq!(g.width_cells, 1);
                let nonzero = (0..font.height()).any(|y| g.bitmap.row_bits(y) != 0);
                assert!(nonzero, "U+{:04X} should draw pixels", ch as u32);
            }
        }
    }

    #[test]
    fn unknown_characters_use_replacement_glyph() {
        let repl = glyph('\u{FFFD}');
        for font in BitmapFont::ALL {
            let question = font.glyph('?');
            let missing = font.glyph('\u{2603}');
            assert_eq!(missing.width_cells, 1);
            assert_eq!(missing.bitmap, font.glyph('\u{FFFD}').bitmap);
            assert_ne!(
                missing.bitmap, question.bitmap,
                "U+FFFD must be distinct from '?'"
            );
            for y in 0..font.height() {
                assert_eq!(
                    font.row_bits('\n', y),
                    font.glyph('\u{FFFD}').bitmap.row_bits(y) as u16
                );
            }
        }
        assert_eq!(repl.width_cells, 1);
        assert_eq!(glyph('?').bitmap.width, 16);

        // East-Asian wide scalars reserve 2 cells even without the CJK pack.
        let wide = glyph('中');
        assert_eq!(wide.width_cells, 2);
        assert!(is_east_asian_wide('中'));
        assert_eq!(char_cells('中'), 2);
        assert_eq!(char_cells('e'), 1);
        assert_eq!(char_cells('\u{301}'), 0);
    }

    #[test]
    fn glyph_bounds_are_checked() {
        for font in BitmapFont::ALL {
            let g = font.glyph('é');
            assert_eq!(g.bitmap.width as u32, font.width());
            assert_eq!(g.bitmap.height as u32, font.height());
            assert!(!g.bitmap.pixel(font.width(), 0));
            assert!(!g.bitmap.pixel(0, font.height()));
            assert_eq!(g.bitmap.row_bits(font.height()), 0);
            // Every row value fits in the glyph width.
            for y in 0..font.height() {
                let mask = if font.width() == 32 {
                    u32::MAX
                } else {
                    (1 << font.width()) - 1
                };
                assert_eq!(g.bitmap.row_bits(y) & !mask, 0);
            }
        }
    }

    #[cfg(feature = "cjk")]
    #[test]
    fn optional_cjk_pack_is_wide_and_bounded() {
        for ch in ['中', '文', 'あ', 'ア', '한'] {
            let g = glyph(ch);
            assert_eq!(g.width_cells, 2);
            assert_eq!(g.bitmap.width, 12);
            assert_eq!(g.bitmap.height, 12);
            assert!(g.bitmap.rows.len() == 12 * 2);
            let nonzero = (0..12).any(|y| g.bitmap.row_bits(y) != 0);
            assert!(nonzero, "{ch} should have pixels");
            assert_eq!(char_cells(ch), 2);
        }
        assert_eq!(CJK_GLYPH_COUNT, 6281);
        assert_eq!(CJK_GLYPHS.len(), CJK_GLYPH_COUNT * 12 * 2);
        // A wide scalar outside the bounded subset still reserves 2 cells
        // and uses the narrow fallback glyph; a narrow missing scalar uses 1.
        let rare = '\u{3400}';
        assert_eq!(glyph(rare).width_cells, 2);
        assert_eq!(glyph(rare).bitmap.height, 32);
        assert_eq!(glyph('\u{2603}').width_cells, 1);
    }
}
