//! Correctness of the host-only tensor-block cache prototype: decoding through
//! the paged backend must produce exactly the same greedy tokens as the fully
//! loaded model.

use backend_aarch64::Aarch64;
use compute::Backend;
use inference_core::{Model, NoHook, Sampler, SamplerConfig, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::InlinePool;
use platform_hosted::detect_cpu_features;
use platform_hosted::paged::PagedBackend;
use std::path::PathBuf;
use tokenizer::Tokenizer;

#[test]
fn paged_backend_is_bit_exact_on_stories() {
    let override_dir = std::env::var_os("BMLLM_TEST_MODELS").map(PathBuf::from);
    let dir = override_dir
        .clone()
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models"));
    let filename = "stories260K-q4_0.gguf";
    let path = dir.join(filename);
    if override_dir.is_none() && !path.exists() {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!("missing GGUF fixture for paged_cache test: {path:?}");
        }
        eprintln!("skipping missing GGUF fixture {path:?}");
        return;
    }
    let bytes = std::fs::read(&path).expect("model fixture");
    let gguf = Gguf::parse(&bytes, &Limits::default()).expect("gguf parse");
    let tokenizer = Tokenizer::from_gguf(&gguf).expect("tokenizer");
    let model = Model::load(&gguf).expect("model");
    let mut prompt = Vec::new();
    tokenizer
        .encode("Once upon a time", tokenizer.add_bos, 16, &mut prompt)
        .expect("tokenize");
    let steps = 5usize;
    let opts = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len: prompt.len() + steps + 1,
        max_bytes: u64::MAX,
    };
    let backend = Aarch64::new(detect_cpu_features());

    let run = |backend: &dyn Backend| -> Vec<u32> {
        let mut session = Session::new(&model, opts).expect("session");
        let mut sampler = Sampler::new(SamplerConfig::GREEDY, model.config.vocab_size);
        session
            .prefill(&prompt, backend, &InlinePool, &mut NoHook)
            .expect("prefill");
        let mut tokens = vec![sampler.sample(session.logits())];
        for _ in 0..steps {
            let prev = *tokens.last().unwrap();
            session
                .decode(prev, backend, &InlinePool, &mut NoHook)
                .expect("decode");
            tokens.push(sampler.sample(session.logits()));
        }
        tokens
    };

    let baseline = run(&backend);
    let budget = 32 * 1024;
    let paged = PagedBackend::new(
        &backend,
        &dir,
        filename,
        bytes.as_ptr() as usize,
        bytes.len(),
        4 * 1024,
        budget,
    );
    let via_cache = run(&paged);
    assert_eq!(paged.take_error(), None);
    assert_eq!(via_cache, baseline, "paged decode must match baseline");
    assert_eq!(paged.passthrough_calls(), 0);
    let stats = paged.stats();
    assert!(stats.misses > 0, "expected cache misses");
    assert!(stats.bytes_read > 0);
    assert!(stats.live_bytes <= budget);
}
