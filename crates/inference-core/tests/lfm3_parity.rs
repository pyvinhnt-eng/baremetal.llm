//! LFM3 against llama.cpp b12099 (`tools/lfm3/oracle.cpp`): greedy tokens and
//! the five best logits of every step, teacher-forced. One prompt is longer
//! than the 256-token attention window. Needs the real model file; skipped in
//! debug builds.

#[path = "../../../tests/support/json.rs"]
mod json;

use backend_aarch64::Aarch64;
use inference_core::chat::{self, ChatTemplate};
use inference_core::checkpoint::{self, RecurrentCheckpoint};
use inference_core::{InferenceError, KvType, Model, NoHook, Session, SessionOptions, StepHook};
use model_format::{Gguf, Limits};
use platform_api::{CpuFeatures, InlinePool};
use std::path::PathBuf;

/// The largest difference allowed on any of the five best logits, and the lead
/// below which the first two may change places. Set from the reference itself:
/// its two attention kernels (`ORACLE_FLASH=1`) differ by 0.22, 0.31 and 0.58
/// on these cases, and pick another token at one near-tie.
const TOLERANCE: f32 = 0.6;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn model_bytes() -> Option<Vec<u8>> {
    let path = root().join("models/lfm3/LFM3-Omni-2B-Q4_0.gguf");
    if cfg!(debug_assertions) || !path.exists() {
        assert!(
            std::env::var("BMLLM_REQUIRE_MODELS").is_err() || cfg!(debug_assertions),
            "missing {}",
            path.display()
        );
        println!("skipping LFM3 parity");
        return None;
    }
    Some(std::fs::read(path).unwrap())
}

struct Case {
    prompt: Vec<u32>,
    generated: Vec<u32>,
    top: Vec<Vec<(u32, f32)>>,
}

fn cases() -> Vec<Case> {
    let text =
        std::fs::read_to_string(root().join("tests/vectors/lfm3-omni-2b-q4_0.json")).unwrap();
    let doc = json::parse(&text).unwrap();
    let ids = |v: &json::Json, key: &str| -> Vec<u32> {
        let list = v.get(key).and_then(|x| x.as_arr()).unwrap();
        list.iter().map(|x| x.as_u64().unwrap() as u32).collect()
    };
    let list = doc.get("cases").and_then(|x| x.as_arr()).unwrap();
    list.iter()
        .map(|c| Case {
            prompt: ids(c, "prompt_tokens"),
            generated: ids(c, "generated"),
            top: c
                .get("top_logits")
                .and_then(|x| x.as_arr())
                .unwrap()
                .iter()
                .map(|step| {
                    let step = step.as_arr().unwrap();
                    step.iter()
                        .map(|p| {
                            let p = p.as_arr().unwrap();
                            (p[0].as_u64().unwrap() as u32, p[1].as_f64().unwrap() as f32)
                        })
                        .collect()
                })
                .collect(),
        })
        .collect()
}

fn backend() -> Aarch64 {
    Aarch64::new(CpuFeatures {
        neon: cfg!(target_arch = "aarch64"),
        dotprod: cfg!(target_arch = "aarch64"),
        fp16: cfg!(target_arch = "aarch64"),
        ..CpuFeatures::default()
    })
}

fn options() -> SessionOptions {
    SessionOptions {
        context_len: 1024,
        max_bytes: u64::MAX,
        kv_type: KvType::F32,
    }
}

fn argmax(logits: &[f32]) -> u32 {
    let best = |b: usize, i: usize| if logits[i] > logits[b] { i } else { b };
    (1..logits.len()).fold(0, best) as u32
}

#[test]
fn logits_and_tokens_match_the_reference() {
    let Some(bytes) = model_bytes() else { return };
    let model = Model::load(&Gguf::parse(&bytes, &Limits::default()).unwrap()).unwrap();
    assert!(model.is_lfm3());
    let backend = backend();
    for (n, case) in cases().iter().enumerate() {
        let mut s = Session::new(&model, options()).unwrap();
        s.prefill(&case.prompt, &backend, &InlinePool, &mut NoHook)
            .unwrap();
        let (mut worst, mut swapped) = (0.0f32, 0);
        for (step, top) in case.top.iter().enumerate() {
            for &(id, want) in top {
                let off = (s.logits()[id as usize] - want).abs();
                worst = worst.max(off);
                assert!(
                    off < TOLERANCE,
                    "case {n} step {step} token {id}: off by {off}"
                );
            }
            if argmax(s.logits()) != case.generated[step] {
                let lead = top[0].1 - top[1].1;
                assert!(lead < TOLERANCE, "case {n} step {step}: lead was {lead}");
                swapped += 1;
            }
            s.decode(case.generated[step], &backend, &InlinePool, &mut NoHook)
                .unwrap();
        }
        println!(
            "case {n}: {} prompt tokens, {} steps, worst logit difference {worst}, near-ties that changed {swapped}",
            case.prompt.len(),
            case.top.len()
        );
    }
}

/// Stops at the given layer.
struct StopAt(usize);
impl StepHook for StopAt {
    fn between_layers(&mut self, layer: usize) -> bool {
        layer != self.0
    }
}

#[test]
fn a_stopped_step_and_a_restored_checkpoint_leave_no_trace() {
    let Some(bytes) = model_bytes() else { return };
    let model = Model::load(&Gguf::parse(&bytes, &Limits::default()).unwrap()).unwrap();
    let backend = backend();
    let case = &cases()[0];
    let bits = |s: &Session<'_, '_>| s.logits().iter().map(|v| v.to_bits()).collect::<Vec<_>>();
    let step = |s: &mut Session<'_, '_>, t| s.decode(t, &backend, &InlinePool, &mut NoHook);

    let mut plain = Session::new(&model, options()).unwrap();
    plain
        .prefill(&case.prompt, &backend, &InlinePool, &mut NoHook)
        .unwrap();
    let after_prompt = bits(&plain);
    for &t in &case.generated[..8] {
        step(&mut plain, t).unwrap();
    }
    let want = bits(&plain);

    let mut s = Session::new(&model, options()).unwrap();
    let stopped = s.prefill(&case.prompt, &backend, &InlinePool, &mut StopAt(20));
    assert!(matches!(stopped, Err(InferenceError::Cancelled)));
    assert_eq!(s.position(), 0);
    s.prefill(&case.prompt, &backend, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(bits(&s), after_prompt);
    let (saved, _) = RecurrentCheckpoint::try_alloc(checkpoint::plan(&model), None, None);
    let mut saved = saved.unwrap();
    assert!(saved.capture(&s));
    for _ in 0..2 {
        for &t in &case.generated[..8] {
            let stopped = s.decode(t, &backend, &InlinePool, &mut StopAt(23));
            assert!(matches!(stopped, Err(InferenceError::Cancelled)));
            step(&mut s, t).unwrap();
        }
        assert_eq!(bits(&s), want);
        // Other tokens, then back to the end of the prompt.
        for t in 100..110 {
            step(&mut s, t).unwrap();
        }
        assert!(saved.restore(&mut s));
        assert_eq!(s.position(), case.prompt.len());
    }
}

/// Chats as the model's own template renders them (`tools/lfm3/chat_vectors.py`)
/// against what a session holds after the same turns.
#[test]
fn chats_have_the_tokens_of_the_models_own_template() {
    let Some(bytes) = model_bytes() else { return };
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let tok = tokenizer::Tokenizer::from_gguf(&gguf).unwrap();
    let Some(model_format::MetaValue::Str(template)) = gguf.get("tokenizer.chat_template") else {
        panic!("no template");
    };
    assert!(!chat::detect_qwen35(false, Some(template)));
    // Off in the file: the template writes the start token itself.
    assert!(!tok.add_bos);
    let template = ChatTemplate::detect(Some(template));
    assert_eq!(template, ChatTemplate::Lfm3);
    let text = std::fs::read_to_string(root().join("tests/vectors/lfm3_chat.json")).unwrap();
    let doc = json::parse(&text).unwrap();
    for case in doc.get("cases").and_then(|x| x.as_arr()).unwrap() {
        let turns = case.get("turns").and_then(|x| x.as_arr()).unwrap();
        let mut got = Vec::new();
        for (i, turn) in turns.iter().enumerate() {
            let turn = turn.as_str().unwrap();
            if i % 2 == 0 {
                got.extend(chat::user_turn_tokens(template, &tok, turn, i == 0));
            } else {
                tok.encode(turn, false, 10_000, &mut got).unwrap();
                got.extend(chat::end_of_turn_token(template, &tok));
                got.extend(chat::end_turn_suffix(template, &tok));
            }
        }
        let want = case.get("ids").and_then(|x| x.as_arr()).unwrap();
        let want: Vec<u32> = want.iter().map(|x| x.as_u64().unwrap() as u32).collect();
        assert_eq!(got, want);
    }
}
