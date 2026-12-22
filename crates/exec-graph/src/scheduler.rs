//! Capability-aware placement, measurable cost model and explicit fallback
//! accounting (Phase 20 20E E3, frozen Wave 4 contract 12).
//!
//! The scheduler is allocation-free at execution time: `PlacementPlan` is
//! built once (its boxed placement slice is the only allocation), and
//! [`execute_planned`] reuses the caller's fixed-size `ExecutionState`, a
//! stack-local poisoned-backend table, and optional shared counters/stats.
//! Placement is atomic per node: one op is never split across devices when
//! transfer dominates ([`split_allowed`] makes that rule explicit for any
//! future split decision).

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU64, Ordering};

use backend_api::{
    BackendKind, Capabilities, DType, FallbackMode, FallbackPolicy, FallbackReason, OpCounters,
    OpKind,
};
use platform_api::{CoreInfo, CpuFrequency, CpuTopology, ThermalSensor};

use crate::exec::{
    ExecError, ExecutionReport, ExecutionState, NODE_DONE, NODE_READY, NODE_RUNNING,
};
use crate::graph::{Graph, MAX_NODES};
use crate::node::{Node, NodeIndex, NodeOp};
use crate::tensor::Residency;

/// Maximum number of candidate backends a placement plan can consider.
pub const MAX_BACKENDS: usize = 4;

/// Allocation-free per-node/per-backend placement predicate used by
/// [`Scheduler::plan_with_eligibility`].
type EligibilityHook<'a> =
    dyn FnMut(NodeIndex, &Node, BackendId) -> Result<(), FallbackReason> + 'a;

/// Backend index in a profile slice / placement plan.
pub type BackendId = u8;

/// Cost used when a backend has no measured timing snapshot for an op. It is
/// deliberately larger than any measured ns value so measured backends win;
/// no fabricated timing number is invented.
pub const UNMEASURED_COST_NS: u64 = u64::MAX / 4;

/// One offline per-op timing sample (`total_ns` measured over `calls` logical
/// ops; inputs come from `compute::timing::TimingBackend` / `--op-profile` or
/// backend-api counters). `calls == 0` is treated as unmeasured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpTimingSample {
    pub total_ns: u64,
    pub calls: u64,
}

impl OpTimingSample {
    pub const fn new(total_ns: u64, calls: u64) -> Self {
        Self { total_ns, calls }
    }

    /// Measured average ns per op, if at least one call was measured.
    pub fn avg_ns(&self) -> Option<u64> {
        if self.calls == 0 {
            None
        } else {
            Some(self.total_ns / self.calls)
        }
    }
}

/// Measurable cost inputs for one backend. All fields are supplied by the
/// caller from measurements/configuration; the scheduler never invents
/// throughput or bandwidth constants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackendCosts {
    pub timing: [Option<OpTimingSample>; OpKind::COUNT],
    /// Measured per-node submission/queue overhead.
    pub queue_ns: u64,
    /// Measured cross-backend dependency wait/sync overhead per edge.
    pub sync_ns: u64,
    /// Measured transfer cost in ns per KiB (e.g. host<->device copy).
    pub transfer_ns_per_kib: u64,
}

impl Default for BackendCosts {
    fn default() -> Self {
        Self {
            timing: [None; OpKind::COUNT],
            queue_ns: 0,
            sync_ns: 0,
            transfer_ns_per_kib: 0,
        }
    }
}

/// Runtime availability of a backend for planning purposes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackendState {
    pub available: bool,
    pub poisoned: bool,
}

impl Default for BackendState {
    fn default() -> Self {
        Self {
            available: true,
            poisoned: false,
        }
    }
}

/// Where a backend's operands live; drives transfer-byte accounting against
/// each `TensorSpec::residency`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendResidency {
    Host,
    Device,
}

/// Static capability + measurable cost description of one placement candidate.
/// Real CPU backends use `Capabilities::cpu_reference`/`cpu_simd`; test
/// accelerators use the same contract with restrictive masks/limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackendProfile {
    pub capabilities: Capabilities,
    pub costs: BackendCosts,
    pub state: BackendState,
    pub residency: BackendResidency,
}

impl BackendProfile {
    /// Portable CPU-reference profile with no measured timings yet.
    pub fn cpu_reference(name: &'static str) -> Self {
        Self {
            capabilities: Capabilities::cpu_reference(name, u64::MAX / 4, u32::MAX),
            costs: BackendCosts::default(),
            state: BackendState::default(),
            residency: BackendResidency::Host,
        }
    }

    /// Simd CPU profile with no measured timings yet.
    pub fn cpu_simd(name: &'static str) -> Self {
        let mut capabilities = Capabilities::cpu_reference(name, u64::MAX / 4, u32::MAX);
        capabilities.kind = BackendKind::CpuSimd;
        Self {
            capabilities,
            costs: BackendCosts::default(),
            state: BackendState::default(),
            residency: BackendResidency::Host,
        }
    }
}

/// Read-only thermal/frequency observation supplied to the cost model. The
/// scheduler never changes thermal policy; it only captures the sensor and
/// frequency reading (and derives a measured clock-ratio derate when both
/// current and max kHz are known).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThermalSnapshot {
    pub temperature_millicelsius: Option<i32>,
    pub current_khz: Option<u32>,
    pub max_khz: Option<u32>,
}

impl ThermalSnapshot {
    pub const UNKNOWN: Self = Self {
        temperature_millicelsius: None,
        current_khz: None,
        max_khz: None,
    };

    /// Reads the platform-api sensor/frequency/topology traits without
    /// modifying any policy or hardware state. Unknown readings stay `None`.
    pub fn from_platform(
        sensor: Option<&dyn ThermalSensor>,
        frequency: Option<&dyn CpuFrequency>,
        topology: Option<&dyn CpuTopology>,
        cpu: u16,
    ) -> Self {
        let temperature_millicelsius = sensor.and_then(|s| s.read_millicelsius());
        let current_khz = frequency
            .and_then(|f| f.current_khz(usize::from(cpu)))
            .or_else(|| frequency.and_then(|f| f.current_khz_this_core()));
        let mut max_khz = None;
        if let Some(topology) = topology {
            let mut cores = [CoreInfo::default(); 16];
            let n = topology.cores(&mut cores);
            for core in &cores[..n.min(cores.len())] {
                if core.cpu == cpu {
                    max_khz = core.max_khz;
                    break;
                }
            }
        }
        Self {
            temperature_millicelsius,
            current_khz,
            max_khz,
        }
    }

    /// Compute-cost multiplier in permille (`>= 1000`): measured clock ratio
    /// ceiling(max/current); exactly 1000 when frequency is unknown/not
    /// throttled. Capped at 4000 to keep arithmetic bounded.
    pub fn derate_permille(&self) -> u32 {
        match (self.current_khz, self.max_khz) {
            (Some(current), Some(max)) if current > 0 && max > current => {
                let num = u64::from(max) * 1000 + u64::from(current) - 1;
                (num / u64::from(current)).min(4000) as u32
            }
            _ => 1000,
        }
    }
}

/// Placement decision for one graph node. `backend` is the backend the node
/// will actually run on; `fallback_reason` is `Some` when that is an explicit
/// CPU fallback rather than the node's capability-first placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodePlacement {
    pub backend: BackendId,
    pub fallback_reason: Option<FallbackReason>,
}

/// Plan-level counters/estimates computed by [`Scheduler::plan`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlacementSummary {
    pub total_estimated_ns: u64,
    pub ops_per_backend: [u32; MAX_BACKENDS],
    pub unmeasured_nodes: u32,
    pub thermal_derate_permille: u32,
    pub temperature_millicelsius: Option<i32>,
}

/// Prebuilt placement plan for one graph. Built once (allocation only in the
/// boxed placement slice); execution is allocation-free.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacementPlan {
    placements: Box<[NodePlacement]>,
    fallback_backend: Option<BackendId>,
    summary: PlacementSummary,
}

impl PlacementPlan {
    pub fn len(&self) -> usize {
        self.placements.len()
    }

    pub fn is_empty(&self) -> bool {
        self.placements.is_empty()
    }

    pub fn placements(&self) -> &[NodePlacement] {
        &self.placements
    }

    pub fn get(&self, node: NodeIndex) -> Option<NodePlacement> {
        self.placements.get(node as usize).copied()
    }

    pub fn fallback_backend(&self) -> Option<BackendId> {
        self.fallback_backend
    }

    pub fn summary(&self) -> PlacementSummary {
        self.summary
    }

    /// Exact requested-size bytes of the boxed placement slice.
    pub fn heap_bytes(&self) -> u64 {
        (self.placements.len() as u64).saturating_mul(core::mem::size_of::<NodePlacement>() as u64)
    }

    /// Exact heap bytes of a plan with one placement per graph node (the
    /// shape `Scheduler::plan` produces), without building the plan.
    pub const fn heap_bytes_for_nodes(node_count: usize) -> u64 {
        (node_count as u64).saturating_mul(core::mem::size_of::<NodePlacement>() as u64)
    }
}

/// Planning errors. No silent placement: an op that cannot be placed returns
/// a typed error (or an explicit `NodePlacement::fallback_reason` when the
/// fallback policy permits CPU fallback).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduleError {
    TooManyBackends {
        count: usize,
        max: usize,
    },
    UnknownBackend {
        backend: BackendId,
    },
    CapabilityGap {
        node: NodeIndex,
        backend: BackendId,
        reason: FallbackReason,
    },
    NoEligibleBackend {
        node: NodeIndex,
        reason: FallbackReason,
    },
    /// Fallible placement-slice allocation failed.
    AllocFailed,
}

/// Maps a graph node payload to the backend-api operation kind used for
/// capability checks and fallback counters (`None` for the null test node).
pub fn node_op_kind(op: &NodeOp) -> Option<OpKind> {
    match op {
        NodeOp::Null => None,
        NodeOp::MatMul(_) => Some(OpKind::MatMul),
        NodeOp::Embedding(_) => Some(OpKind::Embedding),
        NodeOp::RmsNorm(_) => Some(OpKind::RmsNorm),
        NodeOp::QuantizeRowQ8_0(_) => Some(OpKind::QuantizeRowQ8_0),
        NodeOp::QuantizeRowQ8_K(_) => Some(OpKind::QuantizeRowQ8_K),
        NodeOp::Rope(_) => Some(OpKind::Rope),
        NodeOp::KvStore(_) => Some(OpKind::KvStore),
        NodeOp::AttentionHead(_) => Some(OpKind::AttentionHead),
        NodeOp::Axpy(_) => Some(OpKind::Axpy),
        NodeOp::SiluMul(_) => Some(OpKind::SiluMul),
        NodeOp::Scale(_) => Some(OpKind::Axpy),
        NodeOp::MoeFfn(_) => Some(OpKind::MatMul),
        NodeOp::ConvSilu(_) => Some(OpKind::ConvSilu),
        NodeOp::L2Norm(_) => Some(OpKind::L2Norm),
        NodeOp::DeltaNetStep(_) => Some(OpKind::DeltaNetStep),
        NodeOp::HeadRmsNorm(_) => Some(OpKind::RmsNorm),
        NodeOp::GatedSilu(_) => Some(OpKind::GatedSilu),
        NodeOp::PartialRope(_) => Some(OpKind::Rope),
        NodeOp::SigmoidMul(_) => Some(OpKind::SigmoidMul),
    }
}

fn node_max_dim(node: &Node) -> u32 {
    match node.op {
        NodeOp::Null => 0,
        NodeOp::MatMul(op) => {
            let count = usize::from(op.weight_count).min(op.rows.len());
            op.rows[..count]
                .iter()
                .chain(core::iter::once(&op.cols))
                .copied()
                .max()
                .unwrap_or(0)
        }
        NodeOp::Embedding(op) => op.cols,
        NodeOp::RmsNorm(op) => op.cols,
        NodeOp::QuantizeRowQ8_0(op) => op.cols,
        NodeOp::QuantizeRowQ8_K(op) => op.cols,
        NodeOp::Rope(op) => u32::from(op.head_dim),
        NodeOp::KvStore(op) => u32::from(op.head_dim),
        NodeOp::AttentionHead(op) => u32::from(op.head_dim),
        NodeOp::Axpy(op) => op.cols,
        NodeOp::SiluMul(op) => op.cols,
        NodeOp::Scale(op) => op.cols,
        NodeOp::MoeFfn(op) => op.cols.max(op.n_ff),
        NodeOp::ConvSilu(op) => op.channels,
        NodeOp::L2Norm(op) => u32::from(op.groups).saturating_mul(u32::from(op.state_size)),
        NodeOp::DeltaNetStep(op) => op.inner.max(u32::from(op.state_size)),
        NodeOp::HeadRmsNorm(op) => op.row_stride,
        NodeOp::GatedSilu(op) => op.z_row_stride,
        NodeOp::PartialRope(op) => u32::from(op.head_dim),
        NodeOp::SigmoidMul(op) => u32::from(op.head_size).saturating_mul(u32::from(op.heads)),
    }
}

/// True only when a hypothetical split of one op saves more measured compute
/// time than the transfer + sync cost it introduces. When transfer dominates
/// (`transfer + sync >= saving`) the split is rejected; the scheduler never
/// splits ops across devices.
pub fn split_allowed(
    single_compute_ns: u64,
    parallel_compute_ns: u64,
    transfer_bytes: u64,
    transfer_ns_per_kib: u64,
    sync_ns: u64,
) -> bool {
    let Some(saving) = single_compute_ns.checked_sub(parallel_compute_ns) else {
        return false;
    };
    let transfer = transfer_bytes.saturating_mul(transfer_ns_per_kib) / 1024;
    saving > transfer.saturating_add(sync_ns)
}

fn node_transfer_bytes(graph: &Graph, node: &Node, profile: &BackendProfile) -> u64 {
    let profile_device = matches!(profile.residency, BackendResidency::Device);
    let mut bytes = 0u64;
    for tensor in node.inputs.iter().chain(node.outputs.iter()).flatten() {
        if let Some(spec) = graph.tensor(*tensor) {
            let tensor_device = matches!(spec.residency, Residency::Device { .. });
            if tensor_device != profile_device {
                bytes = bytes.saturating_add(spec.bytes);
            }
        }
    }
    bytes
}

/// Cost model: measured compute average (derated by measured clock ratio) +
/// queue overhead + transfer bytes cost + cross-backend dependency sync.
fn profile_eligible(
    graph: &Graph,
    node: &Node,
    profile: &BackendProfile,
) -> Result<(), FallbackReason> {
    if profile.state.poisoned || !profile.state.available {
        return Err(FallbackReason::BackendPoisoned);
    }
    let Some(kind) = node_op_kind(&node.op) else {
        return Ok(());
    };
    let caps = &profile.capabilities;
    if !caps.supports_op(kind) {
        return Err(FallbackReason::UnsupportedOp);
    }
    let max_dim = node_max_dim(node);
    if max_dim > caps.max_dim {
        return Err(FallbackReason::ExceedsLimit);
    }
    if matches!(node.op, NodeOp::MatMul(_)) && caps.max_batch_tokens == 0 {
        return Err(FallbackReason::ExceedsLimit);
    }
    for tensor in node.inputs.iter().chain(node.outputs.iter()).flatten() {
        let Some(spec) = graph.tensor(*tensor) else {
            continue;
        };
        if spec.bytes > caps.max_tensor_bytes {
            return Err(FallbackReason::ExceedsLimit);
        }
        if matches!(spec.dtype, DType::F32 | DType::Q8_0 | DType::Q8_K)
            && !caps.supports_activation(spec.dtype)
        {
            return Err(FallbackReason::UnsupportedDType);
        }
        if caps.host_alignment.bytes() > spec.align.bytes() {
            return Err(FallbackReason::HostAlignment);
        }
    }
    Ok(())
}

/// Cost model for one node on one backend, including cross-backend sync for
/// already-placed dependencies. Returns `(estimated_ns, measured)` where
/// `measured` is false if the op has no timing sample on this backend.
fn node_cost(
    profile: &BackendProfile,
    node: &Node,
    graph: &Graph,
    node_index: NodeIndex,
    placements: &[NodePlacement],
    backend: BackendId,
    thermal: &ThermalSnapshot,
) -> (u64, bool) {
    let kind = node_op_kind(&node.op);
    let (compute_ns, measured) = match kind {
        Some(op) => match profile.costs.timing[op.index()].and_then(|s| s.avg_ns()) {
            Some(avg) => (
                avg.saturating_mul(u64::from(thermal.derate_permille())) / 1000,
                true,
            ),
            None => (UNMEASURED_COST_NS, false),
        },
        None => (0, true),
    };
    let transfer = node_transfer_bytes(graph, node, profile)
        .saturating_mul(profile.costs.transfer_ns_per_kib)
        / 1024;
    let mut cost = compute_ns
        .saturating_add(profile.costs.queue_ns)
        .saturating_add(transfer);
    for edge in graph.dependencies(node_index) {
        if let Some(dep) = placements.get(edge.from as usize) {
            if dep.backend != backend {
                cost = cost.saturating_add(profile.costs.sync_ns);
            }
        }
    }
    (cost, measured)
}

/// Capability-aware scheduler over a caller-owned slice of backend profiles.
/// Time and memory are fixed-size at execution; planning allocates only the
/// returned `PlacementPlan`'s placement slice.
#[derive(Clone, Copy, Debug)]
pub struct Scheduler<'a> {
    profiles: &'a [BackendProfile],
    thermal: ThermalSnapshot,
    fallback_policy: FallbackPolicy,
    primary: Option<BackendId>,
}

impl<'a> Scheduler<'a> {
    pub fn new(
        profiles: &'a [BackendProfile],
        thermal: ThermalSnapshot,
        fallback_policy: FallbackPolicy,
    ) -> Result<Self, ScheduleError> {
        if profiles.len() > MAX_BACKENDS {
            return Err(ScheduleError::TooManyBackends {
                count: profiles.len(),
                max: MAX_BACKENDS,
            });
        }
        Ok(Self {
            profiles,
            thermal,
            fallback_policy,
            primary: None,
        })
    }

    /// Forces placement on `backend` when its capabilities accept a node
    /// (used to make placement explicit for contract-12 tests). If it cannot
    /// accept a node, policy decides between typed error and counted CPU
    /// fallback with the capability-gap reason.
    pub fn with_primary(mut self, backend: BackendId) -> Result<Self, ScheduleError> {
        if usize::from(backend) >= self.profiles.len() {
            return Err(ScheduleError::UnknownBackend { backend });
        }
        self.primary = Some(backend);
        Ok(self)
    }

    pub fn thermal(&self) -> ThermalSnapshot {
        self.thermal
    }

    /// Lowest-index CPU profile used as the explicit fallback target.
    pub fn fallback_backend(&self) -> Option<BackendId> {
        self.profiles
            .iter()
            .position(|p| {
                matches!(
                    p.capabilities.kind,
                    BackendKind::CpuReference | BackendKind::CpuSimd
                )
            })
            .and_then(|i| BackendId::try_from(i).ok())
    }

    pub fn plan(&self, graph: &Graph) -> Result<PlacementPlan, ScheduleError> {
        self.plan_inner(graph, None)
    }

    /// Plans each node using a caller-supplied, allocation-free eligibility
    /// predicate `(node_index, node, backend_id) -> Result<(), FallbackReason>`.
    ///
    /// The hook is the per-node/per-backend placement decision: when it
    /// returns `Ok(())`, the backend is eligible; when it returns
    /// `Err(reason)`, that backend is skipped and the node is placed normally
    /// on another eligible backend (the lowest-index/cheapest candidate) with
    /// `fallback_reason: None`. A node placed on the CPU by the hook is
    /// therefore a normal placement, not a fallback; only runtime failures or
    /// explicit capability-gap fallback placements are counted by
    /// `execute_planned`. Backend availability/poison state is still enforced
    /// by the scheduler. When `with_primary` is set, the primary backend is
    /// tried first and rejected nodes are placed on the remaining profiles
    /// normally; use [`Scheduler::plan`] without a hook for the explicit
    /// accelerator-only capability-gap semantics of `with_primary`.
    ///
    /// No heap allocation occurs in the hook or scheduler selection beyond
    /// the single placement slice owned by the returned [`PlacementPlan`].
    pub fn plan_with_eligibility(
        &self,
        graph: &Graph,
        eligibility: &mut dyn FnMut(NodeIndex, &Node, BackendId) -> Result<(), FallbackReason>,
    ) -> Result<PlacementPlan, ScheduleError> {
        self.plan_inner(graph, Some(eligibility))
    }

    fn plan_inner(
        &self,
        graph: &Graph,
        mut eligibility: Option<&mut EligibilityHook<'_>>,
    ) -> Result<PlacementPlan, ScheduleError> {
        let node_count = graph.node_count();
        let fallback_backend = self.fallback_backend();
        let mut placements: Vec<NodePlacement> = Vec::new();
        placements
            .try_reserve_exact(node_count)
            .map_err(|_| ScheduleError::AllocFailed)?;
        let mut summary = PlacementSummary {
            thermal_derate_permille: self.thermal.derate_permille(),
            temperature_millicelsius: self.thermal.temperature_millicelsius,
            ..PlacementSummary::default()
        };
        if node_count > MAX_NODES {
            return Err(ScheduleError::NoEligibleBackend {
                node: 0,
                reason: FallbackReason::ExceedsLimit,
            });
        }
        for i in 0..node_count {
            let node_index = i as NodeIndex;
            let node = &graph.nodes()[i];
            let chosen: (BackendId, Option<FallbackReason>, u64, bool);
            if let Some(hook) = eligibility.as_mut() {
                chosen =
                    self.choose_node_with_hook(graph, node_index, node, &placements, &mut **hook)?;
            } else if let Some(primary) = self.primary {
                let profile = self
                    .profiles
                    .get(usize::from(primary))
                    .ok_or(ScheduleError::UnknownBackend { backend: primary })?;
                match profile_eligible(graph, node, profile) {
                    Ok(()) => {
                        let (cost, measured) = node_cost(
                            profile,
                            node,
                            graph,
                            node_index,
                            &placements,
                            primary,
                            &self.thermal,
                        );
                        chosen = (primary, None, cost, measured);
                    }
                    Err(reason) => {
                        if self.fallback_policy.mode == FallbackMode::Disabled {
                            return Err(ScheduleError::CapabilityGap {
                                node: node_index,
                                backend: primary,
                                reason,
                            });
                        }
                        let Some(fallback) = fallback_backend else {
                            return Err(ScheduleError::NoEligibleBackend {
                                node: node_index,
                                reason,
                            });
                        };
                        if fallback == primary {
                            return Err(ScheduleError::NoEligibleBackend {
                                node: node_index,
                                reason,
                            });
                        }
                        let fallback_profile = &self.profiles[usize::from(fallback)];
                        if let Err(fallback_reason) =
                            profile_eligible(graph, node, fallback_profile)
                        {
                            return Err(ScheduleError::NoEligibleBackend {
                                node: node_index,
                                reason: fallback_reason,
                            });
                        }
                        let (cost, measured) = node_cost(
                            fallback_profile,
                            node,
                            graph,
                            node_index,
                            &placements,
                            fallback,
                            &self.thermal,
                        );
                        chosen = (fallback, Some(reason), cost, measured);
                    }
                }
            } else {
                let mut best: Option<(u64, BackendId, bool)> = None;
                let mut last_reason = FallbackReason::UnsupportedOp;
                for (idx, profile) in self.profiles.iter().enumerate() {
                    let Ok(backend) = BackendId::try_from(idx) else {
                        continue;
                    };
                    if let Err(reason) = profile_eligible(graph, node, profile) {
                        last_reason = reason;
                        continue;
                    }
                    let (cost, measured) = node_cost(
                        profile,
                        node,
                        graph,
                        node_index,
                        &placements,
                        backend,
                        &self.thermal,
                    );
                    let better = match best {
                        None => true,
                        Some((best_cost, best_backend, _)) => {
                            cost < best_cost || (cost == best_cost && backend < best_backend)
                        }
                    };
                    if better {
                        best = Some((cost, backend, measured));
                    }
                }
                let Some((cost, backend, measured)) = best else {
                    return Err(ScheduleError::NoEligibleBackend {
                        node: node_index,
                        reason: last_reason,
                    });
                };
                chosen = (backend, None, cost, measured);
            }
            let (backend, fallback_reason, cost, measured) = chosen;
            placements.push(NodePlacement {
                backend,
                fallback_reason,
            });
            let slot = usize::from(backend);
            if slot < MAX_BACKENDS {
                summary.ops_per_backend[slot] = summary.ops_per_backend[slot].saturating_add(1);
            }
            summary.total_estimated_ns = summary.total_estimated_ns.saturating_add(cost);
            if !measured {
                summary.unmeasured_nodes = summary.unmeasured_nodes.saturating_add(1);
            }
        }
        Ok(PlacementPlan {
            placements: placements.into_boxed_slice(),
            fallback_backend,
            summary,
        })
    }

    fn choose_node_with_hook(
        &self,
        graph: &Graph,
        node_index: NodeIndex,
        node: &Node,
        placements: &[NodePlacement],
        hook: &mut EligibilityHook<'_>,
    ) -> Result<(BackendId, Option<FallbackReason>, u64, bool), ScheduleError> {
        let mut last_reason = FallbackReason::UnsupportedOp;
        if let Some(primary) = self.primary {
            let profile = self
                .profiles
                .get(usize::from(primary))
                .ok_or(ScheduleError::UnknownBackend { backend: primary })?;
            let result = if profile.state.poisoned || !profile.state.available {
                Err(FallbackReason::BackendPoisoned)
            } else {
                hook(node_index, node, primary)
            };
            match result {
                Ok(()) => {
                    let (cost, measured) = node_cost(
                        profile,
                        node,
                        graph,
                        node_index,
                        placements,
                        primary,
                        &self.thermal,
                    );
                    return Ok((primary, None, cost, measured));
                }
                Err(reason) => last_reason = reason,
            }
        }
        let mut best: Option<(u64, BackendId, bool)> = None;
        for (idx, profile) in self.profiles.iter().enumerate() {
            let Ok(backend) = BackendId::try_from(idx) else {
                continue;
            };
            if self.primary == Some(backend) {
                continue;
            }
            if profile.state.poisoned || !profile.state.available {
                last_reason = FallbackReason::BackendPoisoned;
                continue;
            }
            if let Err(reason) = hook(node_index, node, backend) {
                last_reason = reason;
                continue;
            }
            let (cost, measured) = node_cost(
                profile,
                node,
                graph,
                node_index,
                placements,
                backend,
                &self.thermal,
            );
            let better = match best {
                None => true,
                Some((best_cost, best_backend, _)) => {
                    cost < best_cost || (cost == best_cost && backend < best_backend)
                }
            };
            if better {
                best = Some((cost, backend, measured));
            }
        }
        match best {
            Some((cost, backend, measured)) => Ok((backend, None, cost, measured)),
            None => Err(ScheduleError::NoEligibleBackend {
                node: node_index,
                reason: last_reason,
            }),
        }
    }
}

/// Runtime failure class reported by a scheduled backend. Each maps to a
/// stable contract-12 [`FallbackReason`] when the scheduler falls back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendRunError {
    UnsupportedOp,
    UnsupportedDType,
    ExceedsLimit,
    HostAlignment,
    DeviceBufferUnavailable,
    AdmissionRefused,
    SubmissionRejected,
    Timeout,
    Poisoned,
    NumericalRefusal,
}

impl BackendRunError {
    pub const fn reason(self) -> FallbackReason {
        match self {
            Self::UnsupportedOp => FallbackReason::UnsupportedOp,
            Self::UnsupportedDType => FallbackReason::UnsupportedDType,
            Self::ExceedsLimit => FallbackReason::ExceedsLimit,
            Self::HostAlignment => FallbackReason::HostAlignment,
            Self::DeviceBufferUnavailable => FallbackReason::DeviceBufferUnavailable,
            Self::AdmissionRefused => FallbackReason::AdmissionRefused,
            Self::SubmissionRejected => FallbackReason::SubmissionRejected,
            Self::Timeout => FallbackReason::Timeout,
            Self::Poisoned => FallbackReason::BackendPoisoned,
            Self::NumericalRefusal => FallbackReason::NumericalRefusal,
        }
    }
}

/// Node executor set keyed by backend index. `max_wait_ticks` is a hard bound
/// for async work; implementations must return `Timeout` rather than block
/// longer. The default `mark_poisoned` is a hook for cache/queue cleanup.
pub trait ScheduledBackends {
    fn run_node(
        &mut self,
        graph: &Graph,
        node_index: NodeIndex,
        node: &Node,
        backend: BackendId,
        max_wait_ticks: u64,
    ) -> Result<(), BackendRunError>;

    fn mark_poisoned(&mut self, _backend: BackendId) {}
}

/// Bounded execution limits supplied to [`execute_planned`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScheduleLimits {
    pub max_wait_ticks: u64,
}

impl ScheduleLimits {
    /// Synchronous CPU execution: every node completes on submission.
    pub const SYNC: Self = Self { max_wait_ticks: 0 };
}

/// Allocation-free scheduler counters. Fallback *reasons* live in
/// backend-api `OpCounters::fallback_snapshot` (contract 12); these counters
/// report node placement/fallback totals, bounded waits, timeout and poison
/// events for the existing `--op-profile` output.
#[derive(Debug)]
pub struct ScheduleStats {
    executed_nodes: AtomicU64,
    placed_nodes: AtomicU64,
    fallback_nodes: AtomicU64,
    bounded_waits: AtomicU64,
    timeouts: AtomicU64,
    poison_events: AtomicU64,
}

impl Default for ScheduleStats {
    fn default() -> Self {
        Self::new()
    }
}

impl ScheduleStats {
    pub const fn new() -> Self {
        Self {
            executed_nodes: AtomicU64::new(0),
            placed_nodes: AtomicU64::new(0),
            fallback_nodes: AtomicU64::new(0),
            bounded_waits: AtomicU64::new(0),
            timeouts: AtomicU64::new(0),
            poison_events: AtomicU64::new(0),
        }
    }

    pub fn reset(&self) {
        self.executed_nodes.store(0, Ordering::Relaxed);
        self.placed_nodes.store(0, Ordering::Relaxed);
        self.fallback_nodes.store(0, Ordering::Relaxed);
        self.bounded_waits.store(0, Ordering::Relaxed);
        self.timeouts.store(0, Ordering::Relaxed);
        self.poison_events.store(0, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> ScheduleStatsSnapshot {
        ScheduleStatsSnapshot {
            executed_nodes: self.executed_nodes.load(Ordering::Relaxed),
            placed_nodes: self.placed_nodes.load(Ordering::Relaxed),
            fallback_nodes: self.fallback_nodes.load(Ordering::Relaxed),
            bounded_waits: self.bounded_waits.load(Ordering::Relaxed),
            timeouts: self.timeouts.load(Ordering::Relaxed),
            poison_events: self.poison_events.load(Ordering::Relaxed),
        }
    }

    fn bump(counter: &AtomicU64) {
        counter.fetch_add(1, Ordering::Relaxed);
    }
}

/// Copyable snapshot of [`ScheduleStats`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScheduleStatsSnapshot {
    pub executed_nodes: u64,
    pub placed_nodes: u64,
    pub fallback_nodes: u64,
    pub bounded_waits: u64,
    pub timeouts: u64,
    pub poison_events: u64,
}

/// Executes `graph` using a prebuilt `PlacementPlan`. Every node runs on its
/// planned backend; if a node cannot run there (capability/runtime failure,
/// timeout, poison) it either fails with a typed `FallbackDisabled` error under
/// `FallbackPolicy::Disabled`, or explicitly runs on the plan's fallback
/// backend and increments `counters.record_fallback(op, reason)` — never
/// silently. `cancelled` is checked before each node; `limits.max_wait_ticks`
/// is passed to every scheduled backend call as a hard bound.
#[allow(clippy::too_many_arguments)]
pub fn execute_planned<B: ScheduledBackends>(
    graph: &Graph,
    state: &mut ExecutionState,
    plan: &PlacementPlan,
    limits: ScheduleLimits,
    mut cancelled: Option<&mut dyn FnMut() -> bool>,
    backends: &mut B,
    policy: FallbackPolicy,
    counters: Option<&OpCounters>,
    stats: Option<&ScheduleStats>,
) -> Result<ExecutionReport, ExecError> {
    if plan.len() != graph.node_count() {
        return Err(ExecError::InvalidBinding);
    }
    state.reset(graph)?;
    let expected = graph.node_count();
    let mut executed = 0u32;
    let mut poisoned = [false; MAX_BACKENDS];
    while let Some(node_index) = state.pop_ready() {
        if let Some(check) = cancelled.as_deref_mut() {
            if check() {
                return Err(ExecError::Cancelled);
            }
        }
        let slot = node_index as usize;
        if state.state[slot] != NODE_READY {
            continue;
        }
        state.state[slot] = NODE_RUNNING;
        let node = &graph.nodes()[slot];
        let placement = plan.get(node_index).ok_or(ExecError::InvalidBinding)?;
        let op_kind = node_op_kind(&node.op);
        let planned_fallback = placement.fallback_reason;
        let mut fallback_reason = planned_fallback;
        let mut runtime_failure = false;

        if planned_fallback.is_none() {
            let backend = placement.backend;
            let backend_slot = usize::from(backend);
            if backend_slot >= MAX_BACKENDS || poisoned[backend_slot] {
                fallback_reason = Some(FallbackReason::BackendPoisoned);
            } else {
                if let Some(stats) = stats {
                    ScheduleStats::bump(&stats.bounded_waits);
                }
                match backends.run_node(graph, node_index, node, backend, limits.max_wait_ticks) {
                    Ok(()) => {}
                    Err(error) => {
                        runtime_failure = true;
                        let reason = error.reason();
                        fallback_reason = Some(reason);
                        match error {
                            BackendRunError::Timeout => {
                                if backend_slot < MAX_BACKENDS && !poisoned[backend_slot] {
                                    poisoned[backend_slot] = true;
                                    backends.mark_poisoned(backend);
                                    if let Some(stats) = stats {
                                        ScheduleStats::bump(&stats.poison_events);
                                    }
                                }
                                if let Some(stats) = stats {
                                    ScheduleStats::bump(&stats.timeouts);
                                }
                            }
                            BackendRunError::Poisoned => {
                                if backend_slot < MAX_BACKENDS && !poisoned[backend_slot] {
                                    poisoned[backend_slot] = true;
                                    backends.mark_poisoned(backend);
                                    if let Some(stats) = stats {
                                        ScheduleStats::bump(&stats.poison_events);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        if let Some(reason) = fallback_reason {
            if policy.mode == FallbackMode::Disabled {
                return Err(ExecError::FallbackDisabled {
                    node: node_index,
                    reason,
                });
            }
            let fallback_backend = plan.fallback_backend().ok_or(ExecError::BackendFailed {
                node: node_index,
                reason,
            })?;
            if runtime_failure && fallback_backend == placement.backend
                || usize::from(fallback_backend) >= MAX_BACKENDS
                || poisoned[usize::from(fallback_backend)]
            {
                return Err(ExecError::BackendFailed {
                    node: node_index,
                    reason: FallbackReason::BackendPoisoned,
                });
            }
            if planned_fallback.is_none() {
                if let Some(stats) = stats {
                    ScheduleStats::bump(&stats.bounded_waits);
                }
                backends
                    .run_node(
                        graph,
                        node_index,
                        node,
                        fallback_backend,
                        limits.max_wait_ticks,
                    )
                    .map_err(|error| ExecError::BackendFailed {
                        node: node_index,
                        reason: error.reason(),
                    })?;
            } else {
                // Capability-gap fallback was placed directly on the CPU
                // backend at plan time; execute it there now.
                if let Some(stats) = stats {
                    ScheduleStats::bump(&stats.bounded_waits);
                }
                backends
                    .run_node(
                        graph,
                        node_index,
                        node,
                        placement.backend,
                        limits.max_wait_ticks,
                    )
                    .map_err(|error| ExecError::BackendFailed {
                        node: node_index,
                        reason: error.reason(),
                    })?;
            }
            if let Some(op) = op_kind {
                if let Some(counters) = counters {
                    counters.record_fallback(op, reason);
                }
            }
            if let Some(stats) = stats {
                ScheduleStats::bump(&stats.fallback_nodes);
            }
        } else if let Some(stats) = stats {
            ScheduleStats::bump(&stats.placed_nodes);
        }

        if let Some(stats) = stats {
            ScheduleStats::bump(&stats.executed_nodes);
        }
        state.state[slot] = NODE_DONE;
        executed = executed.saturating_add(1);
        for &dependent in graph.dependents(node_index) {
            let dep_slot = dependent as usize;
            if state.remaining[dep_slot] == 0 {
                return Err(ExecError::Incomplete {
                    executed,
                    expected: expected as u32,
                });
            }
            state.remaining[dep_slot] -= 1;
            if state.remaining[dep_slot] == 0 {
                state.state[dep_slot] = NODE_READY;
                state.push_ready(dependent)?;
            }
        }
    }
    if executed as usize != expected {
        return Err(ExecError::Incomplete {
            executed,
            expected: expected as u32,
        });
    }
    Ok(ExecutionReport {
        nodes_executed: executed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{AxpyOp, NodeFlags, RmsNormOp};
    use crate::tensor::{Layout, Shape, TensorRole, TensorSpec};
    use crate::{Alignment, TensorId};
    use alloc::vec;

    fn spec(id: u32, dtype: DType, bytes: u64, residency: Residency) -> TensorSpec {
        TensorSpec {
            id: TensorId(id),
            dtype,
            layout: Layout::RowMajor,
            shape: Shape::vector(8),
            role: TensorRole::State,
            residency,
            bytes,
            align: Alignment::F32,
            mem_category: None,
            liveness: None,
        }
    }

    fn rms_node(inputs: &[TensorId], outputs: &[TensorId]) -> Node {
        Node::new(
            NodeOp::RmsNorm(RmsNormOp {
                cols: 8,
                eps_bits: 1e-5f32.to_bits(),
                weight: 0,
            }),
            inputs,
            outputs,
            0,
            NodeFlags::NONE,
        )
        .unwrap()
    }

    fn axpy_node(inputs: &[TensorId], outputs: &[TensorId]) -> Node {
        Node::new(
            NodeOp::Axpy(AxpyOp {
                alpha_bits: 1.0f32.to_bits(),
                cols: 8,
            }),
            inputs,
            outputs,
            0,
            NodeFlags::WRITES_IN_PLACE,
        )
        .unwrap()
    }

    fn two_node_graph() -> Graph {
        let tensors = [
            spec(0, DType::F32, 64, Residency::HostBorrowed),
            spec(1, DType::F32, 64, Residency::HostOwned),
            spec(2, DType::F32, 64, Residency::HostOwned),
        ];
        let t0 = TensorId(0);
        let t1 = TensorId(1);
        let t2 = TensorId(2);
        let nodes = [rms_node(&[t0], &[t1]), axpy_node(&[t1, t2], &[t2])];
        Graph::build(&tensors, &nodes, crate::MemoryLimits::UNBOUNDED).unwrap()
    }

    fn profile(name: &'static str, kind: BackendKind, timings: &[(OpKind, u64)]) -> BackendProfile {
        let mut capabilities = Capabilities::cpu_reference(name, u64::MAX / 4, u32::MAX);
        capabilities.kind = kind;
        let mut costs = BackendCosts::default();
        for &(op, avg) in timings {
            costs.timing[op.index()] = Some(OpTimingSample::new(avg, 1));
        }
        BackendProfile {
            capabilities,
            costs,
            state: BackendState::default(),
            residency: BackendResidency::Host,
        }
    }

    #[test]
    fn cost_table_placement_prefers_measured_faster_backend() {
        let graph = two_node_graph();
        let scalar = profile(
            "scalar",
            BackendKind::CpuReference,
            &[(OpKind::RmsNorm, 1000), (OpKind::Axpy, 100)],
        );
        let aarch64 = profile(
            "aarch64",
            BackendKind::CpuSimd,
            &[(OpKind::RmsNorm, 50), (OpKind::Axpy, 10)],
        );
        let profiles = [scalar, aarch64];
        let scheduler = Scheduler::new(
            &profiles,
            ThermalSnapshot::UNKNOWN,
            FallbackPolicy::DISABLED,
        )
        .unwrap();
        let plan = scheduler.plan(&graph).unwrap();
        assert_eq!(plan.get(0).unwrap().backend, 1);
        assert_eq!(plan.get(1).unwrap().backend, 1);
        assert_eq!(plan.summary().ops_per_backend, [0, 2, 0, 0]);
        assert_eq!(plan.summary().unmeasured_nodes, 0);

        // Missing timing on the faster backend is unmeasured and loses to a
        // measured backend (no fabricated speedup).
        let aarch64_no_axpy = profile("aarch64", BackendKind::CpuSimd, &[(OpKind::RmsNorm, 50)]);
        let profiles = [scalar, aarch64_no_axpy];
        let scheduler = Scheduler::new(
            &profiles,
            ThermalSnapshot::UNKNOWN,
            FallbackPolicy::DISABLED,
        )
        .unwrap();
        let plan = scheduler.plan(&graph).unwrap();
        assert_eq!(plan.get(0).unwrap().backend, 1);
        assert_eq!(plan.get(1).unwrap().backend, 0);
        assert_eq!(plan.summary().ops_per_backend, [1, 1, 0, 0]);
    }

    #[test]
    fn cross_backend_sync_and_transfer_penalties_change_placement() {
        let graph = two_node_graph();
        let mut scalar = profile(
            "scalar",
            BackendKind::CpuReference,
            &[(OpKind::RmsNorm, 10), (OpKind::Axpy, 100)],
        );
        let mut aarch64 = profile(
            "aarch64",
            BackendKind::CpuSimd,
            &[(OpKind::RmsNorm, 100), (OpKind::Axpy, 10)],
        );
        scalar.costs.sync_ns = 10_000;
        aarch64.costs.sync_ns = 10_000;
        let profiles = [scalar, aarch64];
        let scheduler = Scheduler::new(
            &profiles,
            ThermalSnapshot::UNKNOWN,
            FallbackPolicy::DISABLED,
        )
        .unwrap();
        let plan = scheduler.plan(&graph).unwrap();
        // Axpy alone is faster on aarch64, but moving it away from the
        // RmsNorm-placed scalar backend pays the measured cross-backend sync,
        // so scalar wins both.
        assert_eq!(plan.get(0).unwrap().backend, 0);
        assert_eq!(plan.get(1).unwrap().backend, 0);

        // Transfer bytes (device-resident input crossing to host) dominate.
        let tensors = [
            spec(
                0,
                DType::F32,
                1024 * 1024,
                Residency::Device {
                    backend: 1,
                    slot: 0,
                },
            ),
            spec(1, DType::F32, 64, Residency::HostOwned),
        ];
        let t0 = TensorId(0);
        let t1 = TensorId(1);
        let graph = Graph::build(
            &tensors,
            &[rms_node(&[t0], &[t1])],
            crate::MemoryLimits::UNBOUNDED,
        )
        .unwrap();
        scalar.costs.transfer_ns_per_kib = 10;
        let profiles = [scalar];
        let scheduler = Scheduler::new(
            &profiles,
            ThermalSnapshot::UNKNOWN,
            FallbackPolicy::DISABLED,
        )
        .unwrap();
        let plan = scheduler.plan(&graph).unwrap();
        assert!(plan.summary().total_estimated_ns >= 10 * 1024);
    }

    #[test]
    fn thermal_snapshot_reads_platform_state_and_derates_cost() {
        struct Sensor(Option<i32>);
        impl ThermalSensor for Sensor {
            fn read_millicelsius(&self) -> Option<i32> {
                self.0
            }
        }
        struct Freq;
        impl CpuFrequency for Freq {
            fn current_khz(&self, _cpu: usize) -> Option<u32> {
                Some(1_000_000)
            }
        }
        struct Topo;
        impl CpuTopology for Topo {
            fn cores(&self, out: &mut [CoreInfo]) -> usize {
                if let Some(core) = out.first_mut() {
                    core.cpu = 0;
                    core.max_khz = Some(2_000_000);
                }
                1
            }
        }
        let sensor = Sensor(Some(42_000));
        let snapshot = ThermalSnapshot::from_platform(Some(&sensor), Some(&Freq), Some(&Topo), 0);
        assert_eq!(snapshot.temperature_millicelsius, Some(42_000));
        assert_eq!(snapshot.derate_permille(), 2000);

        let graph = two_node_graph();
        let mut cpu = profile(
            "cpu",
            BackendKind::CpuReference,
            &[(OpKind::RmsNorm, 100), (OpKind::Axpy, 100)],
        );
        let profiles = [cpu];
        let fast = Scheduler::new(
            &profiles,
            ThermalSnapshot::UNKNOWN,
            FallbackPolicy::DISABLED,
        )
        .unwrap()
        .plan(&graph)
        .unwrap();
        assert_eq!(fast.summary().total_estimated_ns, 200);
        let slow = Scheduler::new(&profiles, snapshot, FallbackPolicy::DISABLED)
            .unwrap()
            .plan(&graph)
            .unwrap();
        assert_eq!(slow.summary().total_estimated_ns, 400);
        assert_eq!(slow.summary().thermal_derate_permille, 2000);
        assert_eq!(slow.summary().temperature_millicelsius, Some(42_000));
        cpu.state.poisoned = true;
        let profiles = [cpu];
        let err = Scheduler::new(
            &profiles,
            ThermalSnapshot::UNKNOWN,
            FallbackPolicy::DISABLED,
        )
        .unwrap()
        .plan(&graph)
        .unwrap_err();
        assert!(matches!(err, ScheduleError::NoEligibleBackend { .. }));
    }

    #[test]
    fn split_rule_rejects_transfer_dominated_splits() {
        // Splitting saves 1000 ns compute but moves 1 MiB at 10 ns/KiB = 10240 ns.
        assert!(!split_allowed(2000, 1000, 1024 * 1024, 10, 0));
        assert!(!split_allowed(2000, 1000, 0, 10, 1000));
        // Only a measured saving greater than transfer+sync allows a split.
        assert!(split_allowed(20_000, 1000, 1024, 10, 100));
        assert!(!split_allowed(1000, 1000, 0, 10, 0));
    }

    #[test]
    fn capability_gap_plans_explicit_fallback_and_counts_reason() {
        let graph = two_node_graph();
        let mut fast = profile(
            "mock-accel",
            BackendKind::Accelerator,
            &[(OpKind::RmsNorm, 10), (OpKind::Axpy, 10)],
        );
        // Accelerator does not implement Axpy.
        fast.capabilities.ops &= !OpKind::Axpy.bit();
        let cpu = profile(
            "scalar",
            BackendKind::CpuReference,
            &[(OpKind::RmsNorm, 100), (OpKind::Axpy, 100)],
        );
        let profiles = [fast, cpu];
        let scheduler = Scheduler::new(
            &profiles,
            ThermalSnapshot::UNKNOWN,
            FallbackPolicy::PER_OP_EXACT,
        )
        .unwrap()
        .with_primary(0)
        .unwrap();
        let plan = scheduler.plan(&graph).unwrap();
        assert_eq!(
            plan.get(0).unwrap(),
            NodePlacement {
                backend: 0,
                fallback_reason: None
            }
        );
        assert_eq!(
            plan.get(1).unwrap(),
            NodePlacement {
                backend: 1,
                fallback_reason: Some(FallbackReason::UnsupportedOp)
            }
        );
        assert_eq!(plan.fallback_backend(), Some(1));

        struct Mock {
            executed: Vec<(BackendId, NodeIndex)>,
            fail_axpy: Option<BackendRunError>,
        }
        impl ScheduledBackends for Mock {
            fn run_node(
                &mut self,
                _graph: &Graph,
                node_index: NodeIndex,
                _node: &Node,
                backend: BackendId,
                _max_wait_ticks: u64,
            ) -> Result<(), BackendRunError> {
                self.executed.push((backend, node_index));
                if backend == 0 {
                    if let Some(error) = self.fail_axpy {
                        return Err(error);
                    }
                }
                Ok(())
            }
        }
        let counters = OpCounters::new();
        let stats = ScheduleStats::new();
        let mut state = ExecutionState::new();
        let mut mock = Mock {
            executed: Vec::new(),
            fail_axpy: None,
        };
        execute_planned(
            &graph,
            &mut state,
            &plan,
            ScheduleLimits::SYNC,
            None,
            &mut mock,
            FallbackPolicy::PER_OP_EXACT,
            Some(&counters),
            Some(&stats),
        )
        .unwrap();
        assert_eq!(mock.executed, vec![(0, 0), (1, 1)]);
        let fallback = counters.fallback_snapshot();
        assert_eq!(fallback.get(OpKind::Axpy, FallbackReason::UnsupportedOp), 1);
        assert_eq!(fallback.total(), 1);
        let snap = stats.snapshot();
        assert_eq!(snap.executed_nodes, 2);
        assert_eq!(snap.placed_nodes, 1);
        assert_eq!(snap.fallback_nodes, 1);

        // Disabled policy refuses at planning time instead of silently falling back.
        let profiles = [profiles[0], profiles[1]];
        let err = Scheduler::new(
            &profiles,
            ThermalSnapshot::UNKNOWN,
            FallbackPolicy::DISABLED,
        )
        .unwrap()
        .with_primary(0)
        .unwrap()
        .plan(&graph)
        .unwrap_err();
        assert_eq!(
            err,
            ScheduleError::CapabilityGap {
                node: 1,
                backend: 0,
                reason: FallbackReason::UnsupportedOp
            }
        );
    }

    #[test]
    fn capability_checks_record_dtype_limit_and_alignment_reasons() {
        let tensors = [
            spec(0, DType::F32, 64, Residency::HostBorrowed),
            spec(1, DType::F32, 64, Residency::HostOwned),
        ];
        let graph = Graph::build(
            &tensors,
            &[rms_node(&[TensorId(0)], &[TensorId(1)])],
            crate::MemoryLimits::UNBOUNDED,
        )
        .unwrap();
        let cpu = profile("scalar", BackendKind::CpuReference, &[]);
        let base_accel = profile("mock", BackendKind::Accelerator, &[]);
        let check = |mut accel: BackendProfile, expected: FallbackReason| {
            accel.capabilities.name = "mock";
            let profiles = [accel, cpu];
            let plan = Scheduler::new(
                &profiles,
                ThermalSnapshot::UNKNOWN,
                FallbackPolicy::PER_OP_EXACT,
            )
            .unwrap()
            .with_primary(0)
            .unwrap()
            .plan(&graph)
            .unwrap();
            assert_eq!(
                plan.get(0).unwrap(),
                NodePlacement {
                    backend: 1,
                    fallback_reason: Some(expected)
                }
            );
        };
        let mut dtype_gap = base_accel;
        dtype_gap.capabilities.activation_dtypes &= !DType::F32.bit();
        check(dtype_gap, FallbackReason::UnsupportedDType);

        let mut limit_gap = base_accel;
        limit_gap.capabilities.max_dim = 4;
        check(limit_gap, FallbackReason::ExceedsLimit);

        let mut align_gap = base_accel;
        align_gap.capabilities.host_alignment = Alignment::PAGE4K;
        check(align_gap, FallbackReason::HostAlignment);

        let mut poisoned = base_accel;
        poisoned.state.poisoned = true;
        check(poisoned, FallbackReason::BackendPoisoned);
    }

    #[test]
    fn runtime_failure_timeout_and_poison_fall_back_explicitly_with_bounded_wait() {
        let graph = two_node_graph();
        let fast = profile(
            "mock-accel",
            BackendKind::Accelerator,
            &[(OpKind::RmsNorm, 10), (OpKind::Axpy, 10)],
        );
        let cpu = profile(
            "scalar",
            BackendKind::CpuReference,
            &[(OpKind::RmsNorm, 100), (OpKind::Axpy, 100)],
        );
        let profiles = [fast, cpu];
        let plan = Scheduler::new(
            &profiles,
            ThermalSnapshot::UNKNOWN,
            FallbackPolicy::PER_OP_EXACT,
        )
        .unwrap()
        .with_primary(0)
        .unwrap()
        .plan(&graph)
        .unwrap();

        struct Mock {
            runs: Vec<(BackendId, NodeIndex, u64)>,
            error: Option<BackendRunError>,
            pending_ticks: u64,
            poisoned: Vec<BackendId>,
        }
        impl ScheduledBackends for Mock {
            fn run_node(
                &mut self,
                _graph: &Graph,
                node_index: NodeIndex,
                _node: &Node,
                backend: BackendId,
                max_wait_ticks: u64,
            ) -> Result<(), BackendRunError> {
                self.runs.push((backend, node_index, max_wait_ticks));
                if backend == 0 {
                    if self.pending_ticks > max_wait_ticks {
                        return Err(BackendRunError::Timeout);
                    }
                    if let Some(error) = self.error.take() {
                        return Err(error);
                    }
                }
                Ok(())
            }
            fn mark_poisoned(&mut self, backend: BackendId) {
                self.poisoned.push(backend);
            }
        }

        // Isolated submission failure: fallback counted with SubmissionRejected,
        // the next node still uses the planned accelerator.
        let counters = OpCounters::new();
        let stats = ScheduleStats::new();
        let mut state = ExecutionState::new();
        let mut mock = Mock {
            runs: Vec::new(),
            error: Some(BackendRunError::SubmissionRejected),
            pending_ticks: 0,
            poisoned: Vec::new(),
        };
        execute_planned(
            &graph,
            &mut state,
            &plan,
            ScheduleLimits { max_wait_ticks: 8 },
            None,
            &mut mock,
            FallbackPolicy::PER_OP_EXACT,
            Some(&counters),
            Some(&stats),
        )
        .unwrap();
        assert_eq!(
            counters
                .fallback_snapshot()
                .get(OpKind::RmsNorm, FallbackReason::SubmissionRejected),
            1
        );
        assert_eq!(mock.runs, vec![(0, 0, 8), (1, 0, 8), (0, 1, 8)]);
        assert_eq!(mock.poisoned, Vec::<BackendId>::new());

        // Bounded wait timeout: the timed-out accelerator is poisoned; this
        // node falls back with Timeout and the next node with BackendPoisoned.
        let counters = OpCounters::new();
        let stats = ScheduleStats::new();
        let mut state = ExecutionState::new();
        let mut mock = Mock {
            runs: Vec::new(),
            error: None,
            pending_ticks: 100,
            poisoned: Vec::new(),
        };
        execute_planned(
            &graph,
            &mut state,
            &plan,
            ScheduleLimits { max_wait_ticks: 8 },
            None,
            &mut mock,
            FallbackPolicy::PER_OP_EXACT,
            Some(&counters),
            Some(&stats),
        )
        .unwrap();
        let fallback = counters.fallback_snapshot();
        assert_eq!(fallback.get(OpKind::RmsNorm, FallbackReason::Timeout), 1);
        assert_eq!(
            fallback.get(OpKind::Axpy, FallbackReason::BackendPoisoned),
            1
        );
        assert_eq!(mock.runs, vec![(0, 0, 8), (1, 0, 8), (1, 1, 8)]);
        assert_eq!(mock.poisoned, vec![0]);
        let snap = stats.snapshot();
        assert_eq!(snap.timeouts, 1);
        assert_eq!(snap.poison_events, 1);
        assert_eq!(snap.fallback_nodes, 2);

        // FallbackPolicy::DISABLED turns the same timeout into a typed error
        // before any CPU fallback runs (never silent).
        let counters = OpCounters::new();
        let mut state = ExecutionState::new();
        let mut mock = Mock {
            runs: Vec::new(),
            error: Some(BackendRunError::SubmissionRejected),
            pending_ticks: 0,
            poisoned: Vec::new(),
        };
        let err = execute_planned(
            &graph,
            &mut state,
            &plan,
            ScheduleLimits { max_wait_ticks: 8 },
            None,
            &mut mock,
            FallbackPolicy::DISABLED,
            Some(&counters),
            None,
        )
        .unwrap_err();
        assert_eq!(
            err,
            ExecError::FallbackDisabled {
                node: 0,
                reason: FallbackReason::SubmissionRejected
            }
        );
        assert_eq!(mock.runs, vec![(0, 0, 8)]);
        assert_eq!(counters.fallback_snapshot().total(), 0);
    }

    #[test]
    fn cancellation_stops_before_next_node_and_is_not_a_fallback() {
        let graph = two_node_graph();
        let cpu = profile(
            "scalar",
            BackendKind::CpuReference,
            &[(OpKind::RmsNorm, 100), (OpKind::Axpy, 100)],
        );
        let profiles = [cpu];
        let plan = Scheduler::new(
            &profiles,
            ThermalSnapshot::UNKNOWN,
            FallbackPolicy::PER_OP_EXACT,
        )
        .unwrap()
        .plan(&graph)
        .unwrap();
        struct Mock {
            ran: u32,
        }
        impl ScheduledBackends for Mock {
            fn run_node(
                &mut self,
                _graph: &Graph,
                _node_index: NodeIndex,
                _node: &Node,
                _backend: BackendId,
                _max_wait_ticks: u64,
            ) -> Result<(), BackendRunError> {
                self.ran += 1;
                Ok(())
            }
        }
        let mut state = ExecutionState::new();
        let mut mock = Mock { ran: 0 };
        let counters = OpCounters::new();
        let stats = ScheduleStats::new();
        let mut calls = 0u32;
        let mut cancel = || {
            calls += 1;
            calls > 1
        };
        let err = execute_planned(
            &graph,
            &mut state,
            &plan,
            ScheduleLimits::SYNC,
            Some(&mut cancel),
            &mut mock,
            FallbackPolicy::PER_OP_EXACT,
            Some(&counters),
            Some(&stats),
        )
        .unwrap_err();
        assert_eq!(err, ExecError::Cancelled);
        assert_eq!(mock.ran, 1);
        assert_eq!(counters.fallback_snapshot().total(), 0);
        assert_eq!(stats.snapshot().executed_nodes, 1);
    }
}
