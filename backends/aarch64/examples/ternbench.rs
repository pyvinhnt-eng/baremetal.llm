//! Single-thread TQ1_0 / Q3_K / Q2_K x Q8_K kernel bench, 5120 x 17408
//! (Q3_K and Q2_K also use this shape). Every run is checked bit for bit
//! against the scalar reference.
//!
//! `cargo run --release -p backend-aarch64 --example ternbench`

use backend_aarch64::Aarch64;
use backend_scalar::Scalar;
use compute::{Backend, GgmlType, WeightMatrix, Q8_K_BLOCK_BYTES, QK_K};
use platform_api::CpuFeatures;
use std::time::Instant;

fn main() {
    let (rows, cols) = (5120usize, 17408usize);
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    let t_max = 8;
    let x: Vec<f32> = (0..t_max * cols)
        .map(|_| (rnd() % 1000) as f32 / 500.0 - 1.0)
        .collect();
    let mut xq = vec![0u8; t_max * cols / QK_K * Q8_K_BLOCK_BYTES];
    Scalar.quantize_row_q8_k(&x, &mut xq);
    for ty in [GgmlType::TQ1_0, GgmlType::Q3_K, GgmlType::Q2_K] {
        let block = ty.row_bytes(QK_K).unwrap();
        let mut w: Vec<u8> = (0..rows * ty.row_bytes(cols).unwrap())
            .map(|_| rnd() as u8)
            .collect();
        // Finite block scales.
        let d_at = match ty {
            GgmlType::TQ1_0 => &[52][..],
            GgmlType::Q3_K => &[108][..],
            _ => &[80, 82][..],
        };
        for b in w.chunks_exact_mut(block) {
            for &o in d_at {
                b[o..o + 2].copy_from_slice(&0x3C01u16.to_le_bytes());
            }
        }
        let wm = WeightMatrix::new(ty, rows, cols, &w).unwrap();
        let gb = w.len() as f64 / 1e9;
        let mut want = vec![0.0f32; t_max * rows];
        backend_scalar::matmul(&wm, &x, None, Some(&xq), t_max, 0..rows, &mut want);
        for dotprod in [true, false] {
            let be = Aarch64::new(CpuFeatures {
                neon: true,
                dotprod,
                ..CpuFeatures::default()
            });
            for tokens in [1usize, t_max] {
                let mut out = vec![0.0f32; tokens * rows];
                let mut best = f64::MAX;
                for _ in 0..30 {
                    let t = Instant::now();
                    be.matmul(
                        &wm,
                        &x[..tokens * cols],
                        None,
                        Some(&xq[..tokens * cols / QK_K * Q8_K_BLOCK_BYTES]),
                        tokens,
                        0..rows,
                        &mut out,
                    );
                    best = best.min(t.elapsed().as_secs_f64());
                }
                let exact = out
                    .iter()
                    .zip(&want)
                    .all(|(a, b)| a.to_bits() == b.to_bits());
                println!(
                    "{ty:?} {} tokens={tokens}: {:.3} ms, {:.3} ms/token, {:.2} GB/s of weights x tokens, exact={exact}",
                    if dotprod { "sdot" } else { "neon" },
                    best * 1e3,
                    best * 1e3 / tokens as f64,
                    gb * tokens as f64 / best
                );
            }
        }
        let mut o = vec![0.0f32; rows];
        let t = Instant::now();
        backend_scalar::matmul(
            &wm,
            &x[..cols],
            None,
            Some(&xq[..cols / QK_K * Q8_K_BLOCK_BYTES]),
            1,
            0..rows,
            &mut o,
        );
        let e = t.elapsed().as_secs_f64();
        println!(
            "{ty:?} scalar tokens=1: {:.1} ms, {:.3} GB/s",
            e * 1e3,
            gb / e
        );
    }
}
