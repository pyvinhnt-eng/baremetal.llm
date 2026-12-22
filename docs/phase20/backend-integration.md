# CPU execution through backend-api (20E E1) — design

Status: implemented in E1 steps 2-4 (see "Implementation status" below).
Owner: E (`crates/backend-api`, `crates/inference-core/src/{lib,qwen35,math,kbench}.rs`,
`crates/compute` additive, this doc). Contract: frozen Wave 2 contract 6.

## Current state and gaps
`backend-api` already has `AcceleratorBackend` and `CpuAdapter<B: compute::Backend>`
(`scalar_adapter.rs`), which translates every graph op 1:1 into the matching
`compute::Backend` call (`crates/backend-api/src/scalar_adapter.rs:115-324`).
Inference does not use it: `inference-core` calls `&dyn compute::Backend`
directly. Gaps for E1:
- `compute::Backend::delta_net_step` (Qwen3.5) has no `OpKind`/`GraphOp`/
  `execute_scalar_op` counterpart; the Phase 18 "1:1" claim has drifted.
- `submit_graph`/`submit_op` allocate an `ExecutionReport` (`Vec`) and resolve
  symbolic `TensorId`s through `&mut dyn GraphIo` closures; unsuitable per op
  in the zero-allocation inference hot path.
- No per-op execution counters exist.
- `compute::GgmlType::Q4_0x4` (repacked weights, B1/B2) fits a borrowed
  `WeightMatrix`, but `DType::from_ggml` folds it to `Q4_0`, losing the layout
  in graph ops.

## (a) Proposed Rust interfaces
New module `crates/backend-api/src/cpu_exec.rs`, re-exported from `lib.rs`,
plus additive `OpKind::DeltaNetStep` and `GraphOp::DeltaNetStep` (with
`scalar_adapter::execute_scalar_op` translation and validation). The direct
path borrows `WeightMatrix`, so `Q4_0x4` keeps its layout. Everything stays
`#![no_std]` + `#![forbid(unsafe_code)]`, no allocation.
```rust
/// Snapshot type; one field per OpKind (10 after DeltaNetStep).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpCounts { pub matvec: u64, pub matmul: u64, pub quantize_row_q8_0: u64,
    pub rmsnorm: u64, pub softmax: u64, pub dot: u64, pub axpy: u64,
    pub silu_mul: u64, pub attention_head: u64, pub delta_net_step: u64 }
impl OpCounts { pub fn get(&self, op: OpKind) -> u64; pub fn total(&self) -> u64; }

/// Shared, allocation-free counters (`Sync`; worker tasks update directly).
#[derive(Debug, Default)]
pub struct OpCounters { /* [AtomicU64; OpKind::COUNT] */ }
impl OpCounters {
    pub const fn new() -> Self;
    pub fn snapshot(&self) -> OpCounts; // relaxed loads
    pub fn reset(&self);                // relaxed stores of 0
    fn record(&self, op: OpKind);       // fetch_add(1, Ordering::Relaxed)
}

/// Synchronous CPU executor: borrowed backend/weights/activations, host-owned
/// outputs; same signatures and panic-on-mismatch contract as compute::Backend
/// (no duplicate validation, no copies, no allocation).
#[derive(Debug)]
pub struct CpuExecutor<'a, B: Backend + ?Sized> { backend: &'a B, counters: &'a OpCounters }
impl<'a, B: Backend + ?Sized> CpuExecutor<'a, B> {
    pub fn new(backend: &'a B, counters: &'a OpCounters) -> Self;
    pub fn counters(&self) -> &OpCounters;
    pub fn matvec(&self, w: &WeightMatrix<'_>, x: &Activation<'_>, rows: Range<usize>, out: &mut [f32]);
    pub fn matmul(&self, w: &WeightMatrix<'_>, x: &[f32], xq: Option<&[u8]>, tokens: usize, rows: Range<usize>, out: &mut [f32]);
    pub fn quantize_row_q8_0(&self, x: &[f32], out: &mut [u8]);
    pub fn rmsnorm(&self, out: &mut [f32], x: &[f32], weight: &[f32], eps: f32);
    pub fn softmax(&self, x: &mut [f32]); pub fn dot(&self, a: &[f32], b: &[f32]) -> f32;
    pub fn axpy(&self, a: f32, x: &[f32], y: &mut [f32]);
    pub fn silu_mul(&self, gate: &mut [f32], up: &[f32]);
    pub fn attention_head(&self, q: &[f32], k: &[f32], v: &[f32], kv_len: usize, head_dim: usize,
        scale: f32, scores: &mut [f32], out: &mut [f32]);
    pub fn delta_net_step(&self, state: &mut [f32], q: &[f32], k: &[f32], v: &[f32],
        beta: f32, gate: f32, delta: &mut [f32], out: &mut [f32]);
}
```
Each method is `#[inline]`: `self.counters.record(OpKind::X); self.backend.x(args)`
with the exact same slices/ranges/parameters as today. `B = dyn Backend` works
as `CpuExecutor<'_, dyn Backend>` because `dyn Backend: Backend`; concrete
`Scalar`/`Aarch64` monomorphizes without extra dispatch. `CpuAdapter` gains an
internal `OpCounters` with `counters()`/`reset_counters()`, recording each
executed graph/fallback op too.

## (b) Counters: semantics, exposure, reset
- One relaxed `AtomicU64::fetch_add` per `CpuExecutor` call (never per
  row/element). Internal kernel delegation (`attention_head` calling
  `dot`/`softmax`/`axpy`, `matmul` calling `matvec` for one token) is not
  counted separately.
- Decision 4 (orchestrator review): count **logical** ops once at the dispatch
  site and never update counters inside pool worker tasks. `matmul_pooled`,
  `attention_pooled` and `matvec_fused` record on the dispatch thread via
  `CpuExecutor::record` before `pool.run`/`run_chunked`, and worker tasks call
  the uncounted `CpuExecutor::kernel()` methods. Loads are `Relaxed`.
- `Session` owns `counters: OpCounters` and exposes additive
  `pub fn op_counters(&self) -> OpCounts` and `pub fn reset_op_counters(&mut self)`.
  Reset is explicit, never automatic per forward. Cancelled forwards count ops
  executed before cancellation.
- `kbench` uses a stack-local `OpCounters`; `CpuAdapter` callers use
  `adapter.counters().snapshot()` / `reset()`.

## (c) Inference-core call sites and changes
`Session::prefill`/`decode` keep their public `&dyn Backend` signatures, so
`kernel/` and `platform/` callers are unchanged. Each forward creates
`let exec = CpuExecutor::new(backend, &counters);` (split `self` fields first)
and passes `&CpuExecutor<'_, dyn Backend>` to helpers. Call sites by op (current line numbers):

| op | `lib.rs` (Llama) | `qwen35.rs` | `kbench.rs` |
|---|---|---|---|
| `matvec` | — (`matvec_fused` uses `matmul`, tokens=1) | — | 51 |
| `matmul` | 635, 660 (`matmul_pooled`); 716, 728 (`matvec_fused`) | via `matmul_pooled` at 642, 653, 698, 718, 729, 740, 779, 806, 817, 834, 861 | 53, 138 |
| `quantize_row_q8_0` | 1108, 1257, 1303, 1356, 1402 | via `quantize_rows` 1402 from 641, 697, 717, 771, 805, 833, 860 | 40, 131 |
| `rmsnorm` | 1094, 1292, 1393 | 626, 795, 856, 1051, 1061, 1199 | — |
| `softmax`, `dot` | — | — | — |
| `axpy` | 1289, 1388 | 794, 847 | — |
| `silu_mul` | 1323, 1348 | 830 | — |
| `attention_head` | 583 (pooled), 1238 (serial) | 1109 | — |
| `delta_net_step` | — | 1184 | — |

Changes: `attention_pooled`, `matmul_pooled`, `matvec_fused` (`lib.rs`) and
`forward_batch`, `attention_core`, `delta_net_core`, `quantize_rows` (`qwen35.rs`)
take `&CpuExecutor<'_, dyn Backend>`; every `backend.<op>(` becomes `exec.<op>(`.
Test-only `attention_layer`/`delta_net_layer` (qwen35 1216-1384) get the same
mechanical update; direct kernel tests calling `Scalar.<op>` stay. `math.rs` has no
Backend call sites.

**Ownership note:** `crates/inference-core/Cargo.toml` is outside E's Wave 2
file list and needs `backend-api.workspace = true` (no cycle:
inference-core -> backend-api -> compute/backend-scalar). Orchestrator should
add that line or approve E editing it; no other manifests change.
`backend-api` needs no dependency on `backend-aarch64`; the executor is generic.

## (d) Bit-identical numerics and performance
- Same kernels, arguments and order: identical `WeightMatrix` borrowed from
  GGUF bytes (zero copy, including `Q4_0x4`), activation/Q8 buffers, row ranges
  and pool splits; no arithmetic or reordering. Counter update is side-effect
  only; existing parity vectors must yield identical token ids.
- No new inner-loop dynamic dispatch: there is already one `&dyn Backend` virtual
  call per op; the executor adds no second call for `B = dyn Backend` (none when
  monomorphized). AArch64 still dispatches NEON/dotprod once per kernel. If
  measurement later justifies static dispatch, the generic executor already
  accepts concrete `B` without public API changes.
- No copy, allocation, `unsafe`, or `GraphIo`/`ExecutionReport` in the hot path;
  `platform/hosted/tests/zero_alloc.rs` must stay green. Cost is one relaxed
  atomic add per op (~hundreds per token), measured before/after on host
  (hosted `bmllm run`, same model/prompt/workers, alternating order) and
  re-measured by the orchestrator; record command and numbers.
- Planned evidence: backend-api bit-exact tests of `CpuExecutor` vs direct
  `compute::Backend` (all dtypes incl `Q4_0x4`, all ops, scalar + aarch64),
  counter/reset tests, existing inference-core/hosted parity tests, zero-alloc
  test, before/after throughput table.

## (e) Step plan (small commits)
1. (this step) `docs/phase20/backend-integration.md` only; orchestrator review.
2. `backend-api`: add `cpu_exec.rs` (`OpCounts`, `OpCounters`, `CpuExecutor`),
   `OpKind::DeltaNetStep`/`GraphOp::DeltaNetStep` + scalar adapter arm, counters
   on `CpuAdapter`, unit tests (parity bits, counters, reset, no allocation).
3. `inference-core` Llama path + `Session` counters API (and the one-line
   `Cargo.toml` dependency): route `lib.rs` helpers/forward through `CpuExecutor`,
   add counter/bit-identical parity tests, update zero-alloc.
4. `inference-core` Qwen3.5 + `kbench`: route `qwen35.rs`/`kbench.rs` through
   `CpuExecutor`, add Qwen3.5 counter/parity tests, host before/after throughput
   measurement with command and numbers recorded.

Open questions for review: (1) `crates/inference-core/Cargo.toml` edit above;
(2) add `DType::Q4_0x4` for graph-op consistency (not required by the direct
executor, which borrows `WeightMatrix`)?; (3) confirm `Session` counter methods
and `OpCounts` named-field layout.

## Implementation status (E1 steps 2-4)

- `crates/backend-api/src/cpu_exec.rs` (commit 9e9b4c9): `OpCounts`,
  `OpCounters`, `CpuExecutor` with counted methods, `record(OpKind)` and
  uncounted `kernel()`; `OpKind::DeltaNetStep`/`GraphOp::DeltaNetStep` and
  `CpuAdapter` counters. Unit tests cover bit-exact parity with the scalar and
  aarch64 backends for every op/dtype (including `Q4_0x4`), counter/reset
  semantics, and allocation-free use.
- Llama path (`crates/inference-core/src/lib.rs`, commit ece38c1): `Session`
  owns `counters: OpCounters` and exposes `op_counters()` / `reset_op_counters()`.
  `forward` builds one `CpuExecutor` per forward; `rmsnorm`, `quantize_row_q8_0`,
  `attention_head`, `axpy`, `silu_mul` use counted executor calls.
  `matmul_pooled` and `matvec_fused` record one logical `MatMul` per matrix at
  the dispatch site and call `kernel().matmul` inside pool tasks;
  `attention_pooled` records one logical `AttentionHead` per (token, head) pair
  on the dispatch thread and calls `kernel().attention_head` inside pool tasks.
  Serial/inline fallbacks call counted methods directly, so logical counts do
  not depend on whether the pool ran the work.
- Qwen3.5 path (`crates/inference-core/src/qwen35.rs`, with `lib.rs`
  `forward_qwen35`): `forward_batch`, `attention_core`, `delta_net_core` and
  `quantize_rows` take `&CpuExecutor<'_, dyn Backend + '_>`; `rmsnorm`, `axpy`,
  `silu_mul`, `attention_head`, `delta_net_step` and `quantize_row_q8_0` are
  counted executor calls, and all `matmul_pooled` projections go through the
  same dispatch-site counting as Llama. Session counters therefore cover both
  architectures. (Private helpers use `dyn Backend + '_` because
  `&dyn Backend` parameters are non-`'static` trait objects.)
- `kbench` (`crates/inference-core/src/kbench.rs`): `run` and `hot_matmul`
  call kernels through a `CpuExecutor` with a stack-local `OpCounters` that is
  discarded after the benchmark.
- Counter semantics: one relaxed atomic increment per logical op, issued by
  the calling/dispatch thread only; no atomics in pool worker tasks; internal
  kernel delegation (e.g. attention composing dot/softmax/axpy, single-token
  matmul delegating to matvec) is not counted separately. Reset is explicit
  (`Session::reset_op_counters`), never automatic per forward; cancelled
  forwards keep counts of ops executed before cancellation.
- `crates/inference-core/Cargo.toml` gained the approved
  `backend-api.workspace = true` line; `Cargo.lock` records the edge. No other
  manifest changes.

Evidence commands (all run on the host, arm64 macOS):

- `cargo clippy --workspace --all-targets -- -D warnings` — clean.
- `cargo test -p inference-core` — unit tests 25 passed (1 ignored),
  `conversation` 7, `naive_reference` 8, `op_counters` 2 (Llama synthetic and
  Qwen3.5 smollm/qwen3.5-0.8b prefill+decode positive counts and reset),
  `q4_0x4_repack` 4, `qwen35_parity` 4 — all passed.
- `QWEN35_PARITY_WEIGHTS=q4_0 cargo test --release -p inference-core --test qwen35_parity`
  — 4 passed (real-model parity vectors unchanged).
- `cargo test -p platform-hosted --test parity --test engine_parity --test attention_pooled_parity`
  — all passed (Llama parity unchanged).
- `cargo test -p platform-hosted --test zero_alloc` — passed
  (`zero_allocations_per_token`).
- Throughput command (branch `p20/e` release binary, 4 runs, Llama):
  `cargo build --release -p platform-hosted` and
  `./target/release/bmllm run --model models/smollm2-135m-q4_0.gguf --prompt "Explain how a CPU executes instructions out of order." -n 64 --workers 4 --print-token-ids`
  produced identical token ids in all 4 runs; prefill 775.22 / 576.86 / 742.37
  / 391.71 tok/s, decode 248.80 / 220.38 / 140.59 / 80.80 tok/s (orchestrator
  re-measures `phase20` baseline).
- Qwen3.5 command (branch `p20/e` release binary, 2 runs):
  `./target/release/bmllm run --model models/qwen3.5-0.8b-q4_0.gguf --prompt "Explain how a CPU executes instructions out of order." -n 32 --workers 4 --print-token-ids`
  produced identical ids
  `[271, 248068, 271, 248069, 271, 13962, 17346, 20858, 198, 32, 13540, 49703, 10895, 680, 314, 1906, 1521, 279, 2972, 16759, 27980, 332, 321, 2972, 9082, 17120, 332, 59789, 421, 795, 1902, 381]`
  on both runs; prefill 82.99 and 115.76 tok/s, decode 35.70 and 37.48 tok/s.
