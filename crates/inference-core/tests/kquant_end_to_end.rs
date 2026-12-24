//! End-to-end byte-identity check for the Qwen3.5-0.8B `Q4_K_M` model:
//! scalar vs AArch64 backends at 1 and 4 workers must produce identical
//! logits, greedy tokens, DeltaNet recurrent state and causal-conv state
//! bytes across batched prefill and decode steps.
//!
//! Real-model runs are skipped in debug builds unless `KQUANT_PARITY_FULL=1`
//! is set; run with `--release` for the full check.

use backend_aarch64::Aarch64;
use backend_scalar::Scalar;
use compute::{Activation, Backend, GgmlType, WeightMatrix};
use inference_core::{Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::{CpuFeatures, InlinePool, WorkerPool};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn require_models() -> bool {
    std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1")
}

fn model_path(root: &Path, weights: &str) -> Option<PathBuf> {
    let name = format!("qwen3.5-0.8b-{weights}.gguf");
    let candidates = [
        root.join("models").join(&name),
        root.join("tools/models/.cache/models").join(&name),
    ];
    candidates.into_iter().find(|p| p.exists())
}

/// Real scoped-thread worker pool mirroring the hosted pool's task dispatch
/// and disjoint-chunk split without pulling in a non-test dependency.
struct ThreadedPool {
    workers: usize,
}

impl WorkerPool for ThreadedPool {
    fn workers(&self) -> usize {
        self.workers
    }

    fn run(&self, n_tasks: usize, f: &(dyn Fn(usize) + Sync)) {
        if n_tasks == 0 {
            return;
        }
        let workers = self.workers.max(1).min(n_tasks);
        if workers <= 1 {
            for i in 0..n_tasks {
                f(i);
            }
            return;
        }
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= n_tasks {
                        break;
                    }
                    f(i);
                });
            }
        });
    }

    fn run_chunked(
        &self,
        data: &mut [f32],
        chunk_len: usize,
        f: &(dyn Fn(usize, &mut [f32]) + Sync),
    ) {
        assert!(chunk_len > 0);
        let mut chunks: Vec<(usize, &mut [f32])> =
            data.chunks_exact_mut(chunk_len).enumerate().collect();
        let n = chunks.len();
        let workers = self.workers.max(1).min(n.max(1));
        if workers <= 1 {
            for (i, chunk) in chunks.iter_mut() {
                f(*i, chunk);
            }
            return;
        }
        let per = n.div_ceil(workers);
        std::thread::scope(|s| {
            let mut rest = chunks.as_mut_slice();
            while !rest.is_empty() {
                let take = per.min(rest.len());
                let (head, tail) = rest.split_at_mut(take);
                rest = tail;
                s.spawn(move || {
                    for (i, chunk) in head.iter_mut() {
                        f(*i, chunk);
                    }
                });
            }
        });
    }
}

/// Test-only backend that runs only the Q3 K-quant kernels (Q8_K quantizer,
/// Q4_K/Q5_K/Q6_K matvec/matmul) on the AArch64 backend and pins every other
/// op to the scalar reference. This isolates the kernels under test: the
/// existing NEON rmsnorm/softmax/silu/attention implementations are documented
/// tolerance-equal to scalar, not bit-identical, so the unmodified AArch64
/// backend differs from scalar on this model even before K kernels exist.
struct KOnlyAarch64 {
    inner: Aarch64,
}

impl Backend for KOnlyAarch64 {
    fn lost(&self) -> bool {
        self.inner.lost()
    }

    fn name(&self) -> &'static str {
        "aarch64-k-only-test"
    }
    fn matvec(
        &self,
        w: &WeightMatrix<'_>,
        x: &Activation<'_>,
        rows: core::ops::Range<usize>,
        out: &mut [f32],
    ) {
        if matches!(w.ty(), GgmlType::Q4_K | GgmlType::Q5_K | GgmlType::Q6_K) {
            self.inner.matvec(w, x, rows, out);
        } else {
            Scalar.matvec(w, x, rows, out);
        }
    }
    fn quantize_row_q8_0(&self, x: &[f32], out: &mut [u8]) {
        Scalar.quantize_row_q8_0(x, out);
    }
    fn quantize_row_q8_k(&self, x: &[f32], out: &mut [u8]) {
        self.inner.quantize_row_q8_k(x, out);
    }
    fn rmsnorm(&self, out: &mut [f32], x: &[f32], weight: &[f32], eps: f32) {
        Scalar.rmsnorm(out, x, weight, eps);
    }
    fn softmax(&self, x: &mut [f32]) {
        Scalar.softmax(x);
    }
    fn dot(&self, a: &[f32], b: &[f32]) -> f32 {
        Scalar.dot(a, b)
    }
    fn axpy(&self, a: f32, x: &[f32], y: &mut [f32]) {
        Scalar.axpy(a, x, y);
    }
    fn silu_mul(&self, gate: &mut [f32], up: &[f32]) {
        Scalar.silu_mul(gate, up);
    }
    fn conv_silu(&self, data: &mut [f32], state: &mut [f32], weights: &[f32], channels: usize) {
        Scalar.conv_silu(data, state, weights, channels);
    }
    #[allow(clippy::too_many_arguments)]
    fn matmul(
        &self,
        w: &WeightMatrix<'_>,
        x: &[f32],
        xq: Option<&[u8]>,
        xq_k: Option<&[u8]>,
        tokens: usize,
        rows: core::ops::Range<usize>,
        out: &mut [f32],
    ) {
        if matches!(w.ty(), GgmlType::Q4_K | GgmlType::Q5_K | GgmlType::Q6_K) {
            self.inner.matmul(w, x, xq, xq_k, tokens, rows, out);
        } else {
            Scalar.matmul(w, x, xq, xq_k, tokens, rows, out);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn attention_head(
        &self,
        q: &[f32],
        k: &[f32],
        v: &[f32],
        kv_len: usize,
        head_dim: usize,
        scale: f32,
        scores: &mut [f32],
        out: &mut [f32],
    ) {
        Scalar.attention_head(q, k, v, kv_len, head_dim, scale, scores, out);
    }
    #[allow(clippy::too_many_arguments)]
    fn attention_head_f16(
        &self,
        q: &[f32],
        k: &[u16],
        v: &[u16],
        kv_len: usize,
        head_dim: usize,
        scale: f32,
        scores: &mut [f32],
        out: &mut [f32],
    ) {
        Scalar.attention_head_f16(q, k, v, kv_len, head_dim, scale, scores, out);
    }
    #[allow(clippy::too_many_arguments)]
    fn attention_head_q8(
        &self,
        q: &[f32],
        k: &[u8],
        v: &[u8],
        kv_len: usize,
        head_dim: usize,
        scale: f32,
        scores: &mut [f32],
        out: &mut [f32],
    ) {
        Scalar.attention_head_q8(q, k, v, kv_len, head_dim, scale, scores, out);
    }
    #[allow(clippy::too_many_arguments)]
    fn delta_net_step(
        &self,
        state: &mut [f32],
        q: &[f32],
        k: &[f32],
        v: &[f32],
        beta: f32,
        gate: f32,
        delta: &mut [f32],
        out: &mut [f32],
    ) {
        Scalar.delta_net_step(state, q, k, v, beta, gate, delta, out);
    }
}

fn greedy_token(logits: &[f32]) -> u32 {
    let mut best = 0usize;
    for (i, &v) in logits.iter().enumerate().skip(1) {
        if v > logits[best] {
            best = i;
        }
    }
    best as u32
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

struct Snapshot {
    tokens: Vec<u32>,
    logits: Vec<Vec<u32>>,
    recurrent: Vec<Vec<u32>>,
    conv: Vec<Vec<u32>>,
}

fn run(
    model: &Model<'_>,
    backend: &dyn Backend,
    pool: &dyn WorkerPool,
    prompt: &[u32],
    decode_steps: usize,
    rec_len: usize,
    conv_len: usize,
) -> Snapshot {
    let opts = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len: prompt.len() + decode_steps + 4,
        max_bytes: u64::MAX,
    };
    let mut session = Session::new(model, opts).expect("qwen35 K-quant session");
    let mut hook = NoHook;
    session
        .prefill(prompt, backend, pool, &mut hook)
        .expect("qwen35 K-quant prefill");
    let mut snap = Snapshot {
        tokens: Vec::new(),
        logits: Vec::new(),
        recurrent: Vec::new(),
        conv: Vec::new(),
    };
    let push_state = |s: &Session<'_, '_>, snap: &mut Snapshot| {
        snap.logits.push(bits(s.logits()));
        let mut rec = vec![0f32; rec_len];
        let mut conv = vec![0f32; conv_len];
        assert!(s.copy_qwen35_recurrent_state(&mut rec, &mut conv));
        snap.recurrent.push(bits(&rec));
        snap.conv.push(bits(&conv));
    };
    push_state(&session, &mut snap);
    for _ in 0..decode_steps {
        let tok = greedy_token(session.logits());
        snap.tokens.push(tok);
        session
            .decode(tok, backend, pool, &mut hook)
            .expect("qwen35 K-quant decode");
        push_state(&session, &mut snap);
    }
    snap
}

fn bit_mismatches(a: &[Vec<u32>], b: &[Vec<u32>]) -> usize {
    a.iter()
        .zip(b)
        .map(|(x, y)| x.iter().zip(y).filter(|(p, q)| p != q).count())
        .sum()
}

fn max_abs_diff(a: &[Vec<u32>], b: &[Vec<u32>]) -> f32 {
    let mut max = 0f32;
    for (x, y) in a.iter().zip(b) {
        for (&p, &q) in x.iter().zip(y) {
            let d = (f32::from_bits(p) - f32::from_bits(q)).abs();
            if d > max {
                max = d;
            }
        }
    }
    max
}

fn assert_same(label: &str, got: &Snapshot, want: &Snapshot) {
    let logit_diffs = bit_mismatches(&got.logits, &want.logits);
    let rec_diffs = bit_mismatches(&got.recurrent, &want.recurrent);
    let conv_diffs = bit_mismatches(&got.conv, &want.conv);
    assert_eq!(
        got.tokens, want.tokens,
        "{label}: greedy tokens differ; logit bit mismatches={logit_diffs} rec={rec_diffs} conv={conv_diffs}"
    );
    assert_eq!(logit_diffs, 0, "{label}: {logit_diffs} logits bits differ");
    assert_eq!(
        rec_diffs, 0,
        "{label}: {rec_diffs} recurrent state bits differ"
    );
    assert_eq!(
        conv_diffs, 0,
        "{label}: {conv_diffs} conv state bits differ"
    );
}

#[test]
fn qwen35_q4_k_m_scalar_vs_aarch64_byte_identical_workers_1_and_4() {
    let root = repo_root();
    let full = !cfg!(debug_assertions) || std::env::var_os("KQUANT_PARITY_FULL").is_some();
    if !full {
        println!("skipping real qwen35 Q4_K_M end-to-end byte-identity check in debug build");
        return;
    }
    let Some(path) = model_path(&root, "q4_k_m") else {
        if require_models() {
            panic!("missing qwen35 q4_k_m model under models/ or tools/models/.cache/models/");
        }
        println!("skipping qwen35 Q4_K_M end-to-end check: model not found");
        return;
    };
    let bytes = std::fs::read(&path).expect("read qwen35 Q4_K_M model");
    let gguf = Gguf::parse(&bytes, &Limits::default()).expect("parse qwen35 Q4_K_M gguf");
    let model = Model::load(&gguf).expect("load qwen35 Q4_K_M model");
    let plan = Session::plan(
        &model,
        &SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: 64,
            max_bytes: u64::MAX,
        },
    )
    .expect("session plan");
    let rec_len = (plan.recurrent_state_bytes() / 4) as usize;
    let conv_len = (plan.conv_history_bytes() / 4) as usize;
    // 20-token prompt crosses the default prefill chunk boundary (16 + 4)
    // so both batched token tiles and tail tokens run through the K kernels.
    let prompt: Vec<u32> = (0..20u32).map(|i| 100 + (i * 4099) % 150_000).collect();
    let decode_steps = 4;

    #[cfg(target_arch = "aarch64")]
    let features = CpuFeatures {
        neon: std::arch::is_aarch64_feature_detected!("neon"),
        fp16: std::arch::is_aarch64_feature_detected!("fp16"),
        dotprod: std::arch::is_aarch64_feature_detected!("dotprod"),
        i8mm: false,
        sve: false,
    };
    #[cfg(not(target_arch = "aarch64"))]
    let features = CpuFeatures::default();
    let scalar = Scalar;
    let aarch64 = Aarch64::new(features);
    let konly = KOnlyAarch64 {
        inner: Aarch64::new(features),
    };
    let inline = InlinePool;
    let four = ThreadedPool { workers: 4 };

    let scalar_w1 = run(
        &model,
        &scalar,
        &inline,
        &prompt,
        decode_steps,
        rec_len,
        conv_len,
    );
    let scalar_w4 = run(
        &model,
        &scalar,
        &four,
        &prompt,
        decode_steps,
        rec_len,
        conv_len,
    );
    let konly_w1 = run(
        &model,
        &konly,
        &inline,
        &prompt,
        decode_steps,
        rec_len,
        conv_len,
    );
    let konly_w4 = run(
        &model,
        &konly,
        &four,
        &prompt,
        decode_steps,
        rec_len,
        conv_len,
    );

    assert_same("scalar W1 vs scalar W4", &scalar_w4, &scalar_w1);
    assert_same(
        "aarch64-K Q3 kernels W1 vs scalar W1",
        &konly_w1,
        &scalar_w1,
    );
    assert_same(
        "aarch64-K Q3 kernels W4 vs scalar W4",
        &konly_w4,
        &scalar_w4,
    );
    assert_same(
        "aarch64-K Q3 kernels W4 vs scalar W1",
        &konly_w4,
        &scalar_w1,
    );

    // Full AArch64 (including the documented tolerance-equal non-K NEON
    // kernels) is worker-count invariant, and its greedy tokens agree with
    // scalar here; report the residual logit difference for the record.
    let aarch64_w1 = run(
        &model,
        &aarch64,
        &inline,
        &prompt,
        decode_steps,
        rec_len,
        conv_len,
    );
    let aarch64_w4 = run(
        &model,
        &aarch64,
        &four,
        &prompt,
        decode_steps,
        rec_len,
        conv_len,
    );
    let full_logit_mismatches = bit_mismatches(&aarch64_w1.logits, &scalar_w1.logits);
    let full_max_diff = max_abs_diff(&aarch64_w1.logits, &scalar_w1.logits);
    assert_eq!(
        aarch64_w1.tokens, scalar_w1.tokens,
        "full aarch64 greedy tokens differ from scalar"
    );
    assert_same("full aarch64 W1 vs W4", &aarch64_w4, &aarch64_w1);
    eprintln!(
        "qwen35 Q4_K_M end-to-end byte identity (Q3 K kernels, non-K ops scalar): {} logits ({} snapshots), {} tokens, {} rec/conv states — zero differing bits; full aarch64 vs scalar: {full_logit_mismatches} logit bits differ (max |diff| {full_max_diff:.6}, pre-existing non-K NEON ops), tokens equal, W1==W4 byte-identical",
        scalar_w1.logits[0].len(),
        scalar_w1.logits.len(),
        scalar_w1.tokens.len(),
        scalar_w1.recurrent.len()
    );
}
