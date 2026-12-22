# Phase 21 mission G/I design: unified memory, scheduling, paging and MoE

Status: **M1 design plus M2-M7 implemented on host**. This document defines
mission G ("unified memory and scheduling") and mission I ("paging and MoE
with accelerators") from `target/mission-workstreams.md`; it does not use the
letter G for the prefill GEMM workstream. Evidence tags follow C21-8: SOURCE VERIFIED, HOST TESTED, EMULATED,
PHYSICAL VERIFIED, PENDING. Results follow PASS / FAIL / SKIPPED / BLOCKED /
NOT TESTED. All code statements in §1 are SOURCE VERIFIED from the working tree
at `6a38b40` (the M1 baseline audit); every test named there is HOST TESTED in
this tree unless marked otherwise. Design text in §2-§8 is the proposed
behavior; §7.1 records what M2-M7 actually delivered. M2-M7 are **HOST TESTED**
with `mock-accel` and synthetic fixtures only — no new hardware verification
was performed in these steps, and real-device behavior remains **PENDING /
NOT TESTED** (§8). Contracts C21-1..C21-10 and
the X1 placement/fallback decisions stay in
force.

Audit convention: **EXISTS** = the item exists and is host-tested for its
stated scope; **PARTIAL** = primitives or one path exist, but mission G/I scope
(accelerator/paged/model integration or per-class accounting) is incomplete;
**MISSING** = no code path does it.

## 1. Audit (mission G + mission I)

Counts: mission G **7 EXISTS / 13 PARTIAL / 14 MISSING** (34 items); mission I
**6 EXISTS / 7 PARTIAL / 4 MISSING** (17 items); combined **13 EXISTS / 20
PARTIAL / 18 MISSING** (51 items).

### 1.1 Mission G: unified memory and scheduling

| ID | Item | Status | File:line evidence and scope note |
|---|---|---|---|
| G-1 | Resident weights tracked | EXISTS | `crates/inference-core/src/memory.rs:86-117` (`fill_model_weights`; non-matrix tensors under `Weights`); categories `crates/telemetry/src/memory.rs:19-32`. |
| G-2 | Paged weights tracked | EXISTS | `crates/inference-core/src/memory.rs:130-139` (`cache_live_bytes + small_weight_bytes` -> `Weights`, header -> `Metadata`; `StorageCache` stays 0); paged driver `crates/inference-core/src/weights.rs:161-248`; test `memory.rs:675-743`. |
| G-3 | CPU prepared weights tracked | EXISTS | In-place CPU repacks -> `RepackedWeights` (`memory.rs:71-77`; `crates/inference-core/src/repack.rs:65-120`); OUNPU CPU adapter prepared copies charged to `BackendBuffers` (`lib.rs:2279-2324`; `integrations/ounpu-android/src/adapter.rs:860-905`). |
| G-4 | GPU prepared weights tracked | PARTIAL | Vulkan adapter exists (`integrations/ounpu-android/src/adapter.rs:25-63,171-199,251-254`); every prepared bound is charged only to generic `BackendBuffers` (`crates/inference-core/src/lib.rs:2279-2324`; `telemetry/src/memory.rs:19-32`); OUNPU's runtime `prepared_memory_budget`/`prepared_bytes` is a separate cap (`adapter.rs:42,191,880-895`), not a per-device ledger class. |
| G-5 | DSP prepared weights tracked | MISSING | No DSP `AcceleratorBackend` in `integrations/` (only `ounpu-android` CPU/Vulkan and `ounpu-kernel` CPU); legacy Android NPU module is explicitly not wired (`platform/android/src/npu/mod.rs:9-12`) and its HVX FFI uses a separate i8 seam (`platform/android/src/npu/ounpu_ffi.rs:32-34,363-380`). |
| G-6 | KV and recurrent state tracked | EXISTS | `crates/inference-core/src/memory.rs:148-163`; Qwen parts `crates/inference-core/src/qwen35.rs:4554-4560`; categories `KV_CACHE`, `RECURRENT_STATE`, `CONV_HISTORY`. |
| G-7 | Device buffers tracked | PARTIAL | Activation input/output and host staging are planned and admitted before allocate (`crates/inference-core/src/lib.rs:1637-1670,2326-2425`); one undifferentiated `BackendBuffers` bucket, no per-device/per-buffer class. |
| G-8 | DMA buffers tracked | MISSING | No DMA category or ledger entry (`crates/telemetry/src/memory.rs:19-32`); kernel disk DMA (`kernel/src/disk_mode.rs:190-205`) and alioth USB DMA pool (`platform/alioth/src/usb/mod.rs:27-32`) are raw allocations outside the ledger. |
| G-9 | Expert caches tracked | PARTIAL | Paged expert rows use the general frame cache (`crates/paged-weights/src/cache.rs:873-965`) and are counted only as paged `Weights` (`memory.rs:130-139`), with no expert-cache split/budget; resident expert stacks fall into `Weights` non-matrix (`lib.rs:480-495`; `memory.rs:114-116`). |
| G-10 | Worker scratch tracked | PARTIAL | Session scratch counted under `Scratch` (`memory.rs:148-161`; `qwen35.rs:2015-2040`); `WorkerLocal` stays 0 (`memory.rs:33-34,64`) and pool-owned scratch has no owner/ledger path. |
| G-11 | In-flight graph intermediates tracked | PARTIAL | Template graph tensors are host-borrowed with `bytes: 0` (`lib.rs:3026-3037`; `qwen35.rs:818-821`); fixed session scratch and accelerator activation I/O are counted (`lib.rs:2326-2425`), but there is no per-submission in-flight hold record/class. |
| G-12 | Avoid double-counting shared raw weights | EXISTS | Tied views deduplicated by `(ptr,len)` and `non_matrix = total - seen` (`memory.rs:98-116`); accelerator table deduplicates by identity (`lib.rs:2051-2105,2260-2310`); paged live cache not added to `StorageCache` (`memory.rs:127-137`). |
| G-13 | Account duplicate prepared weights across devices | MISSING | `Session` holds one `Option<AcceleratorState>` (`lib.rs:5442`) and one total `charged_bytes` exposed as one `BackendBuffers` add (`lib.rs:6378-6382`; `memory.rs:162`); no per-device-class prepared copy accounting. |
| G-14 | Enforce reservations before allocation | EXISTS | Session plan admission (`memory.rs:253-296`); accelerator `admit_and_charge` precedes every prepare/allocate (`lib.rs:2239,2279,2326,2362,2398,2410`); test `crates/inference-core/tests/accelerator_plan.rs:465-590`. Caveat: Android `EngineBackendMemory` admits without a cap when no budget is configured (`platform/android/src/engine.rs:54-75`). |
| G-15 | Coordinate model-level with runtime-level scheduling | PARTIAL | Placement is fixed at plan/attach (`lib.rs:6246-6300,3990-4024`); `ScheduledNodeBackends` binds placement to runtime fallback/poison (`lib.rs:4129-4236`); runtime WorkerPool/queue pressure never feeds back into placement and no dynamic replan exists. |
| G-16 | CPU-only mode | EXISTS | Default no-accelerator path uses `run_graph` (`lib.rs:6786-6945`); default `AcceleratorConfig` uploads nothing (`lib.rs:1558-1592`); tests `accelerator_plan.rs:405-460`, `accelerator_dispatch.rs:448-505`. |
| G-17 | GPU-preferred mode | MISSING | No placement-mode type or GPU preference; Vulkan exists only as an adapter config/feature (`adapter.rs:26-63,171-199`); every eligible node is forced to the attached backend (`lib.rs:3990-4022`). |
| G-18 | DSP-preferred mode | MISSING | No DSP adapter or preference path (`platform/android/src/npu/mod.rs:9-12`). |
| G-19 | Hybrid automatic mode | MISSING | No cost-driven automatic mode; both Llama and Qwen planners force the attached backend as primary (`lib.rs:3990-4022`; `qwen35.rs:970-1003`). |
| G-20 | Independent prefill and decode placement | PARTIAL | Llama has separate prefill/decode plans and token kinds (`lib.rs:3648-3651,3908-3925,4039-4064`), but both use the same forced-primary policy; Qwen has one plan per layer template shared by prefill/decode (`qwen35.rs:1701-1705,4776-4800`). |
| G-21 | Storage prefetch and compute overlap | PARTIAL | Prefetch APIs exist (`crates/paged-weights/src/cache.rs:917-965`; `crates/inference-core/src/moe.rs:912-934`), but are synchronous and never overlapped with compute; model-store trait prefetch is a stub (`crates/model-store/src/provider.rs:101-102`). |
| G-22 | Bounded work queues | MISSING | Execution is a sequential `while let Some` ready-node loop (`crates/exec-graph/src/scheduler.rs:932-1115`); mock/adapter fence logs are unbounded `Vec`s (`backends/mock-accel/src/lib.rs:126-138`; `adapter.rs:135-148`); no work queue. |
| G-23 | Backpressure | PARTIAL | Ledger/cache admission refuses explicitly (`crates/telemetry/src/memory.rs:149-168`; `cache.rs:740-754`); no submission-queue backpressure or bounded producer/consumer handshake. |
| G-24 | Memory-pressure-aware placement | MISSING | Scheduler inputs are profiles/costs/thermal/policy only (`scheduler.rs:480-522`); production planners pass `ThermalSnapshot::UNKNOWN` (`lib.rs:4008`; `qwen35.rs:988`) and never inspect ledger pressure per node; attach is all-or-nothing (`lib.rs:6262-6300`). |
| G-25 | Thermal-aware limits | PARTIAL | Scheduler captures frequency/temperature and derates cost (`scheduler.rs:153-209,443-476`); fail-closed guard is a `StepHook` (`crates/benchmark/src/thermal_guard.rs:175-212,824-828`); no accelerator thermal limit and production plans pass `UNKNOWN` (`lib.rs:4008`; `qwen35.rs:988`). |
| G-26 | Preserve shared cDSP hardware arbitration | MISSING | No cDSP owner/arbiter in inference or scheduling; only platform protocol/register definitions (`crates/qcom-ipc/src/scm.rs:121-123`; `crates/qcom-ipc/src/ipcc.rs:53-54`) and the unwired legacy NPU seam (`platform/android/src/npu/mod.rs:9-12`). |
| G-27 | Prevent nested CPU pools oversubscribing cores | PARTIAL | OUNPU kernel adapter reuses the existing pool (`integrations/ounpu-kernel/src/adapter.rs:49-73`); Android OUNPU CPU bound device uses 1 thread (`adapter.rs:175`); each hosted `ThreadPool::new` independently sizes threads with no cross-pool budget (`platform/hosted/src/lib.rs:450-515`); QEMU has only a participant mask (`platform/qemu-virt/src/worker.rs:327`). |
| G-28 | Concurrent CPU + GPU investigation | MISSING | Nodes execute and wait sequentially (`scheduler.rs:950`; `lib.rs:2556-2572`); no cross-device concurrent pipeline. |
| G-29 | Concurrent CPU + HVX investigation | MISSING | Same sequential loop; no native HVX backend is wired (G-5, G-26). |
| G-30 | Concurrent storage + CPU investigation | MISSING | Paged reads happen synchronously inside pin/fetch (`cache.rs:699-815`); no overlap with CPU compute. |
| G-31 | Concurrent storage + accelerator investigation | MISSING | Paged accelerator execution is refused (`lib.rs:2057-2060`); no overlap path. |
| G-32 | Concurrent MoE expert processing | MISSING | Expert loop is sequential over `route.choices()` (`moe.rs:750-793`); `MoeFfn` is one CPU node (`lib.rs:4953-5035`). |
| G-33 | Choose CPU-only when measured overhead outweighs benefit | PARTIAL | Cost model exists (`scheduler.rs:443-476,665-693`) and treats unmeasured timing as `UNMEASURED_COST_NS` (`scheduler.rs:43,459`), but inference planners force primary (`lib.rs:4012`; `qwen35.rs:992`). Orchestrator measurement 2026-12-19 (§3) shows per-op offload loses badly; no host-run gate enforces CPU default yet. |
| G-34 | Do not equate higher utilization with faster inference | PARTIAL | No utilization input drives scheduling; cost uses supplied measured timings (`scheduler.rs:443-476`), reports count logical ops per backend (`lib.rs:1782-1795`); no device latency/energy validation in this tree, hardware comparison PENDING (§8). |

### 1.2 Mission I: Qwen, paging and MoE integration

| ID | Item | Status | File:line evidence and scope note |
|---|---|---|---|
| I-1 | Preserve paged inference and MRU optimization | EXISTS | `EvictionPolicy::{Lru,Mru}` and setter (`cache.rs:73-80,286-290`); eviction (`cache.rs:699-740`); MRU test `crates/paged-weights/tests/provider.rs:685`; CPU paged driver (`weights.rs:254-350`; `qwen35.rs:5185`). |
| I-2 | Accelerator execution with resident weights | EXISTS | Resident projections prepared at attach (`lib.rs:564-606,2227-2324`); routed Llama/Qwen `MatMul` (`lib.rs:4129-4236`; `qwen35.rs:3308,4162`); exact-f32 mock bit-equality tests `accelerator_dispatch.rs:508-587`, `qwen35_accelerator.rs:588-681`; embeddings/norms/MoE/state stay CPU. |
| I-3 | Accelerator execution with paged weights | MISSING | Explicit refusal `"paged weights are not supported with an accelerator"` (`lib.rs:2057-2060`); paged matmul path is CPU-only `matmul_pooled` (`weights.rs:161-248`); Qwen paged output is direct CPU path (`qwen35.rs:5185`). |
| I-4 | Hybrid residency | MISSING | Same paged refusal; all eligible resident matrices are prepared eagerly or none, with no resident/paged-per-layer split. |
| I-5 | Layer-wise prepared kernels | PARTIAL | Per-matrix prepared slots and adapter preparation (`lib.rs:1814-1830`; `adapter.rs:865-905`); all eligible matrices are prepared eagerly in one attach pass (`lib.rs:2227-2324`), not per layer with streamed lifetime. |
| I-6 | Accelerator execution with expert-aware paging | PARTIAL | CPU expert-aware paging exists (`cache.rs:873-965`; `moe.rs:628-694,826-934`; bit-exact paged test `moe.rs:2088-2226`); no accelerator MoE path (`llama_node_eligible` accepts only `MatMul`, `lib.rs:3895-3965`) and paged loader supports llama/qwen35 only (`lib.rs:1046-1080`). |
| I-7 | Pin source pages for required lifetime | PARTIAL | CPU `PinnedRows` pins frames for a tile matmul (`cache.rs:828-915,989-1044`; `weights.rs:210-246`); no paged accelerator pin/hold path, and the RAII lease cannot outlive a timeout borrow as-is. |
| I-8 | Reserve destination and staging memory | PARTIAL | Resident attach plans/admit-charges activation and host staging before allocation (`lib.rs:2326-2425`); no paged destination/region or per-tile staging reservation. |
| I-9 | Upload only required weight regions | MISSING | Attach uploads every eligible resident projection as a full matrix via `prepare_weight(request, data)` (`lib.rs:2279-2324`); no row-span/expert-region upload API. |
| I-10 | Retain prepared weights when beneficial | PARTIAL | Resident prepared handles are retained session-long until detach (`lib.rs:2227-2324,6321-6375`); OUNPU runtime bounds prepared bytes (`adapter.rs:42,191,880-895`); no benefit policy or bounded paged prepared cache. |
| I-11 | Prevent cache eviction while DMA/execution in flight | PARTIAL | Eviction skips pinned frames (`cache.rs:715-740`) and invalidate refuses pinned frames (`cache.rs:970-983`); mock refuses freeing in-flight handles (`backends/mock-accel/src/lib.rs:885-892`); no paged accelerator/DMA pin integration or timeout-retained source pin. |
| I-12 | Release resources after confirmed completion | PARTIAL | `release_all` frees and releases ledger only on successful free (`lib.rs:1865-1970`); timeout poisons and detach returns `QuarantinedPending` (`lib.rs:6321-6360`; tests `accelerator_dispatch.rs:683-772`); paged source/destination path absent. |
| I-13 | MoE route before fetching weights | EXISTS | `prefetch_route` consumes an already-computed `Route` (`moe.rs:912-934`); Granite executor routes before expert FFN (`lib.rs:4999-5020`); paged test routes then prefetches (`moe.rs:2127-2161`); paged Granite model loading is not wired. |
| I-14 | MoE load active experts only | EXISTS | Paged expert path iterates only `route.choices()` (`moe.rs:750-793`); prefetch issues only selected experts' tiles (`moe.rs:928-932`; frame-count test `moe.rs:2161-2218`); resident Granite holds whole stacks (`lib.rs:762-790`), and no accelerator MoE path exists. |
| I-15 | MoE schedule independent expert work when safe | MISSING | Sequential choice loop (`moe.rs:750-793`); single `MoeFfn` node (`lib.rs:3500`) in sequential scheduler (`scheduler.rs:950`). |
| I-16 | MoE deterministic routing and accumulation semantics | EXISTS | Ties choose lower expert index and descending weights (`moe.rs:196-279`); zero output then `axpy(choice.weight, ...)` in selected order (`moe.rs:747-793`); tie test `moe.rs:1144`, paged/resident bit-exact test `moe.rs:2088-2226`. |
| I-17 | Qwen3.5 recurrent state on validated backend | EXISTS | C21-5; accelerator eligibility accepts only `MatMul` (`qwen35.rs:880-967`); DeltaNet/Conv/L2Norm/GatedSiLU stay CPU (`qwen35.rs:2842-3054,3288-3412`); bit-exact logits/state test `qwen35_accelerator.rs:588-681` and rollback test `:684-745`. |

## 2. Memory accounting

### 2.1 Ledger classes without breaking contract 5

`MemCategory` has 12 frozen discriminants (`crates/telemetry/src/memory.rs:19-33`;
`inference-core::memory` mirrors their order at `memory.rs:53-67`). Do not add
or reorder variants. Keep the public ledger `BackendBuffers` total, and add an
allocation-free sidecar breakdown inside `inference-core` (summing to the
`BackendBuffers` value) with these classes; `DeviceClass` is an additive
defaulted backend declaration (`Cpu`, `Gpu`, `Dsp`), not inferred from name.

| Class | Public category | Owner / rule |
|---|---|---|
| Resident raw weights | `Weights` / `RepackedWeights` | Unique tensor identity; tied views deduplicated by `(ptr,len)`; in-place repack is counted once under `RepackedWeights`, never also under `Weights`. |
| Paged weights | `Weights` + `Metadata` | Live unpinned/pinned frame bytes + small tensors + metadata; pinned bytes are a marked subset/view, not extra bytes; `StorageCache` stays 0. |
| CPU prepared | `RepackedWeights` for baremetal repacks; `BackendBuffers[Class::CpuPrepared]` for backend-owned copies | A backend-owned CPU copy is a real duplicate copy and is charged once per owning backend; raw source stays in raw weights. |
| GPU prepared | `BackendBuffers[Class::GpuPrepared]` | One row per `(weight_identity, backend_id)`; each actual prepared copy on GPU is charged, including the same weight prepared on both CPU and GPU. Sharing inside one backend counts once. |
| DSP prepared | `BackendBuffers[Class::DspPrepared]` | Same rule, keyed by DSP backend id/device class; absent until a DSP adapter exists. |
| Device buffers | `BackendBuffers[Class::DeviceBuffer]` | Backend handles for activations/outputs and future device KV; handle generation + owning backend id; separate from prepared weight rows. |
| Host staging | `BackendBuffers[Class::HostStaging]` | Backend transfer staging buffers; charged by exact bound before allocation. |
| DMA buffers | `BackendBuffers[Class::DmaBuffer]` | Added only when a real transport/DMA owner exists (platform-services contract B); owner + address-space range + byte len; current kernel/USB DMA pools are outside the ledger, so this row is 0 until wired. |
| Expert cache | View of paged `Weights` | Expert frame bytes are a tagged subset of the one frame cache, reported separately; resident expert stacks remain counted once in `Weights` non-matrix bytes. |
| Worker scratch | `Scratch` and `WorkerLocal` | Session scratch/staging under `Scratch`; pool-owned scratch under `WorkerLocal` keyed by pool owner; no overlap between the two. |
| In-flight intermediates | Hold view, not an extra storage class | Fixed graph intermediates are preallocated session scratch or the reusable activation device buffers already charged under their storage class. An in-flight hold is a reservation claim `{fence, node, handle(s), offset, len, storage_class}` over bytes already charged once; the report shows held bytes separately and never adds them to live totals again. Any future per-submission intermediate allocation is admitted into its storage class before allocation and held until confirmed completion. |

### 2.2 Reservation protocol and invariants

1. **Plan before allocate.** Compute exact upper bounds in a fixed-capacity,
   allocation-free plan (existing `AcceleratorPlan` pattern, `lib.rs:1637-1670`;
   add per-class entries and paged region/tile bounds). Query only
   `prepared_weight_bytes` / region bound and `capabilities`; no mutation.
2. **Reserve before allocate/pin.** For every unique resource in deterministic
   order call ledger `admit(bytes)` and, only on success, add to its
   category/class (`crates/telemetry/src/memory.rs:126-168`); then call the
   backend allocate/prepare or pin/upload. For paged work, first verify the
   provider cache can supply the frame without evicting a pinned frame
   (`cache.rs:740-754`), then admit destination/staging before upload. Refusal
   returns the existing typed `AdmissionRefused` / `OutOfMemoryBudget` path,
   rolls back already-created handles and pins, and makes no partial side effect.
3. **Complete or retain.** On healthy completion/free confirmation release the
   charge once (`lib.rs:1865-1970`). On timeout/poison keep every hold, handle,
   pin token and charge until completion is confirmed or explicit adapter
   quarantine/reset releases them (C21-6). Never free or
   release on a timeout.
4. **No double count.** `sum(sidecar classes) == BackendBuffers`; sidecar rows
   never add a byte already present in `Weights`/`RepackedWeights`; shared raw
   weights have one owner and in-flight holds add zero to live totals. Existing
   total invariant tests (`memory.rs:376-425`, `:675-743`) stay green, and the
   default no-accelerator ledger is byte-for-byte unchanged.

For multiple attached device classes, prepared entries are keyed by
`(weight_identity, device_class, backend_id)`: a weight prepared on CPU and on
GPU is charged twice (two actual copies), while the raw GGUF bytes are still
charged once. Current `Session` holds one accelerator (`lib.rs:5442`); the
sidecar supports per-class rows now so adding a second device later cannot
silently collapse duplicates.

## 3. Placement policy

Add an opt-in placement policy API for attached sessions while leaving the
default no-accelerator path and existing explicit-attach semantics unchanged:

* **CPU-only (default).** No accelerator attached, no prepared/device buffers,
  no routing; existing CPU-only output is bit-identical. With an explicitly
  attached backend, a `CpuOnly` policy places every node normally on CPU and
  never submits to the accelerator.
* **GPU-preferred / DSP-preferred.** Only nodes eligible for the named
  `DeviceClass` and exact contract go to that device; every other node is
  placed normally on CPU (X1 decision 2: placement, not a counted fallback).
  Preferred means the attached matching device is tried first; it does not
  waive capability, contract, memory or thermal checks.
* **Hybrid automatic.** Place on the accelerator only when a caller-supplied
  measured cost table contains a measured win over CPU for that phase/op/shape
  and device contract; otherwise choose CPU. Missing CPU or accelerator timing,
  a tie, or overhead (queue + transfer + sync + amortized preparation) that
  removes the win resolves to CPU. Never invent a timing or reuse another
  backend's sample. The existing scheduler cost model already has measured
  timings, queue/transfer/sync fields and `UNMEASURED_COST_NS`
  (`crates/exec-graph/src/scheduler.rs:43,73-92,443-476`), but production
  planners currently force the backend (`lib.rs:3992-4022`;
  `qwen35.rs:970-1003`); the policy replaces that force for new modes and
  admits the accelerator in the eligibility hook only for op kinds whose
  comparison is fully measured.
* **Separate prefill and decode.** Llama already has independent
  `prefill_layer_plan`/`decode_layer_plan` (`lib.rs:3648-3651,4039-4064`); add
  matching phase-specific placement for Qwen graphs and let each phase carry
  its own mode. Both plans are built once (no per-token planning or
  allocation); a phase whose mode is CPU-only or whose measurement loses
  stays on CPU while the other phase may use its own choice.
* **No mixed Q8_0 contract.** The X1 rule stays: a node placed on the
  accelerator under the Q8_0 f32-activation contract never falls back to the CPU
  SDOT Q8_0 kernel mid-turn; it fails with `NumericalRefusal`, rolls back to the
  committed boundary and may retry CPU-only after detaching
  (existing guard `lib.rs:4146-4155`). For the same reason,
  if prefill and decode placement would assign the same Q8_0 weights different
  contracts within one turn, planning refuses before execution with
  `NumericalRefusal`; exact f32 contracts may differ by phase/fallback per
  explicit policy. Q4_0/Q4_0x4/Q8_0x4/F16/K-quants are never reinterpreted as
  Q8_0 or accepted as Q8_0.

### 3.1 Placement inputs and safety rules

* **Measured cost table**: caller-supplied timings keyed by backend/device
  class, phase, op kind/shape and contract, plus measured submission/queue,
  sync and transfer costs. Missing entries are unmeasured and hybrid resolves
  them to CPU. No threshold or cost number is invented in this design.
* **Memory pressure**: before preparing/placing a region, evaluate the planned
  prepared + device + staging + in-flight hold demand against the ledger's
  budget/headroom/largest-free-block (`crates/telemetry/src/memory.rs:81-168`)
  and the backend's declared memory limit. Insufficient pressure makes hybrid
  keep that node on CPU; a preferred mode that cannot admit returns a typed
  admission refusal (or counted fallback only per policy) and never evicts
  pinned/in-flight work or silently shrinks the session plan. Placement
  decisions are made at plan/turn boundaries, not per token.
* **Thermal state**: `ThermalSnapshot` (temperature/frequency, existing
  `scheduler.rs:153-209`) may only derate cost or force CPU/refusal in hybrid;
  an active guard's throttle/stop decision is never bypassed and thresholds or
  policies are never weakened (C21-9; fail-closed guard
  `crates/benchmark/src/thermal_guard.rs:175-212,824-828`). Unknown sensor
  reads stay unknown, not optimistic. Thermal limits can restrict, never
  enable, accelerator placement.

### 3.2 Measurement evidence for the hybrid default (orchestrator)

Orchestrator measurement 2026-12-19, POCO F3 under Android (PHYSICAL;
SmolLM2-135M Q8_0, 133 prompt tokens, 1 CPU worker, projections on the named
backend, other ops native CPU): native CPU prefill 218.4 tok/s, decode 58.2
tok/s; OUNPU CPU backend prefill 36.7 tok/s, decode 26.0 tok/s, attach 72 ms;
OUNPU Vulkan prefill 5.8-5.9 tok/s, decode 5.1-5.2 tok/s, attach 670-852 ms.
Per-operation offload loses by a wide margin on this path, so hybrid automatic
**must choose CPU** here. No step in this plan is justified by faster per-op
offload. Before GPU/DSP placement could pay, the design would need whole-layer
or whole-graph submission on the device without per-op host round trips
(prepared weights resident for the layer, bounded waits only at layer/turn
boundaries, no per-matrix host write/read/submit/wait), plus device
measurements showing a wall-time win; that is PENDING (§8) and out of scope
for M2-M7.

## 4. Paged weights + accelerator

Paged accelerator execution is currently absent (`lib.rs:2057-2060`); this
design adds it behind an additive region-prepared contract (proposed backend
request carrying weight identity, source row range `[row_start,row_end)`, shape,
dtype/activation contract and exact prepared bound; default implementations
reject it so existing adapters keep compiling). The paged provider keeps
ownership of source frames; the backend owns only admitted prepared/staging/
device buffers.

1. **Pin source pages for the required lifetime.** Acquire `RowSpan` /
   `ExpertRowSpan` tiles through the existing pin path (`cache.rs:828-915`).
   Add an owned pin-token form to `PagedWeights` (additive; existing RAII
   `PinnedRows` stays for CPU) so a hold survives a function return, timeout or
   poisoned backend without `unsafe`. Keep the pin until (a) upload/copy into
   backend memory is confirmed complete and the source bytes are no longer
   needed, or (b) if a future DMA path reads host memory directly, until the
   execution fence is confirmed complete. Release on healthy completion,
   failure before submission, or explicit confirmed teardown.
2. **Admit destination and staging before allocation.** For each tile compute
   exact destination prepared-region and host staging bounds, admit/charge both
   in the class sidecar before any backend allocation/upload, and check the
   paged cache can supply frames without evicting a pinned frame
   (`cache.rs:740-754`). Refusal releases pins and returns typed
   `AdmissionRefused` with no backend call.
3. **Upload only required regions.** Fetch/pin only the row spans needed for
   the current layer/projection/expert (`RowSpan`/`ExpertRowSpan`), prepare or
   copy only that region, and execute the prepared row range. Never upload a
   whole paged matrix for one tile. Only the active expert spans are pinned
   and uploaded (see §5).
4. **Retain only when beneficial.** An optional bounded prepared-region cache
   (fixed capacity, keyed by tensor/expert/row range/contract/backend class)
   may retain a region only when a supplied reuse/benefit setting or measured
   cost table predicts reuse saves time; otherwise release it after use. A
   cached region has the same ledger charge and hold discipline; eviction is
   allowed only when it is not in flight/pinned, and its ledger charge is
   released only after backend `free` succeeds.
5. **No eviction in flight.** Source frames are evicted only when their pin
   count is 0 (`cache.rs:715-740`); destination/staging/prepared entries are
   protected by their active hold and the in-flight table. A full cache returns
   `PagedError::Pinned`/`BudgetTooSmall` instead of evicting held data.

### 4.1 Failure, timeout, release and poisoned device

* **Failure before submission:** drop/rollback acquired pins through the owned
  token, free any destination/staging handles that were allocated only after
  backend free confirms, release their ledger charge, and return the typed
  backend error. If a backend error is marked sticky/poisoned, follow the
  poisoned rule below.
* **Timeout after submission:** never assume the device stopped (C21-7). Retain the source pin token when the source is still
  referenced, retain destination/staging handles and pending fence, leave their
  ledger charges in place, mark the backend sticky poisoned, record the fence
  and its hold set, and fail/roll back the turn per C21-6. No output is read
  and no handle/pin/charge is released. Confirmed completion later (poll/wait
  success) releases holds, then frees and releases charges; an explicit
  adapter reset/quarantine is the only other way to abandon unreleased fences
  (mock precedent `backends/mock-accel/src/lib.rs:382-443`).
* **Poisoned device:** a sticky poisoned backend refuses all new submissions,
  pins, uploads and admissions before resource acquisition; detach returns
  `QuarantinedPending` without freeing handles or releasing charges
  (`lib.rs:6331-6360`), and `Drop` does not release poisoned state
  (`lib.rs:1966-1972`). A Q8_0 f32 node cannot fall back to CPU SDOT; it fails
  `NumericalRefusal` and rolls back. Exact f32 fallback only under explicit
  policy from the still-valid host input. CPU-only retry requires detach/reset
  of the quarantined backend or a new session after the turn boundary.

## 5. MoE and Qwen3.5 recurrent state

* **Route before fetch, active experts only.** Router logits and routing stay a
  deterministic CPU step (`moe.rs:202-280,505-535`). Only after `Route` exists
  may the paged/accelerator path pin, prefetch, upload or prepare gate/up/down
  regions for `route.choices()` (existing active-only tests
  `moe.rs:2161-2218`); shared-expert weights are the only always-active extra.
  No speculative fetch of unselected experts.
* **Deterministic accumulation.** Keep selected order (descending weight,
  lower expert index on ties) and exact accumulation order: zero output, then
  `axpy(choice.weight, expert_out, out)` for choices in route order
  (`moe.rs:196-279,747-793`). If independent expert work is allowed later, give
  each choice a private preallocated scratch slot, compute concurrently only
  independent gate/up/down/submission pairs with no shared destination, and
  perform the final accumulation in the canonical route order on one thread;
  no atomics or completion-order reduction. An accelerator contract may be
  used only under the same C21-5/contract rules as dense projections; if exact
  bit identity is not guaranteed, it is opt-in with a documented bound and not
  the default. Acceleration does not change routing/accumulation semantics.
* **Independent expert work when safe.** The single-accelerator UI path stays
  sequential unless a backend declares asynchrony and a bounded in-flight
  window admits the work (§6); current OUNPU Android adapter declares
  `asynchronous: false` (`adapter.rs:256-277`) and the per-op measurement
  (§3.2) shows no win, so production default remains sequential. Host tests
  may exercise an async mock with reversed completion order and assert
  bit-identical output to the sequential order.
* **Qwen3.5 recurrent state** stays on the validated CPU backend: only
  `NodeOp::MatMul` projections are accelerator-eligible (`qwen35.rs:880-967`);
  `DeltaNetStep`, `ConvSilu`, `L2Norm`, `GatedSilu`, attention/KV and recurrent
  buffers remain CPU (`qwen35.rs:2842-3054,3288-3412`; C21-5). Paged/MoE work must not route or move this state; existing
  bit-exact state/rollback tests (`qwen35_accelerator.rs:588-745`) remain
  gates, and no OUNPU DeltaNet op is assumed.

## 6. Bounded queues, backpressure and storage prefetch overlap

**Worth building now (host-testable with `mock-accel`, safety/accounting value,
no per-op speedup claim):**

1. **Fixed-capacity in-flight submission table.** A fixed array (capacity
   supplied at attach; default capacity 1 preserves the current synchronous
   one-submission-per-node behavior) recording fence, node, referenced handles,
   source pin tokens, destination/staging class reservations, and wait budget.
   Admission checks a free slot and reserves ledger/pins before submit; release
   only on confirmed completion/quarantine. This closes the unbounded fence
   logs (`backends/mock-accel/src/lib.rs:126-138`; `adapter.rs:135-148`) and
   makes timeout holds explicit without per-token allocation or new deps.
2. **Explicit backpressure/refusal.** When the table is full, ledger admits
   less than the planned bound, or a paged cache cannot supply a tile without
   evicting a pinned frame, return the existing typed refusal paths
   (`FallbackReason::AdmissionRefused`, `memory.rs:149-168`,
   `PagedError::Pinned`/`BudgetTooSmall`, `cache.rs:740-754`) and do not block
   indefinitely, allocate, evict held data, or silently retry. Under
   `FallbackPolicy::Disabled` this fails the turn; under per-op policy it is
   counted once; Q8_0 f32 nodes remain non-fallback (`NumericalRefusal`).
3. **Bounded prefetch admission.** Keep the existing synchronous prefetch
   primitives bounded by cache budget/bytes and pin discipline
   (`cache.rs:917-965`); admit any prefetch destination through the same
   table/ledger rules and let cancellation stop before each read. A host test
   can assert that a prefetch never evicts a pinned/in-flight frame and never
   causes an allocation on the decode path.

**Not worth building now (with reason):**

* **Asynchronous storage/compute overlap pipeline or background prefetch
  thread**: `ShardStore` is synchronous, `std` threads would violate the
  `no_std` constraint, and no host or device measurement shows paged storage
  overlap is the bottleneck; keep synchronous prefetch hooks. Revisit only
  with an owner-measured paged/UFS window.
* **Performance-oriented multi-submission accelerator overlap / per-op offload
  queue tuning**: the orchestrator measurement (§3.2) shows per-op offload
  loses by a wide margin on Vulkan and OUNPU CPU; the OUNPU adapter is
  synchronous (`adapter.rs:256-277`). Queue capacity >1 is retained only as a
  bounded safety/test hook for future async backends, not as an optimization.
* **Wide multi-device concurrency (CPU+GPU, CPU+HVX, storage+accelerator)**:
  one accelerator can attach (`lib.rs:5442`), no native HVX backend is wired,
  and scheduling atomic per node is deliberate (`scheduler.rs:369`); needs
  device measurements and platform work (PENDING).
* **Dynamic per-token queue/prepared eviction or thermal-driven re-placement**:
  breaks zero-decode-allocation and committed-boundary rules; thermal guard
  stays authoritative and fail-closed, never weakened.

## 7. Steps M2-M7 (each one reviewable commit)

All steps run `cargo fmt --all`, workspace clippy `-D warnings`, touched-crate
tests and existing CPU-only parity/zero-allocation gates; no new dependencies;
changed crates remain `no_std` compatible (`alloc` where already used); mock
execution is never reported as hardware verification (C21-8). Every step keeps
CPU-only outputs bit-identical and zero allocations per decode token.

| Step | Purpose | Exact files to change | Tests and pass criteria |
|---|---|---|---|
| M2 | Per-class memory accounting sidecar, reservation protocol, in-flight holds; additive defaulted `DeviceClass` on backend trait | `crates/backend-api/src/{backend.rs,capabilities.rs,lib.rs}`, `crates/inference-core/src/{memory.rs,lib.rs}`, `crates/inference-core/tests/{accelerator_plan.rs,accelerator_memory.rs (new)}`, `integrations/ounpu-android/src/{adapter.rs,host_tests.rs}` | `cargo test -p backend-api -p inference-core --test accelerator_plan --test accelerator_memory`; sidecar sums to `BackendBuffers`, shared raw weight counted once, CPU/GPU duplicate prepared copies charged per class, admit precedes mock allocate, timeout/quarantine retains holds/charges, healthy detach releases, default no-accel ledger byte-identical, zero decode alloc. |
| M3 | Additive placement modes (CPU-only, GPU/DSP-preferred, hybrid automatic), separate prefill/decode plans, measured-cost/memory-pressure/thermal inputs | `crates/inference-core/src/{lib.rs,qwen35.rs}`, `crates/inference-core/tests/{accelerator_placement.rs (new),accelerator_dispatch.rs,accelerator_plan.rs}`, `backends/mock-accel/src/lib.rs` | `cargo test -p inference-core --test accelerator_placement --test accelerator_dispatch`; synthetic cost table: hybrid picks CPU on missing/tie/worse cost and accelerator only on measured win; preferred places only matching class/eligible contracts; prefill/decode plans independent; Q8_0 mismatch/fallback refused `NumericalRefusal`; pressure refusal allocates nothing; thermal only demotes; CPU-only path bits/plan unchanged, zero alloc. |
| M4 | Paged + accelerator execution: owned pin tokens, region-prepared contract, destination/staging admission, region-only upload, bounded beneficial retention, timeout/poison quarantine | `crates/backend-api/src/{backend.rs,graph.rs,capabilities.rs,lib.rs,tests.rs}`, `crates/paged-weights/src/cache.rs`, `crates/inference-core/src/{lib.rs,memory.rs,weights.rs,paged_accel.rs (new)}`, `crates/inference-core/tests/accelerator_paged.rs (new)`, `backends/mock-accel/src/lib.rs` | `cargo test -p paged-weights -p backend-api -p mock-accel -p inference-core --test accelerator_paged`; synthetic Llama/Qwen paged exact-f32 mock matches CPU bit-for-bit with only required row regions requested; source pin >0 across upload/submit/wait then 0 after confirmed completion; staging/destination charged before mock allocate; cancel/failure unpins and releases; timeout poisons, retains pin token/handles/charges, pinned frame cannot be evicted under pressure, detach `QuarantinedPending`, completion/quarantine then free/release; existing paged MRU/CPU tests green; zero decode alloc. |
| M5 | Bounded in-flight submission table, explicit backpressure/refusal, quarantine release path (no overlap speed work) | `crates/backend-api/src/{backend.rs,lib.rs,buffer.rs}`, `crates/inference-core/src/{lib.rs,memory.rs,paged_accel.rs}`, `crates/inference-core/tests/{accelerator_dispatch.rs,accelerator_backpressure.rs (new)}`, `backends/mock-accel/src/lib.rs` | `cargo test -p backend-api -p mock-accel -p inference-core --test accelerator_backpressure`; capacity-1 default matches existing synchronous behavior; full table/ledger/cache refusal returns typed `AdmissionRefused`/`Pinned` with zero new allocation/submission and fallback counted once or disabled error; poison/timeout retains holds; confirmed completion or quarantine releases; no unbounded growth over many turns; `accelerator_dispatch`/zero-alloc tests stay green. |
| M6 | MoE route-first active-only paged/accelerator helper with deterministic accumulation; optional async independent work via M5 window; Qwen recurrent-state regression guard | `crates/inference-core/src/{moe.rs,lib.rs,paged_accel.rs,qwen35.rs}`, `crates/paged-weights/src/header.rs`, `crates/inference-core/tests/{accelerator_moe.rs (new),qwen35_accelerator.rs}` | `cargo test -p inference-core --test accelerator_moe --test qwen35_accelerator`; paged synthetic MoE fetches only selected expert row spans after route; route ties and accumulation output bit-identical to resident/CPU; rejected/unselected expert tiles never read; async-mock reversed completion order matches sequential order when enabled; Qwen DeltaNet/Conv state and logits remain bit-identical and never handed to accelerator; default CPU MoE parity golden unchanged; zero decode alloc. |
| M7 | Adapter/integration wiring for device classes, reservation/breakdown hooks and typed paged-unsupported host contract; evidence update | `integrations/ounpu-android/src/{adapter.rs,host_tests.rs}`, `integrations/ounpu-kernel/src/{adapter.rs,host_tests.rs}`, `platform/android/src/engine.rs`, `kernel/src/infer.rs`, `docs/phase21/memory-scheduling.md` (status/evidence update) | Host tests in both integration workspaces and Android/kernel host suites; adapters report explicit device class, call reservation/breakdown hooks before prepare, and reject paged region requests cleanly until device support exists; default root/kernel/Android graphs still resolve no OUNPU (`tools/verify.sh` / isolation gate), CPU-only outputs bit-identical, zero decode alloc; hardware results remain NOT TESTED/PENDING. |

### 7.1 Delivered status and evidence (M2-M7)

All entries below are **HOST TESTED** on this host with `mock-accel`, synthetic
GGUF fixtures or host unit tests. Nothing in M2-M7 is a new **PHYSICAL
VERIFIED** result or a performance claim; device behavior remains **PENDING /
NOT TESTED** as listed in §8. CPU-only default output and zero decode
allocation are preserved by the existing host parity/zero-alloc gates.

| Step | Delivered commits / code | Host evidence (HOST TESTED) | Hardware status |
|---|---|---|---|
| M2 | M2a `09092fa`, M2b `c575462`, M2c `e72ad03`, merge `ea91ddd`: additive `DeviceClass`, per-class `BackendBufferBreakdown` sidecar, reservation protocol, in-flight holds | `cargo test -p backend-api -p mock-accel -p inference-core`: `accelerator_memory` checks class mapping, sidecar sum equals `BackendBuffers`, per-class CPU/GPU prepared copies, timeout/quarantine holds and healthy detach; `accelerator_plan` checks every mock `prepare_weight`/`allocate` is immediately preceded by its `admit_and_charge` reservation; default no-accel ledger is unchanged | PENDING: no device prepared-size or memory-pressure measurement; accounting uses declared bounds only |
| M3 | `94cfb5c`, `1ccc035`: placement modes, separate prefill/decode plans, caller costs, pressure/thermal demotion, Q8_0 phase-contract refusal | `cargo test -p inference-core --test accelerator_placement --test accelerator_dispatch --test qwen35_accelerator`: synthetic cost tables select CPU on missing/tie/worse cost and accelerator only on measured win; preferred requires matching class; pressure refuses before allocation; thermal only demotes; CPU-only is the default; exact-f32 mock and Qwen bit parity | PENDING: no new real Vulkan/DSP/hybrid device run; §3.2's existing device measurement remains the basis for CPU default, and whole-layer submission needs device work |
| M4 | `1334d00`, `9ab596b`, `5bd5f74`, `c68d18f`, review fixes `25eb119`, `3a9985b`, `e8043c2`, `3b8f5c3`, `0aea8c6`, `8012832`, `f3a410e`, `19d9903`: owned pin tokens, additive region-prepared contract, region upload, destination/staging admission, bounded retention, timeout/quarantine | `cargo test -p paged-weights -p backend-api -p mock-accel -p inference-core --test accelerator_paged`, plus `accelerator_zero_alloc`/`paged_accel_zero_alloc`: synthetic Llama/Qwen paged exact-f32 mock matches CPU bit-for-bit; only required row regions requested; pin held through upload/submit/wait then released; every region prepare preceded by matching admission; timeout retains pins/handles/charges and detach reports `QuarantinedPending`; zero decode alloc; CPU paged MRU tests stay green | PENDING: no physical paged accelerator execution, poison recovery or storage overlap; OUNPU adapters reject paged regions (M7c) |
| M5 | `5fe0e5b`, `b3c06d4`, `910c2d1`, `3a8976e`: bounded in-flight submission table, explicit backpressure/refusal, bounded prefetch admission, quarantine release only after confirmed stop/reset | `cargo test -p inference-core --test accelerator_backpressure --test accelerator_dispatch --test accelerator_memory --test accelerator_moe_zero_alloc`: capacity-1 default matches synchronous behavior; full table/ledger/cache refusals are typed with no new allocation/submission; repeated turns keep mock fence records bounded; quarantine without adapter reset frees nothing until a fence is confirmed; confirmed completion/quarantine releases holds and charges | PENDING: queue/backpressure tuning, overlap gains and device quarantine recovery are not measured |
| M6 | M6a `ed9a19b`, M6b `d69d969`, M6c `8192f7b`, M6d `fa70a8e`, zero-alloc `cccc664`, merge `b8a275f`: route-first active-only paged MoE, selected-expert paged accelerator execution, deterministic accumulation, Qwen recurrent-state guard | `cargo test -p inference-core --test accelerator_moe --test qwen35_accelerator --test accelerator_moe_zero_alloc`: synthetic Granite paged MoE reads only selected expert spans after routing; paged/resident/CPU output and tie order are bit-identical; rejected/unselected experts are never read; Qwen DeltaNet/conv state/logits stay CPU-side and bit-identical; paged MoE accelerated decode allocates nothing per token | PENDING: no physical MoE executor parity, energy/tail-latency measurement or real-device async scheduling |
| M7a | `c727c3d`: layer hook checked before every paged MoE expert tile on CPU and accelerator paths | `cargo test -p inference-core --test accelerator_moe`: cancellation in the middle of a layer stops all later storage reads/submissions (snapshot counts unchanged afterwards), releases every pin (`pinned_bytes == 0`), returns `Cancelled`, and partial reads/submissions are below the full run | PENDING: host mock/synthetic fixture only |
| M7b | `efd48db`: explicit `device_class()` from the OUNPU backend actually in use; bounded fixed fence logs with monotonic never-reused ids; `release_fence`; default `quarantine()` remains rejected | `tools/ci/integrations.sh` passes both host workspaces (`integrations/ounpu-android`, `integrations/ounpu-kernel`): tests cover reported device class, many submissions with bounded retained fence log, release/unknown ids staying `InvalidFence`, and quarantine rejection without a real reset hook | PENDING: no device run; OUNPU repo/pin untouched (`361cc5230198d683d03e3084a714cbc7526858f2`) |
| M7c | `d27ef60`: both adapters return typed `UnsupportedCapability` for paged-region requests; paged session falls back to CPU with a visible attach-report reason | `tools/ci/integrations.sh` both host workspaces: direct refusal calls leave allocations/prepares/submissions/fences unchanged; synthetic paged Llama prefill/decode matches CPU bit-for-bit with zero accelerator matmuls, zero pinned bytes, clean detach and attach report carrying `PagedRegionsUnsupported` and `CpuOnly` modes | PENDING: real device paged regions remain unsupported until OUNPU provides them |
| M7d | `4c3e695`: Android/kernel attach uses policy-aware attach and reports actual chosen modes; Android exposes `create_session_with_placement_policy` with `CpuOnly` default; explicit boot/JNI accelerator opt-in maps to explicit-attached placement; ledger-backed reservation and breakdown reporting wired before prepare | `cargo test` in `platform/android`: host tests cover default `CpuOnly` policy, explicit-attached opt-in mapping, ledger reservation/refusal/release for `EngineBackendMemory`, and stats/live JSON reporting actual prefill/decode modes plus attach fallback; `tools/ci/nostd.sh all` builds/clippies kernel; `tools/ci/ounpu-isolation.sh` PASS with default workspaces resolving no OUNPU crate and pinned integration revision unchanged | PENDING: no hardware run; no UI setting added |
| M7e | this documentation commit: M2-M7 status/evidence update | Documentation only; rechecked with the final host checks below | No hardware claim |

Final host verification for this tree (2026-12-19): `cargo fmt --all --check`
PASS; `cargo clippy --workspace --all-targets -- -D warnings` PASS;
`cargo test -p backend-api -p mock-accel -p inference-core` PASS (host
mock/synthetic tests; existing ignored real-model/measurement tests remain
ignored); `tools/ci/nostd.sh all` PASS (all six stages); `tools/ci/integrations.sh`
PASS both workspaces; `cargo test` in `platform/android` PASS (two existing
optimization/real-model tests remain ignored by their own attributes);
`tools/ci/ounpu-isolation.sh` PASS. These are host checks only; they do not
convert any PENDING hardware item into a device result.

## 8. Items that cannot be done without device measurements (PENDING)

* **GPU/DSP preferred and hybrid automatic real-device wins (PENDING).** Host
  tests can exercise policy with synthetic cost tables (M3), but real Vulkan
  and HVX cost tables, the CPU-vs-device break-even boundary, and whether
  whole-layer submission (without per-op host round trips) ever pays need
  owner-approved device windows on POCO F3 / OnePlus 13 / S23 FE. Current
  orchestrator measurement (§3.2) mandates CPU for the measured per-op path.
* **Whole-layer/whole-graph accelerator submission (PENDING).** The design
  change that could make GPU placement pay (layer-resident prepared weights,
  fused device graph, host transfer only at layer/turn boundaries) needs
  device timing and memory evidence before it becomes an implementation step.
* **Real thermal states, temperature/frequency readings and thermal-aware
  accelerator limits (PENDING).** Host tests can pass synthetic snapshots and
  assert only-demotion/guard-following; real device telemetry and safe thermal
  bounds need hardware windows and must never weaken the existing guard.
* **Real GPU/DSP prepared duplicate bytes and device memory pressure
  (PENDING).** Per-device prepared-size bounds, shared-weight retention value
  and actual device pressure behavior of OUNPU Vulkan/HVX runtimes must be
  measured on device; host accounting uses declared bounds only.
* **Real shared cDSP arbitration and nested worker-pool oversubscription
  (PENDING).** The current tree has no wired cDSP arbiter or multi-device
  concurrency; arbitration behavior and core oversubscription effects on the
  phone need device/transport work and owner window.
* **Storage prefetch/compute overlap and concurrent execution benefits
  (PENDING).** CPU+GPU, CPU+HVX, storage+CPU, storage+accelerator and MoE
  expert concurrency gains (and whether overlap is worth its complexity) must
  be measured on real storage/accelerator hardware; mock tests only prove
  ordering, safety and determinism.
* **End-to-end paged/MoE accelerator parity on real devices (PENDING).** M4-M6
  host tests use mock-accel and synthetic fixtures; physical executor parity,
  energy/tail-latency and poison recovery on device remain NOT TESTED until an
  owner-approved window; no mock execution is reported as hardware evidence.
  M7c deliberately refuses paged regions on both current OUNPU adapters, so
  real-device paged accelerator support also waits on OUNPU region support.

## Open questions for the orchestrator

1. Should the additive per-class breakdown live only in
   `inference-core` (rolled up into frozen `BackendBuffers`) or should
   `telemetry::memory` also expose named sub-class reports for Android/bench
   JSON (still without changing the 12 frozen `MemCategory` discriminants)?
2. For the no-budget Android `EngineBackendMemory` path, should M2 preserve the
   current "track without a hard cap" behavior while adding per-class rows, or
   should all Android accelerator sessions require an explicit budget?
3. Is an additive backend-api region-prepared request method acceptable for M4
   (needed for row/expert region upload), and should GPU/DSP device classes be
   declared on the backend trait (`device_class`) or passed via a new session
   placement config?
4. Should hybrid automatic use per-op-kind measurements only (existing
   `BackendCosts` table) in M3, or wait for a shape-keyed cost table supplied by
   the frontend? This document assumes per-kind/phase samples plus transfer
   bytes are sufficient to gate placement until device measurements exist.
