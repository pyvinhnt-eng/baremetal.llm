//! `OunpuAndroidAdapter`: `backend_api::AcceleratorBackend` over OUNPU's Rust
//! `Runtime`/`Prepared` API for `MatMulQ8_0F32` (f32 activations, never SDOT).

use std::sync::Arc;

use backend_api::{
    AcceleratorBackend, Alignment, BackendError, BackendKind, BufferRequest, Capabilities, DType,
    DeviceClass, ExecutionReport, FenceId, FenceState, GraphIo, GraphOp, MatMulActivation,
    OpDisposition, OpGraph, OpKind, PreparedRegionRequest, Submission, TensorHandle, Timeout,
    WeightRequest,
};
#[cfg(feature = "ternary")]
use backend_api::{Tq1Q8KMatmul, Tq1Q8KWeight};
use openunifiednpu::{
    Device, DeviceKind, ErrorKind, ExecutionPolicy, Operation, Prepared, Runtime,
};

/// Stable adapter name reported in capabilities.
pub const BACKEND_NAME: &str = "ounpu-android-adapter";
/// OUNPU backend name for the default CPU runtime.
pub const CPU_BACKEND: &str = "cpu";
/// OUNPU backend name for the opt-in Vulkan runtime.
pub const VULKAN_BACKEND: &str = "vulkan";
/// OUNPU operation kind name executed by this adapter.
pub const KERNEL_OP: &str = "matmul_q8_0_f32";
/// Bounded live-fence log capacity. All submissions complete synchronously;
/// releasing a fence removes it, and a full log refuses new submissions before
/// any execution or state change (C22-5). Fence ids are monotonically
/// increasing and never reused.
pub const FENCE_LOG_CAPACITY: usize = 64;

fn device_class_for_kind(kind: DeviceKind) -> Result<DeviceClass, BackendError> {
    match kind {
        DeviceKind::Cpu => Ok(DeviceClass::Cpu),
        DeviceKind::Gpu => Ok(DeviceClass::Gpu),
        DeviceKind::DspVector => Ok(DeviceClass::Dsp),
        DeviceKind::NpuTensor => Err(BackendError::UnsupportedCapability(
            "OUNPU NpuTensor backend has no matching DeviceClass",
        )),
    }
}

/// OUNPU backend selected by [`OunpuAndroidConfig`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OunpuBackend {
    /// OUNPU CPU backend under `ExecutionPolicy::CpuOnly` (default).
    #[default]
    Cpu,
    /// OUNPU Vulkan backend under `ExecutionPolicy::ExplicitBackend("vulkan")`
    /// (no CPU fallback). Requires the `vulkan` Cargo feature.
    #[cfg(feature = "vulkan")]
    Vulkan,
}

/// Limits and runtime configuration of [`OunpuAndroidAdapter`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OunpuAndroidConfig {
    pub backend: OunpuBackend,
    /// Maximum bytes held by all live OUNPU `Prepared` operations
    /// (`RuntimeBuilder::prepared_memory_budget`).
    pub prepared_memory_budget: usize,
    pub max_tensor_bytes: u64,
    pub max_dim: u32,
    pub max_batch_tokens: u32,
    pub total_memory_bytes: Option<u64>,
}

impl Default for OunpuAndroidConfig {
    fn default() -> Self {
        Self {
            backend: OunpuBackend::Cpu,
            prepared_memory_budget: openunifiednpu::DEFAULT_PREPARED_BUDGET,
            max_tensor_bytes: 1 << 30,
            max_dim: u32::MAX,
            max_batch_tokens: u32::MAX,
            total_memory_bytes: None,
        }
    }
}

/// Provenance of the last executed `MatMulPrepared` op, taken from OUNPU's
/// `ExecutionReport` (backend name and kernel id) plus the C21-8 fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provenance {
    pub backend: &'static str,
    pub kernel_id: Option<&'static str>,
    pub device_kind: DeviceKind,
    pub implementation: &'static str,
    pub prepared: bool,
    pub fallback: bool,
}

/// The OUNPU `Device` used only to query `Device::prepare_bound` without
/// opening or mutating the runtime's own sessions.
enum BoundDevice {
    Cpu(ounpu_backend_cpu::CpuDevice),
    #[cfg(feature = "vulkan")]
    Vulkan(Box<dyn Device>),
}

impl BoundDevice {
    fn prepare_bound(&self, op: &Operation) -> Result<usize, openunifiednpu::Error> {
        match self {
            Self::Cpu(device) => device.prepare_bound(op),
            #[cfg(feature = "vulkan")]
            Self::Vulkan(device) => device.prepare_bound(op),
        }
    }
}

/// Owns a prepared OUNPU op beside an `Arc<Runtime>` clone keeping the runtime
/// allocation alive for the op's lifetime.
struct OwnedPrepared {
    // Declared before `_runtime`: field drop order drops the prepared op
    // while its runtime Arc is still alive.
    inner: Prepared<'static>,
    _runtime: Arc<Runtime>,
}

impl OwnedPrepared {
    fn new(runtime: Arc<Runtime>, prepared: Prepared<'_>) -> Self {
        // SAFETY: `runtime` is an `Arc<Runtime>` (shared ownership, stable heap
        // address). The returned `Prepared` only borrows that allocation for
        // access through `&Runtime`, and `_runtime` keeps a clone alive as
        // long as this struct exists. `OwnedPrepared` never exposes the
        // `'static` lifetime: only `&self` methods returning owned reports are
        // called, and `inner` is dropped before `_runtime` (field order).
        let prepared: Prepared<'static> =
            unsafe { std::mem::transmute::<Prepared<'_>, Prepared<'static>>(prepared) };
        Self {
            inner: prepared,
            _runtime: runtime,
        }
    }
}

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

enum SlotData {
    Raw(Vec<u8>),
    #[cfg(feature = "ternary")]
    Ternary {
        rows: u32,
        cols: u32,
        op: Box<OwnedPrepared>,
    },
    Prepared {
        rows: u32,
        cols: u32,
        region: Option<PreparedRegionIdentity>,
        op: Box<OwnedPrepared>,
    },
}

struct Slot {
    generation: u32,
    len_bytes: u64,
    data: Option<SlotData>,
}

/// baremetal.llm `AcceleratorBackend` backed by OUNPU's prepared
/// `MatMulQ8_0F32` kernel.
pub struct OunpuAndroidAdapter {
    config: OunpuAndroidConfig,
    runtime: Arc<Runtime>,
    bound_device: BoundDevice,
    /// Device class derived from the selected OUNPU backend's reported
    /// `DeviceKind` (never inferred from the adapter configuration alone).
    device_class: DeviceClass,
    backend_kind: DeviceKind,
    slots: Vec<Slot>,
    used_bytes: u64,
    total_allocated_bytes: u64,
    alloc_count: u64,
    free_count: u64,
    next_fence: u32,
    fences: [FenceId; FENCE_LOG_CAPACITY],
    fence_count: usize,
    poisoned: bool,
    last_provenance: Option<Provenance>,
}

impl core::fmt::Debug for OunpuAndroidAdapter {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("OunpuAndroidAdapter")
            .field("config", &self.config)
            .field("device_class", &self.device_class)
            .field("backend_kind", &self.backend_kind)
            .field("used_bytes", &self.used_bytes)
            .field("alloc_count", &self.alloc_count)
            .field("free_count", &self.free_count)
            .field("poisoned", &self.poisoned)
            .field("last_provenance", &self.last_provenance)
            .finish()
    }
}

impl OunpuAndroidAdapter {
    /// Creates an adapter with the default OUNPU CPU backend and generous
    /// limits.
    pub fn new() -> Result<Self, BackendError> {
        Self::with_config(OunpuAndroidConfig::default())
    }

    /// Creates an adapter with explicit limits/backend selection.
    pub fn with_config(config: OunpuAndroidConfig) -> Result<Self, BackendError> {
        let (policy, bound_device) = match config.backend {
            OunpuBackend::Cpu => (
                ExecutionPolicy::CpuOnly,
                BoundDevice::Cpu(ounpu_backend_cpu::CpuDevice::with_threads(1)),
            ),
            #[cfg(feature = "vulkan")]
            OunpuBackend::Vulkan => {
                use openunifiednpu::Backend as _;
                let device = ounpu_backend_vulkan::VulkanBackend::default()
                    .open()
                    .map_err(|e| map_ounpu_error(&e, 0, 0, DType::Q8_0))?;
                (
                    ExecutionPolicy::ExplicitBackend(VULKAN_BACKEND.to_string()),
                    BoundDevice::Vulkan(device),
                )
            }
        };
        let runtime = Runtime::builder()
            .execution_policy(policy)
            .prepared_memory_budget(config.prepared_memory_budget)
            .try_build()
            .map_err(|e| map_ounpu_error(&e, 0, 0, DType::Q8_0))?;
        let selected_backend = match config.backend {
            OunpuBackend::Cpu => CPU_BACKEND,
            #[cfg(feature = "vulkan")]
            OunpuBackend::Vulkan => VULKAN_BACKEND,
        };
        let backend_kind = runtime
            .backend_kinds()
            .into_iter()
            .find_map(|(name, kind)| (name == selected_backend).then_some(kind))
            .ok_or(BackendError::UnsupportedCapability(
                "OUNPU runtime did not register the selected backend",
            ))?;
        let device_class = device_class_for_kind(backend_kind)?;
        Ok(Self {
            config,
            runtime: Arc::new(runtime),
            bound_device,
            device_class,
            backend_kind,
            slots: Vec::new(),
            used_bytes: 0,
            total_allocated_bytes: 0,
            alloc_count: 0,
            free_count: 0,
            next_fence: 0,
            fences: [FenceId(0); FENCE_LOG_CAPACITY],
            fence_count: 0,
            poisoned: false,
            last_provenance: None,
        })
    }

    pub fn config(&self) -> &OunpuAndroidConfig {
        &self.config
    }

    /// Bytes currently held by live backend-owned handles.
    pub fn allocated_bytes(&self) -> u64 {
        self.used_bytes
    }

    /// Total bytes committed by successful allocations/preparations.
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

    /// Device kind reported by the selected OUNPU backend at construction.
    pub fn backend_device_kind(&self) -> DeviceKind {
        self.backend_kind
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
            return Err(BackendError::Device("OUNPU fence counter exhausted"));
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

    /// OUNPU backend name this adapter is configured to execute on.
    pub fn backend_name(&self) -> &'static str {
        match self.config.backend {
            OunpuBackend::Cpu => CPU_BACKEND,
            #[cfg(feature = "vulkan")]
            OunpuBackend::Vulkan => VULKAN_BACKEND,
        }
    }

    /// Provenance of the most recent `MatMulPrepared` execution (OUNPU backend
    /// name and kernel id from its `ExecutionReport`).
    pub fn last_provenance(&self) -> Option<Provenance> {
        self.last_provenance
    }

    /// Live OUNPU prepared-memory charge (`Runtime::prepared_bytes`).
    pub fn prepared_bytes(&self) -> usize {
        self.runtime.prepared_bytes()
    }

    fn capabilities_impl(&self) -> Capabilities {
        Capabilities {
            name: BACKEND_NAME,
            kind: match self.config.backend {
                OunpuBackend::Cpu => BackendKind::CpuSimd,
                #[cfg(feature = "vulkan")]
                OunpuBackend::Vulkan => BackendKind::Accelerator,
            },
            // Only prepared MatMul with Q8_0 weights and f32 activations
            // (OUNPU MatMulQ8_0F32: f32 activations, never SDOT).
            ops: OpKind::MatMul.bit(),
            weight_dtypes: DType::Q8_0.bit(),
            activation_dtypes: DType::F32.bit(),
            q8_0_f32_activation: true,
            max_tensor_bytes: self.config.max_tensor_bytes,
            total_memory_bytes: self.config.total_memory_bytes,
            max_batch_tokens: self.config.max_batch_tokens,
            max_dim: self.config.max_dim,
            supports_device_buffers: true,
            accepts_whole_graph: false,
            asynchronous: false,
            host_alignment: Alignment::BYTE,
            max_graph_ops: 1,
        }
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
        if request.weight_ty != DType::Q8_0 || request.activation != MatMulActivation::F32 {
            return Err(BackendError::UnsupportedDType(request.weight_ty));
        }
        let expected = q8_source_len(request.rows, request.cols)?;
        if request.source_len_bytes != expected {
            return Err(BackendError::InvalidArgument(
                "weight source length does not match Q8_0 shape",
            ));
        }
        let op = Operation::matmul_q8_0_f32(1, request.cols as usize, request.rows as usize);
        let bound_usize = self
            .bound_device
            .prepare_bound(&op)
            .map_err(|e| map_ounpu_error(&e, 0, 0, request.weight_ty))?;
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
        if request.weight_ty != DType::Q8_0 || request.activation != MatMulActivation::F32 {
            return Err(BackendError::UnsupportedDType(request.weight_ty));
        }
        if u64::from(request.rows) > u64::from(caps.max_dim) {
            return Err(BackendError::ExceedsLimit {
                requested: u64::from(request.rows),
                limit: u64::from(caps.max_dim),
            });
        }
        let region_rows = request.row_end - request.row_start;
        let expected = q8_source_len(region_rows, request.cols)?;
        if request.source_len_bytes != expected {
            return Err(BackendError::InvalidArgument(
                "region source length does not match Q8_0 shape",
            ));
        }
        let op = Operation::matmul_q8_0_f32(1, request.cols as usize, region_rows as usize);
        let bound_usize = self
            .bound_device
            .prepare_bound(&op)
            .map_err(|e| map_ounpu_error(&e, 0, 0, request.weight_ty))?;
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
        if slot.generation != handle.generation
            || slot.data.is_none()
            || slot.len_bytes != handle.len_bytes
        {
            return Err(BackendError::InvalidHandle);
        }
        Ok(slot)
    }

    fn install_slot(
        &mut self,
        data: SlotData,
        len_bytes: u64,
        alignment: Alignment,
    ) -> TensorHandle {
        let slot_index = match self.slots.iter().position(|slot| slot.data.is_none()) {
            Some(index) => {
                let generation = self.slots[index].generation.wrapping_add(1);
                self.slots[index].generation = if generation == 0 { 1 } else { generation };
                self.slots[index].len_bytes = len_bytes;
                self.slots[index].data = Some(data);
                index
            }
            None => {
                self.slots.push(Slot {
                    generation: 1,
                    len_bytes,
                    data: Some(data),
                });
                self.slots.len() - 1
            }
        };
        self.used_bytes = self.used_bytes.saturating_add(len_bytes);
        self.total_allocated_bytes = self.total_allocated_bytes.saturating_add(len_bytes);
        self.alloc_count += 1;
        TensorHandle {
            slot: slot_index as u32,
            generation: self.slots[slot_index].generation,
            len_bytes,
            alignment,
        }
    }

    fn validate_matmul_op(&self, op: &GraphOp, op_index: u32) -> Result<MatMulShape, BackendError> {
        let GraphOp::MatMulPrepared {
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
        } = *op
        else {
            return Err(BackendError::UnsupportedOp {
                op: op.kind(),
                op_index,
            });
        };
        let caps = self.capabilities();
        if !caps.supports_matmul_contract(weight_ty, activation) {
            return Err(BackendError::UnsupportedDType(weight_ty));
        }
        if weight_ty != DType::Q8_0 || activation != MatMulActivation::F32 {
            return Err(BackendError::UnsupportedDType(weight_ty));
        }
        if q8.is_some() {
            return Err(BackendError::InvalidArgument(
                "f32 activation matmul requires q8 to be None",
            ));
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
        let weight_slot = self.slot(weight)?;
        match &weight_slot.data {
            Some(SlotData::Prepared {
                rows: prepared_rows,
                cols: prepared_cols,
                region,
                ..
            }) if *prepared_rows == rows && *prepared_cols == cols => {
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
        if !matches!(x_slot.data, Some(SlotData::Raw(_))) {
            return Err(BackendError::InvalidArgument(
                "activation handle is not a raw buffer",
            ));
        }
        let out_slot = self.slot(out)?;
        if !matches!(out_slot.data, Some(SlotData::Raw(_))) {
            return Err(BackendError::InvalidArgument(
                "output handle is not a raw buffer",
            ));
        }
        if x.slot == out.slot || x.slot == weight.slot || out.slot == weight.slot {
            return Err(BackendError::InvalidArgument(
                "matmul_prepared operands must be distinct buffers",
            ));
        }
        let row_count = u64::from(row_end - row_start);
        let x_bytes = checked_tensor_bytes(u64::from(tokens), u64::from(cols), 4)?;
        let out_bytes = checked_tensor_bytes(u64::from(tokens), row_count, 4)?;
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
        Ok(MatMulShape {
            weight,
            rows,
            cols,
            row_start,
            row_end,
            tokens,
            x,
            out,
        })
    }

    fn execute_prepared(
        &self,
        shape: MatMulShape,
    ) -> Result<(Vec<u8>, Provenance), (BackendError, bool)> {
        let weight_slot = self.slot(shape.weight).map_err(|e| (e, false))?;
        let Some(SlotData::Prepared { op, .. }) = &weight_slot.data else {
            return Err((
                BackendError::InvalidArgument("weight handle is not prepared"),
                false,
            ));
        };
        let x_slot = self.slot(shape.x).map_err(|e| (e, false))?;
        let Some(SlotData::Raw(x_data)) = &x_slot.data else {
            return Err((
                BackendError::InvalidArgument("activation handle is not raw"),
                false,
            ));
        };
        let out_slot = self.slot(shape.out).map_err(|e| (e, false))?;
        let Some(SlotData::Raw(out_data)) = &out_slot.data else {
            return Err((
                BackendError::InvalidArgument("output handle is not raw"),
                false,
            ));
        };
        let tokens = shape.tokens as usize;
        let cols = shape.cols as usize;
        let rows = shape.rows as usize;
        let row_start = shape.row_start as usize;
        let row_end = shape.row_end as usize;
        let row_count = row_end - row_start;
        let x_row_bytes = cols * 4;
        let full_out_bytes = rows * 4;
        let out_row_bytes = row_count * 4;
        if x_data.len() < tokens * x_row_bytes || out_data.len() < tokens * out_row_bytes {
            return Err((
                BackendError::Device("OUNPU activation buffer too small"),
                false,
            ));
        }
        let mut full_out = zeroed_vec(full_out_bytes).map_err(|e| (e, false))?;
        let mut result = zeroed_vec(tokens * out_row_bytes).map_err(|e| (e, false))?;
        let expected_backend = self.backend_name();
        let mut provenance: Option<Provenance> = None;
        for token in 0..tokens {
            let input = &x_data[token * x_row_bytes..(token + 1) * x_row_bytes];
            let mut outputs = [full_out.as_mut_slice()];
            let report = op.inner.execute(&[input], &mut outputs).map_err(|e| {
                let poison = matches!(e.kind, ErrorKind::Backend);
                (
                    map_ounpu_error(&e, 0, x_row_bytes as u64, DType::Q8_0),
                    poison,
                )
            })?;
            if report.op != KERNEL_OP
                || report.backend != expected_backend
                || !report.prepared
                || report.fallback.is_some()
            {
                return Err((
                    BackendError::FallbackDisabled {
                        op: OpKind::MatMul,
                        op_index: 0,
                    },
                    false,
                ));
            }
            provenance = Some(Provenance {
                backend: report.backend,
                kernel_id: report.kernel,
                device_kind: report.device_kind,
                implementation: report.implementation.as_str(),
                prepared: report.prepared,
                fallback: report.fallback.is_some(),
            });
            let src = &full_out[row_start * 4..row_end * 4];
            result[token * out_row_bytes..(token + 1) * out_row_bytes].copy_from_slice(src);
        }
        Ok((
            result,
            provenance.ok_or((
                BackendError::InvalidArgument("matmul_prepared tokens is zero"),
                false,
            ))?,
        ))
    }

    fn submit_single(
        &mut self,
        op: &GraphOp,
        op_index: u32,
    ) -> Result<(FenceId, ExecutionReport), BackendError> {
        if self.poisoned {
            return Err(BackendError::Poisoned);
        }
        self.check_fence_admission()?;
        let shape = self.validate_matmul_op(op, op_index)?;
        let out_slot = shape.out;
        let (bytes, provenance) = match self.execute_prepared(shape) {
            Ok(value) => value,
            Err((err, poison)) => {
                if poison {
                    self.poisoned = true;
                }
                return Err(err);
            }
        };
        let slot = self
            .slots
            .get_mut(out_slot.slot as usize)
            .ok_or(BackendError::InvalidHandle)?;
        if slot.generation != out_slot.generation || slot.len_bytes != out_slot.len_bytes {
            return Err(BackendError::InvalidHandle);
        }
        let Some(SlotData::Raw(out_data)) = &mut slot.data else {
            return Err(BackendError::InvalidHandle);
        };
        if out_data.len() < bytes.len() {
            return Err(BackendError::InvalidArgument("output buffer too small"));
        }
        out_data[..bytes.len()].copy_from_slice(&bytes);
        self.last_provenance = Some(provenance);
        let next = self
            .next_fence
            .checked_add(1)
            .ok_or(BackendError::Device("OUNPU fence counter exhausted"))?;
        self.next_fence = next;
        let fence = FenceId(next);
        self.record_fence(fence);
        let mut report = ExecutionReport::new(1);
        report.record(OpDisposition::Backend);
        Ok((fence, report))
    }

    fn fence(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        if self.find_fence(fence).is_some() {
            Ok(FenceState::Complete)
        } else {
            Err(BackendError::InvalidFence(fence))
        }
    }
}

struct MatMulShape {
    weight: TensorHandle,
    rows: u32,
    cols: u32,
    row_start: u32,
    row_end: u32,
    tokens: u32,
    x: TensorHandle,
    out: TensorHandle,
}

fn q8_source_len(rows: u32, cols: u32) -> Result<u64, BackendError> {
    if !cols.is_multiple_of(32) {
        return Err(BackendError::InvalidArgument(
            "Q8_0 cols must be a multiple of 32",
        ));
    }
    let blocks = u64::from(cols / 32);
    u64::from(rows)
        .checked_mul(blocks)
        .and_then(|v| v.checked_mul(34))
        .ok_or(BackendError::ExceedsLimit {
            requested: u64::MAX,
            limit: u64::MAX,
        })
}

fn checked_tensor_bytes(tokens: u64, dim: u64, elem_bytes: u64) -> Result<u64, BackendError> {
    tokens
        .checked_mul(dim)
        .and_then(|v| v.checked_mul(elem_bytes))
        .ok_or(BackendError::ExceedsLimit {
            requested: u64::MAX,
            limit: u64::MAX,
        })
}

fn zeroed_vec(len: usize) -> Result<Vec<u8>, BackendError> {
    let mut data = Vec::new();
    data.try_reserve_exact(len)
        .map_err(|_| BackendError::OutOfMemory {
            requested: len as u64,
            available: 0,
        })?;
    data.resize(len, 0);
    Ok(data)
}

pub(crate) fn map_ounpu_error(
    err: &openunifiednpu::Error,
    op_index: u32,
    requested: u64,
    weight_ty: DType,
) -> BackendError {
    match err.kind {
        ErrorKind::InvalidArgument => {
            BackendError::InvalidArgument("OUNPU rejected an invalid argument or shape")
        }
        ErrorKind::Unsupported => {
            if matches!(weight_ty, DType::Q8_0 | DType::F32 | DType::F16) {
                BackendError::UnsupportedCapability(
                    "OUNPU selected backend does not support this operation or shape",
                )
            } else {
                BackendError::UnsupportedDType(weight_ty)
            }
        }
        ErrorKind::NoDevice => BackendError::Device("OUNPU backend is unavailable"),
        ErrorKind::PermissionDenied => BackendError::Device("OUNPU backend permission denied"),
        ErrorKind::Backend => BackendError::OpFailed {
            op: OpKind::MatMul,
            op_index,
        },
        ErrorKind::ResourceExhausted => BackendError::OutOfMemory {
            requested,
            available: 0,
        },
    }
}

/// OUNPU operation kind name of the ternary matmul.
#[cfg(feature = "ternary")]
pub const TERNARY_KERNEL_OP: &str = "matmul_tq1_0_q8_k_f32_v1";

#[cfg(feature = "ternary")]
impl OunpuAndroidAdapter {
    /// Shape checks and the exact OUNPU prepared bound, before any allocation.
    fn validate_ternary_weight(
        &self,
        request: &Tq1Q8KWeight,
    ) -> Result<(Operation, u64), BackendError> {
        // OUNPU implements the op on its CPU backend only.
        if self.config.backend != OunpuBackend::Cpu {
            return Err(BackendError::UnsupportedCapability(
                "OUNPU has the TQ1_0 op on its CPU backend only",
            ));
        }
        let caps = self.capabilities();
        request.validate_for(&caps)?;
        let op = Operation::MatMulTq1_0Q8KF32V1 {
            m: 1,
            k: request.cols as usize,
            n: request.rows as usize,
        };
        let bound = self
            .bound_device
            .prepare_bound(&op)
            .map_err(|e| map_ounpu_error(&e, 0, 0, DType::TQ1_0))?;
        let bound = bound as u64;
        if bound > caps.max_tensor_bytes {
            return Err(BackendError::ExceedsLimit {
                requested: bound,
                limit: caps.max_tensor_bytes,
            });
        }
        Ok((op, bound))
    }

    fn prepare_ternary(
        &mut self,
        request: &Tq1Q8KWeight,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        if self.poisoned {
            return Err(BackendError::Poisoned);
        }
        let (op, bound) = self.validate_ternary_weight(request)?;
        if data.len() as u64 != request.source_len_bytes {
            return Err(BackendError::InvalidArgument(
                "weight data length does not match request",
            ));
        }
        self.check_budget(bound)?;
        let before = self.runtime.prepared_bytes();
        let prepared = self.runtime.prepare(&op, data).map_err(|e| {
            if matches!(e.kind, ErrorKind::Backend) {
                self.poisoned = true;
            }
            map_ounpu_error(&e, 0, bound, DType::TQ1_0)
        })?;
        let committed = self.runtime.prepared_bytes().saturating_sub(before) as u64;
        if committed > bound {
            return Err(BackendError::Device(
                "OUNPU prepared bytes exceed Device::prepare_bound",
            ));
        }
        let owned = OwnedPrepared::new(Arc::clone(&self.runtime), prepared);
        Ok(self.install_slot(
            SlotData::Ternary {
                rows: request.rows,
                cols: request.cols,
                op: Box::new(owned),
            },
            bound,
            Alignment::BYTE,
        ))
    }

    /// Runs one `Q8_K` row at a time through the op prepared for `m = 1`. The
    /// activations are passed through unchanged: no rotation, no requantizing.
    fn execute_ternary(
        &mut self,
        matmul: &Tq1Q8KMatmul<'_>,
    ) -> Result<(Vec<u8>, Provenance), BackendError> {
        let Some(SlotData::Ternary { rows, cols, op }) = &self.slot(matmul.weight)?.data else {
            return Err(BackendError::InvalidArgument(
                "weight handle is not a prepared TQ1_0 weight",
            ));
        };
        if (*rows, *cols) != (matmul.rows, matmul.cols) {
            return Err(BackendError::InvalidArgument(
                "prepared TQ1_0 weight has a different shape",
            ));
        }
        if !matches!(self.slot(matmul.out)?.data, Some(SlotData::Raw(_))) {
            return Err(BackendError::InvalidArgument(
                "output handle is not a raw buffer",
            ));
        }
        let tokens = matmul.tokens as usize;
        let in_row = matmul.activations.len() / tokens;
        let out_row = matmul.rows as usize * 4;
        let mut result = zeroed_vec(tokens * out_row)?;
        let expected_backend = self.backend_name();
        let mut provenance = None;
        let mut failed = None;
        for (input, out) in matmul
            .activations
            .chunks_exact(in_row)
            .zip(result.chunks_exact_mut(out_row))
        {
            let report = match op.inner.execute(&[input], &mut [out]) {
                Ok(report) => report,
                Err(e) => {
                    failed = Some(e);
                    break;
                }
            };
            if report.op != TERNARY_KERNEL_OP
                || report.backend != expected_backend
                || !report.prepared
                || report.fallback.is_some()
            {
                return Err(BackendError::FallbackDisabled {
                    op: OpKind::MatMul,
                    op_index: 0,
                });
            }
            provenance = Some(Provenance {
                backend: report.backend,
                kernel_id: report.kernel,
                device_kind: report.device_kind,
                implementation: report.implementation.as_str(),
                prepared: report.prepared,
                fallback: false,
            });
        }
        if let Some(e) = failed {
            if matches!(e.kind, ErrorKind::Backend) {
                self.poisoned = true;
            }
            return Err(map_ounpu_error(&e, 0, in_row as u64, DType::TQ1_0));
        }
        let provenance =
            provenance.ok_or(BackendError::InvalidArgument("TQ1_0 matmul tokens is zero"))?;
        Ok((result, provenance))
    }

    fn submit_ternary(&mut self, matmul: &Tq1Q8KMatmul<'_>) -> Result<Submission, BackendError> {
        if self.poisoned {
            return Err(BackendError::Poisoned);
        }
        self.check_fence_admission()?;
        matmul.validate()?;
        let next = self
            .next_fence
            .checked_add(1)
            .ok_or(BackendError::Device("OUNPU fence counter exhausted"))?;
        let (bytes, provenance) = self.execute_ternary(matmul)?;
        self.write(matmul.out, 0, &bytes)?;
        self.last_provenance = Some(provenance);
        self.next_fence = next;
        let fence = FenceId(next);
        self.record_fence(fence);
        let mut report = ExecutionReport::new(1);
        report.record(OpDisposition::Backend);
        Ok(Submission { fence, report })
    }
}

impl AcceleratorBackend for OunpuAndroidAdapter {
    fn capabilities(&self) -> Capabilities {
        self.capabilities_impl()
    }

    #[cfg(feature = "ternary")]
    fn tq1_q8_k(&self) -> bool {
        self.config.backend == OunpuBackend::Cpu
    }

    #[cfg(feature = "ternary")]
    fn tq1_q8_k_weight_bytes(&self, request: &Tq1Q8KWeight) -> Result<u64, BackendError> {
        self.validate_ternary_weight(request)
            .map(|(_, bound)| bound)
    }

    #[cfg(feature = "ternary")]
    fn prepare_tq1_q8_k_weight(
        &mut self,
        request: &Tq1Q8KWeight,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        self.prepare_ternary(request, data)
    }

    #[cfg(feature = "ternary")]
    fn submit_tq1_q8_k(&mut self, op: &Tq1Q8KMatmul<'_>) -> Result<Submission, BackendError> {
        self.submit_ternary(op)
    }

    fn device_class(&self) -> DeviceClass {
        self.device_class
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
        let data = zeroed_vec(len)?;
        Ok(self.install_slot(SlotData::Raw(data), request.len_bytes, request.alignment))
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        let slot = self
            .slots
            .get(handle.slot as usize)
            .ok_or(BackendError::InvalidHandle)?;
        if slot.generation != handle.generation
            || slot.data.is_none()
            || slot.len_bytes != handle.len_bytes
        {
            return Err(BackendError::InvalidHandle);
        }
        let slot = self
            .slots
            .get_mut(handle.slot as usize)
            .ok_or(BackendError::InvalidHandle)?;
        slot.data = None;
        let generation = slot.generation.wrapping_add(1);
        slot.generation = if generation == 0 { 1 } else { generation };
        self.used_bytes = self.used_bytes.saturating_sub(handle.len_bytes);
        self.free_count += 1;
        Ok(())
    }

    fn write(&mut self, handle: TensorHandle, offset: u64, src: &[u8]) -> Result<(), BackendError> {
        let capacity = handle.len_bytes;
        let end = offset
            .checked_add(src.len() as u64)
            .ok_or(BackendError::OutOfBounds {
                offset,
                len: src.len() as u64,
                capacity,
            })?;
        if end > capacity {
            return Err(BackendError::OutOfBounds {
                offset,
                len: src.len() as u64,
                capacity,
            });
        }
        let slot = self
            .slots
            .get_mut(handle.slot as usize)
            .ok_or(BackendError::InvalidHandle)?;
        if slot.generation != handle.generation || slot.len_bytes != handle.len_bytes {
            return Err(BackendError::InvalidHandle);
        }
        let Some(SlotData::Raw(data)) = &mut slot.data else {
            return Err(BackendError::InvalidArgument("handle is not a raw buffer"));
        };
        data[offset as usize..end as usize].copy_from_slice(src);
        Ok(())
    }

    fn read(&self, handle: TensorHandle, offset: u64, dst: &mut [u8]) -> Result<(), BackendError> {
        let capacity = handle.len_bytes;
        let end = offset
            .checked_add(dst.len() as u64)
            .ok_or(BackendError::OutOfBounds {
                offset,
                len: dst.len() as u64,
                capacity,
            })?;
        if end > capacity {
            return Err(BackendError::OutOfBounds {
                offset,
                len: dst.len() as u64,
                capacity,
            });
        }
        let slot = self.slot(handle)?;
        let Some(SlotData::Raw(data)) = &slot.data else {
            return Err(BackendError::InvalidArgument("handle is not a raw buffer"));
        };
        dst.copy_from_slice(&data[offset as usize..end as usize]);
        Ok(())
    }

    fn submit_graph(
        &mut self,
        graph: &OpGraph<'_>,
        _io: &mut dyn GraphIo,
        _policy: backend_api::FallbackPolicy,
    ) -> Result<Submission, BackendError> {
        if graph.is_empty() {
            return Err(BackendError::UnsupportedCapability(
                "OUNPU adapter requires one MatMulPrepared op per submission",
            ));
        }
        if graph.len() > 1 {
            return Err(BackendError::UnsupportedCapability(
                "OUNPU adapter executes one MatMulPrepared op per submission",
            ));
        }
        let (fence, report) = self.submit_single(&graph.ops[0], 0)?;
        Ok(Submission { fence, report })
    }

    fn submit_op(
        &mut self,
        op: &GraphOp,
        _io: &mut dyn GraphIo,
        _policy: backend_api::FallbackPolicy,
    ) -> Result<Submission, BackendError> {
        let (fence, report) = self.submit_single(op, 0)?;
        Ok(Submission { fence, report })
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        self.fence(fence)
    }

    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError> {
        match self.fence(fence)? {
            FenceState::Complete => Ok(()),
            FenceState::Failed(err) => Err(err),
            FenceState::Pending => Err(BackendError::Timeout {
                fence,
                waited_ticks: timeout.max_ticks,
            }),
        }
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
        if self.poisoned {
            return Err(BackendError::Poisoned);
        }
        let (op, bound) = self.validate_region_request(request)?;
        if data.len() as u64 != request.source_len_bytes {
            return Err(BackendError::InvalidArgument(
                "region weight data length does not match request",
            ));
        }
        self.check_budget(bound)?;
        let before = self.runtime.prepared_bytes();
        let prepared = self.runtime.prepare(&op, data).map_err(|e| {
            let mapped = match e.kind {
                ErrorKind::Unsupported => BackendError::UnsupportedDType(request.weight_ty),
                _ => map_ounpu_error(&e, 0, bound, request.weight_ty),
            };
            if matches!(e.kind, ErrorKind::Backend) {
                self.poisoned = true;
            }
            mapped
        })?;
        let after = self.runtime.prepared_bytes();
        let committed = after.saturating_sub(before) as u64;
        if committed > bound {
            return Err(BackendError::Device(
                "OUNPU prepared region bytes exceed Device::prepare_bound",
            ));
        }
        let region_rows = request.row_end - request.row_start;
        let owned = OwnedPrepared::new(Arc::clone(&self.runtime), prepared);
        Ok(self.install_slot(
            SlotData::Prepared {
                rows: region_rows,
                cols: request.cols,
                region: Some(PreparedRegionIdentity {
                    weight_ty: request.weight_ty,
                    activation: request.activation,
                    full_rows: request.rows,
                    row_start: request.row_start,
                    row_end: request.row_end,
                }),
                op: Box::new(owned),
            },
            bound,
            Alignment::BYTE,
        ))
    }

    fn prepare_weight(
        &mut self,
        request: &WeightRequest,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        if self.poisoned {
            return Err(BackendError::Poisoned);
        }
        let (op, bound) = self.validate_weight_request(request)?;
        if data.len() as u64 != request.source_len_bytes {
            return Err(BackendError::InvalidArgument(
                "weight data length does not match request",
            ));
        }
        self.check_budget(bound)?;
        let before = self.runtime.prepared_bytes();
        let prepared = self.runtime.prepare(&op, data).map_err(|e| {
            let mapped = match e.kind {
                ErrorKind::Unsupported => BackendError::UnsupportedDType(request.weight_ty),
                _ => map_ounpu_error(&e, 0, bound, request.weight_ty),
            };
            if matches!(e.kind, ErrorKind::Backend) {
                self.poisoned = true;
            }
            mapped
        })?;
        let after = self.runtime.prepared_bytes();
        let committed = after.saturating_sub(before) as u64;
        if committed > bound {
            return Err(BackendError::Device(
                "OUNPU prepared bytes exceed Device::prepare_bound",
            ));
        }
        let owned = OwnedPrepared::new(Arc::clone(&self.runtime), prepared);
        Ok(self.install_slot(
            SlotData::Prepared {
                rows: request.rows,
                cols: request.cols,
                region: None,
                op: Box::new(owned),
            },
            bound,
            Alignment::BYTE,
        ))
    }
}
