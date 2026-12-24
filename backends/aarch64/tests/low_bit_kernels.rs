//! Bit-exact parity of the `TQ1_0`, `Q3_K` and `Q2_K` kernels against the
//! scalar reference, on every feature path.

use backend_aarch64::Aarch64;
use backend_scalar::{dot_row_q2_k, dot_row_q3_k, dot_row_tq1_0};
use compute::{Activation, Backend, GgmlType, WeightMatrix, Q8_K_BLOCK_BYTES, QK_K};
use platform_api::CpuFeatures;

const TYPES: [GgmlType; 3] = [GgmlType::TQ1_0, GgmlType::Q3_K, GgmlType::Q2_K];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A finite f16 (exponent below 31) of either sign.
    fn f16(&mut self) -> u16 {
        loop {
            let h = self.next() as u16;
            if h & 0x7C00 < 0x5800 {
                return h;
            }
        }
    }
}

/// Offsets of the f16 scales inside one block.
fn scale_offsets(ty: GgmlType) -> &'static [usize] {
    match ty {
        GgmlType::TQ1_0 => &[52],
        GgmlType::Q3_K => &[108],
        _ => &[80, 82],
    }
}

fn block_bytes(ty: GgmlType) -> usize {
    ty.row_bytes(QK_K).unwrap()
}

#[derive(Clone, Copy)]
enum Fill {
    Random,
    Byte(u8),
    /// Byte `i` of block `b` is `(i + b) % 256`.
    Ramp,
}

fn weights(rng: &mut Rng, ty: GgmlType, rows: usize, cols: usize, fill: Fill) -> Vec<u8> {
    let bb = block_bytes(ty);
    let mut w = vec![0u8; rows * cols / QK_K * bb];
    for (b, blk) in w.chunks_exact_mut(bb).enumerate() {
        for (i, v) in blk.iter_mut().enumerate() {
            *v = match fill {
                Fill::Random => rng.next() as u8,
                Fill::Byte(x) => x,
                Fill::Ramp => (i + b) as u8,
            };
        }
        for &o in scale_offsets(ty) {
            blk[o..o + 2].copy_from_slice(&rng.f16().to_le_bytes());
        }
    }
    w
}

/// Raw `Q8_K` rows: any i8 value (the quantizer itself never emits -128),
/// with consistent block sums.
fn activations(rng: &mut Rng, tokens: usize, cols: usize, fill: Option<i8>) -> Vec<u8> {
    let mut x = vec![0u8; tokens * cols / QK_K * Q8_K_BLOCK_BYTES];
    for blk in x.chunks_exact_mut(Q8_K_BLOCK_BYTES) {
        let d = (rng.next() % 4001) as f32 / 997.0 - 2.0;
        blk[..4].copy_from_slice(&d.to_le_bytes());
        for v in &mut blk[4..4 + QK_K] {
            *v = fill.map_or_else(
                || match rng.next() % 8 {
                    0 => -128i8 as u8,
                    1 => 127,
                    _ => rng.next() as u8,
                },
                |f| f as u8,
            );
        }
        for g in 0..16 {
            let sum: i32 = blk[4 + 16 * g..4 + 16 * g + 16]
                .iter()
                .map(|&v| i32::from(v as i8))
                .sum();
            blk[4 + QK_K + 2 * g..4 + QK_K + 2 * g + 2]
                .copy_from_slice(&(sum as i16).to_le_bytes());
        }
    }
    x
}

fn backends() -> Vec<(&'static str, Aarch64)> {
    let detected_dotprod = cfg!(target_arch = "aarch64") && {
        #[cfg(target_arch = "aarch64")]
        {
            std::arch::is_aarch64_feature_detected!("dotprod")
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            false
        }
    };
    let make = |neon, dotprod| {
        Aarch64::new(CpuFeatures {
            neon,
            dotprod,
            ..CpuFeatures::default()
        })
    };
    let mut v = vec![("scalar", make(false, false)), ("neon", make(true, false))];
    if detected_dotprod {
        v.push(("dotprod", make(true, true)));
    }
    v
}

fn reference(ty: GgmlType, w: &[u8], x: &[u8]) -> f32 {
    match ty {
        GgmlType::TQ1_0 => dot_row_tq1_0(w, x),
        GgmlType::Q3_K => dot_row_q3_k(w, x),
        _ => dot_row_q2_k(w, x),
    }
}

/// Checks matmul (and matvec for one token) over `range` of `w`, with both
/// buffers shifted by `shift` bytes.
#[allow(clippy::too_many_arguments)]
fn check(
    ty: GgmlType,
    rows: usize,
    cols: usize,
    tokens: usize,
    range: core::ops::Range<usize>,
    w: &[u8],
    xq: &[u8],
    shift: usize,
) {
    let shifted = |src: &[u8]| {
        let mut v = vec![0xA5u8; shift];
        v.extend_from_slice(src);
        v
    };
    let (w, xq) = (shifted(w), shifted(xq));
    let (w, xq) = (&w[shift..], &xq[shift..]);
    let wm = WeightMatrix::new(ty, rows, cols, w).unwrap();
    let qrow = cols / QK_K * Q8_K_BLOCK_BYTES;
    let n = range.len();
    let want: Vec<u32> = (0..tokens)
        .flat_map(|t| {
            let x = &xq[t * qrow..(t + 1) * qrow];
            range
                .clone()
                .map(move |r| reference(ty, wm.row(r), x).to_bits())
        })
        .collect();
    let f32s = vec![0.0f32; tokens * cols];
    for (name, be) in backends() {
        let mut out = vec![f32::NAN; tokens * n];
        be.matmul(&wm, &f32s, None, Some(xq), tokens, range.clone(), &mut out);
        let got: Vec<u32> = out.iter().map(|v| v.to_bits()).collect();
        assert_eq!(
            got, want,
            "{name} {ty:?} matmul {rows}x{cols} tokens={tokens} rows={range:?} shift={shift}"
        );
        if tokens == 1 {
            let mut out = vec![f32::NAN; n];
            let act = Activation {
                f32: &f32s,
                q8: None,
                q8_k: Some(xq),
            };
            be.matvec(&wm, &act, range.clone(), &mut out);
            let got: Vec<u32> = out.iter().map(|v| v.to_bits()).collect();
            assert_eq!(
                got, want,
                "{name} {ty:?} matvec {rows}x{cols} rows={range:?} shift={shift}"
            );
        }
    }
}

#[test]
fn every_row_and_token_count() {
    let mut rng = Rng(0x1234_5678_9ABC_DEF1);
    for ty in TYPES {
        for cols in [256usize, 768] {
            for rows in 1..=9usize {
                for tokens in 1..=9usize {
                    let w = weights(&mut rng, ty, rows, cols, Fill::Random);
                    let x = activations(&mut rng, tokens, cols, None);
                    check(ty, rows, cols, tokens, 0..rows, &w, &x, 0);
                }
            }
        }
    }
}

#[test]
fn wide_rows_sub_ranges_and_unaligned() {
    let mut rng = Rng(0xDEAD_BEEF_0BAD_F00D);
    for ty in TYPES {
        for cols in [5120usize, 6144, 17408] {
            let w = weights(&mut rng, ty, 11, cols, Fill::Random);
            for (tokens, shift) in [(1usize, 0usize), (1, 1), (5, 2), (7, 3), (10, 1)] {
                let x = activations(&mut rng, tokens, cols, None);
                check(ty, 11, cols, tokens, 0..11, &w, &x, shift);
                check(ty, 11, cols, tokens, 3..10, &w, &x, shift);
            }
        }
    }
}

#[test]
fn every_weight_byte_value() {
    let mut rng = Rng(0x0F0F_1234_5555_AAAA);
    for ty in TYPES {
        let (rows, cols) = (6usize, 1024usize);
        for b in 0..=255u8 {
            let w = weights(&mut rng, ty, rows, cols, Fill::Byte(b));
            for fill in [Some(-128i8), Some(127), None] {
                let x = activations(&mut rng, 3, cols, fill);
                check(ty, rows, cols, 3, 0..rows, &w, &x, 0);
                check(ty, rows, cols, 1, 0..rows, &w, &x[..x.len() / 3], 0);
            }
        }
        // Every value at every byte position of a block.
        let w = weights(&mut rng, ty, rows, 256 * 64, Fill::Ramp);
        let x = activations(&mut rng, 4, 256 * 64, None);
        check(ty, rows, 256 * 64, 4, 0..rows, &w, &x, 0);
    }
}

#[test]
fn extreme_and_zero_inputs_at_full_width() {
    let mut rng = Rng(0x7777_1111_2222_3333);
    let cols = 17408usize;
    for ty in TYPES {
        // 0x00 and 0xFF give the largest weight magnitudes of each format.
        for fill in [Fill::Byte(0), Fill::Byte(0xFF), Fill::Random] {
            let w = weights(&mut rng, ty, 5, cols, fill);
            for x_fill in [-128i8, 127, 0] {
                let x = activations(&mut rng, 4, cols, Some(x_fill));
                check(ty, 5, cols, 4, 0..5, &w, &x, 0);
                check(ty, 5, cols, 1, 0..5, &w, &x[..x.len() / 4], 0);
            }
        }
        let w = vec![0u8; 5 * cols / QK_K * block_bytes(ty)];
        let x = vec![0u8; 4 * cols / QK_K * Q8_K_BLOCK_BYTES];
        check(ty, 5, cols, 4, 0..5, &w, &x, 0);
    }
}
