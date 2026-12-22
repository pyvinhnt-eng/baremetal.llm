# Phase 21 workstream X, step X1: accelerator dispatch design

Status: **design only, no production code changed**. This step edits only this
document. No build or test command is claimed for this step: every runtime,
fallback, timeout, allocation and hardware test below is **NOT TESTED** /
**PENDING** until its implementation step lands.

Repositories and revisions inspected:

* baremetal.llm: worktree at `df9050b005a7230c9a4bf866ad6b79b44b82c791`
  (`git rev-parse HEAD`); paths below are relative to this worktree.
* OpenUnifiedNPU (OUNPU): read-only checkout at
  `$OUNPU_REPO`, commit `0f99771`
  (`git -C ... rev-parse --short HEAD`); never edited. Its relevant facts are
  cited through the already-audited Phase 21 documents
  (`docs/phase21/android-adapter.md`, `docs/phase21/native-cpu.md`) and through
  `OUNPU:<path>:<line>` references.

Evidence tags follow C21-8: SOURCE VERIFIED,
HOST TESTED, EMULATED, PHYSICAL VERIFIED, PENDING; results PASS / FAIL /
SKIPPED / BLOCKED / NOT TESTED. All statements about existing code in §1 are
SOURCE VERIFIED from the cited lines. All design choices in §2 are design
proposals, not claims about implemented behaviour.

Contracts in force: C21-1..10, in particular
C21-5, C21-6, and
Phase 20 contracts 1-13, in particular contract
12 explicit fallback.

## 1. Current flow (SOURCE VERIFIED)

### 1.1 Graph construction and templates

The execution graph crate is `no_std + alloc`, `forbid(unsafe_code)` and does
not depend on `inference-core` (`crates/exec-graph/src/lib.rs:1-15`). Its node
payloads are the enum `NodeOp` (`crates/exec-graph/src/node.rs:255-295`).
Projection nodes use `NodeOp::MatMul(MatMulOp)` (`node.rs:30-77,259-260`);
`MatMulOp` carries up to four weight binding slots, row counts, `cols`, and
`MatMulMode::{MatVecFused, MatMulPooled}` (`node.rs:15-37`). The node's
operand convention is fixed: `inputs[0]` is F32 `x`, `inputs[1]` is the optional
Q8_0 activation tensor, `outputs[0]` is F32 `out`, and weights are resolved
through the executor's weight bindings (`node.rs:25-29`; constructor
`node.rs:386-401`). Weight matrices are **not** graph tensors, so a `MatMulOp`
does not contain a weight dtype (`node.rs:30-37`).

Llama-family templates are built once per session: embedding, decode layer,
prefill layer and head (`crates/inference-core/src/lib.rs:1565-1776,
1776-1820,2050-2145`). The layer template's matmul nodes are the fused Q/K/V
node (`weights [0,1,2]`), the output projection (`[3]`), the fused gate/up
node (`[4,5]`) and the down projection (`[6]`), in decode
`MatVecFused`/`MatMulPooled` modes (`lib.rs:1620-1770`). The head has a
single-matrix output projection node (`lib.rs:1776-1825`). `LlamaGraphs` holds
the four `Graph`s, four `PlacementPlan`s and one fixed-size `ExecutionState`
(`lib.rs:2150-2189`). Qwen3.5 has five templates — embedding, recurrent layer,
attention layer, head norm, head projection — and `QwenGraphs` with the same
shape (`crates/inference-core/src/qwen35.rs:721-736,777-1436,1448-1543`).
Qwen3.5 recurrent-layer nodes include `ConvSilu`, `L2Norm`, `DeltaNetStep`,
`GatedSilu` and matmuls (`qwen35.rs:899-945`); attention-layer nodes include
`PartialRope`, `KvStore`, `AttentionHead`, `SigmoidMul`, `Axpy`, `SiluMul`
and matmuls (`qwen35.rs:1051-1320`); recurrent state is `DeltaNetStep` and
causal-conv history (`qwen35.rs:2423`, `qwen35.rs:4972-5150`).

Template tensor declarations are shallow: `graph_tensor` sets
`Residency::HostBorrowed`, `bytes: 0`, `align: Alignment::F32`,
`mem_category: None` (`lib.rs:1524-1535`; Qwen analogue
`qwen35.rs:699-717`). `Graph::build` is the real sink; `ShapeGraph` is the
allocation-free counting sink used by `Session::plan`
(`lib.rs:1438-1470,1499-1518`; `Session::plan` `lib.rs:3737-3752`). Both sinks
share the same template builders, so plan and construction cannot drift
(`lib.rs:1440-1444`). `Graph::build` validates tensor ids, shapes, operand
rules, alias/in-place rules, read-only weights, dependency order and writes
hazard edges/liveness (`crates/exec-graph/src/graph.rs:593-620`,
`graph.rs:286-591`, `graph.rs:630-760`). It also runs op-level memory
admission through a caller-supplied ledger when tensors declare a
`mem_category` (`graph.rs:612-616`; `TensorSpec` `crates/exec-graph/src/tensor.rs:94-119`).
`GraphHeap`/`GraphShape` compute exact boxed-slice byte sizes without
allocating (`graph.rs:122-184`), and `TemplateSizing` derives placement-plan
heap bytes (`lib.rs:1472-1496`). All existing graph template tensors are
host-borrowed with zero planned bytes (`lib.rs:1524-1535`,
`qwen35.rs:699-717`), so `Session::plan` currently describes session state,
scratch and graph/plan heap allocations only
(`lib.rs:1184-1288,3609-3732`; `crates/inference-core/src/qwen35.rs:1627-1808`).

`SessionOptions` has three fields: `context_len`, `max_bytes`, `kv_type`
(`lib.rs:1146-1154`). `Session` holds the borrowed model, position,
`SessionState` (`Llama` or `Qwen35`), `OpCounters` and `ScheduleStats`
(`lib.rs:3219-3228`, `lib.rs:3201-3217`). `LlamaState` owns KV storage,
`Scratch`, cached byte counts and the graphs (`lib.rs:3201-3214`); Qwen state
owns KV, recurrent/conv state, scratch and graphs (`qwen35.rs:1590-1601`).
`Session::prefill`/`decode` process chunks of at most `PREFILL_BATCH` tokens
(`lib.rs:3903-3995`; Qwen chunking `lib.rs:3927-3958`), and `Conversation`
owns the turn boundary, replay and rollback around a `Session`
(`crates/inference-core/src/conversation.rs:413-497`).

### 1.2 Placement, fallback policy, counters and schedule stats

`exec_graph::Scheduler` plans over a fixed-size slice of at most
`MAX_BACKENDS = 4` backend profiles (`crates/exec-graph/src/scheduler.rs:29-33,470-499`).
A `BackendProfile` combines `Capabilities`, measured `BackendCosts`,
`BackendState` and `BackendResidency` (`scheduler.rs:64-146`); there are no
invented timings: missing timing uses `UNMEASURED_COST_NS` and is counted as
unmeasured (`scheduler.rs:35-38,431-468,658-661`). `PlacementPlan` is a boxed
slice of one `NodePlacement` per graph node plus the fallback backend and a
`PlacementSummary` (`scheduler.rs:210-273`). Placement is atomic per node
(`scheduler.rs:358-374` says splitting must beat transfer+sync; no split is
performed).

Today inference-core builds every plan from one CPU profile:
`plan_cpu_graph` constructs `BackendProfile::cpu_reference("cpu")`,
`FallbackPolicy::DISABLED` and no primary backend (`lib.rs:2162-2176`); Qwen
does the same in `qwen_graph_plan` (`qwen35.rs:721-736`). `Scheduler::plan`
with no primary chooses the cheapest eligible profile, preferring the lower
backend index on ties (`scheduler.rs:530-668`, tie at `:633-636`).
`with_primary(backend)` forces placement when `profile_eligible` accepts a
node; otherwise `FallbackPolicy::Disabled` returns
`ScheduleError::CapabilityGap`, and a per-op policy plans the node on the
lowest-index CPU fallback backend with `NodePlacement::fallback_reason = Some(reason)`
(`scheduler.rs:505-511,517-528,548-610`). `profile_eligible` checks
availability/poison, op support, `max_dim`, `max_batch_tokens == 0` (only the
zero case, not `tokens > max_batch_tokens`), tensor bytes, activation dtype
masks and host alignment (`scheduler.rs:392-429`). `node_op_kind` collapses
several payloads to existing op kinds: `Scale`→`Axpy`, `MoeFfn`→`MatMul`,
`HeadRmsNorm`→`RmsNorm`, `PartialRope`→`Rope`
(`scheduler.rs:300-324`).

`FallbackPolicy` modes and the numerical-change flag are in
`crates/backend-api/src/fallback.rs:21-60`; `FallbackReason` has ten stable
reasons (`fallback.rs:140-184`), and `FallbackCounts` is an allocation-free
`[op][reason]` matrix (`fallback.rs:206-239`). `OpCounters` owns logical op
counters and fallback counts (`crates/backend-api/src/cpu_exec.rs:93-176`);
device fallbacks are recorded through `OpCounters::record_fallback`
(`cpu_exec.rs:172-175`). `ScheduleStats` is an atomic counter set for
executed/placed/fallback nodes, bounded waits, timeouts and poison events
(`crates/exec-graph/src/scheduler.rs:731-797`). `Session` exposes
`op_counters`, `fallback_counts`, `schedule_stats` and reset helpers
(`lib.rs:3839-3860`).

### 1.3 Graph execution, `run_graph` and `NodeExecutor`

`exec_graph::execute_planned` executes a prepared graph using a caller-owned
fixed-size `ExecutionState` (`crates/exec-graph/src/exec.rs:51-60,77-139,
184-231`; `execute_planned` `crates/exec-graph/src/scheduler.rs:807-983`). It
resets dependency counters, pops ready nodes in order, checks an optional
cancellation callback before each node (`scheduler.rs:825-830`), executes the
node through the supplied `ScheduledBackends` (`scheduler.rs:852`), handles
per-node placement and runtime failures, and advances dependents
(`scheduler.rs:954-973`). `ScheduledBackends::run_node` receives the graph,
node, planned backend id and hard wait bound, and returns
`BackendRunError` on failure; `mark_poisoned` is an optional hook
(`scheduler.rs:704-718`). On `Timeout` or `Poisoned`, `execute_planned` marks
the backend poisoned locally, calls `mark_poisoned`, and increments schedule
stats (`scheduler.rs:858-880`); if the policy permits, it re-executes the node
on the fallback backend and records the reason in `OpCounters` and
`ScheduleStats` (`scheduler.rs:887-949`). With `FallbackPolicy::Disabled`, a
placement gap or runtime failure returns `ExecError::FallbackDisabled` before
any CPU fallback runs (`scheduler.rs:887-893`). The existing scheduler tests
cover capability-gap counting, timeout poisoning, disabled policy and
cancellation (`scheduler.rs:1244-1624`).

Today `inference-core` has a single-backend adapter around one
`NodeExecutor`: `SingleBackend` forwards every node to `inner.execute` and
maps any error to `BackendRunError::SubmissionRejected`
(`lib.rs:2313-2330`). `run_graph` wraps one executor in `SingleBackend` and
calls `execute_planned` with `ScheduleLimits::SYNC`, no cancellation
callback, `FallbackPolicy::DISABLED`, `OpCounters` and `ScheduleStats`, then
maps every error to `graph_error()` (`lib.rs:2333-2356`). Qwen has the
equivalent `QwenSingleBackend` and `run_qwen_graph`
(`qwen35.rs:1845-1882`). The graph node executors are in inference-core:
Llama embedding, layer and head executors (`lib.rs:2358-3147`) and Qwen
embedding, head norm, head projection, recurrent and attention executors
(`qwen35.rs:1908-3438`). They implement `NodeExecutor`
(`exec.rs:143-151`) and call the existing CPU kernels via
`CpuExecutor`/`compute::Backend` without copying weights (for example Llama
layer `RmsNorm`, `QuantizeRowQ8_0`, `MatMul` at `lib.rs:2440-3107`; Qwen
matmul at `qwen35.rs:2029-2085,2683-2775,3286-3380`). The CPU fused/pooled
helpers are `matvec_fused`/`matmul_pooled` (`lib.rs:3453,3561`). An
independent `CpuMatMulExecutor` exists in `exec-graph` and is host-tested
there (`crates/exec-graph/src/cpu.rs:61-142`; tests
`crates/exec-graph/src/tests.rs:580-655`), but the resident inference path
uses the inference-core executors above (`lib.rs:2366-3147`,
`qwen35.rs:1908-3438`). The GPU/NPU path is therefore absent: there is no
second backend in `run_graph` today.

### 1.4 Weights and ownership

`Model` borrows the GGUF bytes and stores each weight as a `WeightRef`:
`Resident(WeightMatrix<'a>)` or a paged descriptor keyed by `TensorId` plus
`MatrixDesc` (`crates/inference-core/src/weights.rs:20-32`;
`lib.rs:804-828`). `WeightMatrix` is a zero-copy row-major view
`rows × cols` over raw GGML-layout bytes; `F32`, `F16`, `Q4_0`, `Q8_0` and
internal `Q4_0x4` are distinguished and raw bytes are exposed by `data()`
(`crates/compute/src/lib.rs:35-107,117-183`). The numerical contracts for
matmul are documented at `crates/compute/src/lib.rs:1-22` and the
`Backend::matmul` interface at `:341-365`. Q8_0 weights consume Q8_0
quantized activations with exact integer block sums on baremetal; OUNPU
`MatMulQ8_0F32` instead takes f32 activations and forbids SDOT
(`docs/phase21/native-cpu.md:109-110`). F32 matmul is tolerance-based on
both sides, not bit-identical (`docs/phase21/native-cpu.md:110`), and OUNPU
F16 matmul has a different activation contract (`docs/phase21/native-cpu.md:111`).

`Model::for_each_matrix_mut` visits every resident matrix via a mutable
visitor and fails on paged models (`lib.rs:374-429`); the memory ledger uses
it to classify weights (`crates/inference-core/src/memory.rs:73-110`). There
is no immutable visitor today; `Session` only holds `&Model`, so uploading
weights after `Session::new` needs an additive read-only visitor. Raw model
weights are accounted in `telemetry::memory::MemCategory::Weights` or
`RepackedWeights` (`crates/telemetry/src/memory.rs:1-41`;
`crates/inference-core/src/memory.rs:41-110`), while `BackendBuffers` is the
frozen category for backend/device buffers (`crates/telemetry/src/memory.rs:29,49,71`;
`crates/inference-core/src/memory.rs:52`). `inference-core` deliberately does
not depend on `telemetry` (`crates/inference-core/Cargo.toml:6-15`,
`crates/inference-core/src/memory.rs:1-6`), so ledger admission has to cross
a small frontend-owned bridge.

### 1.5 backend-api and the current mock accelerator

`backend_api::AcceleratorBackend` has `capabilities`, `allocate`, `free`,
`write`, `read`, `submit_graph`, a default one-op `submit_op`, `poll`, `wait`
and `validate` (`crates/backend-api/src/backend.rs:12-67`). Backend-owned
buffers are `TensorHandle`s allocated by `allocate(BufferRequest)` and
uploaded/downloaded with synchronous `write`/`read`; no pointer is retained
and callers must wait for referencing submissions before `free`
(`crates/backend-api/src/buffer.rs:1-25,108-124`). `BackendError` is a fixed
`Copy` enum including `UnsupportedOp`, `FallbackDisabled`,
`NumericalChangeNotAllowed`, `UnsupportedDType`, `ExceedsLimit`,
`OutOfMemory`, `Timeout` and `Poisoned` (`buffer.rs:127-173`). Fences are
`FenceId`s returned in `Submission { fence, report }`; `poll` is
non-blocking; `wait` is bounded and on timeout returns
`BackendError::Timeout` with the fence still `Pending` and the caller may
wait again; a failed fence is sticky (`crates/backend-api/src/sync.rs:3-19,
24-59`). `Submission.report` is an `ExecutionReport` with a `Vec` of
`OpDisposition`s (`crates/backend-api/src/sync.rs:36-42`;
`crates/backend-api/src/fallback.rs:73-115`), so `submit_graph`/`submit_op` is
not allocation-free.

`Capabilities` declares op/weight/activation bitmasks, limits, device-buffer
support, whole-graph support, asynchrony, host alignment and max graph ops
(`crates/backend-api/src/capabilities.rs:166-195`); `OpKind` has 17 variants
(`capabilities.rs:12-95`) and `DType` has F32/F16/Q4_0/Q8_0/Q4_0x4
(`capabilities.rs:97-147`). There is no field distinguishing "Q8_0 weight ×
quantized Q8_0 activation" from "Q8_0 weight × f32 activation", and no
prepared-weight byte bound. `GraphOp` is a symbolic `Copy` enum over
`TensorId`s (`crates/backend-api/src/graph.rs:29-109`); host operands are
resolved only through `GraphIo` closures that pass borrowed byte/f32 slices
(`graph.rs:244-363`). `validate_graph` requires a `q8` activation tensor for
every quantized weight in `GraphOp::MatMul`/`MatVec`
(`graph.rs:222-242`, especially `:230-236`) and `submit_graph` validates
through that. There is no `GraphOp` variant that names backend-owned
`TensorHandle`s, no `submit_op` path that executes a prepared backend weight,
and no `GraphIo` method that binds a device handle. `CpuAdapter::submit_graph`
executes each op through `execute_scalar_op` using host slices
(`crates/backend-api/src/scalar_adapter.rs:427-443,129-386`), rejects
device-buffer allocation/write/read (`scalar_adapter.rs:388-425`) and
reports all CPU capabilities (`scalar_adapter.rs:32-40`).

`backends/mock-accel` is host-only (`std`, no unsafe, no Android/OUNPU
dependency) and models an `i8` matrix multiply plus the
`AcceleratorBackend` lifecycle (`backends/mock-accel/src/lib.rs:1-14`). Its
`AcceleratorBackend` capabilities advertise `ops: 0`,
`weight_dtypes: 0`, `activation_dtypes: 0` because the Phase 18 `GraphOp`
set has no i8 matmul (`lib.rs:365-386`); `submit_graph` returns
`UnsupportedOp`/`UnsupportedCapability` (`lib.rs:498-514`). The only
accelerator compute entry point is the typed
`MockAccel::submit_matmul_i8_i32` (`lib.rs:199-254`), tested for exactness,
bounded timeout, failures and poison (`lib.rs:536-744`). Buffer
allocate/free/write/read are already implemented and tested through the
trait (`lib.rs:388-496,697-744`), and `MockConfig` already supports tick
latency and failure injection (`lib.rs:73-101`). It does not implement f32
matmul or prepared-weight execution yet.

### 1.6 Concrete gaps this design must close (SOURCE VERIFIED)

1. **No device-resident operand path in `GraphOp`/`GraphIo`.** `GraphIo`
   resolves symbolic ids to host slices (`graph.rs:263-363`); a backend
   cannot be handed a `TensorHandle` weight, input or output through the
   current graph IR. `submit_op` with host slices would copy to/from host
   inside every backend call and cannot express "prepare weight once".
2. **Q8_0 f32-activation contract is not expressible.** `validate_graph`
   mandates `q8: Some` for `Q8_0` weights (`graph.rs:230-236`), and
   `Capabilities` only has dtype masks (`capabilities.rs:165-195`); there is
   no flag for OUNPU's `MatMulQ8_0F32` f32-activation contract
   (`docs/phase21/android-adapter.md:440-453,788-798`).
3. **No prepared-weight bound/prepare API.** `allocate`/`write` cannot
   guarantee a backend's packed layout is prepared before the first inference
   call without an unledgered allocation, and there is no allocation-free
   "how many bytes will `prepare` commit" query for advance ledger admission
   (C21-6).
4. **Placement cannot inspect weight contract/dtype.** `MatMulOp` has no
   weight dtype (`node.rs:30-37`), `profile_eligible` checks only node op and
   declared tensor dtypes (`scheduler.rs:392-429`), and `node_op_kind` aliases
   `MoeFfn` to `MatMul` (`scheduler.rs:300-324`). Its `max_batch_tokens`
   check only rejects `0`, not `tokens > max_batch_tokens`
   (`scheduler.rs:411-413`). A `Q8_0` f32-contract node still carries the
   optional Q8_0 tensor operand in the graph (`lib.rs:1639-1647`), so the
   generic activation-dtype loop would reject a backend that only declares
   F32 activation support.
5. **No ledger bridge in `inference-core`.** `inference-core` has no
   telemetry dependency (`crates/inference-core/Cargo.toml:6-15`,
   `crates/inference-core/src/memory.rs:1-6`); frontends currently snapshot
   ledger categories after the fact (`platform/android/src/engine.rs:413-431`).
6. **No accelerator lifecycle/rollback seam.** `Session` has no optional
   accelerator state (`lib.rs:3219-3228`), `run_graph` always uses
   `SingleBackend` + `FallbackPolicy::DISABLED` (`lib.rs:2313-2356`), and
   `Conversation` only rolls back on context/cancel errors in decode/finish
   (`conversation.rs:1535-1543,1595-1604`; prefill rolls back on any error
   `conversation.rs:1435-1438`). There is no explicit unload path to hold
   in-flight handles after a timeout.

## 2. Design

All API names below are proposed additions. Existing public signatures and
default behaviour stay unchanged; the additive pieces are called out
explicitly so backend-api review can accept or rename them before code.

### 2.0 Additive backend-api changes (proposed, explicit)

Because §1.6 items 1-3 block the required device-resident prepared-weight
path, the following **additive** backend-api changes are proposed (no
existing trait method, `GraphOp` variant, `Capabilities` field or error is
changed in meaning):

1. **Activation contract declaration.**
   Add `MatMulActivation { F32, Q8_0Quantized }` (or equivalent naming) and a
   `Capabilities::q8_0_f32_activation: bool` field, default `false` in
   `Capabilities::cpu_reference` (`crates/backend-api/src/capabilities.rs:199-215`)
   and in existing mock construction. `Q8_0Quantized` is the existing
   baremetal contract (Q8_0 weight × Q8_0 activation with integer block dot,
   `crates/compute/src/lib.rs:1-22`). `F32` with `Q8_0` weight is accepted by
   a backend only when `q8_0_f32_activation == true` and the caller enables
   the C21-5 numeric opt-in; `F32` with `Q4_0`/`Q4_0x4` weights is always
   rejected (C21-5). `F32` weights use `F32`
   activation.
2. **Prepared-weight query and prepare.**
   Add `WeightRequest { weight_ty: DType, activation: MatMulActivation,
   rows: u32, cols: u32, source_len_bytes: u64 }` and two methods on
   `AcceleratorBackend` with defaults so existing implementations keep
   compiling:
   * `fn prepared_weight_bytes(&self, request: &WeightRequest) -> Result<u64, BackendError>`
     — allocation-free, must return an exact upper bound on bytes the
     subsequent prepare will commit; default returns `source_len_bytes`.
   * `fn prepare_weight(&mut self, request: &WeightRequest, data: &[u8]) -> Result<TensorHandle, BackendError>`
     — default performs `allocate` of `source_len_bytes` then `write` of the
     raw GGML bytes and returns the handle. Backends that pack/prepare weights
     (OUNPU `q8::prepare`, `docs/phase21/native-cpu.md:26`;
     `Runtime::prepare`, `docs/phase21/android-adapter.md:288-306`) override
     both, return the exact prepared bound from `prepared_weight_bytes`, and
     allocate no more than that bound inside `prepare_weight`. Unsupported
     contract/dtype/shape/limits return existing `BackendError` variants.
     The returned handle is owned exactly like an `allocate` handle and is
     released by `free` after quiescence; `TensorHandle.len_bytes` must equal
     the reported bound.
3. **Device-operand matmul op.**
   Add `GraphOp::MatMulPrepared { weight: TensorHandle, weight_ty: DType,
   activation: MatMulActivation, rows: u32, cols: u32, row_start: u32,
   row_end: u32, tokens: u32, x: TensorHandle, q8: Option<TensorHandle>,
   out: TensorHandle }` (`graph.rs:29-109` and `kind()` at `:131-145`).
   For `F32` activation, `x` is the f32 activation handle and `q8` must be
   `None`; for `Q8_0Quantized`, `x` is the f32 handle and `q8` is the
   quantized activation handle. `validate_graph`/op validation checks
   structural shape/contract rules (non-zero dims, `row_start < row_end <=
   rows`, quantized activation only for quantized weights, F32 activation
   forbidden for `Q4_0`/`Q4_0x4`, `cols % 32 == 0` for quantized weights) and
   never dispatches `MatMulPrepared` through host `GraphIo`; the backend
   checks its own capability bit and rejects with `UnsupportedDType`/
   `UnsupportedOp` when unsupported. `execute_scalar_op` and
   `CpuAdapter::submit_op` return `UnsupportedCapability`/`UnsupportedOp` for
   this variant, so existing adapters keep their host semantics.
   No existing `GraphOp` variant gains fields, so existing tests and
   `CpuAdapter` matches only gain an explicit rejecting arm.

The rest of the design uses these additions. No second dispatch interface is
introduced: OUNPU adapters implement `AcceleratorBackend` plus these methods.

### 2.1 `ScheduledBackends` in inference-core (requirement a)

Replace the single-backend path inside `run_graph`/`run_qwen_graph` with an
internal multi-backend `ScheduledBackends` implementation, for example
`ScheduledNodeBackends<'a, E>`:

* It holds `&mut E` (the existing `NodeExecutor`, i.e. the CPU executor for
  this graph) and, when an accelerator is attached, a mutable reference to
  an `AcceleratorDispatch` owned by `Session`'s state. It knows the CPU
  backend id (`0`) and the accelerator backend id (`1`) from the plan.
* `run_node(..., backend, max_wait_ticks)`: if `backend == cpu_id`, call the
  CPU `NodeExecutor` exactly as `SingleBackend` does today
  (`lib.rs:2325-2329`); if `backend == accel_id`, call the accelerator path
  for that node (see §2.3), returning `BackendRunError`. Unknown ids return
  `BackendRunError::SubmissionRejected`.
* `mark_poisoned(backend)`: when the accelerator id is marked, set a sticky
  poisoned flag/pending-fence record in `AcceleratorDispatch`; never call
  `free` here. The next accelerator `run_node` returns
  `BackendRunError::Poisoned` immediately without submitting, so
  `execute_planned` counts `BackendPoisoned` and falls back or errors per
  policy (`scheduler.rs:858-880`).
* `run_graph` / `run_qwen_graph` select the existing plan and executor when
  `Session` has no accelerator attached, preserving the current CPU-only
  code path and zero-allocation behaviour. With an accelerator, they pass
  the accelerator plan's `FallbackPolicy` and user `max_wait_ticks` instead
  of the hard-coded `ScheduleLimits::SYNC`/`FallbackPolicy::DISABLED`
  (`lib.rs:2342-2352`, `qwen35.rs:1872-1880`). Cancellation remains checked
  at the existing layer/token hook boundaries (`lib.rs:4259,4406,4538`); a
  cancellation observed before starting a node prevents a new accelerator
  submission, and an in-flight bounded wait completes before rollback.
* The CPU `NodeExecutor` methods and their `CpuExecutor` calls stay
  byte-for-byte unchanged; the accelerator path is a separate branch selected
  only by `NodePlacement.backend`. The existing Llama and Qwen layer
  executors already own all scratch and weight bindings; the accelerator
  path factors out the input/output slice resolution for `MatMulOp` groups
  shared with the CPU path so both write the same destinations and preserve
  the CPU fused/pooled semantics (`lib.rs:2440-3107`,
  `qwen35.rs:2029-2085,2683-2775,3286-3380`).

### 2.2 Weight preparation, ledger admission and unload (requirement b)

Proposed session API (additive; `SessionOptions` unchanged so existing
literals and default behaviour stay unchanged):

```rust
pub struct AcceleratorConfig {
    pub allow_f32_matmul: bool,
    pub allow_q8_0_f32_matmul: bool, // requires allow_numeric_change
    pub allow_numeric_change: bool,  // C21-5 explicit float-difference setting
    pub fallback: FallbackPolicy,
    pub max_wait_ticks: u64,         // >0 is backend clock ticks
    pub device_buffer_alignment: Alignment,
}
pub trait BackendMemory { // in inference-core::memory
    fn admit_and_charge(&mut self, bytes: u64) -> bool; // admit() then add(BackendBuffers)
    fn release(&mut self, bytes: u64);                  // sub() after confirmed free
}
pub fn Session::plan_with_accelerator(
    model: &Model<'_>, opts: &SessionOptions,
    backend: &dyn AcceleratorBackend, config: &AcceleratorConfig,
) -> Result<AcceleratorSessionPlan, InferenceError>;
pub fn Session::attach_accelerator(
    &mut self, backend: Box<dyn AcceleratorBackend>,
    config: AcceleratorConfig, memory: Box<dyn BackendMemory>,
) -> Result<AcceleratorAttachReport, InferenceError>;
pub fn Session::detach_accelerator(&mut self) -> Result<AcceleratorDetachReport, InferenceError>;
```

`BackendMemory` is implemented by a frontend/integration adapter around the
real `telemetry::memory::MemoryLedger` (for a host test, a test wrapper; for
Android, the adapter's shared ledger guard): `admit_and_charge` calls
`MemoryLedger::admit(bytes)` and, only on `true`, `MemoryLedger::add(BackendBuffers,
bytes)` (`crates/telemetry/src/memory.rs:126-169`); `release` calls `sub`.
This keeps `inference-core` telemetry-free (`crates/inference-core/Cargo.toml:6-15`,
`memory.rs:1-6`) while making the actual ledger call happen **before** the
backend allocation (C21-6). Raw GGUF bytes stay
in `Weights`/`RepackedWeights` (`crates/inference-core/src/memory.rs:41-110`);
only accelerator-owned copies/activation/staging bytes are charged to
`BackendBuffers` (`crates/telemetry/src/memory.rs:29,49`), so nothing is
double-counted.

Attach flow (setup only, never per token):

1. **Enumerate resident weights once.** Add a read-only model visitor
   (`Model::for_each_matrix`) next to the mutable one (`lib.rs:374-429`), using
   the same matrix set (Llama projections/output, Qwen projections) and tied
   embedding dedup by `(ptr, len)` as `fill_model_weights`
   (`crates/inference-core/src/memory.rs:73-110`). Paged descriptors have no
   resident bytes (`weights.rs:20-32`); v1 skips/refuses them. The visitor
   emits `WeightMatrix` handles; the `PreparedWeightTable` is a fixed-capacity
   array/boxed table sized at attach, not per token.
2. **Eligibility preflight per matrix.** Form `WeightRequest` and call
   `prepared_weight_bytes` (allocation-free). Eligibility is `F32` weights
   only when the backend declares `DType::F32` weight/activation support and
   the user set `allow_f32_matmul` + `allow_numeric_change`; `Q8_0` weights
   only when the backend declares `q8_0_f32_activation` and the user set
   `allow_q8_0_f32_matmul` + `allow_numeric_change` (C21-5, `docs/phase21/android-adapter.md:788-798`);
   `F16`, `Q4_0`, `Q4_0x4` and any unsupported shape/limit are not uploaded
   (`docs/phase21/native-cpu.md:109-111`). Each unique matrix gets a
   pre-resolved prepared handle slot keyed by its identity; no hash map is
   consulted per token.
3. **Admit before allocate.** For every unique eligible matrix in a
   deterministic order: call `memory.admit_and_charge(bound)`; on `false`,
   abort attach, roll back every already-created handle (free only after no
   work was submitted, so safe) and release its ledger charge, then return a
   typed attach refusal (`AdmissionRefused` reason). Only after admission
   succeeds call `backend.prepare_weight(&request, weight.data())` (the
   default implementation allocates and writes raw GGML bytes; OUNPU
   overrides to pack/prepare once). Check the returned handle's
   `len_bytes == bound`; on error free it and release the charge. The
   attached table owns handles and bytes; there is no silent retry.
4. **Activation and host-staging buffers at attach.** Size the fixed set of
   buffers from the eligible node shapes and maximum token count
   (`PREFILL_BATCH` for prefill graphs, 1 for decode/head graphs;
   `lib.rs:1358` for `PREFILL_BATCH` and `lib.rs:3609-3732` for layout
   pattern). Allocate one reusable input f32 device buffer sized
   `max_tokens * max_cols * 4`, one reusable output f32 device buffer sized
   `max_tokens * max_output_rows * 4`, plus (if a future quantized-activation
   contract is enabled) the q8 activation buffer; allocate host byte staging
   buffers of the same maximum sizes for safe f32↔bytes conversion (no
   `unsafe`, no per-token allocation). Admit and charge each buffer before
   calling `allocate(BufferRequest { dtype, len_bytes, alignment:
   config.device_buffer_alignment })`; verify `supports_device_buffers`
   (`capabilities.rs:184-188`) and returned handle length; roll back the whole
   attach on refusal/error. All sizes are fixed and reported by
   `plan_with_accelerator` (§2.8).
5. **Unload.** `detach_accelerator` (and the healthy `Drop` path) frees every
   device handle once and releases its `BackendBuffers` charge only when the
   dispatch is healthy and no fence is pending; weights and activation
   buffers are released back to the ledger. If the backend is poisoned or a
   fence is unconfirmed, detach returns a typed `Pending/Quarantined` result
   without calling `free` and without releasing the charge; the in-flight
   fence and all referenced handles stay owned by the dispatch/adapter until
   the adapter confirms completion or explicit reset/teardown (C21-6; Android quarantine precedent
   `docs/phase21/android-adapter.md:912-947`).

### 2.3 Activation movement and per-token cost (requirement c)

All accelerator compute uses the `MatMulPrepared` device-operand op (§2.0)
and the preallocated buffers; no `GraphIo` host binding is involved for routed
nodes. For one placed projection node (or each matrix of a fused QKV/gate-up
node in order), the accelerator executor:

1. Resolves the same input/output slices and weight slots as the CPU executor
   (`lib.rs:2500-2895`, `qwen35.rs:2029-2085,2683-2775,3286-3380`). It
   validates shapes against `MatMulOp` and the prepared table.
2. Does a synchronous `backend.write(input_handle, 0, staged_bytes)` with the
   node's `tokens × cols × 4` f32 input bytes (staging conversion is a plain
   `f32::to_le_bytes` copy, no arithmetic; quantized contract would also write
   `tokens × q8_row_bytes` to the q8 handle). The backend contract says
   `write` is synchronous (`crates/backend-api/src/buffer.rs:25-30`).
3. Calls `backend.submit_op(&GraphOp::MatMulPrepared { ... }, &mut empty_io,
   FallbackPolicy::DISABLED)`. Policy is `DISABLED` at the backend so OUNPU's
   own fallback can never hide CPU work (contract 12; `docs/phase21/android-adapter.md:810-821`);
   the returned `Submission.report` is checked to have exactly one `Backend`
   disposition and zero `fallback_ops`/`numerical_change`. A report claiming
   fallback or numerical change despite `DISABLED` is treated as
   `SubmissionRejected` and no output is read.
4. Calls `backend.wait(fence, Timeout::ticks(max_wait_ticks))`. On `Ok`, it
   reads the output with `backend.read(out_handle, 0, staged_output)` and
   copies the `tokens × rows × 4` bytes back into the exact host destination
   slice (same destination mapping for fused QKV/gate-up as the CPU path).
   Outputs are never read before completion (`sync.rs:36-37`). On timeout the
   node does not read output and follows §2.6.
5. Records one logical `MatMul` operation per matrix through the existing
   `OpCounters` path so `op_counters` totals remain comparable to the CPU
   path (`crates/backend-api/src/cpu_exec.rs:225-256`); fallbacks are recorded
   by `execute_planned` (`scheduler.rs:942-945`).

Per-token cost is transfer/queue bound, not allocation bound: per routed node
one `write` of input bytes + one `read` of output bytes + one `submit_op` +
one bounded `wait` per matrix (for a fused group, input is written once and
each matrix has its own submit/wait/read into its destination; output bytes
are `tokens × sum(rows) × 4`). For a decode token `tokens = 1`; prefill scales
by up to `PREFILL_BATCH` rows. No heap allocation occurs per token because all
handles, staging buffers and the execution state are preallocated at attach
and graphs are prebuilt (`lib.rs:1-5,2150-2189`). No performance number is
claimed here: host/device cost must be measured by the implementation step
under contract 13.

### 2.4 Placement policy and contract gating (requirement d)

When an accelerator is attached, the session builds two profiles for each
existing graph plan: CPU at index 0 (the existing CPU reference profile
`BackendProfile::cpu_reference`, `scheduler.rs:124-133`) and the accelerator
at index 1 from `backend.capabilities()` with `BackendResidency::Device`
(`scheduler.rs:105-122`). Costs are not fabricated: the accelerator profile
uses no timings unless the caller supplies measured samples, and placement
uses `with_primary(accel_id)` for the user's explicit opt-in request
(`scheduler.rs:505-511`); the plan summary still reports unmeasured nodes
(`scheduler.rs:658-661`).

The scheduler needs the small additive eligibility hook from §1.6: add an
optional `Scheduler::plan_with_eligibility(graph, policy_cb)` (or equivalent
filter parameter) so inference-core can pass a per-`(node_index, node,
backend_id)` predicate that sees session weight bindings and template shapes.
The predicate for the accelerator:

* accepts only `NodeOp::MatMul` nodes. It explicitly excludes `MoeFfn`
  (whose `node_op_kind` is aliased to `MatMul` at `scheduler.rs:315`), `Scale`,
  `HeadRmsNorm`, `PartialRope`, `DeltaNetStep`, `ConvSilu`, `L2Norm`,
  `GatedSilu`, `SigmoidMul`, `AttentionHead`, `KvStore`, `Rope` and every
  non-projection payload (`node.rs:255-295`);
* requires every matrix in `MatMulOp` to be resident and present in the
  prepared table with a matching `MatMulActivation` contract; a missing
  backend contract returns `UnsupportedDType`, a user-disabled numeric setting
  returns `NumericalRefusal`, a ledger refusal returns `AdmissionRefused`;
* checks `caps.supports_op(OpKind::MatMul)`, `caps.supports_weight(weight_ty)`,
  the declared activation contract (`F32` weights need F32 weight+activation
  support; `Q8_0` needs `q8_0_f32_activation` and the user's
  `allow_q8_0_f32_matmul`+`allow_numeric_change`), dimensions and
  `tokens <= max_batch_tokens` and tensor bytes against `Capabilities`
  (`capabilities.rs:166-195`), and `supports_device_buffers`; it does not
  apply host alignment to device-operand ops and does not require the unused
  Q8_0 graph operand for an f32-activation contract, fixing the two generic
  `profile_eligible` misfits noted in §1.6 (`scheduler.rs:411-426`).
  Q4_0/Q4_0x4 weights and F16 weights are never accepted
  (`docs/phase21/native-cpu.md:109-111`); the graph's separate
  `QuantizeRowQ8_0` node remains a CPU node (fallback counted when primary is
  forced) unless a later step changes graph templates.
* checks the template's maximum token count against `caps.max_batch_tokens`
  (decode/head `1`, prefill `PREFILL_BATCH`) in addition to the runtime
  revalidation of actual `tokens`; `profile_eligible`'s existing `== 0`
  check is insufficient for nonzero limits (`scheduler.rs:411-413`).

With `FallbackPolicy::DISABLED`, any capability/contract/shape/poison gap
returns `ScheduleError::CapabilityGap` from planning (no session with a
partially placed graph is created); any runtime accelerator failure returns
`ExecError::FallbackDisabled` and the turn fails. With a per-op policy,
`Scheduler::plan` plans gap nodes on the lowest CPU profile with
`NodePlacement::fallback_reason` (`scheduler.rs:570-609`), and
`execute_planned` counts each execution as an explicit fallback via
`OpCounters::record_fallback(op, reason)` and `ScheduleStats.fallback_nodes`
(`scheduler.rs:887-949`; `crates/backend-api/src/fallback.rs:145-166`). For
accelerator float ops the CPU fallback is numerically a different path from
the accelerator; it is allowed only when the explicit numeric-change setting
is on. If a policy is exact-only (`FallbackPolicy::PER_OP_EXACT`,
`fallback.rs:38-41`), an accelerator Q8_0/f32 node whose CPU execution would
change numerics must be refused with `FallbackReason::NumericalRefusal` (or
the typed `FallbackDisabled` error), never silently substituted.

### 2.5 Fallback counting (requirement e)

Fallback is explicit and counted exactly once per event (contract 12):

| Event | `FallbackReason` (`fallback.rs:145-166`) | Counting path |
|---|---|---|
| Backend lacks op (`NodeOp` not `MatMul` or capability gap) | `UnsupportedOp` | plan `fallback_reason` or runtime `BackendRunError::UnsupportedOp` -> `OpCounters::record_fallback` (`scheduler.rs:942-945`) |
| Backend lacks dtype/contract | `UnsupportedDType` | filter/runtime fallback |
| Shape/shape-limit/tensor-size/`max_batch_tokens` | `ExceedsLimit` | filter/runtime fallback |
| Ledger admission refused before allocation | `AdmissionRefused` | attach refusal or runtime allocation failure; no allocation made |
| Backend device buffer unavailable/OOM | `DeviceBufferUnavailable` | runtime `BackendError::OutOfMemory`/missing handle mapped at executor/gate |
| Backend poisoned from earlier timeout | `BackendPoisoned` | sticky `AcceleratorDispatch` -> `BackendRunError::Poisoned` -> scheduler (`scheduler.rs:871-879`) |
| Backend rejects/fails submission or returns a forbidden fallback report | `SubmissionRejected` | `BackendRunError::SubmissionRejected`, policy fallback or error |
| Bounded wait timeout | `Timeout` | `BackendRunError::Timeout`; scheduler marks poison and bumps `timeouts` (`scheduler.rs:859-869`) |
| Numeric change not allowed | `NumericalRefusal` | policy/eligibility refusal |
| User-disabled float opt-in for a weight contract | `NumericalRefusal` (eligibility) or node stays CPU | no silent accelerator placement |

`BackendRunError::reason()` already contains this mapping
(`scheduler.rs:687-702`). With disabled policy no fallback counter is
incremented because execution returns the typed error before the fallback
path (`scheduler.rs:887-893`; existing test `scheduler.rs:1533-1563`).

### 2.6 Errors, timeouts, poisoning, cancellation and rollback (requirement f)

* **Bounded wait.** Every accelerator node wait uses
  `Timeout::ticks(config.max_wait_ticks)`; the backend contract prohibits
  blocking longer and on timeout returns `BackendError::Timeout` with the
  fence still pending (`crates/backend-api/src/sync.rs:9-14,44-59`). The
  executor never assumes the device stopped: on timeout it leaves the fence
  pending, records the pending fence and the generation of every handle
  referenced by that submission, marks the accelerator sticky poisoned, and
  does not read output or free any buffer. `execute_planned` records
  `Timeout` and calls `mark_poisoned` (`scheduler.rs:858-880`); C21-6 says a
  timeout poisons the backend and does not free the buffer.
* **Turn fails or falls back.** With per-op fallback, the failed node is
  re-executed on CPU from the still-valid host input (the in-flight device
  output is discarded), the fallback reason/count is recorded, and later
  accelerator-placed nodes immediately report `BackendPoisoned` and fall back
  or error without new submissions (sticky poison; local `poisoned` table
  resets per `execute_planned` call but the dispatch flag does not). With
  `FallbackPolicy::Disabled`, `ExecError::FallbackDisabled` is mapped to a
  typed additive `InferenceError` (for example an accelerator failure
  variant carrying `FallbackReason`); `run_graph`/`run_qwen_graph` stop.
* **Committed boundary.** Existing cancel/rollback semantics are preserved
  and extended to the accelerator failure error: prefill already rolls back
  any error to the last committed boundary (`conversation.rs:1435-1438`);
  `decode_step_inner` and `finish_turn_inner` currently roll back only for
  `ContextExhausted | Cancelled` (`conversation.rs:1535-1543,1595-1604`) and
  must also roll back on the accelerator failure error. `Conversation::rollback`
  uses `Session::truncate` for rewound Llama KV, then the turn-boundary
  Qwen3.5 checkpoint restore, else reset (`conversation.rs:1226-1282`;
  `lib.rs:3870-3885`; Qwen reset on `Cancelled` `lib.rs:4147-4184`), so an
  aborted turn never leaves a discarded token applied twice and committed
  history is kept when a checkpoint allows it. When fallback succeeds, the
  turn continues normally; no rollback occurs.
* **In-flight buffers on unload.** Detach/drop never frees handles while a
  fence is pending or the backend is poisoned. The pending fence is retained
  and may be polled/wait-ed again by the adapter/owner; only confirmed
  completion or explicit adapter reset/quiescence allows `free` and ledger
  release. The ledger charge remains in `BackendBuffers` until then. This
  mirrors OUNPU's `Device::retains_released_memory` / Vulkan quarantine shape
  (`docs/phase21/android-adapter.md:325-338,478-486,538-543,912-947`) but is
  enforced by this design's own handle guard.
* **Cancel mid-turn.** Existing `StepHook::between_layers` checks stay at
  layer/token boundaries (`lib.rs:4259,4406,4538`); cancellation observed
  before a node prevents a new accelerator submission, any already-submitted
  node's bounded wait is respected, and `Conversation` rollback rules apply
  (`conversation.rs:1626-1671`). No accelerator submission is started after
  cancel; a timeout during cancel still poisons and retains buffers.

### 2.7 Llama first; Qwen3.5 projections only (requirement g)

* **First slice: dense resident Llama.** The 7 projections per layer
  (`attn_q/k/v/output`, `ffn_gate/up/down`) and the output head are the
  prepared-weight set; embedding lookup/dequantisation, norms, RoPE, KV
  store, attention, residual and sampling stay CPU. This matches the first
  slice target in `docs/phase21/android-adapter.md:751-775` and the existing
  Llama templates (`lib.rs:1565-1820`). Paged Llama (`Model::load_paged`,
  `lib.rs:793-863`) is not prepared/offloaded in this slice because there is
  no resident weight byte view for `prepare_weight`; Granite MoE is not in
  the first slice because `MoeFfn` is explicitly not an eligible
  `NodeOp::MatMul` and its expert stacks are outside the prepared set
  (`lib.rs:395-420`; `node.rs:160-172`).
* **Qwen3.5 continuation.** Only projection `NodeOp::MatMul` nodes in the
  recurrent layer, attention layer and head projection templates are
  eligible; the graph's `DeltaNetStep`, causal `ConvSilu`, `L2Norm`,
  `GatedSilu`, partial RoPE, attention, KV store and recurrent/conv state
  remain on the baremetal CPU path as C21-5 requires
  (`qwen35.rs:899-945,1051-1320,2670-2700,
  3273-3307,4972-5150`). The recurrent state, conv history and KV remain
  owned by `Session`/`Qwen35State` (`qwen35.rs:1590-1601`), and no OUNPU
  delta-net op is assumed (`docs/phase21/android-adapter.md:376-391`). The
  same `ScheduledNodeBackends`, prepared table and placement predicate are
  reused; only the executor destinations and per-layer weight slots differ.

### 2.8 `Session::plan` and estimator accounting (requirement h)

`Session::plan` stays byte-for-byte the existing exact list of base session
allocations with zero heap allocations and no accelerator (`lib.rs:3731-3752`;
`lib.rs:3609-3732`; existing tests at `lib.rs:4936,5038,5165-5211`). Additive:

* `Session::plan_with_accelerator(model, opts, backend, config)` returns an
  `AcceleratorSessionPlan` containing the base `SessionPlan` plus a fixed-
  capacity `AcceleratorPlan` of individual buffers (each with a static name,
  ledger category, and exact bytes): one entry per unique prepared weight
  handle with its `prepared_weight_bytes` bound, the activation input/output/
  q8 device buffers, any host byte staging buffers, and a container/heap
  entry for the fixed prepared-weight table if boxed. It calls only
  `capabilities()` and `prepared_weight_bytes()` (no mutation, allocation or
  submit); eligibility/order matches attach deterministically. Buffer bytes
  are checked against `max_tensor_bytes` and `max_batch_tokens`; the total
  `BackendBuffers` bytes are exposed separately so frontends can admit them
  against `telemetry::memory` before allocation (C21-6; existing admission
  bridge `crates/inference-core/src/memory.rs:239-292`).
* `fill_session_memory` (`crates/inference-core/src/memory.rs:135-152`)
  adds the live accelerator bytes to `BACKEND_BUFFERS` (index 9,
  `crates/inference-core/src/memory.rs:52`) from a new
  `Session::accelerator_memory()`/byte-count accessor; with no accelerator the
  value is 0, so existing ledger totals and `MemoryBreakdown` tests are
  unchanged (`platform/android/src/engine.rs:413-431,1837-1860`). The actual
  `MemoryLedger::admit`/`add`/`sub` sequence is performed by the
  `BackendMemory` bridge (§2.2), not by `inference-core` directly.

## 3. Test plan (all PENDING / NOT TESTED in this design step)

Every implementation step runs `cargo fmt --all`, `cargo clippy --workspace
--all-targets -- -D warnings` and the touched crate tests in the foreground;
long tests run foreground per task rules. Mock execution is never reported as
hardware execution (C21-8).

### 3.1 Host tests with `backends/mock-accel`

Extend `backends/mock-accel` with an exact f32 prepared path (scalar
increasing-`c` mul+add matching `backend-scalar::Scalar` F32 order, as
recorded in `docs/phase21/native-cpu.md:110`), `Capabilities::q8_0_f32_activation`
toggle, `prepared_weight_bytes`/`prepare_weight`, `GraphOp::MatMulPrepared`
execution, allocation/free event counters, configurable latency, failure
injection and poison. Host tests to add in inference-core/backend-api/exec-
graph/mock-accel:

1. **Bit-exact f32 matmul on exact mock.** Synthetic Llama fixture (same
   style as `crates/inference-core/tests/op_counters.rs` and
   `crates/inference-core/tests/qwen35_zero_alloc.rs`); compare every logit
   bit and greedy token id between no-accelerator CPU and exact mock f32
   accelerator path; assert transfer bytes and op counters match the formula
   in §2.3. Mock is exact only for this test; no claim about OUNPU exactness
   (OUNPU f32 is tolerance-based per `docs/phase21/native-cpu.md:110`).
2. **Default no-accelerator equality.** With no accelerator attached,
   `Session::plan` buffer list/totals, logits bits, token ids, `op_counters`,
   `fallback_counts` and `schedule_stats` equal the pre-change reference on
   synthetic Llama/Qwen fixtures; CPU path allocates zero per token
   (existing counting-allocator pattern `platform/hosted/tests/zero_alloc.rs:1-73`,
   `crates/inference-core/tests/qwen35_zero_alloc.rs:557-604`; add an
   accelerator-test binary with CountingAlloc that also asserts the
   no-accelerator and exact-accelerator token paths perform zero allocation
   after attach).
3. **Fallback counting.** Mock configured to reject ops/dtypes/shapes, refuse
   allocation, inject submission/completion failure, return forbidden
   fallback report, and be poisoned. For each case assert the exact
   `(OpKind, FallbackReason)` count in `Session::fallback_counts()`, totals in
   `schedule_stats`, no silent CPU fallback, and that `FallbackPolicy::DISABLED`
   returns the typed planning/execution error with zero fallback counts.
4. **Timeout poisoning and buffer retention.** Mock latency > `max_wait_ticks`:
   first accelerator node times out; assert `Timeout` count, `timeouts == 1`,
   `poison_events >= 1`, sticky poison makes later nodes `BackendPoisoned`,
   mock's fence remains pending, `free` count and allocated bytes are
   unchanged, ledger `BackendBuffers` live bytes remain charged, and detach
   refuses to free. With fallback allowed turn completes via CPU; with
   fallback disabled turn fails with typed error.
5. **Cancel mid-turn and committed boundary.** Synthetic multi-turn Llama
   (and Qwen checkpoint/reset path): cancel via `StepHook` before a layer/token
   during prefill/decode; assert no new accelerator submission after cancel,
   rollback to committed boundary, committed history preserved, and no buffer
   freed. Also cover accelerator error with fallback disabled triggering the
   same rollback.
6. **Q8_0 / contract gating.** `MockAccel` with `q8_0_f32_activation=false`
   never receives Q8_0 weights; with `true` and user opt-in disabled the node
   stays CPU/`NumericalRefusal`; with both enabled it executes prepared Q8_0
   f32 path and records provenance; Q4_0/Q4_0x4 and F16 weights are never
   sent; `validate_graph` rejects Q4_0/Q4_0x4 with F32 activation and Q8_0
   with F32 activation lacking the capability at submit.
7. **Ledger ordering and plan exactness.** A test `BackendMemory` backed by
   `telemetry::memory::MemoryLedger` logs event order and refuses selected
   admissions; assert every mock `allocate` is preceded by `ledger.admit` +
   `add(BackendBuffers, bytes)`, refused attach makes zero backend allocations
   and releases previous charges, `plan_with_accelerator` bytes equal actual
   allocated bytes, and `fill_session_memory`/`MemoryBreakdown.ledger` report
   the same `BackendBuffers` after attach and 0 after healthy detach. Assert
   no allocation on token path even with accelerator attached.
8. **Qwen3.5 projection-only.** Synthetic Qwen fixture from
   `crates/inference-core/tests/qwen35_zero_alloc.rs` asserts only `MatMul`
   nodes are placed on accelerator (other nodes fallback-counted as
   `UnsupportedOp`), recurrent/conv state and token ids match CPU reference,
   and no `DeltaNetStep`/`ConvSilu`/`L2Norm`/`GatedSilu` payload is ever
   handed to the mock.
9. **Qwen3.5 parity/zero-alloc regression.** Existing
   `crates/inference-core/tests/qwen35_parity.rs` and
   `qwen35_zero_alloc.rs` stay green with no accelerator; add the no-accel
   plan/identity assertions if not already covered.

### 3.2 OUNPU adapters plug-in and evidence

* **Android (`integrations/ounpu-android`, later step).** Implement
  `AcceleratorBackend` over OUNPU's Rust `Runtime`/`Prepared` APIs
  (`docs/phase21/android-adapter.md:259-315,436-486,878-947`) behind the
  excluded workspace's opt-in feature pinned by full SHA (C21-2). `prepare_weight` maps raw GGUF Q8_0 blocks to
  OUNPU `MatMulQ8_0F32` prepared weights and reports the exact prepared bound
  to the ledger before calling OUNPU prepare; `MatMulF32` is offered only if
  the user enables the documented C21-5 tolerance path and the host A/B
  bound is recorded. Activation handles wrap OUNPU device buffers or host
  staging per `docs/phase21/android-adapter.md:288-299,838-869`; synchronous
  `Prepared::execute_with` is submitted through the fence contract with
  `max_wait_ticks` and a sticky poison/quarantine guard on timeout.
  `Capabilities` reports only OUNPU capabilities declared verified, and
  fallback reasons are explicit adapter decisions (`docs/phase21/android-adapter.md:800-836,870-910`).
  Host tests use `backends/mock-accel` for dispatch semantics; OUNPU
  adapter host tests are unit-level only, device/Vulkan execution stays
  **NOT TESTED / PENDING** an owner-approved window under C21-9.
* **Bare metal (`integrations/ounpu-kernel`, later step).** The excluded
  pinned workspace implements the same `AcceleratorBackend` over the
  portable OUNPU subset allowed by C21-3 (`ounpu-core` alloc, `ounpu-ops`,
  new portable kernel crate), with caller-owned buffers and platform ledger
  admission (`docs/phase21/native-cpu.md:121-182`). No Android/std crate enters the
  kernel graph; host/QEMU tests use mock/portable kernels and any hardware
  execution remains **NOT TESTED / PENDING** C21-9. OUNPU's own verify stays
  green under C21-4/C21-10, and `tools/verify.sh` gains stages proving
  default root/kernel/Android manifests never resolve OUNPU (C21-2).

## 4. Later implementation steps and exact files

Each step is one commit on the phase branch, independently testable, and
edits only the files listed. All steps include `cargo fmt --all`, workspace
clippy `-D warnings` and touched-crate tests; long tests run foreground.

| Step | Purpose | Exact files to change | Test command / main assertion |
|---|---|---|---|
| X2 | Additive backend-api contract: `MatMulActivation`, `Capabilities::q8_0_f32_activation`, `WeightRequest`, default `prepared_weight_bytes`/`prepare_weight`, `GraphOp::MatMulPrepared`, validation, scalar-adapter rejection, unit tests | `crates/backend-api/src/capabilities.rs`, `crates/backend-api/src/graph.rs`, `crates/backend-api/src/backend.rs`, `crates/backend-api/src/scalar_adapter.rs`, `crates/backend-api/src/lib.rs`, `crates/backend-api/src/tests.rs` | `cargo test -p backend-api`; default prepare allocates+writes exact source bytes, validation rejects illegal contracts, existing tests unchanged |
| X3 | Extend mock accelerator with exact f32 matmul, prepared-weight API, `MatMulPrepared`, q8 contract flag, latency/failure/poison, alloc/free counters | `backends/mock-accel/src/lib.rs` | `cargo test -p mock-accel`; bit-exact f32 vs scalar order, prepared bound equals allocated bytes, timeout/poison semantics |
| X4 | Exec-graph contract-aware eligibility hook and token/max-batch filtering; tests | `crates/exec-graph/src/scheduler.rs`, `crates/exec-graph/src/tests.rs` | `cargo test -p exec-graph`; eligibility closure can reject/fallback a node with reason; no existing placement behavior changes when no hook is supplied |
| X5 | Inference-core accelerator lifecycle core without routing: read-only weight visitor, `AcceleratorConfig`, `BackendMemory` bridge, `plan_with_accelerator`/`attach_accelerator`/`detach_accelerator`, prepared table, activation buffers, memory fill, attach/plan tests with mock | `crates/inference-core/src/lib.rs`, `crates/inference-core/src/qwen35.rs`, `crates/inference-core/src/memory.rs`, `crates/inference-core/Cargo.toml`, `Cargo.lock`, `crates/inference-core/tests/accelerator_plan.rs` (new) | `cargo test -p inference-core --test accelerator_plan`; ledger admit precedes mock allocate, plan bytes equal allocation, detach frees/releases, default plan unchanged |
| X6 | Multi-backend `ScheduledBackends` for Llama: dual executor dispatch, device activation movement, placement with contract filter, fallback counting, timeout poison/quarantine, typed failure and Conversation rollback, counters/provenance plumbing; host tests | `crates/inference-core/src/lib.rs`, `crates/inference-core/src/conversation.rs`, `crates/inference-core/tests/accelerator_dispatch.rs` (new), `crates/inference-core/tests/accelerator_zero_alloc.rs` (new) | `cargo test -p inference-core --test accelerator_dispatch --test accelerator_zero_alloc`; no-accel bytes/tokens/plan identical, exact mock bit-exact, fallback/timeout/cancel tests, zero alloc per token |
| X7 | Qwen3.5 projection-only acceleration on the same dispatch path; recurrent/conv/attention ops stay CPU; tests | `crates/inference-core/src/qwen35.rs`, `crates/inference-core/src/lib.rs`, `crates/inference-core/tests/qwen35_accelerator.rs` (new) | `cargo test -p inference-core --test qwen35_accelerator`; only `MatMul` nodes routed, token parity and recurrent/conv state match CPU, qwen parity/zero-alloc tests stay green |
| X8 | Excluded Android OUNPU adapter implementing `AcceleratorBackend`/prepared weight contract + additive Android engine hooks (no default behaviour change) and host tests | `integrations/ounpu-android/Cargo.toml` (new), `integrations/ounpu-android/Cargo.lock` (new), `integrations/ounpu-android/src/lib.rs` (new), `integrations/ounpu-android/src/adapter.rs` (new), `integrations/ounpu-android/src/host_tests.rs` (new), `platform/android/Cargo.toml` (rlib crate-type if needed, no OUNPU dependency), `platform/android/src/engine.rs` (additive opt-in hook/ledger bridge) | `cargo test` in adapter host workspace + existing `platform/android` host tests; no device execution; device/Vulkan PENDING |
| X9 | Excluded bare-metal OUNPU adapter over C21-3 portable subset + additive kernel hook (default kernel manifest unchanged) and host/QEMU tests | `integrations/ounpu-kernel/Cargo.toml` (new), `integrations/ounpu-kernel/Cargo.lock` (new), `integrations/ounpu-kernel/src/lib.rs` (new), `integrations/ounpu-kernel/src/adapter.rs` (new), `integrations/ounpu-kernel/src/host_tests.rs` (new), `kernel/src/infer.rs` (additive OUNPU-agnostic attach/config hook if the integrated image needs it) | adapter host tests; QEMU/kernel build only if host allows; hardware NOT TESTED |
| X10 | Verify stages proving default graphs never resolve OUNPU and opt-in adapter builds separately; evidence/status update of this design after implemented steps | `tools/verify.sh`, `tools/ci/nostd.sh` (if a new no_std stage is added), `docs/phase21/accelerator-dispatch.md` (status/evidence update after each landed step, not before) | `tools/verify.sh` and `tools/verify.sh --strict` where inputs exist; default root/kernel/Android build with OUNPU unreachable |

Open items requiring orchestrator decision before X2/X4: approve the additive
backend-api names/field (`MatMulActivation`, `q8_0_f32_activation`,
`WeightRequest`, `prepare_weight`, `MatMulPrepared`) and the additive
scheduler eligibility hook; confirm that when an accelerator is primary,
non-projection nodes are intended to be reported as explicit capability-gap
fallbacks (current `with_primary` semantics, `scheduler.rs:505-511,570-609`)
rather than silent normal CPU placement; and confirm that exact-policy
fallback refuses Q8_0 f32-activation CPU fallback as `NumericalRefusal` under
C21-5.


## 5. X10 result: OUNPU isolation gate

Added in step X10 on branch `p21/e`, status **HOST TESTED / PASS** (no device
or network access). The default-build graph is now guarded by
`tools/ci/ounpu-isolation.sh`, invoked as one stage from `tools/verify.sh`
(`tools/verify.sh:169`). It runs in about 0.5 s on the host and uses only
static manifest/lockfile analysis plus `cargo metadata --locked --offline
--format-version 1`; it never opens a network connection.

What the gate checks (C21-1, C21-2, C21-3):

1. **No default manifest/lockfile names OUNPU or an integration adapter.**
   Tracked manifests/lockfiles are discovered with `git ls-files` (not
   hardcoded), separated into `integrations/**` and everything else. For every
   `Cargo.toml`/`Cargo.lock` outside `integrations/`, the checker fails if a
   package name or dependency key/`package =` alias is `openunifiednpu`, an
   `ounpu-*`/`ounpu` package, or any package/directory discovered under
   `integrations/`; if a dependency's `git`/`registry`/`path`/`package` value
   references `OpenUnifiedNPU`; if a dependency path resolves into
   `integrations/` or an integration directory; or if a lockfile package name
   or source names one of those. TOML comments and documentation text are
   parsed away/ignored (so `platform/android/Cargo.toml`'s comment and
   `backends/mock-accel/Cargo.toml`'s description do not trip it).
2. **Root workspace keeps integrations excluded.** `Cargo.toml`'s
   `[workspace].exclude` must contain `"integrations"` and
   `[workspace].members` must not include an `integrations` path.
3. **Integration OUNPU dependencies are full-SHA pinned and consistent.**
   Inside `integrations/`, dependency keys/`package`/git/path referencing
   OUNPU (or another integration adapter) are classified; local adapter
   dependencies must be plain paths inside `integrations/`; external OUNPU
   dependencies must be git dependencies with a 40-hex `rev` and may not use
   `branch`, `tag`, `path`, or inherited `workspace = true` without a pinned
   workspace definition. Every integration workspace's revs must agree
   globally (zero, one or several integration workspaces are supported), and
   any integration `Cargo.lock` must have every external OUNPU package as a
   `git+...?rev=<40hex>#<40hex>` source matching its workspace manifest rev
   (rejecting branch/tag/short locks, `?rev`/`#` mismatch, or a lock-only rev).
4. **`cargo metadata --locked --offline` for every default workspace.** The
   root workspace and every non-integration workspace root discovered from a
   sibling `Cargo.lock` (currently root, `kernel`, `platform/android`,
   `platform/qemu-virt`, `platform/alioth`) are resolved offline/locked and
   their JSON package list is checked for an OUNPU/integration package name or
   an `OpenUnifiedNPU` source. Docs-only repro manifests with a `[workspace]`
   table but no default `Cargo.lock` are not treated as default workspaces.
   Metadata-command failure is also a stage failure.

**Self-test (`tools/ci/ounpu-isolation.sh --self-test`).** The self-test copies
the tracked manifests/lockfiles into a temp git tree, adds stub target files so
`cargo metadata --locked --offline` works on the manifest-only tree, and checks:
baseline PASS; zero-integration-workspaces PASS; multiple valid integration
workspaces PASS; and FAIL for each injected violation — root/kernel/Android
naming OpenUnifiedNPU/`ounpu-*`/an integration adapter, default lockfile naming
`ounpu-core`, root workspace dropping `"integrations"` from `exclude`,
integration short rev, integration `branch`/`tag`/`path` instead of `rev`, two
integration workspaces with different revs, integration lockfile rev differing
from manifest rev, and a fake `cargo` whose metadata JSON resolves an OUNPU
package despite clean manifests.

**Evidence (HOST TESTED, PASS).** Commands and observed results:

* `tools/ci/ounpu-isolation.sh` — PASS: 40 manifests, 6 lockfiles, 5 default
  workspaces metadata-checked, 1 integration manifest; reports integration pin
  `rev=361cc5230198d683d03e3084a714cbc7526858f2` for
  `integrations/ounpu-kernel`.
* `tools/ci/ounpu-isolation.sh --self-test` — PASS: 15 cases (baseline/zero/
  multiple valid + 12 injected-violation cases) in ~4.7 s.
* `tools/verify.sh` non-strict / new stage result: recorded in the Step X10
  completion report; the stage is wired at `tools/verify.sh:169`.

**Not verified / limitations.** This gate proves manifest/lockfile/metadata
isolation on the host; it does not build every target or prove a future
manifest outside `git ls-files` tracking (the check follows tracked and
untracked non-ignored files in the worktree) and does not replace C21-2's
integration workspace build/test (which uses the pinned OUNPU checkout). No
OUNPU checkout was edited or fetched in this step. The default graphs were not
compiled here beyond `cargo metadata --locked --offline`.
