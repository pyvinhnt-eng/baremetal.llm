//! Times the `TQ1_0` x `Q8_K` kernels (and the `Q3_K` one) on synthetic rows, with the same code on
//! the host and in the boot-time probe. Allocates nothing: the caller owns the
//! buffers.
//!
//! The functions that run the kernels are `unsafe`: they take the caller's
//! word that the core has `FEAT_DotProd`. Shapes and lengths they check
//! themselves.

use crate::kquant_low::matmul_q3_k;
use crate::ternary::{matmul_tq1_0_with, run_stage, Tq1Kernel, Tq1Stage};
use compute::{
    GgmlType, WeightMatrix, Q3_K_BLOCK_BYTES, Q8_K_BLOCK_BYTES, QK_K, TQ1_0_BLOCK_BYTES,
};

/// Activation width of every case (Loyal's model width).
pub const COLS: usize = 5120;
/// Largest token count of any case.
pub const TOKENS: usize = 32;
/// Rows of the cache-resident case.
pub const HOT_ROWS: usize = 64;
/// Kernels measured, with their labels: the two in use.
pub const KERNELS: [(&str, Tq1Kernel); 2] = [
    ("inter2", Tq1Kernel::Inter2),
    ("tiled4x4", Tq1Kernel::Tiled4x4),
];
/// Single stages of a block's work over 4 rows: label, stage, and how many
/// units one block holds (elements unpacked, multiply-adds, or token-rows
/// reduced).
pub const STAGES: [(&str, Tq1Stage, usize); 4] = [
    ("unpack-elements", Tq1Stage::Unpack, 4 * QK_K),
    ("dot1-macs", Tq1Stage::Dot1, 4 * QK_K),
    ("dot4-macs", Tq1Stage::Dot4, 16 * QK_K),
    ("reduce-terms", Tq1Stage::Reduce, 16),
];

/// Weight bytes of one `Q3_K` row of [`COLS`] elements.
const Q3_ROW: usize = (COLS / QK_K) * Q3_K_BLOCK_BYTES;

/// `Q3_K` rows that `bytes` of weights hold.
pub const fn q3k_rows(bytes: usize) -> usize {
    bytes / Q3_ROW
}
/// Weight bytes for `rows` `Q3_K` rows.
pub const fn q3k_weight_bytes(rows: usize) -> usize {
    rows * Q3_ROW
}

/// Weight bytes for `rows` rows.
pub const fn weight_bytes(rows: usize) -> usize {
    rows * (COLS / QK_K) * TQ1_0_BLOCK_BYTES
}
/// Activation bytes of [`TOKENS`] rows.
pub const XQ_BYTES: usize = TOKENS * (COLS / QK_K) * Q8_K_BLOCK_BYTES;

/// Fills `w` and `xq` with fixed pseudo-random data and finite, small scales.
pub fn fill(w: &mut [u8], xq: &mut [u8]) {
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    for b in w.iter_mut().chain(xq.iter_mut()) {
        *b = (next() >> 24) as u8;
    }
    for block in w.chunks_exact_mut(TQ1_0_BLOCK_BYTES) {
        // f16 0.03125.
        block[52..54].copy_from_slice(&0x2800u16.to_le_bytes());
    }
    for block in xq.chunks_exact_mut(Q8_K_BLOCK_BYTES) {
        block[..4].copy_from_slice(&0.015625f32.to_le_bytes());
    }
}

/// Readings of the caller's counters; a counter it lacks stays 0.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sample {
    pub ns: u64,
    pub cycles: u64,
    pub instructions: u64,
}

impl Sample {
    fn since(self, start: Self) -> Self {
        Self {
            ns: self.ns.saturating_sub(start.ns).max(1),
            cycles: self.cycles.saturating_sub(start.cycles),
            // A 32-bit PMU event counter: the difference modulo 2^32.
            instructions: self.instructions.wrapping_sub(start.instructions) & 0xffff_ffff,
        }
    }
}

/// The fastest of `reps` runs of `f`, or `None` once `live` turns false or `f`
/// refuses.
fn best_of(
    reps: usize,
    read: &dyn Fn() -> Sample,
    live: &mut dyn FnMut() -> bool,
    f: &mut dyn FnMut() -> bool,
) -> Option<Sample> {
    let mut best: Option<Sample> = None;
    for _ in 0..reps.max(1) {
        if !live() {
            return None;
        }
        let start = read();
        if !f() {
            return None;
        }
        let run = read().since(start);
        if best.is_none_or(|b| run.ns < b.ns) {
            best = Some(run);
        }
    }
    best
}

/// One measurement.
#[derive(Debug, Clone, Copy)]
pub struct Tq1Case {
    pub kernel: &'static str,
    pub tokens: usize,
    pub rows: usize,
    /// The fastest pass.
    pub best: Sample,
    /// False if any output bit differs from the reference in `want`.
    pub same: bool,
}

/// One pass of `KERNELS[index]` over all rows of `w` (`tokens * rows` values
/// into `out`). Returns false on a bad index or shape.
///
/// # Safety
/// `dotprod` may be true only if the core running this call has
/// `FEAT_DotProd` (detected, not assumed).
pub unsafe fn matmul(
    index: usize,
    dotprod: bool,
    w: &[u8],
    xq: &[u8],
    tokens: usize,
    out: &mut [f32],
) -> bool {
    let rows = w.len() / weight_bytes(1);
    let Some(m) = WeightMatrix::new(GgmlType::TQ1_0, rows, COLS, w) else {
        return false;
    };
    let xq_len = tokens * (COLS / QK_K) * Q8_K_BLOCK_BYTES;
    let (Some(&(_, kernel)), Some(xq)) = (KERNELS.get(index), xq.get(..xq_len)) else {
        return false;
    };
    if out.len() != tokens * rows {
        return false;
    }
    // SAFETY: this module is aarch64 only, where NEON is baseline; `dotprod`
    // is the caller's contract; shapes are checked above.
    unsafe { matmul_tq1_0_with(kernel, dotprod, &m, xq, tokens, 0..rows, out) };
    true
}

/// Times `STAGES[index]`, run `passes` times over the 4 rows at the start of
/// `w`. `xq` holds at least 4 activation rows.
///
/// # Safety
/// As for [`matmul`].
#[allow(clippy::too_many_arguments)]
pub unsafe fn stage(
    index: usize,
    dotprod: bool,
    w: &[u8],
    xq: &[u8],
    passes: usize,
    reps: usize,
    read: &dyn Fn() -> Sample,
    live: &mut dyn FnMut() -> bool,
) -> Option<Sample> {
    let &(_, stage, _) = STAGES.get(index)?;
    let m = WeightMatrix::new(GgmlType::TQ1_0, 4, COLS, w.get(..weight_bytes(4))?)?;
    let xq = xq.get(..4 * (COLS / QK_K) * Q8_K_BLOCK_BYTES)?;
    best_of(reps, read, live, &mut || {
        // SAFETY: as in `matmul`; the matrix has 4 rows and `xq` 4 tokens.
        core::hint::black_box(unsafe { run_stage(stage, dotprod, &m, xq, passes) });
        true
    })
}

/// One pass of the `Q3_K` kernel (Loyal's output head) over the rows that fit
/// in `w`. The bytes of [`fill`] serve as a `Q3_K` matrix: every value is a
/// valid block, and the block scales may be anything. Returns the row count,
/// or `None` if `xq` or `out` is too short.
///
/// # Safety
/// As for [`matmul`].
pub unsafe fn q3k(
    dotprod: bool,
    w: &[u8],
    xq: &[u8],
    tokens: usize,
    out: &mut [f32],
) -> Option<usize> {
    let rows = q3k_rows(w.len());
    let m = WeightMatrix::new(GgmlType::Q3_K, rows, COLS, w.get(..rows * Q3_ROW)?)?;
    let xq = xq.get(..tokens * (COLS / QK_K) * Q8_K_BLOCK_BYTES)?;
    let out = out.get_mut(..tokens * rows)?;
    // SAFETY: as in `matmul`; shapes are checked above.
    unsafe { matmul_q3_k(dotprod, &m, xq, tokens, 0..rows, out) };
    Some(rows)
}

/// Times [`q3k`] on the calling core, keeping the best of `reps` passes.
/// Returns the row count too, or `None` once `live` turns false.
///
/// # Safety
/// As for [`matmul`].
#[allow(clippy::too_many_arguments)]
pub unsafe fn run_q3k(
    dotprod: bool,
    w: &[u8],
    xq: &[u8],
    tokens: usize,
    out: &mut [f32],
    reps: usize,
    read: &dyn Fn() -> Sample,
    live: &mut dyn FnMut() -> bool,
) -> Option<(usize, Sample)> {
    let mut rows = 0;
    let best = best_of(reps, read, live, &mut || {
        // SAFETY: this function's contract, on the same core.
        let done = unsafe { q3k(dotprod, w, xq, tokens, out) };
        done.map(|r| rows = r).is_some()
    })?;
    Some((rows, best))
}

/// Writes the scalar reference's `tokens * rows` values for `w` into `want`.
/// Returns false if a slice is too short or `live` turns false.
pub fn scalar(
    w: &[u8],
    xq: &[u8],
    tokens: usize,
    want: &mut [f32],
    live: &mut dyn FnMut() -> bool,
) -> bool {
    let rows = w.len() / weight_bytes(1);
    let xrow = (COLS / QK_K) * Q8_K_BLOCK_BYTES;
    if want.len() != tokens * rows || xq.len() < tokens * xrow {
        return false;
    }
    for (t, out) in want.chunks_exact_mut(rows.max(1)).enumerate() {
        if !live() {
            return false;
        }
        let x = &xq[t * xrow..(t + 1) * xrow];
        for (o, row) in out.iter_mut().zip(w.chunks_exact(weight_bytes(1))) {
            *o = backend_scalar::dot_row_tq1_0(row, x);
        }
    }
    true
}

/// True if both hold the same bits.
pub fn same_bits(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits())
}

/// Times every kernel at `tokens` tokens over the `rows` of `w`, keeping the
/// best of `reps` passes, and compares each with `want` (`tokens * rows`
/// values, as `out`). Returns false if `live` turns false.
///
/// # Safety
/// As for [`matmul`].
#[allow(clippy::too_many_arguments)]
pub unsafe fn run(
    dotprod: bool,
    w: &[u8],
    xq: &[u8],
    tokens: usize,
    out: &mut [f32],
    want: &[f32],
    reps: usize,
    read: &dyn Fn() -> Sample,
    live: &mut dyn FnMut() -> bool,
    emit: &mut dyn FnMut(Tq1Case),
) -> bool {
    let rows = w.len() / weight_bytes(1);
    for (i, (name, _)) in KERNELS.into_iter().enumerate() {
        let Some(best) = best_of(reps, read, live, &mut || {
            // SAFETY: this function's contract, on the same core.
            unsafe { matmul(i, dotprod, w, xq, tokens, out) }
        }) else {
            return false;
        };
        emit(Tq1Case {
            kernel: name,
            tokens,
            rows,
            best,
            same: same_bits(out, want),
        });
    }
    true
}
