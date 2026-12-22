# Phase 20 20D D1: KV cache (step 1: session plan and KV/session admission)

## Scope of step 1

Step 1 adds exact session allocation planning and contiguous-allocation
admission for the KV/recurrent/conv/scratch buffers. KV dtype work (FP16, Q8_0)
is not part of this step; `SessionOptions` is unchanged.

## Session plan (`inference_core::Session::plan`)

`Session::plan(model, &opts) -> Result<SessionPlan, InferenceError>` performs no
heap allocation and lists every contiguous buffer `Session::new` allocates,
each with a name, a ledger class (`KvCache`, `RecurrentState`, `ConvHistory`,
`Scratch`) and its exact byte size, plus per-class and total sums:

* Llama: `kv_cache` and 13 scratch buffers (`scratch.x`, `scratch.xb`,
  `scratch.q`, `scratch.k`, `scratch.v`, `scratch.gate`, `scratch.up`,
  `scratch.logits`, `scratch.scores`, `scratch.rope`, `scratch.head_out`,
  `scratch.q8`, `scratch.staging`) = 14 buffers.
* Qwen3.5: `kv_cache` (attention KV only), `recurrent_state` (DeltaNet state),
  `conv_history` (causal-conv state) and 18 scratch buffers (`scratch.x`,
  `scratch.xb`, `scratch.proj`, `scratch.conv`, `scratch.ba`, `scratch.q`,
  `scratch.k`, `scratch.v`, `scratch.gate`, `scratch.up`, `scratch.mix`,
  `scratch.logits`, `scratch.scores`, `scratch.head_out`, `scratch.rope`,
  `scratch.delta`, `scratch.q8`, `scratch.staging`) = 21 buffers.

`Session::plan` and `Session::new` share the same size computation: the Llama
geometry is factored into `LlamaLayout::compute` and the Qwen3.5 geometry into
`qwen35::Layout::compute`; each builds the `SessionPlan` and `Session::new`
allocates from the same layout lengths, so later scratch size changes flow into
the plan automatically. Plan validation matches `Session::new` (`context_len`
bound and `max_bytes` -> `OutOfMemoryBudget { requested: total }`).

Per-class plan sums equal `Session::new(...).memory()` (`kv_cache_bytes` is
KV + recurrent + conv for Qwen3.5, `scratch_bytes` is scratch) and
`inference_core::memory::fill_session_memory`'s `KV_CACHE`,
`RECURRENT_STATE`, `CONV_HISTORY` and `SCRATCH` entries.

## Admission (`kernel/src/tui_mode.rs`)

The existing shard admission gate from D remains in `select` before any shard
bytes are loaded. The session-plan gate runs immediately after `Model::load`
and before `CoreEngine::new` (`Session::new`): plan buffers can only be sized
from a loaded `Model`, and the shard buffers are already live at that point,
so the gate admits the plan buffer sizes against the current heap's
`largest_free_block` and the current `MemoryBudget::usable()` (shard bytes
already count against the heap). Every buffer is passed to
`telemetry::memory::admit_contiguous`; on refusal `select`/`build_selected`
returns `ModelErrorKind::OutOfBudget` with a message naming the refused buffer
and the largest free block, logs
`BMLLM: TUI MODEL admission refused buffer=<name> size=<n>
largest_free_block=<n> budget_headroom=<n> refusals=<n>`, and increments
`KernelModelHost::admission_refusals`.

## Commands and results

Host tests (Apple arm64):

```sh
cargo test -p inference-core --lib plan_tests
# 2 passed: llama_session_plan_matches_memory, qwen35_session_plan_matches_memory
# (real models/smollm2-135m-instruct-q4_0.gguf and
# models/qwen3.5-0.8b-q4_0.gguf; skips when absent)

cargo test -p inference-core --lib qwen35::tests::synthetic_session_plan
# 1 passed: synthetic_session_plan_matches_session_memory

cargo test -p inference-core --test naive_reference session_plan_matches
# 1 passed: session_plan_matches_session_memory_for_synthetic_llama

cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
# PASS

cargo test -p inference-core
# PASS (all lib and integration test suites)
```

Bare-metal checks (EMULATED, QEMU virt):

```sh
tools/ci/nostd.sh kernel-clippy
# PASS

tools/qemu-disk-lifecycle.sh
# qemu-disk-lifecycle: PASS (4 load/drop cycles returned heap live bytes exactly to baseline; free-list drift bounded in kernel selftest)
# BMLLM: TUI MODEL_SWITCH_TEST summary iterations=4 entries=1 admission_refusals=0 free_baseline=2142488704 free_final=2142488704 free_delta=0 live_baseline=3498 live_final=3498 heap_lost=0 ok=true

tools/qemu-tui-persist.sh
# qemu-tui-persist: PASS
# boot1 BMLLM: TUI RESTORE storage=present model=embedded-model.gguf model_restored=false conversation_id=none turns=0 conversations=0 theme=Phosphor Green
# boot2 BMLLM: TUI RESTORE storage=present model=models/smollm2.gguf model_restored=true conversation_id=1 turns=2 conversations=1 theme=Phosphor Green
# BMLLM: TUI MODEL boot id=models/smollm2.gguf name=smollm2.gguf source=disk quant=F32,Q4_0 sha256=49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1 via=restored
```

## Step 2: F16 KV cache (contract 8)

> Step 3 adds Q8_0 and reruns the same tests/measurements; the Step 3 tables
> below are the current comparison and supersede the single-KV numbers here.

`SessionOptions` now has `kv_type: inference_core::KvType` with
`KvType::F32` (default), `KvType::F16`, and `KvType::Q8_0`. `Q8_0` is refused
at `Session::plan`/`Session::new` with
`InferenceError::Model(GgufError::InvalidConfig("kv_type"))` in this step
(there is no `InferenceError::Unsupported` variant; adding one would need an
arm in `crates/tui/src/engine.rs`, outside this workstream's file list).

### Implementation

* F32 keeps the existing `Vec<f32>` KV storage and `Backend::attention_head`
  path; all existing parity vectors are unchanged.
* F16 stores only the attention KV cache as IEEE binary16 bit patterns
  (`Vec<u16>`): Llama K/V for every layer and Qwen3.5 gated-attention K/V for
  its attention layers. Qwen3.5 DeltaNet recurrent state and causal-conv
  history remain f32. K/V are converted with round-to-nearest-even on store
  (`compute::f16::f32_to_f16`).
* `Session::plan` and `Session::memory` report the halved attention-KV byte
  count for F16 (`kv_bytes(kv_type, kv_elems)`), so admission sees the F16
  size. Qwen3.5 recurrent/conv/scratch buffers do not change.
* `Backend::attention_head_f16` was added (additive trait method, default
  scalar-order implementation). `backends/scalar::attention_head_f16` is the
  reference; `backends/aarch64::attention_head_f16` uses NEON `FCVTL`
  widening + FMA when `neon+fp16` are present and falls back to scalar
  otherwise; `compute::timing::TimingBackend` forwards it.
* Qwen3.5 pooled prefill attention (`attention_chunk`, after the B3 merge)
  and the serial fallback read F16 KV rows through the same generic
  `KvElement` dispatch; F32 output paths are unchanged.
* `bmllm run --kv f32|f16` selects the KV type (default `f32`).

### Source/host tests (F32 parity and F16 plan)

Apple arm64 host, release tests:

```sh
cargo test --release -p inference-core --test qwen35_parity
# 4 passed, 0 failed (qwen35_llama_cpp_parity_vectors,
# qwen35_batched_prefill_matches_token_by_token,
# qwen35_chat_turn_tokens_match_llama_cpp,
# qwen35_thinking_turn_matches_llama_cpp), 49.86 s

cargo test --release -p platform-hosted --test parity
# 1 passed, 0 failed (llama_cpp_parity_vectors), 45.80 s

cargo test --release -p platform-hosted --test engine_parity
# 3 passed, 0 failed (stories15m, smollm2_base, tinyllama three-turn
# engine matches fresh session), 44.06 s

cargo test -p backend-aarch64 --lib attention
# 2 passed (attention_head_matches_default_trait_impl,
# attention_head_f16_matches_scalar)

cargo test --release -p inference-core --lib kv_tests::plan_bytes_for_f32_f16_q8_0 -- --nocapture
# smollm2-135m-instruct-q4_0.gguf: ctx=4096 kv_f32=188743680 B
#   kv_f16=94371840 B halved=true q8_err=Model(InvalidConfig("kv_type"))
# qwen3.5-0.8b-q4_0.gguf: ctx=4096 kv_f32=100663296 B
#   kv_f16=50331648 B halved=true q8_err=Model(InvalidConfig("kv_type"))
# 1 passed

cargo test -p inference-core --lib qwen35::tests::synthetic_session_plan
# 1 passed (matches session memory)

cargo test -p inference-core --lib qwen35::tests::synthetic_f16
# 1 passed (synthetic_f16_kv_halves_attention_state_and_runs)
```

### F16 accuracy measurements (real models)

Host backend: `aarch64-neon-dotprod-fp16`, `InlinePool` (single-thread) in
these unit tests; greedy argmax; prompts are the parity-vector prompt token
ids. `teacher_forced_top1_match` feeds the F32-generated tokens into the F16
session and counts per-step argmax agreement; `greedy_match` is free-running
emitted token agreement.

```sh
cargo test --release -p inference-core --lib kv_tests::kv_greedy -- --nocapture
# smollm2-135m-instruct-q4_0.gguf "The quick brown fox jumps over the lazy dog.":
#   greedy_match=3/64 first_mismatch=Some(2) teacher_forced_top1_match=61/64
#   first_token_max_abs_logit_diff=0.468806
# qwen3.5-0.8b-q4_0.gguf "Once upon a time":
#   greedy_match=36/64 first_mismatch=Some(36) teacher_forced_top1_match=63/64
#   first_token_max_abs_logit_diff=0.579127
# qwen3.5-0.8b-q4_0.gguf "The quick brown fox jumps over the lazy dog.":
#   greedy_match=64/64 first_mismatch=None teacher_forced_top1_match=64/64
#   first_token_max_abs_logit_diff=0.249897

cargo test --release -p inference-core --lib kv_tests::kv_long_context -- --nocapture
# smollm2-135m-instruct-q4_0.gguf: prompt=1024 decode_top1_match=64/64
#   teacher_forced_top1_match=64/64 first_mismatch=None
#   post_prefill_max_abs_logit_diff=0.579237

cargo test --release -p inference-core --lib kv_tests::kv_three_turn -- --nocapture
# smollm2-135m-instruct-q4_0.gguf: tokens_match_f32=24/24
#   fresh_session_max_abs_logit_diff=0.000000
# qwen3.5-0.8b-q4_0.gguf: tokens_match_f32=24/24
#   fresh_session_max_abs_logit_diff=0.000000
```

The 3-turn test runs `Conversation` for 3 user turns, 8 greedy tokens each,
for F32 and F16, compares the 24 generated tokens, and checks that after
every committed turn the incremental session's logits equal a fresh session
prefilled with the full transcript (max abs diff 0.000000 for both models).

### Hosted CLI speed / KV bytes measurements

Commands (Apple arm64 host; `--workers 4`; `--context 1024`; greedy, 64
generated tokens; repack enabled by default for aarch64+dotprod):

```sh
target/release/bmllm run --model models/smollm2-135m-instruct-q4_0.gguf \
  --prompt 'The quick brown fox jumps over the lazy dog.' -n 64 --temp 0 \
  --backend aarch64 --workers 4 --print-token-ids --context 1024 --kv f32
```
```
backend: aarch64-neon-dotprod-fp16
kv_type: f32
prefill: 1940.99 tok/s (10 tokens in 5.152 ms)
decode: 776.47 tok/s (63 tokens in 81.136 ms)
ttft: 5.189 ms
memory: kv_cache=47185920 B scratch=786432 B session_total=47972352 B weights=75785472 B
```

```sh
target/release/bmllm run --model models/smollm2-135m-instruct-q4_0.gguf \
  --prompt 'The quick brown fox jumps over the lazy dog.' -n 64 --temp 0 \
  --backend aarch64 --workers 4 --print-token-ids --context 1024 --kv f16
```
```
backend: aarch64-neon-dotprod-fp16
kv_type: f16
prefill: 2066.47 tok/s (10 tokens in 4.839 ms)
decode: 812.87 tok/s (63 tokens in 77.503 ms)
ttft: 4.870 ms
memory: kv_cache=23592960 B scratch=786432 B session_total=24379392 B weights=75785472 B
```

```sh
target/release/bmllm run --model models/qwen3.5-0.8b-q4_0.gguf \
  --prompt 'Once upon a time' -n 64 --temp 0 \
  --backend aarch64 --workers 4 --print-token-ids --context 1024 --kv f32
```
```
backend: aarch64-neon-dotprod-fp16
kv_type: f32
prefill: 243.92 tok/s (4 tokens in 16.399 ms)
decode: 136.15 tok/s (63 tokens in 462.738 ms)
ttft: 16.527 ms
memory: kv_cache=45367296 B scratch=3435776 B session_total=48803072 B weights=424934656 B
memory_ledger: ... kv-cache=25165824 B recurrent-state=18874368 B conv-history=1327104 B ...
```

```sh
target/release/bmllm run --model models/qwen3.5-0.8b-q4_0.gguf \
  --prompt 'Once upon a time' -n 64 --temp 0 \
  --backend aarch64 --workers 4 --print-token-ids --context 1024 --kv f16
```
```
backend: aarch64-neon-dotprod-fp16
kv_type: f16
prefill: 253.45 tok/s (4 tokens in 15.782 ms)
decode: 140.25 tok/s (63 tokens in 449.210 ms)
ttft: 15.911 ms
memory: kv_cache=32784384 B scratch=3435776 B session_total=36220160 B weights=424934656 B
memory_ledger: ... kv-cache=12582912 B recurrent-state=18874368 B conv-history=1327104 B ...
```

KV bytes (attention KV only) halve:
* SmolLM2 ctx=1024: 47,185,920 B -> 23,592,960 B; session total
  47,972,352 B -> 24,379,392 B.
* Qwen3.5 ctx=1024: attention KV ledger 25,165,824 B -> 12,582,912 B;
  state `kv_cache` (attention KV + DeltaNet recurrent 18,874,368 B + conv
  1,327,104 B) 45,367,296 B -> 32,784,384 B; session total
  48,803,072 B -> 36,220,160 B.
* Speed at 64 decode tokens is within measurement noise of F32 on this host
  (SmolLM2 prefill 1940.99 -> 2066.47 tok/s, decode 776.47 -> 812.87 tok/s;
  Qwen3.5 prefill 243.92 -> 253.45 tok/s, decode 136.15 -> 140.25 tok/s).

### Accuracy assessment

F16 is opt-in and **not accurate enough to replace F32**. On the parity
prompts, free-running greedy tokens match F32 only 3/64 (SmolLM2, first
mismatch at token 2), 36/64 (Qwen3.5 "Once upon a time", first mismatch at
token 36), and 64/64 (Qwen3.5 "The quick brown fox..."). Teacher-forced
top-1 agreement is 61/64, 63/64, and 64/64, and the first-token max abs logit
diff is up to 0.579. The long-context 1024-token SmolLM2 case matched 64/64
top-1 decode tokens, and the 3-turn conversation test matched 24/24 tokens
and kept incremental session logits bit-identical to a fresh transcript
session. Default remains `KvType::F32`.

## Step 3: Q8_0 KV cache (mission D1)

`KvType::Q8_0` is implemented for Llama KV and Qwen3.5 gated-attention KV
only (DeltaNet recurrent/conv state stays f32). Each K and V row is stored as
GGML `Q8_0` blocks: 32 values per block as `f16` scale + 32 `i8` (34 bytes per
32 values, `34/128 = 26.56%` of F32 KV). Values are quantized at store with the
same reference algorithm as `quantize_row_q8_0` (`d = amax/127`,
round-half-away-from-zero `i8`, `f16(d)` scale). `Session::plan`/`memory()`
report the block bytes. Q8_0 requires `head_dim % 32 == 0`; otherwise
`Session::plan` and `Session::new` return
`InferenceError::Model(GgufError::InvalidConfig("head_dim"))` (the existing
InvalidConfig error is kept, no new InferenceError variant).

Attention reads Q8_0 rows through the additive `Backend::attention_head_q8`
(default scalar reference, `backends/scalar::attention_head_q8`, NEON
i8-widening path in `backends/aarch64::attention_head_q8`, and
`TimingBackend` forwarding). It is wired through the Llama pooled + serial
attention and the Qwen3.5 `attention_chunk` pooled + serial fallback paths.
`bmllm run --kv f32|f16|q8_0` accepts `q8_0`.

### Host tests and measurements

```sh
cargo test --release -p inference-core --test qwen35_parity
# 4 passed, 0 failed (F32 bit-identical parity, 52.71 s)

cargo test --release -p platform-hosted --test parity
# 1 passed, 0 failed (llama_cpp_parity_vectors), 23.66 s

cargo test --release -p platform-hosted --test engine_parity
# 3 passed, 0 failed (stories15m, smollm2_base, tinyllama three-turn
# engine matches fresh session), 28.35 s

cargo test -p backend-aarch64 --lib attention
# 3 passed (attention_head_matches_default_trait_impl,
# attention_head_f16_matches_scalar, attention_head_q8_matches_scalar)

cargo test -p inference-core --lib kv_tests::plan_bytes_for_f32_f16_q8_0 -- --nocapture
# smollm2-135m-instruct-q4_0.gguf: ctx=4096 kv_f32=188743680 B
#   kv_f16=94371840 B kv_q8=50135040 B halved_f16=true q8_ratio=0.2656
# qwen3.5-0.8b-q4_0.gguf: ctx=4096 kv_f32=100663296 B
#   kv_f16=50331648 B kv_q8=26738688 B halved_f16=true q8_ratio=0.2656
# 1 passed

cargo test -p inference-core --lib qwen35::tests::synthetic_f16
# 1 passed: synthetic Qwen3.5 head_dim=8 Q8_0 plan/new refused with
# InvalidConfig("head_dim"); F16 plan halves attention KV.

cargo test --release -p inference-core --lib kv_tests::kv_greedy -- --nocapture
# F16 smollm2-135m-q4_0.gguf "Once upon a time": greedy_match=64/64
#   teacher_forced_top1_match=64/64 first_token_max_abs_logit_diff=0.700300
# Q8_0 smollm2-135m-q4_0.gguf "Once upon a time": greedy_match=22/64
#   first_mismatch=Some(22) teacher_forced_top1_match=63/64
#   first_token_max_abs_logit_diff=1.217460
# F16 smollm2-135m-q4_0.gguf "The quick brown fox jumps over the lazy dog.":
#   greedy_match=64/64 teacher_forced_top1_match=64/64
#   first_token_max_abs_logit_diff=0.578474
# Q8_0 smollm2-135m-q4_0.gguf "The quick brown fox jumps over the lazy dog.":
#   greedy_match=64/64 teacher_forced_top1_match=64/64
#   first_token_max_abs_logit_diff=0.641686
# F16 smollm2-135m-instruct-q4_0.gguf "Once upon a time": greedy_match=38/64
#   first_mismatch=Some(36) teacher_forced_top1_match=62/64
#   first_token_max_abs_logit_diff=0.635862
# Q8_0 smollm2-135m-instruct-q4_0.gguf "Once upon a time": greedy_match=49/64
#   first_mismatch=Some(49) teacher_forced_top1_match=61/64
#   first_token_max_abs_logit_diff=0.578667
# F16 smollm2-135m-instruct-q4_0.gguf "The quick brown fox jumps over the lazy dog.":
#   greedy_match=3/64 first_mismatch=Some(2) teacher_forced_top1_match=61/64
#   first_token_max_abs_logit_diff=0.468806
# Q8_0 smollm2-135m-instruct-q4_0.gguf "The quick brown fox jumps over the lazy dog.":
#   greedy_match=2/64 first_mismatch=Some(2) teacher_forced_top1_match=61/64
#   first_token_max_abs_logit_diff=0.568296
# F16 qwen3.5-0.8b-q4_0.gguf "Once upon a time": greedy_match=36/64
#   first_mismatch=Some(36) teacher_forced_top1_match=63/64
#   first_token_max_abs_logit_diff=0.579127
# Q8_0 qwen3.5-0.8b-q4_0.gguf "Once upon a time": greedy_match=15/64
#   first_mismatch=Some(14) teacher_forced_top1_match=63/64
#   first_token_max_abs_logit_diff=0.556255
# F16 qwen3.5-0.8b-q4_0.gguf "The quick brown fox jumps over the lazy dog.":
#   greedy_match=64/64 teacher_forced_top1_match=64/64
#   first_token_max_abs_logit_diff=0.249897
# Q8_0 qwen3.5-0.8b-q4_0.gguf "The quick brown fox jumps over the lazy dog.":
#   greedy_match=64/64 teacher_forced_top1_match=64/64
#   first_token_max_abs_logit_diff=0.276469
# 1 passed (12.02 s)

cargo test --release -p inference-core --lib kv_tests::kv_long_context -- --nocapture
# F16 long-context smollm2-135m-instruct-q4_0.gguf: prompt=1024
#   decode_top1_match=64/64 teacher_forced_top1_match=64/64 first_mismatch=None
#   post_prefill_max_abs_logit_diff=0.579237
# Q8_0 long-context smollm2-135m-instruct-q4_0.gguf: prompt=1024
#   decode_top1_match=64/64 teacher_forced_top1_match=64/64 first_mismatch=None
#   post_prefill_max_abs_logit_diff=1.183805
# 1 passed (14.20 s)

cargo test --release -p inference-core --lib kv_tests::kv_three_turn -- --nocapture
# F16 3-turn smollm2-135m-instruct-q4_0.gguf: tokens_match_f32=24/24
#   fresh_session_max_abs_logit_diff=0.000000
# Q8_0 3-turn smollm2-135m-instruct-q4_0.gguf: tokens_match_f32=14/24
#   fresh_session_max_abs_logit_diff=0.000000
# F16 3-turn qwen3.5-0.8b-q4_0.gguf: tokens_match_f32=24/24
#   fresh_session_max_abs_logit_diff=0.000000
# Q8_0 3-turn qwen3.5-0.8b-q4_0.gguf: tokens_match_f32=24/24
#   fresh_session_max_abs_logit_diff=0.000000
# 1 passed (3.00 s)
```

### Accuracy comparison (F32 reference)

| Model / parity prompt | KV | Greedy match /64 | Teacher-forced top-1 /64 | First-token max abs logit diff |
|---|---|---:|---:|---:|
| SmolLM2-135M base, "Once upon a time" | F16 | 64 | 64 | 0.700300 |
| | Q8_0 | 22 | 63 | 1.217460 |
| SmolLM2-135M base, "The quick brown fox..." | F16 | 64 | 64 | 0.578474 |
| | Q8_0 | 64 | 64 | 0.641686 |
| SmolLM2-135M instruct, "Once upon a time" | F16 | 38 | 62 | 0.635862 |
| | Q8_0 | 49 | 61 | 0.578667 |
| SmolLM2-135M instruct, "The quick brown fox..." | F16 | 3 | 61 | 0.468806 |
| | Q8_0 | 2 | 61 | 0.568296 |
| Qwen3.5-0.8B, "Once upon a time" | F16 | 36 | 63 | 0.579127 |
| | Q8_0 | 15 | 63 | 0.556255 |
| Qwen3.5-0.8B, "The quick brown fox..." | F16 | 64 | 64 | 0.249897 |
| | Q8_0 | 64 | 64 | 0.276469 |

Long-context SmolLM2-135M instruct 1024-token prompt, 64 decode tokens:
F16 top-1 64/64, teacher-forced 64/64, post-prefill max abs logit diff
0.579237; Q8_0 top-1 64/64, teacher-forced 64/64, diff 1.183805.

3-turn `Conversation` consistency (24 greedy tokens; fresh-session logit
diff): SmolLM2 instruct F16 24/24 tokens / 0.000000, Q8_0 14/24 / 0.000000;
Qwen3.5 F16 24/24 / 0.000000, Q8_0 24/24 / 0.000000.

### KV bytes and speed comparison

Hosted CLI, same commands as Step 2 with `--kv f32|f16|q8_0`, Apple arm64,
`--workers 4`, `--context 1024`, greedy 64 tokens (measured sequentially on
the current build):

| Model | KV | prefill tok/s | decode tok/s | kv_cache bytes (ctx=1024) | session_total bytes |
|---|---|---:|---:|---:|---:|
| SmolLM2-135M instruct | F32 | 1682.83 | 763.56 | 47,185,920 | 47,972,352 |
| | F16 | 1618.34 | 759.64 | 23,592,960 | 24,379,392 |
| | Q8_0 | 1557.53 | 698.90 | 12,533,760 | 13,320,192 |
| Qwen3.5-0.8B | F32 | 215.27 | 135.23 | 45,367,296 (attn 25,165,824) | 48,803,072 |
| | F16 | 252.24 | 138.48 | 32,784,384 (attn 12,582,912) | 36,220,160 |
| | Q8_0 | 250.19 | 134.07 | 26,886,144 (attn 6,684,672) | 30,321,920 |

Qwen3.5 `kv_cache` includes DeltaNet recurrent (18,874,368 B) and conv
(1,327,104 B) state which stay f32 for all KV types; only the attention KV
column shrinks (4x for Q8_0). Q8_0 decode was 8.5% slower than F32 on
SmolLM2 and 0.9% slower on Qwen3.5 in these measurements; prefill is within
noise. Q8_0 reduces KV bytes to 26.56% of F32 (SmolLM2 12,533,760 vs
47,185,920 B; Qwen3.5 attention KV 6,684,672 vs 25,165,824 B).

### Recommendation

Keep `KvType::F32` as the default. F16 is acceptable only for memory-bound
deployments that can tolerate occasional near-tie greedy token flips (2x KV
savings; teacher-forced top-1 61-64/64, long-context and 3-turn consistency
clean). Q8_0 is not parity-clean (4x KV savings, 26.56% of F32; teacher-forced
61-64/64, larger first-token logit drift up to 1.217, and free-running greedy
matches as low as 2/64/15/64/22/64 on parity prompts; 3-turn SmolLM2 instruct
dropped to 14/24 tokens), so it is suitable only for strongly
memory-constrained use where lossy KV is explicitly accepted and outputs are
validated. Q4 KV is left out of scope in this phase because Q8_0 is not
clearly fine for parity-sensitive use.
