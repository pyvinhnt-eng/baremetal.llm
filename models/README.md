# Models (not committed)

Weights are never committed to this repository (`.gitignore` ignores
`models/*` except this file and `tools/models/.cache/`). Fetch, verify and
convert locally with:

```sh
tools/models/fetch.sh              # TinyStories + TinyLlama + SmolLM2 Q8_0/Q4_0 + Qwen3.5-0.8B Q4_0/Q4_K_M
tools/models/fetch.sh --with-f16   # also publish large F16 GGUFs
tools/models/fetch.sh --with-lfm3  # also fetch LFM3-Omni-2B Q4_0 (1.0 GB)
tools/models/fetch.sh --force      # re-download/re-convert/re-quantize
```

All artifacts download into `tools/models/.cache/` and published GGUFs go to
`models/`. The script verifies every source file's SHA-256, pins all HF
revisions, clones/builds llama.cpp at the pinned commit, creates a
git-ignored Python venv for `convert_hf_to_gguf.py`, and quantizes with
`--pure` for the big Q8_0/Q4_0 models (Qwen3.5 Q4_K_M uses llama-quantize's
mixed Q4_K/Q6_K preset instead).

## Pinned sources

### TinyStories (small tests / benchmark-matrix stand-in)

HF repo `ggml-org/tiny-llamas`, revision
`99dd1a73db5a37100bd4ae633f4cfce6560e1567` (converted from
`karpathy/tinyllamas`, MIT):

| File | SHA-256 |
|---|---|
| stories15M.gguf | `61b50d457809a5194818fd22e6724b456cd7bb9a6264c52c8110684c53f3704a` |
| stories260K.gguf | `047bf46455a544931cff6fef14d7910154c56afbc23ab1c5e56a72e69912c04b` |

Both are F32 GGUF v3; the F32 files are copied byte-for-byte. F16/Q8_0/Q4_0
are produced with `llama-quantize` (not `--pure`, preserving the original
files/hashes used before Phase 8).

### TinyLlama-1.1B-Chat-v1.0

HF repo `TinyLlama/TinyLlama-1.1B-Chat-v1.0`, revision
`fe8a4ea1ffedaf415f4da2f062534de366a451e6`, licence **Apache-2.0**.
Downloaded files (all SHA-256 pinned in `fetch.sh`):

| File | SHA-256 |
|---|---|
| config.json | `486bedda3a6988332e60d9638a09ca4b260d34ebcf1b19e22cf3b140b63d8fe9` |
| tokenizer.model | `9e556afd44213b6bd1be2b850ebbbd98f5481437a8021afaf58ee7fb1818d347` |
| tokenizer_config.json | `7b41ba7d0eb91e77914ca3dafde559ea3e19878769b7e68409e89bed5222e77a` |
| special_tokens_map.json | `82d96d7a9e6ced037f12394b7ea6a5b02e6ca87e0d11edaa8d60d9be857ce7db` |
| model.safetensors | `6e6001da2106d4757498752a021df6c2bdc332c650aae4bae6b0c004dcf14933` |

llama architecture, SentencePiece SPM tokenizer, context 2048, 22 layers,
GQA 32/4, f16 conversion ~2.20 GB. Only Q8_0/Q4_0 are published by default.

### SmolLM2-135M

HF repo `HuggingFaceTB/SmolLM2-135M`, revision
`93efa2f097d58c2a74874c7e644dbc9b0cee75a2`, licence **Apache-2.0**.
Downloaded files (all SHA-256 pinned in `fetch.sh`):

| File | SHA-256 |
|---|---|
| config.json | `1d556eab73b69c7f11f64c557a2f9c6f440bd4c6b89bb2584a6b498c92603843` |
| tokenizer.json | `9ca9acddb6525a194ec8ac7a87f24fbba7232a9a15ffa1af0c1224fcd888e47c` |
| tokenizer_config.json | `4bb9af56a342753d39374f4016a16574cab299fe088e896f425ce3c433f61424` |
| merges.txt | `0b54e8aa4e53d5383e2e4bc635a56b43f9647f7b13832d5d9ecd8f82dac4f510` |
| vocab.json | `82b84012e3add4d01d12ba14442026e49b8cbbaead1f79ecf3d919784f82dc79` |
| special_tokens_map.json | `e786b595b9a23148bf1630df78d9037a048ea671e48bfd3549a1e3c233742bb3` |
| model.safetensors | `80521b40281d6ce74e35c9282c22539e75aa0ac8578892b2a59955ef78d55da1` |

llama architecture, GPT-2 byte-level BPE (`tokenizer.ggml.pre = "smollm"`),
tied embeddings (no `output.weight`), rope theta 100000, context 8192,
30 layers, GQA 9/3. Q8_0/Q4_0 published by default.

### Qwen3.5-0.8B (Phase 19/20 qwen35 parity and real-model tests)

HF repo `Qwen/Qwen3.5-0.8B`, revision
`2fc06364715b967f1860aea9cf38778875588b17` (Apache-2.0), safetensors
`model.safetensors-00001-of-00001.safetensors` SHA-256
`04b1c301231dd422b8860db31311ab2721511346a32cb1e079c4c4e5f1fe4696` (matches the
Hugging Face LFS hash for that revision). Converted to F16 by the pinned
`convert_hf_to_gguf.py` (cached as `tools/models/.cache/models/qwen3.5-0.8b-f16.gguf`,
SHA-256 `84701c6895c9227290461ac0efc7bc16f355f5b79e50494fdce25ae6808ad7cd`) and
quantized with `llama-quantize --pure ... Q4_0` to `models/qwen3.5-0.8b-q4_0.gguf`
(SHA-256 `c538dee0f2f34c2beaa765001d9a385ab20d47f9ac0841c6740312c72270e1e3`).
The F16 is also the input for the Phase 21 K-quant parity model:
`llama-quantize tools/models/.cache/models/qwen3.5-0.8b-f16.gguf
models/qwen3.5-0.8b-q4_k_m.gguf Q4_K_M 1` produces
`models/qwen3.5-0.8b-q4_k_m.gguf` (132 Q4_K / 27 Q6_K / 140 F32 tensors,
exact size 547,308,096 bytes, SHA-256
`b9742114969df6104646cb09d86bc6bdef9eaa8f069733b7ca0637a9ad36b23c`; made on
Linux, 0.04 % of the bytes differ and it is
`5eb03171c2d6aec8271ef778b9620ca28804c8bd2d6a5cb460b118533c8a12d2`).
These hashes and the Q4_K_M byte size are hard-checked by `fetch.sh`;
the first three are the files the committed `tests/vectors/qwen3.5-0.8b-*.json` were
generated from, and mismatches stop the run instead of updating the pins.
If `fetch.sh` had to convert the F16 itself, it removes that intermediate
after verifying Q4_0/Q4_K_M. Added in Phase 20 (audit P20-A-08) so CI can
run `tools/verify.sh --strict`; Q4_K_M added in Phase 21 Q2b.

## Conversion toolchain (pinned)

* Repository: https://github.com/ggml-org/llama.cpp
* Commit: `5f5aa6d05823365c1a1334eec8da508204b94742` (MIT)
* Tools: `convert_hf_to_gguf.py` + `llama-quantize` + `llama-tokenize`.
* Python environment: created in `tools/models/.cache/venv` from
  `requirements/requirements-convert_hf_to_gguf.txt` (uses `uv` when
  available, otherwise `python3 -m venv`; `CONVERT_PYTHON` can select the
  interpreter, default 3.12).
* Commands used by `fetch.sh`:

```sh
python convert_hf_to_gguf.py <official-safetensors-dir> \
  --outfile tools/models/.cache/models/<name>-f16.gguf --outtype f16
llama-quantize --pure <name>-f16.gguf models/<name>-q8_0.gguf Q8_0
llama-quantize --pure <name>-f16.gguf models/<name>-q4_0.gguf Q4_0
```

## Published hashes observed on 2026-12-15

| File | SHA-256 |
|---|---|
| `stories15M-f32.gguf` | `61b50d457809a5194818fd22e6724b456cd7bb9a6264c52c8110684c53f3704a` |
| `stories15M-f16.gguf` | `c2daf1f011669bc9f3d4921e3580336c8d376ad0741c63e7354203de511d7378` |
| `stories15M-q8_0.gguf` | `60e7f3915c882b2cb0f61ad45b54ee6feeb384c6cd27b6487111f26160e4fc57` |
| `stories15M-q4_0.gguf` | `a4209a9ccf610ba3ab1b4978fe5338545af280f49659e86c42ff18921ae89bc2` |
| `stories260K-f16.gguf` | `57a81ed1c8b032ba29319eae80c3e568dbb5a16ce665a09da1a0efe2e4eb69e3` |
| `stories260K-q8_0.gguf` | `ab85159be0538ee0885e6927480d270db9764f0c329bb0b61713fe3e46a5b0d4` |
| `stories260K-q4_0.gguf` | `58bfd5e359c080e8c121dd667d226f9bfc136ed83cfc240f3a05e3b1d5b9c731` |
| `tinyllama-1.1b-f16.gguf` | `fac94d6da80d1a4b6ee27cf0da7321e8bb7c16c971acf89aa8257d8623cc804b` |
| `tinyllama-1.1b-q8_0.gguf` | `08c06d5988fb11667b6af194c1505dac0df41897128af8732680fc2b9e791772` |
| `tinyllama-1.1b-q4_0.gguf` | `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01` |
| `smollm2-135m-f16.gguf` | `a2f9954969d01d6583c8774d4762f49ff5a643f8d857c1704c5f4c264f10e2ab` |
| `smollm2-135m-q8_0.gguf` | `8833bee0ec29a661ef38e1969d75d38dc6a7d86ca80c76a90c75297545efa5ec` |
| `smollm2-135m-q4_0.gguf` | `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1` |
| `smollm2-135m-instruct-q8_0.gguf` | `38ebe7132eb78c3160c007f7560a0bcbecbfe5d099d8a27e3f15db46326a86cc` |
| `smollm2-135m-instruct-q4_0.gguf` | `5ab8ee8147fac257c03e273399c0b7f095cb69f4157200afdfba22605268920e` |
| `qwen3.5-0.8b-q4_k_m.gguf` (2026-12-19) | `b9742114969df6104646cb09d86bc6bdef9eaa8f069733b7ca0637a9ad36b23c` |

Note: `stories260K` has `hidden_dim = 172`, so `llama-quantize` falls back to
F16 for its `ffn_down` weights; the engine handles per-tensor types
independently. The big-model Q8_0/Q4_0 files are pure (all non-norm matrices
use the requested type). Converted files are deterministic with the pinned
toolchain but are not byte-identical across llama.cpp commits.

## Licences / provenance

* **TinyStories** weights: trained by Ronen Eldan, Yin Tat Lee and Yuanzhi Li
  (Microsoft Research); `karpathy/tinyllamas` (llama2.c) is **MIT**;
  `ggml-org/tiny-llamas` at the pinned revision contains only GGUF
  conversions and no separate LICENSE file (upstream MIT).
* **TinyLlama-1.1B-Chat-v1.0**: **Apache-2.0** (HF model metadata and repo).
* **SmolLM2-135M**: **Apache-2.0** (HF model metadata and repo).
* **SmolLM2-135M-Instruct** (HF `HuggingFaceTB/SmolLM2-135M-Instruct`,
  revision `12fd25f77366fa6b3b4b768ec3050bf629380bac`, files SHA-256 pinned
  in `fetch.sh`; used by `bmllm.mode=chat`): **Apache-2.0**.
* **llama.cpp** (build-time quantization/conversion and parity oracle, not
  vendored or committed) is **MIT**.
* No GPL code is included. Converted/downloaded weights are not redistributed
  in git.
