//! End-to-end parity against reference vectors produced by pinned llama.cpp
//! (see tools/models/parity.sh and tests/vectors/*.json).
//! Skipped with a clear message when the model files are absent.
//!
//! Full 64-token generation is checked for the small TinyStories models.
//! Large models (TinyLlama 1.1B, SmolLM2-135M) are checked over all 64 tokens
//! in release builds or with `--features large-model-full-parity`; a debug
//! `cargo test` skips them because unoptimized 64-token generation takes
//! minutes (parity.sh always checks all 64 tokens for both backends). Both
//! scalar and aarch64 backends are exercised here; cases are skipped when
//! model files are absent.

#[path = "../../../tests/support/json.rs"]
mod json;

use backend_aarch64::Aarch64;
use compute::Backend;
use inference_core::{Model, NoHook, Sampler, SamplerConfig, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_hosted::{detect_cpu_features, ThreadPool};
use std::path::PathBuf;
use tokenizer::Tokenizer;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn require_models() -> bool {
    std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1")
}

/// (model name, weights, full generation, logit tolerance).
///
/// Large-model tolerance 0.5 absolute (H-N6): worst observed residual is
/// 0.412776 (SmolLM2-135M Q8_0 aarch64, step 3 token 16438). The f64 reference
/// example (`cargo run --release -p platform-hosted --example f64_reference --
/// smollm2-135m-q8_0 quant`) shows llama.cpp/engine deviations of comparable
/// magnitude around f64 (aarch64-f64 = 0.0478 vs llama-f64 = 0.3650 there),
/// i.e. f32 accumulation order, not a semantic difference; see
/// docs/inference.md §Verified results.
const CASES: &[(&str, &str, bool, f32)] = &[
    ("stories15M", "f32", true, 0.1),
    ("stories15M", "f16", true, 0.1),
    ("stories15M", "q8_0", true, 0.1),
    ("stories15M", "q4_0", true, 0.1),
    ("stories260K", "f32", true, 0.1),
    ("stories260K", "f16", true, 0.1),
    ("stories260K", "q8_0", true, 0.1),
    ("stories260K", "q4_0", true, 0.1),
    ("tinyllama-1.1b", "q8_0", false, 0.5),
    ("tinyllama-1.1b", "q4_0", false, 0.5),
    ("smollm2-135m", "q8_0", true, 0.5),
    ("smollm2-135m", "q4_0", true, 0.5),
];

fn run_case(
    backend: &dyn Backend,
    pool: &ThreadPool,
    name: &str,
    weights: &str,
    full: bool,
    tol: f32,
) -> Option<f32> {
    let root = repo_root();
    let model_path = root.join(format!("models/{name}-{weights}.gguf"));
    if !model_path.exists() {
        if require_models() {
            panic!(
                "missing model for parity {name}-{weights}: {} (run tools/models/fetch.sh)",
                model_path.display()
            );
        }
        println!(
            "skipping parity for {name}-{weights}: {} not found (run tools/models/fetch.sh)",
            model_path.display()
        );
        return None;
    }
    // Large models: all 64 tokens in release or with the feature; debug
    // builds skip them (unoptimized 64-token generation takes minutes).
    let large = name.starts_with("tinyllama") || name.starts_with("smollm2");
    if large && cfg!(debug_assertions) && !cfg!(feature = "large-model-full-parity") {
        println!(
            "skipping large-model parity for {name}-{weights} in debug build (use --release or --features large-model-full-parity)"
        );
        return None;
    }

    let vec_text =
        std::fs::read_to_string(root.join(format!("tests/vectors/{name}-{weights}.json")))
            .expect("read reference vector");
    let doc = json::parse(&vec_text).expect("parse vector json");
    let bytes = std::fs::read(&model_path).expect("read model");
    // `Gguf` borrows `bytes`; keep both alive in this scope.
    let gguf = Gguf::parse(&bytes, &Limits::default()).expect("parse gguf");
    let tok = Tokenizer::from_gguf(&gguf).expect("tokenizer");
    let model = Model::load(&gguf).expect("model");
    let mut session = Session::new(
        &model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: model.config.max_seq_len,
            max_bytes: u64::MAX,
        },
    )
    .expect("session");
    let mut sampler = Sampler::new(SamplerConfig::GREEDY, model.config.vocab_size);

    let prompt = doc.get("prompt").and_then(|x| x.as_str()).expect("prompt");
    let want_prompt: Vec<u32> = doc
        .get("prompt_tokens")
        .and_then(|x| x.as_arr())
        .expect("prompt_tokens")
        .iter()
        .map(|x| x.as_u64().unwrap() as u32)
        .collect();
    let mut prompt_tokens = Vec::new();
    tok.encode(
        prompt,
        tok.add_bos,
        model.config.max_seq_len,
        &mut prompt_tokens,
    )
    .expect("encode prompt");
    assert_eq!(prompt_tokens, want_prompt, "{name}-{weights} prompt tokens");

    let want_generated: Vec<u32> = doc
        .get("generated")
        .and_then(|x| x.as_arr())
        .expect("generated")
        .iter()
        .map(|x| x.as_u64().unwrap() as u32)
        .collect();
    let want_top: Vec<Vec<(u32, f32)>> = doc
        .get("top_logits")
        .and_then(|x| x.as_arr())
        .expect("top_logits")
        .iter()
        .map(|step| {
            step.as_arr()
                .unwrap()
                .iter()
                .map(|pair| {
                    let p = pair.as_arr().unwrap();
                    (p[0].as_u64().unwrap() as u32, p[1].as_f64().unwrap() as f32)
                })
                .collect()
        })
        .collect();

    session
        .prefill(&prompt_tokens, backend, pool, &mut NoHook)
        .expect("prefill");
    let mut max_diff = 0f32;
    let full = full || large;
    let steps = if full { want_generated.len() } else { 1 };
    for step in 0..steps {
        if step < want_top.len() {
            for &(id, want_v) in &want_top[step] {
                let got_v = session.logits()[id as usize];
                let diff = (got_v - want_v).abs();
                max_diff = max_diff.max(diff);
                assert!(
                    diff <= tol,
                    "{name}-{weights} logit[{id}] step {step}: got {got_v} want {want_v} diff {diff} > {tol}"
                );
            }
        }
        let next = sampler.sample(session.logits());
        assert_eq!(
            next, want_generated[step],
            "{name}-{weights} token mismatch at generated index {step}"
        );
        if step + 1 < steps {
            session
                .decode(next, backend, pool, &mut NoHook)
                .expect("decode");
        }
    }
    Some(max_diff)
}

#[test]
fn llama_cpp_parity_vectors() {
    let pool = ThreadPool::new(4);
    let scalar = backend_scalar::Scalar;
    let aarch64 = Aarch64::new(detect_cpu_features());
    let mut checked = 0usize;
    let mut skipped = 0usize;
    let mut max_logit_diff = 0f32;

    for &(name, weights, full, tol) in CASES {
        let backends: &[(&str, &dyn Backend)] = &[("scalar", &scalar), ("aarch64", &aarch64)];
        for (backend_name, backend) in backends {
            match run_case(*backend, &pool, name, weights, full, tol) {
                Some(diff) => {
                    checked += 1;
                    max_logit_diff = max_logit_diff.max(diff);
                    if full || name.starts_with("tinyllama") || name.starts_with("smollm2") {
                        eprintln!("{name}-{weights} {backend_name}: max |logit diff| = {diff:.6}");
                    }
                }
                None => skipped += 1,
            }
        }
    }
    if checked == 0 {
        assert_eq!(skipped, CASES.len() * 2);
        if require_models() {
            panic!("no parity vectors checked: no models fetched; run tools/models/fetch.sh");
        }
        println!("skipping all parity vectors: no models fetched; run tools/models/fetch.sh");
    } else {
        eprintln!("parity vectors checked: {checked}, max |logit diff| = {max_logit_diff:.6}");
    }
}
