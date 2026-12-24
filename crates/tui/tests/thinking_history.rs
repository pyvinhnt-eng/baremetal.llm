//! Phase 20 D3: Qwen3.5 thinking-history policies through the TUI engine,
//! on the real model when models/ has it (skipped otherwise).

use backend_aarch64::Aarch64;
use compute::Backend;
use core::cell::Cell;
use inference_core::chat::{self, ThinkingHistory};
use inference_core::{Model, SamplerConfig, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::{Clock, CpuFeatures, InlinePool};
use tokenizer::Tokenizer;
use tui::engine::{CoreEngine, Engine, EngineStep};

struct TestClock(Cell<u64>);
impl Clock for TestClock {
    fn now_ns(&self) -> u64 {
        let v = self.0.get();
        self.0.set(v + 25_000);
        v
    }
}

static AARCH64: Aarch64 = Aarch64::new(CpuFeatures {
    neon: cfg!(target_arch = "aarch64"),
    fp16: false,
    dotprod: false,
    i8mm: false,
    sve: false,
});
static INLINE: InlinePool = InlinePool;

fn run(engine: &mut CoreEngine<TestClock>, prompt: &str) -> String {
    engine.start(prompt, 0).unwrap();
    let mut out = String::new();
    for i in 1..5_000u64 {
        match engine.step(i) {
            EngineStep::Done | EngineStep::Idle => return out,
            EngineStep::Error(e) => panic!("engine error: {e:?}"),
            EngineStep::Token(t) => out.push_str(&t),
            EngineStep::Progress => {}
        }
    }
    panic!("turn did not finish");
}

#[test]
// Real 0.8B model: minutes in a debug build. verify.sh runs it in release
// (real-model parity stage).
#[cfg_attr(debug_assertions, ignore = "real-model test: run with --release")]
fn template_compatible_replays_answer_only_history() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../models/qwen3.5-0.8b-q4_0.gguf"
    );
    let Ok(bytes) = std::fs::read(path) else {
        // Audit P20-A-07: strict verification must not pass on a skip.
        assert!(
            std::env::var("BMLLM_REQUIRE_MODELS").map_or(true, |v| v != "1"),
            "qwen3.5 model missing and BMLLM_REQUIRE_MODELS=1"
        );
        eprintln!("skip: qwen3.5 model missing");
        return;
    };
    // CoreEngine borrows the model for 'static: leak it for the test.
    let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    let gguf: &'static Gguf<'static> =
        Box::leak(Box::new(Gguf::parse(bytes, &Limits::default()).unwrap()));
    let model: &'static Model<'static> = Box::leak(Box::new(Model::load(gguf).unwrap()));
    let tok = || Tokenizer::from_gguf(gguf).unwrap();
    let template = chat::qwen35_history_turn_tokens;
    let backends: [&'static dyn Backend; 1] = [&AARCH64];
    let new_engine = || {
        CoreEngine::new(
            model,
            tok(),
            &backends,
            0,
            &INLINE,
            SessionOptions {
                kv_type: inference_core::KvType::F32,
                context_len: 256,
                max_bytes: u64::MAX,
            },
            SamplerConfig::GREEDY,
            None,
            6,
            TestClock(Cell::new(1_000_000)),
        )
        .unwrap()
    };

    // TemplateCompatible: the second turn starts from the rendered first turn.
    let mut engine = new_engine();
    assert!(engine.supports_thinking());
    engine.set_thinking_history(ThinkingHistory::TemplateCompatible);
    let a1 = run(&mut engine, "Hi");
    assert_eq!(
        engine.last_replay_tokens(),
        0,
        "nothing recorded before turn 1"
    );
    let rendered = template(&tok(), "Hi", &a1);
    engine.start("Name a colour.", 0).unwrap();
    assert_eq!(engine.last_replay_tokens(), rendered.len());
    assert_eq!(engine.history_tokens(), &rendered[..]);
    engine.cancel();

    // Continued elsewhere from its saved tokens, under both policies: the
    // same tokens as without the pause.
    for policy in [
        ThinkingHistory::TemplateCompatible,
        ThinkingHistory::RetainGenerated,
    ] {
        let mut straight = new_engine();
        straight.set_thinking_history(policy);
        run(&mut straight, "Hi");
        let saved = straight.chat_tokens().unwrap();
        assert_eq!(saved.template, rendered);
        run(&mut straight, "Name a colour.");
        let mut other = new_engine();
        other.set_thinking_history(policy);
        run(&mut other, "Something else");
        other.restore_chat(&saved).unwrap();
        other.start("Name a colour.", 0).unwrap();
        other.step(1);
        other.cancel();
        run(&mut other, "Name a colour.");
        assert_eq!(other.history_tokens(), straight.history_tokens());
        assert_eq!(other.chat_tokens(), straight.chat_tokens());
    }

    // RetainGenerated: no replay; history keeps the generated empty think block.
    let mut engine = new_engine();
    let a1b = run(&mut engine, "Hi");
    assert_eq!(a1b, a1, "greedy first turn is policy independent");
    engine.start("Name a colour.", 0).unwrap();
    assert_eq!(engine.last_replay_tokens(), 0);
    assert!(engine.history_tokens().len() > rendered.len());
}
