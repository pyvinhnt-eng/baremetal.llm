//! Host tests for the OUNPU Android adapter (CPU OUNPU backend only; no
//! device or Vulkan execution is performed).

extern crate std;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use backend_api::{
    AcceleratorBackend, Alignment, BackendError, BufferRequest, Capabilities, DType, DeviceClass,
    FallbackPolicy, FenceId, FenceState, GraphIo, GraphOp, MatMulActivation, OpGraph, OpKind,
    PreparedRegionRequest, Submission, TensorHandle, Timeout, WeightRequest,
};
use backend_scalar::Scalar;
use compute::f16::f16_to_f32;
use compute::Backend as _;
use inference_core::conversation::{Conversation, Recovery};
use inference_core::memory::BackendMemory;
use inference_core::{
    AcceleratorConfig, AcceleratorDetachOutcome, AcceleratorFailure, AcceleratorFailureReason,
    InferenceError, KvType, Model, NoHook, PlacementMode, Sampler, SamplerConfig, Session,
    SessionOptions,
};
use model_format::{Gguf, Limits};
use openunifiednpu::{Device, DeviceKind, Error, ErrorKind, Operation};
use paged_weights::{CacheConfig, HeaderLimits, PagedWeights, ShardStore};
use platform_api::InlinePool;
use storage_api::StorageError;
use telemetry::memory::{MemCategory, MemoryLedger};
use tokenizer::Tokenizer;

use crate::adapter::{
    map_ounpu_error, OunpuAndroidAdapter, OunpuAndroidConfig, OunpuBackend, Provenance,
    FENCE_LOG_CAPACITY,
};

/// Model under test. `BMLLM_MODEL_DIR` overrides the checkout's `models/`
/// directory so the same test binary can run on a phone.
fn model_path() -> PathBuf {
    std::env::var_os("BMLLM_MODEL_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models"))
        .join("smollm2-135m-q8_0.gguf")
}

/// Configuration selected by `BMLLM_OUNPU_BACKEND` (`cpu`, the default, or
/// `vulkan` with the `vulkan` feature). Any other value panics, so a typo
/// cannot silently test the CPU.
fn test_config() -> OunpuAndroidConfig {
    let mut config = OunpuAndroidConfig::default();
    match std::env::var("BMLLM_OUNPU_BACKEND").as_deref() {
        Err(_) | Ok("cpu") => config.backend = OunpuBackend::Cpu,
        #[cfg(feature = "vulkan")]
        Ok("vulkan") => config.backend = OunpuBackend::Vulkan,
        Ok(other) => panic!("BMLLM_OUNPU_BACKEND={other} is not available in this build"),
    }
    config
}

/// `Device::prepare_bound` asked directly of the backend under test.
fn expected_prepare_bound(op: &Operation) -> u64 {
    match test_config().backend {
        OunpuBackend::Cpu => ounpu_backend_cpu::CpuDevice::with_threads(1).prepare_bound(op),
        #[cfg(feature = "vulkan")]
        OunpuBackend::Vulkan => {
            use openunifiednpu::Backend as _;
            ounpu_backend_vulkan::VulkanBackend::default()
                .open()
                .expect("Vulkan device")
                .prepare_bound(op)
        }
    }
    .expect("prepare_bound") as u64
}

fn test_adapter() -> OunpuAndroidAdapter {
    OunpuAndroidAdapter::with_config(test_config()).expect("OUNPU adapter")
}

fn require_model(path: &Path) -> bool {
    if path.exists() {
        return true;
    }
    if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
        panic!(
            "missing model {} and BMLLM_REQUIRE_MODELS=1",
            path.display()
        );
    }
    std::println!(
        "skip: model {} not found (set BMLLM_REQUIRE_MODELS=1 to require it)",
        path.display()
    );
    false
}

struct LedgerBridge {
    ledger: Rc<RefCell<MemoryLedger>>,
}

impl BackendMemory for LedgerBridge {
    fn admit_and_charge(&mut self, bytes: u64) -> bool {
        let mut ledger = self.ledger.borrow_mut();
        if ledger.admit(bytes) {
            ledger.add(MemCategory::BackendBuffers, bytes);
            true
        } else {
            false
        }
    }

    fn release(&mut self, bytes: u64) {
        self.ledger
            .borrow_mut()
            .sub(MemCategory::BackendBuffers, bytes);
    }
}

#[derive(Clone, Debug)]
struct CapturedOp {
    weight_slot: u32,
    rows: u32,
    cols: u32,
    tokens: u32,
    x_bytes: Vec<u8>,
    out_bytes: Vec<u8>,
}

#[derive(Debug, Default)]
struct Control {
    fail_next_submit: bool,
    submissions: u64,
    prepared_weights: u64,
    prepared_bytes: u64,
    prepared_regions: u64,
    allocations: u64,
    frees: u64,
    live_bytes: u64,
    total_allocated_bytes: u64,
    last_provenance: Option<Provenance>,
    capture_weight_limit: usize,
    capture_submit_limit: usize,
    weights_data: Vec<(u32, Vec<u8>)>,
    captures: Vec<CapturedOp>,
}

struct TestBackend {
    inner: OunpuAndroidAdapter,
    control: Arc<Mutex<Control>>,
}

impl TestBackend {
    fn new(inner: OunpuAndroidAdapter, control: Arc<Mutex<Control>>) -> Self {
        Self { inner, control }
    }

    fn record_alloc(&self, len: u64) {
        let mut ctl = self.control.lock().unwrap();
        ctl.allocations += 1;
        ctl.live_bytes = ctl.live_bytes.saturating_add(len);
        ctl.total_allocated_bytes = ctl.total_allocated_bytes.saturating_add(len);
    }

    fn record_free(&self, len: u64) {
        let mut ctl = self.control.lock().unwrap();
        ctl.frees += 1;
        ctl.live_bytes = ctl.live_bytes.saturating_sub(len);
    }
}

impl AcceleratorBackend for TestBackend {
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }

    fn device_class(&self) -> DeviceClass {
        self.inner.device_class()
    }

    fn allocate(&mut self, request: BufferRequest) -> Result<TensorHandle, BackendError> {
        let result = self.inner.allocate(request);
        if let Ok(handle) = result {
            self.record_alloc(handle.len_bytes);
        }
        result
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        let result = self.inner.free(handle);
        if result.is_ok() {
            self.record_free(handle.len_bytes);
        }
        result
    }

    fn write(&mut self, handle: TensorHandle, offset: u64, src: &[u8]) -> Result<(), BackendError> {
        self.inner.write(handle, offset, src)
    }

    fn read(&self, handle: TensorHandle, offset: u64, dst: &mut [u8]) -> Result<(), BackendError> {
        self.inner.read(handle, offset, dst)
    }

    fn submit_graph(
        &mut self,
        graph: &OpGraph<'_>,
        io: &mut dyn GraphIo,
        policy: FallbackPolicy,
    ) -> Result<Submission, BackendError> {
        if self.control.lock().unwrap().fail_next_submit {
            self.control.lock().unwrap().fail_next_submit = false;
            return Err(BackendError::Device("injected test failure"));
        }
        let result = self.inner.submit_graph(graph, io, policy);
        if result.is_ok() {
            let mut ctl = self.control.lock().unwrap();
            ctl.submissions += 1;
            ctl.last_provenance = self.inner.last_provenance();
        }
        result
    }

    fn submit_op(
        &mut self,
        op: &GraphOp,
        io: &mut dyn GraphIo,
        policy: FallbackPolicy,
    ) -> Result<Submission, BackendError> {
        if self.control.lock().unwrap().fail_next_submit {
            self.control.lock().unwrap().fail_next_submit = false;
            return Err(BackendError::Device("injected test failure"));
        }
        let capture = {
            let ctl = self.control.lock().unwrap();
            if ctl.captures.len() < ctl.capture_submit_limit {
                if let GraphOp::MatMulPrepared {
                    weight,
                    rows,
                    cols,
                    tokens,
                    x,
                    out,
                    ..
                } = *op
                {
                    let x_len = tokens as usize * cols as usize * 4;
                    let mut x_bytes = vec![0u8; x_len];
                    self.inner.read(x, 0, &mut x_bytes).expect("capture x");
                    Some((weight.slot, rows, cols, tokens, x_bytes, out))
                } else {
                    None
                }
            } else {
                None
            }
        };
        let result = self.inner.submit_op(op, io, policy);
        if result.is_ok() {
            if let Some((weight_slot, rows, cols, tokens, x_bytes, out)) = capture {
                let out_len = tokens as usize * rows as usize * 4;
                let mut out_bytes = vec![0u8; out_len];
                self.inner
                    .read(out, 0, &mut out_bytes)
                    .expect("capture out");
                let mut ctl = self.control.lock().unwrap();
                ctl.captures.push(CapturedOp {
                    weight_slot,
                    rows,
                    cols,
                    tokens,
                    x_bytes,
                    out_bytes,
                });
            }
            let mut ctl = self.control.lock().unwrap();
            ctl.submissions += 1;
            ctl.last_provenance = self.inner.last_provenance();
        }
        result
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        self.inner.poll(fence)
    }

    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError> {
        self.inner.wait(fence, timeout)
    }

    fn release_fence(&mut self, fence: FenceId) -> Result<(), BackendError> {
        self.inner.release_fence(fence)
    }

    fn prepared_weight_bytes(&self, request: &WeightRequest) -> Result<u64, BackendError> {
        self.inner.prepared_weight_bytes(request)
    }

    fn prepare_weight(
        &mut self,
        request: &WeightRequest,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        let result = self.inner.prepare_weight(request, data);
        if let Ok(handle) = result {
            self.record_alloc(handle.len_bytes);
            let mut ctl = self.control.lock().unwrap();
            if ctl.weights_data.len() < ctl.capture_weight_limit {
                ctl.weights_data.push((handle.slot, data.to_vec()));
            }
            ctl.prepared_weights += 1;
            ctl.prepared_bytes = ctl.prepared_bytes.saturating_add(handle.len_bytes);
        }
        result
    }

    fn prepared_region_bytes(&self, request: &PreparedRegionRequest) -> Result<u64, BackendError> {
        self.inner.prepared_region_bytes(request)
    }

    fn prepare_weight_region(
        &mut self,
        request: &PreparedRegionRequest,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        let result = self.inner.prepare_weight_region(request, data);
        if let Ok(handle) = result {
            self.record_alloc(handle.len_bytes);
            let mut ctl = self.control.lock().unwrap();
            ctl.prepared_regions += 1;
            ctl.prepared_bytes = ctl.prepared_bytes.saturating_add(handle.len_bytes);
        }
        result
    }
}

struct EmptyGraphIo;

impl GraphIo for EmptyGraphIo {
    fn matvec(
        &mut self,
        _w: backend_api::TensorId,
        _x: backend_api::TensorId,
        _q8: Option<backend_api::TensorId>,
        _out: backend_api::TensorId,
        _f: &mut backend_api::MatMulFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedCapability("no host io"))
    }

    fn matmul(
        &mut self,
        _w: backend_api::TensorId,
        _x: backend_api::TensorId,
        _q8: Option<backend_api::TensorId>,
        _out: backend_api::TensorId,
        _f: &mut backend_api::MatMulFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedCapability("no host io"))
    }

    fn quantize_row_q8_0(
        &mut self,
        _x: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::QuantizeFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedCapability("no host io"))
    }

    fn quantize_row_q8_k(
        &mut self,
        _x: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::QuantizeFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedCapability("no host io"))
    }

    fn rmsnorm(
        &mut self,
        _x: backend_api::TensorId,
        _w: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::F32PairFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedCapability("no host io"))
    }

    fn softmax(
        &mut self,
        _x: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::F32UnaryFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedCapability("no host io"))
    }

    fn dot(
        &mut self,
        _a: backend_api::TensorId,
        _b: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::F32PairFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedCapability("no host io"))
    }

    fn axpy(
        &mut self,
        _alpha: f32,
        _x: backend_api::TensorId,
        _y: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::AxpyFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedCapability("no host io"))
    }

    fn silu_mul(
        &mut self,
        _gate: backend_api::TensorId,
        _up: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::F32PairFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedCapability("no host io"))
    }

    #[allow(clippy::too_many_arguments)]
    fn delta_net_step(
        &mut self,
        _state: backend_api::TensorId,
        _q: backend_api::TensorId,
        _k: backend_api::TensorId,
        _v: backend_api::TensorId,
        _beta: f32,
        _gate: f32,
        _delta: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::DeltaNetFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedCapability("no host io"))
    }

    #[allow(clippy::too_many_arguments)]
    fn attention_head(
        &mut self,
        _q: backend_api::TensorId,
        _k: backend_api::TensorId,
        _v: backend_api::TensorId,
        _scores: backend_api::TensorId,
        _out: backend_api::TensorId,
        _kv_len: usize,
        _head_dim: usize,
        _scale: f32,
        _f: &mut backend_api::AttentionFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedCapability("no host io"))
    }
}

fn gen_f32(seed: u64, n: usize) -> Vec<f32> {
    let mut x = seed;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let u = ((x >> 33) as u32) as f32 / (u32::MAX as f32 * 0.5) - 1.0;
        out.push(u * 0.25);
    }
    out
}

fn q8_tensor(rows: u32, cols: u32, seed: u64) -> Vec<u8> {
    let blocks = cols / 32;
    let mut out = vec![0u8; (rows * blocks * 34) as usize];
    for row in 0..rows as usize {
        for block in 0..blocks as usize {
            let base = (row * blocks as usize + block) * 34;
            let scale = if (row + block) % 2 == 0 {
                0x3800u16
            } else {
                0x3400
            };
            out[base..base + 2].copy_from_slice(&scale.to_le_bytes());
            for i in 0..32 {
                out[base + 2 + i] = (((row + block + i) * 7 + seed as usize) % 21) as u8;
            }
        }
    }
    out
}

fn argmax(v: &[f32]) -> u32 {
    let mut best = 0usize;
    for (i, &x) in v.iter().enumerate() {
        if x > v[best] {
            best = i;
        }
    }
    best as u32
}

fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(&x, &y)| (x - y).abs())
        .fold(0.0f32, f32::max)
}

fn q8_accel_config(fallback: FallbackPolicy) -> AcceleratorConfig {
    AcceleratorConfig {
        allow_f32_matmul: false,
        allow_q8_0_f32_matmul: true,
        allow_numeric_change: true,
        allow_tq1_q8_k: false,
        fallback,
        max_wait_ticks: 60_000,
        device_buffer_alignment: Alignment::F32,
        in_flight_capacity: 1,
    }
}

#[test]
fn prepared_bound_matches_ounpu_device_prepare_bound_and_output_passes_check_matmul_q8_0() {
    let rows = 6u32;
    let cols = 64u32;
    let tokens = 2u32;
    let weights = q8_tensor(rows, cols, 3);
    let request = WeightRequest {
        weight_ty: DType::Q8_0,
        activation: MatMulActivation::F32,
        rows,
        cols,
        source_len_bytes: weights.len() as u64,
    };
    let mut adapter = test_adapter();
    let (expected_kind, expected_class) = match test_config().backend {
        OunpuBackend::Cpu => (DeviceKind::Cpu, DeviceClass::Cpu),
        #[cfg(feature = "vulkan")]
        OunpuBackend::Vulkan => (DeviceKind::Gpu, DeviceClass::Gpu),
    };
    assert_eq!(adapter.backend_device_kind(), expected_kind);
    assert_eq!(adapter.device_class(), expected_class);
    let caps = adapter.capabilities();
    assert!(caps.q8_0_f32_activation);
    assert_eq!(caps.ops, OpKind::MatMul.bit());
    assert_eq!(caps.weight_dtypes, DType::Q8_0.bit());
    assert_eq!(caps.activation_dtypes, DType::F32.bit());

    let bound = adapter.prepared_weight_bytes(&request).unwrap();
    let op = Operation::matmul_q8_0_f32(1, cols as usize, rows as usize);
    let expected = expected_prepare_bound(&op);
    assert_eq!(bound, expected, "bound must come from OUNPU prepare_bound");
    assert!(bound > weights.len() as u64);

    let weight = adapter.prepare_weight(&request, &weights).unwrap();
    assert_eq!(weight.len_bytes, bound);
    assert_eq!(adapter.allocated_bytes(), bound);
    // `Device::prepare_bound` is an upper bound that includes temporary
    // buffers. It is exact on the CPU; Vulkan keeps less after preparing.
    let prepared = adapter.prepared_bytes() as u64;
    if test_config().backend == OunpuBackend::Cpu {
        assert_eq!(prepared, bound);
    } else {
        assert!(prepared > 0 && prepared <= bound, "{prepared} > {bound}");
    }

    let x_vals = gen_f32(11, (tokens * cols) as usize);
    let x_bytes: Vec<u8> = x_vals.iter().flat_map(|v| v.to_le_bytes()).collect();
    let out_len = (tokens * rows * 4) as u64;
    let x = adapter
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: x_bytes.len() as u64,
            alignment: Alignment::F32,
        })
        .unwrap();
    let out = adapter
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: out_len,
            alignment: Alignment::F32,
        })
        .unwrap();
    adapter.write(x, 0, &x_bytes).unwrap();
    let graph_op = GraphOp::MatMulPrepared {
        weight,
        weight_ty: DType::Q8_0,
        activation: MatMulActivation::F32,
        rows,
        cols,
        row_start: 0,
        row_end: rows,
        tokens,
        x,
        q8: None,
        out,
    };
    let mut io = EmptyGraphIo;
    let submission = adapter
        .submit_op(&graph_op, &mut io, FallbackPolicy::DISABLED)
        .unwrap();
    assert_eq!(submission.report.backend_ops, 1);
    assert_eq!(submission.report.fallback_ops, 0);
    assert!(!submission.report.numerical_change);
    assert_eq!(
        adapter.poll(submission.fence).unwrap(),
        FenceState::Complete
    );
    adapter.wait(submission.fence, Timeout::ZERO).unwrap();
    let provenance = adapter.last_provenance().expect("provenance");
    assert_eq!(provenance.backend, test_adapter().backend_name());
    assert!(provenance.kernel_id.is_some());
    assert!(provenance.prepared);
    assert!(!provenance.fallback);
    assert_eq!(adapter.submission_count(), 1);

    let mut out_bytes = vec![0u8; out_len as usize];
    adapter.read(out, 0, &mut out_bytes).unwrap();

    // The bound is OUNPU's check_matmul_q8_0 tolerance: max_tol_ratio <= 1
    // means every element is within gamma_{k+1} * sum|a*w| + MIN_POSITIVE.
    let check = ounpu_core::float::check_matmul_q8_0(
        &Operation::matmul_q8_0_f32(tokens as usize, cols as usize, rows as usize),
        &x_bytes,
        &weights,
        &out_bytes,
    )
    .expect("adapter output must pass OUNPU check_matmul_q8_0");
    assert_eq!(check.checked, (tokens * rows) as usize);
    assert_eq!(check.unspecified, 0);
    assert!(check.max_tol_ratio <= 1.0, "ratio {}", check.max_tol_ratio);
    std::println!(
        "adapter q8 shape {tokens}x{cols}x{rows}: bound={bound} max_abs_err={:.9e} max_tol_ratio={:.9e} kernel={:?}",
        check.max_abs_err,
        check.max_tol_ratio,
        provenance.kernel_id
    );

    adapter.free(weight).unwrap();
    adapter.free(x).unwrap();
    adapter.free(out).unwrap();
    assert_eq!(adapter.allocated_bytes(), 0);
    assert_eq!(adapter.prepared_bytes(), 0);
    assert_eq!(adapter.alloc_count(), 3);
    assert_eq!(adapter.free_count(), 3);
}

fn fence_test_adapter() -> (
    OunpuAndroidAdapter,
    TensorHandle,
    TensorHandle,
    TensorHandle,
    GraphOp,
    usize,
) {
    let mut adapter = test_adapter();
    let rows = 4u32;
    let cols = 32u32;
    let tokens = 1u32;
    let weights = q8_tensor(rows, cols, 7);
    let request = WeightRequest {
        weight_ty: DType::Q8_0,
        activation: MatMulActivation::F32,
        rows,
        cols,
        source_len_bytes: weights.len() as u64,
    };
    let weight = adapter.prepare_weight(&request, &weights).unwrap();
    let x_bytes: Vec<u8> = gen_f32(31, (tokens * cols) as usize)
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let x = adapter
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: x_bytes.len() as u64,
            alignment: Alignment::F32,
        })
        .unwrap();
    let out_len = u64::from(tokens * rows) as usize * 4;
    let out = adapter
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: out_len as u64,
            alignment: Alignment::F32,
        })
        .unwrap();
    adapter.write(x, 0, &x_bytes).unwrap();
    let op = GraphOp::MatMulPrepared {
        weight,
        weight_ty: DType::Q8_0,
        activation: MatMulActivation::F32,
        rows,
        cols,
        row_start: 0,
        row_end: rows,
        tokens,
        x,
        q8: None,
        out,
    };
    (adapter, weight, x, out, op, out_len)
}

#[test]
fn fence_log_refuses_when_full_release_fence_retires_ids_and_quarantine_rejects() {
    let (mut adapter, weight, x, out, op, out_len) = fence_test_adapter();
    let (expected_kind, expected_class) = match test_config().backend {
        OunpuBackend::Cpu => (DeviceKind::Cpu, DeviceClass::Cpu),
        #[cfg(feature = "vulkan")]
        OunpuBackend::Vulkan => (DeviceKind::Gpu, DeviceClass::Gpu),
    };
    assert_eq!(adapter.backend_device_kind(), expected_kind);
    assert_eq!(adapter.device_class(), expected_class);
    assert_eq!(
        adapter.quarantine(),
        Err(BackendError::UnsupportedCapability(
            "adapter quarantine not supported"
        ))
    );

    let mut io = EmptyGraphIo;
    let mut fences = Vec::with_capacity(FENCE_LOG_CAPACITY);
    for _ in 0..FENCE_LOG_CAPACITY {
        let submission = adapter
            .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
            .unwrap();
        fences.push(submission.fence);
    }
    assert_eq!(adapter.retained_fence_count(), FENCE_LOG_CAPACITY);
    assert!(fences.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert_eq!(adapter.submission_count(), FENCE_LOG_CAPACITY as u32);

    let oldest = fences[0];
    let middle = fences[FENCE_LOG_CAPACITY / 2];
    let other = fences[FENCE_LOG_CAPACITY - 2];
    let last = *fences.last().unwrap();
    let never = FenceId(last.0 + 1);
    assert_eq!(adapter.poll(oldest), Ok(FenceState::Complete));
    assert_eq!(adapter.poll(never), Err(BackendError::InvalidFence(never)));
    assert_eq!(
        adapter.wait(never, Timeout::ZERO),
        Err(BackendError::InvalidFence(never))
    );
    assert_eq!(
        adapter.poll(FenceId(0)),
        Err(BackendError::InvalidFence(FenceId(0)))
    );
    assert_eq!(
        adapter.wait(FenceId(0), Timeout::ZERO),
        Err(BackendError::InvalidFence(FenceId(0)))
    );

    let sentinel = vec![0xA5u8; out_len];
    adapter.write(out, 0, &sentinel).unwrap();
    assert_eq!(
        adapter
            .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
            .unwrap_err(),
        BackendError::AdmissionRefused
    );
    assert_eq!(adapter.retained_fence_count(), FENCE_LOG_CAPACITY);
    assert_eq!(adapter.submission_count(), FENCE_LOG_CAPACITY as u32);
    let mut got = vec![0u8; out_len];
    adapter.read(out, 0, &mut got).unwrap();
    assert_eq!(got, sentinel);
    assert_eq!(adapter.poll(oldest), Ok(FenceState::Complete));
    adapter.wait(oldest, Timeout::ZERO).unwrap();

    adapter.release_fence(middle).unwrap();
    assert_eq!(
        adapter.poll(middle),
        Err(BackendError::InvalidFence(middle))
    );
    assert_eq!(
        adapter.wait(middle, Timeout::ZERO),
        Err(BackendError::InvalidFence(middle))
    );
    assert_eq!(
        adapter.release_fence(middle),
        Err(BackendError::InvalidFence(middle))
    );
    assert_eq!(adapter.poll(other), Ok(FenceState::Complete));
    assert_eq!(adapter.retained_fence_count(), FENCE_LOG_CAPACITY - 1);

    let next = adapter
        .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
        .unwrap();
    assert!(
        next.fence.0 > last.0,
        "fence ids must never be reused after release"
    );
    assert_eq!(adapter.poll(next.fence), Ok(FenceState::Complete));
    assert_eq!(adapter.retained_fence_count(), FENCE_LOG_CAPACITY);
    assert_eq!(adapter.poll(oldest), Ok(FenceState::Complete));
    adapter.free(out).unwrap();
    adapter.free(x).unwrap();
    adapter.free(weight).unwrap();
    assert_eq!(adapter.allocated_bytes(), 0);
}

#[test]
fn fence_counter_exhaustion_refuses_before_execution() {
    let (mut adapter, weight, x, out, op, out_len) = fence_test_adapter();
    let mut io = EmptyGraphIo;
    let sentinel = vec![0x5Au8; out_len];
    adapter.write(out, 0, &sentinel).unwrap();
    adapter.force_next_fence(u32::MAX);
    assert_eq!(
        adapter
            .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
            .unwrap_err(),
        BackendError::Device("OUNPU fence counter exhausted")
    );
    assert_eq!(adapter.submission_count(), u32::MAX);
    assert_eq!(adapter.retained_fence_count(), 0);
    let mut got = vec![0u8; out_len];
    adapter.read(out, 0, &mut got).unwrap();
    assert_eq!(got, sentinel);
    assert_eq!(
        adapter.poll(FenceId(u32::MAX)),
        Err(BackendError::InvalidFence(FenceId(u32::MAX)))
    );

    adapter.force_next_fence(u32::MAX - 1);
    let last = adapter
        .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
        .unwrap();
    assert_eq!(last.fence, FenceId(u32::MAX));
    assert_eq!(adapter.poll(last.fence), Ok(FenceState::Complete));
    assert_eq!(adapter.retained_fence_count(), 1);
    adapter.write(out, 0, &sentinel).unwrap();
    assert_eq!(
        adapter
            .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
            .unwrap_err(),
        BackendError::Device("OUNPU fence counter exhausted")
    );
    assert_eq!(adapter.submission_count(), u32::MAX);
    assert_eq!(adapter.retained_fence_count(), 1);
    adapter.read(out, 0, &mut got).unwrap();
    assert_eq!(got, sentinel);
    assert_eq!(adapter.poll(last.fence), Ok(FenceState::Complete));
    adapter.free(out).unwrap();
    adapter.free(x).unwrap();
    adapter.free(weight).unwrap();
    assert_eq!(adapter.allocated_bytes(), 0);
}

#[test]
fn ounpu_errors_and_contract_violations_map_to_typed_backend_errors() {
    let err = Error::new(ErrorKind::InvalidArgument, "test", "bad");
    assert_eq!(
        map_ounpu_error(&err, 0, 0, DType::Q8_0),
        BackendError::InvalidArgument("OUNPU rejected an invalid argument or shape")
    );
    assert_eq!(
        map_ounpu_error(
            &Error::new(ErrorKind::Unsupported, "test", "x"),
            0,
            0,
            DType::Q8_0
        ),
        BackendError::UnsupportedCapability(
            "OUNPU selected backend does not support this operation or shape"
        )
    );
    assert_eq!(
        map_ounpu_error(
            &Error::new(ErrorKind::NoDevice, "test", "x"),
            0,
            0,
            DType::Q8_0
        ),
        BackendError::Device("OUNPU backend is unavailable")
    );
    assert_eq!(
        map_ounpu_error(
            &Error::new(ErrorKind::PermissionDenied, "test", "x"),
            0,
            0,
            DType::Q8_0
        ),
        BackendError::Device("OUNPU backend permission denied")
    );
    assert_eq!(
        map_ounpu_error(
            &Error::new(ErrorKind::Backend, "test", "x"),
            2,
            0,
            DType::Q8_0
        ),
        BackendError::OpFailed {
            op: OpKind::MatMul,
            op_index: 2
        }
    );
    assert_eq!(
        map_ounpu_error(
            &Error::new(ErrorKind::ResourceExhausted, "test", "x"),
            0,
            42,
            DType::Q8_0
        ),
        BackendError::OutOfMemory {
            requested: 42,
            available: 0
        }
    );

    let mut adapter = test_adapter();
    let f32_req = WeightRequest {
        weight_ty: DType::F32,
        activation: MatMulActivation::F32,
        rows: 4,
        cols: 32,
        source_len_bytes: 4 * 32 * 4,
    };
    assert_eq!(
        adapter.prepared_weight_bytes(&f32_req),
        Err(BackendError::UnsupportedDType(DType::F32))
    );
    let bad_cols = WeightRequest {
        weight_ty: DType::Q8_0,
        activation: MatMulActivation::F32,
        rows: 4,
        cols: 33,
        source_len_bytes: 0,
    };
    assert!(matches!(
        adapter.prepared_weight_bytes(&bad_cols),
        Err(BackendError::InvalidArgument(_))
    ));
    assert_eq!(
        adapter.wait(FenceId(1), Timeout::ZERO),
        Err(BackendError::InvalidFence(FenceId(1)))
    );
    assert_eq!(
        adapter.read(
            TensorHandle {
                slot: 0,
                generation: 1,
                len_bytes: 4,
                alignment: Alignment::F32
            },
            0,
            &mut [0u8; 4]
        ),
        Err(BackendError::InvalidHandle)
    );
    let mut io = EmptyGraphIo;
    let unmatched = GraphOp::SiluMul {
        gate: backend_api::TensorId(0),
        up: backend_api::TensorId(1),
        out: backend_api::TensorId(2),
    };
    assert_eq!(
        adapter.submit_op(&unmatched, &mut io, FallbackPolicy::DISABLED),
        Err(BackendError::UnsupportedOp {
            op: OpKind::SiluMul,
            op_index: 0
        })
    );

    let tight = OunpuAndroidConfig {
        max_tensor_bytes: 8,
        ..test_config()
    };
    let mut tight = OunpuAndroidAdapter::with_config(tight).unwrap();
    assert_eq!(
        tight.allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: 16,
            alignment: Alignment::F32
        }),
        Err(BackendError::ExceedsLimit {
            requested: 16,
            limit: 8
        })
    );
    let budgeted = OunpuAndroidConfig {
        total_memory_bytes: Some(4),
        ..test_config()
    };
    let mut budgeted = OunpuAndroidAdapter::with_config(budgeted).unwrap();
    assert_eq!(
        budgeted.allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: 8,
            alignment: Alignment::F32
        }),
        Err(BackendError::OutOfMemory {
            requested: 8,
            available: 4
        })
    );
}

#[test]
fn real_model_q8_weight_output_passes_ounpu_check_matmul_q8_0() {
    let path = model_path();
    if !require_model(&path) {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let t = gguf.tensor("blk.0.attn_q.weight").expect("attn_q weight");
    let cols = t.dims[0] as u32;
    let rows = t.dims[1] as u32;
    assert_eq!(format!("{:?}", t.ty), "Q8_0");
    let request = WeightRequest {
        weight_ty: DType::Q8_0,
        activation: MatMulActivation::F32,
        rows,
        cols,
        source_len_bytes: t.data.len() as u64,
    };
    let mut adapter = test_adapter();
    let bound = adapter.prepared_weight_bytes(&request).unwrap();
    let expected =
        expected_prepare_bound(&Operation::matmul_q8_0_f32(1, cols as usize, rows as usize));
    assert_eq!(bound, expected);
    let weight = adapter.prepare_weight(&request, t.data).unwrap();
    let x_vals = gen_f32(23, cols as usize);
    let x_bytes: Vec<u8> = x_vals.iter().flat_map(|v| v.to_le_bytes()).collect();
    let out_len = rows as u64 * 4;
    let x = adapter
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: x_bytes.len() as u64,
            alignment: Alignment::F32,
        })
        .unwrap();
    let out = adapter
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: out_len,
            alignment: Alignment::F32,
        })
        .unwrap();
    adapter.write(x, 0, &x_bytes).unwrap();
    let op = GraphOp::MatMulPrepared {
        weight,
        weight_ty: DType::Q8_0,
        activation: MatMulActivation::F32,
        rows,
        cols,
        row_start: 0,
        row_end: rows,
        tokens: 1,
        x,
        q8: None,
        out,
    };
    let mut io = EmptyGraphIo;
    let submission = adapter
        .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
        .unwrap();
    adapter.wait(submission.fence, Timeout::ZERO).unwrap();
    let mut out_bytes = vec![0u8; out_len as usize];
    adapter.read(out, 0, &mut out_bytes).unwrap();
    let check = ounpu_core::float::check_matmul_q8_0(
        &Operation::matmul_q8_0_f32(1, cols as usize, rows as usize),
        &x_bytes,
        t.data,
        &out_bytes,
    )
    .expect("real model weight output must pass OUNPU check_matmul_q8_0");
    assert_eq!(check.checked, rows as usize);
    assert_eq!(check.unspecified, 0);
    assert!(check.max_tol_ratio <= 1.0);
    std::println!(
        "real weight blk.0.attn_q {cols}x{rows}: bound={bound} max_abs_err={:.9e} max_tol_ratio={:.9e}",
        check.max_abs_err,
        check.max_tol_ratio
    );
    adapter.free(weight).unwrap();
    adapter.free(x).unwrap();
    adapter.free(out).unwrap();
    assert_eq!(adapter.allocated_bytes(), 0);
}

fn top2_stats(v: &[f32]) -> (usize, f32, f64) {
    let mut top = 0usize;
    let mut top_v = f32::NEG_INFINITY;
    let mut second_v = f32::NEG_INFINITY;
    for (i, &x) in v.iter().enumerate() {
        if x > top_v {
            second_v = top_v;
            top_v = x;
            top = i;
        } else if x > second_v {
            second_v = x;
        }
    }
    let margin = f64::from(top_v) - f64::from(second_v);
    (top, top_v, margin)
}

fn max_abs_diff_f64(a: &[f32], b: &[f32]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(&x, &y)| (f64::from(x) - f64::from(y)).abs())
        .fold(0.0f64, f64::max)
}

fn log_softmax(v: &[f32]) -> Vec<f64> {
    let max = v.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b));
    let lse = f64::from(max)
        + v.iter()
            .map(|&x| f64::from(x - max).exp())
            .sum::<f64>()
            .ln();
    v.iter().map(|&x| f64::from(x) - lse).collect()
}

#[derive(Clone, Copy, Debug, Default)]
struct TeacherForcedMetrics {
    prompt_tokens: usize,
    top1_agreements: usize,
    disagreements: usize,
    max_step_diff: f64,
    max_accel_vs_oracle: f64,
    max_cpu_vs_oracle: f64,
    mean_accel_vs_oracle: f64,
    mean_cpu_vs_oracle: f64,
    free_running_prefix: usize,
    first_divergence: Option<(usize, u32, u32)>,
}

fn run_teacher_forced_prompt(
    model: &Model<'_>,
    opts: SessionOptions,
    tok: &Tokenizer,
    text: &str,
) -> TeacherForcedMetrics {
    let mut prompt = Vec::new();
    tok.encode(text, true, 4096, &mut prompt).unwrap();
    assert!(prompt.len() >= 2, "prompt {text:?} tokenized too short");

    // Plain CPU reference greedy continuation (also the teacher-forced token
    // sequence fed to both other paths).
    let mut cpu = Session::new(model, opts).unwrap();
    cpu.prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let mut cpu_logits = Vec::with_capacity(32);
    let mut cpu_tokens = Vec::with_capacity(32);
    for step in 0..32usize {
        let logits = cpu.logits().to_vec();
        let token = argmax(&logits);
        cpu_logits.push(logits);
        cpu_tokens.push(token);
        if step + 1 < 32 {
            cpu.decode(token, &Scalar, &InlinePool, &mut NoHook)
                .unwrap();
        }
    }

    // OUNPU adapter and the independent f32-activation CPU oracle both
    // prefill the prompt and then consume the same CPU token sequence.
    let control = Arc::new(Mutex::new(Control::default()));
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let adapter = test_adapter();
    let backend = TestBackend::new(adapter, Arc::clone(&control));
    let mut accel = Session::new(model, opts).unwrap();
    let report = accel
        .attach_accelerator(
            Box::new(backend),
            q8_accel_config(FallbackPolicy::DISABLED),
            Box::new(LedgerBridge {
                ledger: Rc::clone(&ledger),
            }),
        )
        .unwrap();
    accel
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let f32_oracle = F32ActivationQ8Cpu { inner: Scalar };
    let mut oracle = Session::new(model, opts).unwrap();
    oracle
        .prefill(&prompt, &f32_oracle, &InlinePool, &mut NoHook)
        .unwrap();

    let mut metrics = TeacherForcedMetrics {
        prompt_tokens: prompt.len(),
        ..TeacherForcedMetrics::default()
    };
    let mut sum_accel_oracle = 0f64;
    let mut sum_cpu_oracle = 0f64;
    for step in 0..32usize {
        assert!(cpu_logits[step].iter().all(|v| v.is_finite()));
        assert!(accel.logits().iter().all(|v| v.is_finite()));
        assert!(oracle.logits().iter().all(|v| v.is_finite()));
        let cpu_l = &cpu_logits[step];
        let acc_l = accel.logits();
        let orc_l = oracle.logits();
        assert_eq!(cpu_l.len(), acc_l.len());
        assert_eq!(cpu_l.len(), orc_l.len());

        let diff = max_abs_diff_f64(cpu_l, acc_l);
        metrics.max_step_diff = metrics.max_step_diff.max(diff);
        let (cpu_top, _cpu_top_logit, cpu_margin) = top2_stats(cpu_l);
        let (acc_top, _acc_top_logit, acc_margin) = top2_stats(acc_l);
        assert_eq!(cpu_top as u32, cpu_tokens[step]);
        let agree = cpu_top == acc_top;
        if agree {
            metrics.top1_agreements += 1;
        } else {
            metrics.disagreements += 1;
        }
        let acc_oracle_diff = max_abs_diff_f64(acc_l, orc_l);
        let cpu_oracle_diff = max_abs_diff_f64(cpu_l, orc_l);
        metrics.max_accel_vs_oracle = metrics.max_accel_vs_oracle.max(acc_oracle_diff);
        metrics.max_cpu_vs_oracle = metrics.max_cpu_vs_oracle.max(cpu_oracle_diff);
        sum_accel_oracle += acc_oracle_diff;
        sum_cpu_oracle += cpu_oracle_diff;

        let lp_cpu = log_softmax(cpu_l);
        let lp_acc = log_softmax(acc_l);
        let kl_cpu_accel = lp_cpu
            .iter()
            .zip(&lp_acc)
            .map(|(&p, &q)| p.exp() * (p - q))
            .sum::<f64>();
        let cpu_tok = cpu_tokens[step] as usize;
        // NLL(accel) - NLL(cpu) for the CPU teacher token.
        let nll_diff_accel_minus_cpu = lp_cpu[cpu_tok] - lp_acc[cpu_tok];

        if !agree {
            std::println!(
                "teacher DISAGREEMENT prompt={text:?} step={step} cpu_top1={cpu_top} cpu_token={cpu_tokens} accel_top1={acc_top} margin_cpu={cpu_margin:.9e} margin_accel={acc_margin:.9e} max_abs_logit_diff={diff:.9e} twice_diff={:.9e}",
                2.0 * diff,
                cpu_tokens = cpu_tokens[step]
            );
            assert!(
                cpu_margin <= 2.0 * diff + 1e-12 * (1.0 + cpu_margin.abs()),
                "disagreement at step {step} has CPU top1-top2 margin {cpu_margin:.9e} above 2*max_abs_logit_diff {:.9e}",
                2.0 * diff
            );
        }
        std::println!(
            "teacher prompt={text:?} step={step} token={} max_abs_logit_diff={diff:.9e} top1_match={agree} margin_cpu={cpu_margin:.9e} margin_accel={acc_margin:.9e} kl_cpu_to_accel={kl_cpu_accel:.9e} nll_diff_accel_minus_cpu={nll_diff_accel_minus_cpu:.9e} accel_vs_f32_oracle={acc_oracle_diff:.9e} cpu_vs_f32_oracle={cpu_oracle_diff:.9e}",
            cpu_tokens[step]
        );
        if metrics.first_divergence.is_none() && !agree {
            metrics.first_divergence = Some((step, cpu_tokens[step], acc_top as u32));
            metrics.free_running_prefix = step;
        }
        if step + 1 < 32 {
            accel
                .decode(cpu_tokens[step], &Scalar, &InlinePool, &mut NoHook)
                .unwrap();
            oracle
                .decode(cpu_tokens[step], &f32_oracle, &InlinePool, &mut NoHook)
                .unwrap();
        }
    }
    if metrics.first_divergence.is_none() {
        metrics.free_running_prefix = 32;
    }
    metrics.mean_accel_vs_oracle = sum_accel_oracle / 32.0;
    metrics.mean_cpu_vs_oracle = sum_cpu_oracle / 32.0;

    assert_eq!(accel.fallback_counts().total(), 0);
    let sched = accel.schedule_stats();
    assert_eq!(sched.fallback_nodes, 0);
    assert_eq!(sched.placed_nodes, sched.executed_nodes);
    let exec_report = accel.backend_execution_report();
    assert_eq!(exec_report.backend_id, Some(1));
    assert_eq!(exec_report.matmul_ops_per_backend[0], 0);
    assert!(exec_report.matmul_ops_per_backend[1] > 0);
    assert!(exec_report.node_ops_per_backend[0] > 0);
    assert!(exec_report.node_ops_per_backend[1] > 0);
    let closer = if metrics.mean_accel_vs_oracle <= metrics.mean_cpu_vs_oracle {
        "ounpu-adapter"
    } else {
        "baremetal-cpu"
    };
    std::println!(
        "teacher summary prompt={text:?} prompt_tokens={} steps=32 top1_agreements={}/32 disagreements={} max_abs_logit_diff={:.9e} max_accel_vs_f32_oracle={:.9e} max_cpu_vs_f32_oracle={:.9e} mean_accel_vs_f32_oracle={:.9e} mean_cpu_vs_f32_oracle={:.9e} nearer_to_f32_oracle={closer} free_running_prefix_matched={}/32 free_running_tokens={:?} first_divergence={:?} (labelled: free-running vs teacher-forced)",
        metrics.prompt_tokens,
        metrics.top1_agreements,
        metrics.disagreements,
        metrics.max_step_diff,
        metrics.max_accel_vs_oracle,
        metrics.max_cpu_vs_oracle,
        metrics.mean_accel_vs_oracle,
        metrics.mean_cpu_vs_oracle,
        metrics.free_running_prefix,
        &cpu_tokens[..metrics.free_running_prefix],
        metrics.first_divergence
    );
    let detach = accel.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(detach.freed_handles, report.prepared_weights as u32 + 2);
    assert_eq!(detach.released_bytes, report.total_charged_bytes);
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);
    {
        let ctl = control.lock().unwrap();
        assert_eq!(ctl.live_bytes, 0);
        assert_eq!(ctl.frees, ctl.allocations);
    }
    metrics
}

/// Regression envelope for the adapter-vs-f32-activation-oracle per-step
/// logit difference: the observed maximum over the three natural prompts is
/// `1.420974731e-4` (reported in docs/phase21/android-adapter.md X8c result),
/// rounded up to `1.43e-4`. This is a measured regression bound for the f32
/// accumulation-order difference, not an accuracy threshold for plain-CPU
/// teacher-forced top-1 agreement.
const ADAPTER_F32_ORACLE_STEP_BOUND: f64 = 1.43e-4;

/// The same envelope for the Vulkan backend, measured on its own: the maximum
/// over [`CALIBRATION_PROMPTS`] on an Adreno 650 (2026-12-19) is
/// `1.734495163e-4`; the bound is 1.25 times that, rounded up to two digits.
/// The rule was fixed before measuring, and the prompts that check the bound
/// are not the ones that set it.
#[cfg(feature = "vulkan")]
const VULKAN_F32_ORACLE_STEP_BOUND: f64 = 2.2e-4;

/// Bound for the selected backend.
fn oracle_step_bound() -> f64 {
    match test_config().backend {
        OunpuBackend::Cpu => ADAPTER_F32_ORACLE_STEP_BOUND,
        #[cfg(feature = "vulkan")]
        OunpuBackend::Vulkan => VULKAN_F32_ORACLE_STEP_BOUND,
    }
}

/// Prompts of the natural-prompt gate (all backends).
const NATURAL_PROMPTS: [&str; 3] = [
    "The capital of France is",
    "Once upon a time",
    "Large language models are trained on vast amounts of text collected from books, articles, and web pages. When a model generates a response, it reads the prompt one token at a time and predicts the next token from the context it has already seen. This process repeats until a stop token is produced.",
];

/// Prompts used only to measure a backend's error, never to judge it.
const CALIBRATION_PROMPTS: [&str; 16] = [
    "Water boils at a lower temperature on a mountain because",
    "def fibonacci(n):\n    if n < 2:\n        return n\n",
    "The three primary colours are",
    "Dear Sir or Madam,\n\nI am writing to",
    "1, 1, 2, 3, 5, 8, 13,",
    "In 1969, astronauts landed on the Moon.",
    "Ingredients: flour, sugar, butter and eggs. First,",
    "Photosynthesis is the process by which",
    "She opened the old wooden door and saw",
    "SELECT name, age FROM users WHERE",
    "The main difference between a virus and a bacterium is",
    "La capitale de l'Italie est",
    "Q: What is the largest ocean on Earth?\nA:",
    "Yesterday the stock market fell sharply after",
    "To change a flat tyre, you need to",
    "Music has been part of every known human culture. Early instruments were made from bone, wood and animal skin, and they were played at gatherings, ceremonies and celebrations. Over time,",
];

/// Prompts that check a calibrated bound; not used to choose it.
const HELD_OUT_PROMPTS: [&str; 8] = [
    "The human heart pumps blood through",
    "for (int i = 0; i < 10; i++) {",
    "My favourite season is autumn because",
    "The square root of 144 is",
    "Breaking news: scientists have discovered",
    "A triangle has three sides and",
    "El perro corre por el parque y",
    "Trains were invented in the nineteenth century and quickly changed how people travelled. Before them, a journey between two cities could take several days by horse. With the railway,",
];

/// Teacher-forces every prompt; returns the per-prompt maximum difference
/// from the f32-activation oracle and the total top-1 disagreements.
fn teacher_forced_maxima<'p>(prompts: &[&'p str]) -> Option<(Vec<(&'p str, f64)>, usize)> {
    let path = model_path();
    if !require_model(&path) {
        return None;
    }
    let bytes = std::fs::read(&path).unwrap();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let tok = Tokenizer::from_gguf(&gguf).unwrap();
    let model = Model::load(&gguf).unwrap();
    let opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: 256,
        max_bytes: u64::MAX,
    };
    let mut disagreements = 0usize;
    let mut maxima = Vec::new();
    for &text in prompts {
        let metrics = run_teacher_forced_prompt(&model, opts, &tok, text);
        disagreements += metrics.disagreements;
        maxima.push((text, metrics.max_accel_vs_oracle));
    }
    Some((maxima, disagreements))
}

fn assert_within_oracle_bound(prompts: &[&str]) {
    let Some((maxima, disagreements)) = teacher_forced_maxima(prompts) else {
        return;
    };
    let bound = oracle_step_bound();
    let max = maxima.iter().fold(0f64, |m, &(_, d)| m.max(d));
    std::println!(
        "teacher aggregate: max_accel_vs_f32_oracle={max:.9e} bound={bound:.9e} total_top1_disagreements={disagreements}/{}",
        32 * prompts.len()
    );
    let over: Vec<_> = maxima.iter().filter(|&&(_, d)| d > bound).collect();
    assert!(
        over.is_empty(),
        "adapter vs f32-activation oracle exceeded {bound:.9e}: {over:?}"
    );
}

#[test]
#[cfg_attr(debug_assertions, ignore = "real-model test: run with --release")]
fn smollm2_q8_0_natural_prompts_teacher_forced_vs_cpu_and_oracle() {
    assert_within_oracle_bound(&NATURAL_PROMPTS);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "real-model test: run with --release")]
fn smollm2_q8_0_held_out_prompts_stay_within_the_oracle_bound() {
    assert_within_oracle_bound(&HELD_OUT_PROMPTS);
}

/// Measures the selected backend's error on [`CALIBRATION_PROMPTS`]. Prints
/// only; it judges nothing.
#[test]
#[ignore = "measurement: run with --release --ignored"]
fn smollm2_q8_0_calibrate_oracle_step_error() {
    let Some((maxima, disagreements)) = teacher_forced_maxima(&CALIBRATION_PROMPTS) else {
        return;
    };
    for (text, max) in &maxima {
        std::println!("calibration max={max:.9e} prompt={text:?}");
    }
    let max = maxima.iter().fold(0f64, |m, &(_, d)| m.max(d));
    std::println!(
        "calibration aggregate max={max:.9e} top1_disagreements={disagreements}/{}",
        32 * CALIBRATION_PROMPTS.len()
    );
}

#[test]
#[cfg_attr(debug_assertions, ignore = "real-model test: run with --release")]
fn smollm2_q8_0_detach_memory_and_failure_rollback() {
    let path = model_path();
    if !require_model(&path) {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    assert!(!model.is_qwen35());
    let opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: 128,
        max_bytes: u64::MAX,
    };
    let prompt = [1u32, 2, 3, 5, 7];

    // Plain CPU path and accelerated path with plan/admission reporting.
    let mut cpu = Session::new(&model, opts).unwrap();
    cpu.prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let control = Arc::new(Mutex::new(Control::default()));
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let adapter = test_adapter();
    let backend = TestBackend::new(adapter, Arc::clone(&control));
    let config = q8_accel_config(FallbackPolicy::DISABLED);
    let plan = Session::plan_with_accelerator(&model, &opts, &backend, &config).unwrap();
    assert!(plan.accelerator().prepared_weight_count() > 0);
    assert_eq!(
        plan.accelerator().prepared_weight_count(),
        model.config.n_layers * 7 + 1
    );
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);

    let mut accel = Session::new(&model, opts).unwrap();
    let report = accel
        .attach_accelerator(
            Box::new(backend),
            config,
            Box::new(LedgerBridge {
                ledger: Rc::clone(&ledger),
            }),
        )
        .unwrap();
    assert_eq!(
        report.prepared_weights,
        plan.accelerator().prepared_weight_count()
    );
    assert_eq!(
        report.prepared_weight_bytes,
        plan.accelerator().prepared_weight_bytes()
    );
    assert_eq!(report.total_charged_bytes, plan.accelerator().total_bytes());
    assert_eq!(
        ledger.borrow().category(MemCategory::BackendBuffers),
        report.total_charged_bytes
    );
    assert_eq!(control.lock().unwrap().live_bytes, report.device_bytes);
    assert_eq!(
        control.lock().unwrap().total_allocated_bytes,
        report.device_bytes
    );
    assert_eq!(
        control.lock().unwrap().prepared_weights,
        report.prepared_weights as u64
    );

    accel
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let next = argmax(cpu.logits());
    cpu.decode(next, &Scalar, &InlinePool, &mut NoHook).unwrap();
    accel
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(accel.op_counters(), cpu.op_counters());
    assert_eq!(accel.fallback_counts().total(), 0);
    let sched = accel.schedule_stats();
    assert_eq!(sched.fallback_nodes, 0);
    assert_eq!(sched.placed_nodes, sched.executed_nodes);
    let exec_report = accel.backend_execution_report();
    assert_eq!(exec_report.backend_id, Some(1));
    assert_eq!(exec_report.matmul_ops_per_backend[0], 0);
    assert_eq!(
        exec_report.matmul_ops_per_backend[1],
        cpu.op_counters().matmul
    );
    assert!(exec_report.node_ops_per_backend[0] > 0);
    assert!(exec_report.node_ops_per_backend[1] > 0);

    let ctl = control.lock().unwrap();
    let provenance = ctl.last_provenance.expect("OUNPU provenance");
    assert_eq!(provenance.backend, test_adapter().backend_name());
    assert!(provenance.kernel_id.is_some());
    assert!(provenance.prepared);
    assert!(!provenance.fallback);
    assert!(ctl.submissions >= exec_report.matmul_ops_per_backend[1]);
    let empty_kernel = provenance.kernel_id.is_some_and(|k| k.is_empty());
    assert!(!empty_kernel);
    drop(ctl);

    // Detach frees every handle and returns the ledger and adapter accounting
    // to baseline.
    let detach = accel.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(detach.freed_handles, report.prepared_weights as u32 + 2);
    assert_eq!(detach.released_bytes, report.total_charged_bytes);
    assert_eq!(detach.retained_handles, 0);
    assert_eq!(detach.retained_bytes, 0);
    assert_eq!(accel.accelerator_memory(), 0);
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);
    {
        let ctl = control.lock().unwrap();
        assert_eq!(ctl.live_bytes, 0);
        assert_eq!(ctl.frees, ctl.allocations);
    }

    // Failure injection during decode: typed NumericalRefusal and rollback to
    // the committed turn boundary, with buffers retained.
    let control2 = Arc::new(Mutex::new(Control::default()));
    let ledger2 = Rc::new(RefCell::new(MemoryLedger::new()));
    let adapter2 = test_adapter();
    let backend2 = TestBackend::new(adapter2, Arc::clone(&control2));
    let mut session = Session::new(&model, opts).unwrap();
    let report2 = session
        .attach_accelerator(
            Box::new(backend2),
            q8_accel_config(FallbackPolicy::PER_OP_ALLOW_NUMERIC_CHANGE),
            Box::new(LedgerBridge {
                ledger: Rc::clone(&ledger2),
            }),
        )
        .unwrap();
    let sampler = Sampler::new(SamplerConfig::GREEDY, model.config.vocab_size);
    let mut conv = Conversation::new(session, &Scalar, &InlinePool, sampler, None);
    conv.begin_user_turn(&[1, 2, 3]).unwrap();
    assert_eq!(conv.prefill_step(3).unwrap(), 3);
    conv.finish_turn().unwrap();
    let committed = conv.session().position();
    assert_eq!(committed, 3);

    conv.begin_user_turn(&[4]).unwrap();
    assert_eq!(conv.prefill_step(1).unwrap(), 1);
    assert_eq!(conv.session().position(), 4);
    let _first = conv.decode_step().unwrap();
    control2.lock().unwrap().fail_next_submit = true;
    let err = conv.decode_step().unwrap_err();
    assert!(err.is_accelerator_failure(), "unexpected error: {err:?}");
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::NumericalRefusal,
        })
    );
    assert_eq!(conv.session().position(), committed);
    assert_eq!(conv.take_recovery(), Some(Recovery::Recovered));
    assert_eq!(conv.session().fallback_counts().total(), 0);
    assert_eq!(conv.session().schedule_stats().fallback_nodes, 0);
    assert_eq!(
        conv.session().accelerator_memory(),
        report2.total_charged_bytes
    );
    assert_eq!(
        ledger2.borrow().category(MemCategory::BackendBuffers),
        report2.total_charged_bytes
    );
    assert_eq!(control2.lock().unwrap().live_bytes, report2.device_bytes);
    assert_eq!(control2.lock().unwrap().frees, 0);
}

#[derive(Clone, Debug, Default)]
struct MatvecCapture {
    input: Vec<f32>,
    rows: usize,
    cols: usize,
    weight_len: usize,
    out: Vec<f32>,
}

/// CPU-path wrapper that records the first `limit` `matvec` calls while
/// forwarding every operation to the scalar reference backend.
struct RecordingCpu {
    inner: Scalar,
    limit: usize,
    calls: Arc<Mutex<Vec<MatvecCapture>>>,
}

impl compute::Backend for RecordingCpu {
    fn lost(&self) -> bool {
        false
    }

    fn name(&self) -> &'static str {
        self.inner.name()
    }

    fn matvec(
        &self,
        w: &compute::WeightMatrix<'_>,
        x: &compute::Activation<'_>,
        rows: std::ops::Range<usize>,
        out: &mut [f32],
    ) {
        self.inner.matvec(w, x, rows.clone(), out);
        let mut calls = self.calls.lock().unwrap();
        if calls.len() < self.limit {
            calls.push(MatvecCapture {
                input: x.f32.to_vec(),
                rows: rows.end - rows.start,
                cols: w.cols(),
                weight_len: w.data().len(),
                out: out.to_vec(),
            });
        }
    }

    fn quantize_row_q8_0(&self, x: &[f32], out: &mut [u8]) {
        self.inner.quantize_row_q8_0(x, out)
    }

    fn quantize_row_q8_k(&self, x: &[f32], out: &mut [u8]) {
        self.inner.quantize_row_q8_k(x, out)
    }

    fn rmsnorm(&self, out: &mut [f32], x: &[f32], weight: &[f32], eps: f32) {
        self.inner.rmsnorm(out, x, weight, eps)
    }

    fn softmax(&self, x: &mut [f32]) {
        self.inner.softmax(x)
    }

    fn dot(&self, a: &[f32], b: &[f32]) -> f32 {
        compute::Backend::dot(&self.inner, a, b)
    }

    fn axpy(&self, a: f32, x: &[f32], y: &mut [f32]) {
        compute::Backend::axpy(&self.inner, a, x, y)
    }

    fn silu_mul(&self, gate: &mut [f32], up: &[f32]) {
        compute::Backend::silu_mul(&self.inner, gate, up)
    }
}

/// CPU-path oracle implementing OUNPU's f32-activation Q8_0 contract:
/// `out[r] = sum_c dequant(w[r][c]) * x[c]` without quantizing the activation.
struct F32ActivationQ8Cpu {
    inner: Scalar,
}

impl compute::Backend for F32ActivationQ8Cpu {
    fn lost(&self) -> bool {
        false
    }

    fn name(&self) -> &'static str {
        "f32-activation-q8-cpu-oracle"
    }

    fn matvec(
        &self,
        w: &compute::WeightMatrix<'_>,
        x: &compute::Activation<'_>,
        rows: std::ops::Range<usize>,
        out: &mut [f32],
    ) {
        if w.ty() == compute::GgmlType::Q8_0 {
            let cols = w.cols();
            let blocks = cols / 32;
            for (o, r) in out.iter_mut().zip(rows) {
                let row = w.row(r);
                let mut s = 0f32;
                for b in 0..blocks {
                    let base = b * 34;
                    let d = f16_to_f32(u16::from_le_bytes([row[base], row[base + 1]]));
                    for i in 0..32 {
                        let wv = d * f32::from(row[base + 2 + i] as i8);
                        s += wv * x.f32[b * 32 + i];
                    }
                }
                *o = s;
            }
        } else {
            self.inner.matvec(w, x, rows, out);
        }
    }

    fn quantize_row_q8_0(&self, x: &[f32], out: &mut [u8]) {
        self.inner.quantize_row_q8_0(x, out)
    }

    fn quantize_row_q8_k(&self, x: &[f32], out: &mut [u8]) {
        self.inner.quantize_row_q8_k(x, out)
    }

    fn rmsnorm(&self, out: &mut [f32], x: &[f32], weight: &[f32], eps: f32) {
        self.inner.rmsnorm(out, x, weight, eps)
    }

    fn softmax(&self, x: &mut [f32]) {
        self.inner.softmax(x)
    }

    fn dot(&self, a: &[f32], b: &[f32]) -> f32 {
        compute::Backend::dot(&self.inner, a, b)
    }

    fn axpy(&self, a: f32, x: &[f32], y: &mut [f32]) {
        compute::Backend::axpy(&self.inner, a, x, y)
    }

    fn silu_mul(&self, gate: &mut [f32], up: &[f32]) {
        compute::Backend::silu_mul(&self.inner, gate, up)
    }
}

fn decode_f32_le(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

fn dequant_q8_0_f64(w: &[u8], rows: usize, cols: usize) -> Vec<f64> {
    let blocks = cols / 32;
    let mut out = vec![0f64; rows * cols];
    for r in 0..rows {
        for b in 0..blocks {
            let base = (r * blocks + b) * 34;
            let d = f64::from(f16_to_f32(u16::from_le_bytes([w[base], w[base + 1]])));
            for i in 0..32 {
                out[r * cols + b * 32 + i] = d * f64::from(w[base + 2 + i] as i8);
            }
        }
    }
    out
}

fn quantize_dequant_f64(x: &[f32]) -> Vec<f64> {
    let mut q = vec![0u8; x.len() / 32 * 34];
    Scalar.quantize_row_q8_0(x, &mut q);
    let mut out = vec![0f64; x.len()];
    for (b, block) in q.chunks_exact(34).enumerate() {
        let d = f64::from(f16_to_f32(u16::from_le_bytes([block[0], block[1]])));
        for i in 0..32 {
            out[b * 32 + i] = d * f64::from(block[2 + i] as i8);
        }
    }
    out
}

fn oracle_matmul_f64(
    w_deq: &[f64],
    rows: usize,
    cols: usize,
    x: &[f64],
    tokens: usize,
) -> Vec<f64> {
    let mut out = vec![0f64; tokens * rows];
    for t in 0..tokens {
        for r in 0..rows {
            let mut s = 0f64;
            for c in 0..cols {
                s += w_deq[r * cols + c] * x[t * cols + c];
            }
            out[t * rows + r] = s;
        }
    }
    out
}

#[test]
#[cfg_attr(debug_assertions, ignore = "real-model test: run with --release")]
fn layer0_projection_oracle_matches_adapter_and_explains_cpu_activation_rounding() {
    let path = model_path();
    if !require_model(&path) {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: 128,
        max_bytes: u64::MAX,
    };
    let names = [
        "attn_q",
        "attn_k",
        "attn_v",
        "attn_output",
        "ffn_gate",
        "ffn_up",
        "ffn_down",
    ];
    for (prompt, tokens) in [(vec![1u32], 1usize), (vec![1, 2, 3, 5, 7], 5usize)] {
        let cpu_calls = Arc::new(Mutex::new(Vec::new()));
        let cpu_backend = RecordingCpu {
            inner: Scalar,
            limit: 7 * tokens,
            calls: Arc::clone(&cpu_calls),
        };
        let mut cpu = Session::new(&model, opts).unwrap();
        cpu.prefill(&prompt, &cpu_backend, &InlinePool, &mut NoHook)
            .unwrap();

        let control = Arc::new(Mutex::new(Control {
            capture_weight_limit: 7,
            capture_submit_limit: 7,
            ..Control::default()
        }));
        let adapter = test_adapter();
        let backend = TestBackend::new(adapter, Arc::clone(&control));
        let mut accel = Session::new(&model, opts).unwrap();
        accel
            .attach_accelerator(
                Box::new(backend),
                q8_accel_config(FallbackPolicy::DISABLED),
                Box::new(LedgerBridge {
                    ledger: Rc::new(RefCell::new(MemoryLedger::new())),
                }),
            )
            .unwrap();
        accel
            .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();

        let captures = control.lock().unwrap().captures.clone();
        let weights_data = control.lock().unwrap().weights_data.clone();
        let calls = cpu_calls.lock().unwrap().clone();
        assert_eq!(captures.len(), 7);
        assert_eq!(weights_data.len(), 7);
        assert!(calls.len() >= 7 * tokens);
        let mut worst_adapter = 0f32;
        let mut worst_cpu = 0f32;
        let mut worst_cpu_vs_q8 = 0f32;
        for (node, name) in names.iter().enumerate() {
            let cap = &captures[node];
            assert_eq!(cap.tokens as usize, tokens, "node {name} token count");
            let t = gguf
                .tensor(&format!("blk.0.{name}.weight"))
                .unwrap_or_else(|| panic!("missing blk.0.{name}.weight"));
            let (_, wdata) = weights_data
                .iter()
                .find(|(slot, _)| *slot == cap.weight_slot)
                .expect("captured prepared weight");
            assert_eq!(
                wdata.as_slice(),
                t.data,
                "prepared handle for layer0 {name} must bind to its GGUF tensor"
            );
            let cols = t.dims[0] as usize;
            let rows = t.dims[1] as usize;
            assert_eq!((cap.cols as usize, cap.rows as usize), (cols, rows));
            let xs = decode_f32_le(&cap.x_bytes);
            let accel_out = decode_f32_le(&cap.out_bytes);
            assert_eq!(xs.len(), tokens * cols);
            assert_eq!(accel_out.len(), tokens * rows);
            let w_deq = dequant_q8_0_f64(t.data, rows, cols);

            // Adapter path: f64 oracle from the adapter's own captured input.
            let mut x_f64 = vec![0f64; tokens * cols];
            for tk in 0..tokens {
                let row = &xs[tk * cols..(tk + 1) * cols];
                for c in 0..cols {
                    x_f64[tk * cols + c] = f64::from(row[c]);
                }
            }
            let adapter_oracle = oracle_matmul_f64(&w_deq, rows, cols, &x_f64, tokens);
            let mut node_adapter_diff = 0f32;
            for tk in 0..tokens {
                let call = &calls[node * tokens + tk];
                assert_eq!(call.rows, rows);
                assert_eq!(call.cols, cols);
                assert_eq!(call.weight_len, t.data.len());
                if node == 0 {
                    let cpu_x = &call.input[..cols];
                    let acc_x = &xs[tk * cols..(tk + 1) * cols];
                    assert_eq!(
                        max_abs_diff(cpu_x, acc_x),
                        0.0,
                        "CPU and accelerated dispatch must feed the same activation row to layer0 {name}"
                    );
                }
                for r in 0..rows {
                    let idx = tk * rows + r;
                    node_adapter_diff = node_adapter_diff
                        .max((f64::from(accel_out[idx]) - adapter_oracle[idx]).abs() as f32);
                }
            }

            // CPU path: f64 f32-activation oracle and Q8_0-activation oracle
            // both from the CPU path's own captured input (downstream layer0
            // nodes already see slightly different inputs because the first
            // projection's activation rounding differs).
            let mut cpu_x_f64 = vec![0f64; tokens * cols];
            let mut cpu_x_q8_f64 = vec![0f64; tokens * cols];
            for tk in 0..tokens {
                let call = &calls[node * tokens + tk];
                let row = &call.input[..cols];
                for c in 0..cols {
                    cpu_x_f64[tk * cols + c] = f64::from(row[c]);
                }
                let qx = quantize_dequant_f64(row);
                cpu_x_q8_f64[tk * cols..(tk + 1) * cols].copy_from_slice(&qx);
            }
            let cpu_f32_oracle = oracle_matmul_f64(&w_deq, rows, cols, &cpu_x_f64, tokens);
            let cpu_q8_oracle = oracle_matmul_f64(&w_deq, rows, cols, &cpu_x_q8_f64, tokens);
            let mut node_cpu_diff = 0f32;
            let mut node_cpu_q8_diff = 0f32;
            for tk in 0..tokens {
                let call = &calls[node * tokens + tk];
                for r in 0..rows {
                    let idx = tk * rows + r;
                    node_cpu_diff = node_cpu_diff
                        .max((f64::from(call.out[r]) - cpu_f32_oracle[idx]).abs() as f32);
                    node_cpu_q8_diff = node_cpu_q8_diff
                        .max((f64::from(call.out[r]) - cpu_q8_oracle[idx]).abs() as f32);
                }
            }

            let check = ounpu_core::float::check_matmul_q8_0(
                &Operation::matmul_q8_0_f32(tokens, cols, rows),
                &cap.x_bytes,
                t.data,
                &cap.out_bytes,
            )
            .expect("layer0 adapter output must pass OUNPU check_matmul_q8_0 tolerance");
            assert_eq!(check.checked, tokens * rows);
            assert_eq!(check.unspecified, 0);
            assert!(
                check.max_tol_ratio <= 1.0,
                "layer0 {name} tolerance ratio {}",
                check.max_tol_ratio
            );
            std::println!(
                "oracle prompt_tokens={tokens} node={name} rows={rows} cols={cols} adapter_vs_f64={node_adapter_diff:.9e} cpu_vs_f64={node_cpu_diff:.9e} cpu_vs_q8_oracle={node_cpu_q8_diff:.9e} check_max_tol_ratio={:.9e}",
                check.max_tol_ratio
            );
            assert!(
                node_cpu_q8_diff < node_cpu_diff,
                "CPU difference from the f64 oracle should be explained by Q8_0 activation quantization"
            );
            if node == 0 {
                assert!(
                    node_adapter_diff < node_cpu_diff,
                    "adapter should match the f64 f32-activation oracle closer than the quantized-activation CPU path"
                );
            }
            worst_adapter = worst_adapter.max(node_adapter_diff);
            worst_cpu = worst_cpu.max(node_cpu_diff);
            worst_cpu_vs_q8 = worst_cpu_vs_q8.max(node_cpu_q8_diff);
        }
        std::println!(
            "oracle summary prompt_tokens={tokens}: max adapter_vs_f64={worst_adapter:.9e} max cpu_vs_f64={worst_cpu:.9e} max cpu_vs_q8_oracle={worst_cpu_vs_q8:.9e}"
        );
    }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "real-model test: run with --release")]
fn ounpu_matches_f32_activation_cpu_oracle_32_tokens() {
    let path = model_path();
    if !require_model(&path) {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: 128,
        max_bytes: u64::MAX,
    };
    let prompt = [1u32, 2, 3, 5, 7];
    let f32_oracle = F32ActivationQ8Cpu { inner: Scalar };
    let mut cpu_oracle = Session::new(&model, opts).unwrap();
    cpu_oracle
        .prefill(&prompt, &f32_oracle, &InlinePool, &mut NoHook)
        .unwrap();
    let control = Arc::new(Mutex::new(Control::default()));
    let adapter = test_adapter();
    let backend = TestBackend::new(adapter, Arc::clone(&control));
    let mut accel = Session::new(&model, opts).unwrap();
    accel
        .attach_accelerator(
            Box::new(backend),
            q8_accel_config(FallbackPolicy::DISABLED),
            Box::new(LedgerBridge {
                ledger: Rc::new(RefCell::new(MemoryLedger::new())),
            }),
        )
        .unwrap();
    accel
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let mut matched = 0usize;
    let mut max_diff = 0f32;
    for step in 0..32usize {
        assert!(cpu_oracle.logits().iter().all(|v| v.is_finite()));
        assert!(accel.logits().iter().all(|v| v.is_finite()));
        let diff = max_abs_diff(cpu_oracle.logits(), accel.logits());
        max_diff = max_diff.max(diff);
        let cpu_tok = argmax(cpu_oracle.logits());
        let accel_tok = argmax(accel.logits());
        if cpu_tok == accel_tok {
            matched += 1;
        }
        std::println!(
            "f32_activation_oracle step={step} max_abs_logit_diff={diff:.9e} tokens_match={}",
            cpu_tok == accel_tok
        );
        if step + 1 < 32 {
            cpu_oracle
                .decode(cpu_tok, &f32_oracle, &InlinePool, &mut NoHook)
                .unwrap();
            accel
                .decode(accel_tok, &Scalar, &InlinePool, &mut NoHook)
                .unwrap();
        }
    }
    std::println!(
        "f32_activation_oracle summary: matched_tokens={matched}/32 max_abs_logit_diff={max_diff:.9e}"
    );
    assert_eq!(
        matched, 32,
        "OUNPU adapter must match the f32-activation CPU oracle's greedy tokens"
    );
}

/// Single-worker timing of the selected OUNPU backend against the native
/// aarch64 backend, same model, prompt and worker count. Prints numbers and
/// checks only that every projection ran on the accelerator.
#[cfg(target_arch = "aarch64")]
#[test]
#[ignore = "timing probe: run explicitly with --release on an idle device"]
fn smollm2_q8_0_timing_vs_native_cpu() {
    use std::time::Instant;
    let path = model_path();
    assert!(path.exists(), "missing model {}", path.display());
    let bytes = std::fs::read(&path).unwrap();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let tok = Tokenizer::from_gguf(&gguf).unwrap();
    let model = Model::load(&gguf).unwrap();
    let opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: 256,
        max_bytes: u64::MAX,
    };
    let text = "The history of computing is long and full of surprises. ".repeat(12);
    let mut prompt: Vec<u32> = Vec::new();
    tok.encode(text.trim(), true, 4096, &mut prompt).unwrap();
    let cpu = backend_aarch64::Aarch64::new(platform_api::CpuFeatures {
        neon: std::arch::is_aarch64_feature_detected!("neon"),
        fp16: std::arch::is_aarch64_feature_detected!("fp16"),
        dotprod: std::arch::is_aarch64_feature_detected!("dotprod"),
        i8mm: std::arch::is_aarch64_feature_detected!("i8mm"),
        sve: std::arch::is_aarch64_feature_detected!("sve"),
    });
    let steps = 16usize;
    for use_accel in [false, true, false, true] {
        let mut session = Session::new(&model, opts).unwrap();
        let t = Instant::now();
        if use_accel {
            session
                .attach_accelerator(
                    Box::new(test_adapter()),
                    q8_accel_config(FallbackPolicy::DISABLED),
                    Box::new(LedgerBridge {
                        ledger: Rc::new(RefCell::new(MemoryLedger::new())),
                    }),
                )
                .unwrap();
        }
        let attach = t.elapsed().as_secs_f64();
        let t = Instant::now();
        session
            .prefill(&prompt, &cpu, &InlinePool, &mut NoHook)
            .unwrap();
        let prefill = t.elapsed().as_secs_f64();
        let t = Instant::now();
        for _ in 0..steps {
            let next = argmax(session.logits());
            session
                .decode(next, &cpu, &InlinePool, &mut NoHook)
                .unwrap();
        }
        let decode = t.elapsed().as_secs_f64();
        let name = if use_accel {
            assert_eq!(session.fallback_counts().total(), 0);
            let report = session.backend_execution_report();
            assert_eq!(report.matmul_ops_per_backend[0], 0);
            assert!(report.matmul_ops_per_backend[1] > 0);
            test_adapter().backend_name()
        } else {
            "native"
        };
        std::println!(
            "timing backend={name} workers=1 prompt_tokens={} attach_ms={:.1} prefill_tok_s={:.2} decode_tok_s={:.2}",
            prompt.len(),
            attach * 1e3,
            prompt.len() as f64 / prefill,
            steps as f64 / decode
        );
    }
}

// ---- M7c: paged-region refusal + CPU-only paged session with visible reason ----

const PAGED_VOCAB: usize = 8;
const PAGED_DIM: usize = 32;
const PAGED_HIDDEN: usize = 32;
const PAGED_HEADS: usize = 2;
const PAGED_KV_HEADS: usize = 1;
const PAGED_HEAD_DIM: usize = PAGED_DIM / PAGED_HEADS;
const PAGED_KV_DIM: usize = PAGED_KV_HEADS * PAGED_HEAD_DIM;

struct PagedStore(Vec<u8>);

impl ShardStore for PagedStore {
    fn shard_count(&self) -> u32 {
        1
    }
    fn size(&mut self, shard: u32) -> Result<u64, StorageError> {
        if shard == 0 {
            Ok(self.0.len() as u64)
        } else {
            Err(StorageError::BadPath)
        }
    }
    fn read_exact_at(
        &mut self,
        shard: u32,
        offset: u64,
        buf: &mut [u8],
    ) -> Result<(), StorageError> {
        if shard != 0 {
            return Err(StorageError::BadPath);
        }
        let start = offset as usize;
        let end = start
            .checked_add(buf.len())
            .ok_or(StorageError::Corrupt("short read"))?;
        if end > self.0.len() {
            return Err(StorageError::Corrupt("short read"));
        }
        buf.copy_from_slice(&self.0[start..end]);
        Ok(())
    }
}

fn open_paged_provider_with(
    bytes: &[u8],
    budget_bytes: u64,
    max_frame_bytes: u32,
) -> PagedWeights<'static> {
    PagedWeights::open(
        Box::new(PagedStore(bytes.to_vec())),
        CacheConfig {
            budget_bytes,
            max_frame_bytes,
        },
        &HeaderLimits::default(),
    )
    .unwrap()
}

fn open_paged_provider(bytes: &[u8]) -> PagedWeights<'static> {
    open_paged_provider_with(bytes, 1024 * 1024, 1024)
}

fn paged_gen(seed: u64, n: usize) -> Vec<f32> {
    gen_f32(seed, n)
}

fn paged_matrix_bytes(q8: bool, rows: usize, cols: usize, seed: u64) -> Vec<u8> {
    let vals = paged_gen(seed, rows * cols);
    if !q8 {
        return vals.iter().flat_map(|v| v.to_le_bytes()).collect();
    }
    assert!(cols.is_multiple_of(32));
    let mut out = Vec::new();
    for (r, row) in vals.chunks_exact(cols).enumerate() {
        for (b, _block) in row.chunks_exact(32).enumerate() {
            let mut blk = [0u8; 34];
            blk[..2].copy_from_slice(&0x3800u16.to_le_bytes());
            for i in 0..32 {
                blk[2 + i] = ((((r + b + i) * 7 + seed as usize) % 21) as i32 - 10) as i8 as u8;
            }
            out.extend_from_slice(&blk);
        }
    }
    out
}

fn paged_norm_bytes(dim: usize, seed: u64) -> Vec<u8> {
    paged_gen(seed, dim)
        .iter()
        .flat_map(|v| (v + 1.0).to_le_bytes())
        .collect()
}

fn build_paged_llama(q8: bool) -> Vec<u8> {
    let mut entries: Vec<(String, Vec<u64>, u32, Vec<u8>)> = Vec::new();
    let ty = if q8 { 8u32 } else { 0u32 };
    let mut add = |name: &str, dims: Vec<u64>, ty_id: u32, data: Vec<u8>| {
        entries.push((name.to_string(), dims, ty_id, data));
    };
    add(
        "token_embd.weight",
        vec![PAGED_DIM as u64, PAGED_VOCAB as u64],
        ty,
        paged_matrix_bytes(q8, PAGED_VOCAB, PAGED_DIM, 1),
    );
    add(
        "output_norm.weight",
        vec![PAGED_DIM as u64],
        0,
        paged_norm_bytes(PAGED_DIM, 2),
    );
    add(
        "output.weight",
        vec![PAGED_DIM as u64, PAGED_VOCAB as u64],
        ty,
        paged_matrix_bytes(q8, PAGED_VOCAB, PAGED_DIM, 3),
    );
    add(
        "blk.0.attn_norm.weight",
        vec![PAGED_DIM as u64],
        0,
        paged_norm_bytes(PAGED_DIM, 10),
    );
    add(
        "blk.0.ffn_norm.weight",
        vec![PAGED_DIM as u64],
        0,
        paged_norm_bytes(PAGED_DIM, 11),
    );
    for (idx, (name, rows, cols)) in [
        ("blk.0.attn_q.weight", PAGED_DIM, PAGED_DIM),
        ("blk.0.attn_k.weight", PAGED_KV_DIM, PAGED_DIM),
        ("blk.0.attn_v.weight", PAGED_KV_DIM, PAGED_DIM),
        ("blk.0.attn_output.weight", PAGED_DIM, PAGED_DIM),
        ("blk.0.ffn_gate.weight", PAGED_HIDDEN, PAGED_DIM),
        ("blk.0.ffn_up.weight", PAGED_HIDDEN, PAGED_DIM),
        ("blk.0.ffn_down.weight", PAGED_DIM, PAGED_HIDDEN),
    ]
    .iter()
    .enumerate()
    {
        add(
            name,
            vec![*cols as u64, *rows as u64],
            ty,
            paged_matrix_bytes(q8, *rows, *cols, 20 + idx as u64),
        );
    }
    let mut offsets = Vec::with_capacity(entries.len());
    let mut off = 0u64;
    for (_, _, _, data) in &entries {
        offsets.push(off);
        off += data.len() as u64;
        off = off.div_ceil(32) * 32;
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    out.extend_from_slice(&11u64.to_le_bytes());
    let mut kv = Vec::new();
    let put_str = |buf: &mut Vec<u8>, s: &str| {
        buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    };
    let kv_str = |buf: &mut Vec<u8>, k: &str, v: &str| {
        put_str(buf, k);
        buf.extend_from_slice(&8u32.to_le_bytes());
        put_str(buf, v);
    };
    let kv_u32 = |buf: &mut Vec<u8>, k: &str, v: u32| {
        put_str(buf, k);
        buf.extend_from_slice(&4u32.to_le_bytes());
        buf.extend_from_slice(&v.to_le_bytes());
    };
    let kv_f32 = |buf: &mut Vec<u8>, k: &str, v: f32| {
        put_str(buf, k);
        buf.extend_from_slice(&6u32.to_le_bytes());
        buf.extend_from_slice(&v.to_le_bytes());
    };
    kv_str(&mut kv, "general.architecture", "llama");
    put_str(&mut kv, "tokenizer.ggml.tokens");
    kv.extend_from_slice(&9u32.to_le_bytes());
    kv.extend_from_slice(&8u32.to_le_bytes());
    kv.extend_from_slice(&(PAGED_VOCAB as u64).to_le_bytes());
    for i in 0..PAGED_VOCAB {
        put_str(&mut kv, &format!("t{i}"));
    }
    kv_u32(&mut kv, "llama.embedding_length", PAGED_DIM as u32);
    kv_u32(&mut kv, "llama.feed_forward_length", PAGED_HIDDEN as u32);
    kv_u32(&mut kv, "llama.block_count", 1);
    kv_u32(&mut kv, "llama.attention.head_count", PAGED_HEADS as u32);
    kv_u32(
        &mut kv,
        "llama.attention.head_count_kv",
        PAGED_KV_HEADS as u32,
    );
    kv_u32(&mut kv, "llama.context_length", 32);
    kv_f32(&mut kv, "llama.rope.freq_base", 10_000.0);
    kv_f32(&mut kv, "llama.attention.layer_norm_rms_epsilon", 1e-5);
    kv_u32(&mut kv, "llama.rope.dimension_count", PAGED_HEAD_DIM as u32);
    out.extend_from_slice(&kv);
    for (e, offset) in entries.iter().zip(offsets.iter()) {
        put_str(&mut out, &e.0);
        out.extend_from_slice(&(e.1.len() as u32).to_le_bytes());
        for d in &e.1 {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&e.2.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
    }
    while !out.len().is_multiple_of(32) {
        out.push(0);
    }
    let data_start = out.len();
    for (e, offset) in entries.iter().zip(offsets.iter()) {
        let want = data_start + *offset as usize;
        if out.len() < want {
            out.resize(want, 0);
        }
        out.extend_from_slice(&e.3);
    }
    out
}

fn paged_bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn small_paged_model_path() -> PathBuf {
    std::env::var_os("BMLLM_MODEL_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models"))
        .join("stories15M-q8_0.gguf")
}

#[allow(clippy::too_many_arguments)]
fn run_prepared_matmul(
    adapter: &mut OunpuAndroidAdapter,
    weight: TensorHandle,
    rows: u32,
    cols: u32,
    row_start: u32,
    row_end: u32,
    tokens: u32,
    x: TensorHandle,
    out: TensorHandle,
) -> Result<Submission, BackendError> {
    let op = GraphOp::MatMulPrepared {
        weight,
        weight_ty: DType::Q8_0,
        activation: MatMulActivation::F32,
        rows,
        cols,
        row_start,
        row_end,
        tokens,
        x,
        q8: None,
        out,
    };
    let mut io = EmptyGraphIo;
    adapter.submit_op(&op, &mut io, FallbackPolicy::DISABLED)
}

#[test]
fn prepared_region_matches_whole_tensor_rows_and_accounts_bytes() {
    let full_rows = 32u32;
    let cols = 64u32;
    let row_start = 4u32;
    let row_end = 10u32;
    let region_rows = row_end - row_start;
    let tokens = 3u32;
    let weights = q8_tensor(full_rows, cols, 5);
    let row_bytes = cols / 32 * 34;

    let mut adapter = test_adapter();
    let whole_req = WeightRequest {
        weight_ty: DType::Q8_0,
        activation: MatMulActivation::F32,
        rows: full_rows,
        cols,
        source_len_bytes: weights.len() as u64,
    };
    let whole_bound = adapter.prepared_weight_bytes(&whole_req).unwrap();
    let whole = adapter.prepare_weight(&whole_req, &weights).unwrap();
    assert_eq!(whole.len_bytes, whole_bound);
    assert_eq!(adapter.allocated_bytes(), whole_bound);

    let region_data = &weights
        [(row_start as usize * row_bytes as usize)..(row_end as usize * row_bytes as usize)];
    let region_req = PreparedRegionRequest {
        weight_ty: DType::Q8_0,
        activation: MatMulActivation::F32,
        rows: full_rows,
        cols,
        row_start,
        row_end,
        source_len_bytes: region_data.len() as u64,
    };
    let before_prepared_bytes = adapter.prepared_bytes();
    let bound = adapter.prepared_region_bytes(&region_req).unwrap();
    assert_eq!(
        bound,
        expected_prepare_bound(&Operation::matmul_q8_0_f32(
            1,
            cols as usize,
            region_rows as usize
        ))
    );
    assert!(
        bound < whole_bound,
        "region bound must not cover the full tensor"
    );
    assert_eq!(adapter.prepared_bytes(), before_prepared_bytes);

    let before_alloc = adapter.allocated_bytes();
    let before_total = adapter.total_allocated_bytes();
    let before_allocs = adapter.alloc_count();
    let region = adapter
        .prepare_weight_region(&region_req, region_data)
        .unwrap();
    assert_eq!(region.len_bytes, bound);
    assert_eq!(adapter.allocated_bytes(), before_alloc + bound);
    assert_eq!(adapter.total_allocated_bytes(), before_total + bound);
    assert_eq!(adapter.alloc_count(), before_allocs + 1);
    if matches!(test_config().backend, OunpuBackend::Cpu) {
        assert_eq!(
            adapter.prepared_bytes() as u64,
            before_prepared_bytes as u64 + bound
        );
    } else {
        let after_prepared = adapter.prepared_bytes() as u64;
        assert!(after_prepared > before_prepared_bytes as u64);
        assert!(after_prepared <= before_prepared_bytes as u64 + bound);
    }

    let x_vals = gen_f32(17, (tokens * cols) as usize);
    let x_bytes: Vec<u8> = x_vals.iter().flat_map(|v| v.to_le_bytes()).collect();
    let x = adapter
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: x_bytes.len() as u64,
            alignment: Alignment::F32,
        })
        .unwrap();
    let whole_out = adapter
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: u64::from(tokens * full_rows * 4),
            alignment: Alignment::F32,
        })
        .unwrap();
    let region_out = adapter
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: u64::from(tokens * region_rows * 4),
            alignment: Alignment::F32,
        })
        .unwrap();
    adapter.write(x, 0, &x_bytes).unwrap();

    let whole_sub = run_prepared_matmul(
        &mut adapter,
        whole,
        full_rows,
        cols,
        0,
        full_rows,
        tokens,
        x,
        whole_out,
    )
    .unwrap();
    adapter.wait(whole_sub.fence, Timeout::ZERO).unwrap();
    let region_sub = run_prepared_matmul(
        &mut adapter,
        region,
        region_rows,
        cols,
        0,
        region_rows,
        tokens,
        x,
        region_out,
    )
    .unwrap();
    adapter.wait(region_sub.fence, Timeout::ZERO).unwrap();

    let mut whole_bytes = vec![0u8; (tokens * full_rows * 4) as usize];
    adapter.read(whole_out, 0, &mut whole_bytes).unwrap();
    let mut region_bytes = vec![0u8; (tokens * region_rows * 4) as usize];
    adapter.read(region_out, 0, &mut region_bytes).unwrap();
    for token in 0..tokens as usize {
        let whole_row = (token * full_rows as usize + row_start as usize) * 4;
        let region_row = token * region_rows as usize * 4;
        assert_eq!(
            &whole_bytes[whole_row..whole_row + region_rows as usize * 4],
            &region_bytes[region_row..region_row + region_rows as usize * 4],
            "region output must be bit-identical to whole-tensor rows (token {token})"
        );
    }

    // A region handle only executes as its standalone region shape [0, rows).
    assert_eq!(
        run_prepared_matmul(
            &mut adapter,
            region,
            full_rows,
            cols,
            0,
            full_rows,
            tokens,
            x,
            whole_out
        ),
        Err(BackendError::InvalidArgument(
            "weight handle is not a prepared weight for this shape"
        ))
    );
    assert_eq!(
        run_prepared_matmul(
            &mut adapter,
            region,
            region_rows,
            cols,
            1,
            region_rows,
            tokens,
            x,
            region_out
        ),
        Err(BackendError::InvalidArgument(
            "prepared region handle does not match this request"
        ))
    );
    assert_eq!(
        run_prepared_matmul(
            &mut adapter,
            whole,
            region_rows,
            cols,
            0,
            region_rows,
            tokens,
            x,
            region_out
        ),
        Err(BackendError::InvalidArgument(
            "weight handle is not a prepared weight for this shape"
        ))
    );

    adapter.free(region).unwrap();
    assert_eq!(
        adapter.allocated_bytes(),
        before_alloc + x.len_bytes + whole_out.len_bytes + region_out.len_bytes
    );
    adapter.free(whole).unwrap();
    adapter.free(x).unwrap();
    adapter.free(whole_out).unwrap();
    adapter.free(region_out).unwrap();
    assert_eq!(adapter.allocated_bytes(), 0);
    assert_eq!(adapter.prepared_bytes(), 0);
    assert_eq!(adapter.alloc_count(), adapter.free_count());
}

#[test]
fn prepared_region_refusals_are_typed_and_allocate_nothing() {
    let mut adapter = test_adapter();
    let valid = PreparedRegionRequest {
        weight_ty: DType::Q8_0,
        activation: MatMulActivation::F32,
        rows: 32,
        cols: 32,
        row_start: 0,
        row_end: 8,
        source_len_bytes: 8 * 34,
    };
    let before_alloc = adapter.allocated_bytes();
    let before_prepared = adapter.prepared_bytes();
    let before_submissions = adapter.submission_count();
    let before_fences = adapter.retained_fence_count();
    let before_allocs = adapter.alloc_count();
    let before_frees = adapter.free_count();

    let f32_request = PreparedRegionRequest {
        weight_ty: DType::F32,
        source_len_bytes: 8 * 32 * 4,
        ..valid
    };
    let f16_request = PreparedRegionRequest {
        weight_ty: DType::F16,
        source_len_bytes: 8 * 32 * 2,
        ..valid
    };
    for request in [f32_request, f16_request] {
        let expected = BackendError::UnsupportedDType(request.weight_ty);
        assert_eq!(adapter.prepared_region_bytes(&request), Err(expected));
        assert_eq!(
            adapter.prepare_weight_region(&request, &vec![0u8; request.source_len_bytes as usize]),
            Err(expected)
        );
    }
    for bad in [
        PreparedRegionRequest { cols: 33, ..valid },
        PreparedRegionRequest { rows: 0, ..valid },
        PreparedRegionRequest { cols: 0, ..valid },
        PreparedRegionRequest {
            row_start: 8,
            row_end: 4,
            ..valid
        },
        PreparedRegionRequest {
            row_start: 32,
            row_end: 33,
            ..valid
        },
        PreparedRegionRequest {
            source_len_bytes: 7 * 34,
            ..valid
        },
    ] {
        assert!(matches!(
            adapter.prepared_region_bytes(&bad),
            Err(BackendError::InvalidArgument(_)) | Err(BackendError::ExceedsLimit { .. })
        ));
        assert!(matches!(
            adapter.prepare_weight_region(&bad, &vec![0u8; valid.source_len_bytes as usize]),
            Err(BackendError::InvalidArgument(_)) | Err(BackendError::ExceedsLimit { .. })
        ));
    }
    assert_eq!(
        adapter.prepare_weight_region(&valid, &vec![0u8; valid.source_len_bytes as usize - 1]),
        Err(BackendError::InvalidArgument(
            "region weight data length does not match request"
        ))
    );
    assert_eq!(adapter.allocated_bytes(), before_alloc);
    assert_eq!(adapter.prepared_bytes(), before_prepared);
    assert_eq!(adapter.submission_count(), before_submissions);
    assert_eq!(adapter.retained_fence_count(), before_fences);
    assert_eq!(adapter.alloc_count(), before_allocs);
    assert_eq!(adapter.free_count(), before_frees);
}

#[test]
fn paged_session_with_real_adapter_matches_resident_accelerated_bits_and_cleans_up() {
    let bytes = build_paged_llama(true);
    let session_opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: 16,
        max_bytes: u64::MAX,
    };
    let prompt = [1u32, 2, 3];
    let next = 4u32;

    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let resident_model = Model::load(&gguf).unwrap();
    let mut resident = Session::new(&resident_model, session_opts).unwrap();
    let resident_report = resident
        .attach_accelerator(
            Box::new(test_adapter()),
            q8_accel_config(FallbackPolicy::DISABLED),
            Box::new(LedgerBridge {
                ledger: Rc::new(RefCell::new(MemoryLedger::new())),
            }),
        )
        .unwrap();
    assert!(resident_report.prepared_weights > 0);
    resident
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let resident_prefill = paged_bits(resident.logits());
    resident
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let resident_decode = paged_bits(resident.logits());

    let mut provider = open_paged_provider(&bytes);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Arc::new(Mutex::new(Control::default()));
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let mut session = Session::new(&model, session_opts).unwrap();
    let report = session
        .attach_accelerator(
            Box::new(TestBackend::new(test_adapter(), Arc::clone(&control))),
            q8_accel_config(FallbackPolicy::DISABLED),
            Box::new(LedgerBridge {
                ledger: Rc::clone(&ledger),
            }),
        )
        .unwrap();
    assert_eq!(report.prepared_weights, 0);
    assert_eq!(report.fallback_reason, None);
    assert_eq!(report.prefill_mode, PlacementMode::ExplicitAttached);
    assert_eq!(report.decode_mode, PlacementMode::ExplicitAttached);
    assert!(report.total_charged_bytes > 0);

    session
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(paged_bits(session.logits()), resident_prefill);
    session
        .decode_paged(next, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(paged_bits(session.logits()), resident_decode);
    assert!(session.backend_execution_report().matmul_ops_per_backend[1] > 0);
    assert!(resident.backend_execution_report().matmul_ops_per_backend[1] > 0);
    assert_eq!(session.fallback_counts().total(), 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    {
        let ctl = control.lock().unwrap();
        assert!(ctl.prepared_regions > 0);
        assert!(ctl.allocations > 0);
    }

    assert_eq!(
        session.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );
    assert_eq!(session.accelerator_memory(), 0);
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);
    {
        let ctl = control.lock().unwrap();
        assert_eq!(ctl.live_bytes, 0);
        assert_eq!(ctl.frees, ctl.allocations);
    }
}

#[test]
fn paged_provider_strict_memory_budget_forces_eviction_with_real_adapter() {
    let bytes = build_paged_llama(true);
    let session_opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: 16,
        max_bytes: u64::MAX,
    };
    let prompt = [1u32, 2, 3];
    let mut provider = open_paged_provider_with(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Arc::new(Mutex::new(Control::default()));
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let mut session = Session::new(&model, session_opts).unwrap();
    let report = session
        .attach_accelerator(
            Box::new(TestBackend::new(test_adapter(), Arc::clone(&control))),
            q8_accel_config(FallbackPolicy::DISABLED),
            Box::new(LedgerBridge {
                ledger: Rc::clone(&ledger),
            }),
        )
        .unwrap();
    assert_eq!(report.fallback_reason, None);
    session
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    session
        .decode_paged(4, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    let stats = provider.stats();
    assert!(
        stats.evictions > 0,
        "strict provider budget must force eviction"
    );
    assert_eq!(stats.pinned_bytes, 0);
    assert!(session.backend_execution_report().matmul_ops_per_backend[1] > 0);
    assert_eq!(session.fallback_counts().total(), 0);
    assert_eq!(
        session.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );
    assert_eq!(session.accelerator_memory(), 0);
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);
    let ctl = control.lock().unwrap();
    assert_eq!(ctl.live_bytes, 0);
    assert_eq!(ctl.frees, ctl.allocations);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "real-model test: run with --release")]
fn real_model_resident_and_paged_sessions_produce_identical_tokens() {
    let path = small_paged_model_path();
    if !require_model(&path) {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let session_opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: 64,
        max_bytes: u64::MAX,
    };
    let prompt = [1u32, 2, 3];
    let steps = 4usize;

    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let resident_model = Model::load(&gguf).unwrap();
    let resident_ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let mut resident = Session::new(&resident_model, session_opts).unwrap();
    let resident_report = resident
        .attach_accelerator(
            Box::new(test_adapter()),
            q8_accel_config(FallbackPolicy::DISABLED),
            Box::new(LedgerBridge {
                ledger: Rc::clone(&resident_ledger),
            }),
        )
        .unwrap();
    assert_eq!(resident_report.fallback_reason, None);
    assert!(resident_report.prepared_weights > 0);
    resident
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let mut resident_logits = Vec::new();
    let mut resident_tokens = Vec::new();
    for step in 0..steps {
        resident_logits.push(paged_bits(resident.logits()));
        let token = argmax(resident.logits());
        resident_tokens.push(token);
        if step + 1 < steps {
            resident
                .decode(token, &Scalar, &InlinePool, &mut NoHook)
                .unwrap();
        }
    }

    let mut provider = open_paged_provider_with(&bytes, 4 * 1024 * 1024, 2 * 1024 * 1024);
    let paged_model = Model::load_paged(&mut provider).unwrap();
    let control = Arc::new(Mutex::new(Control::default()));
    let paged_ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let mut paged = Session::new(&paged_model, session_opts).unwrap();
    let paged_report = paged
        .attach_accelerator(
            Box::new(TestBackend::new(test_adapter(), Arc::clone(&control))),
            q8_accel_config(FallbackPolicy::DISABLED),
            Box::new(LedgerBridge {
                ledger: Rc::clone(&paged_ledger),
            }),
        )
        .unwrap();
    assert_eq!(paged_report.prepared_weights, 0);
    assert_eq!(paged_report.fallback_reason, None);
    assert_eq!(paged_report.prefill_mode, PlacementMode::ExplicitAttached);
    assert_eq!(paged_report.decode_mode, PlacementMode::ExplicitAttached);
    paged
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    let mut paged_tokens = Vec::new();
    for (step, resident_logit) in resident_logits.iter().enumerate() {
        assert_eq!(paged_bits(paged.logits()), *resident_logit);
        let token = argmax(paged.logits());
        paged_tokens.push(token);
        if step + 1 < steps {
            paged
                .decode_paged(token, &Scalar, &InlinePool, &mut NoHook, &mut provider)
                .unwrap();
        }
    }
    assert_eq!(paged_tokens, resident_tokens);
    assert_eq!(paged.fallback_counts().total(), 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    std::println!(
        "real resident vs paged tokens={resident_tokens:?} paged={paged_tokens:?} provider_evictions={}",
        provider.stats().evictions
    );
    assert_eq!(
        paged.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );
    assert_eq!(paged.accelerator_memory(), 0);
    assert_eq!(
        paged_ledger.borrow().category(MemCategory::BackendBuffers),
        0
    );
    assert_eq!(
        resident.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );
    assert_eq!(resident.accelerator_memory(), 0);
    assert_eq!(
        resident_ledger
            .borrow()
            .category(MemCategory::BackendBuffers),
        0
    );
    let ctl = control.lock().unwrap();
    assert_eq!(ctl.live_bytes, 0);
    assert_eq!(ctl.frees, ctl.allocations);
}
