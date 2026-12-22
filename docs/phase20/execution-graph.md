# Unified execution graph (20E E2) and heterogeneous scheduler (20E E3) — design

Status: **step 1, design only.** No production code is changed by this step.
Owner: X (`crates/exec-graph` new, `crates/backend-api` additive only, this
doc; `inference-core` dispatch sites only after orchestrator review).
Contracts: frozen Wave 2 contracts 5–6, Wave 3 7–10, Wave 4 11–13. In
particular: contract 11 (no Android/NDK/OpenUnifiedNPU dependency in any
`no_std` crate or under `kernel/`), contract 12 (every op not run on the
backend it was placed on is counted and reported with a reason; no silent CPU
fallback), contract 13 (no speed claim without a measured A/B; no device claim
without an owner-approved device window, otherwise PENDING).

Sources inspected at `a98d4da9d346ff98f0ced6e62bc4e33d5b74aa22`:
`docs/phase20/backend-integration.md`,
`crates/backend-api/src/*`, `crates/compute/src/*`,
`crates/inference-core/src/{lib,qwen35,weights}.rs`, `crates/telemetry/src/memory.rs`,
`crates/platform-api/src/lib.rs`, `crates/benchmark/src/{alloc_counter,thermal_guard}.rs`,
`backends/{scalar,aarch64}/src/*`, `platform/hosted/tests/zero_alloc.rs`.

Number provenance for this doc: model geometry below was parsed with
`python3` reading the two GGUF headers (`models/smollm2-135m-q4_0.gguf`,
`models/qwen3.5-0.8b-q4_0.gguf`); op counts are derived from the cited source
lines; all file:line references are at the commit above. No performance
number in this document is a new measurement; the only throughput figures
quoted are labelled references to `docs/phase20/backend-integration.md`.

### Implementation status: step 2a (skeleton, HOST TESTED)

`crates/exec-graph` now contains the step 2a skeleton only: `TensorSpec`/`Node`/
`Graph` IR, `Graph::build` validation (undeclared-alias rejection, dependency
order, static liveness, hazard edges), `MemoryPlan` admission through
`telemetry::memory::MemoryLedger`, fixed-size `ExecutionState` (`MAX_NODES =
2048`), and the kernel-free `NullExecutor`. No backend-api or inference-core
changes are in this step; root `Cargo.toml`/`Cargo.lock` add the workspace
member and `tools/ci/nostd.sh no-std-core` includes `-p exec-graph`.
Evidence run on the host (arm64 macOS):

```sh
cargo test -p exec-graph
# lib: 12 unit tests passed; tests/zero_alloc.rs: 1 passed
# (alloc_calls and live_bytes unchanged across 64 repeated 574-node runs);
# tests/overhead.rs ignored by default
cargo test --release -p exec-graph --test overhead -- --ignored --nocapture
# overhead: nodes=574 iterations=20000 elapsed_ms=83.077 ns_per_node=7.24 ns_per_run=4153.9
# test null_scheduler_ns_per_node ... ok
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings   # clean
tools/ci/nostd.sh no-std-core                           # PASS
```

The 7.24 ns/node figure is the null-scheduler-only (no kernels) release
measurement on this host for the 574-node Llama-sized chain; it is not an
end-to-end inference throughput claim.

### Implementation status: step 3 (Llama MatMul class through exec-graph, HOST TESTED)

Resident Llama matmuls (Q/K/V, O, gate/up, down and output; Q4_0/Q4_0x4/F16/F32
layouts through the bound `WeightMatrix`) now execute through prebuilt
`exec_graph::Graph` plans built once per `Session` in `LlamaMatMulGraphs`:
five `MatVecFused` single-token plans (including fused Q/K/V and gate/up
groups with `matvec_fused` pool dispatch and its per-matrix fallback) and four
`MatMulPooled` prefill plans (`matmul_pooled` pool splits). `CpuMatMulExecutor`
runs `NodeOp::MatMul` nodes over the existing `backend_api::CpuExecutor`/
`compute::Backend` kernels with zero copies; a single heap-allocated
`ExecutionState` is reused for every plan execution and no graph is built per
token. `Session::set_exec_graph_enabled(false)` keeps the direct path for
bit-identical tests and A/B; `Graph::build` adds `TensorRole::Input` and
`MatMul` node validation. All other Llama ops, Qwen3.5 and the paged
`matmul_weight` driver remain on the old path (paged stays PENDING).

Evidence run on the host (arm64 macOS):

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings   # clean
cargo test -p inference-core                            # all passed:
#   lib 44 passed/3 ignored; conversation 11; naive_reference 9;
#   op_counters 3 (incl. llama_direct_and_graph_logits_are_bit_identical:
#   exact logits bits, greedy token ids and E1 op counters equal on a
#   synthetic Llama across a 16-token + 1-token prefill and 8 decodes);
#   q4_0x4_repack 4; qwen35_parity 4; thinking_history 1
cargo test --release -p platform-hosted --test parity --test engine_parity
#   engine_parity 3 passed; parity 1 passed (llama_cpp_parity_vectors)
cargo test -p platform-hosted --test zero_alloc
#   zero_allocations_per_token passed (live_bytes and alloc_calls both unchanged)
tools/ci/nostd.sh no-std-core                           # PASS
tools/ci/nostd.sh kernel-clippy                         # PASS
```

Release A/B (`bmllm run`, fixed prompt, greedy, `--workers 4`): pre-change
direct binary built from `987e556` was copied to
`/private/var/folders/3g/nmsd2f393bd80hh8lthpfbkm0000gn/T/opencode/bmllm-direct-prestep3`
and alternated with the new graph binary, 6 runs each. Host load average was
`6.75 9.66 7.44` before and `6.45 9.55 7.41` after (`uptime`), i.e. **above
4**, so medians are noisy; token ids matched between binaries for every run.

| model | command (both binaries) | direct median prefill / decode | graph median prefill / decode |
|---|---|---|---|
| `smollm2-135m-q4_0` | `bmllm run --model models/smollm2-135m-q4_0.gguf --prompt "Explain how a CPU executes instructions out of order." -n 64 --workers 4 --print-token-ids` | 2040.52 / 834.83 tok/s | 2020.20 / 851.93 tok/s |
| `stories15M-q4_0` | `bmllm run --model models/stories15M-q4_0.gguf --prompt "Once upon a time" -n 32 --workers 4 --print-token-ids` | 14491.03 / 7967.32 tok/s | 14120.50 / 7946.17 tok/s |

The spread overlaps within each model's run-to-run range (for example
smollm2 direct prefill 1617.65–2131.86 vs graph 1816.87–2114.93 tok/s); no
regression beyond host noise was observed at load > 4.

Note: `kernel/Cargo.lock` is outside X's ownership list; the new
`inference-core -> exec-graph` edge requires adding the `exec-graph` package to
`kernel/Cargo.lock` (cargo updated it transiently during `kernel-clippy`, then
it was restored), and the other non-workspace lockfiles
(`platform/{qemu-virt,alioth,android}/Cargo.lock`) will need the same entry
when next built.

### Implementation status: step 4 (remaining Llama op classes, HOST TESTED)

Resident Llama inference now executes entirely through prebuilt `exec_graph`
plans built once per `Session`: an embedding graph, a decode layer graph
(`MatVecFused` matmul groups) and a prefill layer graph (`MatMulPooled` matmul
groups), and a head graph (final `RmsNorm`, `QuantizeRowQ8_0` when needed, and
output projection). The new `NodeOp` payloads — `Embedding`, `RmsNorm`,
`QuantizeRowQ8_0`, `Rope`, `KvStore`, `AttentionHead` (F32/F16/Q8_0 KV),
`Axpy`, `SiluMul`, plus multi-output/group `MatMul` — are validated in
`Graph::build`; `LlamaEmbedExecutor`, `LlamaLayerExecutor` and
`LlamaHeadExecutor` implement `NodeExecutor` in `inference-core` and reuse the
existing kernels/pooled helpers (`matvec_fused`, `matmul_pooled`,
`attention_forward`, `store_kv_rows`, `rope_table`, `CpuExecutor`). The
resident direct dispatch sequence in `forward` and `Session::set_exec_graph_enabled`
are deleted; `prefill`/`decode` cancellation still calls `StepHook` before each
layer via the same layer loop. `backend-api` adds `OpKind::{Embedding, Rope,
KvStore}` with fields in `OpCounts`, counted `CpuExecutor::{attention_head_f16,
attention_head_q8}` and record-only counted methods `embedding`/`rope`/`kv_store`.
Qwen3.5 is untouched; the paged Llama driver remains the pre-existing direct
`matmul_weight` path in a separate `forward_paged` function (unchanged,
PENDING for graph migration).

Counts before/after on the synthetic Llama fixture (`N_LAYERS = 2`, F32
weights, 4-token prefill / 1-token decode; verified by the updated
`op_counters` assertions): existing E1 kinds are byte-for-byte unchanged;
only the newly counted kinds appear:

| op kind | prefill before | prefill after | decode before | decode after |
|---|---|---|---|---|
| `matmul` | 15 | 15 | 15 | 15 |
| `quantize_row_q8_0` | 0 | 0 | 0 | 0 |
| `rmsnorm` | 17 | 17 | 5 | 5 |
| `attention_head` | 16 | 16 | 4 | 4 |
| `axpy` | 4 | 4 | 4 | 4 |
| `silu_mul` | 8 | 8 | 2 | 2 |
| `embedding` (new) | 0 | 4 | 0 | 1 |
| `rope` (new) | 0 | 8 | 0 | 2 |
| `kv_store` (new) | 0 | 8 | 0 | 2 |
| **total** | **60** | **80** | **30** | **35** |

Qwen3.5 counters are unchanged (new fields stay 0).

Exact pre-step equivalence: a temporary `dump_logits` example was built from a
clean `git archive c037425` tree (Scalar, InlinePool) and from the current tree;
both wrote every logit bit (LE f32) + argmax token for each step. The files
were byte-identical (`cmp`) for `synthetic` (17-token prompt + 8 decodes, all
three KV types), `models/smollm2-135m-q4_0.gguf` (8-token prompt + 4 decodes,
all three KV types) and `models/stories15M-q4_0.gguf` (F32 and F16; Q8_0 is
rejected by the model's `head_dim` validation on both trees). The synthetic
goldens are embedded as hex constants in
`crates/inference-core/tests/op_counters.rs` (`synthetic_llama_all_kv_logits_match_pre_step_golden`).

Host test commands/results:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings   # clean
cargo test -p inference-core
# lib 44 passed/3 ignored; conversation 11; naive_reference 9;
# op_counters 3 (counts + exact pre-step golden all KV); q4_0x4_repack 4;
# qwen35_parity 4; thinking_history 1 — all passed
cargo test -p exec-graph                                 # 14 unit + zero_alloc passed
cargo test -p backend-api                                # 13 passed
cargo test --release -p platform-hosted --test parity --test engine_parity
# engine_parity 3 passed; parity 1 passed
cargo test -p platform-hosted --test zero_alloc
# zero_allocations_per_token passed (alloc_calls and live_bytes unchanged)
tools/ci/nostd.sh no-std-core                            # PASS
tools/ci/nostd.sh kernel-clippy                          # PASS
```

Release A/B (`bmllm run`, fixed prompt, `--workers 4`, greedy): pre-step
binary built from `c037425` copied to
`/private/var/folders/3g/nmsd2f393bd80hh8lthpfbkm0000gn/T/opencode/bmllm-prestep4`
alternated with the new graph binary, 6 runs each; token ids matched in every
run. `uptime` load averages were `9.51 13.60 13.81` before and `6.07 12.12
13.26` after — **load > 4**, so the medians are noisy and overlapping:

| model | command (both binaries) | direct median prefill/decode | graph median prefill/decode |
|---|---|---|---|
| `smollm2-135m-q4_0` | `bmllm run --model models/smollm2-135m-q4_0.gguf --prompt "Explain how a CPU executes instructions out of order." -n 64 --workers 4 --print-token-ids` | 873.28 / 323.57 tok/s | 813.64 / 351.71 tok/s |
| `stories15M-q4_0` | `bmllm run --model models/stories15M-q4_0.gguf --prompt "Once upon a time" -n 32 --workers 4 --print-token-ids` | 5032.25 / 2955.52 tok/s | 5314.95 / 2979.51 tok/s |

QEMU parity was **not run** because host load was well above the `< 2`
threshold. As in step 3, `kernel/Cargo.lock` was updated transiently by
`cargo clippy` and restored to respect ownership; the orchestrator will add
`exec-graph` to the non-workspace lockfiles at merge.

### Implementation status: step 6 (scheduler + explicit fallback, HOST TESTED)

`crates/exec-graph/src/scheduler.rs` implements the capability-aware
scheduler and cost model with `no_std` + `alloc` and no allocation in
execution:

* `BackendProfile` combines real `backend_api::Capabilities` with
  `BackendCosts` (offline per-op `OpTimingSample` averages as emitted by
  `TimingBackend`/`--op-profile` or backend-api counters, queue ns, cross-device
  sync ns, transfer ns/KiB), `BackendState` (`available`/`poisoned`), and
  `BackendResidency`; CPU profiles use `Capabilities::cpu_reference`/`cpu_simd`.
  `Scheduler::plan` checks op support, dtype activation masks, max dimension /
  batch / tensor bytes, host alignment and poison state, then chooses the
  cheapest measured backend (unmeasured costs are a large sentinel, never a
  fabricated throughput). Transfer bytes come from `TensorSpec::bytes` and
  host/device residency; sync is charged when a dependency crosses backends.
  `ThermalSnapshot::from_platform` reads `platform-api` `ThermalSensor`,
  `CpuFrequency` and `CpuTopology` read-only (no policy changes) and derates
  measured compute by the measured clock ratio.
* Placement is atomic per op: `PlacementPlan` stores one backend per node and
  `split_allowed` is false whenever transfer + sync is not strictly less than
  the measured compute saving, so an op is never split across devices when
  transfer dominates. A forced primary backend (`with_primary`) validates
  capability up front; a gap either returns a typed `CapabilityGap` under
  `FallbackPolicy::Disabled` or becomes an explicit CPU placement carrying the
  `FallbackReason`.
* `execute_planned` runs a plan with fixed-size `ExecutionState` plus a
  stack-local poison table. Runtime errors (`UnsupportedOp`,
  `UnsupportedDType`, `ExceedsLimit`, `HostAlignment`, `AdmissionRefused`,
  `SubmissionRejected`, `Timeout`, `Poisoned`, ...) map to `FallbackReason`;
  under `FallbackMode::PerOp` the node is run on the plan's CPU fallback and
  `backend-api::OpCounters::record_fallback(op, reason)` is incremented (never
  silent); under `FallbackMode::Disabled` it returns `FallbackDisabled` and
  counts no fallback. `max_wait_ticks` is passed as a hard bound to every
  scheduled call; timeout/poison events mark the backend poisoned for the
  remainder of the run (`BackendPoisoned` for later nodes); an optional
  cancellation closure stops before the next node. `ScheduleStats` records
  executed/placed/fallback nodes, bounded waits, timeouts and poison events.
* `backend-api` adds `FallbackReason` (10 stable reasons), `FallbackCounts`
  (`[op][reason]` snapshot with `get`/`op_total`/`reason_total`/`total`),
  `OpCounters::fallback_snapshot`/`record_fallback`/`reset_fallback`/`reset`
  coverage, and re-exports them.
* Real Session wiring: `LlamaGraphs::new` builds one CPU placement plan per
  prebuilt graph (one `BackendProfile::cpu_reference` candidate, unmeasured
  timings, `ThermalSnapshot::UNKNOWN`, `FallbackPolicy::DISABLED`), and the
  resident forward path runs every graph through `execute_planned` via a
  single-backend `ScheduledBackends` adapter over the existing
  `LlamaEmbedExecutor`/`LlamaLayerExecutor`/`LlamaHeadExecutor`. This is the
  CPU placement that already happened, with identical tokens/logits and no
  per-token allocation; paged/Qwen paths are unchanged. `Session` exposes
  `fallback_counts()`, `schedule_stats()` and `reset_scheduler_counters()`.
  `platform/hosted/src/main.rs` (edited only to satisfy the requested
  `--op-profile` reporting; outside X's Wave 4 list) prints
  `op-profile {phase} scheduler executed= placed= fallback= waits= timeouts= poison=`
  and per-reason fallback lines when `--op-profile` runs.

Evidence (host arm64 macOS):

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings   # clean
cargo test -p exec-graph -p backend-api -p inference-core
# backend-api 14 passed; exec-graph 22 unit tests + zero_alloc passed
# (zero_alloc now also covers repeated execute_planned calls: alloc_calls and
# live_bytes unchanged); inference-core lib 44/3 ignored, conversation 11,
# naive_reference 9, op_counters 4 (incl. scalar vs aarch64 identical token
# ids on synthetic Llama and Session scheduler placed==executed/fallback==0),
# q4_0x4_repack 4, qwen35_parity 4, thinking_history 1
cargo test --release -p platform-hosted --test parity --test engine_parity
# parity 1 passed; engine_parity 3 passed
cargo test -p platform-hosted --test zero_alloc                 # passed
cargo test --release -p exec-graph --test overhead -- --ignored --nocapture
# overhead: nodes=574 iterations=20000 execute_ns_per_node=4.92 execute_ns_per_run=2822.5 execute_elapsed_ms=56.450
# overhead: nodes=574 iterations=20000 planned_ns_per_node=4.20 planned_elapsed_ms=48.269
./target/release/bmllm run --model models/stories260K-f32.gguf --prompt "hi" -n 2 --workers 1 --op-profile --print-token-ids
# op-profile prefill scheduler executed=84 placed=84 fallback=0 waits=84 timeouts=0 poison=0
# op-profile decode scheduler executed=84 placed=84 fallback=0 waits=84 timeouts=0 poison=0
tools/ci/nostd.sh no-std-core                                  # PASS
tools/ci/nostd.sh kernel-clippy                                # PASS
```

Scheduler unit tests cover: synthetic cost-table decisions (measured faster
backend, unmeasured fallback to measured, cross-backend sync and transfer
penalties, thermal frequency derate, poisoned exclusion); `split_allowed`
transfer-dominated rejection; capability gaps for unsupported op/dtype/limit/
alignment/poisoned with explicit counted fallback and `Disabled` refusal;
runtime submission failure (`SubmissionRejected`), bounded-wait timeout
(`Timeout`, then `BackendPoisoned` for later nodes), poison events, and
cancellation before the next node; and a mock-accelerator executor double
proving fallback counters `(op, reason)` are exact and zero when disabled.
`kernel/Cargo.lock` was again updated transiently by `cargo clippy` and
restored for the orchestrator's lockfile update at merge.

### Implementation status: step 5 (Qwen3.5 graph, HOST TESTED)

The resident Qwen3.5 forward (`forward_batch`/`decode`, `verify_batch`
per-row `h_nextn`/argmax, hidden-row forward, snapshots and the MTP target
seams) now runs entirely through prebuilt `exec_graph` plans built once per
`Session` in `QwenGraphs` (`crates/inference-core/src/qwen35.rs`): an
embedding graph, a 20-node recurrent DeltaNet layer graph, a 22-node gated
attention layer graph, a final-norm head graph and a projection head graph.
Each plan is built with `Scheduler::plan` over a single CPU profile and
executed via `execute_planned` with the `CpuExecutor`'s `OpCounters` (plans are
never rebuilt per token; the fixed `ExecutionState` is reused). The old
resident direct dispatch sequence in `forward_batch_output` is deleted; the
paged path (`forward_paged_output`, still calling `matmul_weight` row tiles)
is kept separately and is **PENDING** for graph migration. MTP's own draft
path in `mtp.rs` is unchanged.

New `exec-graph` node payloads: `ConvSilu`, `L2Norm`, `DeltaNetStep`,
`HeadRmsNorm`, `GatedSilu`, `PartialRope`, `SigmoidMul`, with build-time
operand/alias validation. They execute the same kernels, pool-splitting
conditions and op order as the pre-step path: `MatMulPooled` for every
projection, pooled `delta_net_chunk` head groups and pooled `attention_chunk`
pairs (same `slots`/`work` thresholds), per-token conv+SiLU/L2 norms, per-head
RMSNorm (q/k/SSM) and per-head sigmoid/gated post-multiplies, partial NeoX
RoPE, and KV store/read for F32/F16/Q8_0. `backend-api` adds four record-only
kinds — `OpKind::{ConvSilu, L2Norm, GatedSilu, SigmoidMul}` — and matching
`OpCounts` fields/methods; `HeadRmsNorm` counts as `RmsNorm`, `PartialRope` as
`Rope`, `KvStore` as `KvStore`, attention as `AttentionHead`, recurrence as
`DeltaNetStep`.

Logical op counts (verified by
`qwen35::tests::synthetic_graph_op_counters_match_logical_model` and
`qwen35::tests::qwen35_real_model_graph_counters_match_logical_model`):
all pre-existing E1 kinds keep their exact pre-step counts. On the real
`qwen3.5-0.8b-q4_0.gguf` decode token the existing kinds are unchanged
(`matmul 151`, `quantize_row_q8_0 97`, `rmsnorm 397`, `attention_head 48`,
`delta_net_step 288`, `axpy 48`, `silu_mul 24` = 1053), and only the newly
counted kinds appear (`embedding 1`, `rope 6`, `kv_store 6`, `conv_silu 18`,
`l2_norm 576`, `gated_silu 288`, `sigmoid_mul 48` = 943; total 1996); a
4-token prefill chunk has existing 3753 and new 3772 (total 7525). On the
synthetic F32 fixture decode has existing 34 and new 12 counts, prefill
(3 tokens) existing 72 and new 36, with `quantize_row_q8_0 = 0` because F32
weights need no q8 staging.

Evidence run on the host (arm64 macOS; load average recorded below):

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings            # clean
cargo test -p backend-api -p exec-graph -p inference-core
# backend-api 14 passed; exec-graph 23 unit + zero_alloc passed (overhead ignored);
# inference-core lib 75 passed/6 ignored; conversation 11; naive_reference 9;
# op_counters 4; q4_0x4_repack 4; qwen35_parity 4; qwen35_zero_alloc 1;
# thinking_history 1 — all passed
cargo test --release -p inference-core --test qwen35_parity
# 4 passed (54.39s); default skips the absent f16 file and checks q4_0
QWEN35_PARITY_WEIGHTS=q4_0 cargo test --release -p inference-core --test qwen35_parity
# 4 passed (78.84s)
cargo test --release -p inference-core --lib qwen35::tests::qwen35_real_model_mtp_matches_plain_greedy_64_tokens -- --ignored --nocapture
# real_mtp total prompts=3 n_max=1..3 tokens_per_run=64 runs=9 identical=true
# drafted=438 accepted=334 verify_batches=237 replays=65 acceptance_pct=76.26
cargo test --release -p inference-core --lib qwen35::tests::qwen35_real_model_verify_batch_matches_sequential_decode -- --ignored --nocapture
# qwen35 verify batch: tokens=4 argmax=[198, 198, 6, 198] final_logits_bit_identical=true mtp_loaded=true
cargo test -p inference-core --test qwen35_zero_alloc
# synthetic_qwen35_decode_allocates_nothing passed (alloc_calls and live_bytes unchanged)
tools/ci/nostd.sh no-std-core                                     # PASS
tools/ci/nostd.sh kernel-clippy                                  # PASS
```

Byte-identical pre-step check: a temporary integration dumper (not
committed) was built in a detached worktree at `17060d0` and in the current
tree; both ran a 20-token prompt (chunked into 16+4) followed by 3 greedy
decodes on `models/qwen3.5-0.8b-q4_0.gguf` with F32, F16 and Q8_0 KV
(`Scalar`/`InlinePool`) and wrote every logit as LE f32 plus the argmax token.
Both files were exactly 11,919,476 bytes and `cmp` reported no difference;
token streams were `[772, 60, 198, 262]` for all three KV types.

Release A/B (`bmllm run`, fixed prompt `Explain how a CPU executes
instructions out of order.`, `-n 32 --workers 4 --print-token-ids`, greedy):
pre-step binary built from `17060d0` was copied to
`/private/var/folders/3g/nmsd2f393bd80hh8lthpfbkm0000gn/T/opencode/p20x-step5/bmllm-prestep5-17060d0`
and alternated with the new binary, 6 runs each. `uptime` load averages were
`3.18 4.82 5.26` before and `3.41 4.84 5.27` after (still above 2, so medians
have run-to-run noise); token ids matched between binaries in all 12 runs.

| model | command (both binaries) | pre-step median prefill/decode | step 5 median prefill/decode |
|---|---|---|---|
| `qwen3.5-0.8b-q4_0` | `bmllm run --model models/qwen3.5-0.8b-q4_0.gguf --prompt "Explain how a CPU executes instructions out of order." -n 32 --workers 4 --print-token-ids` | 363.14 / 133.73 tok/s (prefill 313.68–410.99; decode 130.24–144.60) | 376.25 / 135.61 tok/s (prefill 313.83–412.52; decode 127.08–145.18) |

The ranges overlap and the medians are within host noise; no regression
beyond noise was observed.

Step 5b wires `Session::schedule_stats` into the Qwen3.5 `execute_planned`
calls (prefill/decode, verify and hidden-row forward), so
`Session::schedule_stats()` covers Qwen3.5 like Llama. The synthetic
prefill+decode test asserts `placed == executed`, `fallback == 0` and
`executed > 0` per phase; `./target/release/bmllm run --model
models/qwen3.5-0.8b-q4_0.gguf --prompt "Explain how a CPU executes
instructions out of order." -n 8 --workers 4 --op-profile --print-token-ids`
prints `op-profile prefill scheduler executed=496 placed=496 fallback=0
waits=496 timeouts=0 poison=0` and `op-profile decode scheduler
executed=3472 placed=3472 fallback=0 waits=3472 timeouts=0 poison=0`;
token ids are unchanged.

## 1. Inventory of real ops per token

### 1.1 Model geometry (command-derived)

GGUF metadata read with `python3` (header parser over the two model files):

| field | SmolLM2-135M (`smollm2-135m-q4_0.gguf`) | Qwen3.5-0.8B (`qwen3.5-0.8b-q4_0.gguf`) |
|---|---|---|
| architecture | `llama` | `qwen35` |
| trunk layers | 30 | 24 (25 blocks minus 1 MTP/nextn; `block_count - nextn_predict_layers`) |
| `dim` | 576 | 1024 |
| `hidden_dim` | 1536 | 3584 |
| heads (`n_heads`) | 9 | 8 |
| KV heads (`n_kv_heads`) | 3 | 2 |
| `head_dim` | 64 (`key_length = value_length = 64`) | 256 (`key_length = value_length = 256`) |
| GQA group | 3 | 4 |
| attention KV dim (`n_kv_heads * head_dim`) | 192 | 512 |
| `rope_dims` | 64 (full) | 64 (partial of 256) |
| `rope_theta` | 100000.0 | 10000000.0 |
| `rms_eps` | 9.999999747378752e-06 | 9.999999974752427e-07 |
| `context_length` (model max) | 8192 | 262144; hosted CLI caps default at 4096 (`platform/hosted/src/main.rs:520`) |
| vocab | 49152 | 248320 |
| layer schedule | 30 Llama layers | 18 DeltaNet (`recurrent[i] = (i+1)%4 != 0`) + 6 full attention (layers 3,7,11,15,19,23) |
| SSM fields | — | `state_size=128`, `groups=16`, `v_heads=16`, `inner=2048`, `conv_kernel=4` |
| tied embeddings | no (separate `output.weight`) | yes (`tied_embeddings`; output uses `token_embd`) |
| quantisation in `*-q4_0.gguf` | Q4_0 weights (repacked in place to `Q4_0x4` by hosted CLI when DotProd is available; `platform/hosted/src/main.rs:270`) | Q4_0 weights (same repack path) |

Derived Qwen3.5 dimensions from those values: `key_dim = groups * state = 2048`,
`conv_channels = 2*key_dim + inner = 6144`, `qkvz_rows = conv_channels + inner = 8192`,
`q_full_rows = 2*n_heads*head_dim = 4096`, `attn_heads_dim = n_heads*head_dim = 2048`,
`kv_dim = n_kv_heads*head_dim = 512`.

Let `C` be the session `context_len` (`SessionOptions::context_len`). Attention
KV shapes below use `C`; hosted defaults to 4096 and tests often use 32.
For prefill, `c` is the chunk size (`PREFILL_BATCH = 16`, `crates/inference-core/src/lib.rs:1049`;
Qwen `BATCH = PREFILL_BATCH`, `qwen35.rs:553`); decode is `c = 1`.

### 1.2 Where each real op is dispatched today

Line numbers are at `a98d4da`. "Counted" means recorded in the E1
`OpCounters` through `CpuExecutor`; direct scalar helpers and kernel-internal
composition are **not** backend-api ops today (a gap the graph must close).

| op class / dtype + layout | inference dispatch site(s) | kernel / executor entry | counted? |
|---|---|---|---|
| **MatMul / matvec** (weight `F32`, `F16`, `Q4_0`, `Q8_0`, `Q4_0x4`; activations `F32` + optional Q8_0 row). In-place Q4_0 → Q4_0x4 repack changes layout only; `WeightMatrix.ty()` is `Q4_0x4` and backend-api `DType::Q4_0x4` preserves it (`crates/backend-api/src/capabilities.rs:78`). | Llama: Q/K/V at `lib.rs:1955` (fused decode) or `1965/1979/1993`; O at `2136`/`2139`; gate/up at `2182`/`2190`/`2204`; down at `2238`/`2241`; output at `2277`/`2287`. Qwen: `matmul_weight` at `qwen35.rs:996,1010,1059,1080,1094,1108,1208,1238,1252,1272,1302`. | `matmul_pooled` `lib.rs:1323` (inline `exec.matmul` `1345`; pooled `exec.record` `1376` + `kernel.matmul` `1390`); `matvec_fused` `lib.rs:1431` (serial `exec.matmul` `1450`; pooled record `1460` + `kernel.matmul` `1467`); `weights::matmul_weight` `weights.rs:159` (resident → `matmul_pooled` `178`; paged tile loop `229`); `CpuExecutor::matmul` `cpu_exec.rs:193`, `matvec` `cpu_exec.rs:179`; `compute::Backend::matmul` default loops `matvec` `crates/compute/src/lib.rs:341-372`; concrete kernels `backend-scalar` (`impl` line 82, matvec 87, matmul 198) and `backend-aarch64` (`impl` 97, matvec 112, matmul 246; Q4_0x4 arms 165/404; NEON Q4_0x4 kernels `neon.rs:2032,2080`). | yes (`OpKind::MatMul`; `MatVec` only via `CpuExecutor::matvec`, not called by Llama/Qwen forward today) |
| **quantize_row_q8_0** (`F32` → `Q8_0` bytes, 34 bytes / 32 values) | Llama `lib.rs:1938` (QKV input), `2125` (O input), `2169` (gate/up input), `2227` (down input), `2271` (output input). Qwen `quantize_rows` `qwen35.rs:2159` (`exec.quantize_row_q8_0` `2172`) called at `995,1058,1079,1200,1237,1271,1301`. | `CpuExecutor::quantize_row_q8_0` `cpu_exec.rs:208`; kernels `backend-scalar:153`, `backend-aarch64:183`. | yes (`OpKind::QuantizeRowQ8_0`) |
| **rmsnorm** (`F32` x, `F32` weight; in-place/out-of-place) | Llama: attn norm `lib.rs:1924`, FFN norm `2158`, output norm `2262`. Qwen: attn norm `980`, post-attn norm `1227`, output norm `1297`; attention per-head q norm `1495` (serial) / `1654` (pooled), k norm `1505` / `1665`; DeltaNet per-v-head norm `1880` (pooled gate) / `1965` (serial). | `CpuExecutor::rmsnorm` `cpu_exec.rs:215`; kernels `backend-scalar:157`, `backend-aarch64:195`. | yes (`OpKind::RmsNorm`) |
| **rope** (direct scalar; Llama interleaved pairs, Qwen NeoX first `rope_dims` of head) | Llama `rope_table` `lib.rs:1108`, `apply_rope_table` `1119`, called `2012-2026` (q `2014`, k `2021`). Qwen `rope_build_cache` `qwen35.rs:1438`, `apply_rope` `1452`, called serial `1515,1517,1524`, pooled `1673,1676,1679`. | none: plain loops inside `inference-core`, no `compute::Backend` op, no counter. | no |
| **attention_head, F32 KV** | Llama `attention_forward` `lib.rs:1240`; pooled `attention_pooled` `1164` (record `1193`, call through `L::attention_head` `1211`); serial record `1264`, call `1265`. Qwen `attention_chunk` `1584` (record `1697`, call `1720`), `attention_core` `1470` (record `1553`, call `1556`); selected at `qwen35.rs:1127`. | `KvLayout::attention_head` `lib.rs:794` → `backend.attention_head` `805`; `CpuExecutor::attention_head` `cpu_exec.rs:251`; `compute::Backend::attention_head` `crates/compute/src/lib.rs:478`. | yes (`OpKind::AttentionHead`, one per (token, head)) |
| **attention_head, F16 KV** | Same call sites with `KvStorage::F16`/`F16Layout`: Llama `2086/2097/2108`; Qwen `1152`. | `F16Layout::attention_head` `lib.rs:825` → `backend.attention_head_f16` `836`; trait method `crates/compute/src/lib.rs:380`; `backend-aarch64` `lib.rs:274`/`458`; `backend-scalar` `211`/`346`. Bypasses `CpuExecutor` (uses `exec.record` + `exec.kernel()`); `CpuExecutor` has no F16 method. | yes (recorded as generic `AttentionHead`) |
| **attention_head, Q8_0 KV** | Same with `Q8Layout`: Llama `2108`; Qwen `1177`. KV store quantises rows through `store_q8_0_row` `lib.rs:735`; `Q8Layout::store_slice` `850`; `Q8Layout::attention_head` `858` → `backend.attention_head_q8` `869`; trait method `compute/src/lib.rs:422`; `backend-aarch64:289/493`; `backend-scalar:241/385`. | same bypass of `CpuExecutor`. | yes (recorded as generic `AttentionHead`) |
| **KV store / conversion** (F32 copy, F16 convert, Q8_0 row quantise) | Llama `store_kv_rows` `lib.rs:1285` called `2036/2048/2060`; Qwen `L::store_slice` `qwen35.rs:1538,1540` (serial) and `1689,1691` (pooled). | `KvLayout::store_slice` `lib.rs:789/817/850`; direct loops, not a backend op or counter. | no |
| **delta_net_step** (Qwen3.5, per v head) | serial `delta_net_core` `qwen35.rs:1899` → `exec.delta_net_step` `1950`; pooled `delta_net_chunk` `1763` records `n*v_heads` at `1832` then `kernel.delta_net_step` `1854`. | `CpuExecutor::delta_net_step` `cpu_exec.rs:270`; `compute::Backend::delta_net_step` `compute/src/lib.rs:510` (default scalar `533`). | yes (`OpKind::DeltaNetStep`) |
| **conv** (causal depthwise conv1d + SiLU; Qwen3.5) | `conv_step` `qwen35.rs:1401`, `silu` `1369`, called pooled phase A `1820` and serial `1925`. | direct scalar loop, no backend op/counter. | no |
| **l2_norm** (Qwen3.5 q/k per SSM head) | `l2_norm_in_place` `qwen35.rs:1384`, called `1823,1827` (pooled) and `1931,1935` (serial). | direct scalar, no backend op/counter. | no |
| **silu_mul** (SwiGLU FFN, `gate = silu(gate)*up`) | Llama `lib.rs:2188` (decode fused path) and `2219` (prefill/per-token); Qwen `qwen35.rs:1268`. | `CpuExecutor::silu_mul` `cpu_exec.rs:243`; kernels `backend-scalar:191`, `backend-aarch64:235`. | yes (`OpKind::SiluMul`) |
| **softmax / dot** (primitives inside attention) | no direct inference-core call sites; composed inside `compute::Backend::attention_head` default (`compute/src/lib.rs:494-502`) or overridden per backend (F32/F16/Q8 kernels). | `CpuExecutor::softmax/dot` `cpu_exec.rs:222/229` have no inference callers; E1 explicitly does not count kernel-internal delegation. | no counts emitted (fields stay 0) |
| **axpy** (residual `x += xb`, alpha = 1.0) | Llama `lib.rs:2155` (post-attention, over `c*d`) and `2257` (FFN, over `c*d`). Qwen `qwen35.rs:1226` and `1288` (per token loop `ti`). | `CpuExecutor::axpy` `cpu_exec.rs:236`; kernels `backend-scalar:184`, `backend-aarch64:226`. | yes (`OpKind::Axpy`) |
| **embedding** (dequantise one weight row to F32) | Llama `lib.rs:1911`, Qwen `qwen35.rs:958` → `weights::dequantize_token_row` `weights.rs:108`; resident `WeightMatrix::dequantize_row` `weights.rs:121` / `compute/src/lib.rs:207`; paged `lease.matrix(0).dequantize_row` `weights.rs:145`. | direct `WeightRef`/`WeightMatrix`, no backend op/counter. | no |
| **output** (final norm + quantise + vocab projection) | Llama `lib.rs:2262` rmsnorm, `2271` quantise, `2277` fused matvec or `2287` matmul_weight (rows = vocab 49152, cols = 576). Qwen `qwen35.rs:1297` norm, `1301` quantise, `1302` matmul_weight (vocab 248320, cols 1024; tied with `token_embd`). | output projection is a `MatMul`/`MatVec` kernel; norm/quantise as above. | yes (MatMul + RmsNorm + Quantize; counted separately) |
| **other direct Qwen gates** | `sigmoid` `qwen35.rs:1364` at attention gate `1569/1743`; `softplus` `1374` at SSM gate `1852/1945`; gated norm `silu(z)` at `1887/1972`; `l2_norm`; `conv`. | direct scalar loops, no backend op/counter. | no |

Important gaps recorded here (addressed by §2):

1. `GraphOp`/`OpKind`/`CpuExecutor` cover 10 compute ops, but `attention_head`
   has no KV dtype field (`GraphOp::AttentionHead` takes only `TensorId`s), no
   `attention_head_f16/q8` method exists on `CpuExecutor`, and rope, KV
   store, embedding, conv+SiLU, L2 norm and the Qwen sigmoid/gated-SiLU/softplus
   gates have no node kind or counter at all. Qwen's SSM norm and output
   multiply are one logical `RmsNorm` call today (`exec.rmsnorm` at
   `qwen35.rs:1880/1965`) followed by a direct `silu(z)` product.
2. `CpuExecutor` records **logical** calls, not kernels: for example one
   `MatMul` per matrix per chunk (pooled or not) and one `AttentionHead` per
   `(token, head)` pair. The graph must preserve these counts exactly (E1
   `op_counters` tests) while adding timing/fallback data additively.
3. `AcceleratorBackend::submit_graph` allocates an `ExecutionReport` (`Vec`)
   and resolves `GraphIo` closures per submission (`crates/backend-api/src/fallback.rs:86`,
   `graph.rs:269`), so it cannot be the per-node hot path as-is; §2.5 adds an
   allocation-free execution path rather than wrapping these calls per token.

### 1.3 Per-token logical op counts and shapes (derived from §1.2)

Counts are for a **decode token** (`c = 1`, resident weights, all layers
quantised Q4_0/Q4_0x4 as in the provided `*-q4_0.gguf` files). For prefill
chunks of `c` tokens, matrix products are one `MatMul` call per matrix per
chunk (arithmetic tokens = `c`), while per-token ops loop over `c` tokens;
exceptions are noted.

#### SmolLM2-135M (Llama, 30 layers, decoded token)

| op | count / token | shapes / dtype |
|---|---|---|
| `MatMul` (logical) | 211 | per layer 7 matrices, all Q4_0 or Q4_0x4 layout, cols 576 or 1536, activations F32 + Q8_0 row: `attn_q` 576×576, `attn_k` 192×576, `attn_v` 192×576, `attn_output` 576×576, `ffn_gate` 1536×576, `ffn_up` 1536×576, `ffn_down` 576×1536`; ×30 = 210, plus `output` 49152×576 = 1. Decode uses fused Q/K/V (`lib.rs:1955`), fused gate/up (`2182`) and single-matrix fused O/down/output (`2136/2238/2277`): still one logical `MatMul` per matrix (`lib.rs:1460`). |
| `QuantizeRowQ8_0` | 121 | per layer rows of length `d = 576` ×3 (`lib.rs:1938,2125,2169`) and length `h = 1536` ×1 (`2227`): 4/layer ×30 = 120; plus final output row length 576 (`2271`) = 1. Row output bytes = `cols/32*34` (612 B for 576, 1632 B for 1536). |
| `RmsNorm` | 61 | per layer attn norm (576, eps) and FFN norm (576): 2/layer ×30 = 60; plus final output norm (576) = 1. Weight F32 length 576. |
| `AttentionHead` | 270 | 9 heads/layer ×30. Per call: q len 64 F32; K/V contiguous `kv_len × head_dim` over per-KV-head layout `[kv_heads=3][C][64]`; `kv_len = pos + 1` for decode at position `pos`; `head_dim = 64`; `scale = 1/8`; scores F32 len `kv_len`; out F32 len 64. KV dtype compile-time from `SessionOptions::kv_type`: F32, F16, or Q8_0 (blocked 34 B/32 values; `head_dim=64` is a multiple of 32). Each head is assigned to KV head `head / 3`. |
| `Axpy` | 60 | 2/layer ×30, alpha 1.0, slices of length `c*d` = 576 for decode (`c = 1`; `lib.rs:2155,2257`, called once per chunk over all `c` tokens). Decode: 60/token; prefill chunk: 60/chunk. |
| `SiluMul` | 30 | 1/layer ×30, length `h = 1536` (fused decode path `2188`, per-token loop `2219`). |
| `Embedding` (direct) | 1 | dequantise 1 row length 576 from weight 49152×576 Q4_0/Q4_0x4 (`lib.rs:1911`). |
| `RoPE` (direct) | 30 layers | per layer build table for 32 (cos,sin) pairs of 64 dims; apply to 9 q heads ×32 pairs and 3 k heads ×32 pairs (`lib.rs:2012-2026`). |
| KV store (direct) | 30 layers | per layer 3 KV heads ×2 (K,V) rows ×64 f32 values converted to cache dtype (`lib.rs:2036-2070`; Q8 uses `store_q8_0_row` per row 64 = 2 blocks). |
| `softmax` / `dot` | 0 counted | internal to the 270 `attention_head` calls (each head has `kv_len` dots, one softmax over `kv_len`, `kv_len` axpys inside the kernel; not separately counted by the E1 contract). |
| **total counted** | **753** | `211 MatMul + 121 Quantize + 61 RmsNorm + 270 AttentionHead + 60 Axpy + 30 SiluMul + 0 MatVec/Softmax/Dot` |

Llama prefill chunk of `c ≤ 16` tokens: `MatMul` 211/chunk (not per token;
each with `tokens = c`), `RmsNorm` `60*c + 1`, `QuantizeRowQ8_0` `120*c + 1`
(only last token's output logits are projected), `AttentionHead` `270*c`
(each at `kv_len = base_pos + t + 1`, pooled across `(token, head)` or serial),
`Axpy` `60`/chunk (over `c*d` each), `SiluMul` `30*c`, embedding `c` direct
rows, RoPE `30*c` layers. For `c = 1` this reduces to the decode counts above.

#### Qwen3.5-0.8B (24 trunk layers: 18 DeltaNet + 6 attention, decoded token)

| op | count / token | shapes / dtype |
|---|---|---|
| `MatMul` (logical) | 151 | Recurrent layer (×18): `attn_qkv_gate` 8192×1024, `ssm_beta_alpha` 32×1024, `ssm_out` 1024×2048, `ffn_gate` 3584×1024, `ffn_up` 3584×1024, `ffn_down` 1024×3584 = 6. Attention layer (×6): `attn_q` 4096×1024, `attn_k` 512×1024, `attn_v` 512×1024, `attn_output` 1024×2048, plus the same 3 FFN matrices = 7. Total 18×6 + 6×7 = 108 + 42 = 150, plus output `output.weight`/tied `token_embd` 248320×1024 = 1. All Q4_0/Q4_0x4 weights; activation F32 + Q8_0 rows (`quantize_rows`). Sources `qwen35.rs:996,1010,1059,1080,1094,1108,1208,1238,1252,1272,1302`. Note there is no fused matvec path on Qwen; decode uses `matmul_pooled` with tokens=1. |
| `QuantizeRowQ8_0` | 97 | Per layer 4 rows: input length 1024 before qkv/beta or q/k/v (`995`, `1079`), length 2048 (attn_heads_dim or inner) before attn_output/ssm_out (`1058`, `1200`), length 1024 before FFN gate/up (`1237`), length 3584 before FFN down (`1271`) = 4×24 = 96; plus final output row length 1024 (`1301`) = 1. |
| `RmsNorm` | 397 | Recurrent layer (×18): attn_norm 1024 (1), post-attention norm 1024 (1), `ssm_norm` 128 per v head (16) = 18/layer → 324. Attention layer (×6): attn_norm 1024 (1), post-attention norm 1024 (1), `attn_q_norm` 256 per head (8), `attn_k_norm` 256 per KV head (2) = 12/layer → 72. Final output norm 1024 (1). Total 324+72+1 = 397. All weight vectors F32; x lengths as stated. |
| `AttentionHead` | 48 | 6 attention layers ×8 heads. Per call: q len 256 F32; K/V per-KV-head `[kv_heads=2][C][256]`; `kv_len = pos + 1`; `head_dim = 256`; `scale = 1/16`; scores F32 len `kv_len`; out F32 len 256; KV dtype F32/F16/Q8_0 (`head_dim % 32 == 0`). After each head output a direct sigmoid gate multiplies by `sigmoid(raw gate half)` (`qwen35.rs:1569/1743`). |
| `DeltaNetStep` | 288 | 18 recurrent layers ×16 v heads. Per call: `state` 128×128 F32 = 16,384 elements (64 KiB); q/k/v length 128 F32; beta/gate scalars F32; `delta` len 128; out len 128. Recurrent state per recurrent layer = 16×16,384×4 = 1,048,576 B; ×18 = 18,874,368 B (matches `docs/phase20/memory-management.md` `recurrent-state=18874368` after repack). Pooled prefill records `n*v_heads` per chunk and runs per head group; decode n=1 runs `delta_net_core` serial. |
| `ConvSilu` (direct conv+SiLU) | 18 | Recurrent layer ×1 per token: depthwise causal conv width 4 over `conv_channels = 6144` channels (history 3 floats/channel, weights 4×6144 F32), then `silu` per channel; `conv_step` `qwen35.rs:1401`, calls `1820`/`1925`. Conv history per layer = 6144×3×4 = 73,728 B; ×18 = 1,327,104 B (matches doc `conv-history`). |
| `L2Norm` (direct) | 18 layers | Per recurrent layer: q and k groups 16 each of length 128 = 32 inline 128-element L2 norms (`qwen35.rs:1384`, calls `1823/1827/1931/1935`). |
| `Axpy` | 48 | 2/layer ×24: post-attention residual and FFN residual, length 1024 per token (`qwen35.rs:1226,1288`; inside per-token loop, so prefill also 48 per token). |
| `SiluMul` | 24 | FFN gate length `h = 3584` ×24 layers (`qwen35.rs:1268`). (DeltaNet conv SiLU and gated norm `silu(z)` are direct loops, not this op.) |
| `RoPE` (direct) | 6 layers | Only 6 attention layers; per token/token-chunk phase build table 32 pairs (`rope_dims=64`) and apply partial 64-dim rotation within 256-dim heads: q 8 heads, k 2 heads (`qwen35.rs:1515-1529`/`1673-1684`). |
| KV store (direct) | 6 layers | 2 KV heads ×2 (K,V) rows ×256 values per token per layer, converted to cache dtype (`qwen35.rs:1538-1541`/`1689-1691`); Q8_0 path quantises 8 blocks/row. |
| `Embedding` (direct) | 1 | dequantise row length 1024 from 248320×1024 token_embd (`qwen35.rs:958`); weight may be tied with output. |
| `softmax` / `dot` | 0 counted | internal to 48 `AttentionHead` calls. |
| **total counted** | **1053** | `151 MatMul + 97 Quantize + 397 RmsNorm + 48 AttentionHead + 288 DeltaNetStep + 48 Axpy + 24 SiluMul` (plus direct ops above not yet counted) |

Qwen3.5 prefill chunk of `c ≤ 16`: `MatMul` 151/chunk (batched `tokens = c`);
the per-layer counted ops are per token (loops over `c` inside each layer; the
pooled attention and DeltaNet paths preserve per-token/per-head counts), while
the final output `RmsNorm` and `QuantizeRowQ8_0` run once per chunk for the
last token. So per chunk: `RmsNorm = 396*c + 1`, `QuantizeRowQ8_0 = 96*c + 1`,
`AttentionHead = 48*c`, `DeltaNetStep = 288*c`, `Axpy = 48*c`,
`SiluMul = 24*c`; non-matmul total = `900*c + 2` and total counted =
`151 + 900*c + 2` (at `c = 1` = 1053). Weights are resident zero-copy in the
schema above; paged `matmul_weight` tiles (`weights.rs:207-234`) call
`matmul_pooled` per tile and pin rows through the provider.

## 2. Graph design that replaces direct dispatch

### 2.1 Crate boundary and shape of the change

New crate `crates/exec-graph` (`#![no_std]`, `extern crate alloc`,
`#![forbid(unsafe_code)]`). Dependencies: `backend-api`, `compute`,
`platform-api`, `telemetry` (no `inference-core` dependency, so there is no
cycle; `inference-core` will depend on `exec-graph` after review). No Android,
NDK or OpenUnifiedNPU dependency anywhere in it (contract 11).

The graph is the **only** path that decides which op runs next and where.
`inference-core` builds graphs once per `Session` and calls
`executor.forward(&mut graph_plan, ctx, ...)`; the old `exec.matmul`,
`matmul_pooled`, `matvec_fused`, `attention_forward`, `attention_chunk`,
`delta_net_chunk` call sequence in `forward`/`forward_batch` is removed as each
op class migrates, not wrapped. The node executors call the same
`compute::Backend` kernels with the same borrowed slices, row ranges, token
counts and order, so numerics and token ids stay identical; `CpuExecutor`
counted methods remain the leaf implementation for CPU nodes (with the
additive executor methods described in §2.2/§3).

### 2.2 Tensor, node and graph types

```rust
// Fixed-capacity identifiers; no allocation in execution.
pub struct TensorId(u32);   // index into Graph::tensors (arena slot table)
pub struct WeightId(u16);   // index into Model weight table / resident binding

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    RowMajor,          // f32 vector / q8 activation rows / plain GGML row-major weights
    KvHeadMajor,       // [kv_head][ctx][head_dim] contiguous per-head KV time sequence
    Q4_0x4Grouped,     // interleaved 4-row Q4_0 groups (WeightMatrix.ty() == Q4_0x4)
    Q8_0BlockedRow,    // GGML Q8_0 rows: f16 scale + i8[32] per 32 values
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Shape { pub dims: [u32; 4], pub rank: u8 } // effective max dims; runtime subset

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DType { F32, F16, Q4_0, Q8_0, Q4_0x4 } // reuse backend-api::DType

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Residency { HostBorrowed, HostOwned, Device { backend: u8, slot: u16 } }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TensorRole { Weight, Activation, State, Scratch, Output }

pub struct TensorSpec {
    pub id: TensorId, pub dtype: DType, pub layout: Layout,
    pub shape: Shape, pub role: TensorRole, pub residency: Residency,
    pub bytes: u64, pub align: Alignment, pub liveness: (u32, u32), // first/last node index
}
```

Weights are `Residency::HostBorrowed` zero-copy from the model (or a
`WeightRef::Paged` descriptor resolved per row tile; see step plan). Device
weights, if a future accelerator caches them, are a `Device` binding allocated
once with ledger admission; the graph never copies resident CPU weights for a
CPU placement.

Runtime variability (`c` tokens, `pos`, `want_logits`, per-token kv lengths) is
passed as a small `Copy` `ForwardCtx` and is **not** baked into nodes, so one
graph per model/session is built at `Session::new` (after weights are bound):

```rust
pub struct ForwardCtx<'a> {
    pub tokens: &'a [u32],       // c in 1..=BATCH
    pub base_pos: usize,
    pub want_logits: bool,
    pub limits: Limits,          // bounded wait ticks, admission budget, fallback policy
}
```

Node kinds are exactly the real ops in §1 (plus the existing primitive
`Dot`/`Softmax` only when an attention lowering is selected; see below):

```rust
pub enum NodeOp {
    EmbeddingDequant { weight: WeightId, out: TensorId },                  // 1 row per token
    MatMul { weight: WeightId, rows: u32, cols: u32, weight_dtype: DType,
             layout: Layout, tokens: Dynamic /*1/c*/, q8: Option<TensorId>,
             out: TensorId },                                               // covers matvec tokens=1 & output
    QuantizeRowQ8_0 { x: TensorId, out: TensorId },                         // per-token rows via repeat
    RmsNorm { x: TensorId, weight: TensorId, out: TensorId,
              eps_bits: u32, repeat: Repeat },
    Rope { x: TensorId, pos: DynamicPos, rotary_dim: u16,
           head_dim: u16, theta_scale_bits: u32, heads: u8, repeat: Repeat },
    KvStore { src: TensorId, kv: TensorId, pos: DynamicPos,
              kv_dtype: KvDType, kv_heads: u8, head_dim: u16 },
    AttentionHead { q: TensorId, k: TensorId, v: TensorId,
                    scores: TensorId, out: TensorId, gate: Option<TensorId>,
                    kv_dtype: KvDType, heads: u8, kv_heads: u8, head_dim: u16,
                    scale_bits: u32 },                                     // composite over (tokens,heads)
    DeltaNetStep { state: TensorId, q: TensorId, k: TensorId, v: TensorId,
                   delta: TensorId, out: TensorId, beta_bits: u32,
                   gate_bits: u32, heads: u8, state_size: u16 },
    ConvSilu { proj: TensorId, history: TensorId, weights: TensorId,
               out: TensorId, channels: u16, kernel: u8 },
    L2Norm { x: TensorId, groups: u8, group_size: u16, eps_bits: u32 },
    SiluMul { gate: TensorId, up: TensorId },                              // in-place gate
    GatedSilu { norm: TensorId, z: TensorId, out: TensorId },              // Qwen gated ssm norm post
    SigmoidMul { gate: TensorId, input: TensorId, out: TensorId },         // Qwen attention gate
    Axpy { alpha_bits: u32, x: TensorId, y: TensorId },                    // in-place y += a*x
    // Primitive lowerings used only when a backend advertises Dot/Softmax/Axpy
    // but not AttentionHead; never emitted in the default CPU graph.
    Dot { a: TensorId, b: TensorId, out: TensorId },
    Softmax { x: TensorId, out: TensorId },
}

pub struct Node {
    pub op: NodeOp,
    pub kind: NodeKind,        // dense index for counters/capabilities
    pub layer: u16,            // StepHook boundary / diagnostics
    pub inputs: [TensorId; 4], // fixed operand list (unused entries = NONE)
    pub outputs: [TensorId; 4],
    pub flags: NodeFlags,      // in-place state write, boundary, fusion group, placement epoch
}

pub struct Graph {
    pub nodes: Box<[Node]>,          // topological order
    pub edges: Box<[Edge]>,          // (producer node, consumer node, tensor) CSR
    pub tensors: Box<[TensorSpec]>,  // arena slots incl. KV/state/scratch
    pub fusion: Box<[FusionGroup]>,  // CPU coalesced matmul/fused-matvec metadata
    pub layer_starts: Box<[u32]>,    // first node of each layer for StepHook
    pub build_memory: MemoryLedger,  // admitted plan snapshot
}
```

`Repeat`/`Dynamic` describe per-token and per-head loops that are today loops
inside `rmsnorm`, `quantize_rows`, attention and DeltaNet (so one node can
cover all tokens of a layer while preserving per-token call order and E1
counter increments). The CPU node executor for `MatMul` preserves
`matmul_pooled`/`matvec_fused` behaviour through `FusionGroup` metadata built
once (static conditions: `c = 1`, resident weights, shared activation, up to
4 matrices, common row-group chunking), so the first migration step can
replace the direct calls without changing pool dispatch or arithmetic order.
`AttentionHead`/`DeltaNetStep` keep the existing pooled/serial selection and
record one counter per logical `(token, head)` / `(token, v_head)` exactly as
today; `AttentionHead::gate` fuses the Qwen sigmoid gate post-pass inside the
node (serial loop over head outputs, same arithmetic as `qwen35.rs:1569`),
with an optional lowering to `SigmoidMul` for backends that support attention
but not gated attention.

Aliasing rules are explicit and checked at build: ordinary ops are
out-of-place (no tensor appears as both input and output); declared in-place
ops are `DeltaNetStep.state`, `SiluMul.gate`, `Axpy.y`, `GatedSilu` (writes
only `out`), `RmsNorm` (out-of-place into scratch) and `KvStore.kv` (writes
`pos` slice only). The build fails with a typed error on any undeclared alias
or shape mismatch; no aliasing is created with `unsafe`.

### 2.3 Buffer ownership, lifetimes and arena

All persistent/scratch bytes remain owned by `Session` exactly as
`SessionPlan` describes (`Session::plan`: Llama 48 buffers, Granite MoE 49,
Qwen3.5 63 including MTP-loaded; `kv_cache`, `recurrent_state`,
`conv_history`, `scratch.*`). Since step 7 (commit 3092803) the prebuilt
graphs, placement plans and `ExecutionState` are listed too, as named Scratch
buffers, so KV admission and the model-store estimator count them: 22,576 B
for SmolLM2-135M and 24,748 B for Qwen3.5-0.8B. Exactness is tested against a
counting allocator (`crates/model-store/tests/plan_alloc.rs`). The graph does
not duplicate the session buffers:

* `TensorSpec.liveness` is computed at build from first producer to last
  consumer; scratch arena slots in `Graph` reference fixed offsets within
  those planned `Vec`s (or dedicated arena buffers allocated once when a
  device backend owns them). Lifetime of a scratch slot ends at its last node;
  the scheduler's dependency/fence table forbids launching a later writer
  into a slot until every earlier reader/writer fence has completed.
* **Host weights** are borrowed with lifetime `'m` from `Model`/GGUF
  (zero-copy `WeightRef::Resident`); the graph holds `WeightId`s, and the
  per-forward binding table resolves them to `&WeightMatrix`. No weight copy
  is made for CPU nodes. Paged weights carry `WeightRef::Paged` descriptors
  and a row-tile lease per admitted execution (see admission below).
* **Host activations/state/KV** are borrowed with lifetime `'s` from
  `SessionState` for one forward; the binding table hands out disjoint
  immutable/mutable slices to node executors without `unsafe` (the existing
  `Scratch` destructuring is the template; in the graph the borrow splitter
  is validated against `TensorSpec` slots at build and each node receives only
  its declared inputs/outputs). Host buffers must not alias an output of the
  same node except the declared in-place cases above.
* **Device-owned buffers** are `TensorHandle`s with slot+generation, allocated
  once via `AcceleratorBackend::allocate` at graph activation (not per token),
  never freed while a fence referencing them is pending. Inputs bound from
  host memory must remain valid until the submission fence completes; for an
  asynchronous backend the scheduler copies host inputs into device buffers
  or waits on the fence before the host borrow ends (and before reusing a
  scratch slot). Outputs read by host nodes are read only after their fence
  completes. A host-visible binding table is fixed-capacity; a stale/freed
  handle is a typed `BackendError::InvalidHandle`, never a silent miss.

**Op-level memory admission (reuses `telemetry::memory`).** At build, every
new allocation—scratch slot if not already in `SessionPlan`, device buffer,
transfer staging, paged tile lease—is emitted into a `MemoryPlan` with
`bytes`, `align`, `category` (`Weights`/`RepackedWeights` already counted;
new graph buffers use `Scratch`, `BackendBuffers`, `Temporary`, etc.) and is
checked with `MemoryLedger::admit` (including `largest_free_block` and
`budget` headroom; `admit_contiguous` for ordered plans) before any
allocation. Refusal increments `admission_refusals` and returns a typed
out-of-budget error before the forward starts. During execution, the only
admission events are paged row-tile leases: before `pin_rows` the tile's
bytes (weight rows + any device transfer buffer) are admitted against the
ledger's `Temporary`/`BackendBuffers` headroom and `largest_free_block`; the
bytes are added to the ledger while pinned and subtracted on lease drop;
refusal maps to the existing paged-budget error. The resident CPU path
allocates/admit nothing per token (all plan checks happened at build).

### 2.4 Dependencies, fences, bounded sync, cancellation and failure

* **Dependencies.** `Graph::edges` is the static dataflow DAG in topological
  order. Execution state has fixed arrays `remaining_deps: [u16; MAX_NODES]`,
  `ready: [u32; MAX_NODES]` (ring/stack), `node_state: [NodeState; MAX_NODES]`;
  no heap queue. A node becomes ready when all inputs' producer nodes have
  completed (or their fences reached `Complete`). Same-backend ordered queues
  may be used when a backend advertises ordered execution; the conservative
  default records an explicit dependency on the last submission touching each
  input tensor. `MAX_NODES` is at least 2048 (Llama full graph at 19 nodes/layer
  is ~574; Qwen ~700–900 depending on head-node granularity), checked at build.
* **Fences.** Every accepted `submit_*` yields a `FenceId` and sticky
  `FenceState` (`sync.rs:24-67`: `Pending`, `Complete`, `Failed(error)`).
  Readiness of a consumer on another backend waits on the producer fence;
  a host consumer of device output waits before reading. A node's fence and
  error are stored in a fixed `inflight: [Option<(FenceId, NodeIdx)>; MAX_INFLIGHT]`
  table; fences are never reused within a boot.
* **Bounded sync.** Every `wait` uses `Timeout::ticks(ctx.limits.max_wait_ticks)`,
  never `u64::MAX` in loops. `Timeout` from `wait` means *still pending*: the
  scheduler returns a typed timeout error (or, if the caller supplied a
  deadline, stops scheduling and drains only within the remaining bounded
  budget). A `Poisoned` backend is marked unusable for the rest of the
  session; no work is sent to it, and every op that would have targeted it is
  either failed or explicitly CPU-fallback-counted with reason `Poisoned`.
  A synchronous CPU backend returns an already-`Complete` fence and incurs no
  wait cost.
* **Cancellation reuses `StepHook`.** The graph is built with a layer tag on
  every node; `layer_starts` gives the first node per layer. Before scheduling
  the first not-yet-started node of layer `l`, the executor calls
  `hook.between_layers(l)` exactly once, in layer order (the same frequency
  and point as today's `forward`/`forward_batch` calls at `lib.rs:1920`,
  `qwen35.rs:975`; prefill calls per layer of the chunk). `false` returns
  `Cancelled` with the same semantics as today: Llama does not commit the
  current token/chunk position (stale KV slots are overwritten by the retry);
  Qwen3.5's `Session::forward_qwen35` resets the session to position 0 because
  DeltaNet state cannot rewind (`lib.rs:1850-1857`). Because an
  already-submitted async node may still write, cancellation first marks no
  new nodes ready and waits for in-flight submissions with a bounded timeout
  before returning so scratch buffers are not reused while referenced; if a
  drain times out, the error is reported as timeout/poison rather than reusing
  the buffer. No new hook trait is introduced.
* **Failure propagation.** Any node error (validation, admission, backend
  rejection, failed fence, timeout, poisoned) is recorded with `(node index,
  op kind, layer, backend, cause)` in a fixed `GraphError`; scheduling stops,
  already in-flight submissions are drained with bounded waits (their errors
  are attached, never dropped), and the error is returned to `inference-core`
  to map to `InferenceError` (mapping reviewed below; existing error variants
  stay). A failed fence is sticky; later fences on that backend are not
  corrupted unless the backend reports `Poisoned`. Cancelled/failed turns
  never commit `pos` past the interrupted unit.
* **Explicit fallback (contract 12).** Capability/limit checks happen before
  placement and again before submission. If a node's placed backend rejects
  it (unsupported op/dtype/shape, `ExceedsLimit`, invalid handle, submission
  error) and `FallbackPolicy` allows CPU execution, the scheduler runs the CPU
  node and records a fallback with a reason; otherwise it returns the error.
  The additive `backend-api` accounting adds a fixed
  `fallback_counts: [[AtomicU64; FallbackReason::COUNT]; OpKind::COUNT]` (or a
  separate `FallbackCounters` snapshot inside the same API) with
  `FallbackReason { UnsupportedOp, UnsupportedDType, ExceedsLimit,
  HostAlignment, DeviceBufferUnavailable, AdmissionRefused, BackendPoisoned,
  SubmissionRejected, NumericalRefusal }` and a `FallbackSnapshot` accessor on
  `Session`/`CpuAdapter`. `ExecutionReport`/`OpDisposition::CpuFallback` stays
  for the offline graph API; the hot path updates atomics directly (no `Vec`).
  A silent CPU fallback is a test failure: tests inject an unsupported op or
  disabled capability and assert both the count and the reason incremented and
  the output remained correct.

### 2.5 `no_std` + alloc and zero allocation per token (proof)

* `exec-graph` is `#![no_std]` with `extern crate alloc` allowed only in the
  build module (`InitPlan`/`Graph::build`); `#![forbid(unsafe_code)]`.
  Execution types use fixed arrays and borrowed slices only:
  `ExecutionState` is allocated once with the session (boxed arrays for
  `remaining_deps`, `ready`, `node_state`, `inflight`, placement decisions,
  timing/fallback snapshots); `ForwardCtx` is `Copy`; node outputs are borrowed
  slices into the planned arenas. There is no `Vec`, `Box`, `String`,
  `format!`, `collect`, `try_reserve`, or closure allocation in the execution
  path. The existing `AcceleratorBackend::submit_graph`/`GraphIo` API is **not**
  called per node in the hot path because it allocates `ExecutionReport`;
  `backend-api` gains an additive allocation-free submission method
  (`submit_op_into`/`submit_graph_into` taking a caller-owned fixed report
  buffer, or a node-executor trait implemented by `CpuAdapter` and future
  accelerators) after API review. CPU nodes call the same borrowed
  `compute::Backend` kernels via `CpuExecutor`, recording counters atomically
  on the dispatch thread (no allocation, no copy).
* **Proof obligation.** `platform/hosted/tests/zero_alloc.rs` currently checks
  `live_bytes` only and `CountingAlloc` also exposes `alloc_calls()`
  (`crates/benchmark/src/alloc_counter.rs:34`). The graph test must assert
  *both* `alloc_calls()` and `live_bytes()` are unchanged across
  `prefill` + repeated `decode` after warm-up for resident Llama and Qwen3.5
  (using a real or synthetic model available in CI, plus the existing
  `models/stories260K-f32.gguf` case). Because `alloc_calls` counts transient
  alloc+free pairs, it catches any hidden `Vec` or report allocation that a
  live-byte test would miss. A debug-only counter in the execution module
  (cfg(test), no production cost) plus code review of no-alloc execution
  modules backs this up. Thread-pool warm-up and any lazy one-time allocations
  must happen at session build, never during `prefill`/`decode`.
  The host zero-alloc test file is outside X's ownership list; orchestrator
  should either let X add the `alloc_calls` assertion/exec-graph test hook or
  add the corresponding test in `crates/exec-graph` tests.

## 3. Scheduler: capability-aware placement and cost model

### 3.1 Capability-aware placement

Each candidate backend is described by `backend-api::Capabilities`
(`capabilities.rs:138-201`) plus runtime state:

* supported op mask, weight dtypes, activation dtypes, **attention KV dtypes**
  (new additive `Capabilities::kv_dtypes: u32` / `supports_kv(DType)` because
  the current mask cannot express F16 KV; `cpu_reference` sets all dtypes),
  `max_tensor_bytes`, `max_dim`, `max_batch_tokens`, `max_graph_ops`,
  `accepts_whole_graph`, `asynchronous`, `supports_device_buffers`,
  `host_alignment`, `total_memory_bytes`;
* current state: ready/poisoned, backend kind (`CpuReference`, `CpuSimd`,
  `Accelerator`), ownership of weights (host-resident zero-copy vs device
  cached vs needs upload), residual device memory after ledger admission;
* runtime hints: `platform-api::ThermalSensor::read_millicelsius()` (None =
  unknown) and `CpuFrequency` / `CpuTopology` from the platform; the scheduler
  **reads** thermal/frequency state only and never changes thermal policy
  (kernel thermal guard remains owner of policy). If the caller's thermal
  guard is in cooldown/emergency it cancels via `StepHook`/error; the scheduler
  uses mild derating only from measured current frequency or a caller-supplied
  thermal hint, never from assumed SoC tables.

A node is eligible for backend `b` only if `b` advertises the node's op kind,
weight/activation/KV dtypes, shape limits (`rows`, `cols`, `head_dim`,
`kv_len`, `tokens`), memory admission can succeed for any new device buffer,
and the backend is not poisoned. Placement is computed once at session build
(and at explicit re-placement epochs, e.g. when a thermal/availability event
changes the candidate set, never per token unless the caller opts in). For
CPU-only systems the default preferred backend is the one passed by the
existing `&dyn Backend` (e.g. `Aarch64` on arm64, `Scalar` otherwise), so the
default placement is exactly today's backend order.

### 3.2 Cost model with inputs we can actually measure

Cost per `(node, backend)` in nanoseconds:

```
cost(node, b) = compute_ns(op, shape, dtype, b) * thermal_scale(b)
              + transfer_ns(required_inputs_from_other_backends, b)
              + weight_upload_ns(if not still resident on b)
              + queue_overhead_ns(b)
              + memory_pressure_penalty(b)
sync_boundary   = max(0, wait estimate) when an edge crosses backends
placement(graph) = argmin over per-node backend choices of sum(cost) + cross-device sync
```

Inputs and where they come from (no hardcoded throughput constants):

| input | measurement source | status today |
|---|---|---|
| per-op compute time per `(backend, OpKind, dtype, shape class)` | `compute::timing::TimingBackend` (existing per-op ns + calls; hosted `--op-profile` `platform/hosted/src/main.rs:342`, bare-metal `perf_probe.rs:450`) and E1 `OpCounters` per-op call counts (`cpu_exec.rs:82`). For online use, add additive per-op ns accumulators to backend-api (`OpCounters::record_ns`/`OpTimings` sampled on the dispatch thread from platform clock, updated per logical op; double-read clock cost is accounted in overhead measurement). | counts exist (E1); per-op ns exist offline via `TimingBackend`; online ns accumulators are additive PENDING approval. If a `(backend, op, shape)` entry is unmeasured, its cost is unknown and the scheduler does not claim a speedup: it keeps the default/resident placement and records `PlacementReason::Unmeasured`. No invented ns constants. |
| transfer bytes | exact tensor byte sizes from `TensorSpec`/`WeightRef::len_bytes` (`weights.rs:68`) for weights and `shape * dtype bytes` for activations; KV cache bytes per dtype | computable now |
| effective transfer bandwidth / latency | measured host↔device copy timing per backend pair (none today: no accelerator adapter in owned crates; OpenUnifiedNPU PENDING under E4/U) | PENDING; mock tests inject controlled costs and are labelled synthetic, not speed claims |
| queue / dispatch overhead | measured per-op `op-profile` "other"/submit wall minus kernel sums, or clock around `submit_op` -> immediate fence for backends; existing pool `inline_work_threshold` (`platform-api:134`) already governs CPU fork-join overhead | CPU path measured via existing profile runs; accelerator queue overhead PENDING. Used as a real cost so tiny ops stay on the low-overhead backend. |
| residency | graph `Residency`/weight cache table and exact ledger live bytes; host-resident weights have zero copy cost for CPU placement; device placement adds upload bytes unless already cached and admitted | structural, exact |
| thermal / frequency state | `platform_api::ThermalSensor::read_millicelsius()` (optional, `None` = unknown), `CpuFrequency::current_khz`, `CpuTopology`; kernel thermal guard state can be passed as a read-only hint. Only the scheduler's `thermal_scale` uses it (derate when measured frequency is below max or guard reports throttle); no policy change, no assumed constants for unknown sensors. | platform APIs exist; actual on-device derating measurement PENDING (owner device window) |

Cost table update policy: timing entries are EWMA per shape bucket, updated
from measured production/profile runs, never from assumed FLOPs/clock tables;
the scheduler can be fed a `CostSnapshot` captured from a previous
`--op-profile`/perf run today, and online ns accumulators later. Placement
recompute is explicit/bounded (session start, or a re-placement epoch when
availability changes) so its cost is not per token.

**Placement rule for splitting.** A node is one atomic scheduling unit: the
scheduler never splits one op's rows, heads, or token batch across different
devices. If a future row/head split across devices is proposed, it is allowed
only when measured `compute_saved_ns > transfer_ns_of_split_operands_and_partials
+ sync_ns` (using the same measured transfer/queue entries), and never when
transfer dominates; otherwise the split is rejected and recorded as a
`SplitRejectedTransferDominated` placement decision. Parallelism within a CPU
node stays in the existing `WorkerPool` data-parallel kernels on one CPU
backend (not a cross-device split). This makes the "never split one op across
devices when transfer dominates" rule an invariant of v1 (atomic nodes) rather
than a heuristic.

**Fallback reporting (contract 12).** Placement itself is not a fallback. If a
node placed on `b` is executed anywhere else (capability/limit mismatch,
admission refusal, poisoned/unavailable, submission rejected), the additive
`FallbackCounters` in `backend-api::OpCounters` increments
`fallback[op][reason]` and the session exposes `fallback_snapshot()`; the
`FallbackPolicy` still governs whether CPU fallback is permitted (disabled →
typed error). The report includes both totals and per-reason counts; tests
assert no silent fallback and that every non-placement execution has a
non-zero reason.

### 3.3 What is testable now vs PENDING

HOST TESTED / testable now (after review of steps below):

* **Scalar vs Aarch64 placement on host CPU backends.** Both implement
  `compute::Backend` with the same `Capabilities::cpu_reference` shape
  (aarch64 is `CpuSimd` in the scheduler descriptor). On the arm64 host a
  graph can place nodes on `Scalar` vs `Aarch64` using measured per-op
  timings from `TimingBackend`/cost snapshot; tests verify capability checks,
  placement choice under injected cost tables, and that both placements
  produce the existing parity token vectors (per-backend tolerances apply;
  first-step bit-identical gate is direct-vs-graph on the **same** backend).
  Aarch64's internal feature fallback to scalar remains inside
  `backend-aarch64` (not a scheduler fallback) and is reported as before.
* **Mock accelerator.** `crates/exec-graph` tests use a local test double
  implementing the graph node executor / `AcceleratorBackend` capability set
  with controllable latency cost entries, `Pending` fences, timeout,
  `Failed`, `Poisoned`, rejected ops/dtypes/shape limits, and transfer cost
  accounting. It proves placement picks the mock only for measured-cheaper
  supported nodes, that cross-device edges account exact transfer bytes,
  bounded waits return `Timeout` without spinning, sticky failure/poison
  propagation works, cancellation drains before buffer reuse, and every
  fallback increments the right op+reason. If U's `backends/mock-accel`
  lands, X can use it instead of duplicating a double after that crate's API
  is agreed (ownership: U).
* **CPU-only default path.** A/B against the current direct path on the same
  host binary: identical token ids (existing Llama/Qwen parity vectors),
  identical `Session::op_counters()` logical counts (E1 `op_counters` tests),
  no allocation per token (`CountingAlloc::alloc_calls` delta 0), and
  scheduler overhead within the §4 budget. Cancellation with `CancelFlag` and
  failure propagation with the mock are host tests.

PENDING (no measured claim possible in this tree):

* Real accelerator placement and transfer/queue measurements for
  OpenUnifiedNPU/GPU/DSP (E4/U owns the Android-hosted adapter; no Android
  dependency may enter `no_std` crates — contract 11). The scheduler exposes
  the capability hooks and mock-tested path only.
* Asynchronous device fence timing, device memory admission under a real
  limited allocator, and thermal/frequency derating on physical Alioth
  (owner-approved device window required, otherwise PENDING) or QEMU.
* Cross-device op splitting (deliberately disallowed in v1) and heterogeneous
  throughput claims; any speed claim needs a measured A/B per contract 13.
* Paged-weight graph execution timings/leases on device.

## 4. Migration plan (small steps)

Every production step ends with `cargo fmt --all`,
`cargo clippy --workspace --all-targets -- -D warnings`, tests for touched
crates, and a commit. Step 1 (this document) touches only
`docs/phase20/execution-graph.md`. Workspace manifests needed to add the crate
(`Cargo.toml` member/dependency and `crates/inference-core/Cargo.toml`) are
outside X's ownership list: orchestrator approval/change required before
step 2 lands.

| step | scope | files touched (X-owned after review) | gate / proof |
|---|---|---|---|
| 1 (this commit) | design only | `docs/phase20/execution-graph.md` | review by orchestrator; no code |
| 2 | `crates/exec-graph` skeleton + graph IR (`TensorSpec`, `Node`, `Graph::build`, static deps/liveness, `MemoryPlan` admission using `telemetry::memory`) + fixed `ExecutionState` + CPU node executor over existing kernels + additive backend-api pieces (`OpCounters` timing/fallback arrays, `Capabilities::kv_dtypes`, allocation-free node submission, `attention_head_f16/q8` executor methods, KV dtype in new node types) | new `crates/exec-graph/src/*`; `crates/backend-api/src/{cpu_exec,capabilities,fallback,graph,scalar_adapter}.rs` (additive); workspace manifest changes by orchestrator | unit tests: build/validation/alias rejection/dep ordering/admission refusal; counting-allocator `alloc_calls`/`live_bytes` zero delta for a synthetic graph forward; existing backend-api tests stay green; clippy/fmt |
| 3 (**first production step: one op class**) | route **MatMul/matvec matrix projections only** (Llama Q/K/V/O/gate/up/down/output, including fused decode groups and Q4_0x4 layout; Qwen matmul class right after Llama) through graph nodes; all other ops stay on the old path for this step; no graph rebuild per token; `crate::FusionGroup` reproduces `matmul_pooled`/`matvec_fused` pool splits exactly | `crates/exec-graph/src/*`; `crates/inference-core/src/{lib.rs,weights.rs}` matmul dispatch sites only; `crates/inference-core/Cargo.toml` if approved | **bit-identical outputs**: direct vs graph exact logits/tokens on synthetic models + parity vectors (`cargo test -p inference-core --test qwen35_parity` with `QWEN35_PARITY_WEIGHTS=q4_0`, `platform-hosted` parity tests) ; **no measurable slowdown** A/B release `bmllm run` same model/prompt/workers alternating direct/graph 10 runs, decode/prefill tok/s within run-to-run noise and per-node overhead ≤ budget below; zero-alloc `platform-hosted --test zero_alloc`; E1 `op_counters` counts identical; record command + numbers in doc/commit |
| 4 | Llama remaining op classes through graph: `EmbeddingDequant`, `RmsNorm`, `QuantizeRowQ8_0`, `Rope`, `KvStore`, `AttentionHead` F32/F16/Q8 KV, `SiluMul`, `Axpy`; delete direct dispatch sequence in Llama `forward` | `crates/exec-graph/src/*`; `crates/inference-core/src/{lib.rs}` dispatch | parity all KV types where vectors exist, token ids unchanged; E1 counters unchanged; zero-alloc alloc_calls delta 0; A/B no regression |
| 5 | Qwen3.5 graph: recurrent (`qkv_gate`, `beta_alpha`, `ConvSilu`, `L2Norm`, `DeltaNetStep` per heads, `RmsNorm`, `GatedSilu`, `ssm_out`) and attention (`q/k/v/out`, partial `Rope`, KV store, gated `AttentionHead`, norms) + FFN; delete direct batches in `forward_batch` | `crates/exec-graph/src/*`; `crates/inference-core/src/qwen35.rs` dispatch sites | Qwen parity vectors token-identical (`QWEN35_PARITY_WEIGHTS=q4_0`), `op_counters` counts equal to 1053/token for decode model, zero-alloc, cancellation/reset semantics tests, A/B no regression |
| 6 | scheduler cost model + capability placement (Scalar vs Aarch64 tested, mock accelerator tests), explicit fallback `OpCounters` + reason reporting, bounded wait/timeout/poison/failure/cancel tests, timing snapshot plumbing (`--op-profile` input; online sampling only if overhead budget holds) | `crates/exec-graph/src/scheduler*.rs` (+ tests); additive `crates/backend-api/src/{cpu_exec,fallback}.rs`; `crates/inference-core` session counter accessor for fallback report if needed | placement/fallback unit+integration tests; no silent fallback test; `op_counters` totals unchanged; mock async timeout/poison tests; scalar vs aarch64 parity tokens; overhead budget measurement; no device speed claims |
| 7 (future / PENDING) | paged-weight row-tile leases as graph node bindings (admission per tile), real OpenUnifiedNPU/accelerator adapter integration via U, device-window measurements | exec-graph binding seam + orchestrator-coordinated files | PENDING until adapter lands/device window approved; existing paged resident-vs-paged token identical tests remain green in the meantime; paged path explicitly tracked as not-yet-graph |

### Risks, per-token overhead budget and its measurement

* **Per-token overhead budget: ≤ 50 ns per node on aarch64 hosted, and total
  scheduler overhead ≤ 1% of decode wall time (strictly below run-to-run
  noise).** This is a gate to measure, not a claimed measurement. For scale:
  the derived Llama graph has ~574 nodes (19 nodes/layer ×30 + embedding +
  final norm/quant/output); 50 ns × 574 = 28,700 ns = 28.7 µs/token. The E1
  design doc records a hosted arm64 release decode rate of 248.80 tok/s best
  of 4 runs (`docs/phase20/backend-integration.md:212-217`, command
  `./target/release/bmllm run --model models/smollm2-135m-q4_0.gguf --prompt
  "Explain how a CPU executes instructions out of order." -n 64 --workers 4
  --print-token-ids`; not re-measured in this design step), i.e. ~4.019 ms/token,
  so 28.7 µs is ~0.71% of that reference. Qwen's 1,053 logical ops at 50 ns
  = 52.7 µs/token against the same doc's 37.48 tok/s (~26.68 ms/token)
  reference (~0.20%). The budget is deliberately conservative enough to be
  below host noise and is a hard gate for steps 3–6.
  **How it will be measured:** (a) a release microbenchmark in `exec-graph`
  runs the full dependency/fence/placement scheduler over a null backend
  (every node no-op, no kernel work) and reports `elapsed_ns / executed_nodes`
  using the platform clock; pass requires ≤50 ns/node; (b) end-to-end A/B on
  the *same* release binary with direct and graph builds alternating 10+
  runs of the documented `bmllm run` command (Llama and Qwen) comparing
  decode/prefill tok/s medians and `--op-profile` `other ms`; pass requires
  medians within run-to-run noise and no statistically visible regression;
  (c) if scheduler timing counters are ever enabled on-line, clock-read cost
  is included in the budget or sampling is disabled by default. Any figure
  recorded comes from these commands with their output.
* **Bit-identical regression risk** from splitting fused matvecs, reordering
  ops, or changing pool splits: mitigated by same-backend/same-kernel/same
  slice order, static `FusionGroup` preserving `matvec_fused` conditions,
  exact logit/token equality tests in step 3/4/5 and existing parity vectors;
  never change tolerance gates.
* **Counter drift risk** vs E1 semantics (logical ops per dispatch thread,
  no worker atomics, no internal delegation counting): preserve counts in
  node executors; keep `op_counters` tests; add explicit tests for new direct
  ops (they get additive OpKind/counters only after review; until then they
  remain direct and documented, or are counted once per logical node with a
  documented new kind — no silent double counting).
* **Zero-allocation risk** from `GraphIo` closures, `ExecutionReport` vectors,
  `format!`, lazy pool init, or paged provider leases: fixed arrays and
  borrowed bindings in execution, allocation-free backend-api submission API,
  `CountingAlloc::alloc_calls` + `live_bytes` tests, thread-pool warm-up before
  measurement; any lazy provider allocation is admitted/built at session start
  or documented as a PENDING paged step.
* **Lifetime/aliasing and async hazard**: no `unsafe`, build-time alias check,
  declared in-place ops only, host borrows outlive synchronous submissions,
  async backends copy or scheduler waits bounded before borrow end/scratch
  reuse; cancellation drains in-flight fences before reset/return. Compile
  fails on lifetime mistakes rather than silent reuse.
* **Memory admission risk**: build-time `MemoryPlan` uses actual `SessionPlan`
  sizes and `MemoryLedger::admit` (budget + largest free block); device/paged
  tiles admitted before lease, refusal typed; no per-token allocation fallback.
* **`no_std`/no-Android/feature risk**: `#![no_std]`, no Android deps in
  `exec-graph` or bare-metal crates (contract 11), `tools/ci/nostd.sh` stages
  and `cargo clippy`/`fmt`; Android adapter stays behind feature in
  `platform/android` (U).
* **Cancellation/recurrent-state risk**: keep `StepHook` call points and
  Qwen reset-to-0 semantics; host tests cancel at layer 0/1 for both
  architectures and assert position/state invariants.
* **Thermal-policy risk**: scheduler only reads sensor/frequency/guard state;
  no writes to cpufreq/thermal policy; unknown sensor is unknown, never
  guessed.
* **Shared-file ownership risk**: root `Cargo.toml`, `Cargo.lock`,
  `crates/inference-core/Cargo.toml`, `platform/hosted/tests/zero_alloc.rs`
  and other orchestrator-owned workspace files are not in X's Wave 4 list;
  the required changes are requested below rather than made by X.

## 5. Open questions for the orchestrator

1. **Workspace manifests**: may X (or will the orchestrator) add
   `crates/exec-graph` to root `Cargo.toml` members/workspace dependencies and
   add the `exec-graph.workspace = true` line to `crates/inference-core/Cargo.toml`
   before step 2? Also `Cargo.lock` will change with the new crate edge.
2. **Additive backend-api interface approval**: confirm adding
   `Capabilities::kv_dtypes`/`supports_kv`, `OpKind` variants for the real
   uncounted direct ops (`Embedding`, `Rope`, `KvStore`, `ConvSilu`, `L2Norm`,
   `GatedSilu`, `SigmoidMul`; or a documented subset), `CpuExecutor`
   `attention_head_f16/q8` counted methods, allocation-free
   `submit_graph_into`/node-executor APIs, additive per-op timing fields and
   `FallbackCounters` with the `FallbackReason` list. These are additive to
   `backend-api` but exhaustive `OpKind` matches in workspace crates may need
   updating (e.g. `OpCounts`, tests); confirm scope/ownership of those
   mechanical edits.
3. **Error mapping**: should node execution failures map onto existing
   `InferenceError` variants (e.g. `Model(GgufError::InvalidConfig(...))`) or is
   an additive `InferenceError::Execution(...)`/`Backend(...)` variant approved
   for frontends? The design keeps existing variants until answered.
4. **Zero-allocation proof test**: `platform/hosted/tests/zero_alloc.rs` is not
   in X's ownership list; approve X adding the `alloc_calls` assertion and/or
   an exec-graph zero-alloc integration test (and whether a synthetic Qwen3.5
   model fixture should be built in tests rather than requiring the 447 MB
   model).
5. **Paged-weight scope**: confirm the paged `matmul_weight` row-tile path
   stays on its existing driver until step 7 (explicitly PENDING, not silently
   wrapped), and that step 3's "one op class" is Llama MatMul first with Qwen
   MatMul immediately after; or should Qwen be included in step 3?
6. **Mock accelerator ownership**: use U's `backends/mock-accel` once landed
   or keep an `exec-graph`-local test double until then; confirm no shared
   crate edits conflict.
7. **Timing/placement cadence**: confirm online per-op ns accumulators in
   `backend-api::OpCounters` are acceptable (atomic add per logical op plus
   two clock reads) or whether placement should consume only offline
   `--op-profile`/`TimingBackend` snapshots to protect the per-token overhead
   budget. The design supports offline snapshot first and online sampling only
   if the measured overhead gate passes.
