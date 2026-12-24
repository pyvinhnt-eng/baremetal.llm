# Phase 24: Loyal 6GB native support — frozen contract

Owned by the integrator. Workers must not change it; report a problem instead.
Evidence label for this file: SOURCE VERIFIED (reference source and the real GGUF header).

## Pins

| Item | Value |
|---|---|
| Model | `LoyalAI/loyal-6gb`, revision `5a1e0aadca6e25468146e0ef18e1f191102de693` |
| `loyal-6gb.gguf` | 6163839520 bytes, SHA-256 `fd6c4ab8bad7bd626b70c14fe139818b2501c54ced96130672afc01aed8ec079` |
| llama.cpp base | `1f1e6cb26a478c772d8d1c1d456f62ecd1a3be6c` |
| Official patch | SHA-256 `ca5c760cb0879a83279f9d0675892b1b8b9e0f7b62a736bb960a87f8784c39b6` |
| baremetal.llm start | `a94a913e8938795ed388444870b9497f48640cae` |

llama.cpp is only a test oracle. No llama.cpp code is copied; formats and
semantics are reimplemented in Rust and checked against generated vectors.

## What the file contains

GGUF v3, arch `qwen35`, 851 tensors: 400 TQ1_0, 1 Q3_K (`output.weight`), 1 Q2_K
(`token_embd.weight`), 96 F16 (`ssm_alpha`/`ssm_beta`), 353 F32.
dim 5120, hidden 17408, 64 trunk layers (every 4th is attention), 24 heads /
4 KV heads x 256, DeltaNet 16 key groups, 48 value heads x 128, vocab 248320.
`block_count` is 65 and `nextn_predict_layers` is 1, but no `blk.64.*` tensor exists.

Differences from the Qwen3.5 files the engine already loads:

* `attn_qkv.weight` [5120,10240] and `attn_gate.weight` [5120,6144] instead of
  one `attn_qkv_gate.weight` (rows are `[qkv | gate]`).
* `ssm_beta.weight` and `ssm_alpha.weight` [5120,48] instead of one
  `ssm_beta_alpha.weight` (rows are `[beta | alpha]`).

## 1. Weight formats (all pair with the existing Q8_K activation)

| Type | id | elements | bytes | layout |
|---|---|---|---|---|
| Q2_K | 10 | 256 | 84 | `u8 scales[16]` (low nibble scale, high nibble min), `u8 qs[64]`, `f16 d`, `f16 dmin` |
| Q3_K | 11 | 256 | 110 | `u8 hmask[32]`, `u8 qs[64]`, `u8 scales[12]`, `f16 d` |
| TQ1_0 | 34 | 256 | 54 | `u8 qs[48]`, `u8 qh[4]`, `f16 d` |

TQ1_0: trit `n` of byte `b` is `(((b * 3^n) mod 256) * 3 >> 8) - 1`. Element order:
`r < 160`: byte `r % 32`, trit `r / 32`; `r < 240`: byte `32 + (r-160) % 16`,
trit `(r-160) / 16`; else `qh[(r-240) % 4]`, trit `(r-240) / 4`.

Dot of a TQ1_0 row and a Q8_K row, blocks in order, no FMA:
`acc += (sum_i32 as f32) * (f16_to_f32(d) * y.d)`. The integer sum is exact.
Q2_K and Q3_K follow the generic (non-SIMD) reference in the same way.
Q8_K stays activation-only: it is never accepted as a stored weight type.

## 2. Rotation (`prism.hadamard.*`)

For a listed weight, the matmul input `x` is replaced by:

* `identity`: `H(P(x))`; `explicit`: `H(D * P(x))`; `explicit-post`: `D * H(P(x))`

`H` works on consecutive `block_size` elements: multiply each by
`1.0f32 / sqrt(block_size as f32)` first, then butterflies `(u+v, u-v)` for
`len = 1, 2, 4, ..`. Every step is one f32 add or subtract, so scalar and SIMD
must be bit-identical. `D` is the +1/-1 table for the input width.

`P` applies only when `gdn_v_grouped` is true and only to `ssm_out`: input
`[hd, nk, rep]` (tiled) becomes `[hd, rep, nk]` (grouped), i.e.
`out[(k*rep + r)*hd + i] = in[(r*nk + k)*hd + i]`, with `rep = v_heads/groups`,
`nk = groups`, `hd = inner/v_heads`.

Accept version 1 only. Reject, with a named error: version 2, `tied_output`,
`inverse_weight_names`, any unknown `prism.hadamard.*` key, unknown transform, axis or
sign mode, zero or non-power-of-two block, empty or duplicate names, a name
outside the allowed kinds below, a missing tensor, input width not divisible by
the block, explicit modes with no widths, duplicate or invalid widths, signs
other than +1/-1, sign length mismatch, no table for a needed width, and bad
grouped-head geometry. `prism.hadamard.*` on an architecture other than
`qwen35` is rejected.

Allowed kinds: `attn_q attn_k attn_v attn_qkv attn_qkv_gate attn_gate attn_output ffn_gate
ffn_up ffn_down ssm_out` (as `blk.N.<kind>.weight`) and `output.weight`.

Rotation metadata must never be ignored: until the engine applies it, a model
that carries it is refused at load.

## 3. Where the engine applies it

At activation quantization. Each quantize step writes
`quantize_q8_k(rotate(x))`; the f32 input itself is left unrotated for F16/F32 consumers.
At load, every quantized weight fed by one quantize step must have
the same rotation (or none); a mix, or a rotated F16/F32 weight, is refused.
Accelerators only ever see already-rotated activations.

## 4. Layout and MTP

Merged and split tensor names are both accepted, per layer; both or neither
present is an error. If `nextn_predict_layers > 0` and no tensor of any nextn
block exists, the model loads without MTP; a partly present block stays an
error. MTP is off for Loyal.

## Rules for all code

`no_std` where the crate is; fallible allocation; checked sizes; no new
dependencies; no panics on file contents; existing tests, gates and numeric
results stay unchanged; `cargo fmt` and `clippy -D warnings` clean.
