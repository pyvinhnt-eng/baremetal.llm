//! Layer-by-layer parity of the real Loyal model with the dumps of
//! `tools/loyal/oracle.cpp` (patched llama.cpp).
//!
//! `LOYAL_GGUF=.../loyal-6gb.gguf LOYAL_ORACLE=.../oracle/raw
//! cargo test --release -p inference-core --lib loyal_layer_parity --
//! --ignored --nocapture`
//!
//! It reports the error curve and asserts only the greedy tokens: a step may
//! differ only when llama.cpp's margin over its runner-up is smaller than
//! that step's largest logit difference (a tie at this precision).
//! `LOYAL_STEPS=n` compares only the first `n` generated steps.

extern crate std;

use crate::{KvType, Model, NoHook, Session, SessionOptions};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use backend_scalar::Scalar;
use std::path::Path;

/// Four OS threads per dispatch; the kernels' results do not depend on it.
struct Threads;

impl platform_api::WorkerPool for Threads {
    fn workers(&self) -> usize {
        4
    }
    fn run(&self, n_tasks: usize, f: &(dyn Fn(usize) + Sync)) {
        std::thread::scope(|scope| {
            for w in 0..4.min(n_tasks) {
                scope.spawn(move || (w..n_tasks).step_by(4).for_each(f));
            }
        });
    }
}

fn read_f32(path: &Path) -> Option<Vec<f32>> {
    let bytes = std::fs::read(path).ok()?;
    Some(
        bytes
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect(),
    )
}

/// `(max |a − b|, ‖a − b‖ / ‖b‖)`.
fn error(a: &[f32], b: &[f32]) -> (f32, f64) {
    let (mut max, mut diff, mut norm) = (0.0f32, 0.0f64, 0.0f64);
    for (&a, &b) in a.iter().zip(b) {
        max = max.max((a - b).abs());
        diff += f64::from(a - b) * f64::from(a - b);
        norm += f64::from(b) * f64::from(b);
    }
    (max, (diff / norm).sqrt())
}

fn argmax(v: &[f32]) -> usize {
    (1..v.len()).fold(0, |best, i| if v[i] > v[best] { i } else { best })
}

#[test]
#[ignore = "needs LOYAL_GGUF and LOYAL_ORACLE"]
fn loyal_layer_parity() {
    let model_path = std::env::var("LOYAL_GGUF").expect("LOYAL_GGUF");
    let dir = std::env::var("LOYAL_ORACLE").expect("LOYAL_ORACLE");
    let dir = Path::new(&dir);
    let tokens = std::fs::read_to_string(dir.join("tokens.txt")).unwrap();
    let mut prompt = Vec::new();
    let mut greedy = Vec::new();
    for line in tokens.lines() {
        let mut f = line.split_whitespace();
        match f.next() {
            Some("prompt") => prompt = f.map(|t| t.parse::<u32>().unwrap()).collect(),
            // `gen step token runner-up margin top ms`
            Some("gen") => {
                let v: Vec<&str> = f.collect();
                greedy.push((v[1].parse::<u32>().unwrap(), v[3].parse::<f32>().unwrap()));
            }
            _ => {}
        }
    }

    let logits = read_f32(&dir.join("logits.f32")).unwrap();
    assert!(!greedy.is_empty());
    let vocab = logits.len() / greedy.len();
    if let Ok(steps) = std::env::var("LOYAL_STEPS") {
        greedy.truncate(steps.parse().unwrap());
    }

    let bytes = std::fs::read(&model_path).unwrap();
    let gguf = model_format::Gguf::parse(&bytes, &model_format::Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let mut session = Session::new(
        &model,
        SessionOptions {
            kv_type: KvType::F32,
            context_len: 128,
            max_bytes: u64::MAX,
        },
    )
    .unwrap();

    crate::qwen35::trace::start();
    session
        .prefill(&prompt, &Scalar, &Threads, &mut NoHook)
        .unwrap();
    let mut ours: Vec<(String, usize, Vec<f32>)> = Vec::new();
    for (name, row, data) in crate::qwen35::trace::take() {
        match ours.iter_mut().find(|m| m.0 == name) {
            Some(m) => m.2.extend_from_slice(&data),
            None => ours.push((name, row, data)),
        }
    }

    std::println!(
        "prompt pass, {} tokens: max-abs / relative RMS",
        prompt.len()
    );
    std::println!("layer | attn_norm | final_output | attn_residual | l_out");
    let mut compared = 0;
    for layer in 0..model.config.n_layers {
        let mut line = format!("{layer:2}");
        for kind in ["attn_norm", "final_output", "attn_residual", "l_out"] {
            let name = format!("{kind}-{layer}");
            let reference = read_f32(&dir.join(format!("{name}.f32")));
            let mine = ours.iter().find(|m| m.0 == name);
            match (mine, reference) {
                (Some((_, row, data)), Some(reference)) => {
                    // The oracle's last layer may hold only the final token.
                    assert!(reference.len() <= data.len() && reference.len() % row == 0);
                    let (max, rel) = error(&data[data.len() - reference.len()..], &reference);
                    line += &format!(" | {max:.3e} {rel:.3e}");
                    compared += 1;
                }
                // Attention layers have no `final_output`.
                _ => line += " | -",
            }
        }
        std::println!("{line}");
    }
    assert!(compared >= 3 * model.config.n_layers, "{compared}");

    assert_eq!(vocab, model.config.vocab_size);
    let mut mismatches = 0;
    for (step, (reference, &(token, margin))) in logits.chunks(vocab).zip(&greedy).enumerate() {
        let (max, rel) = error(session.logits(), reference);
        let got = argmax(session.logits());
        std::println!(
            "step {step}: logits max-abs {max:.3e} rel-RMS {rel:.3e} argmax {got} oracle {token} margin {margin}"
        );
        mismatches += usize::from(got != token as usize && margin >= max);
        if step + 1 < greedy.len() {
            session
                .decode(token, &Scalar, &Threads, &mut NoHook)
                .unwrap();
        }
    }
    assert_eq!(mismatches, 0);
}
