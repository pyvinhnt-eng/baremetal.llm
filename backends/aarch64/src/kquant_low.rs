//! `Q3_K` and `Q2_K` x `Q8_K` kernels.
//!
//! Both fold the per-16-element scale into an `i8` weight and use `SDOT` (or
//! `SMULL` + pairwise widening adds) straight into `i32`; there is no `i16`
//! accumulation.
//!
//! # `Q3_K`
//!
//! The scalar reference keeps eight f32 lanes selected by element index mod 8,
//! so sums of different lanes must not mix. The packed bytes (and each
//! activation block) are permuted so that the four elements of every SDOT
//! group share a lane: for a 32-element segment `a = 0..16`, `b = 16..32`,
//! the first output vector holds `{a_j, a_j+8, b_j, b_j+8}` in i32 lane `j`
//! (lanes 0..4) and the second the same for `j + 4..` (lanes 4..8).
//!
//! The weight is stored as `(32 - scale) * quant` with `scale` in `0..=63`
//! and `quant` in `-4..=3`: the range is `-128..=124`, so it fits `i8`
//! (`(scale - 32) * quant` would reach `+128`). The sum is negated back in
//! `i32`; `|sum| <= 32 * 128 * 128` per lane.
//!
//! # `Q2_K`
//!
//! The weight is `scale * quant` in `0..=45`, a block sum at most
//! `256 * 45 * 128` in magnitude. The min term is `sum bsums[g] * min[g]`
//! (`|bsums| <= 2048`, `min <= 15`), accumulated in `i32` by `SMLAL`.

// Every load of weights or activations goes through these: under
// `+strict-align` the intrinsics become byte loads (see `neon.rs`).
use crate::neon::{
    dot_neon, drive, ld_f16_scale, ld_s8x16, ld_u32, ld_u8x16, ld_u8x8, load_f32_le, sdot,
    st_f32x4, st_s8x16,
};
use compute::{WeightMatrix, Q2_K_BLOCK_BYTES, Q3_K_BLOCK_BYTES, Q8_K_BLOCK_BYTES, QK_K};
use core::arch::aarch64::*;
use core::ops::Range;

/// The lane permutation described in the module docs.
///
/// # Safety
/// Requires `neon`; operands are register values.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn by_lane(a: uint8x16_t, b: uint8x16_t) -> (uint8x16_t, uint8x16_t) {
    let za = vreinterpretq_u16_u8(vzip1q_u8(a, vextq_u8::<8>(a, a)));
    let zb = vreinterpretq_u16_u8(vzip1q_u8(b, vextq_u8::<8>(b, b)));
    (
        vreinterpretq_u8_u16(vzip1q_u16(za, zb)),
        vreinterpretq_u8_u16(vzip2q_u16(za, zb)),
    )
}

/// `32 - scale` for the 16 six-bit scales of a `Q3_K` block, each byte
/// duplicated: u32 `i` of the result is `[n2i, n2i, n2i+1, n2i+1]`, the
/// pattern of one permuted 32-element segment.
///
/// # Safety
/// Requires `neon`; `block` must be valid for 110 readable bytes.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn q3_scales(block: *const u8) -> [u32; 8] {
    const SHIFT: [i8; 16] = [0, 0, 0, 0, -2, -2, -2, -2, -4, -4, -4, -4, -6, -6, -6, -6];
    let mut out = [0u32; 8];
    // SAFETY: bytes 96..108 are inside the block; the destination holds 32
    // bytes.
    unsafe {
        let low = ld_u8x8(block.add(96));
        let low = vcombine_u8(vand_u8(low, vdup_n_u8(15)), vshr_n_u8::<4>(low));
        let high = ld_u32(block.add(104));
        let high = vreinterpretq_u8_u32(vdupq_n_u32(high));
        let high = vshlq_u8(high, ld_s8x16(SHIFT.as_ptr()));
        let high = vshlq_n_u8::<4>(vandq_u8(high, vdupq_n_u8(3)));
        let neg = vsubq_u8(vdupq_n_u8(32), vorrq_u8(low, high));
        let lo = vreinterpretq_s8_u8(vzip1q_u8(neg, neg));
        let hi = vreinterpretq_s8_u8(vzip2q_u8(neg, neg));
        st_s8x16(out.as_mut_ptr().cast(), lo);
        st_s8x16(out.as_mut_ptr().add(4).cast(), hi);
    }
    out
}

/// One permuted `Q3_K` weight vector: `(32 - s) * quant`.
///
/// # Safety
/// Requires `neon`; operands are register values.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn q3_weight(
    qs: uint8x16_t,
    hmask: uint8x16_t,
    shift: int8x16_t,
    hbit: uint8x16_t,
    neg: int8x16_t,
) -> int8x16_t {
    let low = vandq_u8(vshlq_u8(qs, shift), vdupq_n_u8(3));
    // quant = low - (high ? 0 : 4)
    let sub = vbicq_u8(vdupq_n_u8(4), vtstq_u8(hmask, hbit));
    vmulq_s8(vreinterpretq_s8_u8(vsubq_u8(low, sub)), neg)
}

macro_rules! q3_kernel {
    ($name:ident, $feature:literal, $dot:ident) => {
        /// `R` rows by `N` tokens: `out[n][r]`. Each activation block is
        /// permuted once per pass and each weight block unpacked once.
        ///
        /// # Safety
        /// Requires the features in the attribute; each `rp[r]` is readable
        /// for `nb * 110` bytes and each `xp[n]` for `nb * 292` bytes.
        #[target_feature(enable = $feature)]
        unsafe fn $name<const R: usize, const N: usize>(
            rp: [*const u8; R],
            xp: [*const u8; N],
            nb: usize,
        ) -> [[f32; R]; N] {
            // The eight f32 lanes of every (token, row).
            let mut lanes = [[[vdupq_n_f32(0.0); 2]; R]; N];
            for b in 0..nb {
                let xo = b * Q8_K_BLOCK_BYTES;
                let wo = b * Q3_K_BLOCK_BYTES;
                // SAFETY: `b < nb`; all offsets stay inside block `b` of each
                // weight row (110 bytes) and activation row (292 bytes).
                unsafe {
                    // Permuted activations: [token][segment][lane half].
                    let mut x = [[[vdupq_n_s8(0); 2]; 8]; N];
                    for n in 0..N {
                        for s in 0..8 {
                            let p = xp[n].add(xo + 4 + 32 * s);
                            let (lo, hi) = by_lane(ld_u8x16(p), ld_u8x16(p.add(16)));
                            x[n][s] = [vreinterpretq_s8_u8(lo), vreinterpretq_s8_u8(hi)];
                        }
                    }
                    for r in 0..R {
                        let w = rp[r].add(wo);
                        let neg = q3_scales(w);
                        let (m0, m1) = by_lane(ld_u8x16(w), ld_u8x16(w.add(16)));
                        let mut acc = [[vdupq_n_s32(0); 2]; N];
                        for h in 0..2 {
                            let p = w.add(32 + 32 * h);
                            let (q0, q1) = by_lane(ld_u8x16(p), ld_u8x16(p.add(16)));
                            for k in 0..4 {
                                let shift = vdupq_n_s8(-2 * k as i8);
                                let hbit = vdupq_n_u8(1 << (4 * h + k));
                                let nv = vreinterpretq_s8_u32(vdupq_n_u32(neg[4 * h + k]));
                                let w0 = q3_weight(q0, m0, shift, hbit, nv);
                                let w1 = q3_weight(q1, m1, shift, hbit, nv);
                                for n in 0..N {
                                    let xs = x[n][4 * h + k];
                                    acc[n][0] = $dot(acc[n][0], w0, xs[0]);
                                    acc[n][1] = $dot(acc[n][1], w1, xs[1]);
                                }
                            }
                        }
                        let dw = ld_f16_scale(w.add(108));
                        for n in 0..N {
                            let d = dw * load_f32_le(xp[n].add(xo));
                            for half in 0..2 {
                                let s = vcvtq_f32_s32(vnegq_s32(acc[n][half]));
                                lanes[n][r][half] = vaddq_f32(lanes[n][r][half], vmulq_n_f32(s, d));
                            }
                        }
                    }
                }
            }
            let mut f = [[0.0f32; R]; N];
            for n in 0..N {
                for r in 0..R {
                    let mut l = [0.0f32; 8];
                    // SAFETY: `l` holds the two four-lane vectors.
                    unsafe {
                        st_f32x4(l.as_mut_ptr(), lanes[n][r][0]);
                        st_f32x4(l.as_mut_ptr().add(4), lanes[n][r][1]);
                    }
                    for v in l {
                        f[n][r] += v;
                    }
                }
            }
            f
        }
    };
}

macro_rules! q2_kernel {
    ($name:ident, $feature:literal, $dot:ident) => {
        /// `R` rows by `N` tokens: `out[n][r]`.
        ///
        /// # Safety
        /// Requires the features in the attribute; each `rp[r]` is readable
        /// for `nb * 84` bytes and each `xp[n]` for `nb * 292` bytes.
        #[target_feature(enable = $feature)]
        unsafe fn $name<const R: usize, const N: usize>(
            rp: [*const u8; R],
            xp: [*const u8; N],
            nb: usize,
        ) -> [[f32; R]; N] {
            let mut f = [[0.0f32; R]; N];
            for b in 0..nb {
                let xo = b * Q8_K_BLOCK_BYTES;
                let wo = b * Q2_K_BLOCK_BYTES;
                for r in 0..R {
                    // SAFETY: `b < nb`; all offsets stay inside block `b` of
                    // the weight row (84 bytes) and activation rows.
                    unsafe {
                        let w = rp[r].add(wo);
                        let sc = ld_u8x16(w);
                        let scale = vandq_u8(sc, vdupq_n_u8(15));
                        let mins = vshrq_n_u8::<4>(sc);
                        let min_lo = vreinterpretq_s16_u16(vmovl_u8(vget_low_u8(mins)));
                        let min_hi = vreinterpretq_s16_u16(vmovl_high_u8(mins));
                        let mut acc = [vdupq_n_s32(0); N];
                        for h in 0..2 {
                            let p = w.add(16 + 32 * h);
                            let q = [ld_u8x16(p), ld_u8x16(p.add(16))];
                            for k in 0..4 {
                                let shift = vdupq_n_s8(-2 * k as i8);
                                for half in 0..2 {
                                    let group = 8 * h + 2 * k + half;
                                    let s = vqtbl1q_u8(scale, vdupq_n_u8(group as u8));
                                    let v = vandq_u8(vshlq_u8(q[half], shift), vdupq_n_u8(3));
                                    let wv = vreinterpretq_s8_u8(vmulq_u8(v, s));
                                    for n in 0..N {
                                        let x = xp[n].add(xo + 4 + 16 * group);
                                        acc[n] = $dot(acc[n], wv, ld_s8x16(x.cast()));
                                    }
                                }
                            }
                        }
                        let dw = ld_f16_scale(w.add(80));
                        let dm = ld_f16_scale(w.add(82));
                        for n in 0..N {
                            let bs = xp[n].add(xo + 4 + QK_K);
                            let b0 = vreinterpretq_s16_u8(ld_u8x16(bs));
                            let b1 = vreinterpretq_s16_u8(ld_u8x16(bs.add(16)));
                            let m = vmull_s16(vget_low_s16(b0), vget_low_s16(min_lo));
                            let m = vmlal_high_s16(m, b0, min_lo);
                            let m = vmlal_s16(m, vget_low_s16(b1), vget_low_s16(min_hi));
                            let m = vmlal_high_s16(m, b1, min_hi);
                            let yd = load_f32_le(xp[n].add(xo));
                            let isum = vaddvq_s32(acc[n]) as f32;
                            f[n][r] += (yd * dw) * isum - (yd * dm) * vaddvq_s32(m) as f32;
                        }
                    }
                }
            }
            f
        }
    };
}

q3_kernel!(q3_sdot, "neon,dotprod", sdot);
q3_kernel!(q3_neon, "neon", dot_neon);
q2_kernel!(q2_sdot, "neon,dotprod", sdot);
q2_kernel!(q2_neon, "neon", dot_neon);

/// `Q3_K` x `Q8_K`: `out[t * rows.len() + i]`.
///
/// # Safety
/// As [`crate::ternary::matmul_tq1_0`], for a `Q3_K` matrix.
pub(crate) unsafe fn matmul_q3_k(
    dotprod: bool,
    w: &WeightMatrix<'_>,
    xq: &[u8],
    tokens: usize,
    rows: Range<usize>,
    out: &mut [f32],
) {
    let nb = w.cols() / QK_K;
    if dotprod {
        // SAFETY: features per the caller contract; `drive!` only forms row
        // and token pointers inside the validated shapes.
        drive!(q3_sdot, w, xq, nb, tokens, rows, out);
    } else {
        // SAFETY: as above.
        drive!(q3_neon, w, xq, nb, tokens, rows, out);
    }
}

/// `Q2_K` x `Q8_K`: `out[t * rows.len() + i]`.
///
/// # Safety
/// As [`crate::ternary::matmul_tq1_0`], for a `Q2_K` matrix.
pub(crate) unsafe fn matmul_q2_k(
    dotprod: bool,
    w: &WeightMatrix<'_>,
    xq: &[u8],
    tokens: usize,
    rows: Range<usize>,
    out: &mut [f32],
) {
    let nb = w.cols() / QK_K;
    if dotprod {
        // SAFETY: features per the caller contract; `drive!` only forms row
        // and token pointers inside the validated shapes.
        drive!(q2_sdot, w, xq, nb, tokens, rows, out);
    } else {
        // SAFETY: as above.
        drive!(q2_neon, w, xq, nb, tokens, rows, out);
    }
}
