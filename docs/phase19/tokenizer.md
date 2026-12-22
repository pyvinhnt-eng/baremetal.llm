# Phase 19 — Qwen3.5 tokenizer (`pre = qwen35`)

Owner: Worker B (`crates/tokenizer`). Evidence labels:
HOST TESTED / EMULATED / SOURCE VERIFIED / PENDING.

## What Qwen3.5 uses

From `models/qwen3.5-0.8b-q4_0.gguf` (SOURCE VERIFIED from GGUF metadata):

- `tokenizer.ggml.model = "gpt2"` — GPT-2 byte-level BPE.
- `tokenizer.ggml.pre = "qwen35"` — selects `PreType::Qwen35`.
- 248,320 tokens, 247,587 merges (no duplicate token strings or merge keys).
- `tokenizer.ggml.add_bos_token = false`, `eos_token_id = 248046` (`<|im_end|>`).
- `tokenizer.ggml.token_type`: 27 `CONTROL`, 6 `USER_DEFINED`, 243 `UNUSED`,
  rest `NORMAL`. Chat markers such as `<|im_start|>`/`<|im_end|>`/
  `<|endoftext|>` are `CONTROL`; `<think>`/`</think>` are `USER_DEFINED`.
- `tokenizer.ggml.normalizer.nfc = true` (see NFC status below).

The tokenizer crate (`no_std + alloc`, `#![forbid(unsafe_code)]`, no regex
crate) implements `PreType::Qwen35`, `split_qwen35`, the byte-level BPE path,
fallible loading, and `Tokenizer::decode` (id list to bytes via `piece_bytes`).

## Splitter rules

`split_qwen35(text)` returns borrowed pre-token pieces covering the whole
input. It is a hand-written port of llama.cpp's qwen35 regex
(`LLAMA_VOCAB_PRE_TYPE_QWEN35`, `src/llama-vocab.cpp:419`), matching the
custom implementation in `src/unicode.cpp` (`unicode_regex_split_custom_qwen35`)
branch-for-branch, including alternation order and greedy semantics:

```
(?:'[sS]|'[tT]|'[rR][eE]|'[vV][eE]|'[mM]|'[lL][lL]|'[dD])
|[^\r\n\p{L}\p{N}]?[\p{L}\p{M}]+
|\p{N}
| ?[^\s\p{L}\p{M}\p{N}]+[\r\n]*
|\s*[\r\n]+
|\s+(?!\S)
|\s+
```

Rules as implemented:

1. **Contractions**: `'s`, `'t`, `'m`, `'d`, `'re`, `'ve`, `'ll`, matched
   case-insensitively. Only ASCII case folding matters for these targets in
   llama.cpp's `unicode_map_lowercase` table (SOURCE VERIFIED from
   `src/unicode-data.cpp`), so `to_ascii_lowercase()` gives identical results.
2. **Letters + marks with optional single prefix**: `[^\r\n\p{L}\p{N}]?[\p{L}\p{M}]+`
   consumes one non-CR/LF/letter/number prefix character (space, punctuation,
   symbol, etc.) if immediately followed by a letter/mark run. A run may start
   with a mark. This is why `"，世界"`, `"\"quoted"`, and `" leading"` stay
   together, while `"Hello, world!"` splits as `"Hello", ",", " world", "!"`.
3. **Numbers**: each `\p{N}` character is its own piece (`"123"` →
   `"1","2","3"`).
4. **Punctuation/symbol run**: optional leading ASCII space followed by one or
   more chars that are not whitespace/letter/mark/number, then any trailing
   `\r`/`\n` characters. Note `[^\r\n\p{L}\p{N}]` can consume a leading space
   before symbols/emoji; a lone trailing space also lands here.
5. **Whitespace with line breaks**: whitespace run ending in `\r`/`\n` is
   matched up to the last `\r`/`\n` (`\s*[\r\n]+`), e.g. `"a \n b"` →
   `"a", " \n", " b"`.
6. **Whitespace not followed by non-whitespace**: `\s+(?!\S)` for runs of 2+
   whitespace chars followed by more text consumes all but the last whitespace
   (`"two  spaces"` → `"two", " ", " spaces"`), leaving the last space for the
   following piece's optional prefix.
7. **Whitespace fallback**: `\s+` consumes the whole run (including trailing
   whitespace at end of input).
8. No-match fallback consumes one character.

Byte-level encoding maps each input byte through the GPT-2 byte-to-Unicode
table (`unicode_byte_to_utf8_map`) and BPE merges run in that encoded space;
`piece_bytes`/`decode` reverse it.

## Unicode table provenance

`crates/tokenizer/src/unicode_tables.rs` is generated from llama.cpp's
`src/unicode-data.cpp` at pinned commit
`5f5aa6d05823365c1a1334eec8da508204b94742`:

- llama.cpp is MIT licensed, Copyright (c) 2023-2026 The ggml authors.
- The file contains 1,117 compact, disjoint inclusive ranges keeping only the
  category bits used by the qwen35 splitter: General_Category `L` (1),
  `M` (2), `N` (4), and the Unicode `White_Space` set (8), i.e. the exact
  `is_letter` / `is_accent_mark` / `is_number` / `is_whitespace` flags of
  llama.cpp's `unicode_cpt_flags`.
- Ranges are sorted; lookup is binary search on non-ASCII with an ASCII fast
  path. Provenance and license are recorded in the file header and here.
- No code is copied from llama.cpp; only the generated Unicode data is used.

## Loading, memory layout, and performance

To keep loading fallible and fast at Qwen scale:

- Tokens (`Vec<String>`), scores, kinds, token-rank ids, special-token ids,
  merge arena bytes, and merge entries all allocate through `try_reserve` /
  `try_reserve_exact`; allocation failure returns `TokenizerError::TooManyTokens`
  instead of aborting. `String` pushes reserve their exact length first.
- Token lookup uses `token_rank: Vec<u32>` sorted by token text (tie-break by
  id, max id wins for duplicates) instead of a cloned `BTreeMap<String, u32>`;
  this avoids duplicating all token strings and per-node allocations.
- Merges use `MergeTable`: a single `Vec<u8>` arena of `left \0 right` keys plus
  sorted 12-byte `(offset, len, rank)` entries. Lookup binary-searches comparing
  `left`/`right` directly without allocating a key string; duplicate keys keep
  the highest rank, matching the old `BTreeMap::insert` overwrite semantics.
- Existing SmolLM2 (`smollm`) and SPM models use the same tables/lookup and
  keep their exact token output (existing parity tests pass unchanged).

HOST TESTED, release build (`cargo test --release -q -p tokenizer -- --nocapture`),
Qwen3.5 Q4_0 GGUF on host:

| Measurement | Result |
|---|---|
| Corpus | `tests/vectors/qwen35_tokenizer_parity.json`, 208 strings, 1,187 tokens |
| Parity | **208/208** cases identical to llama.cpp `llama-tokenize` ids |
| Round-trip | `decode(encode(s)) == s` for all 208 strings |
| `Tokenizer::from_gguf` load | ~62 ms (runs measured 62–65 ms) |
| Encode whole 208-string corpus | ~1.7 ms (runs measured 1.56–1.74 ms) |
| Supporting timings | GGUF parse ~7 ms; cold/warm file read varies (68–185 ms) |

Decode round-trip, special-token ids (`<|im_start|>` 248045, `<|im_end|>`
248046, `<think>` 248068, `</think>` 248069, `<|endoftext|>` 248044), and the
existing SPM/SmolLM2 tokenizer parity tests all pass in debug and release.

Character-level unit coverage in `crates/tokenizer/src/lib.rs` includes
contractions (lower/upper case), space runs, trailing spaces, `\r\n`/`\n`/tab
handling, single-character number splitting, CJK/Unicode letters, punctuation
runs, emoji/ZWJ, combining marks, and `is_nfc_quick_check`; the full model test
lives in `crates/tokenizer/tests/parity.rs` and skips cleanly when the GGUF is
absent.

## NFC status

Status: HOST TESTED, composition intentionally skipped and documented.

- The GGUF sets `tokenizer.ggml.normalizer.nfc = true`.
- Pinned llama.cpp's BPE path does **not** apply NFC normalization for
  `qwen35`: in `src/llama-vocab.cpp` the `Qwen35` pre-tokenizer flows through
  `llm_tokenizer_bpe_session::tokenize` without `unicode_cpts_normalize_nfc`
  (the only BPE NFC path is Raon-specific; comment at ~line 719 notes the
  converter flag is currently read for UGM only). SOURCE VERIFIED by reading
  the pinned source, and HOST TESTED with `llama-tokenize`:
  - `"café"` (precomposed) → `[895, 56868]`
  - `"cafe\u{0301}"` (decomposed) → `[895, 1795, 52033]`
- This crate matches llama.cpp exactly for both inputs (HOST TESTED in
  `qwen35_tokenizer_parity`): `"café"` → `[895, 56868]`,
  `"cafe\u{0301}"` → `[895, 1795, 52033]`. Applying NFC composition inside
  `encode` would diverge from the pinned llama.cpp reference, so it is not done.
- To avoid silent mis-tokenization, `tokenizer::is_nfc_quick_check(text) -> bool`
  is provided. It returns `false` ("may need composition") conservatively when
  a Unicode `M` mark follows a non-mark character (e.g. `"cafe\u{0301}"`,
  Greek/Cyrillic decomposed accents; variation selectors after symbols are also
  flagged), and `true` for ASCII and already-composed text (`"café"`). It never
  panics or rewrites the input. Full NFC tables/composition were not added.
- Callers that need canonical NFC (e.g. decomposed user input from a non-ASCII
  source) should normalize before calling `encode`. The TUI/serial input path
  is ASCII today, so this is not hit in current chat/infer flows. Full NFC
  composition remains a known limitation, not a blocking issue for Phase 19.

## Tests

- `cargo fmt --all --check`
- `cargo clippy -p tokenizer --all-targets -- -D warnings`
- `cargo test -q -p tokenizer` (unit tests + SPM/SmolLM2/Qwen3.5 parity;
  Qwen test skips cleanly when `models/qwen3.5-0.8b-q4_0.gguf` is absent)
- `cargo test --release -q -p tokenizer -- --nocapture` (prints timings)
