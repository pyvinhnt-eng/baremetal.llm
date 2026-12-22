//! Unified execution graph IR (Phase 20 20E E2).
//!
//! `no_std` + `alloc`, `forbid(unsafe_code)`. Provides the graph
//! representation, build-time validation (alias rejection, dependency order,
//! static liveness), op-level memory admission through
//! [`telemetry::memory::MemoryLedger`], fixed-size execution state, the
//! kernel-free [`NullExecutor`] and the step 3 [`CpuMatMulExecutor`] over
//! existing `backend_api::CpuExecutor`/`compute::Backend` kernels. Further op
//! payloads and executors are added by the migration steps in
//! `docs/phase20/execution-graph.md`.
//!
//! The crate has no Android, NDK or OpenUnifiedNPU dependency (frozen Wave 4
//! contract 11) and does not depend on `inference-core`.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod cpu;
mod exec;
mod graph;
mod node;
mod scheduler;
mod tensor;

#[cfg(test)]
mod tests;

pub use backend_api::{Alignment, DType};
pub use cpu::{CpuMatMulCall, CpuMatMulExecutor};
pub use exec::{execute, ExecError, ExecutionReport, ExecutionState, NodeExecutor, NullExecutor};
pub use graph::{
    BuildError, Edge, Graph, GraphHeap, GraphShape, LayerStart, MemoryLimits, MemoryPlan,
    MAX_NODES, MAX_TEMPLATE_NODES, MAX_TEMPLATE_TENSORS, MAX_TENSORS,
};
pub use node::{
    AttentionHeadOp, AxpyOp, ConvSiluOp, DeltaNetStepOp, EmbeddingOp, GatedSiluOp, HeadRmsNormOp,
    KvDType, KvStoreOp, L2NormOp, MatMulMode, MatMulOp, MoeFfnOp, Node, NodeFlags, NodeIndex,
    NodeOp, PartialRopeOp, QuantizeRowQ8_0Op, QuantizeRowQ8_KOp, RmsNormOp, RopeOp, ScaleOp,
    SigmoidMulOp, SiluMulOp, MAX_MATMUL_WEIGHTS, MAX_NODE_OPERANDS,
};
pub use scheduler::{
    execute_planned, node_op_kind, split_allowed, BackendCosts, BackendId, BackendProfile,
    BackendResidency, BackendRunError, BackendState, NodePlacement, OpTimingSample, PlacementPlan,
    PlacementSummary, ScheduleError, ScheduleLimits, ScheduleStats, ScheduleStatsSnapshot,
    ScheduledBackends, Scheduler, ThermalSnapshot, MAX_BACKENDS, UNMEASURED_COST_NS,
};
pub use telemetry::memory::{MemCategory, MemoryLedger};
pub use tensor::{Layout, Liveness, Residency, Shape, TensorId, TensorRole, TensorSpec};
