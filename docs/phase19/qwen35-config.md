# Qwen3.5 config, model-store support and reference vectors

Owner: worker A (P19-A). Evidence: **HOST TESTED** unless noted.

## `Qwen35Config::from_gguf`

`crates/model-format/src/lib.rs` extracts and validates a `general.architecture =
"qwen35"` GGUF header. The frozen `Qwen35Config` / `Qwen35Ssm` structs are
unchanged; `Qwen35Config::from_gguf` and `ModelArch::detect` implement the
contract. A non-additive public helper, `qwen35_config_from_header(metadata,
tensors)` + `TensorHeader`, runs the same parser on a header-only view so
`model-store`'s streaming inspector can validate qwen35 without mapping tensor
data.

### Metadata keys read

All keys are required unless noted. Types are the GGUF types seen in
`models/qwen3.5-0.8b-q4_0.gguf`; integer keys accept any GGUF unsigned
integer type via `meta_usize`, floats accept F32/F64.

| Key | Real value | Meaning |
|---|---|---|
| `general.architecture` | `qwen35` | architecture discriminator |
| `qwen35.block_count` | 25 | all decoder blocks (trunk + MTP) |
| `qwen35.nextn_predict_layers` | 1 | trailing MTP/nextn blocks (excluded from trunk) |
| `qwen35.embedding_length` | 1024 | `dim` |
| `qwen35.feed_forward_length` | 3584 | `hidden_dim` |
| `qwen35.attention.head_count` | 8 | full-attention heads |
| `qwen35.attention.head_count_kv` | 2 | full-attention KV heads |
| `qwen35.attention.key_length` | 256 | `head_dim` |
| `qwen35.attention.value_length` | 256 | must equal `key_length` |
| `qwen35.rope.dimension_count` | 64 | `rope_dims` (partial multi-section RoPE) |
| `qwen35.rope.dimension_sections` | `[11, 11, 10, 0]` | INT32 array of exactly 4, non-negative |
| `qwen35.rope.freq_base` | 1e7 | `rope_theta` |
| `qwen35.attention.layer_norm_rms_epsilon` | 1e-6 | `rms_eps` |
| `qwen35.context_length` | 262144 | `max_seq_len` |
| `qwen35.ssm.conv_kernel` | 4 | causal depthwise conv width |
| `qwen35.ssm.state_size` | 128 | per-head key/value dim |
| `qwen35.ssm.group_count` | 16 | k/q heads (`groups`) |
| `qwen35.ssm.time_step_rank` | 16 | v heads (`v_heads`) |
| `qwen35.ssm.inner_size` | 2048 | `v_heads * state_size` |
| `qwen35.attention.recurrent_layers` | 25 bools (18 true in trunk, layer 24 false) | optional bool array; when absent use fallback |
| `qwen35.full_attention_interval` | 4 | optional, default 4, only used by the fallback |
| `tokenizer.ggml.tokens` | 248320 strings | vocabulary length only |

`n_layers = block_count - nextn_predict_layers` (25 - 1 = 24) is the trunk
count stored in `Qwen35Config::n_layers`; `n_layers_all` keeps 25. Trunk layer
indices are `0..n_layers`; the MTP block (`blk.24.*`) is not validated or run.

`recurrent_layers`: if present it must be a BOOL array whose length equals
`block_count`; entries `0..n_layers` populate `recurrent`, MTP entries are
ignored (`recurrent[i] = false` for `i >= n_layers`). If absent, the llama.cpp
rule is used for `i < n_layers`:

```
recurrent[i] = (i + 1) % full_attention_interval != 0
```

For the real file this yields layers 3, 7, 11, 15, 19, 23 as full attention
(6 layers) and 18 DeltaNet layers.

### Validation (checked arithmetic, no panics)

* All dimension arithmetic is checked (`checked_mul` / `checked_add`);
  overflow yields `InvalidConfig` (e.g. `ssm.inner_size`).
* Zero dimensions rejected for embed/ffn/heads/key_length/vocab/SSM fields.
* `nextn_predict_layers <= block_count`, `n_layers > 0`, `n_layers <=
  QWEN35_MAX_LAYERS` (128), `context_length > 0`.
* `value_length == key_length`; `head_dim` even; `n_heads % n_kv_heads == 0`.
* `rope_dims > 0`, even, and `<= head_dim`; `rope_theta > 0` finite;
  `rms_eps > 0` finite.
* `ssm.v_heads % ssm.groups == 0`; `ssm.inner == ssm.v_heads * ssm.state_size`;
  `conv_kernel > 0`.
* At least one full-attention trunk layer (`attention_layers() > 0`).
* `rope.dimension_sections`: INT32 array, len 4, each non-negative and fitting
  `u32`; `rope.freq_base` / epsilon must be finite.
* `recurrent_layers` wrong type/length rejected; `full_attention_interval`
  must be non-zero.
* `tied_embeddings = output.weight is absent` (true for the real model).

### Required trunk tensor shapes

GGUF dims are `[cols, rows]` for matrices (`dims[0]` contiguous, = input
width) and `[n]` for vectors. Every trunk layer `i in 0..n_layers` must have
the common tensors plus its layer-type tensors, with exact rank and dims.
Missing tensor -> `MissingTensor`; wrong rank/dims -> `BadTensorShape`.

| Tensor (`blk.{i}.` prefix) | Shape |
|---|---|
| `attn_norm.weight`, `post_attention_norm.weight` | `[dim]` |
| `ffn_gate.weight`, `ffn_up.weight` | `[dim, hidden]` |
| `ffn_down.weight` | `[hidden, dim]` |
| **DeltaNet** (`recurrent[i] == true`) | |
| `attn_qkv_gate.weight` | `[dim, 2*groups*state + 2*inner]` (1024 -> 8192) |
| `ssm_conv1d.weight` | `[conv_kernel, 2*groups*state + inner]` (4 x 6144) |
| `ssm_a` (no suffix) | `[v_heads]` (16) |
| `ssm_dt.bias` | `[v_heads]` (16) |
| `ssm_beta_alpha.weight` | `[dim, 2*v_heads]` (1024 -> 32) |
| `ssm_norm.weight` | `[state]` (128) |
| `ssm_out.weight` | `[inner, dim]` (2048 -> 1024) |
| **Full attention** (`recurrent[i] == false`) | |
| `attn_q.weight` | `[dim, 2*n_heads*head_dim]` (1024 -> 4096) |
| `attn_k.weight`, `attn_v.weight` | `[dim, n_kv_heads*head_dim]` (1024 -> 512) |
| `attn_q_norm.weight`, `attn_k_norm.weight` | `[head_dim]` (256) |
| `attn_output.weight` | `[n_heads*head_dim, dim]` (2048 -> 1024) |

Global tensors are shape-checked when present: `token_embd.weight` `[dim,
vocab]`, `output_norm.weight` `[dim]`, `output.weight` `[dim, vocab]` (its
absence sets `tied_embeddings`). The exact tensor type is not checked in
`from_gguf`; `model-store` still requires every type to be runnable by this
engine.

Tests in `crates/model-format/src/lib.rs`: valid tiny fixture + header-view
equality, every required key missing -> `MissingKey`, rope sections malformed,
recurrent-array length/type, fallback vs explicit flags/default interval,
metadata validation (inner/group/head parity/rope dims/MAX_LAYERS/overflow/
theta/eps/zero dims), tensor shape and missing-tensor cases, MTP tensors
ignored, and the real `models/qwen3.5-0.8b-q4_0.gguf` file (skipped when
absent).

## `model-store` inspect and memory estimator

`crates/model-store/src/inspect.rs` streams KV metadata and tensor names/dims
(header only, `max_end <= data_offset`, bounded reads). For `arch == "qwen35"`
it captures the `qwen35.*` keys, tokenizer token count and tensor shapes and
runs `qwen35_config_from_header` (the exact `from_gguf` parser). `supported`
is `true` only when all tensor types are runnable **and** `from_gguf`
succeeds; otherwise `supported=false` with reason `"invalid qwen35 config"` or
`"tensor type not supported by this engine"`. `ModelInfo` gains:
`deltanet_layers`, `attention_layers`, `ssm_conv_kernel`, `ssm_state_size`,
`ssm_groups`, `ssm_v_heads`, `ssm_inner` (all `None` for llama). For qwen35,
`layers` is the trunk count (24), `head_dim` is `attention.key_length` (256),
and geometry comes from the validated `Qwen35Config`.

### Memory estimator formula (Qwen3.5-0.8B, `ctx` = context length)

All terms use checked u64 arithmetic. The llama path is byte-for-byte
unchanged.

`kv_cache` (session sequence state; worker C's `MemoryUsage::kv_cache_bytes`):

```
attention KV   = 2 * attention_layers * n_kv_heads * head_dim * ctx * 4
recurrent      = deltanet_layers * v_heads * state_size * state_size * 4
conv state     = deltanet_layers * (conv_kernel - 1) * conv_channels * 4
conv_channels  = 2 * groups * state_size + inner
```

This is f32 KV for the 6 attention layers only, plus f32 DeltaNet recurrent
state and conv state for the 18 recurrent layers. At `ctx=2048`:
attention KV = 50,331,648 B; recurrent = 18,874,368 B; conv (18 * 3 * 6144 *
4) = 1,327,104 B; total `kv_cache = 70,533,120 B`. Like llama's estimator,
`kv_cache` grows linearly with `ctx` only through the attention KV term.

`runtime_buffers` (per-token scratch; `Session::memory().scratch_bytes`):

```
qkv_rows     = 2 * groups * state_size + 2 * inner          (8192)
conv_channels= 2 * groups * state_size + inner              (6144)
q_rows       = 2 * n_heads * head_dim                       (4096)
kv_dim       = n_kv_heads * head_dim                        (512)
scores_len   = (ctx + head_dim) * ATTN_MAX_SLOTS            (ATTN_MAX_SLOTS = 8)
max_dim      = max(dim, hidden)
q8_row       = ceil(max_dim / 32) * Q8_0_BLOCK_BYTES        (one token)
staging_rows = max(vocab, max_dim)
f32_lens = [dim, dim,                    // x, xb
            qkv_rows,                    // attn_qkv_gate output (q/k/v + gate)
            conv_channels,               // causal conv1d output
            inner,                       // ssm_out projection
            q_rows,                      // attention Q + gate
            kv_dim, kv_dim,              // attention K, V
            hidden, hidden,              // FFN gate, up
            dim,                         // FFN down / residual scratch
            vocab,                       // logits (248320)
            scores_len,                  // attention scores
            head_dim, head_dim]          // RoPE table / head_out
runtime_buffers = 4 * sum(f32_lens) + q8_row + 4 * staging_rows
```

At `ctx=2048`, Qwen3.5-0.8B: `runtime_buffers = 2,193,120 B`.

`weights` (resident heap): `file_size + align_slack + norm_copies +
layer_descriptors`, with `align_slack = shard_count * (ALIGN - 1)`,
`layer_descriptors = n_layers * 512`, and `norm_copies` = f32 copies of
`output_norm` (`dim`), per attention layer `2*dim + 2*head_dim`, per DeltaNet
layer `2*dim + state_size + 2*v_heads`:

```
norm_elems = dim
           + attention_layers * (2*dim + 2*head_dim)
           + deltanet_layers  * (2*dim + state_size + 2*v_heads)
norm_copies = norm_elems * 4
```

`tokenizer` uses the existing table formula: `2 * token_bytes + tokens * 88 +
merge_bytes + merges * 64 + 4096`; for Qwen3.5 that is 248,320 tokens and
247,587 merges (plus token/merge UTF-8 payloads). `temporary`,
`platform_reserve`, `storage` and `total` keep their existing definitions and
ledger (`total = weights + kv_cache + runtime_buffers + tokenizer + temporary +
platform_reserve`; `storage = file_size`).

`crates/model-store/src/estimate.rs` tests assert the formulas for synthetic
SmolLM2 (unchanged) and Qwen3.5-0.8B geometry (`kv_cache = 70,533,120`,
`runtime_buffers = 2,193,120`), and reject missing/inconsistent qwen geometry.
`crates/model-store/tests/qwen35.rs` checks synthetic valid/malformed headers
and the real 0.8B file (`arch=qwen35`, `supported=true`, 24 trunk layers =
18 DeltaNet + 6 attention, `head_dim=256`, vocab 248320, merges 247587).

## Reference vectors

Produced with the pinned llama.cpp build (`LLAMA_CPP_COMMIT =
5f5aa6d05823365c1a1334eec8da508204b94742`, built by `tools/models/fetch.sh`)
via `tools/models/ref_dump.cpp` (extended with `--ubatch N`, which sets
`ctx_params.n_ubatch`). Commands:

```sh
# rebuild/dump both models + tokenizer corpus:
tools/models/qwen-ref.sh

# equivalent single run (batched prompt, top-5 logits for first 4 steps):
tools/models/.cache/ref_dump --model models/qwen3.5-0.8b-q4_0.gguf \
  --prompt "Once upon a time" -n 64 --workers 1 \
  --logits-steps 4 --top-logits 5
# token-by-token prompt processing:
tools/models/.cache/ref_dump ... --ubatch 1
```

Artifacts (commit `548f290`):

* `tests/vectors/qwen3.5-0.8b-q4_0.json` — Q4_0, prompts `"Once upon a time"`
  and `"The quick brown fox jumps over the lazy dog."`.
* `tests/vectors/qwen3.5-0.8b-f16.json` — same prompts on
  `tools/models/.cache/models/qwen3.5-0.8b-f16.gguf`.
* `tests/vectors/qwen35_tokenizer_parity.json` — 208 strings (ASCII prose,
  code, numbers, punctuation runs, whitespace/newline runs, contractions, CJK,
  accented Latin, emoji), tokenized by `llama-tokenize -m
  models/qwen3.5-0.8b-q4_0.gguf --stdin --ids --no-escape --no-bos` (no BOS;
  the model's `add_bos_token` is false).

Vector schema (same per-case fields as `smollm2-135m-q4_0.json`, wrapped in a
`cases` list because there are two prompts):

```json
{
  "model": "qwen3.5-0.8b",
  "weights": "q4_0",
  "llama_cpp_commit": "5f5aa6d...",
  "cases": [{
    "prompt": "...", "n": 64,
    "prompt_tokens": [...],
    "generated": [...],            // 64 greedy tokens, EOG not stopped
    "top_logits": [[[id, logit], ...], ...], // first 4 steps, top 5
    "ubatch1": {
      "prompt_tokens": [...], "generated": [...], "top_logits": [...],
      "tokens_differ": false, "prompt_tokens_differ": false,
      "top_logits_max_abs_diff": 0.0
    }
  }]
}
```

`ref_dump` captures `top_logits` before each of the first 4 generated tokens
(5 entries each) and runs to exactly 64 generated tokens without stopping on
EOG. Primary case fields are the batched-prompt run; the `ubatch1` object is
the `n_ubatch=1` run. **HOST TESTED result:** for both Q4_0 and F16, both
prompts, the `ubatch=1` (token-by-token prompt) run produced identical prompt
tokens, identical 64 greedy tokens, and identical top-5 logits
(`tokens_differ=false`, `top_logits_max_abs_diff=0.0`).

The llama path is untouched (only `model-store`/`model-format`/`tools/models`
and `tests/vectors/qwen*` changed); llama parity vectors and the sampled-hash
tool remain as committed on `phase19`.
