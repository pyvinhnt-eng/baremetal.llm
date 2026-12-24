//! Whole-model prefill parity for batched F32 attention.
//!
//! The batched kernel (`Aarch64::attention_head_batch`) must produce the same
//! prefill logits bit-for-bit as the old per-token path. `PerToken` delegates
//! every `Backend` method to `Aarch64` except `attention_head_batch`, which is
//! left as the trait default that calls `attention_head` once per token, so
//! both runs use identical projections, norms and KV stores and differ only
//! in the attention kernel. Checked on stories15M and SmolLM2 with several
//! prefill chunk sizes and worker counts.
//! Skipped with a message when the model files are absent, and in debug builds
//! because unoptimised prefills are slow.

use backend_aarch64::Aarch64;
use compute::{Activation, Backend, WeightMatrix};
use inference_core::{KvType, Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_hosted::{detect_cpu_features, ThreadPool};
use std::ops::Range;
use std::path::PathBuf;

const PREFILL_BATCHES: [usize; 3] = [16, 32, 64];
const WORKERS: [usize; 3] = [1, 3, 4];
const PROMPT_LEN: usize = 127;

/// Delegates everything to `inner`, leaving `attention_head_batch` at the
/// per-token trait default.
struct PerToken<'a>(&'a Aarch64);

impl Backend for PerToken<'_> {
    fn lost(&self) -> bool {
        self.0.lost()
    }

    fn name(&self) -> &'static str {
        self.0.name()
    }
    fn matvec(
        &self,
        w: &WeightMatrix<'_>,
        x: &Activation<'_>,
        rows: Range<usize>,
        out: &mut [f32],
    ) {
        self.0.matvec(w, x, rows, out)
    }
    fn quantize_row_q8_0(&self, x: &[f32], out: &mut [u8]) {
        self.0.quantize_row_q8_0(x, out)
    }
    fn quantize_row_q8_k(&self, x: &[f32], out: &mut [u8]) {
        self.0.quantize_row_q8_k(x, out)
    }
    fn rmsnorm(&self, out: &mut [f32], x: &[f32], weight: &[f32], eps: f32) {
        self.0.rmsnorm(out, x, weight, eps)
    }
    fn softmax(&self, x: &mut [f32]) {
        self.0.softmax(x)
    }
    fn dot(&self, a: &[f32], b: &[f32]) -> f32 {
        self.0.dot(a, b)
    }
    fn axpy(&self, a: f32, x: &[f32], y: &mut [f32]) {
        self.0.axpy(a, x, y)
    }
    fn silu_mul(&self, gate: &mut [f32], up: &[f32]) {
        self.0.silu_mul(gate, up)
    }
    fn conv_silu(&self, data: &mut [f32], state: &mut [f32], weights: &[f32], channels: usize) {
        self.0.conv_silu(data, state, weights, channels)
    }
    #[allow(clippy::too_many_arguments)]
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
        self.0.matmul(w, x, xq, xq_k, tokens, rows, out)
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
        self.0
            .attention_head_f16(q, k, v, kv_len, head_dim, scale, scores, out)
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
        self.0
            .attention_head_q8(q, k, v, kv_len, head_dim, scale, scores, out)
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
        self.0
            .attention_head(q, k, v, kv_len, head_dim, scale, scores, out)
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
        self.0
            .delta_net_step(state, q, k, v, beta, gate, delta, out)
    }
}

fn prefill_bits(
    model: &Model<'_>,
    prompt: &[u32],
    backend: &dyn Backend,
    pool: &ThreadPool,
    prefill_batch: usize,
) -> Vec<u32> {
    let opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: model.config.max_seq_len.min(256),
        max_bytes: u64::MAX,
    };
    let mut session = Session::new_with_prefill_batch(model, opts, prefill_batch).expect("session");
    session
        .prefill(prompt, backend, pool, &mut NoHook)
        .expect("prefill");
    session.logits().iter().map(|x| x.to_bits()).collect()
}

fn check_model(filename: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = root.join("models").join(filename);
    if !path.exists() {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!(
                "missing model for attention_batch_parity: {}",
                path.display()
            );
        }
        println!(
            "skipping: {} not found (run tools/models/fetch.sh)",
            path.display()
        );
        return;
    }
    if cfg!(debug_assertions) {
        println!("skipping in debug build (whole-model prefills are slow unoptimised)");
        return;
    }
    let bytes = std::fs::read(&path).expect("read model");
    let gguf = Gguf::parse(&bytes, &Limits::default()).expect("parse gguf");
    let model = Model::load(&gguf).expect("load model");
    let vocab = model.config.vocab_size as u32;
    let prompt: Vec<u32> = (0..PROMPT_LEN as u32)
        .map(|i| 3 + (i.wrapping_mul(2654435761) % (vocab - 3)))
        .collect();
    let backend = Aarch64::new(detect_cpu_features());
    let per_token = PerToken(&backend);
    for prefill_batch in PREFILL_BATCHES {
        for workers in WORKERS {
            let pool = ThreadPool::new(workers);
            let want = prefill_bits(&model, &prompt, &per_token, &pool, prefill_batch);
            let got = prefill_bits(&model, &prompt, &backend, &pool, prefill_batch);
            assert_eq!(want.len(), got.len());
            let first = want.iter().zip(&got).position(|(a, b)| a != b);
            assert!(
                first.is_none(),
                "{filename} batch={prefill_batch} workers={workers}: logit {} differs (per-token {:?} vs batched {:?})",
                first.unwrap(),
                f32::from_bits(want[first.unwrap()]),
                f32::from_bits(got[first.unwrap()]),
            );
        }
    }
}

#[test]
fn attention_batch_prefill_logits_bit_identical_stories15m() {
    check_model("stories15M-q4_0.gguf");
}

#[test]
fn attention_batch_prefill_logits_bit_identical_smollm2() {
    check_model("smollm2-135m-q4_0.gguf");
}
