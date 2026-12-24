//! Chat-template detection and turn formatting.
//!
//! Templates:
//! * [`ChatTemplate::ChatMl`][]: SmolLM2-style
//!   `<|im_start|>user\n{text}<|im_end|>\n<|im_start|>assistant\n`.
//! * [`ChatTemplate::Zephyr`][]: TinyLlama-style
//!   `<|user|>\n{text}</s>\n<|assistant|>\n`.
//! * [`ChatTemplate::Raw`][]: no template (e.g. TinyStories); the text stream
//!   is continued directly.
//!
//! Special tokens are emitted by vocabulary id, never tokenized as plain
//! text. Literal header markers that are not single vocabulary entries in a
//! model (for example `<|user|>` in TinyLlama's SentencePiece vocab) fall
//! back to normal text encoding, matching the model's own chat template.

use alloc::vec::Vec;
use tokenizer::Tokenizer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatTemplate {
    Raw,
    ChatMl,
    Zephyr,
    /// LFM3: ChatML after a start token, with an empty think block before
    /// every answer. Its own template renders earlier turns the same way.
    Lfm3,
}

/// Only LFM3 templates write the empty think block without line breaks.
const EMPTY_THINK: &str = "<think></think>";

impl ChatTemplate {
    /// Detects the template from the model's `tokenizer.chat_template`
    /// metadata string.
    pub fn detect(template_str: Option<&str>) -> Self {
        match template_str {
            Some(s) if s.contains("<|im_start|>") && s.contains(EMPTY_THINK) => Self::Lfm3,
            Some(s) if s.contains("<|im_start|>") => Self::ChatMl,
            Some(s) if s.contains("<|user|>") && s.contains("<|assistant|>") => Self::Zephyr,
            _ => Self::Raw,
        }
    }

    /// Short stable name ("raw", "chatml", "zephyr").
    pub const fn name(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::ChatMl => "chatml",
            Self::Zephyr => "zephyr",
            Self::Lfm3 => "lfm3",
        }
    }
}

/// Free-function form of [`ChatTemplate::detect`].
pub fn detect(template_str: Option<&str>) -> ChatTemplate {
    ChatTemplate::detect(template_str)
}

fn encode_text(tok: &Tokenizer, text: &str, add_bos: bool, out: &mut Vec<u32>) {
    if text.is_empty() {
        if add_bos {
            if let Some(bos) = tok.bos {
                out.push(bos);
            }
        }
        return;
    }
    let max_tokens = out
        .len()
        .saturating_add(text.len().saturating_mul(8))
        .saturating_add(64);
    // Capacity is sized generously above; an encode error can only come
    // from an absurdly long prompt, in which case nothing is appended.
    let _ = tok.encode(text, add_bos, max_tokens, out);
}

/// Emits `literal` as its vocabulary id when it is a single token, otherwise
/// as normal text (no BOS).
fn push_token_or_text(tok: &Tokenizer, literal: &str, out: &mut Vec<u32>) {
    match tok.token_id(literal) {
        Some(id) => out.push(id),
        None => encode_text(tok, literal, false, out),
    }
}

/// Token id of a special token literal, preferring the exact vocab entry and
/// falling back to the tokenizer's bos/eos field for `<s>`/`</s>`.
fn special_id(tok: &Tokenizer, literal: &str) -> Option<u32> {
    tok.token_id(literal).or(match literal {
        "<s>" => tok.bos,
        "</s>" => tok.eos,
        _ => None,
    })
}

fn push_special(tok: &Tokenizer, literal: &str, out: &mut Vec<u32>) {
    match special_id(tok, literal) {
        Some(id) => out.push(id),
        None => encode_text(tok, literal, false, out),
    }
}

/// Ids for one user turn plus the assistant header, ready to be prefilled
/// into the KV cache. `first_turn` controls whether a BOS token (for
/// templates whose tokenizer adds one, and for raw text) is emitted.
pub fn user_turn_tokens(
    tpl: ChatTemplate,
    tokenizer: &Tokenizer,
    text: &str,
    first_turn: bool,
) -> Vec<u32> {
    let mut out = Vec::new();
    match tpl {
        ChatTemplate::Raw => {
            // Raw continuation honours the tokenizer's add_bos policy; only
            // the first turn of a conversation may prepend BOS.
            encode_text(tokenizer, text, first_turn && tokenizer.add_bos, &mut out);
        }
        ChatTemplate::ChatMl | ChatTemplate::Lfm3 => {
            // LFM3's template writes the start token itself.
            if first_turn && (tokenizer.add_bos || tpl == ChatTemplate::Lfm3) {
                if let Some(bos) = tokenizer.bos {
                    out.push(bos);
                }
            }
            push_special(tokenizer, "<|im_start|>", &mut out);
            encode_text(tokenizer, "user\n", false, &mut out);
            encode_text(tokenizer, text, false, &mut out);
            push_special(tokenizer, "<|im_end|>", &mut out);
            encode_text(tokenizer, "\n", false, &mut out);
            push_special(tokenizer, "<|im_start|>", &mut out);
            encode_text(tokenizer, "assistant\n", false, &mut out);
            if tpl == ChatTemplate::Lfm3 {
                encode_text(tokenizer, EMPTY_THINK, false, &mut out);
            }
        }
        ChatTemplate::Zephyr => {
            if first_turn && tokenizer.add_bos {
                if let Some(bos) = special_id(tokenizer, "<s>") {
                    out.push(bos);
                }
            }
            push_token_or_text(tokenizer, "<|user|>", &mut out);
            encode_text(tokenizer, "\n", false, &mut out);
            encode_text(tokenizer, text, false, &mut out);
            push_special(tokenizer, "</s>", &mut out);
            encode_text(tokenizer, "\n", false, &mut out);
            push_token_or_text(tokenizer, "<|assistant|>", &mut out);
            encode_text(tokenizer, "\n", false, &mut out);
        }
    }
    out
}

/// Token that terminates an assistant turn in the KV cache, or `None` for
/// raw models (no turn framing).
pub fn end_of_turn_token(tpl: ChatTemplate, tokenizer: &Tokenizer) -> Option<u32> {
    match tpl {
        ChatTemplate::Raw => None,
        ChatTemplate::ChatMl | ChatTemplate::Lfm3 => special_id(tokenizer, "<|im_end|>"),
        ChatTemplate::Zephyr => special_id(tokenizer, "</s>"),
    }
}

/// Tokens the template puts between the end of an answer and the next turn.
pub fn end_turn_suffix(tpl: ChatTemplate, tokenizer: &Tokenizer) -> Vec<u32> {
    match tpl {
        ChatTemplate::Lfm3 => qwen35_end_turn_suffix(tokenizer),
        ChatTemplate::Raw | ChatTemplate::ChatMl | ChatTemplate::Zephyr => Vec::new(),
    }
}

/// Detects the Qwen3.5 non-thinking chat prompt from the model architecture
/// (`general.architecture = qwen35`) or from its `tokenizer.chat_template`
/// metadata (`ChatML` markers plus a `<think>` block). SmolLM2's ChatML
/// template has no think markers, so it stays on [`ChatTemplate::ChatMl`].
pub fn detect_qwen35(arch_qwen35: bool, template_str: Option<&str>) -> bool {
    arch_qwen35
        || matches!(
            template_str,
            Some(s)
                if s.contains("<|im_start|>")
                    && s.contains("<think>")
                    && s.contains("</think>")
                    && !s.contains(EMPTY_THINK)
        )
}

/// Ids for one Qwen3.5 user turn plus the non-thinking assistant header:
/// `<|im_start|>user\n{text}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n`.
/// The Qwen3.5 tokenizer has `add_bos = false`; no BOS is emitted on any turn.
pub fn qwen35_user_turn_tokens(tokenizer: &Tokenizer, text: &str) -> Vec<u32> {
    qwen35_turn_tokens(tokenizer, text, false)
}

/// Ids for one Qwen3.5 user turn plus the assistant header. `thinking`
/// follows the model's own template with `enable_thinking=true`: the header
/// ends in `<think>\n` and the model writes its reasoning, `</think>`, then
/// the answer. Without `thinking` the header carries the empty think block
/// (`enable_thinking` false/undefined, the template default).
///
/// Earlier turns stay in the recurrent/KV state exactly as generated: the
/// reference template re-renders past assistant turns without any think
/// block, which an incremental session cannot do without re-prefilling the
/// whole history (documented deviation, `docs/phase19/REPORT.md`).
pub fn qwen35_turn_tokens(tokenizer: &Tokenizer, text: &str, thinking: bool) -> Vec<u32> {
    let mut out = Vec::new();
    push_special(tokenizer, "<|im_start|>", &mut out);
    encode_text(tokenizer, "user\n", false, &mut out);
    encode_text(tokenizer, text, false, &mut out);
    push_special(tokenizer, "<|im_end|>", &mut out);
    encode_text(tokenizer, "\n", false, &mut out);
    push_special(tokenizer, "<|im_start|>", &mut out);
    encode_text(tokenizer, "assistant\n", false, &mut out);
    if thinking {
        encode_text(tokenizer, "<think>\n", false, &mut out);
    } else {
        encode_text(tokenizer, "<think>\n\n</think>\n\n", false, &mut out);
    }
    out
}

/// How earlier turns of a thinking model's conversation are kept in context
/// (Phase 20 D3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThinkingHistory {
    /// Earlier turns stay in the KV/recurrent state exactly as generated,
    /// reasoning blocks included (incremental, no replay; the Phase 19
    /// behaviour and the default).
    #[default]
    RetainGenerated,
    /// Earlier assistant turns are rendered as the model's chat template
    /// renders history: answer only, no think block. The session cannot drop
    /// tokens, so each new turn resets it and re-prefills the stripped
    /// history ([`crate::conversation::Conversation::last_replay_tokens`]
    /// reports the cost).
    TemplateCompatible,
}

/// One finished Qwen3.5 exchange as its chat template renders it in the
/// history: `<|im_start|>user\n{user}<|im_end|>\n<|im_start|>assistant\n
/// {answer}<|im_end|>\n`, both texts trimmed and the reasoning (and any
/// empty think block) dropped. Pass the answer text only (what
/// [`ThinkSplit`] classified as [`ThinkPart::Answer`]).
pub fn qwen35_history_turn_tokens(tokenizer: &Tokenizer, user: &str, answer: &str) -> Vec<u32> {
    let mut out = Vec::new();
    push_special(tokenizer, "<|im_start|>", &mut out);
    encode_text(tokenizer, "user\n", false, &mut out);
    encode_text(tokenizer, user.trim(), false, &mut out);
    push_special(tokenizer, "<|im_end|>", &mut out);
    encode_text(tokenizer, "\n", false, &mut out);
    push_special(tokenizer, "<|im_start|>", &mut out);
    encode_text(tokenizer, "assistant\n", false, &mut out);
    encode_text(tokenizer, answer.trim(), false, &mut out);
    push_special(tokenizer, "<|im_end|>", &mut out);
    encode_text(tokenizer, "\n", false, &mut out);
    out
}

/// Splits a Qwen3.5 thinking-mode reply into reasoning and answer as tokens
/// stream in: everything before the `</think>` token is reasoning, the
/// `</think>` token itself is a marker (not displayed), the rest is the
/// answer. A non-thinking turn starts directly in the answer phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThinkSplit {
    end_token: Option<u32>,
    thinking: bool,
}

/// What a generated token is, for display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThinkPart {
    /// Reasoning text (inside the think block).
    Reasoning,
    /// The `</think>` marker: the answer starts with the next token.
    EndOfReasoning,
    /// Answer text.
    Answer,
}

impl ThinkSplit {
    /// `thinking` is the mode the turn was started in.
    pub fn new(tokenizer: &Tokenizer, thinking: bool) -> Self {
        Self {
            end_token: special_id(tokenizer, "</think>"),
            thinking,
        }
    }

    /// True while the model is still inside its reasoning block.
    pub fn in_reasoning(&self) -> bool {
        self.thinking
    }

    /// Classifies the next generated token and advances the phase.
    pub fn push(&mut self, token: u32) -> ThinkPart {
        if !self.thinking {
            return ThinkPart::Answer;
        }
        if Some(token) == self.end_token {
            self.thinking = false;
            return ThinkPart::EndOfReasoning;
        }
        ThinkPart::Reasoning
    }
}

/// Tokens the Qwen3.5 template puts after an assistant `<|im_end|>`: a
/// newline before the next `<|im_start|>` (pass to
/// [`crate::conversation::Conversation::set_end_turn_suffix`]).
pub fn qwen35_end_turn_suffix(tokenizer: &Tokenizer) -> Vec<u32> {
    let mut out = Vec::new();
    encode_text(tokenizer, "\n", false, &mut out);
    out
}

/// Tokens that close a reasoning block cut short (reply limit, cancel):
/// `</think>\n\n`, as the template writes it. A frontend passes them to
/// [`crate::conversation::Conversation::set_turn_close`] before committing a thinking turn
/// still in [`ThinkSplit::in_reasoning`].
pub fn qwen35_close_reasoning_tokens(tokenizer: &Tokenizer) -> Vec<u32> {
    let mut out = Vec::new();
    encode_text(tokenizer, "</think>\n\n", false, &mut out);
    out
}

/// True when `token` terminates a Qwen3.5 assistant turn: `<|im_end|>`
/// (248046) or `<|endoftext|>`.
pub fn qwen35_is_stop_token(tokenizer: &Tokenizer, token: u32) -> bool {
    special_id(tokenizer, "<|im_end|>") == Some(token)
        || special_id(tokenizer, "<|endoftext|>") == Some(token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use alloc::string::String;
    use alloc::vec;
    use model_format::{Gguf, Limits};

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
    fn kv_u32_array(out: &mut Vec<u8>, key: &str, vals: &[u32]) {
        push_str(out, key);
        out.extend_from_slice(&9u32.to_le_bytes());
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
        for v in vals {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }

    /// Synthetic SentencePiece vocab: unk/bos/eos + control specials + byte
    /// fallback tokens for every byte. `with_chatml`/`with_zephyr` control
    /// which special tokens exist so detection and fallback can be tested.
    fn synthetic_tokenizer(add_bos: bool, chatml: bool, zephyr: bool) -> Tokenizer {
        let mut tokens: Vec<String> = vec!["<unk>".into(), "<s>".into(), "</s>".into()];
        let mut types: Vec<u32> = vec![2, 3, 3];
        if chatml {
            tokens.push("<|im_start|>".into());
            types.push(3);
            tokens.push("<|im_end|>".into());
            types.push(3);
        }
        if zephyr {
            tokens.push("<|user|>".into());
            types.push(3);
            tokens.push("<|assistant|>".into());
            types.push(3);
        }
        for b in 0..=255u8 {
            tokens.push(format!("<0x{b:02X}>"));
            types.push(6);
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"GGUF");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes()); // tensors
        out.extend_from_slice(&8u64.to_le_bytes());
        kv_str(&mut out, "tokenizer.ggml.model", "llama");
        kv_str_array(&mut out, "tokenizer.ggml.tokens", &tokens);
        kv_u32_array(&mut out, "tokenizer.ggml.token_type", &types);
        kv_u32(&mut out, "tokenizer.ggml.bos_token_id", 1);
        kv_u32(&mut out, "tokenizer.ggml.eos_token_id", 2);
        kv_u32(&mut out, "tokenizer.ggml.unknown_token_id", 0);
        kv_bool(&mut out, "tokenizer.ggml.add_bos_token", add_bos);
        kv_bool(&mut out, "tokenizer.ggml.add_space_prefix", false);
        let g = Gguf::parse(&out, &Limits::default()).unwrap();
        Tokenizer::from_gguf(&g).unwrap()
    }

    #[test]
    fn detect_templates() {
        assert_eq!(detect(None), ChatTemplate::Raw);
        assert_eq!(detect(Some("plain text")), ChatTemplate::Raw);
        let chatml = "{% for m in messages %}<|im_start|>{{ m.role }}\n...";
        assert_eq!(detect(Some(chatml)), ChatTemplate::ChatMl);
        let zephyr = "{{ '<|user|>\n' + c + eos }} {{ '<|assistant|>' }}";
        assert_eq!(detect(Some(zephyr)), ChatTemplate::Zephyr);
        // Missing one of the two markers is not Zephyr.
        assert_eq!(detect(Some("<|user|> only")), ChatTemplate::Raw);
        assert_eq!(detect(Some("<|assistant|> only")), ChatTemplate::Raw);
        assert_eq!(ChatTemplate::ChatMl.name(), "chatml");
        assert_eq!(ChatTemplate::Zephyr.name(), "zephyr");
        assert_eq!(ChatTemplate::Raw.name(), "raw");
    }

    #[test]
    fn chatml_uses_special_ids_not_text() {
        let tok = synthetic_tokenizer(false, true, false);
        let ids = user_turn_tokens(ChatTemplate::ChatMl, &tok, "hi", true);
        // Find special ids explicitly.
        let im_start = tok.token_id("<|im_start|>").unwrap();
        let im_end = tok.token_id("<|im_end|>").unwrap();
        let h = tok.token_id("<0x68>").unwrap();
        let i = tok.token_id("<0x69>").unwrap();
        assert_eq!(
            ids,
            vec![
                im_start,
                tok.token_id("<0x75>").unwrap(), // u
                tok.token_id("<0x73>").unwrap(), // s
                tok.token_id("<0x65>").unwrap(), // e
                tok.token_id("<0x72>").unwrap(), // r
                tok.token_id("<0x0A>").unwrap(), // \n
                h,
                i,
                im_end,
                tok.token_id("<0x0A>").unwrap(),
                im_start,
                tok.token_id("<0x61>").unwrap(), // a
                tok.token_id("<0x73>").unwrap(),
                tok.token_id("<0x73>").unwrap(),
                tok.token_id("<0x69>").unwrap(),
                tok.token_id("<0x73>").unwrap(),
                tok.token_id("<0x74>").unwrap(),
                tok.token_id("<0x61>").unwrap(),
                tok.token_id("<0x6E>").unwrap(),
                tok.token_id("<0x74>").unwrap(),
                tok.token_id("<0x0A>").unwrap(),
            ]
        );
        assert!(!ids.contains(&tok.token_id("<0x3C>").unwrap())); // '<' never tokenized
        assert_eq!(end_of_turn_token(ChatTemplate::ChatMl, &tok), Some(im_end));
        // Second turn does not prepend another BOS (none configured here).
        let again = user_turn_tokens(ChatTemplate::ChatMl, &tok, "hi", false);
        assert_eq!(again, ids);
    }

    #[test]
    fn zephyr_uses_bos_eos_and_fallback_text_markers() {
        // No <|user|> in vocab: falls back to text; </s> and <s> by id.
        let tok = synthetic_tokenizer(true, false, false);
        let ids = user_turn_tokens(ChatTemplate::Zephyr, &tok, "hi", true);
        let bos = tok.token_id("<s>").unwrap();
        let eos = tok.token_id("</s>").unwrap();
        let lt = tok.token_id("<0x3C>").unwrap();
        let bar = tok.token_id("<0x7C>").unwrap();
        let user = [
            tok.token_id("<0x75>").unwrap(),
            tok.token_id("<0x73>").unwrap(),
            tok.token_id("<0x65>").unwrap(),
            tok.token_id("<0x72>").unwrap(),
            bar,
        ];
        assert_eq!(&ids[..6], &[bos, lt, bar, user[0], user[1], user[2]]);
        assert!(ids.windows(5).any(|w| w == user));
        assert!(ids.contains(&eos));
        // </s> appears once, before the assistant header newline.
        assert_eq!(ids.iter().filter(|&&id| id == eos).count(), 1);
        assert!(ids
            .windows(2)
            .any(|w| w == [eos, tok.token_id("<0x0A>").unwrap()]));
        assert!(ids.ends_with(&[tok.token_id("<0x0A>").unwrap()]));
        assert_eq!(end_of_turn_token(ChatTemplate::Zephyr, &tok), Some(eos));
        // Second turn has no BOS.
        let again = user_turn_tokens(ChatTemplate::Zephyr, &tok, "hi", false);
        assert_eq!(again[0], lt);
        assert!(!again.contains(&bos));
        // When <|user|>/<|assistant|> are real vocab tokens they are by id.
        let tok2 = synthetic_tokenizer(true, false, true);
        let uid = tok2.token_id("<|user|>").unwrap();
        let aid = tok2.token_id("<|assistant|>").unwrap();
        let ids2 = user_turn_tokens(ChatTemplate::Zephyr, &tok2, "hi", true);
        assert_eq!(ids2[1], uid);
        assert!(ids2.contains(&aid));
    }

    fn synthetic_qwen35_tokenizer(add_bos: bool) -> Tokenizer {
        let mut tokens: Vec<String> = vec!["<unk>".into(), "<s>".into(), "</s>".into()];
        let mut types: Vec<u32> = vec![2, 3, 3];
        for special in [
            "<|im_start|>",
            "<|im_end|>",
            "<|endoftext|>",
            "<think>",
            "</think>",
        ] {
            tokens.push(special.into());
            types.push(3);
        }
        for b in 0..=255u8 {
            tokens.push(format!("<0x{b:02X}>"));
            types.push(6);
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"GGUF");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&8u64.to_le_bytes());
        kv_str(&mut out, "tokenizer.ggml.model", "llama");
        kv_str_array(&mut out, "tokenizer.ggml.tokens", &tokens);
        kv_u32_array(&mut out, "tokenizer.ggml.token_type", &types);
        kv_u32(&mut out, "tokenizer.ggml.bos_token_id", 1);
        kv_u32(&mut out, "tokenizer.ggml.eos_token_id", 2);
        kv_u32(&mut out, "tokenizer.ggml.unknown_token_id", 0);
        kv_bool(&mut out, "tokenizer.ggml.add_bos_token", add_bos);
        kv_bool(&mut out, "tokenizer.ggml.add_space_prefix", false);
        let g = Gguf::parse(&out, &Limits::default()).unwrap();
        Tokenizer::from_gguf(&g).unwrap()
    }

    #[test]
    fn qwen35_non_thinking_prompt_and_stop_tokens() {
        let tok = synthetic_qwen35_tokenizer(true);
        let ids = qwen35_user_turn_tokens(&tok, "hi");
        let b = |s: &str| tok.token_id(s).unwrap();
        let mut expected = vec![b("<|im_start|>")];
        for c in "user\n".bytes() {
            expected.push(tok.token_id(&format!("<0x{c:02X}>")).unwrap());
        }
        for c in "hi".bytes() {
            expected.push(tok.token_id(&format!("<0x{c:02X}>")).unwrap());
        }
        expected.push(b("<|im_end|>"));
        expected.push(tok.token_id("<0x0A>").unwrap());
        expected.push(b("<|im_start|>"));
        for c in "assistant\n".bytes() {
            expected.push(tok.token_id(&format!("<0x{c:02X}>")).unwrap());
        }
        expected.push(b("<think>"));
        expected.push(tok.token_id("<0x0A>").unwrap());
        expected.push(tok.token_id("<0x0A>").unwrap());
        expected.push(b("</think>"));
        expected.push(tok.token_id("<0x0A>").unwrap());
        expected.push(tok.token_id("<0x0A>").unwrap());
        assert_eq!(ids, expected);
        // No BOS on any turn, even if the tokenizer metadata says add_bos.
        assert!(!ids.contains(&b("<s>")));
        assert_eq!(qwen35_user_turn_tokens(&tok, "hi"), ids);
        assert!(qwen35_is_stop_token(&tok, b("<|im_end|>")));
        assert!(qwen35_is_stop_token(&tok, b("<|endoftext|>")));
        assert!(!qwen35_is_stop_token(&tok, b("<|im_start|>")));
        assert!(!qwen35_is_stop_token(&tok, b("<think>")));
    }

    #[test]
    fn qwen35_thinking_prompt_and_split() {
        let tok = synthetic_qwen35_tokenizer(false);
        let b = |s: &str| {
            let mut v = Vec::new();
            push_special(&tok, s, &mut v);
            assert_eq!(v.len(), 1, "{s} must be a single special token");
            v[0]
        };
        let off = qwen35_turn_tokens(&tok, "hi", false);
        assert_eq!(off, qwen35_user_turn_tokens(&tok, "hi"));
        let on = qwen35_turn_tokens(&tok, "hi", true);
        // Same user turn and assistant header; thinking ends with
        // `<think>` + "\n" instead of the closed empty block.
        let think = b("<think>");
        let end = b("</think>");
        let at = on.iter().rposition(|&t| t == think).unwrap();
        assert_eq!(&on[..at], &off[..at]);
        assert!(!on.contains(&end));
        assert!(off.contains(&end));
        assert!(on.len() > at + 1, "newline after <think>");

        // A plain byte token (not a special marker).
        let text = b("<|im_start|>") + 20;
        let mut split = ThinkSplit::new(&tok, true);
        assert!(split.in_reasoning());
        assert_eq!(split.push(text), ThinkPart::Reasoning);
        assert_eq!(split.push(end), ThinkPart::EndOfReasoning);
        assert!(!split.in_reasoning());
        assert_eq!(split.push(text), ThinkPart::Answer);
        assert_eq!(split.push(end), ThinkPart::Answer);
        let mut plain = ThinkSplit::new(&tok, false);
        assert_eq!(plain.push(end), ThinkPart::Answer);
    }

    #[test]
    fn qwen35_detection_leaves_smolm2_chatml_alone() {
        let qwen = "{% if messages %}<|im_start|>{{ m.role }}\n{% endif %}{%- if add_generation_prompt %}{{- '<|im_start|>assistant\n' }}{%- if enable_thinking is defined and enable_thinking is true %}{{- '<think>\n' }}{%- else %}{{- '<think>\n\n</think>\n\n' }}{%- endif %}{%- endif %}";
        assert!(detect_qwen35(false, Some(qwen)));
        assert!(detect_qwen35(true, None));
        let chatml = "{% for m in messages %}<|im_start|>{{ m.role }}\n...";
        assert!(!detect_qwen35(false, Some(chatml)));
        assert!(!detect_qwen35(false, None));
    }

    #[test]
    fn raw_and_missing_specials() {
        let tok = synthetic_tokenizer(true, false, false);
        let ids = user_turn_tokens(ChatTemplate::Raw, &tok, "hi", true);
        assert_eq!(ids[0], tok.token_id("<s>").unwrap());
        assert_eq!(
            &ids[1..],
            &[
                tok.token_id("<0x68>").unwrap(),
                tok.token_id("<0x69>").unwrap()
            ]
        );
        assert_eq!(end_of_turn_token(ChatTemplate::Raw, &tok), None);
        let later = user_turn_tokens(ChatTemplate::Raw, &tok, "hi", false);
        assert_eq!(
            &later,
            &[
                tok.token_id("<0x68>").unwrap(),
                tok.token_id("<0x69>").unwrap()
            ]
        );
        // ChatML on a vocab without <|im_start|>/<|im_end|> encodes the
        // literal markers as bytes rather than failing.
        let tok_plain = synthetic_tokenizer(false, false, false);
        let ids = user_turn_tokens(ChatTemplate::ChatMl, &tok_plain, "", false);
        assert_eq!(ids[0], tok_plain.token_id("<0x3C>").unwrap());
        assert_eq!(end_of_turn_token(ChatTemplate::ChatMl, &tok_plain), None);
    }
}
