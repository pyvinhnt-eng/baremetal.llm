//! Shared helpers for the Phase 16 reliability suite (tests live in `tests/`).
//!
//! Long variants are enabled with `RELIABILITY_LONG=1` (`tools/validate.sh --long`).

use std::path::PathBuf;

pub const SMOLLM2: &str = "smollm2-135m-instruct-q4_0.gguf";
pub const TINY: &str = "stories260K-q4_0.gguf";

/// True when the long (sustained) variants should run.
pub fn long() -> bool {
    std::env::var("RELIABILITY_LONG").is_ok_and(|v| v == "1")
}

/// Path under `RELIABILITY_MODEL_DIR` or this checkout's `models/` directory.
pub fn model_path(file: &str) -> Option<PathBuf> {
    let directory = std::env::var_os("RELIABILITY_MODEL_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models"),
        PathBuf::from,
    );
    let p = directory.join(file);
    if p.is_file() {
        Some(p)
    } else {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!(
                "missing reliability model: {} (run tools/models/fetch.sh)",
                p.display()
            );
        }
        println!(
            "SKIP: {} not found (run tools/models/fetch.sh)",
            p.display()
        );
        None
    }
}

/// Smoke-test the engine cases on a tiny model in debug workspace tests.
pub fn engine_model() -> &'static str {
    if cfg!(debug_assertions) {
        TINY
    } else {
        SMOLLM2
    }
}

pub fn model_bytes(file: &str) -> Option<Vec<u8>> {
    let path = model_path(file)?;
    Some(std::fs::read(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display())))
}

/// Deterministic greedy generation: prefill `prompt`, then `n` greedy tokens.
pub fn greedy_tokens(
    session: &mut inference_core::Session<'_, '_>,
    backend: &dyn compute::Backend,
    pool: &dyn platform_api::WorkerPool,
    prompt: &[u32],
    n: usize,
) -> Vec<u32> {
    use inference_core::{NoHook, Sampler, SamplerConfig};
    let mut sampler = Sampler::new(SamplerConfig::GREEDY, session.vocab_size());
    session.prefill(prompt, backend, pool, &mut NoHook).unwrap();
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let t = sampler.sample(session.logits());
        out.push(t);
        session.decode(t, backend, pool, &mut NoHook).unwrap();
    }
    out
}

/// A model that borrows its weights from the fixture's GGUF bytes.
#[derive(Debug)]
pub struct Fixture<'a> {
    pub model: inference_core::Model<'a>,
    pub tokenizer: tokenizer::Tokenizer,
    pub tpl: inference_core::chat::ChatTemplate,
    pub end_turn: Option<u32>,
}

impl<'a> Fixture<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        let gguf = model_format::Gguf::parse(bytes, &model_format::Limits::default()).unwrap();
        let template = match gguf.get("tokenizer.chat_template") {
            Some(model_format::MetaValue::Str(s)) => Some(s),
            _ => None,
        };
        let tokenizer = tokenizer::Tokenizer::from_gguf(&gguf).unwrap();
        let model = inference_core::Model::load(&gguf).unwrap();
        let tpl = inference_core::chat::ChatTemplate::detect(template);
        let end_turn = inference_core::chat::end_of_turn_token(tpl, &tokenizer);
        Self {
            model,
            tokenizer,
            tpl,
            end_turn,
        }
    }

    pub fn session(&self, context_len: usize) -> inference_core::Session<'_, 'a> {
        inference_core::Session::new(
            &self.model,
            inference_core::SessionOptions {
                kv_type: inference_core::KvType::F32,
                context_len: context_len.min(self.model.config.max_seq_len),
                max_bytes: u64::MAX,
            },
        )
        .unwrap()
    }

    /// Templated user-turn ids.
    pub fn user_ids(&self, text: &str, first: bool) -> Vec<u32> {
        inference_core::chat::user_turn_tokens(self.tpl, &self.tokenizer, text, first)
    }
}

// ---------------------------------------------------------- synthetic model

const SYNTH_VOCAB: usize = 16;
const SYNTH_DIM: usize = 8;
const SYNTH_HIDDEN: usize = 12;
const SYNTH_LAYERS: usize = 2;
const SYNTH_HEADS: usize = 2;
const SYNTH_KV_HEADS: usize = 1;
const SYNTH_HEAD_DIM: usize = SYNTH_DIM / SYNTH_HEADS;
const SYNTH_MAX_SEQ: usize = 32;
const SYNTH_KV_DIM: usize = SYNTH_KV_HEADS * SYNTH_HEAD_DIM;

fn push_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}
fn kv_str(out: &mut Vec<u8>, key: &str, val: &str) {
    push_str(out, key);
    out.extend_from_slice(&8u32.to_le_bytes());
    push_str(out, val);
}
fn kv_u32(out: &mut Vec<u8>, key: &str, val: u32) {
    push_str(out, key);
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&val.to_le_bytes());
}
fn kv_f32(out: &mut Vec<u8>, key: &str, val: f32) {
    push_str(out, key);
    out.extend_from_slice(&6u32.to_le_bytes());
    out.extend_from_slice(&val.to_le_bytes());
}
fn kv_str_array(out: &mut Vec<u8>, key: &str, vals: &[String]) {
    push_str(out, key);
    out.extend_from_slice(&9u32.to_le_bytes());
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
    for v in vals {
        push_str(out, v);
    }
}
fn synth_weights(seed: u64, n: usize, scale: f32, bias: f32) -> Vec<f32> {
    let mut x = seed;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let u = ((x >> 33) as u32) as f32 / (u32::MAX as f32 * 0.5) - 1.0;
        out.push(bias + u * scale);
    }
    out
}

/// Small deterministic synthetic Llama GGUF (F32 weights, 2 layers, dim 8,
/// vocab 16, context 32) matching the inference-core conversation fixture.
/// Used by host lifecycle tests so they run without fetched model files.
pub fn synthetic_gguf() -> Vec<u8> {
    struct LayerW {
        attn_norm: Vec<f32>,
        ffn_norm: Vec<f32>,
        attn_q: Vec<f32>,
        attn_k: Vec<f32>,
        attn_v: Vec<f32>,
        attn_output: Vec<f32>,
        ffn_gate: Vec<f32>,
        ffn_up: Vec<f32>,
        ffn_down: Vec<f32>,
    }
    let mut seed = 10u64;
    let mut next = |n: usize, scale: f32, bias: f32| {
        seed += 1;
        synth_weights(seed, n, scale, bias)
    };
    let token_embd = next(SYNTH_VOCAB * SYNTH_DIM, 0.4, 0.0);
    let output = next(SYNTH_VOCAB * SYNTH_DIM, 0.4, 0.0);
    let output_norm = next(SYNTH_DIM, 0.2, 1.0);
    let mut layers = Vec::new();
    for _ in 0..SYNTH_LAYERS {
        layers.push(LayerW {
            attn_norm: next(SYNTH_DIM, 0.2, 1.0),
            ffn_norm: next(SYNTH_DIM, 0.2, 1.0),
            attn_q: next(SYNTH_DIM * SYNTH_DIM, 0.25, 0.0),
            attn_k: next(SYNTH_KV_DIM * SYNTH_DIM, 0.25, 0.0),
            attn_v: next(SYNTH_KV_DIM * SYNTH_DIM, 0.25, 0.0),
            attn_output: next(SYNTH_DIM * SYNTH_DIM, 0.25, 0.0),
            ffn_gate: next(SYNTH_HIDDEN * SYNTH_DIM, 0.25, 0.0),
            ffn_up: next(SYNTH_HIDDEN * SYNTH_DIM, 0.25, 0.0),
            ffn_down: next(SYNTH_DIM * SYNTH_HIDDEN, 0.25, 0.0),
        });
    }
    let mut names: Vec<String> = Vec::new();
    for i in 0..SYNTH_LAYERS {
        for s in [
            "attn_norm.weight",
            "ffn_norm.weight",
            "attn_q.weight",
            "attn_k.weight",
            "attn_v.weight",
            "attn_output.weight",
            "ffn_gate.weight",
            "ffn_up.weight",
            "ffn_down.weight",
        ] {
            names.push(format!("blk.{i}.{s}"));
        }
    }
    let mut entries: Vec<(&str, Vec<u64>, &[f32])> = Vec::new();
    entries.push((
        "token_embd.weight",
        vec![SYNTH_DIM as u64, SYNTH_VOCAB as u64],
        &token_embd,
    ));
    entries.push(("output_norm.weight", vec![SYNTH_DIM as u64], &output_norm));
    entries.push((
        "output.weight",
        vec![SYNTH_DIM as u64, SYNTH_VOCAB as u64],
        &output,
    ));
    let mut k = 0;
    for l in &layers {
        entries.push((&names[k], vec![SYNTH_DIM as u64], &l.attn_norm));
        k += 1;
        entries.push((&names[k], vec![SYNTH_DIM as u64], &l.ffn_norm));
        k += 1;
        entries.push((
            &names[k],
            vec![SYNTH_DIM as u64, SYNTH_DIM as u64],
            &l.attn_q,
        ));
        k += 1;
        entries.push((
            &names[k],
            vec![SYNTH_DIM as u64, SYNTH_KV_DIM as u64],
            &l.attn_k,
        ));
        k += 1;
        entries.push((
            &names[k],
            vec![SYNTH_DIM as u64, SYNTH_KV_DIM as u64],
            &l.attn_v,
        ));
        k += 1;
        entries.push((
            &names[k],
            vec![SYNTH_DIM as u64, SYNTH_DIM as u64],
            &l.attn_output,
        ));
        k += 1;
        entries.push((
            &names[k],
            vec![SYNTH_DIM as u64, SYNTH_HIDDEN as u64],
            &l.ffn_gate,
        ));
        k += 1;
        entries.push((
            &names[k],
            vec![SYNTH_DIM as u64, SYNTH_HIDDEN as u64],
            &l.ffn_up,
        ));
        k += 1;
        entries.push((
            &names[k],
            vec![SYNTH_HIDDEN as u64, SYNTH_DIM as u64],
            &l.ffn_down,
        ));
        k += 1;
    }
    let mut offsets = Vec::with_capacity(entries.len());
    let mut off = 0u64;
    for (_, _, data) in &entries {
        offsets.push(off);
        off += (data.len() * 4) as u64;
        off = off.div_ceil(32) * 32;
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    out.extend_from_slice(&11u64.to_le_bytes());
    let mut kv = Vec::new();
    kv_str(&mut kv, "general.architecture", "llama");
    let tokens: Vec<String> = (0..SYNTH_VOCAB).map(|i| format!("t{i}")).collect();
    kv_str_array(&mut kv, "tokenizer.ggml.tokens", &tokens);
    kv_u32(&mut kv, "llama.embedding_length", SYNTH_DIM as u32);
    kv_u32(&mut kv, "llama.feed_forward_length", SYNTH_HIDDEN as u32);
    kv_u32(&mut kv, "llama.block_count", SYNTH_LAYERS as u32);
    kv_u32(&mut kv, "llama.attention.head_count", SYNTH_HEADS as u32);
    kv_u32(
        &mut kv,
        "llama.attention.head_count_kv",
        SYNTH_KV_HEADS as u32,
    );
    kv_u32(&mut kv, "llama.context_length", SYNTH_MAX_SEQ as u32);
    kv_f32(&mut kv, "llama.rope.freq_base", 10_000.0);
    kv_f32(&mut kv, "llama.attention.layer_norm_rms_epsilon", 1e-5);
    kv_u32(&mut kv, "llama.rope.dimension_count", SYNTH_HEAD_DIM as u32);
    out.extend_from_slice(&kv);
    for ((name, dims, _), offset) in entries.iter().zip(offsets.iter()) {
        push_str(&mut out, name);
        out.extend_from_slice(&(dims.len() as u32).to_le_bytes());
        for &d in dims {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
    }
    while !out.len().is_multiple_of(32) {
        out.push(0);
    }
    let data_start = out.len();
    for ((_, _, data), offset) in entries.iter().zip(offsets.iter()) {
        let want = data_start + *offset as usize;
        assert_eq!(out.len(), want);
        for &v in data.iter() {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}
