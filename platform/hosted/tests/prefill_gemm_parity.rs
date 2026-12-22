//! G2/G4/G6 end-to-end parity gate for the register-blocked Q4_0x4/Q8_0x4
//! prefill GEMM and multi-worker prefill paths.
//!
//! Loads the same 128-token prompt through the default repacked Q4_0x4 /
//! Q8_0x4 model path and through the unchanged plain GGUF path on 1/2/3/4-worker
//! `ThreadPool`s and asserts that every greedy token, every logit's exact bits
//! after prefill and decode steps, and (for Qwen3.5) the recurrent DeltaNet and
//! causal-conv state byte-for-byte match the 1-worker plain-Q4_0 reference.
//! Skipped with a message when the model files are absent; skipped in debug
//! builds because the unoptimized 128-token prefill of Qwen3.5 is slow.

use backend_aarch64::Aarch64;
use inference_core::{
    repack_q4_0x4, repack_q8_0x4, Model, NoHook, Sampler, SamplerConfig, Session, SessionOptions,
};
use model_format::{Gguf, Limits};
use platform_api::WorkerPool;
use platform_hosted::{detect_cpu_features, ThreadPool};
use std::path::PathBuf;
use tokenizer::Tokenizer;

const DECODE_STEPS: usize = 4;
const PROMPT_TOKENS: usize = 128;
const PREFILL_BATCHES: [usize; 4] = [16, 32, 64, 128];

fn prompt_tokens(tok: &Tokenizer) -> Vec<u32> {
    let sentence =
        "The history of computing spans many decades of innovation in hardware and software design.";
    let mut text = vec![sentence; 8];
    text.push("one two three four five six seven eight");
    let prompt = text.join(" ");
    let mut ids = Vec::new();
    tok.encode(&prompt, tok.add_bos, 512, &mut ids)
        .expect("tokenize prompt");
    assert_eq!(ids.len(), PROMPT_TOKENS, "prompt token count");
    ids
}

fn bits_hash(bits: &[u32]) -> u64 {
    bits.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn load(bytes: &[u8]) -> Model<'_> {
    let gguf = Gguf::parse(bytes, &Limits::default()).expect("parse gguf");
    Model::load(&gguf).expect("load model")
}

#[derive(Debug, PartialEq, Eq)]
struct RunResult {
    tokens: Vec<u32>,
    logits_bits: Vec<Vec<u32>>,
    states: Vec<(Vec<u32>, Vec<u32>)>,
}

fn state_bits(session: &Session<'_, '_>, rec_len: usize, conv_len: usize) -> (Vec<u32>, Vec<u32>) {
    if rec_len == 0 && conv_len == 0 {
        return (Vec::new(), Vec::new());
    }
    let mut rec = vec![0f32; rec_len];
    let mut conv = vec![0f32; conv_len];
    assert!(
        session.copy_qwen35_recurrent_state(&mut rec, &mut conv),
        "copy Qwen3.5 recurrent/conv state"
    );
    (
        rec.iter().map(|x| x.to_bits()).collect(),
        conv.iter().map(|x| x.to_bits()).collect(),
    )
}

fn run(
    model: &Model<'_>,
    prompt: &[u32],
    backend: &Aarch64,
    pool: &dyn WorkerPool,
    prefill_batch: usize,
) -> RunResult {
    let opts = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len: 256,
        max_bytes: u64::MAX,
    };
    let plan = Session::plan_with_prefill_batch(model, &opts, prefill_batch).expect("session plan");
    let rec_len = (plan.recurrent_state_bytes() / 4) as usize;
    let conv_len = (plan.conv_history_bytes() / 4) as usize;
    let mut session = Session::new_with_prefill_batch(model, opts, prefill_batch).expect("session");
    session
        .prefill(prompt, backend, pool, &mut NoHook)
        .expect("prefill");
    let mut sampler = Sampler::new(SamplerConfig::GREEDY, model.config.vocab_size);
    let mut result = RunResult {
        tokens: Vec::new(),
        logits_bits: Vec::new(),
        states: Vec::new(),
    };
    let bits =
        |s: &Session<'_, '_>| -> Vec<u32> { s.logits().iter().map(|x| x.to_bits()).collect() };
    result.logits_bits.push(bits(&session));
    result.states.push(state_bits(&session, rec_len, conv_len));
    let mut next = sampler.sample(session.logits());
    for step in 0..DECODE_STEPS {
        result.tokens.push(next);
        if step + 1 < DECODE_STEPS {
            session
                .decode(next, backend, pool, &mut NoHook)
                .expect("decode");
            result.logits_bits.push(bits(&session));
            result.states.push(state_bits(&session, rec_len, conv_len));
            next = sampler.sample(session.logits());
        }
    }
    result
}

fn check(name: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = root.join("models").join(name);
    if !path.exists() {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!("missing model for prefill_gemm_parity: {}", path.display());
        }
        println!(
            "skipping: {} not found (run tools/models/fetch.sh)",
            path.display()
        );
        return;
    }
    if cfg!(debug_assertions) {
        println!("skipping in debug build (128-token prefill is slow unoptimised)");
        return;
    }
    let plain_bytes = std::fs::read(&path).expect("read model");
    let mut packed_bytes = plain_bytes.clone();
    let mut shards = [&mut packed_bytes[..]];
    let proof4 = repack_q4_0x4(&mut shards, &Limits::default(), &mut || true).expect("repack q4");
    let proof8 = repack_q8_0x4(&mut shards, &Limits::default(), &mut || true).expect("repack q8");
    assert!(
        proof4.tensors() + proof8.tensors() > 0,
        "{name}: nothing repacked"
    );
    assert_eq!(packed_bytes.len(), plain_bytes.len());

    let plain_model = load(&plain_bytes);
    let tok = Tokenizer::from_gguf(
        &Gguf::parse(&plain_bytes, &Limits::default()).expect("parse gguf for tokenizer"),
    )
    .expect("tokenizer");
    let prompt = prompt_tokens(&tok);
    let mut packed_model = load(&packed_bytes);
    packed_model
        .adopt_q4_0x4(&proof4)
        .expect("adopt repacked Q4_0 weights");
    packed_model
        .adopt_q8_0x4(&proof8)
        .expect("adopt repacked Q8_0 weights");

    let backend = Aarch64::new(detect_cpu_features());
    assert!(PREFILL_BATCHES.contains(&platform_hosted::HOSTED_PREFILL_BATCH));
    let reference = run(
        &plain_model,
        &prompt,
        &backend,
        &ThreadPool::new(1),
        PREFILL_BATCHES[0],
    );
    let hashes: Vec<u64> = reference
        .logits_bits
        .iter()
        .map(|bits| bits_hash(bits))
        .collect();
    for prefill_batch in PREFILL_BATCHES {
        for workers in [1usize, 2, 3, 4] {
            let pool = ThreadPool::new(workers);
            let plain = run(&plain_model, &prompt, &backend, &pool, prefill_batch);
            assert_eq!(
                plain, reference,
                "{name}: plain chunk={prefill_batch} workers={workers} tokens/logits/state differ from chunk=16 workers=1 reference"
            );
            let packed = run(&packed_model, &prompt, &backend, &pool, prefill_batch);
            assert_eq!(
                packed, reference,
                "{name}: packed chunk={prefill_batch} workers={workers} tokens/logits/state differ from plain chunk=16 workers=1 reference"
            );
        }
    }
    println!(
        "{name}: 128-token prefill + {DECODE_STEPS} greedy steps tokens/logits/state bit-exact across chunks={PREFILL_BATCHES:?} and workers=1,2,3,4 (packed vs plain; hosted chunk={}) logits_hashes={hashes:x?} tokens={:?}",
        platform_hosted::HOSTED_PREFILL_BATCH,
        reference.tokens
    );
}

#[test]
fn smollm2_q4_0x4_prefill_gemm_bit_identical() {
    check("smollm2-135m-q4_0.gguf");
}

#[test]
fn qwen35_q4_0x4_prefill_gemm_bit_identical() {
    check("qwen3.5-0.8b-q4_0.gguf");
}

/// Phase 21 Q4: Qwen3.5-0.8B Q4_K_M prefill/decode bit identity across
/// 1/2/3/4 workers and 16/32/64/128-token prefill chunks. This covers the
/// Q8_K token-tile slicing in `matmul_pooled` (each 16-token tile must receive
/// its own Q8_K activation rows). Independent of the Q4_0 repack cases above.
#[test]
fn qwen35_q4_k_m_prefill_gemm_bit_identical() {
    if cfg!(debug_assertions) {
        println!("skipping real qwen35 Q4_K_M prefill parity in debug build (run --release)");
        return;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let name = "qwen3.5-0.8b-q4_k_m.gguf";
    let candidates = [
        root.join("models").join(name),
        root.join("tools/models/.cache/models").join(name),
    ];
    let Some(path) = candidates.into_iter().find(|p| p.exists()) else {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!("missing model for Q4_K_M prefill_gemm_parity: {name}");
        }
        println!("skipping Q4_K_M prefill parity: {name} not found");
        return;
    };
    let bytes = std::fs::read(&path).expect("read Q4_K_M model");
    let gguf = Gguf::parse(&bytes, &Limits::default()).expect("parse Q4_K_M gguf");
    let tok = Tokenizer::from_gguf(&gguf).expect("Q4_K_M tokenizer");
    let prompt = prompt_tokens(&tok);
    assert_eq!(prompt.len(), PROMPT_TOKENS, "Q4_K_M prompt token count");
    let model = Model::load(&gguf).expect("load Q4_K_M model");
    let backend = Aarch64::new(detect_cpu_features());
    assert!(PREFILL_BATCHES.contains(&platform_hosted::HOSTED_PREFILL_BATCH));

    let reference = run(
        &model,
        &prompt,
        &backend,
        &ThreadPool::new(1),
        PREFILL_BATCHES[0],
    );
    let hashes: Vec<u64> = reference
        .logits_bits
        .iter()
        .map(|bits| bits_hash(bits))
        .collect();
    for prefill_batch in PREFILL_BATCHES {
        for workers in [1usize, 2, 3, 4] {
            let pool = ThreadPool::new(workers);
            let got = run(&model, &prompt, &backend, &pool, prefill_batch);
            assert_eq!(
                got, reference,
                "Q4_K_M: chunk={prefill_batch} workers={workers} tokens/logits/recurrent+conv state differ from chunk=16 workers=1 reference"
            );
        }
    }
    println!(
        "qwen3.5-0.8b-q4_k_m: 128-token prefill + {DECODE_STEPS} greedy steps tokens/logits/state bit-exact across chunks={PREFILL_BATCHES:?} and workers=1,2,3,4 (hosted chunk={}) logits_hashes={hashes:x?} tokens={:?}",
        platform_hosted::HOSTED_PREFILL_BATCH,
        reference.tokens
    );
}

#[test]
fn smollm2_q8_0x4_prefill_gemm_bit_identical() {
    check("smollm2-135m-q8_0.gguf");
}
