//! Release-gated real-model validation of the multi-turn `CoreEngine`:
//! 3 user turns, greedy, N tokens per turn; each assistant turn's token ids
//! must equal greedy sampling from a FRESH `Session` prefilled with the full
//! concatenated templated sequence up to that token.
//!
//! Follows the parity.rs gating: large models (TinyLlama, SmolLM2) run only
//! in release builds or with `--features large-model-full-parity`; stories15M
//! runs in debug too. Missing model files skip with a clear message.

use backend_aarch64::Aarch64;
use compute::Backend;
use inference_core::chat::{self, ChatTemplate};
use inference_core::{Model, NoHook, Sampler, SamplerConfig, Session, SessionOptions};
use model_format::{Gguf, Limits, MetaValue};
use platform_hosted::{detect_cpu_features, HostClock, ThreadPool};
use std::path::PathBuf;
use tokenizer::Tokenizer;
use tui::engine::{CoreEngine, Engine, EngineStep};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn drive_to_done(engine: &mut CoreEngine<HostClock>) -> usize {
    let mut steps = 0usize;
    loop {
        steps += 1;
        assert!(steps < 100_000, "generation did not finish");
        match engine.step(0) {
            EngineStep::Done => return steps,
            EngineStep::Progress | EngineStep::Token(_) => {}
            EngineStep::Idle => panic!("unexpected idle before Done"),
            EngineStep::Error(e) => panic!("generation error: {e:?} ({})", e.message()),
        }
    }
}

fn validate_three_turns(
    name: &str,
    weights: &str,
    turns: &[&str],
    n_tokens: usize,
    expect_template: &str,
) {
    let large = name.starts_with("tinyllama") || name.starts_with("smollm2");
    if large && cfg!(debug_assertions) && !cfg!(feature = "large-model-full-parity") {
        println!(
            "skipping engine parity for {name}-{weights} in debug build (use --release or --features large-model-full-parity)"
        );
        return;
    }
    let path = repo_root().join(format!("models/{name}-{weights}.gguf"));
    if !path.exists() {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!(
                "missing model for engine parity {name}-{weights}: {} (run tools/models/fetch.sh)",
                path.display()
            );
        }
        println!(
            "skipping engine parity for {name}-{weights}: {} not found (run tools/models/fetch.sh)",
            path.display()
        );
        return;
    }
    let bytes: &'static [u8] = Box::leak(std::fs::read(&path).unwrap().into_boxed_slice());
    let gguf = Gguf::parse(bytes, &Limits::default()).unwrap();
    let chat_template: Option<String> = match gguf.get("tokenizer.chat_template") {
        Some(MetaValue::Str(s)) => Some(String::from(s)),
        _ => None,
    };
    let tokenizer_engine = Tokenizer::from_gguf(&gguf).unwrap();
    let tokenizer_ref = Tokenizer::from_gguf(&gguf).unwrap();
    let model = Model::load(&gguf).unwrap();
    drop(gguf);
    let model: &'static Model<'static> = Box::leak(Box::new(model));

    let backend: &'static dyn Backend = Box::leak(Box::new(Aarch64::new(detect_cpu_features())));
    let pool: &'static ThreadPool = Box::leak(Box::new(ThreadPool::new(4)));

    let tpl = ChatTemplate::detect(chat_template.as_deref());
    assert_eq!(tpl.name(), expect_template, "{name} template");
    let end_turn = chat::end_of_turn_token(tpl, &tokenizer_ref);

    let context_len = model.config.max_seq_len.min(512);
    let mut engine = CoreEngine::new(
        model,
        tokenizer_engine,
        &[backend],
        0,
        pool,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len,
            max_bytes: u64::MAX,
        },
        SamplerConfig::GREEDY,
        chat_template.as_deref(),
        n_tokens,
        HostClock::new(),
    )
    .unwrap();
    assert_eq!(engine.chat_template(), expect_template);
    assert_eq!(engine.config().unwrap().context_len, context_len);
    assert_eq!(engine.config().unwrap().max_new_tokens, n_tokens);

    let mut prev_history: Vec<u32> = Vec::new();
    for (turn_idx, prompt) in turns.iter().enumerate() {
        engine.start(prompt, 0).unwrap();
        let steps = drive_to_done(&mut engine);
        let stats = engine.stats();
        assert_eq!(
            stats.generated_tokens, n_tokens,
            "{name} turn {turn_idx} generated token count (steps={steps})"
        );
        let history = engine.history_tokens().to_vec();
        assert_eq!(stats.context_used, history.len());
        assert!(
            history.starts_with(&prev_history),
            "{name} turn {turn_idx} history must grow monotonically"
        );
        let new_part = &history[prev_history.len()..];
        let user_tokens = chat::user_turn_tokens(tpl, &tokenizer_ref, prompt, turn_idx == 0);
        assert!(
            new_part.starts_with(&user_tokens),
            "{name} turn {turn_idx} templated user turn mismatch"
        );
        let mut rest = &new_part[user_tokens.len()..];
        if let Some(et) = end_turn {
            assert_eq!(
                rest.last(),
                Some(&et),
                "{name} turn {turn_idx} end-of-turn token"
            );
            rest = &rest[..rest.len() - 1];
        }
        let assistant = rest;
        assert_eq!(
            assistant.len(),
            n_tokens,
            "{name} turn {turn_idx} assistant tokens"
        );

        // Compare every assistant token against a fresh session prefilled
        // with the full concatenated templated sequence up to that token.
        for (i, &engine_tok) in assistant.iter().enumerate() {
            let prefix_len = prev_history.len() + user_tokens.len() + i;
            let mut fresh = Session::new(
                model,
                SessionOptions {
                    kv_type: inference_core::KvType::F32,
                    context_len: history.len().max(1),
                    max_bytes: u64::MAX,
                },
            )
            .unwrap();
            fresh
                .prefill(&history[..prefix_len], backend, pool, &mut NoHook)
                .unwrap();
            let mut sampler = Sampler::new(SamplerConfig::GREEDY, model.config.vocab_size);
            let want = sampler.sample(fresh.logits());
            assert_eq!(
                engine_tok, want,
                "{name} turn {turn_idx} token {i}: engine {engine_tok} vs fresh {want}"
            );
        }
        eprintln!(
            "{name}-{weights} turn {turn_idx}: {} user+template tokens, {n_tokens} assistant tokens ({steps} engine steps)",
            user_tokens.len()
        );
        prev_history = history;
    }
    assert_eq!(engine.stats().context_used, prev_history.len());
    // Leaving the engine idle and next-step is Idle.
    assert!(matches!(engine.step(0), EngineStep::Idle));
}

/// Cancel mid-decode must commit the visible partial assistant turn plus the
/// template EOT, and the next turn must equal fresh full-context inference
/// over [turn1 user + partial assistant + EOT + turn2 ...].
fn validate_cancel_mid_decode(
    name: &str,
    weights: &str,
    prompt: &str,
    next_prompt: &str,
    n_tokens: usize,
    expect_template: &str,
) {
    let large = name.starts_with("tinyllama") || name.starts_with("smollm2");
    if large && cfg!(debug_assertions) && !cfg!(feature = "large-model-full-parity") {
        println!(
            "skipping cancel parity for {name}-{weights} in debug build (use --release or --features large-model-full-parity)"
        );
        return;
    }
    let path = repo_root().join(format!("models/{name}-{weights}.gguf"));
    if !path.exists() {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!(
                "missing model for cancel parity {name}-{weights}: {} (run tools/models/fetch.sh)",
                path.display()
            );
        }
        println!(
            "skipping cancel parity for {name}-{weights}: {} not found (run tools/models/fetch.sh)",
            path.display()
        );
        return;
    }
    let bytes: &'static [u8] = Box::leak(std::fs::read(&path).unwrap().into_boxed_slice());
    let gguf = Gguf::parse(bytes, &Limits::default()).unwrap();
    let chat_template: Option<String> = match gguf.get("tokenizer.chat_template") {
        Some(MetaValue::Str(s)) => Some(String::from(s)),
        _ => None,
    };
    let tokenizer_engine = Tokenizer::from_gguf(&gguf).unwrap();
    let tokenizer_ref = Tokenizer::from_gguf(&gguf).unwrap();
    let model = Model::load(&gguf).unwrap();
    drop(gguf);
    let model: &'static Model<'static> = Box::leak(Box::new(model));
    let backend: &'static dyn Backend = Box::leak(Box::new(Aarch64::new(detect_cpu_features())));
    let pool: &'static ThreadPool = Box::leak(Box::new(ThreadPool::new(4)));

    let tpl = ChatTemplate::detect(chat_template.as_deref());
    assert_eq!(tpl.name(), expect_template, "{name} template");
    let end_turn = chat::end_of_turn_token(tpl, &tokenizer_ref);
    let context_len = model.config.max_seq_len.min(512);
    let mut engine = CoreEngine::new(
        model,
        tokenizer_engine,
        &[backend],
        0,
        pool,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len,
            max_bytes: u64::MAX,
        },
        SamplerConfig::GREEDY,
        chat_template.as_deref(),
        n_tokens.max(2),
        HostClock::new(),
    )
    .unwrap();

    // Turn 1: stop after exactly two assistant tokens.
    engine.start(prompt, 0).unwrap();
    let mut guard = 0usize;
    while engine.stats().generated_tokens < 2 {
        guard += 1;
        assert!(guard < 100_000);
        match engine.step(0) {
            EngineStep::Token(_) | EngineStep::Progress => {}
            other => panic!("{name}: unexpected step {other:?}"),
        }
    }
    engine.cancel();
    assert_eq!(
        engine.last_cancel_outcome(),
        Some(tui::engine::CancelOutcome::CommittedPartial {
            assistant_tokens: 2
        }),
        "{name} cancel outcome"
    );
    let history = engine.history_tokens().to_vec();
    assert_eq!(engine.stats().context_used, history.len());
    let user_tokens = chat::user_turn_tokens(tpl, &tokenizer_ref, prompt, true);
    assert!(history.starts_with(&user_tokens));
    let mut rest = &history[user_tokens.len()..];
    if let Some(et) = end_turn {
        assert_eq!(rest.last(), Some(&et), "{name} partial EOT");
        rest = &rest[..rest.len() - 1];
    }
    let partial = rest;
    assert_eq!(partial.len(), 2, "{name} partial assistant tokens");
    for (i, &engine_tok) in partial.iter().enumerate() {
        let mut fresh = Session::new(
            model,
            SessionOptions {
                kv_type: inference_core::KvType::F32,
                context_len: history.len().max(1),
                max_bytes: u64::MAX,
            },
        )
        .unwrap();
        fresh
            .prefill(
                &history[..user_tokens.len() + i],
                backend,
                pool,
                &mut NoHook,
            )
            .unwrap();
        let mut sampler = Sampler::new(SamplerConfig::GREEDY, model.config.vocab_size);
        assert_eq!(
            engine_tok,
            sampler.sample(fresh.logits()),
            "{name} partial token {i}"
        );
    }

    // Turn 2 continues from the committed partial turn and must equal fresh
    // full-context inference over all committed tokens + turn 2.
    let committed = history;
    engine.start(next_prompt, 0).unwrap();
    drive_to_done(&mut engine);
    assert_eq!(engine.stats().generated_tokens, n_tokens);
    let final_history = engine.history_tokens().to_vec();
    assert!(final_history.starts_with(&committed));
    let user2 = chat::user_turn_tokens(tpl, &tokenizer_ref, next_prompt, false);
    let new_part = &final_history[committed.len()..];
    assert!(new_part.starts_with(&user2));
    let mut rest2 = &new_part[user2.len()..];
    if let Some(et) = end_turn {
        assert_eq!(rest2.last(), Some(&et), "{name} turn2 EOT");
        rest2 = &rest2[..rest2.len() - 1];
    }
    let assistant2 = rest2;
    assert_eq!(assistant2.len(), n_tokens);
    for (i, &engine_tok) in assistant2.iter().enumerate() {
        let mut fresh = Session::new(
            model,
            SessionOptions {
                kv_type: inference_core::KvType::F32,
                context_len: final_history.len(),
                max_bytes: u64::MAX,
            },
        )
        .unwrap();
        let prefix_len = committed.len() + user2.len() + i;
        fresh
            .prefill(&final_history[..prefix_len], backend, pool, &mut NoHook)
            .unwrap();
        let mut sampler = Sampler::new(SamplerConfig::GREEDY, model.config.vocab_size);
        assert_eq!(
            engine_tok,
            sampler.sample(fresh.logits()),
            "{name} turn2 token {i} after partial cancel"
        );
    }
    eprintln!(
        "{name}-{weights}: cancel kept 2 partial tokens, then {} turn-2 tokens matched fresh full-context",
        assistant2.len()
    );
}

#[test]
fn tinyllama_q4_0_three_turn_engine_matches_fresh_session() {
    validate_three_turns(
        "tinyllama-1.1b",
        "q4_0",
        &["Hello", "What is a cat?", "Goodbye"],
        24,
        "zephyr",
    );
    validate_cancel_mid_decode(
        "tinyllama-1.1b",
        "q4_0",
        "Hello",
        "What is a cat?",
        8,
        "zephyr",
    );
}

#[test]
fn smollm2_base_q4_0_raw_three_turn_engine_matches_fresh_session() {
    validate_three_turns(
        "smollm2-135m",
        "q4_0",
        &["Hello", "The capital of France is", "One plus one is"],
        24,
        "raw",
    );
    validate_cancel_mid_decode(
        "smollm2-135m",
        "q4_0",
        "Hello",
        "The capital of France is",
        8,
        "raw",
    );
}

#[test]
fn stories15m_q4_0_raw_three_turn_engine_matches_fresh_session() {
    validate_three_turns(
        "stories15M",
        "q4_0",
        &[
            "Once upon a time",
            "There was a little girl",
            "She went to the forest",
        ],
        24,
        "raw",
    );
    validate_cancel_mid_decode(
        "stories15M",
        "q4_0",
        "Once upon a time",
        "There was a little girl",
        8,
        "raw",
    );
}
