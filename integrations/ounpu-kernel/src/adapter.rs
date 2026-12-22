//! The `OunpuCpuBackend` implementation of `backend_api::AcceleratorBackend`.

use alloc::boxed::Box;
use alloc::vec::Vec;
use backend_api::{
    validate_graph, AcceleratorBackend, Alignment, BackendError, BackendKind, BufferRequest,
    Capabilities, DType, DeviceClass, ExecutionReport, FenceId, FenceState, GraphIo, GraphOp,
    MatMulActivation, OpGraph, OpKind, PreparedRegionRequest, Submission, TensorHandle, Timeout,
    WeightRequest, MAX_GRAPH_OPS,
};
use ounpu_core::platform_services::TaskPool;
use ounpu_core::Operation;
use ounpu_cpu_kernels::gemm;
use platform_api::WorkerPool;

/// Stable backend name reported in capabilities and provenance.
pub const BACKEND_NAME: &str = "ounpu-cpu-adapter";
/// Kernel id of the prepared f32 matmul executed by [`OunpuCpuBackend`].
pub const KERNEL_MATMUL_F32_PREPARED: &str = "ounpu-cpu-kernels::gemm::matmul_f32_prepared";
/// Kernel id of the weight packing used by [`OunpuCpuBackend::prepare_weight`].
pub const KERNEL_PREPARE_WEIGHTS: &str = "ounpu-cpu-kernels::gemm::prepare_weights";

pub use ounpu_core::platform_services::SerialTaskPool;

/// Backend + kernel id for evidence records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provenance {
    pub backend: &'static str,
    pub kernel_id: &'static str,
}

impl Provenance {
    /// Provenance of an executed prepared f32 matmul.
    pub const fn matmul_f32() -> Self {
        Self {
            backend: BACKEND_NAME,
            kernel_id: KERNEL_MATMUL_F32_PREPARED,
        }
    }

    /// Provenance of weight preparation (packing).
    pub const fn prepare_weights() -> Self {
        Self {
            backend: BACKEND_NAME,
            kernel_id: KERNEL_PREPARE_WEIGHTS,
        }
    }
}

/// [`TaskPool`] backed by baremetal.llm's [`platform_api::WorkerPool`].
///
/// The worker pool trait lives in `platform_api` (`crates/platform-api/src/lib.rs`),
/// which is the pool used by the inference core and platform ports.
pub struct WorkerPoolTaskPool<'a> {
    pool: &'a dyn WorkerPool,
}

impl<'a> WorkerPoolTaskPool<'a> {
    pub const fn new(pool: &'a dyn WorkerPool) -> Self {
        Self { pool }
    }
}

impl TaskPool for WorkerPoolTaskPool<'_> {
    fn workers(&self) -> usize {
        self.pool.workers()
    }

    fn run(&self, tasks: usize, f: &(dyn Fn(usize) + Sync)) {
        self.pool.run(tasks, f);
    }
}

/// Limits and memory budget of [`OunpuCpuBackend`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OunpuCpuConfig {
    pub max_tensor_bytes: u64,
    pub max_dim: u32,
    pub max_batch_tokens: u32,
    pub total_memory_bytes: Option<u64>,
}

impl Default for OunpuCpuConfig {
    fn default() -> Self {
        Self {
            max_tensor_bytes: u64::MAX / 4,
            max_dim: u32::MAX,
            max_batch_tokens: u32::MAX,
            total_memory_bytes: None,
        }
    }
}

/// Fixed metadata capacity: matches inference-core's
/// `ACCELERATOR_MAX_WEIGHTS` (512) plus the two activation device handles.
/// Keeping slots fixed avoids hidden metadata Vec growth inside the backend.
pub const MAX_BUFFER_HANDLES: usize = 512 + 2;
/// Bounded live-fence log capacity. Submissions complete synchronously;
/// releasing a fence removes it, and a full log refuses new submissions
/// before any execution or state change (C22-5). Fence ids are monotonically
/// increasing and never reused.
pub const FENCE_LOG_CAPACITY: usize = 64;

/// Identity of a prepared row region kept with its handle so a mismatching
/// graph request is refused. `rows` on the slot is the executable standalone
/// region height; this records the source matrix and row range it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PreparedRegionIdentity {
    weight_ty: DType,
    activation: MatMulActivation,
    full_rows: u32,
    row_start: u32,
    row_end: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlotKind {
    Raw,
    Prepared {
        rows: u32,
        cols: u32,
        region: Option<PreparedRegionIdentity>,
    },
}

#[derive(Debug)]
struct Slot {
    generation: u32,
    kind: SlotKind,
    data: Option<Vec<u8>>,
}

/// Baremetal.llm `AcceleratorBackend` over OUNPU's portable f32 CPU kernels.
///
/// Only `MatMul` with `F32` weights and `F32` activations is advertised
/// (`q8_0_f32_activation` is `false`). `prepare_weight` transposes the GGML
/// `[rows][cols]` weight bytes to OUNPU's `B = [cols][rows]` layout and packs
/// them with OUNPU's `prepare_weights`; `prepared_weight_bytes` reports OUNPU's
/// exact `packed_len` bound. `MatMulPrepared` executes OUNPU's
/// `matmul_f32_prepared` on the configured task pool. All submissions complete
/// synchronously, so fences poll/wait as `Complete` immediately.
pub struct OunpuCpuBackend<P: TaskPool> {
    pool: P,
    config: OunpuCpuConfig,
    slots: [Slot; MAX_BUFFER_HANDLES],
    /// Caller-owned scratch for non-full row ranges. `None` is fine for the
    /// full-row `MatMulPrepared` path used by inference; the caller allocates
    /// and ledger-admits any scratch before constructing the backend.
    scratch: Option<Box<[u8]>>,
    used_bytes: u64,
    total_allocated_bytes: u64,
    alloc_count: u64,
    free_count: u64,
    next_fence: u32,
    fences: [FenceId; FENCE_LOG_CAPACITY],
    fence_count: usize,
}

impl<P: TaskPool> OunpuCpuBackend<P> {
    /// Creates a backend with default generous limits and no partial-range
    /// scratch (the full-row X6 path needs none).
    pub fn new(pool: P) -> Self {
        Self::with_config(pool, OunpuCpuConfig::default())
    }

    /// Creates a backend with explicit limits and memory budget.
    pub fn with_config(pool: P, config: OunpuCpuConfig) -> Self {
        Self::with_parts(pool, config, None)
    }

    /// Creates a backend with a caller-owned scratch buffer for non-full
    /// `MatMulPrepared` row ranges. The caller must admit/charge the scratch
    /// bytes in the memory ledger before allocating and passing it here.
    pub fn with_scratch(pool: P, config: OunpuCpuConfig, scratch: Box<[u8]>) -> Self {
        Self::with_parts(pool, config, Some(scratch))
    }

    fn with_parts(pool: P, config: OunpuCpuConfig, scratch: Option<Box<[u8]>>) -> Self {
        Self {
            pool,
            config,
            slots: core::array::from_fn(|_| Slot {
                generation: 0,
                kind: SlotKind::Raw,
                data: None,
            }),
            scratch,
            used_bytes: 0,
            total_allocated_bytes: 0,
            alloc_count: 0,
            free_count: 0,
            next_fence: 0,
            fences: [FenceId(0); FENCE_LOG_CAPACITY],
            fence_count: 0,
        }
    }

    /// Bytes of caller-provided partial-row scratch, if any.
    pub fn scratch_capacity(&self) -> u64 {
        self.scratch.as_ref().map_or(0, |s| s.len() as u64)
    }

    pub fn config(&self) -> &OunpuCpuConfig {
        &self.config
    }

    /// Number of task units the configured pool reports.
    pub fn pool_workers(&self) -> usize {
        self.pool.workers()
    }

    /// Provenance of the kernel executed for `MatMulPrepared` (`MatMul` f32).
    pub const fn provenance(&self) -> Provenance {
        Provenance::matmul_f32()
    }

    /// Provenance of the weight packing step.
    pub const fn prepare_provenance(&self) -> Provenance {
        Provenance::prepare_weights()
    }

    /// Bytes currently held by live backend-owned handles.
    pub fn allocated_bytes(&self) -> u64 {
        self.used_bytes
    }

    /// Total bytes committed by successful allocations/packing (monotonic).
    pub fn total_allocated_bytes(&self) -> u64 {
        self.total_allocated_bytes
    }

    pub fn alloc_count(&self) -> u64 {
        self.alloc_count
    }

    pub fn free_count(&self) -> u64 {
        self.free_count
    }

    pub fn submission_count(&self) -> u32 {
        self.next_fence
    }

    /// Number of live fence records currently retained (bounded by
    /// [`FENCE_LOG_CAPACITY`]).
    pub fn retained_fence_count(&self) -> usize {
        self.fence_count
    }

    fn find_fence(&self, fence: FenceId) -> Option<usize> {
        if fence.0 == 0 {
            return None;
        }
        self.fences[..self.fence_count]
            .iter()
            .position(|&id| id == fence)
    }

    fn check_fence_admission(&self) -> Result<(), BackendError> {
        if self.fence_count >= FENCE_LOG_CAPACITY {
            return Err(BackendError::AdmissionRefused);
        }
        if self.next_fence == u32::MAX {
            return Err(BackendError::Device("fence counter exhausted"));
        }
        Ok(())
    }

    fn record_fence(&mut self, fence: FenceId) {
        debug_assert!(self.fence_count < FENCE_LOG_CAPACITY);
        self.fences[self.fence_count] = fence;
        self.fence_count += 1;
    }

    #[cfg(test)]
    pub(crate) fn force_next_fence(&mut self, next_fence: u32) {
        self.next_fence = next_fence;
    }

    fn available_bytes(&self) -> u64 {
        match self.config.total_memory_bytes {
            Some(total) => total.saturating_sub(self.used_bytes),
            None => u64::MAX,
        }
    }

    fn check_budget(&self, requested: u64) -> Result<(), BackendError> {
        let available = self.available_bytes();
        if requested > available {
            return Err(BackendError::OutOfMemory {
                requested,
                available,
            });
        }
        Ok(())
    }

    fn validate_weight_request(
        &self,
        request: &WeightRequest,
    ) -> Result<(Operation, u64), BackendError> {
        let caps = self.capabilities();
        request.validate_for(&caps)?;
        if request.weight_ty != DType::F32 || request.activation != MatMulActivation::F32 {
            return Err(BackendError::UnsupportedDType(request.weight_ty));
        }
        let expected_source = f32_source_len(request.rows, request.cols)?;
        if request.source_len_bytes != expected_source {
            return Err(BackendError::InvalidArgument(
                "weight source length does not match shape",
            ));
        }
        let op = ounpu_operation(request.rows, request.cols)?;
        let bound_usize =
            gemm::fp_prepare_bound(&op).ok_or(BackendError::UnsupportedDType(request.weight_ty))?;
        let bound = u64::try_from(bound_usize).map_err(|_| BackendError::ExceedsLimit {
            requested: u64::MAX,
            limit: caps.max_tensor_bytes,
        })?;
        if bound > caps.max_tensor_bytes {
            return Err(BackendError::ExceedsLimit {
                requested: bound,
                limit: caps.max_tensor_bytes,
            });
        }
        Ok((op, bound))
    }

    /// Validates one prepared-region request and computes the exact OUNPU
    /// prepared bound for the standalone region op, before any allocation.
    fn validate_region_request(
        &self,
        request: &PreparedRegionRequest,
    ) -> Result<(Operation, u64), BackendError> {
        let caps = self.capabilities();
        request.validate_for(&caps)?;
        if request.weight_ty != DType::F32 || request.activation != MatMulActivation::F32 {
            return Err(BackendError::UnsupportedDType(request.weight_ty));
        }
        if u64::from(request.rows) > u64::from(caps.max_dim) {
            return Err(BackendError::ExceedsLimit {
                requested: u64::from(request.rows),
                limit: u64::from(caps.max_dim),
            });
        }
        let region_rows = request.row_end - request.row_start;
        let expected_source = f32_source_len(region_rows, request.cols)?;
        if request.source_len_bytes != expected_source {
            return Err(BackendError::InvalidArgument(
                "region source length does not match F32 shape",
            ));
        }
        let op = ounpu_operation(region_rows, request.cols)?;
        let bound_usize =
            gemm::fp_prepare_bound(&op).ok_or(BackendError::UnsupportedDType(request.weight_ty))?;
        let bound = u64::try_from(bound_usize).map_err(|_| BackendError::ExceedsLimit {
            requested: u64::MAX,
            limit: caps.max_tensor_bytes,
        })?;
        if bound > caps.max_tensor_bytes {
            return Err(BackendError::ExceedsLimit {
                requested: bound,
                limit: caps.max_tensor_bytes,
            });
        }
        Ok((op, bound))
    }

    fn slot(&self, handle: TensorHandle) -> Result<&Slot, BackendError> {
        let slot = self
            .slots
            .get(handle.slot as usize)
            .ok_or(BackendError::InvalidHandle)?;
        let Some(data) = slot.data.as_ref() else {
            return Err(BackendError::InvalidHandle);
        };
        if slot.generation != handle.generation || handle.len_bytes != data.len() as u64 {
            return Err(BackendError::InvalidHandle);
        }
        Ok(slot)
    }

    fn slot_data(&self, handle: TensorHandle) -> Result<&[u8], BackendError> {
        let slot = self.slot(handle)?;
        slot.data.as_deref().ok_or(BackendError::InvalidHandle)
    }

    fn install_buffer(
        &mut self,
        kind: SlotKind,
        data: Vec<u8>,
        alignment: Alignment,
    ) -> Result<TensorHandle, BackendError> {
        let len_bytes = data.len() as u64;
        let slot_index = match self.slots.iter().position(|slot| slot.data.is_none()) {
            Some(index) => {
                let generation = self.slots[index].generation.wrapping_add(1);
                self.slots[index].generation = if generation == 0 { 1 } else { generation };
                self.slots[index].kind = kind;
                self.slots[index].data = Some(data);
                index
            }
            None => {
                return Err(BackendError::OutOfMemory {
                    requested: len_bytes,
                    available: 0,
                });
            }
        };
        self.used_bytes += len_bytes;
        self.total_allocated_bytes += len_bytes;
        self.alloc_count += 1;
        Ok(TensorHandle {
            slot: slot_index as u32,
            generation: self.slots[slot_index].generation,
            len_bytes,
            alignment,
        })
    }

    fn check_op(&self, op: &GraphOp, index: u32) -> Result<(), BackendError> {
        let caps = self.capabilities();
        match *op {
            GraphOp::MatMulPrepared {
                weight,
                weight_ty,
                activation,
                rows,
                cols,
                row_start,
                row_end,
                tokens,
                x,
                q8,
                out,
            } => {
                if !caps.supports_op(OpKind::MatMul) {
                    return Err(BackendError::UnsupportedOp {
                        op: OpKind::MatMul,
                        op_index: index,
                    });
                }
                if activation != MatMulActivation::F32 {
                    return Err(BackendError::UnsupportedDType(weight_ty));
                }
                if !caps.supports_matmul_contract(weight_ty, activation) {
                    return Err(BackendError::UnsupportedDType(weight_ty));
                }
                for (requested, limit) in [
                    (u64::from(rows), u64::from(caps.max_dim)),
                    (u64::from(cols), u64::from(caps.max_dim)),
                    (u64::from(tokens), u64::from(caps.max_batch_tokens)),
                ] {
                    if requested > limit {
                        return Err(BackendError::ExceedsLimit { requested, limit });
                    }
                }
                if row_start >= row_end || row_end > rows {
                    return Err(BackendError::InvalidArgument(
                        "invalid matmul_prepared row range",
                    ));
                }
                if tokens == 0 {
                    return Err(BackendError::InvalidArgument(
                        "matmul_prepared tokens is zero",
                    ));
                }
                if q8.is_some() {
                    return Err(BackendError::InvalidArgument(
                        "f32 activation matmul requires q8 to be None",
                    ));
                }
                let weight_slot = self.slot(weight)?;
                match weight_slot.kind {
                    SlotKind::Prepared {
                        rows: prepared_rows,
                        cols: prepared_cols,
                        region,
                    } if prepared_rows == rows && prepared_cols == cols => {
                        if let Some(region) = region {
                            if region.weight_ty != weight_ty
                                || region.activation != activation
                                || row_start != 0
                                || row_end != rows
                            {
                                return Err(BackendError::InvalidArgument(
                                    "prepared region handle does not match this request",
                                ));
                            }
                        }
                    }
                    _ => {
                        return Err(BackendError::InvalidArgument(
                            "weight handle is not a prepared weight for this shape",
                        ));
                    }
                }
                let x_slot = self.slot(x)?;
                if !matches!(x_slot.kind, SlotKind::Raw) {
                    return Err(BackendError::InvalidArgument(
                        "activation handle is not a raw buffer",
                    ));
                }
                let out_slot = self.slot(out)?;
                if !matches!(out_slot.kind, SlotKind::Raw) {
                    return Err(BackendError::InvalidArgument(
                        "output handle is not a raw buffer",
                    ));
                }
                if x.slot == out.slot {
                    return Err(BackendError::InvalidArgument(
                        "activation and output handles alias",
                    ));
                }
                let row_count = u64::from(row_end - row_start);
                let x_bytes = checked_tensor_bytes(
                    u64::from(tokens),
                    u64::from(cols),
                    4,
                    caps.max_tensor_bytes,
                )?;
                let out_bytes =
                    checked_tensor_bytes(u64::from(tokens), row_count, 4, caps.max_tensor_bytes)?;
                if x_bytes > x.len_bytes {
                    return Err(BackendError::ExceedsLimit {
                        requested: x_bytes,
                        limit: x.len_bytes,
                    });
                }
                if out_bytes > out.len_bytes {
                    return Err(BackendError::ExceedsLimit {
                        requested: out_bytes,
                        limit: out.len_bytes,
                    });
                }
                if !(row_start == 0 && row_end == rows) {
                    let full_bytes = checked_tensor_bytes(
                        u64::from(tokens),
                        u64::from(rows),
                        4,
                        caps.max_tensor_bytes,
                    )?;
                    let scratch_cap = self.scratch_capacity();
                    if scratch_cap == 0 {
                        return Err(BackendError::UnsupportedCapability(
                            "partial row range requires caller scratch",
                        ));
                    }
                    if scratch_cap < full_bytes {
                        return Err(BackendError::ExceedsLimit {
                            requested: full_bytes,
                            limit: scratch_cap,
                        });
                    }
                }
                Ok(())
            }
            _ => Err(BackendError::UnsupportedOp {
                op: op.kind(),
                op_index: index,
            }),
        }
    }

    fn execute_op(&mut self, op: &GraphOp, index: u32) -> Result<(), BackendError> {
        self.check_op(op, index)?;
        let GraphOp::MatMulPrepared {
            weight,
            rows,
            cols,
            row_start,
            row_end,
            tokens,
            x,
            out,
            ..
        } = *op
        else {
            return Err(BackendError::UnsupportedOp {
                op: op.kind(),
                op_index: index,
            });
        };
        let m = tokens as usize;
        let k = cols as usize;
        let n = rows as usize;
        let row_start = row_start as usize;
        let row_end = row_end as usize;
        let row_count = row_end - row_start;
        let weight_len = gemm::packed_len(k, n, false);
        let x_len = checked_tensor_bytes(
            u64::from(tokens),
            u64::from(cols),
            4,
            self.config.max_tensor_bytes,
        )? as usize;
        let full_len = checked_tensor_bytes(
            u64::from(tokens),
            u64::from(rows),
            4,
            self.config.max_tensor_bytes,
        )? as usize;
        let out_len = checked_tensor_bytes(
            u64::from(tokens),
            row_count as u64,
            4,
            self.config.max_tensor_bytes,
        )? as usize;
        let weight_index = weight.slot as usize;
        let x_index = x.slot as usize;
        let out_index = out.slot as usize;
        let pool = &self.pool;
        let scratch = self.scratch.as_deref_mut();
        let [weight_slot, x_slot, out_slot] = self
            .slots
            .get_disjoint_mut([weight_index, x_index, out_index])
            .map_err(|_| BackendError::InvalidHandle)?;
        let weight_bytes = slot_bytes(weight_slot, weight)?;
        if weight_len > weight_bytes.len() {
            return Err(BackendError::ExceedsLimit {
                requested: weight_len as u64,
                limit: weight_bytes.len() as u64,
            });
        }
        let x_bytes = slot_bytes(x_slot, x)?;
        if x_len > x_bytes.len() {
            return Err(BackendError::ExceedsLimit {
                requested: x_len as u64,
                limit: x_bytes.len() as u64,
            });
        }
        if row_start == 0 && row_end == n {
            let out_data = slot_data_mut(out_slot, out)?;
            if full_len > out_data.len() {
                return Err(BackendError::ExceedsLimit {
                    requested: full_len as u64,
                    limit: out_data.len() as u64,
                });
            }
            gemm::matmul_f32_prepared(
                m,
                k,
                n,
                &x_bytes[..x_len],
                &weight_bytes[..weight_len],
                &mut out_data[..full_len],
                pool,
            );
            return Ok(());
        }
        let Some(scratch) = scratch else {
            return Err(BackendError::UnsupportedCapability(
                "partial row range requires caller scratch",
            ));
        };
        if full_len > scratch.len() {
            return Err(BackendError::ExceedsLimit {
                requested: full_len as u64,
                limit: scratch.len() as u64,
            });
        }
        gemm::matmul_f32_prepared(
            m,
            k,
            n,
            &x_bytes[..x_len],
            &weight_bytes[..weight_len],
            &mut scratch[..full_len],
            pool,
        );
        let out_data = slot_data_mut(out_slot, out)?;
        if out_len > out_data.len() {
            return Err(BackendError::ExceedsLimit {
                requested: out_len as u64,
                limit: out_data.len() as u64,
            });
        }
        let token_row_bytes = n * 4;
        let out_row_bytes = row_count * 4;
        for token in 0..m {
            let src_base = token * token_row_bytes + row_start * 4;
            let dst_base = token * out_row_bytes;
            out_data[dst_base..dst_base + out_row_bytes]
                .copy_from_slice(&scratch[src_base..src_base + out_row_bytes]);
        }
        Ok(())
    }

    fn issue_fence(&mut self) -> Result<FenceId, BackendError> {
        let next = self
            .next_fence
            .checked_add(1)
            .ok_or(BackendError::Device("fence counter exhausted"))?;
        self.next_fence = next;
        let fence = FenceId(next);
        self.record_fence(fence);
        Ok(fence)
    }

    fn known_fence(&self, fence: FenceId) -> Result<(), BackendError> {
        if self.find_fence(fence).is_some() {
            Ok(())
        } else {
            Err(BackendError::InvalidFence(fence))
        }
    }
}

impl<P: TaskPool> AcceleratorBackend for OunpuCpuBackend<P> {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            name: BACKEND_NAME,
            kind: BackendKind::CpuSimd,
            ops: OpKind::MatMul.bit(),
            weight_dtypes: DType::F32.bit(),
            activation_dtypes: DType::F32.bit(),
            q8_0_f32_activation: false,
            max_tensor_bytes: self.config.max_tensor_bytes,
            total_memory_bytes: self.config.total_memory_bytes,
            max_batch_tokens: self.config.max_batch_tokens,
            max_dim: self.config.max_dim,
            supports_device_buffers: true,
            accepts_whole_graph: true,
            asynchronous: false,
            host_alignment: Alignment::BYTE,
            max_graph_ops: MAX_GRAPH_OPS,
        }
    }

    fn device_class(&self) -> DeviceClass {
        // This adapter executes only OUNPU's portable CPU kernels.
        DeviceClass::Cpu
    }

    fn allocate(&mut self, request: BufferRequest) -> Result<TensorHandle, BackendError> {
        if request.len_bytes == 0 {
            return Err(BackendError::InvalidArgument("zero-length buffer"));
        }
        let caps = self.capabilities();
        if request.len_bytes > caps.max_tensor_bytes {
            return Err(BackendError::ExceedsLimit {
                requested: request.len_bytes,
                limit: caps.max_tensor_bytes,
            });
        }
        self.check_budget(request.len_bytes)?;
        let len = usize::try_from(request.len_bytes).map_err(|_| BackendError::ExceedsLimit {
            requested: request.len_bytes,
            limit: usize::MAX as u64,
        })?;
        let mut data = Vec::new();
        data.try_reserve_exact(len)
            .map_err(|_| BackendError::OutOfMemory {
                requested: request.len_bytes,
                available: self.available_bytes(),
            })?;
        data.resize(len, 0u8);
        self.install_buffer(SlotKind::Raw, data, request.alignment)
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        let slot = self
            .slots
            .get_mut(handle.slot as usize)
            .ok_or(BackendError::InvalidHandle)?;
        if slot.generation != handle.generation {
            return Err(BackendError::InvalidHandle);
        }
        let len_bytes = match slot.data.as_ref() {
            Some(data) if handle.len_bytes == data.len() as u64 => data.len() as u64,
            _ => return Err(BackendError::InvalidHandle),
        };
        slot.data = None;
        slot.kind = SlotKind::Raw;
        let generation = slot.generation.wrapping_add(1);
        slot.generation = if generation == 0 { 1 } else { generation };
        self.used_bytes = self.used_bytes.saturating_sub(len_bytes);
        self.free_count += 1;
        Ok(())
    }

    fn write(&mut self, handle: TensorHandle, offset: u64, src: &[u8]) -> Result<(), BackendError> {
        let capacity = handle.len_bytes;
        let len = src.len() as u64;
        let end = offset.checked_add(len).ok_or(BackendError::OutOfBounds {
            offset,
            len,
            capacity,
        })?;
        if end > capacity {
            return Err(BackendError::OutOfBounds {
                offset,
                len,
                capacity,
            });
        }
        let slot = self
            .slots
            .get_mut(handle.slot as usize)
            .ok_or(BackendError::InvalidHandle)?;
        if slot.generation != handle.generation {
            return Err(BackendError::InvalidHandle);
        }
        let Some(data) = slot.data.as_mut() else {
            return Err(BackendError::InvalidHandle);
        };
        if handle.len_bytes != data.len() as u64 {
            return Err(BackendError::InvalidHandle);
        }
        data[offset as usize..end as usize].copy_from_slice(src);
        Ok(())
    }

    fn read(&self, handle: TensorHandle, offset: u64, dst: &mut [u8]) -> Result<(), BackendError> {
        let capacity = handle.len_bytes;
        let len = dst.len() as u64;
        let end = offset.checked_add(len).ok_or(BackendError::OutOfBounds {
            offset,
            len,
            capacity,
        })?;
        if end > capacity {
            return Err(BackendError::OutOfBounds {
                offset,
                len,
                capacity,
            });
        }
        let data = self.slot_data(handle)?;
        dst.copy_from_slice(&data[offset as usize..end as usize]);
        Ok(())
    }

    fn submit_graph(
        &mut self,
        graph: &OpGraph<'_>,
        _io: &mut dyn GraphIo,
        _policy: backend_api::FallbackPolicy,
    ) -> Result<Submission, BackendError> {
        self.check_fence_admission()?;
        let caps = self.capabilities();
        if graph.len() > caps.max_graph_ops as usize {
            return Err(BackendError::InvalidArgument("graph exceeds max_graph_ops"));
        }
        validate_graph(graph)?;
        for (index, op) in graph.ops.iter().enumerate() {
            self.check_op(op, index as u32)?;
        }
        for (index, op) in graph.ops.iter().enumerate() {
            self.execute_op(op, index as u32)?;
        }
        let fence = self.issue_fence()?;
        // Allocation-free report: one Backend op per graph entry, no
        // disposition Vec (X6 accepts an empty disposition vector for
        // allocation-free backends; fallback_ops/numerical_change are zero).
        let report = ExecutionReport {
            dispositions: Vec::new(),
            backend_ops: graph.len() as u32,
            fallback_ops: 0,
            numerical_change: false,
        };
        Ok(Submission { fence, report })
    }

    fn prepared_weight_bytes(&self, request: &WeightRequest) -> Result<u64, BackendError> {
        let (_op, bound) = self.validate_weight_request(request)?;
        Ok(bound)
    }

    fn prepared_region_bytes(&self, request: &PreparedRegionRequest) -> Result<u64, BackendError> {
        let (_op, bound) = self.validate_region_request(request)?;
        Ok(bound)
    }

    fn prepare_weight_region(
        &mut self,
        request: &PreparedRegionRequest,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        let (_op, bound) = self.validate_region_request(request)?;
        if data.len() as u64 != request.source_len_bytes {
            return Err(BackendError::InvalidArgument(
                "region weight data length does not match request",
            ));
        }
        self.check_budget(bound)?;
        let region_rows = request.row_end - request.row_start;
        let rows = region_rows as usize;
        let cols = request.cols as usize;
        let fill = |range: core::ops::Range<usize>, nr: usize, panel: &mut [u8]| {
            for (j, weight_row) in (range.start..range.end).enumerate() {
                let src_row = weight_row * cols * 4;
                for col in 0..cols {
                    let src = src_row + col * 4;
                    let dst = (col * nr + j) * 4;
                    panel[dst..dst + 4].copy_from_slice(&data[src..src + 4]);
                }
            }
        };
        let packed = gemm::pack_b_columns(cols, rows, false, &fill, &self.pool);
        if packed.len() as u64 != bound {
            return Err(BackendError::Device(
                "OUNPU prepared region weight length differs from prepared_weight_bytes",
            ));
        }
        self.install_buffer(
            SlotKind::Prepared {
                rows: region_rows,
                cols: request.cols,
                region: Some(PreparedRegionIdentity {
                    weight_ty: request.weight_ty,
                    activation: request.activation,
                    full_rows: request.rows,
                    row_start: request.row_start,
                    row_end: request.row_end,
                }),
            },
            packed,
            Alignment::BYTE,
        )
    }

    fn prepare_weight(
        &mut self,
        request: &WeightRequest,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        let (_op, bound) = self.validate_weight_request(request)?;
        if data.len() as u64 != request.source_len_bytes {
            return Err(BackendError::InvalidArgument(
                "weight data length does not match request",
            ));
        }
        self.check_budget(bound)?;
        let rows = request.rows as usize;
        let cols = request.cols as usize;
        // Stream directly from GGML row-major `[rows][cols]` bytes into
        // OUNPU's packed `NR`-column panels through the public column-fill
        // API; no transient transpose or pack Vec is allocated here.
        let fill = |range: core::ops::Range<usize>, nr: usize, panel: &mut [u8]| {
            for (j, weight_row) in (range.start..range.end).enumerate() {
                let src_row = weight_row * cols * 4;
                for col in 0..cols {
                    let src = src_row + col * 4;
                    let dst = (col * nr + j) * 4;
                    panel[dst..dst + 4].copy_from_slice(&data[src..src + 4]);
                }
            }
        };
        let packed = gemm::pack_b_columns(cols, rows, false, &fill, &self.pool);
        if packed.len() as u64 != bound {
            return Err(BackendError::Device(
                "OUNPU prepared weight length differs from prepared_weight_bytes",
            ));
        }
        self.install_buffer(
            SlotKind::Prepared {
                rows: request.rows,
                cols: request.cols,
                region: None,
            },
            packed,
            Alignment::BYTE,
        )
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        self.known_fence(fence)?;
        Ok(FenceState::Complete)
    }

    fn wait(&mut self, fence: FenceId, _timeout: Timeout) -> Result<(), BackendError> {
        self.known_fence(fence)?;
        Ok(())
    }

    fn release_fence(&mut self, fence: FenceId) -> Result<(), BackendError> {
        let Some(index) = self.find_fence(fence) else {
            return Err(BackendError::InvalidFence(fence));
        };
        self.fences.copy_within(index + 1..self.fence_count, index);
        self.fence_count -= 1;
        self.fences[self.fence_count] = FenceId(0);
        Ok(())
    }
}

impl core::fmt::Debug for WorkerPoolTaskPool<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("WorkerPoolTaskPool")
            .field("workers", &self.pool.workers())
            .finish()
    }
}

impl<P: TaskPool> core::fmt::Debug for OunpuCpuBackend<P> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("OunpuCpuBackend")
            .field("workers", &self.pool_workers())
            .field("config", &self.config)
            .field("used_bytes", &self.used_bytes)
            .field("total_allocated_bytes", &self.total_allocated_bytes)
            .finish()
    }
}

fn slot_bytes(slot: &Slot, handle: TensorHandle) -> Result<&[u8], BackendError> {
    if slot.generation != handle.generation {
        return Err(BackendError::InvalidHandle);
    }
    let Some(data) = slot.data.as_ref() else {
        return Err(BackendError::InvalidHandle);
    };
    if handle.len_bytes != data.len() as u64 {
        return Err(BackendError::InvalidHandle);
    }
    Ok(data)
}

fn slot_data_mut(slot: &mut Slot, handle: TensorHandle) -> Result<&mut Vec<u8>, BackendError> {
    if slot.generation != handle.generation {
        return Err(BackendError::InvalidHandle);
    }
    let Some(data) = slot.data.as_mut() else {
        return Err(BackendError::InvalidHandle);
    };
    if handle.len_bytes != data.len() as u64 {
        return Err(BackendError::InvalidHandle);
    }
    Ok(data)
}

fn f32_source_len(rows: u32, cols: u32) -> Result<u64, BackendError> {
    u64::from(rows)
        .checked_mul(u64::from(cols))
        .and_then(|n| n.checked_mul(4))
        .ok_or(BackendError::InvalidArgument("weight shape overflows"))
}

fn ounpu_operation(rows: u32, cols: u32) -> Result<Operation, BackendError> {
    let n = usize::try_from(rows).map_err(|_| BackendError::ExceedsLimit {
        requested: u64::from(rows),
        limit: usize::MAX as u64,
    })?;
    let k = usize::try_from(cols).map_err(|_| BackendError::ExceedsLimit {
        requested: u64::from(cols),
        limit: usize::MAX as u64,
    })?;
    Ok(Operation::MatMulF32 { m: 1, k, n })
}

fn checked_tensor_bytes(a: u64, b: u64, elem_bytes: u64, limit: u64) -> Result<u64, BackendError> {
    let bytes = a
        .checked_mul(b)
        .and_then(|v| v.checked_mul(elem_bytes))
        .ok_or(BackendError::ExceedsLimit {
            requested: u64::MAX,
            limit,
        })?;
    if bytes > limit {
        return Err(BackendError::ExceedsLimit {
            requested: bytes,
            limit,
        });
    }
    Ok(bytes)
}
