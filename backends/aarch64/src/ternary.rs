//! `TQ1_0` (ternary) x `Q8_K` kernels.
//!
//! # Loads
//!
//! The bare-metal target builds with `+strict-align`, where the compiler turns
//! a 16-byte load from an address it cannot prove aligned into 16 byte loads,
//! shifts and `orr`s. Rows of 54-byte blocks and activations at offset 4 are
//! never provably aligned, so every load here is the `LD1` of bytes in
//! `neon.rs`, which only needs byte alignment.
//!
//! # Unpacking
//!
//! A 54-byte block holds 256 trits. Its packed bytes form four 16-byte
//! "sources", each of which yields its trits in element order, one 16-element
//! layer per step, so no activation permutation is needed:
//!
//! | source             | layer `k` covers elements | layers |
//! |--------------------|---------------------------|--------|
//! | `qs[0..16]`        | `32k .. 32k+16`           | 5      |
//! | `qs[16..32]`       | `32k+16 .. 32k+32`        | 5      |
//! | `qs[32..48]`       | `160+16k .. 176+16k`      | 5      |
//! | `qh` x4, x`3^(i/4)`| `240 .. 256`              | 1      |
//!
//! For a byte `q = b * 3^k mod 256` the trit is `((q * 3) >> 8) - 1`, i.e.
//! `-1` for `q <= 85`, `+1` for `q >= 171`, else `0`: two byte compares and
//! a subtract, and `q * 3` is the next layer.
//!
//! # Exactness
//!
//! Trits and `Q8_K` values are multiplied by `SDOT` (or `SMULL` + pairwise
//! widening adds) straight into `i32`, so there is no `i16` accumulation at
//! all. A block sum is at most `256 * 128 = 32768` in magnitude, exactly
//! representable in f32. The f32 update is `acc += (isum as f32) * (dw * dx)`
//! per block with a separate multiply and add, the order of
//! `backend_scalar::dot_row_tq1_0`.

use crate::neon::{dot_neon, ld_u8x16, ld_u8x8, load_f16x4, sdot};
use compute::{WeightMatrix, Q8_K_BLOCK_BYTES, QK_K, TQ1_0_BLOCK_BYTES};
use core::arch::aarch64::*;
use core::arch::asm;
use core::ops::Range;

/// Signed trits of the current layer and the bytes of the next one.
///
/// # Safety
/// Requires `neon`; operands are register values.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn trit_layer(q: uint8x16_t) -> (int8x16_t, uint8x16_t) {
    let plus = vcgtq_u8(q, vdupq_n_u8(170));
    let minus = vcltq_u8(q, vdupq_n_u8(86));
    // Masks are 0 or -1: `minus - plus` is -1, 0 or +1.
    let t = vreinterpretq_s8_u8(vsubq_u8(minus, plus));
    (t, vmulq_u8(q, vdupq_n_u8(3)))
}

/// Tokens whose f32 sums one tiled call keeps on the stack.
const TILE: usize = 32;

/// The four byte sources of one block: `qs` in three parts, then `qh` as in
/// [`qh_source`].
///
/// # Safety
/// Requires `neon`; `block` is readable for 54 bytes.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn sources(block: *const u8) -> [uint8x16_t; 4] {
    const POW: [u8; 16] = [1, 1, 1, 1, 3, 3, 3, 3, 9, 9, 9, 9, 27, 27, 27, 27];
    // SAFETY: all reads end at or before byte 52; `POW` is 16 bytes.
    unsafe {
        // Lane 3 of bytes 36..52 is `qh`.
        let qh = vdupq_laneq_u32::<3>(vreinterpretq_u32_u8(ld_u8x16(block.add(36))));
        [
            ld_u8x16(block),
            ld_u8x16(block.add(16)),
            ld_u8x16(block.add(32)),
            vmulq_u8(vreinterpretq_u8_u32(qh), ld_u8x16(POW.as_ptr())),
        ]
    }
}

/// The f16 scales of `R` rows' blocks, widened.
///
/// # Safety
/// Requires `neon`; each `rp[r].add(wo)` is readable for 54 bytes.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn scales<const R: usize>(rp: &[*const u8; R], wo: usize) -> float32x4_t {
    let mut h = [0u16; 4];
    for r in 0..R {
        // SAFETY: bytes 46..54 are inside the block; lane 3 is bytes 52..54.
        h[r] = unsafe { vget_lane_u16::<3>(vreinterpret_u16_u8(ld_u8x8(rp[r].add(wo + 46)))) };
    }
    // SAFETY: `neon` per this function's contract.
    unsafe { load_f16x4(h) }
}

/// Adds one block's term of one token to `f`: lane `r` is row `r`. This is the
/// whole float work of a block; the 16 `bsums` of an activation block are not
/// used, because trits are signed and need no offset.
///
/// # Safety
/// Requires `neon`; `x` is the start of a readable `Q8_K` block.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn reduce<const R: usize>(
    acc: &[int32x4_t; R],
    d: float32x4_t,
    x: *const u8,
    f: float32x4_t,
) -> float32x4_t {
    let mut s = [vdupq_n_s32(0); 4];
    s[..R].copy_from_slice(acc);
    let sums = vpaddq_s32(vpaddq_s32(s[0], s[1]), vpaddq_s32(s[2], s[3]));
    // SAFETY: the block's first 8 bytes; the first 4 are its f32 scale.
    let dx = vdupq_lane_f32::<0>(vreinterpret_f32_u8(unsafe { ld_u8x8(x) }));
    vaddq_f32(f, vmulq_f32(vcvtq_f32_s32(sums), vmulq_f32(d, dx)))
}

/// The 16 trit layers of one block of `R` rows. Layer `i` covers elements
/// `16 i .. 16 i + 16`.
///
/// # Safety
/// Requires `neon`; each `rp[r].add(wo)` is readable for 54 bytes.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn unpack<const R: usize>(rp: &[*const u8; R], wo: usize, out: &mut [[int8x16_t; R]; 16]) {
    let mut q = [[vdupq_n_u8(0); R]; 4];
    for r in 0..R {
        // SAFETY: the caller's block holds 54 bytes.
        let s = unsafe { sources(rp[r].add(wo)) };
        for k in 0..4 {
            q[k][r] = s[k];
        }
    }
    macro_rules! layer {
        ($src:literal, $i:expr) => {{
            for r in 0..R {
                // SAFETY: `neon` per this function's contract.
                (out[$i][r], q[$src][r]) = unsafe { trit_layer(q[$src][r]) };
            }
        }};
    }
    for k in 0..5 {
        layer!(0, 2 * k);
        layer!(1, 2 * k + 1);
    }
    for k in 0..5 {
        layer!(2, 10 + k);
    }
    layer!(3, 15);
}

macro_rules! tq1_ld1_kernels {
    ($inter:ident, $tiled:ident, $feature:literal, $dot:ident) => {
        /// `R` rows by `N` tokens with unpacking and dots interleaved, so no
        /// trit is stored. Lane `r` of `out[n]` is row `r`, token `n`.
        ///
        /// # Safety
        /// Requires the features in the attribute; each `rp[r]` is readable
        /// for `nb * 54` bytes and each `xp[n]` for `nb * 292` bytes.
        #[target_feature(enable = $feature)]
        unsafe fn $inter<const R: usize, const N: usize>(
            rp: [*const u8; R],
            xp: [*const u8; N],
            nb: usize,
        ) -> [float32x4_t; N] {
            let mut f = [vdupq_n_f32(0.0); N];
            for b in 0..nb {
                let xo = b * Q8_K_BLOCK_BYTES;
                let wo = b * TQ1_0_BLOCK_BYTES;
                // SAFETY: `b < nb`; all offsets stay inside block `b` of each
                // weight and activation row.
                unsafe {
                    let mut acc = [[vdupq_n_s32(0); R]; N];
                    let mut q = [[vdupq_n_u8(0); R]; 4];
                    for r in 0..R {
                        let s = sources(rp[r].add(wo));
                        for k in 0..4 {
                            q[k][r] = s[k];
                        }
                    }
                    macro_rules! layer {
                        ($src:literal, $i:expr) => {{
                            let mut t = [vdupq_n_s8(0); R];
                            for r in 0..R {
                                (t[r], q[$src][r]) = trit_layer(q[$src][r]);
                            }
                            for n in 0..N {
                                let x = ld_u8x16(xp[n].add(xo + 4 + 16 * $i));
                                let x = vreinterpretq_s8_u8(x);
                                for r in 0..R {
                                    acc[n][r] = $dot(acc[n][r], t[r], x);
                                }
                            }
                        }};
                    }
                    for k in 0..5 {
                        layer!(0, 2 * k);
                        layer!(1, 2 * k + 1);
                    }
                    for k in 0..5 {
                        layer!(2, 10 + k);
                    }
                    layer!(3, 15);
                    let d = scales(&rp, wo);
                    for n in 0..N {
                        f[n] = reduce(&acc[n], d, xp[n].add(xo), f[n]);
                    }
                }
            }
            f
        }

        /// `R` rows by `tokens <= TILE` tokens, every block unpacked once and
        /// its trits read by `G` tokens at a time.
        ///
        /// # Safety
        /// As for the interleaved kernel, with `xq` readable for
        /// `tokens * nb * 292` bytes and `f` holding `tokens` zeroes.
        #[target_feature(enable = $feature)]
        unsafe fn $tiled<const R: usize, const G: usize>(
            rp: [*const u8; R],
            xq: *const u8,
            tokens: usize,
            nb: usize,
            f: &mut [float32x4_t; TILE],
        ) {
            let qrow = nb * Q8_K_BLOCK_BYTES;
            let mut trits = [[vdupq_n_s8(0); R]; 16];
            macro_rules! group {
                ($g:expr, $t:ident, $d:ident, $xo:ident) => {{
                    let mut acc = [[vdupq_n_s32(0); R]; $g];
                    for (i, layer) in trits.iter().enumerate() {
                        for n in 0..$g {
                            let x = ld_u8x16(xq.add(($t + n) * qrow + $xo + 4 + 16 * i));
                            let x = vreinterpretq_s8_u8(x);
                            for r in 0..R {
                                acc[n][r] = $dot(acc[n][r], layer[r], x);
                            }
                        }
                    }
                    for n in 0..$g {
                        f[$t + n] = reduce(&acc[n], $d, xq.add(($t + n) * qrow + $xo), f[$t + n]);
                    }
                }};
            }
            for b in 0..nb {
                let xo = b * Q8_K_BLOCK_BYTES;
                let wo = b * TQ1_0_BLOCK_BYTES;
                // SAFETY: `b < nb` and every group ends at or before `tokens`,
                // so all row and token offsets stay inside their blocks.
                unsafe {
                    unpack(&rp, wo, &mut trits);
                    let d = scales(&rp, wo);
                    let mut t = 0;
                    while t + G <= tokens {
                        group!(G, t, d, xo);
                        t += G;
                    }
                    while t < tokens {
                        group!(1, t, d, xo);
                        t += 1;
                    }
                }
            }
        }
    };
}

tq1_ld1_kernels!(inter_sdot, tiled_sdot, "neon,dotprod", sdot);
tq1_ld1_kernels!(inter_neon, tiled_neon, "neon", dot_neon);

/// Which `TQ1_0` kernel runs; all give the same bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tq1Kernel {
    /// Unpacking and dots interleaved, 2 rows by up to 4 tokens.
    Inter2,
    /// Unpacked once per tile, then 4 rows by 4 tokens.
    Tiled4x4,
}

/// Interleaved kernels over all rows and tokens, `R` rows at a time.
///
/// # Safety
/// As for [`matmul_tq1_0`].
unsafe fn run_inter(
    dotprod: bool,
    w: &WeightMatrix<'_>,
    xq: &[u8],
    tokens: usize,
    rows: Range<usize>,
    out: &mut [f32],
) {
    let nb = w.cols() / QK_K;
    let qrow = nb * Q8_K_BLOCK_BYTES;
    let row_count = rows.len();
    assert_eq!(xq.len(), tokens * qrow);
    assert_eq!(out.len(), tokens * row_count);

    macro_rules! pass {
        ($r:expr, $n:literal, $i:ident, $t:ident) => {{
            let rp: [*const u8; $r] = core::array::from_fn(|k| w.row(rows.start + $i + k).as_ptr());
            let xp: [*const u8; $n] =
                core::array::from_fn(|k| xq[($t + k) * qrow..($t + k + 1) * qrow].as_ptr());
            // SAFETY: every pointer covers one whole weight or activation row,
            // and the features are set per the caller's contract.
            let f = unsafe {
                if dotprod {
                    inter_sdot::<{ $r }, $n>(rp, xp, nb)
                } else {
                    inter_neon::<{ $r }, $n>(rp, xp, nb)
                }
            };
            for n in 0..$n {
                // SAFETY: `neon` per the caller's contract.
                unsafe { store(f[n], &mut out[($t + n) * row_count + $i..][..$r]) };
            }
        }};
    }
    macro_rules! all_rows {
        ($n:literal, $t:ident) => {{
            let mut i = 0;
            while i + 2 <= row_count {
                pass!(2, $n, i, $t);
                i += 2;
            }
            while i < row_count {
                pass!(1, $n, i, $t);
                i += 1;
            }
        }};
    }
    let mut t = 0;
    while t + 4 <= tokens {
        all_rows!(4, t);
        t += 4;
    }
    if t + 2 <= tokens {
        all_rows!(2, t);
        t += 2;
    }
    if t < tokens {
        all_rows!(1, t);
    }
}

/// Writes the first `out.len() <= 4` lanes of `f`.
///
/// # Safety
/// Requires `neon`.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn store(f: float32x4_t, out: &mut [f32]) {
    let mut lanes = [0.0f32; 4];
    // SAFETY: `lanes` holds four f32.
    unsafe { vst1q_f32(lanes.as_mut_ptr(), f) };
    out.copy_from_slice(&lanes[..out.len()]);
}

/// Tiled kernels over all rows and tokens, `R` rows by `G` tokens.
///
/// # Safety
/// As for [`matmul_tq1_0`].
unsafe fn run_tiled(
    dotprod: bool,
    w: &WeightMatrix<'_>,
    xq: &[u8],
    tokens: usize,
    rows: Range<usize>,
    out: &mut [f32],
) {
    let nb = w.cols() / QK_K;
    let qrow = nb * Q8_K_BLOCK_BYTES;
    let row_count = rows.len();
    assert_eq!(xq.len(), tokens * qrow);
    assert_eq!(out.len(), tokens * row_count);

    macro_rules! pass {
        ($r:expr, $i:ident, $t0:ident, $n:ident) => {{
            let rp: [*const u8; $r] = core::array::from_fn(|k| w.row(rows.start + $i + k).as_ptr());
            let x = xq[$t0 * qrow..($t0 + $n) * qrow].as_ptr();
            // SAFETY: every row pointer covers one whole weight row, `x`
            // covers `n <= TILE` whole Q8_K rows, and the features are set.
            unsafe {
                let mut f = [vdupq_n_f32(0.0); TILE];
                if dotprod {
                    tiled_sdot::<{ $r }, 4>(rp, x, $n, nb, &mut f);
                } else {
                    tiled_neon::<{ $r }, 4>(rp, x, $n, nb, &mut f);
                }
                for n in 0..$n {
                    store(f[n], &mut out[($t0 + n) * row_count + $i..][..$r]);
                }
            }
        }};
    }
    let mut t0 = 0;
    while t0 < tokens {
        let n = (tokens - t0).min(TILE);
        let mut i = 0;
        while i + 4 <= row_count {
            pass!(4, i, t0, n);
            i += 4;
        }
        while i < row_count {
            pass!(1, i, t0, n);
            i += 1;
        }
        t0 += n;
    }
}

/// [`matmul_tq1_0`] with the kernel chosen by the caller.
///
/// # Safety
/// As for [`matmul_tq1_0`].
pub(crate) unsafe fn matmul_tq1_0_with(
    kernel: Tq1Kernel,
    dotprod: bool,
    w: &WeightMatrix<'_>,
    xq: &[u8],
    tokens: usize,
    rows: Range<usize>,
    out: &mut [f32],
) {
    // SAFETY: the caller's contract is that of every kernel here.
    unsafe {
        match kernel {
            Tq1Kernel::Inter2 => run_inter(dotprod, w, xq, tokens, rows, out),
            Tq1Kernel::Tiled4x4 => run_tiled(dotprod, w, xq, tokens, rows, out),
        }
    }
}

/// One stage of a block's work on its own, over 4 rows and 4 tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tq1Stage {
    /// Unpacking every block of the rows into a 1 KiB buffer.
    Unpack,
    /// `SDOT`s of ready trits against activations, one token.
    Dot1,
    /// The same for four tokens per pass.
    Dot4,
    /// The float reduction and scaling that ends a block.
    Reduce,
}

/// Keeps a register value opaque to the compiler without storing it.
macro_rules! opaque {
    ($v:expr) => {
        // SAFETY: the template is only a comment. The one operand is a vector
        // register passed through unchanged, so `pure` and `nomem` hold.
        asm!("/* {v:v} */", v = inout(vreg) $v, options(pure, nomem, nostack, preserves_flags))
    };
}

macro_rules! tq1_stage {
    ($name:ident, $feature:literal, $dot:ident) => {
        /// Runs `stage` `passes` times over the blocks of 4 weight rows and 4
        /// activation rows. Returns a value that depends on all of it.
        ///
        /// # Safety
        /// Requires the features in the attribute; each `rp[r]` is readable
        /// for `nb * 54` bytes, `xq` for `4 * nb * 292`, and `nb > 0`.
        #[target_feature(enable = $feature)]
        unsafe fn $name(
            stage: Tq1Stage,
            rp: [*const u8; 4],
            xq: *const u8,
            nb: usize,
            passes: usize,
        ) -> u32 {
            let qrow = nb * Q8_K_BLOCK_BYTES;
            let mut trits = [[vdupq_n_s8(0); 4]; 16];
            let mut sink = vdupq_n_s32(0);
            // SAFETY: the first block of each row; all other offsets are
            // below `nb` blocks of their rows.
            unsafe {
                unpack(&rp, 0, &mut trits);
                let d = scales(&rp, 0);
                for _ in 0..passes {
                    let mut f = [vdupq_n_f32(0.0); 4];
                    for b in 0..nb {
                        let xo = b * Q8_K_BLOCK_BYTES;
                        macro_rules! dots {
                            ($g:literal) => {{
                                let mut acc = [[vdupq_n_s32(0); 4]; $g];
                                for (i, layer) in trits.iter().enumerate() {
                                    for n in 0..$g {
                                        let x = ld_u8x16(xq.add(n * qrow + xo + 4 + 16 * i));
                                        let x = vreinterpretq_s8_u8(x);
                                        for r in 0..4 {
                                            acc[n][r] = $dot(acc[n][r], layer[r], x);
                                        }
                                    }
                                }
                                for n in 0..$g {
                                    for r in 0..4 {
                                        opaque!(acc[n][r]);
                                        sink = veorq_s32(sink, acc[n][r]);
                                    }
                                }
                            }};
                        }
                        match stage {
                            Tq1Stage::Unpack => {
                                unpack(&rp, b * TQ1_0_BLOCK_BYTES, &mut trits);
                                // The stores must happen.
                                asm!("/* {p} */", p = in(reg) trits.as_ptr(),
                                     options(readonly, nostack, preserves_flags));
                            }
                            Tq1Stage::Dot1 => dots!(1),
                            Tq1Stage::Dot4 => dots!(4),
                            Tq1Stage::Reduce => {
                                let mut acc = [vreinterpretq_s32_s8(trits[b % 16][0]); 4];
                                for n in 0..4 {
                                    for a in &mut acc {
                                        opaque!(*a);
                                    }
                                    f[n] = reduce(&acc, d, xq.add(n * qrow + xo), f[n]);
                                }
                            }
                        }
                    }
                    for v in f {
                        sink = veorq_s32(sink, vreinterpretq_s32_f32(v));
                    }
                }
            }
            vgetq_lane_u32::<0>(vreinterpretq_u32_s32(sink))
        }
    };
}

tq1_stage!(stage_sdot, "neon,dotprod", sdot);
tq1_stage!(stage_neon, "neon", dot_neon);

/// Runs one [`Tq1Stage`] on the first 4 rows of `w`.
///
/// # Safety
/// Requires `neon`, and `dotprod` when `dotprod` is true; `w` is a validated
/// `TQ1_0` matrix with at least 4 rows and `xq` holds 4 `Q8_K` rows.
pub(crate) unsafe fn run_stage(
    stage: Tq1Stage,
    dotprod: bool,
    w: &WeightMatrix<'_>,
    xq: &[u8],
    passes: usize,
) -> u32 {
    let nb = w.cols() / QK_K;
    assert!(w.rows() >= 4 && nb > 0 && xq.len() >= 4 * nb * Q8_K_BLOCK_BYTES);
    let rp = core::array::from_fn(|r| w.row(r).as_ptr());
    // SAFETY: the pointers cover the rows just checked; features per contract.
    unsafe {
        if dotprod {
            stage_sdot(stage, rp, xq.as_ptr(), nb, passes)
        } else {
            stage_neon(stage, rp, xq.as_ptr(), nb, passes)
        }
    }
}

/// `TQ1_0` x `Q8_K`: `out[t * rows.len() + i]`.
///
/// # Safety
/// Requires `neon`, and `dotprod` when `dotprod` is true; `w` is a validated
/// `TQ1_0` matrix, `rows.end <= w.rows()`, `xq.len() == tokens * cols / 256 *
/// 292` and `out.len() == tokens * rows.len()`.
pub(crate) unsafe fn matmul_tq1_0(
    dotprod: bool,
    w: &WeightMatrix<'_>,
    xq: &[u8],
    tokens: usize,
    rows: Range<usize>,
    out: &mut [f32],
) {
    // On the A77 the two-row interleaved kernel wins up to four tokens and
    // the tiled one from five. A remainder of at most four tokens after whole
    // tiles therefore goes back to the interleaved kernel.
    let tail = tokens % TILE;
    let tiled = if tokens <= 4 {
        0
    } else if tokens > TILE && tail <= 4 {
        tokens - tail
    } else {
        tokens
    };
    let row_count = rows.len();
    let (xq_tiled, xq_rest) = xq.split_at(tiled * (w.cols() / QK_K) * Q8_K_BLOCK_BYTES);
    let (out_tiled, out_rest) = out.split_at_mut(tiled * row_count);
    for (kernel, x, n, o) in [
        (Tq1Kernel::Tiled4x4, xq_tiled, tiled, out_tiled),
        (Tq1Kernel::Inter2, xq_rest, tokens - tiled, out_rest),
    ] {
        if n != 0 {
            // SAFETY: the caller's contract, for `n` of its token rows and the
            // matching part of `out`.
            unsafe { matmul_tq1_0_with(kernel, dotprod, w, x, n, rows.clone(), o) };
        }
    }
}
