//! The `Q3_K` output head on the simulated GPU against the scalar backend:
//! every share and row range, both ways a matmul is called, extreme values.
//! HOST TESTED only: the simulator computes as the GLSL does, not as the A650.

#[path = "support/models.rs"]
#[allow(dead_code)]
mod models;
#[path = "support/sim.rs"]
#[allow(dead_code)]
mod sim;
#[path = "../../inference-core/tests/support/tq1_fixture.rs"]
#[allow(dead_code)]
mod tq1_fixture;

use std::time::Duration;

use compute::{Backend, GgmlType, WeightMatrix, Q3_K_BLOCK_BYTES, Q8_K_BLOCK_BYTES};
use gpu_offload::{Config, GpuBackend};
use inference_core::{KvType, Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_hosted::ThreadPool;
use sim::{Fault, Sim};

fn cpu() -> Box<dyn Backend> {
    let features = platform_hosted::detect_cpu_features();
    Box::new(backend_aarch64::Aarch64::new(features))
}

fn config(head_percent: u8) -> Config {
    Config {
        head_percent,
        spin: Duration::from_millis(1),
        ..Config::default()
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 >> 16
    }
}

/// Random blocks with scales `f16` in about `2^-9..2^-7`.
fn weights(rows: usize, blocks: usize, seed: u64) -> Vec<u8> {
    let mut rng = Rng(seed | 1);
    let mut out = Vec::new();
    for _ in 0..rows * blocks {
        let mut b: Vec<u8> = (0..Q3_K_BLOCK_BYTES).map(|_| rng.next() as u8).collect();
        let s = 0x1800u16 + (rng.next() % 2048) as u16;
        b[108..].copy_from_slice(&s.to_le_bytes());
        out.extend(b);
    }
    out
}

fn activations(tokens: usize, cols: usize, seed: u64) -> (Vec<f32>, Vec<u8>) {
    let mut rng = Rng(seed | 1);
    let x: Vec<f32> = (0..tokens * cols)
        .map(|_| (rng.next() % 20001) as f32 / 5000.0 - 2.0)
        .collect();
    let mut q = vec![0; tokens * cols / 256 * Q8_K_BLOCK_BYTES];
    backend_scalar::quantize_row_q8_k(&x, &mut q);
    (x, q)
}

fn scalar(w: &WeightMatrix<'_>, x: &[f32], q: &[u8], tokens: usize) -> Vec<u32> {
    let mut y = vec![0.0; tokens * w.rows()];
    backend_scalar::Scalar.matmul(w, x, None, Some(q), tokens, 0..w.rows(), &mut y);
    y.iter().map(|v| v.to_bits()).collect()
}

/// As the engine's `matmul_pooled`: the GPU's part started, the other rows
/// computed meanwhile.
fn shared(b: &dyn Backend, w: &WeightMatrix<'_>, x: &[f32], q: &[u8], tokens: usize) -> Vec<u32> {
    let rows = w.rows();
    let mut y = vec![0.0; tokens * rows];
    let first = b.start_matmul(w, x, None, Some(q), tokens);
    if first == 0 {
        b.matmul(w, x, None, Some(q), tokens, 0..rows, &mut y);
    } else {
        if first < rows {
            let mut rest = vec![0.0; tokens * (rows - first)];
            b.matmul(w, x, None, Some(q), tokens, first..rows, &mut rest);
            for (y, rest) in y.chunks_mut(rows).zip(rest.chunks(rows - first)) {
                y[first..].copy_from_slice(rest);
            }
        }
        assert!(b.finish_matmul(w, x, None, Some(q), tokens, &mut y));
    }
    y.iter().map(|v| v.to_bits()).collect()
}

fn whole(b: &dyn Backend, w: &WeightMatrix<'_>, x: &[f32], q: &[u8], tokens: usize) -> Vec<u32> {
    let mut y = vec![0.0; tokens * w.rows()];
    b.matmul(w, x, None, Some(q), tokens, 0..w.rows(), &mut y);
    y.iter().map(|v| v.to_bits()).collect()
}

#[test]
fn every_share_and_row_count_gives_the_scalar_words() {
    let cpu = cpu();
    // Counts around a row group, a workgroup of 256 rows and odd ones; one
    // block, the head's 20, and more than a tile of 16.
    for (rows, blocks) in [(1, 1), (5, 2), (64, 20), (259, 2), (130, 35)] {
        let data = weights(rows, blocks, rows as u64);
        let w = WeightMatrix::new(GgmlType::Q3_K, rows, blocks * 256, &data).unwrap();
        let shares: Vec<u8> = if blocks <= 2 {
            (0..=100).collect()
        } else {
            vec![0, 1, 37, 80, 99, 100]
        };
        for percent in shares {
            let gpu = GpuBackend::new(&*cpu, Sim::new(Fault::None), config(percent)).unwrap();
            let held = gpu.upload(&w);
            let on_gpu = gpu_offload::share_of(rows, percent);
            assert_eq!(held, on_gpu > 0, "{rows} at {percent}");
            for tokens in [1, 3] {
                let (x, q) = activations(tokens, w.cols(), 9);
                let want = scalar(&w, &x, &q, tokens);
                let what = format!("{rows}x{blocks} at {percent}, {tokens} tokens");
                assert_eq!(shared(&gpu, &w, &x, &q, tokens), want, "{what}");
                assert_eq!(whole(&gpu, &w, &x, &q, tokens), want, "{what}, whole");
            }
            let dispatched = gpu.with_device(|d| d.dispatches);
            assert_eq!(dispatched > 0, on_gpu > 0, "{rows} at {percent}");
            assert!(!gpu.is_off(), "{rows} at {percent}");
        }
    }
}

#[test]
fn every_range_of_a_whole_head_gives_the_scalar_words() {
    let cpu = cpu();
    let (rows, blocks) = (23, 3);
    let data = weights(rows, blocks, 5);
    let w = WeightMatrix::new(GgmlType::Q3_K, rows, blocks * 256, &data).unwrap();
    let gpu = GpuBackend::new(&*cpu, Sim::new(Fault::None), config(100)).unwrap();
    assert!(gpu.upload(&w));
    let (x, q) = activations(1, w.cols(), 3);
    let want = scalar(&w, &x, &q, 1);
    for first in 0..rows {
        for end in first + 1..=rows {
            let mut y = vec![f32::NAN; end - first];
            gpu.matmul(&w, &x, None, Some(&q), 1, first..end, &mut y);
            let got: Vec<u32> = y.iter().map(|v| v.to_bits()).collect();
            assert_eq!(got, want[first..end], "{first}..{end}");
        }
    }
    assert!(gpu.stats().gpu_calls > 0);
}

/// Every quant, scale and activation at its limits, and `f16` scales from the
/// largest to denormal, zero and negative.
#[test]
fn extreme_values_give_the_scalar_words() {
    let cpu = cpu();
    let (rows, blocks) = (24, 3);
    let scales: [u16; 7] = [0x7bff, 0x0400, 0x0001, 0x0000, 0x8000, 0xbc00, 0x3c00];
    let fills: [u8; 6] = [0x00, 0xff, 0x55, 0xaa, 0x0f, 0xf0];
    let mut data = Vec::new();
    for i in 0..rows * blocks {
        // `hmask`, the quants and the scales each take their own pattern.
        let mut b = vec![fills[i % 6]; 32];
        b.extend([fills[(i / 6) % 6]; 64]);
        b.extend([fills[(i / 3 + 1) % 6]; 12]);
        b.extend(scales[i % 7].to_le_bytes());
        data.extend(b);
    }
    let w = WeightMatrix::new(GgmlType::Q3_K, rows, blocks * 256, &data).unwrap();
    let gpu = GpuBackend::new(&*cpu, Sim::new(Fault::None), config(100)).unwrap();
    assert!(gpu.upload(&w));
    let x = vec![0.0f32; w.cols()];
    for value in [-128i8, 127, -1, 0] {
        for d in [1.0f32, -0.5, 65536.0, 0.0] {
            let mut q = Vec::new();
            for _ in 0..blocks {
                q.extend(d.to_le_bytes());
                q.extend([value as u8; 256]);
                for _ in 0..16 {
                    q.extend((16 * i16::from(value)).to_le_bytes());
                }
            }
            assert_eq!(
                whole(&gpu, &w, &x, &q, 1),
                scalar(&w, &x, &q, 1),
                "value {value}, d {d}"
            );
        }
    }
}

/// The CPU holds no byte of the head's first rows' share twice: what the GPU
/// takes, in bytes, against the file's.
#[test]
fn gpu_bytes_of_a_head() {
    let cpu = cpu();
    let (rows, blocks) = (256, 20);
    let data = weights(rows, blocks, 1);
    let w = WeightMatrix::new(GgmlType::Q3_K, rows, blocks * 256, &data).unwrap();
    let gpu = GpuBackend::new(&*cpu, Sim::new(Fault::None), config(100)).unwrap();
    assert!(gpu.upload(&w));
    assert_eq!(gpu.stats().weight_bytes, (rows * blocks * 28 * 4) as u64);
    assert_eq!(gpu.gpu_bytes(&w), data.len());
    assert_eq!(gpu.kept_bytes(), 0);
    let off = GpuBackend::new(&*cpu, Sim::new(Fault::None), config(0)).unwrap();
    assert!(!off.upload(&w));
}

/// The head is the GPU's only work here, so its calls can be counted: one for
/// a whole prompt, however many tokens and batches it takes, and one a token.
#[test]
fn the_head_is_computed_only_for_the_last_token_of_a_prompt() {
    let cpu = cpu();
    let bytes = tq1_fixture::Tq1Fixture {
        rotated: true,
        split: true,
        f32_output: false,
    }
    .build_q3_k_head();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let config = Config {
        prefill_percent: 0,
        decode_percent: 0,
        ..config(100)
    };
    let gpu = GpuBackend::new(&*cpu, Sim::new(Fault::None), config).unwrap();
    model
        .for_each_offload_matrix(&mut |m| {
            gpu.upload(m);
            Ok(())
        })
        .unwrap();
    assert_eq!(gpu.stats().matrices, 1);
    let opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: 64,
        max_bytes: u64::MAX,
    };
    let mut session =
        Session::new_with_prefill_batch(&model, opts, platform_hosted::HOSTED_PREFILL_BATCH)
            .unwrap();
    let pool = ThreadPool::new(2);
    let prompt: Vec<u32> = (1..19).collect();
    session.prefill(&prompt, &gpu, &pool, &mut NoHook).unwrap();
    assert_eq!(gpu.stats().gpu_calls, 1);
    for token in 1..=3 {
        session.decode(token, &gpu, &pool, &mut NoHook).unwrap();
        assert_eq!(gpu.stats().gpu_calls, 1 + u64::from(token));
    }
}
