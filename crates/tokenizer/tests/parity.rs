//! Tokenizer parity against llama.cpp `llama-tokenize` reference vectors.
//! SPM vectors live in `tests/vectors/tokenizer_parity.json` (stories15M) and
//! GPT-2 BPE vectors in `tests/vectors/tokenizer_bpe_parity.json`
//! (SmolLM2-135M). Each is skipped when its model file is absent.

#[path = "../../../tests/support/json.rs"]
mod json;

use model_format::{Gguf, Limits};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tokenizer::Tokenizer;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn require_models() -> bool {
    std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1")
}

fn check(root: &Path, model_rel: &str, vectors_rel: &str) {
    let model_path = root.join(model_rel);
    if !model_path.exists() {
        if require_models() {
            panic!(
                "missing model for tokenizer parity {vectors_rel}: {} (run tools/models/fetch.sh)",
                model_path.display()
            );
        }
        println!(
            "skipping tokenizer parity {vectors_rel}: {} not found (run tools/models/fetch.sh)",
            model_path.display()
        );
        return;
    }
    let vec_text = std::fs::read_to_string(root.join(vectors_rel)).expect("read tokenizer vectors");
    let doc = json::parse(&vec_text).expect("parse tokenizer vectors");
    let bytes = std::fs::read(&model_path).expect("read model");
    let gguf = Gguf::parse(&bytes, &Limits::default()).expect("parse gguf");
    let tok = Tokenizer::from_gguf(&gguf).expect("build tokenizer");
    let cases = doc.get("cases").and_then(|c| c.as_arr()).expect("cases");
    assert!(!cases.is_empty());
    for case in cases {
        let prompt = case.get("prompt").and_then(|p| p.as_str()).expect("prompt");
        let want: Vec<u32> = case
            .get("ids")
            .and_then(|a| a.as_arr())
            .expect("ids")
            .iter()
            .map(|x| x.as_u64().expect("id") as u32)
            .collect();
        let mut got = Vec::new();
        tok.encode(prompt, tok.add_bos, 100_000, &mut got)
            .expect("encode");
        assert_eq!(got, want, "{vectors_rel} prompt={prompt:?}");
    }
    println!("tokenizer parity OK: {vectors_rel} ({} cases)", cases.len());
}

#[test]
fn llama_tokenize_parity() {
    let root = repo_root();
    check(
        &root,
        "models/stories15M-f32.gguf",
        "tests/vectors/tokenizer_parity.json",
    );
    check(
        &root,
        "models/smollm2-135m-q8_0.gguf",
        "tests/vectors/tokenizer_bpe_parity.json",
    );
}

/// Vectors from `tools/lfm3/tok_vectors.py`: 23 languages, code, symbols and
/// random mixtures.
#[test]
fn lfm3_tokenizer_parity() {
    check(
        &repo_root(),
        "models/lfm3/LFM3-Omni-2B-Q4_0.gguf",
        "tests/vectors/lfm3_tokenizer.json",
    );
}

#[test]
fn qwen35_tokenizer_parity() {
    let root = repo_root();
    let model_path = root.join("models/qwen3.5-0.8b-q4_0.gguf");
    if !model_path.exists() {
        if require_models() {
            panic!(
                "missing model for qwen35 tokenizer parity: {}",
                model_path.display()
            );
        }
        println!(
            "skipping qwen35 tokenizer parity: {} not found",
            model_path.display()
        );
        return;
    }
    let vec_text = std::fs::read_to_string(root.join("tests/vectors/qwen35_tokenizer_parity.json"))
        .expect("read qwen35 tokenizer vectors");
    let doc = json::parse(&vec_text).expect("parse qwen35 tokenizer vectors");
    let cases = doc.get("cases").and_then(|c| c.as_arr()).expect("cases");
    assert_eq!(cases.len(), 208, "qwen35 parity corpus size");
    let prompts: Vec<String> = cases
        .iter()
        .map(|c| {
            c.get("prompt")
                .and_then(|p| p.as_str())
                .expect("prompt")
                .to_string()
        })
        .collect();
    let wants: Vec<Vec<u32>> = cases
        .iter()
        .map(|c| {
            c.get("ids")
                .and_then(|a| a.as_arr())
                .expect("ids")
                .iter()
                .map(|x| x.as_u64().expect("id") as u32)
                .collect()
        })
        .collect();

    let t_read = Instant::now();
    let bytes = std::fs::read(&model_path).expect("read qwen35 model");
    let read_ms = t_read.elapsed().as_secs_f64() * 1000.0;
    let t_gguf = Instant::now();
    let gguf = Gguf::parse(&bytes, &Limits::default()).expect("parse gguf");
    let gguf_ms = t_gguf.elapsed().as_secs_f64() * 1000.0;
    let t_load = Instant::now();
    let tok = Tokenizer::from_gguf(&gguf).expect("build qwen35 tokenizer");
    let load_ms = t_load.elapsed().as_secs_f64() * 1000.0;

    assert_eq!(tok.vocab_size(), 248_320);
    assert!(!tok.add_bos);
    assert_eq!(tok.eos, Some(248_046));

    let mut encoded: Vec<Vec<u32>> = Vec::with_capacity(prompts.len());
    let t_encode = Instant::now();
    let mut total_ids = 0usize;
    for prompt in &prompts {
        let mut ids = Vec::new();
        tok.encode(prompt, false, 100_000, &mut ids)
            .unwrap_or_else(|e| panic!("encode failed for {prompt:?}: {e:?}"));
        total_ids += ids.len();
        encoded.push(ids);
    }
    let encode_ms = t_encode.elapsed().as_secs_f64() * 1000.0;

    let mut mismatches = 0usize;
    for (i, ((prompt, want), got)) in prompts
        .iter()
        .zip(wants.iter())
        .zip(encoded.iter())
        .enumerate()
    {
        if got != want {
            mismatches += 1;
            eprintln!(
                "qwen35 tokenizer mismatch case {i} prompt={prompt:?}: got {got:?}, want {want:?}"
            );
        }
        let mut decoded = Vec::new();
        tok.decode(got, &mut decoded);
        let decoded = String::from_utf8(decoded)
            .unwrap_or_else(|e| panic!("decode not utf8 for case {i} {prompt:?}: {e}"));
        assert_eq!(
            &decoded, prompt,
            "round-trip decode case {i} prompt={prompt:?}"
        );
    }
    assert_eq!(mismatches, 0, "qwen35 tokenizer mismatches: {mismatches}");

    // Special tokens in chat-template text are parsed as single ids, like
    // llama.cpp parse_special=true for CONTROL / USER_DEFINED tokens.
    let mut special = Vec::new();
    tok.encode(
        "<|im_start|>user\n<think>hi</think><|im_end|>\n",
        false,
        128,
        &mut special,
    )
    .expect("encode chat template");
    assert_eq!(
        special,
        vec![248045, 846, 198, 248068, 5834, 248069, 248046, 198],
        "special token ids"
    );
    let mut eot = Vec::new();
    tok.encode("<|endoftext|>", false, 8, &mut eot)
        .expect("encode endoftext");
    assert_eq!(eot, vec![248044], "<|endoftext|> single id");

    // NFC: pinned llama.cpp's BPE path does not apply tokenizer.ggml.normalizer.nfc
    // (composed and decomposed inputs tokenize differently); we match it exactly
    // and expose is_nfc_quick_check() so callers can detect possible composition.
    let mut composed = Vec::new();
    tok.encode("café", false, 64, &mut composed)
        .expect("encode composed café");
    assert_eq!(
        composed,
        vec![895, 56868],
        "llama.cpp ids for composed café"
    );
    let mut decomposed = Vec::new();
    tok.encode("cafe\u{301}", false, 64, &mut decomposed)
        .expect("encode decomposed cafe+U+0301");
    assert_eq!(
        decomposed,
        vec![895, 1795, 52033],
        "llama.cpp ids for decomposed cafe\\u{{301}}"
    );
    assert_ne!(composed, decomposed);
    assert!(tokenizer::is_nfc_quick_check("café"));
    assert!(!tokenizer::is_nfc_quick_check("cafe\u{301}"));

    println!(
        "qwen35 tokenizer parity OK: {}/{} cases, {total_ids} tokens; file read {read_ms:.1} ms, gguf parse {gguf_ms:.1} ms, tokenizer load {load_ms:.1} ms, encode corpus {encode_ms:.2} ms",
        cases.len() - mismatches,
        cases.len()
    );
}
