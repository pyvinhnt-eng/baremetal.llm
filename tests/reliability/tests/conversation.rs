//! Steps 4 + 5: multi-turn conversation (10 turns, reuse, reset, first-turn
//! parity after reset) and cancellation during prefill and decode.

use backend_aarch64::Aarch64;
use compute::Backend;
use inference_core::conversation::{CancelOutcome, Conversation};
use inference_core::{InferenceError, NoHook, Sampler, SamplerConfig, Session, StepHook};
use platform_api::WorkerPool;
use platform_hosted::{detect_cpu_features, ThreadPool};
use reliability::Fixture;

const PROMPTS: [&str; 10] = [
    "Hello",
    "Who are you?",
    "Tell me a story",
    "Why?",
    "And then",
    "Go on",
    "Stop",
    "Again",
    "Thanks",
    "Bye",
];
const GEN: usize = 4;

fn new_conv<'m, 'a, 'b, 'p>(
    fx: &'m Fixture<'a>,
    ctx: usize,
    backend: &'b dyn Backend,
    pool: &'p dyn WorkerPool,
) -> Conversation<'m, 'a, 'b, 'p> {
    Conversation::new(
        fx.session(ctx),
        backend,
        pool,
        Sampler::new(SamplerConfig::GREEDY, fx.model.config.vocab_size),
        fx.end_turn,
    )
}

/// Begins a turn and prefills it completely (prefill chunks of 8).
fn start_turn(conv: &mut Conversation<'_, '_, '_, '_>, ids: &[u32]) {
    conv.begin_user_turn(ids).unwrap();
    while conv.has_pending_prefill() {
        conv.prefill_step(8).unwrap();
    }
}

/// Generates `n` tokens (no finish).
fn gen(conv: &mut Conversation<'_, '_, '_, '_>, n: usize) -> Vec<u32> {
    (0..n).map(|_| conv.decode_step().unwrap()).collect()
}

fn full_turn(conv: &mut Conversation<'_, '_, '_, '_>, ids: &[u32]) -> Vec<u32> {
    start_turn(conv, ids);
    let toks = gen(conv, GEN);
    conv.finish_turn().unwrap();
    toks
}

#[test]
fn ten_turns_reuse_reset_and_first_turn_parity() {
    let Some(bytes) = reliability::model_bytes(reliability::engine_model()) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(2);
    let ctx = fx.model.config.max_seq_len.min(1024);
    let mut conv = new_conv(&fx, ctx, &backend, &pool);

    let mut transcript = Vec::new();
    let mut prev_boundary = 0;
    for (i, p) in PROMPTS.iter().enumerate() {
        let ids = fx.user_ids(p, i == 0);
        let toks = full_turn(&mut conv, &ids);
        transcript.push(toks);
        assert!(!conv.in_turn(), "turn {i}");
        assert_eq!(conv.position(), conv.boundary(), "turn {i}");
        assert!(
            conv.boundary() >= prev_boundary + ids.len() + GEN,
            "turn {i}: context not reused/grown ({} -> {})",
            prev_boundary,
            conv.boundary()
        );
        prev_boundary = conv.boundary();
    }

    // Determinism: an independent conversation replays the same 10 turns.
    let mut other = new_conv(&fx, ctx, &backend, &pool);
    for (i, p) in PROMPTS.iter().enumerate() {
        let toks = full_turn(&mut other, &fx.user_ids(p, i == 0));
        assert_eq!(toks, transcript[i], "replay turn {i}");
    }
    assert_eq!(other.position(), conv.position());

    // Reset: first turn after reset equals a fresh conversation, bit-exact
    // (tokens and the logits that produced them).
    conv.reset();
    assert_eq!(
        (conv.position(), conv.boundary(), conv.in_turn()),
        (0, 0, false)
    );
    let first = fx.user_ids(PROMPTS[0], true);
    start_turn(&mut conv, &first);
    let mut fresh = new_conv(&fx, ctx, &backend, &pool);
    start_turn(&mut fresh, &first);
    let (a, b) = (conv.session().logits(), fresh.session().logits());
    assert!(
        a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits()),
        "post-reset first-turn logits differ from fresh"
    );
    assert_eq!(gen(&mut conv, GEN), gen(&mut fresh, GEN));
    assert_eq!(gen(&mut conv, GEN), gen(&mut fresh, GEN));
}

#[test]
fn begin_turn_mid_turn_discards_uncommitted_work() {
    let Some(bytes) = reliability::model_bytes(reliability::engine_model()) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(2);
    let mut a = new_conv(&fx, 256, &backend, &pool);
    let mut b = new_conv(&fx, 256, &backend, &pool);
    let t1 = fx.user_ids("Hello", true);
    let t2 = fx.user_ids("Again", false);
    full_turn(&mut a, &t1);
    full_turn(&mut b, &t1);
    // `a` abandons a half-generated turn by starting a new one.
    start_turn(&mut a, &fx.user_ids("ignored", false));
    gen(&mut a, 2);
    assert_eq!(full_turn(&mut a, &t2), full_turn(&mut b, &t2));
    assert_eq!(a.position(), b.position());
}

/// Cancels once `n` layer callbacks have been seen.
struct CancelAfter {
    seen: usize,
    n: usize,
}
impl StepHook for CancelAfter {
    fn between_layers(&mut self, _layer: usize) -> bool {
        self.seen += 1;
        self.seen <= self.n
    }
}

fn logits_bits(s: &Session<'_, '_>) -> Vec<u32> {
    s.logits().iter().map(|v| v.to_bits()).collect()
}

#[test]
fn session_cancel_during_prefill_then_recover() {
    let Some(bytes) = reliability::model_bytes(reliability::engine_model()) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(2);
    let prompt: Vec<u32> = (1..=40).collect();
    let n_layers = fx.model.config.n_layers;

    let mut reference = fx.session(128);
    reference
        .prefill(&prompt, &backend, &pool, &mut NoHook)
        .unwrap();
    let want = logits_bits(&reference);

    // Cancel at several points across chunks and layers (prompt 40 is three
    // prefills of 16/16/8 tokens, with one hook call per layer per chunk).
    for after in [0, 1, n_layers - 1, n_layers, n_layers + 1, n_layers * 2 + 1] {
        let mut s = fx.session(128);
        let r = s.prefill(
            &prompt,
            &backend,
            &pool,
            &mut CancelAfter { seen: 0, n: after },
        );
        assert_eq!(r, Err(InferenceError::Cancelled), "after={after}");
        let done = s.position();
        assert!(done < prompt.len(), "after={after} pos={done}");
        // Consistent: committed prefix only; continuing from there matches.
        s.prefill(&prompt[done..], &backend, &pool, &mut NoHook)
            .unwrap();
        assert_eq!(s.position(), prompt.len());
        assert_eq!(logits_bits(&s), want, "resume after={after}");
        // And a full reset + rerun works too.
        s.reset();
        s.prefill(&prompt, &backend, &pool, &mut NoHook).unwrap();
        assert_eq!(logits_bits(&s), want, "rerun after={after}");
    }
}

#[test]
fn session_cancel_during_decode_then_recover() {
    let Some(bytes) = reliability::model_bytes(reliability::engine_model()) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(2);
    let prompt = [1u32, 5, 9, 14];
    let mut a = fx.session(64);
    let mut b = fx.session(64);
    a.prefill(&prompt, &backend, &pool, &mut NoHook).unwrap();
    b.prefill(&prompt, &backend, &pool, &mut NoHook).unwrap();
    let before = logits_bits(&a);
    for after in [0, 1, fx.model.config.n_layers - 1] {
        let r = a.decode(7, &backend, &pool, &mut CancelAfter { seen: 0, n: after });
        assert_eq!(r, Err(InferenceError::Cancelled));
        assert_eq!(a.position(), prompt.len(), "position must not advance");
        assert_eq!(logits_bits(&a), before, "logits must be untouched");
    }
    a.decode(7, &backend, &pool, &mut NoHook).unwrap();
    b.decode(7, &backend, &pool, &mut NoHook).unwrap();
    assert_eq!(logits_bits(&a), logits_bits(&b));
}

#[test]
fn conversation_cancel_during_prefill_rolls_back() {
    let Some(bytes) = reliability::model_bytes(reliability::engine_model()) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(2);
    let mut conv = new_conv(&fx, 512, &backend, &pool);
    let mut fresh = new_conv(&fx, 512, &backend, &pool);
    let t1 = fx.user_ids("Hello", true);
    let t2 = fx.user_ids("Next", false);
    full_turn(&mut conv, &t1);
    full_turn(&mut fresh, &t1);
    let boundary = conv.boundary();

    // Long second turn, cancelled after the first chunk.
    let long = fx.user_ids(&"lorem ipsum ".repeat(4), false);
    conv.begin_user_turn(&long).unwrap();
    assert!(long.len() > 8, "long prompt only {} tokens", long.len());
    conv.prefill_step(8).unwrap();
    assert!(conv.has_pending_prefill());
    assert_eq!(conv.cancel(), CancelOutcome::RolledBack);
    assert_eq!((conv.position(), conv.boundary()), (boundary, boundary));
    assert!(!conv.in_turn());
    assert_eq!(conv.cancel(), CancelOutcome::RolledBack); // idempotent

    assert_eq!(full_turn(&mut conv, &t2), full_turn(&mut fresh, &t2));
}

#[test]
fn conversation_cancel_during_decode_commits_partial() {
    let Some(bytes) = reliability::model_bytes(reliability::engine_model()) else {
        return;
    };
    let fx = Fixture::new(&bytes);
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(2);
    let mut cancelled = new_conv(&fx, 512, &backend, &pool);
    let mut finished = new_conv(&fx, 512, &backend, &pool);
    let t1 = fx.user_ids("Hello", true);
    let t2 = fx.user_ids("Next", false);

    start_turn(&mut cancelled, &t1);
    start_turn(&mut finished, &t1);
    assert_eq!(gen(&mut cancelled, 3), gen(&mut finished, 3));
    assert_eq!(
        cancelled.cancel(),
        CancelOutcome::CommittedPartial {
            assistant_tokens: 3
        }
    );
    finished.finish_turn().unwrap();
    // Cancel-after-3 must be indistinguishable from finishing after 3.
    assert_eq!(cancelled.position(), finished.position());
    assert_eq!(cancelled.boundary(), finished.boundary());
    assert!(!cancelled.in_turn());
    assert_eq!(
        full_turn(&mut cancelled, &t2),
        full_turn(&mut finished, &t2)
    );
}
