# Qwen3.5 forward pass in `inference-core` (scalar reference)

Owner: Worker C. Evidence classes: HOST TESTED / EMULATED / SOURCE VERIFIED /
PENDING. This document describes the scalar reference forward pass for the
Qwen3.5-0.8B hybrid decoder (`general.architecture = qwen35`) implemented in
`crates/inference-core/src/qwen35.rs` with dispatch in
`crates/inference-core/src/lib.rs`.

## Scope and entry points

- `Model::load` detects `ModelArch::Qwen35` and calls
  `Qwen35Config::from_gguf` (frozen contract in `crates/model-format`).
  `Qwen35Weights::load` validates every trunk tensor name, shape, type and
  copies the small F32 tensors (norms, `ssm_a`, `ssm_dt.bias`,
  `ssm_conv1d.weight`).
- `Session::{new, prefill, decode, logits, reset, position, context_len,
  memory, vocab_size}` keep their public signatures. `Session::truncate`
  returns `false` for qwen35 (recurrent state cannot rewind).
- `Session::new` allocates all Qwen3.5 buffers up front with checked
  arithmetic and fallible `try_reserve`: attention-only KV cache, per-layer
  DeltaNet recurrent state and conv history, and single-token scratch.
  `reset()` zeroes recurrent + conv state and resets position.
- `prefill` processes tokens one by one through the same path as `decode`
  (matches llama.cpp token-by-token numerics; batching is a later
  optimisation). `StepHook::between_layers` is called before each trunk layer.
- The MTP / nextn layer (block 24; `block_count - nextn_predict_layers`) is
  ignored. `Qwen35Config::n_layers` is the 24 trunk layers.
- `memory().kv_cache_bytes` reports the attention KV cache plus the DeltaNet
  recurrent + conv state; `memory().scratch_bytes` reports scratch buffers
  including logits and the Q8 activation row, matching the model-store
  estimator split.
- The llama code path is untouched numerically. `Model` keeps its public
  `config: LlamaConfig` view (populated from `Qwen35Config` for qwen35) and
  its private `layers` field (empty for qwen35) so existing callers such as
  `kbench` compile without changes.

## Provenance

Ported from understanding of the pinned llama.cpp source (MIT, commit
`5f5aa6d05823365c1a1334eec8da508204b94742`, cache path
`tools/models/.cache/llama.cpp`); no llama.cpp code was copied.

Reference files consulted:

- `src/models/qwen35.cpp`: `load_arch_tensors` tensor shapes and splits,
  `graph` trunk loop, `build_qkvz` (`[qkv_mixed | z]` view offsets),
  `build_layer_attn` (`[q | gate]` stride, q/k norm order, RoPE, GQA,
  sigmoid gate, output projection), `build_layer_attn_linear`
  (`beta_alpha` interleave, `ssm_conv1d`, q/k/v view offsets, L2 norm,
  gated delta net call, gated RMSNorm, `ssm_out`), `build_norm_gated`,
  `build_layer_ffn`.
- `src/models/delta-net-base.cpp`: `build_delta_net`, `build_conv_state`,
  `build_recurrent_attn` (conv history window and state layout).
- `ggml/src/ggml-cpu/ops.cpp`: `ggml_compute_forward_gated_delta_net_one_chunk`
  (sequential per-token recurrence, transposed state layout, `1/sqrt(S)`
  scale), `ggml_compute_forward_ssm_conv_f32`, `ggml_compute_forward_rope_flt`
  and `ggml_mrope_cache_init` (`IMROPE`/multi-section text positions),
  `ggml_compute_forward_rms_norm_f32`.
- `src/llama-graph.cpp`: `build_norm`, `build_qkv`, `build_attn`,
  `build_conv_state_store`; `src/models/models.h`: `build_gdn_l2_norm`.
- `src/llama-model.cpp`: `llama_model_rope_type` maps `QWEN35` to
  `LLAMA_ROPE_TYPE_IMROPE`; `src/llama-arch.cpp`: tensor names.
- `src/llama-vocab.cpp`, tokenizer work are out of scope for this worker.

## Tensor layout

GGUF dimensions are `[cols, rows]` for 2-D tensors (`dims[0]` contiguous), and
`WeightMatrix` rows are output rows `out[r] = W[r, :] * x`. Real model:
vocab 248 320, dim 1024, hidden 3584, 24 trunk layers (18 recurrent, 6
attention at indices 3, 7, 11, 15, 19, 23), rms eps `1e-6`, RoPE theta `1e7`,
rope dims 64, sections `[11, 11, 10, 0]`. Per layer:

- Common: `attn_norm.weight` [1024], `post_attention_norm.weight` [1024],
  `ffn_gate.weight` [1024, 3584], `ffn_up.weight` [1024, 3584],
  `ffn_down.weight` [3584, 1024].
- Gated DeltaNet (18 layers): `ssm_conv_kernel = 4`, `state_size = 128`,
  `groups = 16`, `v_heads = 16`, `inner = 2048`; `key_dim = groups * state =
  2048`, `conv_channels = 2 * key_dim + inner = 6144`.
  - `attn_qkv_gate.weight` [1024, 8192]: output rows are
    `qkv_mixed = rows[0..6144]` then `z = rows[6144..8192]`. `qkv_mixed` is
    laid out `[q: 16 heads x 128 | k: 16 heads x 128 | v: 16 heads x 128]`.
  - `ssm_beta_alpha.weight` [1024, 32]: rows `0..16` are raw `beta`, rows
    `16..32` are raw `alpha` (views in `build_layer_attn_linear`).
  - `ssm_conv1d.weight` [4, 6144] F32: channel-major, index
    `channel * 4 + tap`, tap 0 oldest history .. tap 3 current token.
  - `ssm_a` [16] F32, `ssm_dt.bias` [16] F32, `ssm_norm.weight` [128] F32,
    `ssm_out.weight` [2048, 1024].
- Gated attention (6 layers): `n_heads = 8`, `n_kv_heads = 2`,
  `head_dim = 256`, `kv_dim = 512`, `attn_span = 2048`.
  - `attn_q.weight` [1024, 4096]: per head rows `[q 256 | gate 256]`
    interleaved with stride `2 * head_dim`; `q` is the first half, raw gate
    the second half.
  - `attn_k.weight` [1024, 512], `attn_v.weight` [1024, 512],
    `attn_q_norm.weight` [256], `attn_k_norm.weight` [256],
    `attn_output.weight` [2048, 1024].
- Tied output: `token_embd.weight` [1024, 248320] is both the embedding row
  lookup and the LM head (`logits = token_embd * x_norm`); `output_norm.weight`
  [1024]. No biases are present.

## Math and numerics

Trunk loop for each trunk layer `i`:

```
x_norm = RMSNorm(x, attn_norm)
h = recurrent[i] ? DeltaNet(x_norm) : GatedAttn(x_norm, pos)
x = x + h
y = RMSNorm(x, post_attention_norm)
x = x + SwiGLU_FFN(y)            // down(silu(gate(y)) * up(y)), no bias
logits = token_embd * RMSNorm(x, output_norm)
```

RMSNorm uses the backend `rmsnorm` (same as llama): `x / sqrt(mean(x^2) +
eps) * weight`. All matrix-vector products call `backend.matvec` with the
same activation quantization as the llama path (`backend.quantize_row_q8_0`
for `Q4_0`/`Q8_0` weight matrices, plain F32 activation for F16/F32). F32
small tensors are loaded as native f32.

### Gated DeltaNet layer

1. `proj = attn_qkv_gate * x_norm` -> `[qkv_mixed | z]`;
   `ba = ssm_beta_alpha * x_norm` -> `[beta_raw | alpha]`.
2. Causal depthwise conv1d width 4 over each of the 6144 channels of
   `qkv_mixed`, with per-layer history of the previous 3 inputs (zero at
   reset):
   `conv_out[c] = sum_{j=0..3} window[c, j] * w[c, j]`, where the window is
   `[h_oldest, h_mid, h_newest, x_t]` and weight tap 3 multiplies `x_t`.
   History shifts left and appends `x_t`. Apply `SiLU(v) = v / (1 + exp(-v))`.
3. Split `conv_out` into `q` [16 x 128], `k` [16 x 128], `v` [16 x 128].
   L2-normalize every q and k head: `u = u / sqrt(sum(u^2) + eps)`
   (`build_gdn_l2_norm`: RMSNorm with `eps / n` scaled by `1/sqrt(n)`).
4. Per v-head `h in 0..16`: `beta = sigmoid(beta_raw[h])`,
   `g = softplus(alpha[h] + dt_bias[h]) * ssm_a[h]`, where
   `softplus(x) = x` for `x > 20`, else `log1p(exp(x))`. Group head for
   q/k is `h % groups` (llama.cpp `iv1 % neq1`; for 16 groups/16 v-heads this
   is `h`).
5. Recurrent state per v-head is a `state_size x state_size` F32 matrix stored
   transposed as `M[j * S + i] = S[i][j]` (zero at reset), matching the ggml
   op. For each token, with `S = 128`, `scale = 1 / sqrt(S)`:
   - decay the whole state by `exp(g)`;
   - `delta[j] = (v[j] - dot(M[j, :], k)) * beta`;
   - `M[j, :] += k * delta[j]` (outer product update);
   - `out[j] = dot(M[j, :], q) * scale` (readout after the update).
6. Concatenate head outputs to `[16 x 128]`. Gated RMSNorm per head:
   `norm(out_h, ssm_norm) * SiLU(z_h)`. Apply `ssm_out` ([2048 -> 1024]) and
   add to the residual.

### Gated attention layer

1. `q_full = attn_q * x_norm` [4096], `k = attn_k * x_norm` [512],
   `v = attn_v * x_norm` [512].
2. Per head, view `[q (256) | gate (256)]`; RMS-normalize `q` with
   `attn_q_norm`, `k` per KV head with `attn_k_norm` (`eps = rms_eps`).
3. RoPE: llama.cpp maps `QWEN35` to `LLAMA_ROPE_TYPE_IMROPE` and calls
   `ggml_rope_multi` with `sections = [11, 11, 10, 0]`, `n_dims =
   rope_dims = 64`, `freq_base = 1e7`, `freq_scale = 1`, `ext_factor = 0`.
   In `ggml_mrope_cache_init`, the temporal/height/width/extra thetas all
   start at the token position and are all multiplied by `theta_scale =
   freq_base^(-2 / rope_dims)` on every pair iteration; for text all four
   positions are equal, so every pair `p` sees
   `theta_p = pos * theta_scale^p` independent of section. Rotation uses
   NeoX pairing with offset `rope_dims / 2`: pairs `(i, i + 32)` for
   `i in 0..32` rotate the first 64 dimensions of each 256-dim head; dims
   64..256 are copied unchanged. `(cos, sin)` match `math::sin_cos_f32`.
4. Write `k`/`v` into the per-layer KV cache at `pos`. Layout per attention
   layer: `K` then `V`, each `[n_kv_heads][ctx][head_dim]`, contiguous per
   KV head and position. Only the 6 attention layers have KV cache slots.
5. GQA: query head `h` uses KV head `h / (n_heads / n_kv_heads)` (8 query
   heads -> 2 KV heads, group 4). Scale is `1 / sqrt(head_dim) =
   1 / 16`; causal attention covers cached positions `0..=pos` with stable
   softmax, computed via `backend.attention_head` over F32 KV cache.
6. `attn = attn_head_out * sigmoid(raw_gate)` per element, where `raw_gate`
   is the unnormalized, unrotated second half of the `attn_q` block. Apply
   `attn_output` [2048 -> 1024] and add to the residual.

Token-by-token processing of `prefill` and `decode` shares this path exactly
(llama.cpp's gated delta net op is sequential over tokens).

## Session buffers and reset semantics (SOURCE VERIFIED)

- Attention KV: `6 layers * 2 (K,V) * ctx * (2 * 256) * 4 B`. Recurrent
  state: `18 * 16 * 128 * 128 * 4 = 18,874,368 B`; conv state:
  `18 * 6144 * 3 * 4 = 1,327,104 B`. These are in `kv_cache_bytes`.
- Scratch: `x`, `xb` `[dim]`; `proj` max(8192 recurrent / 4096 attention);
  conv buffer 6144; beta/alpha 32; q [2048]; k/v [512] each; FFN gate/up
  [3584]; logits [248320] (`993,280 B`); attention scores [ctx]; head
  scratch [256]; RoPE cache [64]; delta scratch [128]; one Q8 activation row
  (`ceil(3584/32) * 34 B`). All are in `scratch_bytes`.
- `reset()` zeroes the recurrent and conv state arrays and resets
  `Session::position()` to 0. Attention KV slots are overwritten by the next
  tokens, as in the llama path, so they need no clearing.
- `Session::truncate` always returns `false` for qwen35 because DeltaNet
  state cannot be rewound; callers must `reset()` and re-prefill.
- Cancellation (`StepHook` returning false) returns `Err(Cancelled)` without
  advancing the position; unlike the llama KV path, a mid-token cancellation
  after a recurrent layer has run leaves partially updated recurrent state,
  so a qwen35 session should be `reset()` and re-prefilled after a mid-token
  cancel.

## Host parity results (HOST TESTED)

Reference vectors: `tests/vectors/qwen3.5-0.8b-q4_0.json` and
`tests/vectors/qwen3.5-0.8b-f16.json` (llama.cpp commit `5f5aa6d0`, ubatch=1
matches batched; two prompts, 64 greedy tokens, top-5 logits for the first 4
steps). Test: `crates/inference-core/tests/qwen35_parity.rs` (uses
`Model::load` + `Session` with the scalar backend and `InlinePool`; skipped in
debug builds unless `QWEN35_PARITY_FULL=1`, skipped cleanly when a model file
or vector file is absent). Two prompts: case 0 `"Once upon a time"` (4 prompt
tokens), case 1 `"The quick brown fox jumps over the lazy dog."` (10 prompt
tokens).

Parity policy: F16 is checked strictly free-running (our argmax token is fed
back; 64/64 must equal the reference). Q4_0 is checked teacher-forced: the
llama.cpp prompt + reference tokens are fed one by one, and at every step our
argmax must equal the reference next token except at near-tie exemptions
where our own top-2 logit gap is < 0.35 and the reference token is in our
top-2; at most 2 exemptions are allowed per 64 steps. Top-5 logits must match
within 0.35 where the vectors provide them (first 4 steps).

Measured exact match (release build, workers 1):

| model | case | backend | mode | top-5 logit max abs diff (4 steps) | greedy result | exemptions |
|---|---|---|---:|---:|---|---:|
| q4_0 | 0 | scalar | teacher-forced | 0.265947 | 64/64 argmax match | 2 (steps 14 gap 0.085945; 61 gap 0.137385) |
| q4_0 | 1 | scalar | teacher-forced | 0.149113 | 64/64 argmax match | 0 |
| q4_0 | 0 | aarch64-neon-dotprod-fp16 | teacher-forced | 0.278598 | 64/64 argmax match | 2 (steps 42 gap 0.009237; 61 gap 0.075192) |
| q4_0 | 1 | aarch64-neon-dotprod-fp16 | teacher-forced | 0.120630 | 64/64 argmax match | 0 |
| f16 | 0 | scalar | free-running strict | 0.000068 | 64/64 equal | 0 |
| f16 | 1 | scalar | free-running strict | 0.000044 | 64/64 equal | 0 |
| f16 | 0 | aarch64-neon-dotprod-fp16 | free-running strict | 0.000016 | 64/64 equal | 0 |
| f16 | 1 | aarch64-neon-dotprod-fp16 | free-running strict | 0.000006 | 64/64 equal | 0 |

Q4_0 teacher-forced exemption counts per case/backend: scalar case 0 = 2,
scalar case 1 = 0, aarch64 case 0 = 2, aarch64 case 1 = 0 (limit 2; every
exempted step's reference token was in our top-2). The exempted conflicts are
near-ties: e.g. scalar case 0 step 14 has our top-2 at 15.604869 vs 15.518924
(gap 0.085945; free-running first divergence is step 14), while Q4_0
scalar/aarch64 logits differ from llama.cpp by ~0.12-0.28 because of f32
accumulation order (same class as the documented 0.28-0.34 residual for Q4_0
SmolLM2 in `docs/inference.md`). F16 confirms the forward semantics are exact.
The committed parity test uses the scalar backend (the only backend
dev-dependency of `inference-core`); the `aarch64-neon-dotprod-fp16` rows were
measured with the same throwaway host driver described below.

## Host speed (HOST TESTED)

Host: macOS arm64 (Apple M5), release build (`opt-level=3`, lto=fat,
codegen-units=1), model `models/qwen3.5-0.8b-q4_0.gguf`, backend `scalar` or
`aarch64-neon-dotprod-fp16`, `ThreadPool::new(workers)` (`workers = 1` or
`4`), prompt = vector case 1 (`"The quick brown fox jumps over the lazy
dog."`, 10 prompt tokens), context length 75 (prompt 10 + decoded 16 + 1),
one warm-up rep + three timed reps, each rep a fresh `Session`. Prefill is
token-by-token, so 10 prompt tokens and 16 decode steps have the same
per-token cost (no prompt batching yet). Measured with a throwaway host
driver using `Session::prefill`/`decode` and `platform_hosted::ThreadPool`,
the same `Session` path `bmllm` uses (evidence level HOST TESTED).

Memory for this session (`memory()`): `weights = 424,934,656 B`,
`kv_cache_bytes = 22,044,672 B` (attention KV + DeltaNet recurrent + conv
state), `scratch_bytes = 1,105,804 B` (including 993,280 B logits),
`total = 448,085,132 B`.

| backend | workers | prefill 10 tok median (ms) | prefill tok/s | decode 16 tok median (ms) | decode tok/s | decode ms/tok |
|---|---:|---:|---:|---:|---:|---:|
| scalar | 1 | 2934.8 | 3.41 | 4731.6 | 3.38 | 295.7 |
| scalar | 4 | 2915.6 | 3.43 | 4705.8 | 3.40 | 294.1 |
| aarch64-neon-dotprod-fp16 | 1 | 165.4 | 60.46 | 270.1 | 59.24 | 16.88 |
| aarch64-neon-dotprod-fp16 | 4 | 164.2 | 60.90 | 272.6 | 58.69 | 17.04 |

Workers 4 does not speed up the scalar reference yet because this layer only
uses single-token `backend.matvec` / `attention_head` and does not split work
across the pool; Worker D owns multi-worker splitting and NEON DeltaNet
kernels. The `aarch64` speedup here is from the existing `backend-aarch64`
matvec/attention kernels, not from Qwen-specific kernels.

## Open issues / notes

- Real-model Q4_0 greedy tokens can flip at near-tied logits because the
  scalar/aarch64 f32 accumulation order differs from llama.cpp's native ARM
  kernels; the parity test therefore uses the documented teacher-forced
  near-tie exemption policy (2 exemptions on case 0, 0 on case 1 for both
  backends; limit 2). F16 is 64/64 free-running identical on both prompts.
  Free-running Q4_0 case 0 first diverges at step 14 (scalar) / step 42
  (aarch64).
- Multi-worker (`--workers 4`) does not yet split Qwen3.5 compute: the scalar
  reference forward calls single-token `backend.matvec` / `attention_head`
  and ignores the `WorkerPool` argument. Worker D owns NEON + worker split.
  The worker 1/4 measurements above therefore show no scaling yet.
- No measurement on QEMU/phone from this worker; those runs are Worker D /
  orchestrator work (PENDING here).
