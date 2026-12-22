# Phase 18 I — accelerator interface architecture and Android portability blockers

Status: **interfaces defined and host-tested** in `crates/backend-api`
(`#![no_std]`, `#![forbid(unsafe_code)]`, no hardware access, no GPU/DSP/NPU
code). Not wired into `crates/inference-core`; the existing CPU backends are
adapted by a host-tested adapter (`scalar_adapter::CpuAdapter`). Evidence
labels: **SOURCE VERIFIED** (traits/docs reviewed against the code), **HOST
TESTED** (`cargo test -p backend-api`, 9 tests), **PENDING** for any hardware
or emulator run (none attempted).

## 1. Design goals

1. One contract a backend can implement without touching the frozen
   `compute::Backend` trait or changing CPU semantics.
2. Explicit tensor ownership and alignment, so a future GPU/DSP/NPU backend
   can move buffers without hidden copies or dangling host borrows.
3. Capability discovery up front: ops, dtypes, maximum sizes and memory.
4. Explicit synchronization: submit/fence/poll/wait, bounded timeouts and
   sticky error propagation; a timeout never silently succeeds.
5. Per-op CPU fallback that is off by default and never silently changes
   numerical behaviour.
6. An accelerator-independent op-graph description that can be executed
   wholesale (for fusion/command buffers) or per op (for streaming/fallback).

## 2. Crate layout (`crates/backend-api`)

| Module | Contents |
|---|---|
| `capabilities.rs` | `OpKind` (9 ops matching `compute::Backend`), `DType` (`F32`, `F16`, `Q4_0`, `Q8_0`, conversions to/from `compute::GgmlType`), `BackendKind`, `Capabilities { name, kind, ops, weight_dtypes, activation_dtypes, max_tensor_bytes, total_memory_bytes, max_batch_tokens, max_dim, supports_device_buffers, accepts_whole_graph, asynchronous, host_alignment, max_graph_ops }` with `supports_op/weight/activation`. |
| `buffer.rs` | `Alignment` (power-of-two, checked `new`, `accepts_slice`, overflow-checked `align_up`), `BufferOwner { Host, Backend }`, `TensorDesc`, `BufferRequest`, generation-bearing `TensorHandle`, typed `BackendError`, `check_host_alignment`. |
| `sync.rs` | `FenceId`, `FenceState { Pending, Complete, Failed(error) }`, `Submission { fence, report }`, `Timeout { max_ticks }` (`ZERO` = single poll), `TickClock`. |
| `fallback.rs` | `FallbackMode { Disabled, PerOp }`, `FallbackPolicy { mode, allow_numerical_change }` with `DISABLED`/`PER_OP_EXACT`/`PER_OP_ALLOW_NUMERIC_CHANGE`, `NumericalClass { BitExact, WithinTolerance, Different }`, `OpDisposition { Backend, CpuFallback { numerical } }`, `ExecutionReport`, `fallback_disposition` decision helper, `CpuFallback` trait. |
| `graph.rs` | `TensorId`, `GraphOp` (9 ops), `OpGraph { ops: &[GraphOp] }` (flat, allocation-free; `MAX_GRAPH_OPS = 4096`), `validate_graph`, and `GraphIo` closure-based host bindings (typed slice aliases `MatMulFn`, `QuantizeFn`, `F32PairFn`, `F32UnaryFn`, `AxpyFn`, `AttentionFn`). |
| `backend.rs` | `AcceleratorBackend` trait: `capabilities`, `allocate`, `free`, `write`, `read`, `submit_graph`, default `submit_op` (one-op graph), `poll`, `wait`. |
| `scalar_adapter.rs` | `CpuAdapter<B: compute::Backend>` / `ScalarAdapter = CpuAdapter<backend_scalar::Scalar>`: translates every `GraphOp` 1:1 to the matching `compute::Backend` method with shape validation before the call; also implements `CpuFallback`. |
| `tests.rs` | Host tests with a `HostArena` `GraphIo` implementation and an asynchronous `FakeBackend` (generation-checked device buffers, manual tick clock, injected failure, unsupported-op mask and fallback numeric class). |

### 2.1 Compute-backend abstraction

`AcceleratorBackend` is additive and independent of `compute::Backend`:
`backend_scalar::Scalar` and `backends/aarch64::Aarch64` are unchanged and can
both sit behind `CpuAdapter`. Each `GraphOp` maps to one existing method:
`MatVec`/`MatMul` → `matvec`/`matmul` (with `WeightMatrix` rebuilt from the
raw GGML bytes after validating shape), `QuantizeRowQ8_0`,
`RmsNorm`, `Softmax`, `Dot`, `Axpy`, `SiluMul`, `AttentionHead`. The adapter
does not reorder arithmetic: `softmax`/`axpy`/`silu_mul` copy the input into
the output buffer and call the same in-place `compute::Backend` method, so
results are bit-identical to calling `compute::Backend` directly (test
`scalar_adapter_matches_direct_backend_for_every_op` checks every op).

**HOST TESTED** (`cargo test -p backend-api`): 9 tests pass —
`capabilities_and_alignment_queries`,
`device_buffer_lifecycle_bounds_and_limits`,
`scalar_adapter_matches_direct_backend_for_every_op`,
`scalar_adapter_accepts_graphs_and_reports_fences`,
`fake_backend_whole_graph_and_per_op_are_equivalent`,
`fake_backend_cpu_fallback_policy_is_explicit`,
`fake_backend_wait_has_bounded_timeout_and_keeps_fence_pending`,
`fake_backend_error_propagation_is_sticky_and_isolated`,
`graph_validation_rejects_bad_descriptions`.

### 2.2 Tensor buffer ownership, lifetime/borrow rules, alignment

* **Host-owned** (`BufferOwner::Host`): caller-owned memory passed through
  `GraphIo` during one `submit_*` call. It must satisfy
  `Capabilities::host_alignment` (checked with
  `check_host_alignment`/`Alignment::accepts_slice`, failing with
  `BackendError::Misaligned`), must outlive the call, and an asynchronous
  backend must copy it into backend-owned memory before `submit_*` returns —
  no borrow may be retained. Outputs are observable only after completion
  (synchronous return or `wait`/completed `poll`). Ops are out-of-place;
  callers must not alias an input and output tensor in the same op.
* **Backend-owned** (`BufferOwner::Backend`): allocated with `allocate`
  (`BufferRequest { dtype, len_bytes, alignment }`), identified by
  `TensorHandle { slot, generation, len_bytes, alignment }`. Generation
  checks reject stale handles after `free` and forged handles
  (`BackendError::InvalidHandle`); `write`/`read` bounds-check
  `offset + len` with checked arithmetic (`OutOfBounds`). `allocate` rejects
  `len_bytes > max_tensor_bytes` (`ExceedsLimit`) and over-budget requests
  (`OutOfMemory { requested, available }`); it never clamps. Callers must wait
  for submissions referencing a handle before freeing it.
* **Alignment** is a power-of-two `Alignment` (`BYTE`, `F32`, `SIMD32`,
  `PAGE4K`), explicit in `TensorDesc`/`BufferRequest`/`Capabilities`, and
  overflow-checked in `align_up`. The CPU adapter uses host-owned tensors and
  reports `supports_device_buffers = false` (device allocation calls return
  `UnsupportedCapability`); the fake accelerator exercises the full
  device-buffer lifecycle.

### 2.3 Capability discovery

`Capabilities` declares supported ops/dtypes, per-tensor and total memory
limits, maximum dim and batch tokens, device-buffer support, whole-graph
support, asynchrony, host alignment and max graph ops. Backends must reject
work outside the declaration with typed errors. `Capabilities::cpu_reference`
describes the scalar/AArch64 CPU contract (all ops, all dtypes,
`activation_dtypes = F32 | Q8_0`); the fake backend in tests advertises a
subset to exercise fallback.

### 2.4 Synchronization contract

`submit_graph`/`submit_op` either reject before acceptance (immediate
`Err`, no fence, no outputs modified) or return `Submission { fence, report }`.
`poll(fence)` is non-blocking (`Pending`/`Complete`/`Failed(error)`).
`wait(fence, Timeout { max_ticks })` blocks for at most `max_ticks` on the
backend's monotonic tick clock (`Timeout::ZERO` = one poll): if complete it
returns `Ok(())` or the sticky submission error; if still pending it returns
`Err(BackendError::Timeout { fence, waited_ticks })` and the fence remains
`Pending` for a later wait. Failure of an accepted submission is sticky on
that fence (`poll` returns `Failed(error)`, every `wait` repeats the same
error) and does not corrupt later fences unless the backend reports
`Poisoned`. Unknown/zero fences return `InvalidFence`. A backend that cannot
establish quiescence after a fatal timeout must enter `Poisoned` and refuse
new work until reset (the same quarantine principle as the read-only UFS
timeout path, P18-S-01). Tests
`fake_backend_wait_has_bounded_timeout_and_keeps_fence_pending` and
`fake_backend_error_propagation_is_sticky_and_isolated` cover these rules.

### 2.5 CPU fallback policy

Fallback is per op, off by default (`FallbackPolicy::DISABLED`), and decided
before any tensor is mutated: an unsupported op returns
`UnsupportedOp { op, op_index }`. With `FallbackMode::PerOp` the backend
executes only that op on the attached `CpuFallback` and records
`OpDisposition::CpuFallback { numerical }` in the `ExecutionReport`.
`NumericalClass::BitExact` (the scalar reference) and `WithinTolerance` are
accepted; `NumericalClass::Different` is refused with
`NumericalChangeNotAllowed` unless the caller explicitly selected
`allow_numerical_change = true`, in which case the report sets
`numerical_change = true` and records the `Different` disposition. There is
no implicit global switch and no silent numerical change. **HOST TESTED**
(`fake_backend_cpu_fallback_policy_is_explicit`).

### 2.6 Graph execution interface

`OpGraph` is a flat slice of `GraphOp` with symbolic `TensorId`s:
`MatVec`, `MatMul` (with row range, dtype, optional `q8` activation),
`QuantizeRowQ8_0`, `RmsNorm` (`eps` as bits), `Softmax`, `Dot`, `Axpy`
(`alpha` as bits), `SiluMul`, `AttentionHead` (`kv_len`, `head_dim`, `scale`
as bits). `validate_graph` bounds the op count and validates each op
(non-zero dims, row ranges, quantized cols multiple of 32, `q8` required for
quantized weights, attention dims > 0). A backend receives the whole graph
in `submit_graph` (so it may fuse or build one command buffer) or a single op
through the default `submit_op`. `GraphIo` resolves ids to borrowed typed
slices using closures so implementations can hand out disjoint immutable
inputs and mutable outputs without `unsafe`; unknown ids return
`MissingTensor`, shape mismatches return `InvalidArgument` from the adapter
before calling `compute::Backend`. This crate is not wired into
`inference-core`; `kernel`/`platform` do not depend on it yet.

## 3. Android-specific dependencies blocking bare-metal portability

The Phase 0 audit of OpenUnifiedNPU (`docs/ounpu-audit.md`, pin
`5c1e160fecbb0694623e5a2787947f30dd24790b`), the capability matrix
(`docs/hardware/alioth-capability-matrix.md` §8–§9) and the Phase 0 hardware
provenance (`docs/provenance.md` pins `OUNPU`, `FASTRPC`, `LINUX`, `MESA`)
record why the NPU/QNN/Hexagon code paths cannot be taken over as-is for a
freestanding AArch64 kernel. Claims below are marked **SOURCE VERIFIED** when
stated in the pinned sources/audit already in this repository, and
**ASSUMPTION** when they are engineering expectations not yet demonstrated on
this phone.

| Dependency | Why it blocks direct bare-metal reuse | Evidence |
|---|---|---|
| **FastRPC** | OpenUnifiedNPU's Qualcomm backend drives the cDSP through the Android host library `libcdsprpc.so`: `dlopen`, Android property reads, remote handle open, `adsprpc` ioctl-style RPC. The freestanding kernel has no Android linker, property service, `/dev/adsprpc-smd` node, or `libcdsprpc.so`; the ABI is host-userspace, not a kernel interface. | **SOURCE VERIFIED**: `docs/ounpu-audit.md` §2 (`backends/qualcomm/host`) and §4 (OS/Android-dependent list); `docs/hardware/alioth-capability-matrix.md` §9 (`msm_fastrpc`, `cdsprpc-smd`, `/dev/adsprpc-smd`). |
| **ION / dmabuf** | FastRPC buffers are typically allocated on Android through ION/dmabuf heap exporters and shared file descriptors; a bare-metal kernel has no Ion/dmabuf allocator, no fd table, and no SMMU mapping handed out by the Android heap. Any future backend needs its own physical contiguous/IOMMU-mapped DMA pool and explicit cache maintenance (as the Phase 17 UFS review noted for DMA). | **ASSUMPTION** for the exact OpenUnifiedNPU allocation call path (the audit did not exhaustively trace allocator usage); **SOURCE VERIFIED** for the absence of Ion/dmabuf/Android heap in this freestanding kernel (no Linux/Android kernel, `platform/alioth` maps fixed windows and its own DMA pool). |
| **Android QNN / HTP (Hexagon Tensor Accelerator)** | The QNN/HTP path is closed-source Qualcomm userspace libraries plus signed DSP firmware, loaded and scheduled through Android services/properties; the legacy HTA v66 linear ops fail per the audit's hardware findings, and HMX is v79-only (absent on Snapdragon 870). There is no open freestanding QNN implementation. | **SOURCE VERIFIED**: capability matrix §9 (HTA fails, HMX v79-only, firmware/cDSP facts); `docs/ounpu-audit.md` §1 `NOTICE` (device-provided vendor libraries not distributed). |
| **Signed DSP firmware and skel libraries** | The cDSP/ADSP run Xiaomi/Qualcomm-signed firmware (`cdsp.mbn`, signed skel/PD libraries) loaded via TrustZone PAS/SCM; the images are non-redistributable, the kernel at EL1 has no SCM/PAS loader or PIL driver, and unsigned PD creation relies on Android-side FastRPC authentication. No signed firmware may be redistributed with this Apache-2.0 project. | **SOURCE VERIFIED**: capability matrix §9 "Firmware / bare-metal"; `docs/hardware/alioth-capability-matrix.md` §8 for the analogous signed GPU firmware; `docs/ounpu-audit.md` §1 (`NOTICE`: vendor libraries not distributed). |
| **Android kernel drivers** | `/dev/adsprpc-smd`, `/dev/adsprpc-smd-secure`, GLink/IPCC transports, PIL, SMMU contexts, Ion/dmabuf heaps and power/clock management are Android/Linux kernel drivers; the bare-metal kernel implements only the devices needed for display/console/input/power (`platform/alioth`), none of the DSP transport, SMEM/GLink/IPCC or PIL/SCM stack. | **SOURCE VERIFIED**: capability matrix §9 (DT nodes, devices, firmware paths) and §2 (what `platform/alioth` implements); `docs/phase17/storage-ufs.md` §2 documents how much platform bring-up even a simpler UFS host needed. |
| **SMEM / GLink / IPCC** | FastRPC transport to the cDSP requires shared-memory (SMEM) channels, `qcom,smem`/GLink and IPCC interrupt signalling; those are not mapped or driven by the bare-metal kernel, and their firmware-owned state at ABL handoff is unknown. | **SOURCE VERIFIED** (nodes listed in capability matrix §9); state at handoff **ASSUMPTION**. |
| **SELinux / Android security policy** | The Android userspace FastRPC/QNN path depends on SELinux labels/policies and vendor init services granting access to `/dev/adsprpc-smd`, properties and firmware loading; none of this exists bare metal, and equivalent access would have to be rebuilt with its own security analysis. | **ASSUMPTION** (SELinux is not discussed in `docs/ounpu-audit.md`; it is a standard Android requirement for vendor FastRPC access, not verified in this repo). |
| **`std`/Android build environment** | OpenUnifiedNPU's CPU kernels and reference ops are `std`-only (`Vec`, `OnceLock`, `std::thread` worker pool, `sched_setaffinity`, `std::arch::is_aarch64_feature_detected!`) and the DSP/Vulkan backends are excluded from freestanding builds; upstream has no `no_std` kernel crate. | **SOURCE VERIFIED**: `docs/ounpu-audit.md` §3.7, §4, §5, §7. |
| **Vulkan/Adreno GPU path** | Needs Mesa Turnip/`ash`, a Vulkan loader/driver, host GPU memory management, shader compilation and signed Adreno firmware (`a650_zap.mbn` etc.); no bare-metal GPU stack exists and the signed firmware is non-redistributable. | **SOURCE VERIFIED**: capability matrix §8; `docs/ounpu-audit.md` §2, §4 (Vulkan backend). |
| **Device tree / kernel ownership at EL1** | EL1 runs under the Qualcomm hypervisor with no Android kernel; bringing up any accelerator requires its own MMIO/clock/power/interconnect/SMMU/IRQ bring-up and an owner-approved hardware window, which is out of scope for Phase 18. | **SOURCE VERIFIED**: capability matrix §1 (EL1/hypervisor), `docs/phase17/storage-ufs.md` §2 (bring-up effort for UFS); accelerator bring-up itself **ASSUMPTION** / unstarted. |

Bottom line: the Phase 18 I contract is designed so an accelerator can be
added later behind `AcceleratorBackend` without changing inference numerics,
but **no Android FastRPC/QNN/Hexagon path is portable directly to bare metal**
at the audited OpenUnifiedNPU pin. The only bare-metal compute path remains
the existing CPU backends (`backends/scalar`, `backends/aarch64`), which this
crate adapts without behaviour change (**HOST TESTED**). Any future hardware
work needs a separate bring-up plan, owner approval and signed-firmware
policy; none is claimed here.
