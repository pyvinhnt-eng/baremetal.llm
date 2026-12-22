#![no_main]

use libfuzzer_sys::fuzz_target;
use model_format::{Gguf, Limits};
use std::sync::OnceLock;
use tokenizer::Tokenizer;

/// Tiny SPM tokenizer GGUF fixture built in code: the same shape as the one
/// in the tokenizer crate's tests (special tokens, a few merges as tokens and
/// byte tokens `<0x00>`..`<0xFF>`).
fn build_fixture() -> Vec<u8> {
    fn push_str(out: &mut Vec<u8>, s: &str) {
        out.extend_from_slice(&(s.len() as u64).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    fn kv_str(out: &mut Vec<u8>, key: &str, val: &str) {
        push_str(out, key);
        out.extend_from_slice(&8u32.to_le_bytes());
        push_str(out, val);
    }
    fn kv_u32(out: &mut Vec<u8>, key: &str, val: u32) {
        push_str(out, key);
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    }
    fn kv_bool(out: &mut Vec<u8>, key: &str, val: bool) {
        push_str(out, key);
        out.extend_from_slice(&7u32.to_le_bytes());
        out.push(u8::from(val));
    }
    fn kv_str_array(out: &mut Vec<u8>, key: &str, vals: &[String]) {
        push_str(out, key);
        out.extend_from_slice(&9u32.to_le_bytes());
        out.extend_from_slice(&8u32.to_le_bytes());
        out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
        for v in vals {
            push_str(out, v);
        }
    }
    fn kv_f32_array(out: &mut Vec<u8>, key: &str, vals: &[f32]) {
        push_str(out, key);
        out.extend_from_slice(&9u32.to_le_bytes());
        out.extend_from_slice(&6u32.to_le_bytes());
        out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
        for v in vals {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    fn kv_i32_array(out: &mut Vec<u8>, key: &str, vals: &[i32]) {
        push_str(out, key);
        out.extend_from_slice(&9u32.to_le_bytes());
        out.extend_from_slice(&5u32.to_le_bytes());
        out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
        for v in vals {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }

    let mut tokens: Vec<String> = [
        "<unk>",
        "<s>",
        "</s>",
        "\u{2581}",
        "\u{2581}h",
        "\u{2581}he",
        "\u{2581}hel",
        "\u{2581}hell",
        "\u{2581}hello",
        "a",
        "b",
        "c",
        "d",
        "e",
        "f",
        "g",
        "hello",
        "world",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    let mut kinds: Vec<i32> = vec![2, 3, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
    let mut scores: Vec<f32> = vec![
        0.0, 0.0, 0.0, -1.0, -2.0, -2.0, -2.0, -2.0, -1.5, -1.0, -1.0, -1.0, -1.0, -1.0, -1.0,
        -1.0, -1.0, -1.0,
    ];
    for b in 0..=255u16 {
        tokens.push(format!("<0x{b:02X}>"));
        kinds.push(6);
        scores.push(0.0);
    }

    let mut kv = Vec::new();
    kv_str(&mut kv, "tokenizer.ggml.model", "llama");
    kv_str_array(&mut kv, "tokenizer.ggml.tokens", &tokens);
    kv_f32_array(&mut kv, "tokenizer.ggml.scores", &scores);
    kv_i32_array(&mut kv, "tokenizer.ggml.token_type", &kinds);
    kv_u32(&mut kv, "tokenizer.ggml.bos_token_id", 1);
    kv_u32(&mut kv, "tokenizer.ggml.eos_token_id", 2);
    kv_u32(&mut kv, "tokenizer.ggml.unknown_token_id", 0);
    kv_bool(&mut kv, "tokenizer.ggml.add_bos_token", true);

    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&8u64.to_le_bytes());
    out.extend_from_slice(&kv);
    out
}

static FIXTURE: OnceLock<Vec<u8>> = OnceLock::new();

fuzz_target!(|data: &[u8]| {
    let bytes = FIXTURE.get_or_init(build_fixture);
    let Ok(g) = Gguf::parse(bytes, &Limits::default()) else {
        return;
    };
    let Ok(tok) = Tokenizer::from_gguf(&g) else {
        return;
    };
    let text = String::from_utf8_lossy(data);
    let max_tokens = text.len().saturating_mul(2).saturating_add(16).min(8192);
    let mut ids = Vec::new();
    let _ = tok.encode(&text, tok.add_bos, max_tokens, &mut ids);
    let mut decoded = Vec::new();
    for &id in ids.iter().take(256) {
        let _ = tok.kind(id);
        tok.piece_bytes(id, &mut decoded);
    }
    let _ = tok.decode(&ids, &mut decoded);
    let _ = tok.token_id(&text);
});
