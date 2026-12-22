# Phase 20 G1: multi-token prediction (MTP) / speculative decoding for Qwen3.5

Workstream M, step 1. **Design only: no production code, no integration.**
Owned deliverables for this workstream are this file and, after design review,
a new `crates/inference-core/src/mtp.rs`. Any change needed in
`crates/inference-core/src/{qwen35,lib,conversation}.rs`, `model-format`,
`repack.rs`, or a frontend is listed as a requested seam in section 7 and is
not made here.

Status: DESIGN, awaiting orchestrator review. Evidence classes used below:
SOURCE VERIFIED (pinned llama.cpp checkout and GGUF header scan), HOST TESTED
(only the existing recurrent-checkpoint measurement cited from
`docs/phase20/recurrent-checkpoints.md`), PENDING (all MTP measurements).

## 1. Tensor inventory of the shipped 0.8B model

Read from `models/qwen3.5-0.8b-q4_0.gguf` with a standalone GGUF v3 header/size
scan (Python, header only; the same tensor table as `model_format::Gguf`).
Commands run:

```sh
python3 /private/var/folders/3g/nmsd2f393bd80hh8lthpfbkm0000gn/T/opencode/gguf_scan.py \
  models/qwen3.5-0.8b-q4_0.gguf
python3 /private/var/folders/3g/nmsd2f393bd80hh8lthpfbkm0000gn/T/opencode/gguf_sizes.py \
  models/qwen3.5-0.8b-q4_0.gguf meta
python3 /private/var/folders/3g/nmsd2f393bd80hh8lthpfbkm0000gn/T/opencode/gguf_sizes.py \
  models/qwen3.5-0.8b-q4_0.gguf sizes
```

(Output recorded in this section; the scan scripts are temporary and not part
of the tree.)

### 1.1 Metadata that matters for MTP

| Key | Value |
|---|---|
| `general.architecture` | `qwen35` |
| `qwen35.block_count` | `25` |
| `qwen35.nextn_predict_layers` | `1` |
| `qwen35.embedding_length` | `1024` |
| `qwen35.feed_forward_length` | `3584` |
| `qwen35.attention.head_count` | `8` |
| `qwen35.attention.head_count_kv` | `2` |
| `qwen35.attention.key_length` | `256` |
| `qwen35.attention.value_length` | `256` |
| `qwen35.attention.layer_norm_rms_epsilon` | `1e-6` (stored `9.999999974752427e-07`) |
| `qwen35.attention.recurrent_layers` | 25 booleans, indices 3,7,11,15,19,23 and 24 are `0`; the other 19 are `1` |
| `qwen35.rope.dimension_count` | `64` |
| `qwen35.rope.dimension_sections` | `[11, 11, 10, 0]` |
| `qwen35.rope.freq_base` | `10000000.0` |
| `qwen35.context_length` | `262144` |
| `qwen35.ssm.conv_kernel` | `4` |
| `qwen35.ssm.group_count` | `16` |
| `qwen35.ssm.inner_size` | `2048` |
| `qwen35.ssm.state_size` | `128` |
| `qwen35.ssm.time_step_rank` | `16` |
| tokenizer vocab size (`tokenizer.ggml.tokens` length) | `248320` |

Consequences:

* Trunk = layers `0..23`; MTP block = `blk.24` (`n_layer_all - n_layer_nextn
  = 25 - 1 = 24`, matching `src/llama-hparams.cpp:362-364`).
* Among the 24 trunk layers, 18 are Gated DeltaNet recurrent layers and 6
  (`3,7,11,15,19,23`) are full-attention layers.
* `recurrent_layers[24] == 0`: **the MTP layer is a dense full-attention
  Qwen3.5 decoder block, not a DeltaNet layer.** It has its own attention KV
  cache and no recurrent/conv state.
* There is no `output.weight`; the LM head is tied to `token_embd.weight`.
  `crates/model-format` already records `tied_embeddings = true` from the
  absence of `output.weight`.
* GGUF tensor dims are `ne` order (`dims[0]` is the matrix column/input width).
  `inference_core::load_matrix(g, name, rows, cols)` checks
  `dims[0] == cols && dims[1] == rows`.

### 1.2 Every `blk.24` tensor in the file

GGUF v3 tensor count 299, dtype counts: `F32` 140, `Q4_0` 159.
Bytes below are exact from the tensor table (Q4_0 = `n/32 * 18` bytes,
F32 = `n * 4` bytes):

| Tensor | dtype | GGUF shape (`ne`) | Meaning (`[in, out]` for matrices) | Bytes |
|---|---|---|---|---:|
| `blk.24.attn_k.weight` | Q4_0 | `[1024, 512]` | K projection, 2 KV heads x 256 | 294,912 |
| `blk.24.attn_k_norm.weight` | F32 | `[256]` | per-K-head RMSNorm | 1,024 |
| `blk.24.attn_norm.weight` | F32 | `[1024]` | pre-attention RMSNorm | 4,096 |
| `blk.24.attn_output.weight` | Q4_0 | `[2048, 1024]` | attention output projection (8 x 256 -> 1024) | 1,179,648 |
| `blk.24.attn_q.weight` | Q4_0 | `[1024, 4096]` | joint Q+gate projection (8 x 2 x 256) | 2,359,296 |
| `blk.24.attn_q_norm.weight` | F32 | `[256]` | per-Q-head RMSNorm | 1,024 |
| `blk.24.attn_v.weight` | Q4_0 | `[1024, 512]` | V projection, 2 KV heads x 256 | 294,912 |
| `blk.24.ffn_down.weight` | Q4_0 | `[3584, 1024]` | FFN down | 2,064,384 |
| `blk.24.ffn_gate.weight` | Q4_0 | `[1024, 3584]` | FFN gate | 2,064,384 |
| `blk.24.ffn_up.weight` | Q4_0 | `[1024, 3584]` | FFN up | 2,064,384 |
| `blk.24.post_attention_norm.weight` | F32 | `[1024]` | pre-FFN RMSNorm | 4,096 |
| `blk.24.nextn.eh_proj.weight` | Q4_0 | `[2048, 1024]` | project `[e_norm || h_norm]` (2048) -> 1024 | 1,179,648 |
| `blk.24.nextn.enorm.weight` | F32 | `[1024]` | RMSNorm of token embedding | 4,096 |
| `blk.24.nextn.hnorm.weight` | F32 | `[1024]` | RMSNorm of target hidden `h` | 4,096 |
| `blk.24.nextn.shared_head_norm.weight` | F32 | `[1024]` | final norm before shared LM head | 4,096 |

MTP weight payload total: **11,524,096 B** (10.990 MiB), split into
11,501,568 B of Q4_0 matrices and 22,528 B of F32 norm vectors.
For comparison, the whole file's tensor bytes are 436,458,752 B
(trunk layer weights 281,898,240 B, `token_embd.weight` 143,032,320 B,
`output_norm.weight` 4,096 B, `blk.24` 11,524,096 B).

### 1.3 Shared tensors and absent optional tensors

Present in the file and shared with the trunk:

* `token_embd.weight`, Q4_0, `[1024, 248320]`, 143,032,320 B. Used both for
  the MTP input embedding and (because `output.weight` is absent) as the tied
  LM head for the MTP logits.
* `output_norm.weight`, F32, `[1024]`, 4,096 B. Only the fallback head norm;
  `shared_head_norm.weight` is present so it is the one employed.

Absent (checked against the tensor list):

* `blk.24.nextn.embed_tokens.weight` — absent; MTP must use `token_embd.weight`.
* `blk.24.nextn.shared_head_head.weight` — absent; MTP must use the shared
  tied LM head.
* `d2t` (draft-vocab trim tensor) — absent; there is no draft-vocab trimming.

### 1.4 Plain verdict on the 0.8B MTP head

**The 0.8B model's MTP head is present, complete and usable; it is not missing
pieces and not unusable.** Every tensor llama.cpp's Qwen3.5 MTP graph requires
is in the file with the expected dtype and shape, including `shared_head_norm`;
the only optional ones absent (`embed_tokens`, `shared_head_head`, `d2t`) have
documented shared-weight fallbacks in the reference (`src/models/qwen35.cpp:
559-577, 671-703`). There is exactly one MTP layer, so llama.cpp's multi-head
`chain_heads` path is not used; the single head can still produce several draft
tokens by autoregressive re-feeding of its own output hidden state (section 2.2).

What is missing is engine-side, not in the GGUF:

* the loader ignores `blk.24` (`crates/inference-core/src/qwen35.rs:8-9`,
  `model-format` `Qwen35Config` excludes MTP layers per its doc comment);
* `Session::forward_batch` only produces logits for the last token and emits no
  `h_nextn` rows (`qwen35.rs:905-1315`);
* there is no draft state, verification entry point, or speculative loop in
  `Conversation`.

Open risk, not a missing piece: the LM head is tied to the 143 MB
`token_embd.weight` (32.8% of all tensor bytes). Every MTP draft token needs a
full LM-head matvec over 248,320 rows, and batched verification needs target
logits per verified position. Whether that cost is repaid by accepted tokens at
`n_max` in the range 1-4 is an empirical question; no speed claim is made here.

## 2. Reference: what pinned llama.cpp (commit 5f5aa6d) does

Checkout: `tools/models/.cache/llama.cpp`, `git log -1 --oneline` =
`5f5aa6d ci : only install/build hf_xet when required (#34743)`.

### 2.1 Loading and which layers exist

* Hparams: `src/llama-model.cpp:1648-1651` reads `block_count` into
  `n_layer_all` and `nextn_predict_layers` into `n_layer_nextn`;
  `src/llama-hparams.cpp:362-364` defines `n_layer() = n_layer_all - n_layer_nextn`.
* Qwen3.5 marks MTP layers non-recurrent: `src/models/qwen35.cpp:15-17` loads
  `attention.recurrent_layers` over all `n_layer_all` entries (the 0.8B file
  has 25 booleans, index 24 is `0`).
* Tensor loading: `src/models/qwen35.cpp:115-138` (`load_block_mtp`) creates
  the MTP block tensors for `i = n_layer..n_layer_all` (`:140-145`), including
  `nextn.eh_proj`, `nextn.enorm`, `nextn.hnorm`, optional `nextn.embed_tokens`,
  optional `nextn.shared_head_head`, optional `nextn.shared_head_norm`.
* MTP tensors are only loaded when `load_mtp` is enabled; otherwise
  `nextn_flags()` marks them `TENSOR_SKIP` (`src/llama-model.cpp:4303-4322`).
  `common/common.cpp:1730` sets `mparams.load_mtp` when the speculative type
  includes `COMMON_SPECULATIVE_TYPE_DRAFT_MTP` (`"draft-mtp"`,
  `common/speculative.cpp:76`).
* `/qwen35/` selects the MTP graph when the context type is MTP:
  `src/models/qwen35.cpp:148-153` returns `graph_mtp` for
  `LLM_GRAPH_TYPE_DECODER_MTP`; `src/llama-context.cpp:113-120` maps
  `LLAMA_CONTEXT_TYPE_MTP` to that graph type, and `:4685-4690` rejects an MTP
  context when the model has no nextn layers.
* The trunk graph sets `t_h_nextn` to **`output_norm` applied to the final trunk
  hidden state**, before the LM head (`src/models/qwen35.cpp:227-232`):
  `h_nextn = RMSNorm(trunk_hidden, output_norm)` and
  `t_logits = model.output * h_nextn`. The trunk loop only runs
  `il < n_layer` (`:173-226`), so the MTP layer is never in the normal pass.

### 2.2 Exact MTP forward math (`src/models/qwen35.cpp:530-706`)

`graph_mtp` is constructed only for a single MTP block and asserts
`n_layer_nextn > 0` and `n_layer_nextn == 1` (`:533-534`). It uses
`il = hparams.n_layer() = 24` (`:541`). For each token position `p` in the
batch it receives:

* `tok_embd = embed(x_p)` via `nextn.embed_tokens` if present, else
  `model.tok_embd` (`:559-577`); `x_p` is the token paired with this position;
* `h_embd` = the `h_nextn` row supplied for this token (`:580-584`,
  `build_inp_embd_state` in `src/llama-graph.cpp:3011-3025`), normally the
  target's `h_nextn` at position `p-1`.

Steps, in order:

1. `h_norm = RMSNorm(h_embd, nextn.hnorm, eps)` (`:591-592`).
2. `e_norm = RMSNorm(tok_embd, nextn.enorm, eps)` (`:594-595`).
3. `concat = concat(e_norm, h_norm, dim=0)` (`:597-598`). **Order is
   `[e_norm (1024) || h_norm (1024)]` = 2048 values**, matching
   `eh_proj`'s input dim 2048.
4. `cur = eh_proj * concat` (`:600-601`), 2048 -> 1024.
5. `inpSA = cur` (`:603`), then `cur = RMSNorm(cur, blk24.attn_norm)` (`:605-606`).
6. QKV via `build_qkv` for the MTP layer (`:608-612`): `attn_q` produces
   `n_head * 2 * head_dim = 8 * 2 * 256 = 4096` values; `attn_k` and `attn_v`
   produce `2 * 256 = 512` values each.
7. Split each head's Q projection into `Q` (first 256) and `gate` (second 256)
   using stride `2 * head_dim` (`:615-628`); per-head RMSNorm `Q` with
   `attn_q_norm` (`:620-621`); per-KV-head RMSNorm `K` with `attn_k_norm`
   (`:631-633`); reshape `V` (`:635-636`).
8. RoPE is applied to `Q` and `K` at the token position (`:638-639`,
   `build_rope` with `inp_pos`). For text this is the same partial NeoX/MRoPE
   rotation over the first 64 dims with `theta = 1e7` and sections
   `[11,11,10,0]` that the trunk attention layers use.
9. Causal gated GQA attention (`:641-646`) over the MTP layer's KV cache with
   `kq_scale = 1/sqrt(256)`; 8 Q heads, 2 KV heads; each query at position `p`
   reads MTP K/V at positions `<= p`; the K/V at position `p` are stored in
   the MTP context's KV cache for `il = 24`.
10. `cur = attn * sigmoid(gate)` (`:649`) then `cur = attn_output * cur`
    (`:650`), then residual `cur += inpSA` (`:653-654`).
11. `ffn_residual = cur`; `cur = RMSNorm(cur, blk24.post_attention_norm)`
    (`:656-658`); SwiGLU FFN: `down * (silu(gate * cur) * (up * cur))`
    (`:660-666`, `LLM_FFN_SILU`, `LLM_FFN_PAR`); residual add (`:668-669`).
12. Head norm: `nextn.shared_head_norm` if present, else `model.output_norm`
    (`:671-675`). Emits `h_nextn` = this normed MTP hidden (`:677-678`).
13. LM head: `nextn.shared_head_head` if present, else `model.output`
    (`:683-688`); for this model `model.output` is the tied
    `token_embd.weight` because `output.weight` is absent (`:53-59`). Logits are
    `output * shared_head_norm(h_mtp)` over the full 248,320 vocab.
14. Optional `d2t` draft-vocab trim (`:691-703`) is skipped: the 0.8B file has
    no `d2t` tensor (`:41-47` only creates it if the tensor exists).

### 2.3 How llama.cpp turns the MTP block into draft tokens

MTP is implemented as a real speculative-decoding backend in
`common/speculative.cpp:1955-2485` (`common_speculative_impl_draft_mtp`).

* **Separate draft context, shared model weights, KV only for the MTP
  layer(s):** `common_speculative_init_result`
  (`common/speculative.cpp:3263-3334`) creates a second `llama_context` with
  `ctx_type = LLAMA_CONTEXT_TYPE_MTP`, same model pointer (`ctx_dft` shares
  `model_tgt` when no separate draft model is given, `:3308-3320`), same
  `n_ctx`, `n_rs_seq = 0`, `ctx_other = ctx_tgt`. For hybrid Qwen3.5 the MTP
  context uses a plain attention KV cache whose layer filter keeps only
  `il >= n_layer()` (`src/llama-model.cpp:3436-3440, 3588-3590, 3595-3599`).
  The target context keeps its hybrid memory: attention layers below
  `n_layer()`, recurrent layers below `n_layer()` (`:3469-3475` for the
  Qwen3.5-style branch).
* **Pairing is shifted by one:** the MTP input at position `p` is the pair
  `(token_p, h_{p-1})`, and its logits predict `token_{p+1}`.
  `common/speculative.cpp:2163-2199` builds the MTP catch-up batch by pairing
  each target batch token with the target `h_nextn` row of the previous batch
  index, and the first token of a sequence with `pending_h` (initialized to
  zeros at `:2066`; updated from the last target verify row at `:2257-2269`).
  `process()` then runs the MTP graph for the whole target batch (`:2204-2231`)
  to fill the draft context's KV with those pairs.
* **Drafting is autoregressive in the draft context:**
  `draft()` at `common/speculative.cpp:2275-2430` does:
  1. add the last target token (`id_last`) at `pos0` paired with `pending_h`
     (`:2308-2310`), run the MTP graph (`:2337`);
  2. sample the next token from the MTP logits (`:2355-2367`; greedy draft
     uses candidate 0 when probabilistic rejection is off, `:2293-2296, 2367`);
     get the MTP graph's own `h_nextn` row (`:2356`);
  3. append that draft token at `pos0 + i + 1` paired with the MTP hidden
     `h_row` (`:2411-2414`), loop until `n_max` drafts (`:2388-2392`) or the
     top candidate probability drops below `p_min` (`:2369-2375`).
  Thus the single Qwen3.5 MTP head is re-fed its own hidden state to extend a
  multi-token draft; no `chain_heads` (`:2394-2404` is only for multi-head
  models such as step35, `:1970-1975`).
* **Verification is ordinary target batched decoding:** the caller
  (`examples/speculative-simple/speculative-simple.cpp:226-262`) runs the
  target on `[id_last, draft_0, ..., draft_{k-1}]` with logits for every row
  and calls `common_sampler_sample_and_accept_n` (`common/sampling.cpp:698-730`):
  it samples the target greedily (or with the configured sampler) at each
  verify row; while the target token equals the draft it accepts it and
  advances to the next row; on mismatch it stops and uses the target token as
  the correction; if all `k` drafts match, it samples the bonus token from
  the last row. Draft tokens after an EOG are not accepted (`:714-716`).
* **Rollback for hybrid targets in llama.cpp:** default
  `llama_context_params` has `n_rs_seq = 0` (`src/llama-context.cpp:4520-4526`),
  so the target's recurrent DeltaNet state has no per-token rollback snapshots
  by default. `common_context_can_seq_rm()` (`common/common.cpp:1594-1639`)
  probes a 2-token decode and partial `seq_rm(seq, 1, -1)`; for Qwen3.5 hybrid
  memory this fails (`llama_memory_hybrid::seq_rm` calls
  `mem_recr->seq_rm` first and returns false without mutating attention,
  `src/llama-memory-hybrid.cpp:146-153`, because `llama_memory_recurrent::
  seq_rm` with `n_rs_seq = 0` has no snapshot to roll back,
  `src/llama-memory-recurrent.cpp:202-263`), so it returns
  `COMMON_CONTEXT_SEQ_RM_TYPE_FULL`. `examples/speculative-simple` then takes
  the checkpoint path (`:69-74`): it saves the target sequence state before
  the verify batch (`:203-209`, `common_prompt_checkpoint::update_tgt` =
  `llama_state_seq_get_data_ext` with `PARTIAL_ONLY`,
  `common/common.cpp:2460-2476`), and on partial acceptance restores it plus
  removes the trailing KV (`:271-293`) and reuses the accepted tokens as a
  partial draft for the next iteration. The draft context is also checkpointed
  and its KV trimmed beyond the committed position (`:211-218, 282-286`).
  llama.cpp additionally has an opt-in bounded per-token DeltaNet rollback
  (`n_rs_seq` + `rs_replay`, `src/llama-context.cpp:192-205`,
  `src/models/delta-net-base.cpp:129-150`) but it is **off by default**.
  Our design chooses the checkpoint/snapshot approach (one snapshot per
  speculative round, restore+replay on partial acceptance), which fits the
  existing `inference-core` checkpoint machinery and contract 9.

## 3. Proposed design for baremetal.llm

### 3.1 Scope and safety properties

* **Opt-in, greedy only, initially.** MTP speculation is enabled only when
  the caller explicitly asks for it and the sampler is greedy
  (`SamplerConfig` greedy path, `crates/inference-core/src/sampler.rs:86-98`:
  strict `>` comparisons, ties to lowest id, PRNG untouched). Any non-greedy
  sampler falls back to plain decoding without speculation in step 2. This
  makes contract 13 ("MTP/speculative decoding under greedy sampling must
  produce exactly the tokens plain decoding produces") directly testable and
  avoids probabilistic rejection machinery until measured.
* **Plain decoding is untouched.** The default path, existing parity vectors
  and `Session` default behaviour stay unchanged. If the model lacks an MTP
  layer, or loading/validation/plan admission fails, MTP is reported
  unavailable/refused and the engine uses plain decoding; it never silently
  changes numerics or falls back on an op (contract 12).
* **Hosted/QEMU/frontend integration is separate.** This design is for the
  `no_std + alloc`, no-`unsafe` `inference-core` path. No Android/NDK
  dependency is added anywhere (contract 11).

### 3.2 Proposed `crates/inference-core/src/mtp.rs` responsibilities

To keep the new code real and driven by inference (no unused abstraction),
`mtp.rs` owns the MTP-specific pieces and is wired into `Session` by the seams
in section 7 before it is considered done:

1. `MtpWeights<'a>`: validate and borrow the 17 `blk.24` tensors from a
   `Gguf<'a>` (require exact names, shapes and types from section 1.2; require
   `n_layers_all == n_layers + 1` and reject `nextn_predict_layers != 1` for
   now). Borrow the shared trunk `token_embd.weight` (embedding + tied LM
   head) and `output_norm.weight`; do not duplicate their payload. Copy the
   F32 norm vectors (22,528 B total) like the trunk loader does
   (`Qwen35Weights::load`). Matrices remain zero-copy `WeightRef`/`WeightMatrix`
   views. If `nextn.embed_tokens` or `nextn.shared_head_head` were present in
   another file, load them as optional alternatives; for this 0.8B file the
   fallbacks are the only path. (Optional `d2t` trimming is out of scope; a
   model with `d2t` is rejected or ignored with fallback; this model has none.)
2. `MtpPlan`: exact plan of MtpState buffers (KV cache + scratch), analogous
   to `SessionPlan`, so a frontend can admit each buffer with
   `telemetry::memory::admit_contiguous` before allocating. `MtpState::plan`
   computes lengths with checked arithmetic and fallible allocation.
3. `MtpState`: per-speculative-session state:
   * `kv`: one full-attention layer KV cache, F32 by default (optionally reuse
     `KvStorage` F16/Q8_0 later; F32 preserves a clean reference), layout
     `[kv_head][ctx][head_dim]` like `KvStorage` for the MTP layer;
   * scratch buffers for embedding/token norm, concat, Q/gate/K/V, attention
     scores/output, FFN gate/up, one logits row of `vocab=248,320` f32, RoPE,
     optional Q8 staging, and batched catch-up rows;
   * `valid_prefix: usize` = number of MTP positions whose KV is valid for the
     committed target prefix (0..=context_len). Slots at positions
     `>= valid_prefix` are stale and overwritten before any read. No MTP KV
     snapshot is needed (position-indexed, same argument as attention KV).
   * `pending_h: [f32; 1024]` = target `h_nextn` at the last committed target
     position (4,096 B), plus draft-token scratch bounded by `n_max`.
4. MTP math methods (pure over `&mut MtpState`, `&MtpWeights`, backend tokens):
   * `catch_up_batch(tokens, target_h_rows, base_pos)`: run the MTP layer over
     known consecutive committed positions, given tokens and their preceding
     target `h_nextn` rows (position 0 uses a zero h row, matching
     llama.cpp's zero-initialized `pending_h`), updating MTP KV and
     `valid_prefix`. Does not need logits.
   * `draft_step(token, h, pos) -> (draft_token, h_mtp)`: one single-token
     MTP forward: compute the MTP logits (tied LM head) and return
     `greedy_argmax(logits)` plus `h_mtp` (the `shared_head_norm` output used
     as the next draft step's `h` input). `h` is either target `h_nextn` for
     the first token (pos = next target position) or the previous `h_mtp` for
     subsequent draft tokens.
   * Both use the existing backend-api `CpuExecutor` path for all ops (RMSNorm,
     matmul, RoPE, attention, sigmoid/SiLU, LM head) with the same `Backend`/
     `WorkerPool`; no hidden CPU fallback path, and op counters include MTP ops.
   * Attention uses the same kernels/semantics as the trunk full-attention
     layers (`qwen35.rs:1464-1578`): per-head Q/K RMSNorm with `attn_q_norm`/
     `attn_k_norm`, partial NeoX/MRoPE over the first 64 dims with theta 1e7
     and text positions, GQA group 8/2=4, scale `1/sqrt(256)`, store K/V at
     the current position, read `0..=pos`, sigmoid gate on the second half of
     each head's `[q | gate]` projection. Step 2 either exposes the existing
     attention core crate-internally or places the MTP attention path in
     `qwen35.rs`; that is a seam request (section 7).
   * The FFN is SwiGLU as in `qwen35.rs`: `down * (silu(gate * x) * (up * x))`,
     residuals as in section 2.2.

### 3.3 Target forward seams needed for MTP (outside M's files)

The current trunk `Qwen35State::forward_batch` (`qwen35.rs:905-1315`) does the
24 layers token by token for stateful parts and returns only the last token's
logits (`want_logits` at `:1293-1315`). MTP needs a new crate-internal target
entry point or extended output mode (requested in section 7):

1. **Emit `h_nextn` rows for every token of the batch.** For each processed
   token position `q`, after the trunk layers, compute
   `h_nextn_q = RMSNorm(trunk_hidden_q, output_norm, eps)`, exactly the
   computation at `qwen35.rs:1293-1295` / llama.cpp `qwen35.cpp:229-232`,
   before the LM head. A batch of `<= PREFILL_BATCH = 16` rows is at most
   16 * 1024 * 4 = 65,536 B. During prompt/prefill chunks these rows are fed
   to MTP catch-up for the chunk, so no full prompt `h` history is stored; one
   previous row (`pending_h`, 4,096 B) carries the chunk boundary.
2. **Per-row greedy token for a verify batch.** For verification, target
   must compute the greedy token (and optionally full logits for the last row)
   for each token position in the batch, not just the last row. The tokens
   must be produced by the same LM-head projection and the same strict-`>`
   tie-to-lowest-id argmax as plain greedy decoding (`sampler.rs:86-98`), with
   the same per-row numerics as `forward_batch` already promises (projections
   batched with `matmul_pooled` are per-row identical to the single-token
   matvec; attention/DeltaNet run token by token in order, `qwen35.rs:903-908`).
   To avoid allocating `(k+1) * 248,320` logits, the verify entry point can
   compute rows through a single logits buffer (or return argmax per row,
   plus the last row's logits/argmax); step 2 implementation should verify
   against sequential decode on the real model.
3. **Batched MTP catch-up + draft share the target's `token_embd`/`output`**
   descriptors so repacked Q4_0x4 weights stay consistent. If repack is
   expected to cover the MTP layer, `repack.rs`'s model weight visitor must
   include the MTP matrices; otherwise MTP Q4_0 matrices use the existing
   `WeightRef` Q4_0 fallback path and the measurement will state that. This is
   an integration decision for the orchestrator (section 7).
4. No change to `Session::plan`/`SessionOptions` is strictly needed if
   `MtpState` has its own exact plan and is admitted separately; if the
   orchestrator prefers MTP to be part of `Session`, the new fields must be
   added to `SessionOptions` literals (K-owned seam) and `memory::fill_session_memory`
   classes must account for them. **Recommendation: keep `MtpState` separate
   with its own plan/admission** to avoid touching every `SessionOptions`
   literal and to make MTP easy to disable.

### 3.4 Round algorithm and how draft tokens are produced

Target state convention (matches current `Conversation::decode_step`):
`Session` has processed positions `0..p-1` (its `position() == p`), and the
last token returned to the caller (`last_sampled`, call it `prev`) has been
sampled from the logits of position `p-1` but not yet decoded at position `p`.
When speculation is disabled, `decode_step` first decodes `prev` at position
`p`, then samples.

With MTP enabled and greedy sampling, a speculative round runs instead:

1. **Ensure the MTP prefix is valid.** MTP KV must be valid for committed
   target positions `0..p-1` with pairs `(token_q, h_{q-1})`
   (`h_{-1} = 0`). During prompt prefill and after each accepted/replayed
   target update, `catch_up_batch` updates those positions from target
   `h_nextn` rows. For the round's first draft, the `h` input for `prev` at
   position `p` is `h_nextn` at position `p-1` (`pending_h`, which is the last
   target `h_nextn` computed from the prefill or previous round/replay).
2. **Draft up to `n_max` tokens** (`n_max >= 1`, and `p + n_max < context_len`
   or fewer if the remaining context is short; `k <= n_max`, and verification
   batch `k+1 <= PREFILL_BATCH = 16`, so `n_max <= 15`):
   * step 0: input `(prev, pending_h)` at position `p`; MTP logits at position
     `p` predict the first token after `prev` (`d0`); get `(d0, h_mtp_p)`.
   * step i (for `d_i`): input `(d_{i-1}, h_mtp_{p+i-1})` at position `p+i`;
     produce `(d_i, h_mtp_{p+i})`.
   * Stop early if the newly drafted token is an end-of-turn/EOG token: do
     **not** draft past it and do **not** include a terminal EOG token in the
     verification batch (section 3.5). Stop at `n_max` or at the context cap.
   * No `p_min` probability threshold is used in the initial greedy design;
     `n_max` is configurable and will be swept in measurements. If a draft
     token is invalid/outside vocab (should not happen from argmax), abort to
     plain decode.
   * `draft_step` runs one MTP layer plus the tied LM head per draft token
     (single-token matvec). These are the main draft costs to measure.
3. **Snapshot before target verify:** if `k >= 1`, capture the recurrent +
   conv snapshot (`rec_state`, `conv_state`) and boundary `p` into the
   speculative round snapshot buffer (section 3.6). Attention KV needs no copy.
   If `k == 0` (no usable draft), no snapshot and no verify batch: fall back
   to the plain `decode_step` path (decode `prev`, sample normally).
4. **Batched target verify:** run one target `forward_batch` over
   `[prev, d0, ..., d_{k-1}]` at positions `p..p+k` with
   `want_logits`/argmax-per-row enabled. This is `k+1 <= 16` consecutive
   positions; the existing forward's stateful recurrence processes them in
   order, so the resulting state is identical to decoding them one at a time.
   The target verify batch produces target greedy tokens
   `g_0..g_k` (where `g_i` is the target argmax after token at position
   `p+i`, predicting position `p+i+1`) and `h_nextn` rows
   `h_p..h_{p+k}`. Also estimate/check `p + k + 1 <= context_len` before
   starting (otherwise reduce `k`; if `k` becomes 0, plain decode handles the
   context-exhausted case).
5. **Acceptance:** greedy sample-and-match:
   * for `i = 0..k-1`: if `d_i == g_i`, accept `d_i` and continue; else stop
     with accepted count `r = i` and correction token `c = g_i`.
   * if all `k` match: `r = k` and the bonus token is `c = g_k`.
   * If `c` (or any accepted token) is EOG/end-of-turn, stop at that token:
     it becomes the last emitted token and no tokens after it are emitted or
     kept in committed state (section 3.5).
   * Emitted new tokens this round: `t_1..t_m = [d_0..d_{r-1}, c]` (`m = r+1`)
     where `c` is the correction token on rejection or the bonus token on full
     acceptance. `r` is 0..=k; every round emits at least `c`.
6. **Commit/replay target state:**
   * **Full acceptance (`r == k`)**: verification already processed positions
     `p..p+k` = `[prev, d0..d_{k-1}]`, which is exactly the state needed
     before the final emitted token `c` (which becomes the new leading
     `last_sampled`), so no restore or replay is needed. The swap is free.
   * **Partial acceptance (`r < k`)**: verification processed too many tokens
     (`p..p+k`). Restore the round snapshot to position `p` (recurrent+conv
     bytes copied back; attention KV slots at/after `p` are stale and will be
     overwritten), then replay the accepted target prefix
     `[prev, d0..d_{r-1}]` (length `r+1` tokens) with one target forward at
     positions `p..p+r` to reach exact state `position == p+r+1`, processed
     through all emitted tokens except the final `c`. This replay uses the
     same `forward_batch` math; if full logits are required to keep
     `Session::logits()` valid for the last replayed row, compute the same
     last-row logits (which equal verification row `r` bit-for-bit); if only
     the emitted token stream is needed, the replay can set `want_logits=false`
     and the exposed logits are refreshed when the next model step runs. (Step
     2 must choose one invariant and test it; recommendation:
     `want_logits=false` for the replay when `c` is already known, and mark
     `logits_valid=false` in `Conversation` until the next decode/speculation,
     or compute the last row for API parity — to be decided with the
     orchestrator; see open question OQ-3.)
   * **MTP KV update after the round:** MTP KV for committed positions
     `p..p+r` must match the accepted tokens paired with the *target*
     `h_nextn` rows:
     - position `p`: `(prev, h_{p-1})` — already written correctly as draft
       step 0 (can be skipped when overwriting);
     - positions `p+1..=p+r`: `(a_1..a_r, h_p..h_{p+r-1})` where
       `a_j = d_{j-1}` for `j>=1`; these target `h` rows are verification rows
       `0..r-1` (or the replayed rows; identical). For partial acceptance
       `r < k`, positions `> p+r` may hold stale values from the verify batch
       or draft; they are not part of `valid_prefix` and are overwritten
       before use. Run one batched `catch_up_batch` over positions
       `p+1..=p+r` (or over `p..=p+r` for a simple implementation) to update
       MTP KV; set `valid_prefix = p+r+1`. On full acceptance `r = k`, update
       positions `p+1..=p+k` from verification rows `h_p..h_{p+k-1}` and set
       `valid_prefix = p+k+1`.
     - `pending_h` becomes target `h_nextn` at the last processed position
       `p+r` (from verification/replay row `r`), i.e. the `h` that predicts
       the next round's `prev = c`.
     - Because MTP KV is position-indexed and every read covers only positions
       `< valid_prefix` or the just-written self position, no MTP KV snapshot
       or restore is required; stale slots beyond `valid_prefix` are never
       read.
   * **Draft context vs target prefix:** verification batch processed target
     KV slots at positions beyond `p+r` on partial rejection; those slots are
     stale but unreachable/overwritten because target attention only reads
     `0..position`, exactly the existing checkpoint restore invariant
     (`checkpoint.rs:194-211`).

7. **Buffered token delivery in `Conversation`:** one speculative round
   produces `m = r+1` tokens at once, while `decode_step` returns one token per
   call. After committing the target state above, the target session is at
   `position = p+r+1` processed through `t_{m-1}` (all emitted tokens except
   the last `t_m = c`), and `last_sampled = t_m` is the final emitted token.
   `Conversation` keeps `t_1..t_{m-1}` in a small `spec_pending` queue (at most
   `n_max` tokens) and:
   * the current `decode_step` call returns `t_1`;
   * subsequent calls pop `t_2..t_{m-1}` without running the model, setting
     `last_sampled` accordingly and incrementing `assistant_sampled` once per
     returned token;
   * when the queue is empty, `last_sampled` is `t_m = c` and the session state
     is exactly "processed through all tokens before last_sampled", restoring
     the normal invariant for the next speculation round or plain decode.
   * **Early stop/cancel while tokens are still buffered:** the caller may
     stop after any returned token `t_j` (token limit, EOG, UI cancel, error)
     while the session is ahead by `t_{j+1}..t_{m-1}`. Before
     `finish_turn`/`cancel`/`discard_turn`/rollback or any error path, restore
     the round snapshot to `p`, replay `[prev, t_1..t_{j-1}]` (all tokens
     before the last returned `t_j`), set `last_sampled = t_j`, and clear the
     queue. Then the normal `Conversation` commit-tail and rollback logic
     runs on a state that contains no unreturned token. This is the same
     bounded snapshot+replay used for partial acceptance. If `j == m`
     (queue drained), the session is already consistent and no rewrite is
     needed.

### 3.5 Verification and EOG/end-of-turn handling

Target verification is the ordinary batched target forward on
`[prev, d0, ..., d_{k-1}]`. It returns per-row target greedy tokens `g_i` and
`h_nextn` rows. Greedy acceptance is exactly:

```
r = 0
while r < k and d[r] == g[r]:
    r += 1
if r < k:
    emitted = [d[0..r], g[r]]      # correction token; rejects d[r..k]
else:
    emitted = [d[0..k], g[k]]      # all accepted + bonus token
```

Stop semantics:

* `prev` is never re-emitted; the first new token is `d0` (if accepted) or
  `g0` (if the first draft was rejected).
* A terminal EOG/end-of-turn token is handled without ever applying it twice:
  during drafting, stop appending tokens after an EOG draft token. If an
  emitted token (`d_r` accepted or correction/bonus `c`) equals the configured
  end-of-turn / EOG token, it is returned as `last_sampled` but left
  *undecoded* in the session state (processed state ends before it), so
  `Conversation::finish_turn`/`cancel` decodes it and the template suffix
  normally, exactly once. This matches the plain path and llama.cpp's
  "do not accept draft tokens after an EOG" rule
  (`common/sampling.cpp:714-718`), but is stricter about state: no token
  after EOG remains applied.
* Whenever verification processed tokens past the last kept token (partial
  acceptance or an EOG cutoff), the restore+replay path is used before the
  round commits its state.

### 3.6 The hard part: rejecting drafts on a hybrid model

Target Qwen3.5 state has three parts (`qwen35.rs:580-591`):

1. attention KV for the 6 trunk full-attention layers — **position-indexed**:
   slots `0..pos` are read; slots `>= pos` are stale and overwritten by the
   next forward (`Session::truncate` intentionally refuses Qwen3.5, but
   restoring `pos` and rewriting slots is valid because attention only reads
   below the current position; `checkpoint.rs:1-8, 194-211`).
2. DeltaNet `rec_state` for 18 recurrent layers — **updated token by token,
   cannot be truncated** (18 * 16 * 128 * 128 f32 = 18,874,368 B).
3. causal-conv `conv_state` for the same 18 layers — **cannot be truncated**
   (18 * (2*16*128 + 2048) * 3 f32 = 1,327,104 B).

Rejecting any draft after the target verify batch has processed it therefore
requires rewinding `rec_state` + `conv_state`. The existing turn-boundary
`RecurrentCheckpoint` (`checkpoint.rs:89-230`) provides the exact
snapshot/capture/restore primitives but is owned by `Conversation` for the
committed turn boundary (`conversation.rs:112-119, 437-479`); overwriting it
with a mid-turn speculative snapshot would break turn rollback/cancel recovery
(contract 9). Options considered:

| Option | Extra memory | Copy cost | Replay/compute | Verdict |
|---|---:|---|---|---|
| **A. One round snapshot + replay accepted prefix (recommended)** | 20,201,472 B session snapshot | one capture per round with drafts; one restore on partial acceptance / early stop | target forward over `r+1` accepted tokens on partial acceptance (≤ `n_max`); zero on full acceptance | minimum memory, bounded replay, no per-token copy |
| B. Per-token snapshots after each verify token (llama.cpp `n_rs_seq`-style) | `(k+1) * 20,201,472 B` (e.g. 4 tokens = 80,805,888 B) | capture copy per token (`k+1` copies/round) | none on restore | more memory and per-token copy; contract 9 discourages per-token full state copy unless measured; rejected for v1 |
| C. Replay from turn-boundary checkpoint | 0 extra | one restore | replay up to the whole current turn (hundreds/thousands of tokens) on every partial rejection; loses state if turn checkpoint refused | unacceptable latency; rejected |
| D. Selective/partial snapshot | 0 | — | — | impossible: DeltaNet layers feed later layers sequentially; must copy all 18 layers' rec + conv |
| E. Keep all logits/state elsewhere or avoid verify rollback | — | — | — | no: only way to know target state at accepted prefix without copying is to recompute from an earlier boundary (option C) |

Recommended design A:

* **Snapshot buffer:** one `SpeculativeSnapshot` per active speculative session,
  same geometry as `checkpoint::plan(model)` but separate from the existing
  turn-boundary checkpoint: `rec = 18,874,368 B`, `conv = 1,327,104 B`, total
  **20,201,472 B (19.265 MiB)**. It captures `(rec_state, conv_state)` plus
  boundary `p`. Capture only when `k >= 1` draft tokens exist and will be
  verified; if no draft is produced, no snapshot and no extra copy. It is
  allocated/admitted with the same fallible `try_alloc` + budget/
  largest-free-block rule as `RecurrentCheckpoint` (`checkpoint.rs:105-171`),
  reported under the memory ledger (e.g. additional `RecurrentState`/
  `ConvHistory` or a documented speculative-checkpoint class; ledger class
  choice is an integration question, see OQ-2). If admission refuses, MTP
  speculation is disabled for that session and the engine uses plain decoding
  (never a silent half-state path) — or the caller may choose not to enable
  MTP. A refused snapshot is reported.
* **Restore semantics:** copy snapshot back into `rec_state`/`conv_state`, set
  `Session.pos = p`, MTP `valid_prefix` to the new committed prefix, and let
  the replayed accepted tokens overwrite KV slots `p..`; attention reads only
  `0..pos`. This is exactly `RecurrentCheckpoint::restore`/`restore_recurrent_state`
  semantics (`checkpoint.rs:199-211, 253-272`) plus the MTP valid-prefix
  adjustment. It never touches committed history below `p`.
* **Economics:** the existing HOST TESTED measurement in
  `docs/phase20/recurrent-checkpoints.md` section 2 (command:
  `cargo test -p inference-core --release --lib measure_recurrent_checkpoint_cost
  -- --ignored --nocapture`, host macOS/arm64 Apple M5, Rust 1.94.1) copied
  exactly 20,201,472 B at 419,330 ns mean at ctx 512 (48.2 GB/s) and
  369,014 ns mean at ctx 2048 (54.7 GB/s) (200 timed iterations), and measured
  one plain decode token at 9.24 ms median / 108.22 tok/s at ctx 512. So one
  snapshot copy is empirically about 4.0-4.5% of one context-512 decode token
  on that host; a partial-rejection round pays one capture and one restore
  copy (about 8-9% of a decode token at that rate before replay and extra MTP
  work), while a full-acceptance round pays only the capture copy. These are
  inherited measurements for the buffer size/operation, not MTP end-to-end
  numbers; step 4 will re-measure the actual snapshot capture/restore path
  inside the speculative loop.
* **Why not more snapshots:** option B multiplies 19.265 MiB by `k+1` and adds
  a 0.37-0.42 ms-class copy per verified token; the round snapshot only copies
  once per round, and a round emits at least one token. Contract 9's
  "no full recurrent-state copy per generated token unless measured and
  documented" is respected in spirit and documented here; if measurements show
  capture overhead dominates at `n_max` > acceptance length, option B or a
  two-slot scheme can be revisited with measured numbers.

### 3.7 Extra state memory and exact size table

Dims: `dim=1024`, `ffn=3584`, `heads=8`, `kv_heads=2`, `head_dim=256`,
`vocab=248320`, trunk attention layers=6 (of 24 trunk; 18 recurrent),
MTP attention layers=1, `conv_kernel=4`, `groups=16`, `v_heads=16`,
`state_size=128`. All formulas below were evaluated from those real dims
(arithmetic; existing measurements labeled where cited).

**Trunk state (already allocated, for reference):**

| Buffer | Formula | Bytes | ctx=512 | ctx=2048 |
|---|---|---:|---:|---:|
| Trunk attention KV | 6 * 2 * ctx * (2*256) * 4 | 24,576 B/token | 12,582,912 | 50,331,648 |
| DeltaNet recurrent | 18 * 16 * 128 * 128 * 4 | constant | 18,874,368 | 18,874,368 |
| Conv history | 18 * (2*16*128 + 2048) * 3 * 4 | constant | 1,327,104 | 1,327,104 |
| Existing turn checkpoint (`RecurrentCheckpoint`) | recurrent + conv | constant | 20,201,472 | 20,201,472 |

**MTP additions (per model / per speculative session):**

| Item | Formula / source | Bytes | ctx=512 | ctx=2048 |
|---|---|---:|---:|---:|
| MTP weight payload referenced | `blk.24` tensors from GGUF scan | **11,524,096** (10.990 MiB; already in the model file's 436,458,752 B; Q4_0 matrices 11,501,568 B + F32 norms 22,528 B) | 0 new copy except 22,528 B norm Vecs if loader copies them | same |
| MTP KV cache (F32) | 1 layer * 2 * ctx * (2*256) * 4 = 4,096 B/token | 4,096 B/token | **2,097,152** (2.0 MiB) | **8,388,608** (8.0 MiB) |
| — at ctx=4096 / max ctx=262144 | same | | 16,777,216 / 1,073,741,824 (1 GiB at max context) | |
| Round snapshot (`SpeculativeSnapshot`) | 18,874,368 + 1,327,104 | **20,201,472** (19.265 MiB) | 20,201,472 | 20,201,472 |
| Target `h_nextn` batch rows | up to 16 rows * 1024 * 4 = 65,536 B, plus `pending_h` 4,096 B | 69,632 | 69,632 | 69,632 |
| Proposed MtpState scratch (F32, batch 16 rows, 1 logits row) | embed/e 65,536; concat 131,072; x 65,536; xb 65,536; q/gate proj 262,144; k 32,768; v 32,768; attn out/mix 131,072; FFN gate 229,376; FFN up 229,376; logits 993,280 (vocab 248,320 * 4); scores `(ctx+256)*8*4` = 24,576 at ctx512; rope 256; q8 69,632; attention staging 131,072 | **2,464,000** at ctx512 | 2,464,000 | 2,513,152 |
| **MTP session state excluding model weight payload** | KV + snapshot + h rows + scratch (F32) | | **24,832,256** (~23.68 MiB) | **31,172,864** (~29.73 MiB) |

Notes:

* The 22,528 B of MTP F32 norm vectors is the only direct weight copy if
  matrices stay borrowed; if the orchestrator's weight accounting reports it
  under `Weights`, the model's reported weight bytes should include the
  11,524,096 B of `blk.24` payload rather than hiding it.
* `MtpState::plan` (step 2) will return exact per-buffer bytes; the scratch
  total above is the design estimate from the listed component formulas, not a
  measured allocation.
* If MTP KV uses F16/Q8 later: 2,048 B/token (F16) and 1,088 B/token (Q8_0,
  1024 values per position / 32 * 34 B); default F32.
* The 20,201,472 B round snapshot is additional to the existing turn
  checkpoint; do not overwrite the turn checkpoint (contract 9).

### 3.8 Cancellation, errors and state invariants

* **Cancellation during draft/MTP steps:** the target session has not been
  modified since the previous consistent state. Drop the draft, reset
  `valid_prefix` to the committed prefix and any draft KV beyond it is stale
  (overwritten before read); return `Err(Cancelled)` or fall back per caller.
  No target token is applied.
* **Cancellation during the target verify forward:** `Qwen35State::forward_batch`
  can return `Cancelled` from the layer hook after having advanced DeltaNet
  state for earlier layers/tokens. The current `Session::forward_qwen35`
  resets the whole session on `Cancelled` (`lib.rs:1822-1858`); with MTP the
  round snapshot exists precisely to rewind to `p` instead. Whichever path is
  used, the result must satisfy contract 9: the cancelled turn never leaves a
  discarded token in the model state; `Conversation` reports recovered or
  reset. Recommended: restore the round snapshot to `p` (identical to the
  partial-rejection restore), discard buffered tokens, and let
  `Conversation::rollback` restore the committed turn boundary normally; if
  the round snapshot is unavailable/refused or its boundary does not match,
  fall back to the existing reset + turn-checkpoint recovery. Any tokens
  already returned to the caller before the cancellation are the only
  assistant tokens considered; unreturned buffered tokens are rewound as in
  section 3.4 step 7.
* **Cancellation/short stop between `decode_step` calls while a buffer is
  pending:** restore snapshot + replay only tokens before the last returned
  token, as in section 3.4 step 7, before `finish_turn`, `cancel`,
  `discard_turn`, next-turn `begin_user_turn`, or error handling. This
  prevents unreturned buffered tokens from entering committed history and
  prevents a token being applied twice.
* **Prefill cancellation:** MTP catch-up runs alongside/between prompt chunks.
  If target prefill is cancelled, target follows existing reset semantics;
  MTP `valid_prefix` is invalidated (set to 0) and will be rebuilt on the next
  valid prefill, so no partial MTP KV is trusted. If cancellation happens
  during MTP catch-up only, target state is unchanged; invalidate
  `valid_prefix` to the last fully completed position and return the error.
* **Context exhaustion:** verification batch length `k+1` must fit
  `context_len - p`; cap `k` before drafting. If even one token cannot be
  added, return to plain decode so the existing `ContextExhausted` /
  `Conversation::rollback` behaviour applies. On any error mid-round
  (allocation/validation/backend), restore snapshot before returning the typed
  error so no draft token remains applied.
* **Validation/fallback errors:** model without `nextn_predict_layers == 1`,
  missing/misshaped `blk.24` tensor, failed snapshot admission, or non-greedy
  sampler → MTP disabled/unavailable with an explicit reported reason; plain
  decoding continues. No silent CPU fallback inside MTP (all ops go through
  the existing backend-api executor and op counters).
* **EOG/end-of-turn:** handled in section 3.5; a terminal token is never
  applied twice and no token after it is committed.

## 4. Greedy output equivalence (contract 13)

Claim: with greedy sampling (`SamplerConfig` greedy path, strict `>` ties to
lowest id) and the same prompt/callbacks, enabling MTP produces exactly the
token sequence plain decoding produces, including EOG/end-of-turn, context
exhaustion, cancellation boundaries and token limits.

Proof sketch / obligations:

1. **Deterministic draft is irrelevant to output.** Draft tokens are only
   proposals. Every emitted token is either accepted because the target's
   greedy argmax at the exact preceding state equals it, or is the target's
   greedy token at the position reached. Acceptance tests exact token id
   equality with the same argmax function.
2. **Verify state equals sequential state.** The batched target forward over
   `[prev, d0..d_{k-1}]` computes each row with the same per-row operations as
   sequential `Session::decode` (`forward_batch` documents per-row identical
   matvec numerics and token-order DeltaNet/conv/attention, `qwen35.rs:903-908`);
   this claim must be pinned by a real-model test comparing verify batch
   per-row greedy tokens and `h_nextn` rows against sequential decodes (and by
   existing synthetic tests). If any numeric difference changes an argmax
   under a legitimate input, the equivalence test fails; the spec requires
   fixing the batched path, not accepting a different token.
3. **Partial-acceptance restore is exact.** The snapshot copies every
   non-truncatable buffer (`rec_state`, `conv_state`); attention KV slots
   below `p` are untouched and slots at/after `p` are overwritten by the
   replay of `[prev, d0..d_{r-1}]` with identical tokens. Restoring and
   replaying from `p` therefore yields the same state as plain decoding having
   decoded only the returned prefix. The replay target forward's last-row
   argmax equals the correction token already selected (same prefix/state).
4. **No hidden tokens.** Section 3.4 step 7 rewinds unreturned buffered
   tokens before commit/cancel/stop; EOG is left undecoded as `last_sampled`;
   no token after EOG is applied. Therefore the state at commit time contains
   exactly the plain-decoding prefix.
5. **Induction on emitted tokens:** at every position the next emitted token
   equals the plain greedy next token for the same prefix; the model state for
   the prefix is identical by (2)-(4). Hence the full sequence is identical.

Required tests (step 3/4): synthetic tiny Qwen3.5 fixture with MTP tensors,
greedy MTP vs plain token equality for forced full acceptance, partial
acceptance at every `r`, first-token rejection, bonus token, EOG in draft and
EOG correction, token limit mid-buffer, cancel mid-buffer/mid-verify, context
exhaustion, refused snapshot fallback; and the same equality on the real 0.8B
model over several prompts/temperatures (greedy) and `n_max` values.

## 5. Measurements (HOST TESTED; current forward_batch path before X's Qwen3.5 exec-graph move)

Step 4 exposed the staged MTP loop in `bmllm run` as `--mtp N` (`N = n_max` in
`1..=15`, default off). Unsupported configurations are refused with the typed
`MtpRefusal` variant, for example `bmllm: mtp refused:
MtpRefusal::NonGreedy`, `MtpRefusal::InvalidDraftLen` and `MtpRefusal::NoHead`
(also `PagedSession`, `NotAtStart`, `Admission { requested_bytes }` from the
conversation API). On success `bmllm run --mtp N` prints the normal
prefill/decode/ttft/memory lines plus:

```text
mtp_memory: kv_cache=... B recurrent=... B conv=... B scratch=... B total=... B
mtp: drafted=... accepted=... acceptance=...% verify_batches=... replays=...
```

The measurement below was taken in the foreground on 2026-12-18 with the
current `inference-core` path (pre-X-Qwen3.5-exec-graph; the orchestrator will
re-measure after X lands). Build and A/B commands:

```sh
cargo build --release -p platform-hosted --bin bmllm
# Per run (off omits --mtp; N in 1 2 3); --print-token-ids lets the driver
# compare the complete generated token list against the plain run:
./target/release/bmllm run --model models/qwen3.5-0.8b-q4_0.gguf \
  --prompt '<PROMPT>' -n 128 --workers 4 --print-token-ids [--mtp N]
```

Prompts (3): `Once upon a time`, `The capital of France is`, `In a small
village`. Runs: 3 repetitions, each running all 3 prompts for configs off,
`--mtp 1`, `--mtp 2`, `--mtp 3`, alternating order `[off,1,2,3]` then
`[3,2,1,off]` then `[off,1,2,3]` (36 process runs, 9 per config). The model
used the default repack path (`repack: 159 tensors, 434442240 bytes`), backend
`aarch64-neon-dotprod-fp16`, `workers: 4`, context default 4096, F32 KV,
greedy sampling (`--temp 0` default), 128 generated tokens per run.

Host load (from `uptime`, recorded by the measurement driver): before runs
`22:04  up 12:28, 9 users, load averages: 5.16 5.07 5.46`; after runs
`22:05  up 12:29, 9 users, load averages: 9.87 6.21 5.85` (load rose during
the run). Numbers below are measured command output; no speed claim is made
without this A/B.

### 5.1 Decode tok/s medians and token identity

Each cell is median decode tok/s over 3 runs (raw run values in parentheses).
All 128 generated token ids were compared against the plain run for the same
prompt via `--print-token-ids`; `identity` was `true` for all 3 prompts x all
3 `n_max` x all 3 repetitions (i.e. every MTP run produced the same 128-token
sequence as MTP-off).

| Prompt | MTP off | `--mtp 1` | `--mtp 2` | `--mtp 3` |
|---|---:|---:|---:|---:|
| `Once upon a time` | 132.71 (143.68, 130.00, 132.71) | 130.05 (137.41, 121.87, 130.05) | 110.88 (116.18, 98.67, 110.88) | 97.54 (97.54, 104.98, 81.91) |
| `The capital of France is` | 134.99 (143.09, 134.80, 134.99) | 139.75 (148.91, 131.66, 139.75) | 138.25 (138.25, 134.20, 140.16) | 141.98 (141.98, 142.65, 127.27) |
| `In a small village` | 134.71 (143.23, 134.71, 134.11) | 135.38 (143.10, 129.43, 135.38) | 107.95 (115.26, 107.95, 59.49) | 99.69 (105.80, 96.06, 99.69) |
| **All 9 runs median** | **134.80** | **135.38** | **115.26** | **104.98** |
| **Median of 3 prompt medians** | **134.71** | **135.38** | **110.88** | **99.69** |

There is no consistent speedup. At `--mtp 1` the medians are within noise
(+0.5% on prompt 3, +3.5% on prompt 2, -2.0% on prompt 1; aggregate median
135.38 vs 134.80, +0.4%). `--mtp 2` and `--mtp 3` are **slower** in the
aggregate (median-of-prompt-medians 110.88 and 99.69 vs 134.71, about -17.7%
and -26.0%); one prompt (`The capital of France is`, where acceptance is
98.96-100% and replay count is 0-1) is at parity or slightly faster, while the
other two prompts are slower, consistent with the tied 143 MB LM head and
per-row verification/replay work identified as the risk in section 1.4.
MTP therefore remains opt-in and default-off.

### 5.2 Acceptance and per-turn counters

`mtp_stats()` values are deterministic for these greedy prompts and were
identical across the 3 repetitions; counts shown are per run for each prompt,
and "aggregate" sums the 3 prompt rows. `acceptance = accepted / drafted`.

| Config | Prompt | drafted | accepted | acceptance | verify_batches | replays |
|---|---|---:|---:|---:|---:|---:|
| `--mtp 1` | `Once upon a time` | 66 | 61 | 92.42% | 66 | 5 |
| `--mtp 1` | `The capital of France is` | 64 | 64 | 100.00% | 64 | 0 |
| `--mtp 1` | `In a small village` | 65 | 62 | 95.38% | 65 | 3 |
| **`--mtp 1` aggregate (3 prompts)** | | **195** | **187** | **95.90%** | **195** | **8** |
| `--mtp 2` | `Once upon a time` | 100 | 79 | 79.00% | 50 | 15 |
| `--mtp 2` | `The capital of France is` | 86 | 86 | 100.00% | 43 | 0 |
| `--mtp 2` | `In a small village` | 96 | 79 | 82.29% | 48 | 13 |
| **`--mtp 2` aggregate (3 prompts)** | | **282** | **244** | **86.52%** | **141** | **28** |
| `--mtp 3` | `Once upon a time` | 120 | 87 | 72.50% | 40 | 15 |
| `--mtp 3` | `The capital of France is` | 96 | 95 | 98.96% | 32 | 1 |
| `--mtp 3` | `In a small village` | 117 | 89 | 76.07% | 39 | 14 |
| **`--mtp 3` aggregate (3 prompts)** | | **333** | **271** | **81.38%** | **111** | **30** |

The separate ignored real-model contract-13 test
(`cargo test --release -p inference-core --lib
qwen35_real_model_mtp_matches_plain_greedy_64_tokens -- --ignored
--nocapture`) also passed 9/9 runs (3 prompts x `n_max` 1-3 x 64 tokens,
token-identical): aggregate drafted=438, accepted=334, verify_batches=237,
replays=65, acceptance=76.26%.

### 5.3 Extra memory (`MtpPlan`)

The `bmllm run --mtp N` output at the measured context 4096 printed:

```text
mtp_memory: kv_cache=16777216 B recurrent=18874368 B conv=1327104 B scratch=3457856 B total=40436544 B
```

That is the exact `MtpPlan` total for the measured configuration:
16,777,216 B MTP-attention KV (`KvCache`), 18,874,368 B + 1,327,104 B
speculative round snapshot (`RecurrentState` + `ConvHistory`, matching
`SpeculativeSnapshot::plan`), and 3,457,856 B scratch (`Scratch`, MTP layer
scratch + speculative-loop buffers). The `bmllm run --mtp` path also constructs
a `Conversation`, whose existing turn-boundary `RecurrentCheckpoint` is
20,201,472 B (reported separately by `checkpoint_memory_bytes`; not part of
`MtpPlan` and already present for all `Conversation` users). Per-operation
verify/draft/snapshot micro-timings and the planned larger context sweep remain
PENDING; the A/B above is the end-to-end evidence for the current path.

## 6. Small step plan after design approval

1. **Step 1 (this commit):** `docs/phase20/mtp.md` only. Review gate:
   orchestrator approves design, seam/ownership requests, and the memory/KV
   decisions before any production code.
2. **Step 2 — `mtp.rs` core + fixtures (M-owned new file):** implement
   `MtpWeights::load` validation for `blk.24` (all 17 tensors, exact shapes,
   explicit errors; single MTP layer; optional fallback rules), `MtpPlan` +
   fallible `MtpState::new` (KV/scratch), pure MTP math (norm/concat/eh_proj/
   attention+RoPE/gated FFN/shared_head_norm/tied LM head/greedy argmax) and
   `catch_up_batch`/`draft_step` APIs, using existing backend-api kernels and
   `StepHook`-style cancellation checks. Unit tests on a synthetic tiny Qwen3.5
   GGUF with an MTP layer (known tensors, hand-checkable math, tie/EOG cases),
   plus an ignored real-model smoke test that loads `blk.24`, runs one draft
   step on finite logits, and checks `MtpPlan` bytes. Requires the orchestrator
   decision on the seams in section 7 so the code is wired, not unused.
3. **Step 3 — integration seams (owned by other files; orchestrator/owners):**
   load MTP weights into the real model path / share `token_embd` and tied LM
   head; add target forward mode emitting per-row `h_nextn` and per-row greedy
   argmax for verify batches without changing plain-path numerics; add
   `SpeculativeSnapshot` (snapshot/restore/fallible admission) and MTP plan/memory
   accounting; wire `Conversation` greedy speculative loop with pending-token
   queue, partial-acceptance restore+replay, EOG/context/cancel handling and
   early-stop rewind; add optional opt-in configuration (default off) and
   reporting of unavailable/refused reasons. Tests from section 4 on synthetic
   and real models; no frontend/Android work in this step unless separately
   approved.
4. **Step 4 — measurements + report update:** implement and run the ignored
   `measure_mtp_speculation` test from section 5; paste exact command, raw
   output, configurations, acceptance rate, verify/draft/snapshot/replay costs
   and end-to-end A/B tok/s into this document with evidence labels. If the
   measured result is not a win, state that and keep MTP opt-in/default-off;
   no abstraction is kept alive without a measured consumer. Optional
   frontend/benchmark exposure is a separate decision after these numbers.

## 7. Changes needed outside Workstream M's owned files (requested, not made)

Per the Wave 4 table M only owns `docs/phase20/mtp.md` and (after review) new
`crates/inference-core/src/mtp.rs`. The following are required to drive real
inference and are **not** drafted here:

1. `crates/inference-core/src/lib.rs` + `qwen35.rs`:
   * load/validate `blk.24` MTP weights and share `token_embd`/tied LM head
     descriptors (including Q4_0x4 repack behavior), report weight bytes;
   * a target forward path that returns per-row `h_nextn` (`output_norm`
     before LM head) and per-row greedy argmax/logits for a verify batch,
     preserving plain-path numerics;
   * snapshot capture/restore access for `rec_state`/`conv_state` (existing
     `snapshot_recurrent_state`/`restore_recurrent_state` are `pub(crate)` but
     `SpeculativeSnapshot` or reuse of `RecurrentCheckpoint` lives in
     `checkpoint.rs`, also not M-owned);
   * if chosen, expose attention/matmul helper functions crate-internally for
     `mtp.rs` reuse.
2. `crates/inference-core/src/conversation.rs`: speculative `decode_step`
   path, pending-token queue/delivery, early-stop/cancel rewind, EOG/context
   handling, reporting fallback/unavailable/refused, and integration with the
   existing turn-boundary checkpoint (must not overwrite it).
3. `crates/inference-core/src/memory.rs` / `telemetry` ledger: classify the
   additional round snapshot and MTP state (if not reported through a separate
   `MtpPlan` admission); telemetry classification is outside M.
4. `crates/model-format` (only if multi-MTP-layer or explicit nextn metadata
   is wanted later): `Qwen35Config` currently derives `n_layers` but does not
   expose `nextn_predict_layers` or validate MTP tensor shapes. For this 0.8B
   single-MTP-layer model, `mtp.rs` can validate `blk.24` itself from the
   `Gguf`; no model-format change is required for step 2.
5. Optional `repack.rs`/frontends/benchmark wiring only after measured gains;
   physical-device claims remain PENDING without an owner-approved window.

## 8. Open questions for the orchestrator

* **OQ-1 (seam ownership):** who lands the section 7 target/loader/
  `Conversation` seams for step 3? M can implement `mtp.rs` but cannot edit
  `qwen35.rs`/`lib.rs`/`conversation.rs` under the Wave 4 table; should the
  orchestrator apply a reviewed patch, widen M's owned files for step 3, or
  assign the seams to another owner? Without this, step 2 `mtp.rs` would be an
  unwired abstraction, which the mission forbids.
* **OQ-2 (memory ledger class):** should the extra 20,201,472 B round snapshot
  and MTP KV/scratch be admitted/reported through a new `MtpPlan` (recommended,
  separate from `SessionPlan`/`SessionOptions`) or folded into `SessionPlan`
  with a `SessionOptions` MTP flag (mechanical change to every options
  literal)? Which ledger category should the round snapshot use?
* **OQ-3 (`Session::logits()` after partial replay):** after a partial
  acceptance restore+replay, should the replay compute the last-row logits
  (extra tied LM-head projection, keeps `Session::logits()` bit-identical to
  verification row `r`) or skip them and mark `Conversation`'s
  `logits_valid=false` until the next model step (recommended for speed if no
  caller reads logits mid-round)? This affects `Conversation` invariants and
  tests.
* **OQ-4 (defaults/scope):** confirm step 2/3 ships greedy-only, default-off,
  with `n_max` configurable and no `p_min` threshold until measured. Optional
  step-2 question: is `n_max <= 15` (to keep `k+1 <= PREFILL_BATCH=16`)
  acceptable, or should verification batch be capped at a smaller value?
* **OQ-5 (repack):** should the MTP Q4_0 matrices be included in the Q4_0x4
  repack visitor alongside trunk matrices (fast path, needs repack change), or
  may MTP use the existing `WeightRef` Q4_0 path for the first measurement
  (possibly understating MTP speed)? Decide before step 4 so the measurement
  reflects the intended production path.
