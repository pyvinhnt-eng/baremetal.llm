# Phase 20G — advanced architectures (summary)

This page summarises G1 (multi-token prediction) and G2 (mixture of
experts). The full designs, commands and raw numbers are in
[`mtp.md`](mtp.md) and [`moe.md`](moe.md); every number below is copied from
them and was produced by the command cited there. Evidence class: **HOST
TESTED** (Apple M5 host) unless marked otherwise; device numbers are
**PENDING** (no device window).

## G1. Multi-token prediction for Qwen3.5 (`crates/inference-core/src/mtp.rs`)

**What exists.** The shipped Qwen3.5-0.8B GGUF carries one MTP ("nextn")
block, `blk.24`, which Phase 19 excluded. Phase 20 loads it and implements
greedy speculative decoding against the pinned llama.cpp math
(`src/models/qwen35.cpp:530-706` at 5f5aa6d): the MTP head drafts up to N
tokens, the target model verifies them in one batch, and rejected drafts roll
back exactly (`SpeculativeSnapshot` for the recurrent DeltaNet state and conv
history, KV truncation for attention layers). Opt-in: `bmllm run --mtp N`
(N = 1..15 accepted; N = 1..3 measured), `Conversation::enable_mtp`. Refused with a typed `MtpRefusal`
for sampling (non-greedy), non-Qwen3.5 models, or a model without the block.
Not ordinary batching: draft tokens come from the MTP head, not the prompt.

| Mission measurement | Result |
|---|---|
| Output equivalence (contract 13) | Token-identical to MTP-off: 9/9 runs of the real-model contract test (3 prompts × N=1..3 × 64 tokens) and every `bmllm run --mtp` A/B run (3 prompts × 3 N × 3 repetitions × 128 tokens) |
| Draft acceptance | 95.9% (N=1), 86.5% (N=2), 81.4% (N=3) over 3 prompts; 76.26% in the contract test |
| End-to-end speed (decode tok/s, median of the 3 prompt medians) | off 134.71; N=1 135.38 (+0.5%, noise); N=2 110.88 (−17.7%); N=3 99.69 (−26.0%) |
| Verification cost | One target verify batch per round (195/141/111 batches for N=1/2/3); replays 8/28/30 |
| Extra state memory (ctx 4096) | 40,436,544 B (`MtpPlan`: MTP KV 16,777,216; snapshot 18,874,368 + 1,327,104; scratch 3,457,856) |
| Cancellation | Synthetic Qwen3.5 sweep cancels at **every** hook call of a full speculative round (draft, verify batch, MTP catch-up, replay after a rejection) for N=2 and N=3: each cancel restores the committed boundary with no partial turn, MTP stats stay exact, and the next turn matches a fresh MTP-off conversation (`qwen35.rs` `conversation_mtp_hook_cancel_every_round_call_recovers_and_matches_plain`, audit fix P20-A-12). No error-injection seam exists mid-verify (compute kernels are infallible), so error paths are covered only by the typed refusals |

**Verdict.** Correct, but **not faster** on this host: the 0.8B model ties the
248k-vocab LM head (≈143 MB Q4_0) and each draft step runs it in full, so
drafting costs about as much as a target step. MTP stays **default-off**. It
was not re-measured after the Qwen3.5 exec-graph move (wave 4 X step 5);
the contract test was rerun there and is still 9/9 identical. Phone numbers
PENDING.

## G2. Mixture of experts (`crates/inference-core/src/moe.rs`)

**What exists.**

* Routing core: softmax/sigmoid gating, top-k selection, optional weight
  normalisation, shared (optionally gated) experts, matching the pinned
  llama.cpp reference (`moe.md` §1).
* 3-D expert tensor descriptors (`ffn_{gate,up,down}_exps`), validated shapes,
  zero-copy `ExpertTensorRef` slicing per expert (`moe.md` §2–3).
* Expert-aware paging on `paged-weights`: per-(tensor, expert) cache keys,
  pin/evict, prefetch of the top-k experts as soon as the router logits exist,
  cancellation leaves no partial frame (`moe.md` §4). Paged MoE is
  bit-exact against resident on synthetic models; **paged inference of a real
  MoE model is PENDING**.
* One real architecture end to end: **IBM Granite 3.1 1B-A400M** (`granitemoe`,
  32 experts, top-8, Apache-2.0) — resident, through the exec-graph
  (`MoeFfn` and `Scale` nodes).

| Check | Result |
|---|---|
| Synthetic Granite vs independent f64 reference | max |Δlogit| 1.551e-6 (tolerance 1e-4); each Granite scalar (embedding/residual/attention/logit) checked by delta |
| Real Granite Q8_0 vs llama.cpp 5f5aa6d (`tests/vectors/granite-3.1-1b-a400m-q8_0.json`) | 63/64 top-1 per prompt (2 prompts), one near-tie exemption each (gaps 0.058 / 0.092, reference in our top-2); max recorded top-5 logit diff 0.255; same acceptance rule as Qwen3.5 Q4_0, unchanged |
| Resident speed (`bmllm run`, 4 workers, plain model file after the step-6 fixes) | prefill 128.82 tok/s (4-token prompt), decode 133.88 tok/s (31 tokens), one run (`moe.md` step 6). The earlier step-5 runs (prefill 163.78–170.29 on an 11-token prompt, decode 135.18–135.54) used a metadata-patched copy of the file before the tokenizer fix |
| Memory | weights 1,420,500,160 B (reported by `bmllm run` `memory`); per decoded token the top-8 experts touch 457,904,384 B vs 1,420,497,152 B if dense — **derived** from the GGUF header tensor sizes (`moe.md` §5), not measured at run time |
| Repack | dense Granite matrices repack like Llama; 3-D expert stacks stay plain (Q4_0 synthetic test bit-identical) |

**PENDING, explicitly.** Large Qwen MoE models (Qwen1.5-MoE-A2.7B,
Qwen3-30B-A3B, Qwen3.5-35B-A3B and larger) are **not supported**: each needs
its own architecture config (`qwen2moe`, `qwen3moe`, `qwen35moe` with hybrid
DeltaNet and MTP), and every one is larger than the 2 GB download limit set
for this phase, so no real parity exists. The requirement list for each is
in `moe.md` §5.1. Interface code alone is not a support claim.
