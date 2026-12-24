//! Which rows of a matrix go to the GPU and how they are laid out there.

use adreno_repack::{RepackError, MAX_BUFFER_WORDS};
use compute::GgmlType;

/// The interleaved CPU kernels and every GPU layout take rows in groups of
/// this many.
pub const CPU_ROW_GROUP: usize = 4;
/// The smallest `Q4_0` matrix that takes the four-row kernels. Measured only
/// at 0.9 M weights (slower at one token) and 11.5 M (faster).
pub const Q4R4_MIN_WEIGHTS: usize = 1 << 23;

/// How `TQ1_0` rows are laid out on the GPU.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ternary {
    /// 13 words a block of 256 weights, one row an invocation.
    #[default]
    Tq1,
    /// 16 words a block (2 bits a weight), four rows interleaved: faster and
    /// 21 % larger.
    T2,
}

/// One GPU layout: a scale word and `data_words` data words a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub ty: GgmlType,
    /// Weights per block.
    pub block: usize,
    pub data_words: usize,
    /// Rows interleaved.
    pub r: usize,
}

const fn layout(ty: GgmlType, block: usize, data_words: usize, r: usize) -> Layout {
    Layout {
        ty,
        block,
        data_words,
        r,
    }
}

/// `crates/gpu-offload` has one pair of kernels for each, in this order.
pub const LAYOUTS: [Layout; 6] = [
    layout(GgmlType::Q4_0, 32, adreno_repack::Q4_0_DATA_WORDS, 1),
    layout(GgmlType::Q8_0, 32, adreno_repack::Q8_0_DATA_WORDS, 1),
    layout(GgmlType::TQ1_0, 256, adreno_repack::TQ1_0_DATA_WORDS, 1),
    layout(GgmlType::TQ1_0, 256, adreno_repack::T2_DATA_WORDS, 4),
    layout(GgmlType::Q4_0, 32, adreno_repack::Q4_0_DATA_WORDS, 4),
    layout(GgmlType::Q3_K, 256, adreno_repack::Q3_K_DATA_WORDS, 4),
];

/// The rows of a matrix the GPU takes at `percent`: all of them at 100, else
/// whole CPU row groups.
pub fn share_of(rows: usize, percent: u8) -> usize {
    if percent >= 100 {
        rows
    } else {
        (rows as u64 * u64::from(percent) / 100) as usize / CPU_ROW_GROUP * CPU_ROW_GROUP
    }
}

/// The index into [`LAYOUTS`] for a matrix of this type and shape.
pub fn choose(ty: GgmlType, rows: usize, cols: usize, ternary: Ternary) -> Option<usize> {
    let interleaved = match ty {
        GgmlType::TQ1_0 => ternary == Ternary::T2,
        GgmlType::Q4_0 => rows.saturating_mul(cols) >= Q4R4_MIN_WEIGHTS,
        GgmlType::Q3_K => true,
        _ => false,
    };
    LAYOUTS
        .iter()
        .position(|l| l.ty == ty && (l.r > 1) == interleaved)
}

/// What of a matrix goes to the GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    /// Index into [`LAYOUTS`].
    pub layout: usize,
    /// From the first.
    pub rows: usize,
    /// Blocks of its buffers: the rows filled to the layout's groups.
    pub blocks: usize,
}

impl Fit {
    pub fn scale_words(&self) -> usize {
        self.blocks
    }
    pub fn data_words(&self) -> usize {
        self.blocks * LAYOUTS[self.layout].data_words
    }
}

/// What of a `rows` x `cols` matrix goes to the GPU at `percent`, if anything.
/// Without `all_types` only `TQ1_0`, and `Q3_K` (the output head), whose
/// `percent` the caller sets apart; `max_words` is the most one buffer holds.
pub fn fit(
    ty: GgmlType,
    rows: usize,
    cols: usize,
    all_types: bool,
    ternary: Ternary,
    percent: u8,
    max_words: usize,
) -> Option<Fit> {
    let at = choose(ty, rows, cols, ternary)?;
    let l = &LAYOUTS[at];
    if !(all_types || matches!(l.ty, GgmlType::TQ1_0 | GgmlType::Q3_K))
        || rows == 0
        || cols == 0
        || !cols.is_multiple_of(l.block)
    {
        return None;
    }
    let there = share_of(rows, percent);
    let blocks = there
        .checked_next_multiple_of(l.r)?
        .checked_mul(cols / l.block)?;
    let largest = blocks.checked_mul(l.data_words)?;
    (there > 0 && largest <= max_words.min(MAX_BUFFER_WORDS)).then_some(Fit {
        layout: at,
        rows: there,
        blocks,
    })
}

/// Words [`convert`] needs for `rows` rows of `per_row` blocks: the output
/// buffers, and the same again where rows are interleaved.
pub fn converted_words(l: &Layout, rows: usize, per_row: usize) -> usize {
    let words = |rows: usize| rows * per_row * (1 + l.data_words);
    let plain = if l.r > 1 { words(rows) } else { 0 };
    words(rows.next_multiple_of(l.r)) + plain
}

/// Convert whole file rows to the layout. `file` holds the rows that start at
/// a multiple of `l.r` in the matrix; `scale` and `data` are the words of
/// those rows' groups, zero rows filling the last one. `plain` is scratch of
/// the unfilled rows' size, not used when `l.r` is 1.
pub fn convert(
    l: &Layout,
    file: &[u8],
    per_row: usize,
    plain: (&mut [u32], &mut [u32]),
    scale: &mut [u32],
    data: &mut [u32],
) -> Result<(), RepackError> {
    let row_by_row = match (l.ty, l.r) {
        (GgmlType::Q4_0, _) => adreno_repack::q4_0,
        (GgmlType::Q8_0, _) => adreno_repack::q8_0,
        (GgmlType::Q3_K, _) => adreno_repack::q3_k,
        (_, 1) => adreno_repack::tq1_0,
        _ => adreno_repack::t2,
    };
    if l.r == 1 {
        return row_by_row(file, scale, data);
    }
    // The rows that fill the last group are zero.
    scale.fill(0);
    data.fill(0);
    let rows =
        l.ty.row_bytes(per_row * l.block)
            .filter(|&b| b > 0 && file.len().is_multiple_of(b))
            .map(|b| file.len() / b)
            .ok_or(RepackError::Input)?;
    let n = rows * per_row;
    let (s, d) = plain;
    let s = s.get_mut(..n).ok_or(RepackError::Output)?;
    let d = d.get_mut(..n * l.data_words).ok_or(RepackError::Output)?;
    row_by_row(file, s, d)?;
    adreno_repack::interleave_rows(s, 1, rows, per_row, l.r, scale)?;
    // The data interleaves by `vec4`, but `Q3_K`'s 27 words by word: a
    // `vec4` is then one word of each of the four rows.
    let unit = if l.ty == GgmlType::Q3_K { 1 } else { 4 };
    adreno_repack::interleave_rows(d, unit, rows, per_row * l.data_words / unit, l.r, data)
}
