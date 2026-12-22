//! End-to-end parity between the file loader and the static blob contract.

use backend_aarch64::Aarch64;
use inference_core::{Model, NoHook, Sampler, SamplerConfig, Session, SessionOptions};
use model_format::{Gguf, Limits};
use model_store::{host::DirStore, MemoryBudget, ModelCatalog, ModelSource};
use platform_api::{InlinePool, ModelStore};
use platform_hosted::{detect_cpu_features, ThreadPool};
use std::path::{Path, PathBuf};
use tokenizer::Tokenizer;

struct Embedded(&'static [u8]);

impl ModelStore for Embedded {
    fn count(&self) -> usize {
        1
    }

    fn name(&self, _: usize) -> &str {
        "embedded-model.gguf"
    }

    fn bytes(&self, i: usize) -> Option<&[u8]> {
        (i == 0).then_some(self.0)
    }
}

fn compare(dir: &Path, filename: &str, steps: usize) {
    let bytes = std::fs::read(dir.join(filename)).expect("reference bytes");
    let blob = Box::leak(Box::new(Embedded(Box::leak(bytes.into_boxed_slice()))));
    let mut catalog = ModelCatalog::new();
    catalog.add_embedded(blob);
    let mut store = DirStore::new(dir);
    catalog.discover_in(&mut store, "").unwrap();
    let file = catalog.find(filename).unwrap();
    let (loaded, _) = catalog
        .load(
            file.id,
            Some(&mut store),
            MemoryBudget::new(file.size + 4096, 4096 - 31),
        )
        .unwrap();
    let ModelSource::Embedded { bytes } = catalog.get(0).unwrap().source else {
        panic!("expected embedded catalogue entry");
    };
    assert_eq!(loaded.bytes(), bytes);
    let embedded = Gguf::parse(bytes, &Limits::default()).unwrap();
    let loaded = Gguf::parse(loaded.bytes(), &Limits::default()).unwrap();
    let model_a = Model::load(&embedded).unwrap();
    let model_b = Model::load(&loaded).unwrap();
    let tokenizer = Tokenizer::from_gguf(&embedded).unwrap();
    let mut prompt = Vec::new();
    tokenizer
        .encode("Once upon a time", tokenizer.add_bos, 32, &mut prompt)
        .unwrap();
    let opts = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len: 128,
        max_bytes: u64::MAX,
    };
    let backend = Aarch64::new(detect_cpu_features());
    let mut a = Session::new(&model_a, opts).unwrap();
    let mut b = Session::new(&model_b, opts).unwrap();
    // Check the file-backed weight path under both an inline dispatch and
    // the normal multi-worker host dispatch.
    let pool = ThreadPool::new(4);
    a.prefill(&prompt, &backend, &InlinePool, &mut NoHook)
        .unwrap();
    b.prefill(&prompt, &backend, &pool, &mut NoHook).unwrap();
    let mut a_sampler = Sampler::new(SamplerConfig::GREEDY, model_a.config.vocab_size);
    let mut b_sampler = Sampler::new(SamplerConfig::GREEDY, model_b.config.vocab_size);
    let mut ids = Vec::new();
    for step in 0..steps {
        assert!(
            a.logits()
                .iter()
                .zip(b.logits())
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "{filename}: logits differ at step {step}"
        );
        let token = a_sampler.sample(a.logits());
        assert_eq!(
            token,
            b_sampler.sample(b.logits()),
            "{filename} step {step}"
        );
        ids.push(token);
        if step + 1 < steps {
            a.decode(token, &backend, &InlinePool, &mut NoHook).unwrap();
            b.decode(token, &backend, &pool, &mut NoHook).unwrap();
        }
    }
    println!("{filename}: bit-exact logits and greedy tokens {ids:?}");
}

#[test]
fn file_and_static_model_are_bit_exact() {
    let default = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models");
    let override_dir = std::env::var_os("BMLLM_TEST_MODELS").map(PathBuf::from);
    let dir = override_dir.as_deref().unwrap_or(&default);
    let stories = "stories260K-q4_0.gguf";
    if override_dir.is_none() && !dir.join(stories).exists() {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!(
                "missing GGUF fixture for model_storage test: {}",
                dir.join(stories).display()
            );
        }
        eprintln!(
            "skipping missing GGUF fixture {}",
            dir.join(stories).display()
        );
        return;
    }
    compare(dir, stories, 16);
    if override_dir.is_some() && !cfg!(debug_assertions) {
        for name in ["smollm2-135m-q4_0.gguf", "smollm2-135m-q8_0.gguf"] {
            compare(dir, name, 64);
        }
    }
}
