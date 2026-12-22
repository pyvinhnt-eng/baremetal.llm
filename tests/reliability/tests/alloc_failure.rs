//! Step 3b: allocation failure injection. A global allocator that can be
//! armed to refuse a specific allocation in the test thread; Model::load,
//! Session::new, Conversation::begin_user_turn and Sampler::sample must return
//! typed errors or fall back without leaking already-allocated buffers, and a
//! later normal load must succeed. Own test binary (global allocator).

use backend_scalar::Scalar;
use benchmark::alloc_counter::CountingAlloc;
use inference_core::conversation::Conversation;
use inference_core::{
    InferenceError, Model, NoHook, Sampler, SamplerConfig, Session, SessionOptions,
};
use model_format::{Gguf, Limits};
use platform_api::InlinePool;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static ALLOCS_BEFORE_FAILURE: Cell<Option<usize>> = const { Cell::new(None) };
}

fn reject_allocation() -> bool {
    ALLOCS_BEFORE_FAILURE
        .try_with(|remaining| match remaining.take() {
            Some(0) => true,
            Some(n) => {
                remaining.set(Some(n - 1));
                false
            }
            None => false,
        })
        .unwrap_or(false)
}

struct FailingAlloc(CountingAlloc<System>);

// SAFETY: forwards unchanged to the wrapped allocator, except it may return
// null (an allowed `GlobalAlloc` outcome) instead of allocating.
unsafe impl GlobalAlloc for FailingAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if reject_allocation() {
            return std::ptr::null_mut();
        }
        // SAFETY: same layout contract as the caller's.
        unsafe { self.0.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: `p`/`l` came from `alloc` above.
        unsafe { self.0.dealloc(p, l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if reject_allocation() {
            return std::ptr::null_mut();
        }
        // SAFETY: same layout contract as the caller's.
        unsafe { self.0.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if reject_allocation() {
            return std::ptr::null_mut();
        }
        // SAFETY: forwarded unchanged.
        unsafe { self.0.realloc(p, l, n) }
    }
}

#[global_allocator]
static ALLOC: FailingAlloc = FailingAlloc(CountingAlloc::new(System));

#[test]
fn load_and_session_survive_every_allocation_failure() {
    // Self-contained synthetic fixture so this test runs without model files.
    let fixture = reliability::synthetic_gguf();
    let gguf = Gguf::parse(&fixture, &Limits::default()).unwrap();
    let opts = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len: 32,
        max_bytes: u64::MAX,
    };

    // Warm anything lazily initialised before measuring.
    let warm = Model::load(&gguf).unwrap();
    drop(Session::new(&warm, opts).unwrap());
    drop(warm);

    // Fail at every allocation point of Model::load (output_norm, layer table,
    // per-layer norm vectors); each failure must release everything.
    let mut model_points = 0usize;
    loop {
        let before = ALLOC.0.live_bytes();
        ALLOCS_BEFORE_FAILURE.set(Some(model_points));
        let result = Model::load(&gguf);
        let leftover = ALLOCS_BEFORE_FAILURE.take();
        match result {
            Ok(model) => {
                assert!(
                    leftover.is_some(),
                    "model load succeeded before every allocation point was hit"
                );
                drop(model);
                assert_eq!(
                    ALLOC.0.live_bytes(),
                    before,
                    "leak after successful model load"
                );
                break;
            }
            Err(error) => {
                assert_eq!(error, InferenceError::AllocFailed, "point {model_points}");
                assert_eq!(leftover, None, "fault at point {model_points} not reached");
                assert_eq!(
                    ALLOC.0.live_bytes(),
                    before,
                    "partial model allocations leaked at point {model_points}"
                );
                model_points += 1;
                assert!(
                    model_points < 128,
                    "model allocation sweep did not terminate"
                );
            }
        }
    }
    assert!(
        model_points >= 4,
        "expected several Model::load allocation points, got {model_points}"
    );

    // Fail at every allocation point of Session::new and verify the model is
    // still usable and subsequent construction succeeds.
    let model = Model::load(&gguf).unwrap();
    let mut session_points = 0usize;
    loop {
        let before = ALLOC.0.live_bytes();
        ALLOCS_BEFORE_FAILURE.set(Some(session_points));
        let result = Session::new(&model, opts);
        let leftover = ALLOCS_BEFORE_FAILURE.take();
        match result {
            Ok(session) => {
                assert_eq!(session.position(), 0);
                assert!(
                    leftover.is_some(),
                    "session succeeded before every allocation point was hit"
                );
                drop(session);
                assert_eq!(
                    ALLOC.0.live_bytes(),
                    before,
                    "leak after successful session construction"
                );
                break;
            }
            Err(error) => {
                assert_eq!(error, InferenceError::AllocFailed, "point {session_points}");
                assert_eq!(
                    leftover, None,
                    "fault at point {session_points} not reached"
                );
                assert_eq!(
                    ALLOC.0.live_bytes(),
                    before,
                    "partial session allocations leaked at point {session_points}"
                );
                session_points += 1;
                assert!(
                    session_points < 128,
                    "session allocation sweep did not terminate"
                );
            }
        }
    }
    assert!(
        session_points >= 14,
        "expected all session buffers to be allocation points, got {session_points}"
    );
    println!("alloc-failure sweep: model_points={model_points}, session_points={session_points}");

    // Failed-load recovery: after every injected failure, a normal load and
    // inference run succeeds.
    let mut recovered = Session::new(&model, opts).unwrap();
    let pool = InlinePool;
    let out = reliability::greedy_tokens(&mut recovered, &Scalar, &pool, &[1, 5, 9], 3);
    assert_eq!(out.len(), 3);

    // Sampler construction allocates nothing; its first sample reserves
    // fallibly and falls back to greedy on OOM without aborting or leaking.
    let sample_cfg = SamplerConfig {
        temperature: 1.0,
        top_k: 0,
        top_p: 1.0,
        seed: 7,
    };
    let before_sampler = ALLOC.0.live_bytes();
    let mut sampler = Sampler::new(sample_cfg, 4);
    assert_eq!(
        ALLOC.0.live_bytes(),
        before_sampler,
        "Sampler::new must not allocate infallibly"
    );
    ALLOCS_BEFORE_FAILURE.set(Some(0));
    let greedy = sampler.sample(&[0.0, 1.0, 0.0]);
    let leftover = ALLOCS_BEFORE_FAILURE.take();
    assert_eq!(
        leftover, None,
        "sampler allocation failure was not injected"
    );
    assert_eq!(greedy, 1, "sampler fallback is greedy argmax");
    assert_eq!(ALLOC.0.live_bytes(), before_sampler);
    let next = sampler.sample(&[0.0, 0.0, 0.0]);
    assert!(next < 3, "sampler recovers after OOM");
    drop(sampler);
    assert_eq!(ALLOC.0.live_bytes(), before_sampler);

    // Conversation::begin_user_turn reserves fallibly before mutating state.
    let mut conv = Conversation::new(
        Session::new(&model, opts).unwrap(),
        &Scalar,
        &pool,
        Sampler::new(SamplerConfig::GREEDY, model.config.vocab_size),
        None,
    );
    conv.begin_user_turn(&[1, 2]).unwrap();
    assert_eq!(conv.pending_prefill_len(), 2);
    let longer_turn = vec![7u32; 32];
    let before_conv = ALLOC.0.live_bytes();
    ALLOCS_BEFORE_FAILURE.set(Some(0));
    let result = conv.begin_user_turn(&longer_turn);
    let leftover = ALLOCS_BEFORE_FAILURE.take();
    assert_eq!(result, Err(InferenceError::AllocFailed));
    assert_eq!(
        leftover, None,
        "conversation reserve failure was not injected"
    );
    assert_eq!(ALLOC.0.live_bytes(), before_conv);
    assert!(
        conv.in_turn(),
        "failed begin_user_turn must leave the previous turn intact"
    );
    assert_eq!(conv.pending_prefill_len(), 2);
    assert_eq!(conv.prefill_step(8), Ok(2));
    assert!(conv.decode_step().is_ok());
    conv.finish_turn().unwrap();
    // And a later turn allocation succeeds normally.
    conv.begin_user_turn(&[3, 4]).unwrap();
    assert_eq!(conv.prefill_step(8), Ok(2));
    let _ = conv.decode_step_with_hook(&mut NoHook);
}
