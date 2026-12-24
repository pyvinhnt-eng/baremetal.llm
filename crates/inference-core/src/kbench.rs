//! Single-core kernel microbenchmark shared by every edition (bare-metal
//! perfprobe, `bmllm kbench` on host/Android), so the same code is timed
//! everywhere. Runs on the calling core only (no worker pool).

use alloc::vec;
use alloc::vec::Vec;

use backend_api::{CpuExecutor, OpCounters};
use compute::{Activation, Backend, WeightMatrix, Q8_0_BLOCK_BYTES, Q8_K_BLOCK_BYTES, QK, QK_K};

use crate::{Arch, Model};

/// One measured case: name, best (hot) or total (sweep) ms, multiply-adds.
#[derive(Debug, Clone, Copy)]
pub struct KbenchCase {
    pub name: &'static str,
    pub ms: f64,
    pub macs: u64,
}

/// Resident FFN projection matrices used by the microbenchmark: gate/up/down
/// of every trunk layer, in layer order. Supports Llama (fields) and Qwen3.5
/// (projection visitor filtered to the FFN shapes). The first entry is the
/// layer-0 `ffn_gate` used for the hot cases.
fn ffn_matrices<'a>(model: &Model<'a>) -> Vec<WeightMatrix<'a>> {
    let mut out = Vec::new();
    match &model.arch {
        Arch::Llama(_) => {
            for l in &model.layers {
                for w in [&l.ffn_gate, &l.ffn_up, &l.ffn_down] {
                    if let Some(m) = w.resident() {
                        out.push(*m);
                    }
                }
            }
        }
        Arch::Qwen35(w) => {
            let d = model.config.dim;
            let h = model.config.hidden_dim;
            let _ = w.for_each_projection_matrix(&mut |m| {
                if (m.rows() == h && m.cols() == d) || (m.rows() == d && m.cols() == h) {
                    out.push(*m);
                }
                Ok(())
            });
        }
        Arch::GraniteMoe(_) | Arch::Lfm3(_) => {}
    }
    out
}

/// Times, on the calling core:
/// * `matmul16-hot`: layer-0 `ffn_gate` x 16 tokens, best of 20 (L2-resident);
/// * `matmul16-sweep`: gate/up/down of every layer x 16 tokens (DRAM-streamed);
/// * `matvec-hot`: layer-0 `ffn_gate` x 1 token, best of 200;
/// * `matvec-sweep`: gate/up/down of every layer x 1 token.
pub fn run(model: &Model<'_>, backend: &dyn Backend, now: &dyn Fn() -> u64) -> [KbenchCase; 4] {
    // Microbenchmark counts are discarded: a stack-local counter set keeps
    // the measured path identical to the direct kernel calls.
    let counters = OpCounters::new();
    let exec = CpuExecutor::new(backend, &counters);
    const T: usize = 16;
    let d = model.config.dim;
    let h = model.config.hidden_dim;
    let cols_max = d.max(h);
    let x: alloc::vec::Vec<f32> = (0..T * cols_max)
        .map(|i| ((i * 37 % 101) as f32 - 50.0) / 25.0)
        .collect();
    let qrow_max_0 = cols_max / QK * Q8_0_BLOCK_BYTES;
    let qrow_max_k = cols_max / QK_K * Q8_K_BLOCK_BYTES;
    let mut xq = vec![0u8; T * qrow_max_0];
    let mut xq_k = vec![0u8; T * qrow_max_k];
    let mut out = vec![0f32; T * cols_max];
    let mats = ffn_matrices(model);

    let mut mm = |w: &WeightMatrix<'_>, tokens: usize| {
        let cols = w.cols();
        let is_k = w.ty().is_q8_k_activated();
        let (qrow, qrow_k) = if is_k {
            (0usize, cols / QK_K * Q8_K_BLOCK_BYTES)
        } else {
            (cols / QK * Q8_0_BLOCK_BYTES, 0usize)
        };
        for t in 0..tokens {
            if is_k {
                exec.quantize_row_q8_k(
                    &x[t * cols..(t + 1) * cols],
                    &mut xq_k[t * qrow_k..(t + 1) * qrow_k],
                );
            } else {
                exec.quantize_row_q8_0(
                    &x[t * cols..(t + 1) * cols],
                    &mut xq[t * qrow..(t + 1) * qrow],
                );
            }
        }
        let o = &mut out[..tokens * w.rows()];
        if tokens == 1 {
            let act = Activation {
                f32: &x[..cols],
                q8: if is_k { None } else { Some(&xq[..qrow]) },
                q8_k: if is_k { Some(&xq_k[..qrow_k]) } else { None },
            };
            exec.matvec(w, &act, 0..w.rows(), o);
        } else {
            exec.matmul(
                w,
                &x[..tokens * cols],
                if is_k {
                    None
                } else {
                    Some(&xq[..tokens * qrow])
                },
                if is_k {
                    Some(&xq_k[..tokens * qrow_k])
                } else {
                    None
                },
                tokens,
                0..w.rows(),
                o,
            );
        }
        core::hint::black_box(o[0]);
        (w.rows() * cols * tokens) as u64
    };

    let Some(l0) = mats.first().copied() else {
        return [
            KbenchCase {
                name: "matmul16-hot",
                ms: 0.0,
                macs: 0,
            },
            KbenchCase {
                name: "matmul16-sweep",
                ms: 0.0,
                macs: 0,
            },
            KbenchCase {
                name: "matvec-hot",
                ms: 0.0,
                macs: 0,
            },
            KbenchCase {
                name: "matvec-sweep",
                ms: 0.0,
                macs: 0,
            },
        ];
    };
    let hot = |reps: usize,
               tokens: usize,
               mm: &mut dyn FnMut(&compute::WeightMatrix<'_>, usize) -> u64| {
        let mut best = u64::MAX;
        let mut macs = 0;
        for _ in 0..reps {
            let t0 = now();
            macs = mm(&l0, tokens);
            best = best.min(now().saturating_sub(t0));
        }
        (best as f64 / 1e6, macs)
    };
    let sweep = |tokens: usize, mm: &mut dyn FnMut(&compute::WeightMatrix<'_>, usize) -> u64| {
        let mut macs = 0;
        let t0 = now();
        for m in &mats {
            macs += mm(m, tokens);
        }
        (now().saturating_sub(t0) as f64 / 1e6, macs)
    };
    let (a, am) = hot(20, T, &mut mm);
    let _ = sweep(T, &mut mm);
    let (b, bm) = sweep(T, &mut mm);
    let (c, cm) = hot(200, 1, &mut mm);
    let _ = sweep(1, &mut mm);
    let (e, em) = sweep(1, &mut mm);
    [
        KbenchCase {
            name: "matmul16-hot",
            ms: a,
            macs: am,
        },
        KbenchCase {
            name: "matmul16-sweep",
            ms: b,
            macs: bm,
        },
        KbenchCase {
            name: "matvec-hot",
            ms: c,
            macs: cm,
        },
        KbenchCase {
            name: "matvec-sweep",
            ms: e,
            macs: em,
        },
    ]
}

/// Repeats the `matmul16-hot` case `reps` times (for hardware counters);
/// returns multiply-adds performed.
pub fn hot_matmul(model: &Model<'_>, backend: &dyn Backend, reps: usize) -> u64 {
    let counters = OpCounters::new();
    let exec = CpuExecutor::new(backend, &counters);
    const T: usize = 16;
    let mats = ffn_matrices(model);
    let Some(w) = mats.first().copied() else {
        return 0;
    };
    let cols = w.cols();
    let is_k = w.ty().is_q8_k_activated();
    let qrow = cols / QK * Q8_0_BLOCK_BYTES;
    let qrow_k = cols / QK_K * Q8_K_BLOCK_BYTES;
    let x: alloc::vec::Vec<f32> = (0..T * cols)
        .map(|i| ((i * 37 % 101) as f32 - 50.0) / 25.0)
        .collect();
    let mut xq = vec![0u8; T * qrow];
    let mut xq_k = vec![0u8; T * qrow_k];
    for t in 0..T {
        if is_k {
            exec.quantize_row_q8_k(
                &x[t * cols..(t + 1) * cols],
                &mut xq_k[t * qrow_k..(t + 1) * qrow_k],
            );
        } else {
            exec.quantize_row_q8_0(
                &x[t * cols..(t + 1) * cols],
                &mut xq[t * qrow..(t + 1) * qrow],
            );
        }
    }
    let mut out = vec![0f32; T * w.rows()];
    for _ in 0..reps {
        exec.matmul(
            &w,
            &x,
            if is_k { None } else { Some(&xq) },
            if is_k { Some(&xq_k) } else { None },
            T,
            0..w.rows(),
            &mut out,
        );
        core::hint::black_box(out[0]);
    }
    (w.rows() * cols * T * reps) as u64
}
