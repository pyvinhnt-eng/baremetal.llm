//! The CPU's interleaved copy of its `Q4_0` and `Q8_0` rows
//! (`GpuBackend::interleave`): the words and tokens of the plain layout at
//! every share, on the simulated GPU, with and without faults, and which
//! layout the CPU really read. HOST TESTED only.

#[path = "support/models.rs"]
#[allow(dead_code)]
mod models;
#[path = "support/sim.rs"]
#[allow(dead_code)]
mod sim;

use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use compute::{Activation, Backend, GgmlType, Phase, WeightMatrix};
use gpu_offload::{Config, GpuBackend};
use inference_core::{KvType, Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_hosted::gpu::{interleave_model, upload_model};
use platform_hosted::ThreadPool;
use sim::{Fault, Sim};

/// The CPU backend, counting the rows it is asked for by layout.
struct Counting {
    inner: backend_aarch64::Aarch64,
    plain: AtomicU64,
    interleaved: AtomicU64,
}

fn counting() -> Counting {
    Counting {
        inner: backend_aarch64::Aarch64::new(platform_hosted::detect_cpu_features()),
        plain: AtomicU64::new(0),
        interleaved: AtomicU64::new(0),
    }
}

impl Counting {
    fn count(&self, w: &WeightMatrix<'_>, rows: usize) {
        match w.ty() {
            GgmlType::Q4_0 | GgmlType::Q8_0 => &self.plain,
            GgmlType::Q4_0x4 | GgmlType::Q8_0x4 => &self.interleaved,
            _ => return,
        }
        .fetch_add(rows as u64, Ordering::Relaxed);
    }

    fn rows(&self) -> (u64, u64) {
        (
            self.plain.load(Ordering::Relaxed),
            self.interleaved.load(Ordering::Relaxed),
        )
    }
}

impl Backend for Counting {
    fn lost(&self) -> bool {
        self.inner.lost()
    }

    fn name(&self) -> &'static str {
        "counting"
    }
    fn matvec(&self, w: &WeightMatrix<'_>, x: &Activation<'_>, rows: Range<usize>, o: &mut [f32]) {
        self.count(w, rows.len());
        self.inner.matvec(w, x, rows, o);
    }
    fn matmul(
        &self,
        w: &WeightMatrix<'_>,
        x: &[f32],
        xq: Option<&[u8]>,
        xq_k: Option<&[u8]>,
        tokens: usize,
        rows: Range<usize>,
        out: &mut [f32],
    ) {
        self.count(w, rows.len());
        self.inner.matmul(w, x, xq, xq_k, tokens, rows, out);
    }
    fn quantize_row_q8_0(&self, x: &[f32], out: &mut [u8]) {
        self.inner.quantize_row_q8_0(x, out);
    }
    fn quantize_row_q8_k(&self, x: &[f32], out: &mut [u8]) {
        self.inner.quantize_row_q8_k(x, out);
    }
    fn rmsnorm(&self, out: &mut [f32], x: &[f32], weight: &[f32], eps: f32) {
        self.inner.rmsnorm(out, x, weight, eps);
    }
    fn softmax(&self, x: &mut [f32]) {
        self.inner.softmax(x);
    }
    fn dot(&self, a: &[f32], b: &[f32]) -> f32 {
        self.inner.dot(a, b)
    }
    fn axpy(&self, a: f32, x: &[f32], y: &mut [f32]) {
        self.inner.axpy(a, x, y);
    }
    fn silu_mul(&self, gate: &mut [f32], up: &[f32]) {
        self.inner.silu_mul(gate, up);
    }
}

fn config(prefill: u8, decode: u8) -> Config {
    Config {
        all_types: true,
        spin: std::time::Duration::from_millis(1),
        timestamps: true,
        prefill_percent: prefill,
        decode_percent: decode,
        ..Config::default()
    }
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

#[test]
fn every_row_range_of_a_copied_matrix_gives_the_plain_words() {
    let cpu = counting();
    for ty in [GgmlType::Q4_0, GgmlType::Q8_0] {
        // 67 rows: a tail that is not a group of four.
        let (rows, cols) = (67, 512);
        let data = models::matrix_bytes(5, ty, rows, cols);
        let w = WeightMatrix::new(ty, rows, cols, &data).unwrap();
        for share in [0, 30, 50, 100] {
            // Shares of 0 leave the matrix off the GPU.
            let mut gpu =
                GpuBackend::new(&cpu, Sim::new(Fault::None), config(share, share)).unwrap();
            gpu.upload(&w);
            let copied = gpu.interleave(&w).unwrap();
            let first = gpu_offload::share_of(rows, share);
            let want = if share == 100 {
                0
            } else {
                (rows - first) * w.row_bytes()
            };
            assert_eq!(copied, want, "{ty:?} {share}");
            assert_eq!(gpu.interleave(&w).unwrap(), 0, "twice");
            for tokens in [1, 3] {
                let x: Vec<f32> = (0..tokens * cols)
                    .map(|i| ((i * 7919) % 999) as f32 / 250.0 - 2.0)
                    .collect();
                let mut q = vec![0; tokens * cols / 32 * 34];
                for (x, q) in x.chunks(cols).zip(q.chunks_mut(cols / 32 * 34)) {
                    backend_scalar::quantize_row_q8_0(x, q);
                }
                // Ranges below, above and across the copy's first row.
                for range in [
                    0..rows,
                    0..4,
                    8..first.max(12),
                    12..rows,
                    36..rows,
                    64..rows,
                ] {
                    let mut want = vec![0.0; tokens * range.len()];
                    backend_scalar::matmul(
                        &w,
                        &x,
                        Some(&q),
                        None,
                        tokens,
                        range.clone(),
                        &mut want,
                    );
                    let mut got = vec![7.0; want.len()];
                    gpu.matmul(&w, &x, Some(&q), None, tokens, range.clone(), &mut got);
                    assert_eq!(bits(&got), bits(&want), "{ty:?} {share} {tokens} {range:?}");
                }
            }
        }
    }
}

const PROMPT: [u32; 9] = [1, 5, 9, 2, 7, 3, 11, 4, 6];
const STEPS: usize = 6;

type Output = (Vec<u32>, Vec<u32>);

fn generate(model: &Model<'_>, backend: &dyn Backend) -> Output {
    let opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: model.config.max_seq_len.min(64),
        max_bytes: u64::MAX,
    };
    let mut session =
        Session::new_with_prefill_batch(model, opts, platform_hosted::HOSTED_PREFILL_BATCH)
            .unwrap();
    let pool = ThreadPool::new(3);
    session
        .prefill(&PROMPT, backend, &pool, &mut NoHook)
        .unwrap();
    let (mut tokens, mut logits) = (Vec::new(), Vec::new());
    for _ in 0..STEPS {
        let l = session.logits();
        logits.extend(bits(l));
        let next = (0..l.len()).max_by(|&a, &b| l[a].total_cmp(&l[b])).unwrap() as u32;
        tokens.push(next);
        session.decode(next, backend, &pool, &mut NoHook).unwrap();
    }
    (tokens, logits)
}

struct Run {
    output: Output,
    /// Rows the CPU read in the plain and the interleaved layout.
    rows: (u64, u64),
    copied: u64,
    submissions: u64,
    off: bool,
    checked: u64,
}

fn run(model: &Model<'_>, fault: Fault, config: Config) -> Run {
    let cpu = counting();
    let mut gpu = GpuBackend::new(&cpu, Sim::new(fault), config).unwrap();
    upload_model(&gpu, model, |_| {}).unwrap();
    let copied = interleave_model(&mut gpu, model, |_| {}).unwrap();
    gpu.begin_phase(Phase::Prefill);
    let output = generate(model, &gpu);
    let stats = gpu.stats();
    Run {
        output,
        rows: cpu.rows(),
        copied,
        submissions: stats.submissions,
        off: gpu.is_off(),
        checked: stats.checked_words,
    }
}

fn plain_output(model: &Model<'_>) -> Output {
    generate(model, &counting())
}

fn parse(bytes: &[u8]) -> Gguf<'_> {
    Gguf::parse(bytes, &Limits::default()).unwrap()
}

/// Every pair of shares for prefill and decode. `checked`: with `--gpu-check`.
fn every_pair(name: &str, bytes: &[u8], shares: &[u8]) {
    let gguf = parse(bytes);
    let model = Model::load(&gguf).unwrap();
    let want = plain_output(&model);
    for &prefill in shares {
        for &decode in shares {
            let got = run(&model, Fault::None, config(prefill, decode));
            assert_eq!(got.output, want, "{name} {prefill}/{decode}");
            assert!(!got.off, "{name} {prefill}/{decode}");
            // Nothing is read in the plain layout: all the CPU computes is in
            // the copies.
            assert_eq!(got.rows.0, 0, "{name} {prefill}/{decode}");
            if prefill.min(decode) < 100 {
                assert!(
                    got.copied > 0 && got.rows.1 > 0,
                    "{name} {prefill}/{decode}"
                );
            }
        }
    }
    // With `--gpu-check` the GPU's rows are also computed, in the file's layout.
    let found = Arc::new(Mutex::new(Vec::new()));
    let sink = found.clone();
    let config = Config {
        check: Some(Box::new(move |m| sink.lock().unwrap().push(m.to_string()))),
        ..config(50, 50)
    };
    let got = run(&model, Fault::None, config);
    assert_eq!(got.output, want, "{name} check");
    assert_eq!(*found.lock().unwrap(), Vec::<String>::new(), "{name}");
    assert!(got.checked > 0 && got.rows.0 > 0, "{name}");
}

#[test]
fn every_pair_of_shares_gives_the_same_tokens_from_the_copies() {
    every_pair("mixed", &models::mixed_llama(), &[0, 33, 50, 100]);
}

#[test]
fn a_fault_at_every_submission_finishes_with_the_same_tokens_beside_the_copies() {
    let bytes = models::mixed_llama();
    let gguf = parse(&bytes);
    let model = Model::load(&gguf).unwrap();
    let want = plain_output(&model);
    for (prefill, decode) in [(50, 50), (100, 0), (100, 100)] {
        let clean = run(&model, Fault::None, config(prefill, decode));
        for n in 1..=clean.submissions {
            for fault in [Fault::Timeout(n), Fault::Hot(n)] {
                let got = run(&model, fault, config(prefill, decode));
                assert_eq!(got.output, want, "{prefill}/{decode} {fault:?}");
                assert!(got.off, "{prefill}/{decode} {fault:?}");
            }
        }
    }
}

/// `cargo test --release -p gpu-offload --test interleave -- --ignored`
#[test]
#[ignore = "large models; run in release"]
fn large_models_give_the_same_tokens_from_the_copies() {
    for name in [
        "smollm2-135m-q4_0.gguf",
        "smollm2-135m-q8_0.gguf",
        "tinyllama-1.1b-q4_0.gguf",
        "qwen3.5-0.8b-q4_0.gguf",
    ] {
        let path = format!("{}/../../models/{name}", env!("CARGO_MANIFEST_DIR"));
        match std::fs::read(path) {
            Ok(bytes) => {
                every_pair(name, &bytes, &[0, 33, 100]);
                eprintln!("{name}: passed");
            }
            Err(_) => eprintln!("SKIPPED: models/{name} is absent"),
        }
    }
}
