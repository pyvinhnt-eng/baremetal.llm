//! Step 3: context exhaustion and allocation-budget failure paths. All of
//! these must return a defined error and leave the session usable; none may
//! panic or index outside the KV cache.

use backend_aarch64::Aarch64;
use inference_core::conversation::Conversation;
use inference_core::{
    InferenceError, Model, NoHook, Sampler, SamplerConfig, Session, SessionOptions,
};
use platform_hosted::{detect_cpu_features, ThreadPool};
use reliability::Fixture;

#[test]
fn session_prefill_and_decode_past_context() {
    let Some(bytes) = reliability::model_bytes(reliability::engine_model()) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(2);
    let ctx = 16;
    let mut s = fx.session(ctx);
    assert_eq!(s.context_len(), ctx);

    // Prompt one token too long: defined error, nothing consumed.
    let too_long = vec![1u32; ctx + 1];
    assert_eq!(
        s.prefill(&too_long, &backend, &pool, &mut NoHook),
        Err(InferenceError::ContextExhausted)
    );
    assert_eq!(s.position(), 0);

    // Fill exactly to the limit, then every further token errors.
    s.prefill(&vec![1u32; ctx], &backend, &pool, &mut NoHook)
        .unwrap();
    assert_eq!(s.position(), ctx);
    for _ in 0..4 {
        assert_eq!(
            s.decode(2, &backend, &pool, &mut NoHook),
            Err(InferenceError::ContextExhausted)
        );
        assert_eq!(s.position(), ctx);
    }
    assert_eq!(
        s.prefill(&[1], &backend, &pool, &mut NoHook),
        Err(InferenceError::ContextExhausted)
    );

    // Bad inputs are rejected without moving the position.
    s.reset();
    let vocab = s.vocab_size() as u32;
    assert_eq!(
        s.prefill(&[], &backend, &pool, &mut NoHook),
        Err(InferenceError::EmptyInput)
    );
    assert_eq!(
        s.prefill(&[1, vocab], &backend, &pool, &mut NoHook),
        Err(InferenceError::TokenOutOfRange(vocab))
    );
    assert_eq!(
        s.decode(u32::MAX, &backend, &pool, &mut NoHook),
        Err(InferenceError::TokenOutOfRange(u32::MAX))
    );
    assert_eq!(s.position(), 0);

    // The session still works after all of the above.
    let a = reliability::greedy_tokens(&mut s, &backend, &pool, &[1, 5, 9], 4);
    s.reset();
    let b = reliability::greedy_tokens(&mut s, &backend, &pool, &[1, 5, 9], 4);
    assert_eq!(a, b);
}

#[test]
fn session_construction_budget_and_limits() {
    let Some(bytes) = reliability::model_bytes(reliability::engine_model()) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let model: &Model<'_> = &fx.model;
    // context_len above the model maximum.
    let e = Session::new(
        model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: model.config.max_seq_len + 1,
            max_bytes: u64::MAX,
        },
    )
    .unwrap_err();
    assert!(matches!(e, InferenceError::Model(_)), "{e:?}");
    // Byte budget too small.
    for budget in [0u64, 1, 4096] {
        let e = Session::new(
            model,
            SessionOptions {
                kv_type: inference_core::KvType::F32,
                context_len: model.config.max_seq_len.min(64),
                max_bytes: budget,
            },
        )
        .unwrap_err();
        assert!(
            matches!(e, InferenceError::OutOfMemoryBudget { requested } if requested > budget),
            "{e:?}"
        );
    }
}

#[test]
fn conversation_overlong_prompt_rolls_back() {
    let Some(bytes) = reliability::model_bytes(reliability::engine_model()) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(2);
    let ctx = 32;
    let mut conv = Conversation::new(
        fx.session(ctx),
        &backend,
        &pool,
        Sampler::new(SamplerConfig::GREEDY, fx.model.config.vocab_size),
        fx.end_turn,
    );
    // Prompt longer than the whole context.
    let long = vec![1u32; ctx + 8];
    conv.begin_user_turn(&long).unwrap();
    assert_eq!(
        conv.prefill_step(1024),
        Err(InferenceError::ContextExhausted)
    );
    assert_eq!(conv.position(), 0);
    assert!(!conv.in_turn());
    // decode after the rollback must refuse stale logits.
    assert_eq!(conv.decode_step(), Err(InferenceError::EmptyInput));

    // A normal turn still works afterwards.
    conv.begin_user_turn(&[1, 2, 3]).unwrap();
    assert_eq!(conv.prefill_step(1024), Ok(3));
    conv.decode_step().unwrap();
}

#[test]
fn conversation_generation_runs_into_context_end() {
    let Some(bytes) = reliability::model_bytes(reliability::engine_model()) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(2);
    let ctx = 24;
    let mut conv = Conversation::new(
        fx.session(ctx),
        &backend,
        &pool,
        Sampler::new(SamplerConfig::GREEDY, fx.model.config.vocab_size),
        fx.end_turn,
    );
    conv.begin_user_turn(&[1, 2, 3, 4]).unwrap();
    assert_eq!(conv.prefill_step(1024), Ok(4));
    // Keep sampling with no token limit: must end in ContextExhausted (never
    // panic, never exceed ctx) and roll back to the boundary.
    let mut produced = 0usize;
    let err = loop {
        match conv.decode_step() {
            Ok(_) => produced += 1,
            Err(e) => break e,
        }
        assert!(conv.position() <= ctx, "position past context");
        assert!(produced <= ctx + 2, "decode never exhausted context");
    };
    assert_eq!(err, InferenceError::ContextExhausted);
    assert!(produced >= ctx - 4 - 1, "stopped early: {produced}");
    assert_eq!(conv.position(), conv.boundary());
    assert_eq!(conv.position(), 0);
    assert!(!conv.in_turn());
    // finish_turn after exhaustion is a harmless no-op.
    assert_eq!(conv.finish_turn(), Ok(()));
}
