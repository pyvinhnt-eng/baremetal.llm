//! Qwen3.5 template-rendered history (Phase 20 D3) against the model's own
//! chat template, using the real tokenizer when models/ has the model.

use inference_core::chat::qwen35_history_turn_tokens;
use model_format::{Gguf, Limits};
use tokenizer::Tokenizer;

#[test]
fn qwen35_history_turn_matches_chat_template_rendering() {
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
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let tok = Tokenizer::from_gguf(&gguf).unwrap();
    // The template trims both texts and drops the reasoning entirely.
    let ids = qwen35_history_turn_tokens(&tok, "  What is 2+2?\n", "\n4, because 2+2=4. ");
    // `decode` omits control tokens, so check the specials by id and the
    // remaining text separately.
    let start = tok.token_id("<|im_start|>").unwrap();
    let end = tok.token_id("<|im_end|>").unwrap();
    let think_open = tok.token_id("<think>");
    let at = |id: u32| {
        ids.iter()
            .enumerate()
            .filter(|(_, &t)| t == id)
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    };
    assert_eq!(at(start).len(), 2);
    assert_eq!(at(end).len(), 2);
    assert_eq!(ids[0], start);
    assert_eq!(
        ids[ids.len() - 2],
        end,
        "turn ends with <|im_end|> then a newline"
    );
    if let Some(t) = think_open {
        assert!(!ids.contains(&t), "history must not contain a think block");
    }
    let mut text = Vec::new();
    tok.decode(&ids, &mut text);
    assert_eq!(
        String::from_utf8(text).unwrap(),
        "user\nWhat is 2+2?\nassistant\n4, because 2+2=4.\n"
    );
}
