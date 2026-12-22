# Parity vectors and integration tests

This directory holds data shared by the integration tests:

* `tests/vectors/tokenizer_parity.json` — `llama-tokenize` SPM output (pinned
  llama.cpp) for 11 prompts including unicode/emoji/whitespace/newlines.
* `tests/vectors/tokenizer_bpe_parity.json` — GPT-2 BPE output for 15 prompts
  (unicode/emoji/ZWJ, whitespace, contractions, punctuation, digit runs) from
  the SmolLM2-135M tokenizer. Both are used by
  `crates/tokenizer/tests/parity.rs`.
* `tests/vectors/<model>-<weights>.json` — llama.cpp greedy reference for
  `n = 64`: prompt tokens, generated token ids, and top-5 logits for the first
  4 steps. Covers `stories15M`/`stories260K` × `f32`/`f16`/`q8_0`/`q4_0`
  (prompt `Once upon a time`) plus `tinyllama-1.1b` and `smollm2-135m` ×
  `q8_0`/`q4_0` (prompt `The quick brown fox jumps over the lazy dog.`).
  Used by `platform/hosted/tests/parity.rs`; `tools/models/parity.sh` checks
  all 64 tokens on both scalar and aarch64 backends.
* `tests/support/json.rs` — dependency-free JSON parser shared by those
  integration tests.

The workspace root is a virtual manifest (no root package), so Cargo
integration test binaries live in the owned crates
(`crates/tokenizer/tests/`, `platform/hosted/tests/`,
`crates/inference-core/tests/`) and reference these files relative to the
repository root. Regenerate vectors with `tools/models/parity.sh`; tests skip
with a clear message when model files under `models/` are absent.
