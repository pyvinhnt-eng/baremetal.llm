//! Phase 18 I — accelerator-independent compute backend interfaces.
//!
//! This crate is the **design + host-tested contract** for future accelerator
//! backends (GPU, DSP, NPU). It is not wired into `inference-core` yet; the
//! existing CPU backends (`backends/scalar`, `backends/aarch64`) can be
//! adapted behind [`AcceleratorBackend`] without behaviour change, as proved
//! by [`scalar_adapter::CpuAdapter`] and its tests.
//!
//! `no_std` (+ `alloc` for execution reports), no `unsafe`, no hardware
//! access, no device code.
//!
//! ## Contract summary
//!
//! 1. **Compute backend abstraction** ([`backend::AcceleratorBackend`]): one
//!    trait for capability discovery, buffer allocation, graph submission,
//!    fences and bounded waits. The operations match the frozen
//!    `compute::Backend` methods 1:1 and keep its numerical semantics.
//! 2. **Tensor buffer ownership** ([`buffer`]): host-owned buffers are
//!    borrowed for one submission and must not outlive it; backend-owned
//!    buffers are generation-checked handles allocated/freed explicitly and
//!    uploaded/downloaded with `write`/`read`. Alignment is explicit
//!    ([`buffer::Alignment`]) and violations return
//!    [`buffer::BackendError::Misaligned`] rather than being hidden.
//! 3. **Capability discovery** ([`capabilities`]): supported ops, weight and
//!    activation dtypes, maximum tensor/dimension/batch sizes and total
//!    memory are declared up front. Backends reject work outside the declared
//!    capabilities; nothing is silently clamped.
//! 4. **Synchronization** ([`sync`]): `submit_*` returns a fence or an
//!    immediate error before acceptance. `poll` is non-blocking; `wait` is
//!    bounded by a tick timeout and returns `Timeout` (still pending) or the
//!    sticky failure of a failed submission. A backend may return
//!    `Poisoned` after an unrecoverable timeout and refuse work until reset.
//! 5. **CPU fallback** ([`fallback`]): per-op, explicit, and off by default.
//!    A fallback that would change numeric behaviour requires the explicit
//!    `allow_numerical_change` flag and is recorded in the
//!    [`fallback::ExecutionReport`] (`OpDisposition::CpuFallback`), so it is
//!    never silent.
//! 6. **Accelerator-independent graph** ([`graph`]): a flat slice of
//!    [`graph::GraphOp`] values over symbolic [`graph::TensorId`]s, executed
//!    wholesale or per op against typed host bindings ([`graph::GraphIo`]).
//! 7. **Direct CPU execution and logical-op counters** ([`cpu_exec`]):
//!    [`cpu_exec::CpuExecutor`] runs borrowed CPU weights/activations through a
//!    `compute::Backend` with no copies or allocation, recording one counter
//!    increment per logical op at the dispatch site (`kernel()` is the
//!    uncounted path for pooled worker tasks). Counters are readable with
//!    [`cpu_exec::OpCounters::snapshot`] and zeroed with
//!    [`cpu_exec::OpCounters::reset`]; [`scalar_adapter::CpuAdapter`] also
//!    exposes counters.
//!
//! See `docs/phase18/accelerator-architecture.md` for the design and the
//! Android-specific blockers that keep OpenUnifiedNPU/QNN/Hexagon paths out
//! of bare metal.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod backend;
pub mod buffer;
pub mod capabilities;
pub mod cpu_exec;
pub mod fallback;
pub mod graph;
pub mod scalar_adapter;
pub mod sync;
pub mod tq1;

pub use backend::{AcceleratorBackend, PreparedRegionRequest, WeightRequest};
pub use buffer::{
    check_host_alignment, Alignment, BackendError, BufferOwner, BufferRequest, TensorDesc,
    TensorHandle,
};
pub use capabilities::{
    all_dtypes_mask, all_ops_mask, validate_matmul_contract, BackendKind, Capabilities, DType,
    DeviceClass, MatMulActivation, OpKind,
};
pub use cpu_exec::{CpuExecutor, OpCounters, OpCounts};
pub use fallback::{
    fallback_disposition, CpuFallback, ExecutionReport, FallbackCounts, FallbackMode,
    FallbackPolicy, FallbackReason, NumericalClass, OpDisposition,
};
pub use graph::{
    validate_graph, AttentionFn, AxpyFn, DeltaNetFn, F32PairFn, F32UnaryFn, GraphIo, GraphOp,
    MatMulFn, OpGraph, QuantizeFn, TensorId, MAX_GRAPH_OPS,
};
pub use scalar_adapter::{execute_scalar_op, CpuAdapter, ScalarAdapter};
pub use sync::{FenceId, FenceState, Submission, TickClock, Timeout};
pub use tq1::{Tq1Q8KMatmul, Tq1Q8KWeight};

#[cfg(test)]
mod tests;
