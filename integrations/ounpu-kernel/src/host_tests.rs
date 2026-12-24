//! Host tests for the OUNPU CPU-kernel adapter (K1). No hardware is touched.

extern crate std;

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use backend_api::{
    AcceleratorBackend, Alignment, AttentionFn, AxpyFn, BackendError, BufferRequest, DType,
    DeltaNetFn, DeviceClass, F32PairFn, F32UnaryFn, FallbackPolicy, FenceId, FenceState, GraphIo,
    GraphOp, MatMulActivation, MatMulFn, OpKind, PreparedRegionRequest, QuantizeFn, Submission,
    TensorHandle, TensorId, Timeout, WeightRequest,
};
use backend_scalar::Scalar;
use compute::{Backend, GgmlType, WeightMatrix};
use inference_core::memory::BackendMemory;
use inference_core::{
    AcceleratorConfig, AcceleratorDetachOutcome, KvType, Model, NoHook, PlacementMode, Session,
    SessionOptions,
};
use model_format::{Gguf, Limits};
use ounpu_core::float::check_matmul;
use ounpu_core::platform_services::TaskPool;
use ounpu_core::Operation;
use ounpu_cpu_kernels::gemm;
use paged_weights::{CacheConfig, HeaderLimits, PagedWeights, ShardStore};
use platform_api::{InlinePool, WorkerPool};
use storage_api::StorageError;

#[cfg(target_arch = "aarch64")]
use platform_api::CpuFeatures;

use crate::{
    OunpuCpuBackend, OunpuCpuConfig, Provenance, SerialTaskPool, WorkerPoolTaskPool, BACKEND_NAME,
    FENCE_LOG_CAPACITY, KERNEL_MATMUL_F32_PREPARED,
};

/// Multi-threaded test double implementing baremetal.llm's `WorkerPool`.
#[derive(Debug)]
struct TestWorkerPool {
    workers: usize,
}

impl TestWorkerPool {
    fn new(workers: usize) -> Self {
        Self {
            workers: workers.max(1),
        }
    }
}

impl WorkerPool for TestWorkerPool {
    fn workers(&self) -> usize {
        self.workers
    }

    fn run(&self, n_tasks: usize, f: &(dyn Fn(usize) + Sync)) {
        let lanes = self.workers.min(n_tasks).max(1);
        if lanes <= 1 {
            for i in 0..n_tasks {
                f(i);
            }
            return;
        }
        let next = AtomicUsize::new(0);
        thread::scope(|scope| {
            for _ in 0..lanes {
                scope.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= n_tasks {
                        break;
                    }
                    f(i);
                });
            }
        });
    }
}

struct EmptyGraphIo;

impl GraphIo for EmptyGraphIo {
    fn matvec(
        &mut self,
        weight: TensorId,
        _x: TensorId,
        _q8: Option<TensorId>,
        _out: TensorId,
        _f: &mut MatMulFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::MissingTensor(weight))
    }

    fn matmul(
        &mut self,
        weight: TensorId,
        _x: TensorId,
        _q8: Option<TensorId>,
        _out: TensorId,
        _f: &mut MatMulFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::MissingTensor(weight))
    }

    fn quantize_row_q8_0(
        &mut self,
        x: TensorId,
        _out: TensorId,
        _f: &mut QuantizeFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::MissingTensor(x))
    }

    fn quantize_row_q8_k(
        &mut self,
        x: TensorId,
        _out: TensorId,
        _f: &mut QuantizeFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::MissingTensor(x))
    }

    fn rmsnorm(
        &mut self,
        x: TensorId,
        _weight: TensorId,
        _out: TensorId,
        _f: &mut F32PairFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::MissingTensor(x))
    }

    fn softmax(
        &mut self,
        x: TensorId,
        _out: TensorId,
        _f: &mut F32UnaryFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::MissingTensor(x))
    }

    fn dot(
        &mut self,
        a: TensorId,
        _b: TensorId,
        _out: TensorId,
        _f: &mut F32PairFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::MissingTensor(a))
    }

    fn axpy(
        &mut self,
        _alpha: f32,
        x: TensorId,
        _y: TensorId,
        _out: TensorId,
        _f: &mut AxpyFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::MissingTensor(x))
    }

    fn silu_mul(
        &mut self,
        gate: TensorId,
        _up: TensorId,
        _out: TensorId,
        _f: &mut F32PairFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::MissingTensor(gate))
    }

    #[allow(clippy::too_many_arguments)]
    fn delta_net_step(
        &mut self,
        state: TensorId,
        _q: TensorId,
        _k: TensorId,
        _v: TensorId,
        _beta: f32,
        _gate: f32,
        _delta: TensorId,
        _out: TensorId,
        _f: &mut DeltaNetFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::MissingTensor(state))
    }

    #[allow(clippy::too_many_arguments)]
    fn attention_head(
        &mut self,
        q: TensorId,
        _k: TensorId,
        _v: TensorId,
        _scores: TensorId,
        _out: TensorId,
        _kv_len: usize,
        _head_dim: usize,
        _scale: f32,
        _f: &mut AttentionFn<'_>,
    ) -> Result<(), BackendError> {
        Err(BackendError::MissingTensor(q))
    }
}

fn xorshift_f32s(seed: u64, len: usize) -> Vec<f32> {
    let mut s = seed | 1;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        // Full-mantissa pseudo-random f32 in [-1, 1): unlike i8/32 values,
        // products and sums are generally not exactly representable.
        let unit = ((s >> 11) as f64) / 9_007_199_254_740_992.0;
        out.push((unit * 2.0 - 1.0) as f32);
    }
    out
}

fn f32_to_bytes(vals: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vals.len() * 4);
    for &v in vals {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn transpose_f32_bytes(rows: usize, cols: usize, src: &[u8]) -> Vec<u8> {
    assert_eq!(src.len(), rows * cols * 4);
    let mut out = vec![0u8; rows * cols * 4];
    for r in 0..rows {
        for c in 0..cols {
            let si = (r * cols + c) * 4;
            let di = (c * rows + r) * 4;
            out[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    out
}

fn diff_stats(got: &[u8], want: &[u8]) -> (f32, usize) {
    assert_eq!(got.len(), want.len());
    let mut max_abs = 0f32;
    let mut non_bit_equal = 0usize;
    for (g, w) in got.chunks_exact(4).zip(want.chunks_exact(4)) {
        if g != w {
            non_bit_equal += 1;
        }
        let gv = f32::from_le_bytes([g[0], g[1], g[2], g[3]]);
        let wv = f32::from_le_bytes([w[0], w[1], w[2], w[3]]);
        let d = (gv - wv).abs();
        if d > max_abs {
            max_abs = d;
        }
    }
    (max_abs, non_bit_equal)
}

fn allocate_and_write<B: AcceleratorBackend>(
    backend: &mut B,
    dtype: DType,
    alignment: Alignment,
    bytes: &[u8],
) -> TensorHandle {
    let handle = backend
        .allocate(BufferRequest {
            dtype,
            len_bytes: bytes.len() as u64,
            alignment,
        })
        .unwrap();
    backend.write(handle, 0, bytes).unwrap();
    handle
}

fn prepare_weight<B: AcceleratorBackend>(
    backend: &mut B,
    rows: u32,
    cols: u32,
    weight: &[u8],
) -> TensorHandle {
    let request = WeightRequest {
        weight_ty: DType::F32,
        activation: MatMulActivation::F32,
        rows,
        cols,
        source_len_bytes: weight.len() as u64,
    };
    backend.prepare_weight(&request, weight).unwrap()
}

#[allow(clippy::too_many_arguments)]
fn submit_matmul<B: AcceleratorBackend>(
    backend: &mut B,
    weight: TensorHandle,
    rows: u32,
    cols: u32,
    row_start: u32,
    row_end: u32,
    tokens: u32,
    x: TensorHandle,
    out: TensorHandle,
) -> Submission {
    let op = GraphOp::MatMulPrepared {
        weight,
        weight_ty: DType::F32,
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
    let submission = backend
        .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
        .unwrap();
    assert_eq!(submission.report.backend_ops, 1);
    assert_eq!(submission.report.fallback_ops, 0);
    assert!(!submission.report.numerical_change);
    // Allocation-free adapter reports carry no disposition Vec.
    assert!(submission.report.dispositions.is_empty());
    backend.wait(submission.fence, Timeout::ZERO).unwrap();
    assert_eq!(
        backend.poll(submission.fence).unwrap(),
        FenceState::Complete
    );
    submission
}

#[allow(clippy::too_many_arguments)]
fn matmul_op(
    weight: TensorHandle,
    weight_ty: DType,
    activation: MatMulActivation,
    rows: u32,
    cols: u32,
    row_start: u32,
    row_end: u32,
    tokens: u32,
    x: TensorHandle,
    q8: Option<TensorHandle>,
    out: TensorHandle,
) -> GraphOp {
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
    }
}

fn read_bytes<B: AcceleratorBackend>(backend: &B, handle: TensorHandle, len: usize) -> Vec<u8> {
    let mut out = vec![0u8; len];
    backend.read(handle, 0, &mut out).unwrap();
    out
}

fn expect_submit_err<P: TaskPool>(backend: &mut OunpuCpuBackend<P>, op: GraphOp) -> BackendError {
    let mut io = EmptyGraphIo;
    backend
        .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
        .unwrap_err()
}

fn execute_and_collect<P: TaskPool>(
    backend: &mut OunpuCpuBackend<P>,
    rows: u32,
    cols: u32,
    tokens: u32,
    weight: &[u8],
    x_bytes: &[u8],
) -> (Vec<u8>, Vec<u8>, u64) {
    let request = WeightRequest {
        weight_ty: DType::F32,
        activation: MatMulActivation::F32,
        rows,
        cols,
        source_len_bytes: weight.len() as u64,
    };
    let bound = backend.prepared_weight_bytes(&request).unwrap();
    let w = backend.prepare_weight(&request, weight).unwrap();
    assert_eq!(w.len_bytes, bound);
    let packed = read_bytes(backend, w, bound as usize);
    let x = allocate_and_write(backend, DType::F32, Alignment::F32, x_bytes);
    let out_len = tokens as usize * rows as usize * 4;
    let out = backend
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: out_len as u64,
            alignment: Alignment::F32,
        })
        .unwrap();
    submit_matmul(backend, w, rows, cols, 0, rows, tokens, x, out);
    let out_bytes = read_bytes(backend, out, out_len);
    backend.free(out).unwrap();
    backend.free(x).unwrap();
    backend.free(w).unwrap();
    assert_eq!(backend.allocated_bytes(), 0);
    (packed, out_bytes, bound)
}

fn fence_test_backend() -> (
    OunpuCpuBackend<SerialTaskPool>,
    TensorHandle,
    TensorHandle,
    TensorHandle,
    GraphOp,
    usize,
) {
    let mut backend = OunpuCpuBackend::new(SerialTaskPool);
    let rows = 8u32;
    let cols = 8u32;
    let tokens = 1u32;
    let weight_bytes = f32_to_bytes(&xorshift_f32s(0x5101, (rows * cols) as usize));
    let weight = prepare_weight(&mut backend, rows, cols, &weight_bytes);
    let x = allocate_and_write(
        &mut backend,
        DType::F32,
        Alignment::F32,
        &vec![0u8; tokens as usize * cols as usize * 4],
    );
    let out_len = (tokens * rows) as usize * 4;
    let out = backend
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: out_len as u64,
            alignment: Alignment::F32,
        })
        .unwrap();
    let op = matmul_op(
        weight,
        DType::F32,
        MatMulActivation::F32,
        rows,
        cols,
        0,
        rows,
        tokens,
        x,
        None,
        out,
    );
    (backend, weight, x, out, op, out_len)
}

#[test]
fn fence_log_refuses_when_full_without_evicting_unreleased() {
    let (mut backend, weight, x, out, op, out_len) = fence_test_backend();
    assert_eq!(backend.device_class(), DeviceClass::Cpu);
    assert_eq!(
        backend.quarantine(),
        Err(BackendError::UnsupportedCapability(
            "adapter quarantine not supported"
        ))
    );

    let mut io = EmptyGraphIo;
    let mut fences = Vec::with_capacity(FENCE_LOG_CAPACITY);
    for _ in 0..FENCE_LOG_CAPACITY {
        let submission = backend
            .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
            .unwrap();
        fences.push(submission.fence);
    }
    assert_eq!(backend.retained_fence_count(), FENCE_LOG_CAPACITY);
    assert!(fences.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert_eq!(backend.submission_count(), FENCE_LOG_CAPACITY as u32);

    let oldest = fences[0];
    let middle = fences[FENCE_LOG_CAPACITY / 2];
    let other = fences[FENCE_LOG_CAPACITY - 2];
    let last = *fences.last().unwrap();
    let never = FenceId(last.0 + 1);
    assert_eq!(backend.poll(oldest), Ok(FenceState::Complete));
    assert_eq!(backend.poll(never), Err(BackendError::InvalidFence(never)));
    assert_eq!(
        backend.wait(never, Timeout::ZERO),
        Err(BackendError::InvalidFence(never))
    );
    assert_eq!(
        backend.poll(FenceId(0)),
        Err(BackendError::InvalidFence(FenceId(0)))
    );
    assert_eq!(
        backend.wait(FenceId(0), Timeout::ZERO),
        Err(BackendError::InvalidFence(FenceId(0)))
    );

    let sentinel = vec![0xA5u8; out_len];
    backend.write(out, 0, &sentinel).unwrap();
    assert_eq!(
        backend
            .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
            .unwrap_err(),
        BackendError::AdmissionRefused
    );
    assert_eq!(backend.retained_fence_count(), FENCE_LOG_CAPACITY);
    assert_eq!(backend.submission_count(), FENCE_LOG_CAPACITY as u32);
    assert_eq!(read_bytes(&backend, out, out_len), sentinel);
    assert_eq!(backend.poll(oldest), Ok(FenceState::Complete));
    backend.wait(oldest, Timeout::ZERO).unwrap();

    backend.release_fence(middle).unwrap();
    assert_eq!(
        backend.poll(middle),
        Err(BackendError::InvalidFence(middle))
    );
    assert_eq!(
        backend.wait(middle, Timeout::ZERO),
        Err(BackendError::InvalidFence(middle))
    );
    assert_eq!(
        backend.release_fence(middle),
        Err(BackendError::InvalidFence(middle))
    );
    assert_eq!(backend.poll(other), Ok(FenceState::Complete));
    assert_eq!(backend.retained_fence_count(), FENCE_LOG_CAPACITY - 1);

    let next = backend
        .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
        .unwrap();
    assert!(
        next.fence.0 > last.0,
        "fence ids must never be reused after release"
    );
    assert_eq!(backend.poll(next.fence), Ok(FenceState::Complete));
    assert_eq!(backend.retained_fence_count(), FENCE_LOG_CAPACITY);
    assert_eq!(backend.poll(oldest), Ok(FenceState::Complete));
    backend.free(out).unwrap();
    backend.free(x).unwrap();
    backend.free(weight).unwrap();
    assert_eq!(backend.allocated_bytes(), 0);
}

#[test]
fn fence_counter_exhaustion_refuses_before_execution() {
    let (mut backend, weight, x, out, op, out_len) = fence_test_backend();
    let mut io = EmptyGraphIo;
    let sentinel = vec![0x5Au8; out_len];
    backend.write(out, 0, &sentinel).unwrap();
    backend.force_next_fence(u32::MAX);
    assert_eq!(
        backend
            .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
            .unwrap_err(),
        BackendError::Device("fence counter exhausted")
    );
    assert_eq!(backend.submission_count(), u32::MAX);
    assert_eq!(backend.retained_fence_count(), 0);
    assert_eq!(read_bytes(&backend, out, out_len), sentinel);
    assert_eq!(
        backend.poll(FenceId(u32::MAX)),
        Err(BackendError::InvalidFence(FenceId(u32::MAX)))
    );

    backend.force_next_fence(u32::MAX - 1);
    let last = backend
        .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
        .unwrap();
    assert_eq!(last.fence, FenceId(u32::MAX));
    assert_eq!(backend.poll(last.fence), Ok(FenceState::Complete));
    assert_eq!(backend.retained_fence_count(), 1);
    backend.write(out, 0, &sentinel).unwrap();
    assert_eq!(
        backend
            .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
            .unwrap_err(),
        BackendError::Device("fence counter exhausted")
    );
    assert_eq!(backend.submission_count(), u32::MAX);
    assert_eq!(backend.retained_fence_count(), 1);
    assert_eq!(read_bytes(&backend, out, out_len), sentinel);
    assert_eq!(backend.poll(last.fence), Ok(FenceState::Complete));
    backend.free(out).unwrap();
    backend.free(x).unwrap();
    backend.free(weight).unwrap();
    assert_eq!(backend.allocated_bytes(), 0);
}

#[test]
fn prepared_bound_matches_bytes_allocated() {
    let pool = SerialTaskPool;
    for &(rows, cols) in &[(13u32, 64u32), (16u32, 64u32)] {
        let mut backend = OunpuCpuBackend::new(pool);
        let weight = f32_to_bytes(&xorshift_f32s(
            0x1000 + u64::from(rows),
            rows as usize * cols as usize,
        ));
        let request = WeightRequest {
            weight_ty: DType::F32,
            activation: MatMulActivation::F32,
            rows,
            cols,
            source_len_bytes: weight.len() as u64,
        };
        let op = Operation::MatMulF32 {
            m: 1,
            k: cols as usize,
            n: rows as usize,
        };
        let expected_bound = gemm::fp_prepare_bound(&op).unwrap() as u64;
        assert_eq!(
            expected_bound,
            gemm::packed_len(cols as usize, rows as usize, false) as u64
        );
        assert_eq!(backend.allocated_bytes(), 0);
        assert_eq!(
            backend.prepared_weight_bytes(&request).unwrap(),
            expected_bound
        );
        assert_eq!(
            backend.allocated_bytes(),
            0,
            "bound query must not allocate"
        );
        assert_eq!(backend.alloc_count(), 0);
        let handle = backend.prepare_weight(&request, &weight).unwrap();
        assert_eq!(handle.len_bytes, expected_bound);
        assert_eq!(backend.allocated_bytes(), expected_bound);
        assert_eq!(backend.total_allocated_bytes(), expected_bound);
        assert_eq!(backend.alloc_count(), 1);
        assert_eq!(backend.capabilities().name, BACKEND_NAME);
        assert_eq!(backend.provenance(), Provenance::matmul_f32());
        assert_eq!(backend.provenance().kernel_id, KERNEL_MATMUL_F32_PREPARED);
        assert_eq!(backend.prepare_provenance(), Provenance::prepare_weights());
        let packed = read_bytes(&backend, handle, expected_bound as usize);
        assert_eq!(packed.len() as u64, expected_bound);
        backend.free(handle).unwrap();
        assert_eq!(backend.allocated_bytes(), 0);
        assert_eq!(backend.free_count(), 1);
    }
}

#[test]
fn matmul_prepared_matches_baremetal_f32_within_ounpu_tolerance() {
    let (tokens, cols, rows) = (16usize, 512usize, 512usize);
    let weight_bytes = f32_to_bytes(&xorshift_f32s(0x2001, rows * cols));
    let x_f32 = xorshift_f32s(0x2002, tokens * cols);
    let x_bytes = f32_to_bytes(&x_f32);
    let b_transposed = transpose_f32_bytes(rows, cols, &weight_bytes);
    let scratch = vec![0u8; tokens * rows * 4].into_boxed_slice();
    let mut backend =
        OunpuCpuBackend::with_scratch(SerialTaskPool, OunpuCpuConfig::default(), scratch);
    let request = WeightRequest {
        weight_ty: DType::F32,
        activation: MatMulActivation::F32,
        rows: rows as u32,
        cols: cols as u32,
        source_len_bytes: weight_bytes.len() as u64,
    };
    let weight_handle = backend.prepare_weight(&request, &weight_bytes).unwrap();
    let x_handle = allocate_and_write(&mut backend, DType::F32, Alignment::F32, &x_bytes);
    let out_len = tokens * rows * 4;
    let out_handle = backend
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: out_len as u64,
            alignment: Alignment::F32,
        })
        .unwrap();
    submit_matmul(
        &mut backend,
        weight_handle,
        rows as u32,
        cols as u32,
        0,
        rows as u32,
        tokens as u32,
        x_handle,
        out_handle,
    );
    let got_bytes = read_bytes(&backend, out_handle, out_len);
    let op = Operation::MatMulF32 {
        m: tokens,
        k: cols,
        n: rows,
    };
    let got_check = check_matmul(&op, &x_bytes, &b_transposed, &got_bytes).unwrap();
    assert!(got_check.max_tol_ratio <= 1.0);
    assert_eq!(got_check.unspecified, 0);

    let scalar = Scalar;
    let weights = WeightMatrix::new(GgmlType::F32, rows, cols, &weight_bytes).unwrap();
    let mut bare_out = vec![0f32; tokens * rows];
    scalar.matmul(&weights, &x_f32, None, None, tokens, 0..rows, &mut bare_out);
    let bare_bytes = f32_to_bytes(&bare_out);
    let bare_check = check_matmul(&op, &x_bytes, &b_transposed, &bare_bytes).unwrap();
    assert!(bare_check.max_tol_ratio <= 1.0);
    let (max_abs_diff, non_bit_equal) = diff_stats(&got_bytes, &bare_bytes);
    std::println!(
        "K1 tolerance vs backend-scalar (16x512x512): max_abs_diff={max_abs_diff:e} non_bit_equal={non_bit_equal}/{} got_max_abs_err={:e} bare_max_abs_err={:e}",
        tokens * rows,
        got_check.max_abs_err,
        bare_check.max_abs_err
    );
    assert!(max_abs_diff.is_finite());

    #[cfg(target_arch = "aarch64")]
    {
        let neon = backend_aarch64::Aarch64::new(CpuFeatures {
            neon: true,
            ..CpuFeatures::default()
        });
        let mut neon_out = vec![0f32; tokens * rows];
        neon.matmul(&weights, &x_f32, None, None, tokens, 0..rows, &mut neon_out);
        let neon_bytes = f32_to_bytes(&neon_out);
        let neon_check = check_matmul(&op, &x_bytes, &b_transposed, &neon_bytes).unwrap();
        assert!(neon_check.max_tol_ratio <= 1.0);
        let (neon_diff, neon_non_equal) = diff_stats(&got_bytes, &neon_bytes);
        std::println!(
            "K1 tolerance vs backend-aarch64 ({}) (16x512x512): max_abs_diff={neon_diff:e} non_bit_equal={neon_non_equal}/{} neon_max_abs_err={:e}",
            neon.name(),
            tokens * rows,
            neon_check.max_abs_err
        );
        assert!(neon_diff.is_finite());
    }

    // Row-range slice must equal the corresponding rows of the full result.
    let (row_start, row_end) = (100usize, 356usize);
    let row_count = row_end - row_start;
    let slice_len = tokens * row_count * 4;
    let slice_handle = backend
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: slice_len as u64,
            alignment: Alignment::F32,
        })
        .unwrap();
    submit_matmul(
        &mut backend,
        weight_handle,
        rows as u32,
        cols as u32,
        row_start as u32,
        row_end as u32,
        tokens as u32,
        x_handle,
        slice_handle,
    );
    let slice_bytes = read_bytes(&backend, slice_handle, slice_len);
    for token in 0..tokens {
        let full_base = (token * rows + row_start) * 4;
        let slice_base = token * row_count * 4;
        assert_eq!(
            &got_bytes[full_base..full_base + row_count * 4],
            &slice_bytes[slice_base..slice_base + row_count * 4]
        );
    }
    let mut bare_slice = vec![0f32; tokens * row_count];
    scalar.matmul(
        &weights,
        &x_f32,
        None,
        None,
        tokens,
        row_start..row_end,
        &mut bare_slice,
    );
    let bare_slice_bytes = f32_to_bytes(&bare_slice);
    let (slice_diff, slice_non_equal) = diff_stats(&slice_bytes, &bare_slice_bytes);
    std::println!(
        "K1 row range {row_start}..{row_end} vs backend-scalar: max_abs_diff={slice_diff:e} non_bit_equal={slice_non_equal}/{}",
        tokens * row_count
    );
    assert!(slice_diff.is_finite());

    backend.free(slice_handle).unwrap();
    backend.free(out_handle).unwrap();
    backend.free(x_handle).unwrap();
    backend.free(weight_handle).unwrap();
    assert_eq!(backend.allocated_bytes(), 0);
}

#[test]
fn serial_and_worker_pool_are_bit_identical() {
    let (tokens, cols, rows) = (64usize, 1536usize, 384usize);
    assert!(rows * cols * 4 >= 1 << 21);
    assert!(tokens * cols * rows >= 1 << 24);
    let weight_bytes = f32_to_bytes(&xorshift_f32s(0x3001, rows * cols));
    let x_bytes = f32_to_bytes(&xorshift_f32s(0x3002, tokens * cols));
    let serial_pool = SerialTaskPool;
    let worker_pool = TestWorkerPool::new(4);
    let wrapped = WorkerPoolTaskPool::new(&worker_pool);
    assert_eq!(serial_pool.workers(), 1);
    assert_eq!(worker_pool.workers(), 4);
    assert_eq!(wrapped.workers(), 4);
    let mut serial_backend = OunpuCpuBackend::new(serial_pool);
    let mut worker_backend = OunpuCpuBackend::new(wrapped);
    assert_eq!(serial_backend.pool_workers(), 1);
    assert_eq!(worker_backend.pool_workers(), 4);
    let (serial_packed, serial_out, serial_bound) = execute_and_collect(
        &mut serial_backend,
        rows as u32,
        cols as u32,
        tokens as u32,
        &weight_bytes,
        &x_bytes,
    );
    let (worker_packed, worker_out, worker_bound) = execute_and_collect(
        &mut worker_backend,
        rows as u32,
        cols as u32,
        tokens as u32,
        &weight_bytes,
        &x_bytes,
    );
    assert_eq!(serial_bound, worker_bound);
    assert_eq!(
        serial_packed, worker_packed,
        "worker pool changed packed weight bytes"
    );
    assert_eq!(
        serial_out, worker_out,
        "worker pool changed matmul output bits"
    );
    std::println!(
        "K1 serial vs worker(4) bit-identical: shape={tokens}x{cols}x{rows} packed_bytes={} output_bytes={}",
        serial_packed.len(),
        serial_out.len()
    );
}

#[test]
fn invalid_shapes_and_contracts_are_rejected() {
    let pool = SerialTaskPool;
    let mut backend = OunpuCpuBackend::new(pool);
    let make_req = |rows: u32, cols: u32, weight_ty: DType, activation: MatMulActivation| {
        let source_len = match weight_ty {
            DType::F32 => u64::from(rows) * u64::from(cols) * 4,
            DType::Q8_0 => u64::from(rows) * u64::from(cols / 32) * 34,
            DType::F16 => u64::from(rows) * u64::from(cols) * 2,
            _ => 0,
        };
        WeightRequest {
            weight_ty,
            activation,
            rows,
            cols,
            source_len_bytes: source_len,
        }
    };

    assert!(matches!(
        backend.prepared_weight_bytes(&make_req(0, 4, DType::F32, MatMulActivation::F32)),
        Err(BackendError::InvalidArgument(_))
    ));
    assert!(matches!(
        backend.prepared_weight_bytes(&make_req(4, 0, DType::F32, MatMulActivation::F32)),
        Err(BackendError::InvalidArgument(_))
    ));
    assert_eq!(
        backend.prepared_weight_bytes(&make_req(4, 4, DType::F16, MatMulActivation::F32)),
        Err(BackendError::UnsupportedDType(DType::F16))
    );
    assert!(matches!(
        backend.prepared_weight_bytes(&make_req(4, 32, DType::Q4_0, MatMulActivation::F32)),
        Err(BackendError::InvalidArgument(_))
    ));
    assert_eq!(
        backend.prepared_weight_bytes(&make_req(4, 32, DType::Q8_0, MatMulActivation::F32)),
        Err(BackendError::UnsupportedDType(DType::Q8_0))
    );
    assert_eq!(
        backend.prepared_weight_bytes(&make_req(
            4,
            32,
            DType::Q8_0,
            MatMulActivation::Q8_0Quantized
        )),
        Err(BackendError::UnsupportedDType(DType::Q8_0))
    );
    assert!(matches!(
        backend.prepared_weight_bytes(&make_req(4, 4, DType::F32, MatMulActivation::Q8_0Quantized)),
        Err(BackendError::InvalidArgument(_))
    ));
    let bad_len = WeightRequest {
        weight_ty: DType::F32,
        activation: MatMulActivation::F32,
        rows: 4,
        cols: 4,
        source_len_bytes: 60,
    };
    assert!(matches!(
        backend.prepared_weight_bytes(&bad_len),
        Err(BackendError::InvalidArgument(_))
    ));
    let good_req = make_req(4, 4, DType::F32, MatMulActivation::F32);
    assert!(matches!(
        backend.prepare_weight(&good_req, &[0u8; 63]),
        Err(BackendError::InvalidArgument(_))
    ));
    assert_eq!(backend.allocated_bytes(), 0);

    // Limits: max_dim, padded prep bound, memory budget.
    let small_dim = OunpuCpuConfig {
        max_dim: 8,
        ..OunpuCpuConfig::default()
    };
    let dim_backend = OunpuCpuBackend::with_config(pool, small_dim);
    assert_eq!(
        dim_backend.prepared_weight_bytes(&make_req(9, 8, DType::F32, MatMulActivation::F32)),
        Err(BackendError::ExceedsLimit {
            requested: 9,
            limit: 8
        })
    );
    let small_bytes = OunpuCpuConfig {
        max_tensor_bytes: 400,
        ..OunpuCpuConfig::default()
    };
    let bytes_backend = OunpuCpuBackend::with_config(pool, small_bytes);
    assert_eq!(
        bytes_backend.prepared_weight_bytes(&make_req(9, 8, DType::F32, MatMulActivation::F32)),
        Err(BackendError::ExceedsLimit {
            requested: 512,
            limit: 400
        })
    );
    let tight_mem = OunpuCpuConfig {
        total_memory_bytes: Some(100),
        ..OunpuCpuConfig::default()
    };
    let mut mem_backend = OunpuCpuBackend::with_config(pool, tight_mem);
    assert_eq!(
        mem_backend.allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: 128,
            alignment: Alignment::BYTE,
        }),
        Err(BackendError::OutOfMemory {
            requested: 128,
            available: 100
        })
    );
    let tiny_mem = OunpuCpuConfig {
        total_memory_bytes: Some(32),
        ..OunpuCpuConfig::default()
    };
    let mut tiny_backend = OunpuCpuBackend::with_config(pool, tiny_mem);
    assert_eq!(
        tiny_backend.prepare_weight(&good_req, &[0u8; 64]),
        Err(BackendError::OutOfMemory {
            requested: 128,
            available: 32
        })
    );
    assert_eq!(tiny_backend.allocated_bytes(), 0);
    assert_eq!(
        backend.allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: 0,
            alignment: Alignment::BYTE,
        }),
        Err(BackendError::InvalidArgument("zero-length buffer"))
    );

    // Valid handles for MatMulPrepared shape checks.
    let rows = 8u32;
    let cols = 8u32;
    let tokens = 2u32;
    let weight_bytes = f32_to_bytes(&xorshift_f32s(0x4001, rows as usize * cols as usize));
    let weight = prepare_weight(&mut backend, rows, cols, &weight_bytes);
    let x_bytes = vec![0u8; tokens as usize * cols as usize * 4];
    let x = allocate_and_write(&mut backend, DType::F32, Alignment::F32, &x_bytes);
    let out_len = tokens as usize * rows as usize * 4;
    let out = backend
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: out_len as u64,
            alignment: Alignment::F32,
        })
        .unwrap();
    let base_op = matmul_op(
        weight,
        DType::F32,
        MatMulActivation::F32,
        rows,
        cols,
        0,
        rows,
        tokens,
        x,
        None,
        out,
    );

    let ok_sub = {
        let mut io = EmptyGraphIo;
        backend
            .submit_op(&base_op, &mut io, FallbackPolicy::DISABLED)
            .unwrap()
    };
    assert_eq!(ok_sub.report.backend_ops, 1);
    assert_eq!(ok_sub.report.fallback_ops, 0);
    assert_eq!(backend.poll(ok_sub.fence).unwrap(), FenceState::Complete);
    backend.wait(ok_sub.fence, Timeout::ZERO).unwrap();

    // Structural invalid cases (validate_graph / op.validate).
    let zero_tokens = matmul_op(
        weight,
        DType::F32,
        MatMulActivation::F32,
        rows,
        cols,
        0,
        rows,
        0,
        x,
        None,
        out,
    );
    assert!(matches!(
        expect_submit_err(&mut backend, zero_tokens),
        BackendError::InvalidArgument(_)
    ));
    let bad_rows = matmul_op(
        weight,
        DType::F32,
        MatMulActivation::F32,
        rows,
        cols,
        2,
        2,
        tokens,
        x,
        None,
        out,
    );
    assert!(matches!(
        expect_submit_err(&mut backend, bad_rows),
        BackendError::InvalidArgument(_)
    ));
    let past_end = matmul_op(
        weight,
        DType::F32,
        MatMulActivation::F32,
        rows,
        cols,
        0,
        rows + 1,
        tokens,
        x,
        None,
        out,
    );
    assert!(matches!(
        expect_submit_err(&mut backend, past_end),
        BackendError::InvalidArgument(_)
    ));
    let with_q8 = matmul_op(
        weight,
        DType::F32,
        MatMulActivation::F32,
        rows,
        cols,
        0,
        rows,
        tokens,
        x,
        Some(out),
        out,
    );
    assert!(matches!(
        expect_submit_err(&mut backend, with_q8),
        BackendError::InvalidArgument(_)
    ));
    let q8_none = matmul_op(
        weight,
        DType::Q8_0,
        MatMulActivation::Q8_0Quantized,
        rows,
        cols,
        0,
        rows,
        tokens,
        x,
        None,
        out,
    );
    assert!(matches!(
        expect_submit_err(&mut backend, q8_none),
        BackendError::InvalidArgument(_)
    ));
    let f16_weight = matmul_op(
        weight,
        DType::F16,
        MatMulActivation::F32,
        rows,
        cols,
        0,
        rows,
        tokens,
        x,
        None,
        out,
    );
    assert_eq!(
        expect_submit_err(&mut backend, f16_weight),
        BackendError::UnsupportedDType(DType::F16)
    );
    let q8_weight = matmul_op(
        weight,
        DType::Q8_0,
        MatMulActivation::F32,
        rows,
        32,
        0,
        rows,
        tokens,
        x,
        None,
        out,
    );
    assert_eq!(
        expect_submit_err(&mut backend, q8_weight),
        BackendError::UnsupportedDType(DType::Q8_0)
    );
    let q8_activation = matmul_op(
        weight,
        DType::Q8_0,
        MatMulActivation::Q8_0Quantized,
        rows,
        32,
        0,
        rows,
        tokens,
        x,
        Some(out),
        out,
    );
    assert_eq!(
        expect_submit_err(&mut backend, q8_activation),
        BackendError::UnsupportedDType(DType::Q8_0)
    );
    let raw_as_weight = matmul_op(
        x,
        DType::F32,
        MatMulActivation::F32,
        rows,
        cols,
        0,
        rows,
        tokens,
        x,
        None,
        out,
    );
    assert!(matches!(
        expect_submit_err(&mut backend, raw_as_weight),
        BackendError::InvalidArgument(_)
    ));
    let other_weight_bytes = f32_to_bytes(&xorshift_f32s(0x4002, 4 * 8));
    let other_weight = prepare_weight(&mut backend, 4, 8, &other_weight_bytes);
    let wrong_shape = matmul_op(
        other_weight,
        DType::F32,
        MatMulActivation::F32,
        rows,
        cols,
        0,
        rows,
        tokens,
        x,
        None,
        out,
    );
    assert!(matches!(
        expect_submit_err(&mut backend, wrong_shape),
        BackendError::InvalidArgument(_)
    ));
    let forged = TensorHandle {
        slot: 9999,
        generation: 1,
        len_bytes: 256,
        alignment: Alignment::BYTE,
    };
    let forged_op = matmul_op(
        forged,
        DType::F32,
        MatMulActivation::F32,
        rows,
        cols,
        0,
        rows,
        tokens,
        x,
        None,
        out,
    );
    assert_eq!(
        expect_submit_err(&mut backend, forged_op),
        BackendError::InvalidHandle
    );
    let tiny_x = backend
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: 60,
            alignment: Alignment::F32,
        })
        .unwrap();
    let short_x_op = matmul_op(
        weight,
        DType::F32,
        MatMulActivation::F32,
        rows,
        cols,
        0,
        rows,
        tokens,
        tiny_x,
        None,
        out,
    );
    assert_eq!(
        expect_submit_err(&mut backend, short_x_op),
        BackendError::ExceedsLimit {
            requested: 64,
            limit: 60
        }
    );
    let tiny_out = backend
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: 56,
            alignment: Alignment::F32,
        })
        .unwrap();
    let short_out_op = matmul_op(
        weight,
        DType::F32,
        MatMulActivation::F32,
        rows,
        cols,
        0,
        rows,
        tokens,
        x,
        None,
        tiny_out,
    );
    assert_eq!(
        expect_submit_err(&mut backend, short_out_op),
        BackendError::ExceedsLimit {
            requested: 64,
            limit: 56
        }
    );
    let unsupported = GraphOp::RmsNorm {
        x: TensorId(0),
        weight: TensorId(1),
        out: TensorId(2),
        eps_bits: 0,
    };
    assert_eq!(
        expect_submit_err(&mut backend, unsupported),
        BackendError::UnsupportedOp {
            op: OpKind::RmsNorm,
            op_index: 0
        }
    );

    // Token batch limit via config.
    let batch_limited = OunpuCpuConfig {
        max_batch_tokens: 2,
        ..OunpuCpuConfig::default()
    };
    let mut batch_backend = OunpuCpuBackend::with_config(pool, batch_limited);
    let batch_weight = prepare_weight(&mut batch_backend, rows, cols, &weight_bytes);
    let batch_x_bytes = vec![0u8; 3 * cols as usize * 4];
    let batch_x = allocate_and_write(
        &mut batch_backend,
        DType::F32,
        Alignment::F32,
        &batch_x_bytes,
    );
    let batch_out = batch_backend
        .allocate(BufferRequest {
            dtype: DType::F32,
            len_bytes: 3 * rows as usize as u64 * 4,
            alignment: Alignment::F32,
        })
        .unwrap();
    let batch_op = GraphOp::MatMulPrepared {
        weight: batch_weight,
        weight_ty: DType::F32,
        activation: MatMulActivation::F32,
        rows,
        cols,
        row_start: 0,
        row_end: rows,
        tokens: 3,
        x: batch_x,
        q8: None,
        out: batch_out,
    };
    assert_eq!(
        expect_submit_err(&mut batch_backend, batch_op),
        BackendError::ExceedsLimit {
            requested: 3,
            limit: 2
        }
    );

    // Buffer bounds, handle lifetime and fences.
    assert_eq!(
        backend.write(out, 60, &[0u8; 8]),
        Err(BackendError::OutOfBounds {
            offset: 60,
            len: 8,
            capacity: 64
        })
    );
    assert_eq!(
        backend.read(out, 64, &mut [0u8; 1]),
        Err(BackendError::OutOfBounds {
            offset: 64,
            len: 1,
            capacity: 64
        })
    );
    assert_eq!(backend.free(forged), Err(BackendError::InvalidHandle));
    backend.free(other_weight).unwrap();
    backend.free(tiny_x).unwrap();
    backend.free(tiny_out).unwrap();
    backend.free(x).unwrap();
    assert_eq!(backend.free(x), Err(BackendError::InvalidHandle));
    assert_eq!(
        backend.read(x, 0, &mut [0u8; 1]),
        Err(BackendError::InvalidHandle)
    );
    assert_eq!(
        backend.write(x, 0, &[0u8]),
        Err(BackendError::InvalidHandle)
    );
    assert_eq!(
        backend.poll(FenceId(0)),
        Err(BackendError::InvalidFence(FenceId(0)))
    );
    assert_eq!(
        backend.wait(FenceId(999), Timeout::ZERO),
        Err(BackendError::InvalidFence(FenceId(999)))
    );
    backend.free(out).unwrap();
    backend.free(weight).unwrap();
    assert_eq!(backend.allocated_bytes(), 0);
    batch_backend.free(batch_weight).unwrap();
    batch_backend.free(batch_x).unwrap();
    batch_backend.free(batch_out).unwrap();
    assert_eq!(batch_backend.allocated_bytes(), 0);
    assert_eq!(dim_backend.allocated_bytes(), 0);
    assert_eq!(mem_backend.allocated_bytes(), 0);
    assert_eq!(bytes_backend.allocated_bytes(), 0);
    assert_eq!(tiny_backend.allocated_bytes(), 0);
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

fn paged_matrix_bytes(rows: usize, cols: usize, seed: u64) -> Vec<u8> {
    f32_to_bytes(&xorshift_f32s(seed, rows * cols))
}

fn paged_norm_bytes(dim: usize, seed: u64) -> Vec<u8> {
    f32_to_bytes(&xorshift_f32s(seed, dim))
}

fn build_paged_llama() -> Vec<u8> {
    let mut entries: Vec<(String, Vec<u64>, u32, Vec<u8>)> = Vec::new();
    let mut add = |name: &str, dims: Vec<u64>, ty: u32, data: Vec<u8>| {
        entries.push((name.to_string(), dims, ty, data));
    };
    add(
        "token_embd.weight",
        vec![PAGED_DIM as u64, PAGED_VOCAB as u64],
        0,
        paged_matrix_bytes(PAGED_VOCAB, PAGED_DIM, 1),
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
        0,
        paged_matrix_bytes(PAGED_VOCAB, PAGED_DIM, 3),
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
            0,
            paged_matrix_bytes(*rows, *cols, 20 + idx as u64),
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

struct ChargedMemory {
    charged: Rc<Cell<u64>>,
}

impl BackendMemory for ChargedMemory {
    fn admit_and_charge(&mut self, bytes: u64) -> bool {
        self.charged.set(self.charged.get().saturating_add(bytes));
        true
    }

    fn release(&mut self, bytes: u64) {
        self.charged.set(self.charged.get().saturating_sub(bytes));
    }
}

fn paged_bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn f32_accel_config(fallback: FallbackPolicy) -> AcceleratorConfig {
    AcceleratorConfig {
        allow_f32_matmul: true,
        allow_q8_0_f32_matmul: false,
        allow_numeric_change: true,
        allow_tq1_q8_k: false,
        fallback,
        max_wait_ticks: 60_000,
        device_buffer_alignment: Alignment::F32,
        in_flight_capacity: 1,
    }
}

#[test]
fn prepared_region_matches_whole_tensor_rows_and_accounts_bytes() {
    let full_rows = 32u32;
    let cols = 64u32;
    let row_start = 4u32;
    let row_end = 10u32;
    let region_rows = row_end - row_start;
    let tokens = 3u32;
    let weights = f32_to_bytes(&xorshift_f32s(0x4101, (full_rows * cols) as usize));
    let row_bytes = cols as usize * 4;

    let mut adapter = OunpuCpuBackend::new(SerialTaskPool);
    let whole_req = WeightRequest {
        weight_ty: DType::F32,
        activation: MatMulActivation::F32,
        rows: full_rows,
        cols,
        source_len_bytes: weights.len() as u64,
    };
    let whole_bound = adapter.prepared_weight_bytes(&whole_req).unwrap();
    let whole = adapter.prepare_weight(&whole_req, &weights).unwrap();
    assert_eq!(whole.len_bytes, whole_bound);
    assert_eq!(adapter.allocated_bytes(), whole_bound);

    let region_data = &weights[(row_start as usize * row_bytes)..(row_end as usize * row_bytes)];
    let region_req = PreparedRegionRequest {
        weight_ty: DType::F32,
        activation: MatMulActivation::F32,
        rows: full_rows,
        cols,
        row_start,
        row_end,
        source_len_bytes: region_data.len() as u64,
    };
    let bound = adapter.prepared_region_bytes(&region_req).unwrap();
    assert_eq!(
        bound,
        gemm::fp_prepare_bound(&Operation::MatMulF32 {
            m: 1,
            k: cols as usize,
            n: region_rows as usize,
        })
        .unwrap() as u64
    );
    assert!(
        bound < whole_bound,
        "region bound must not cover the full tensor"
    );
    assert_eq!(
        adapter.allocated_bytes(),
        whole_bound,
        "bound query must not allocate"
    );

    let before_alloc = adapter.allocated_bytes();
    let before_total = adapter.total_allocated_bytes();
    let before_allocs = adapter.alloc_count();
    let before_frees = adapter.free_count();
    let region = adapter
        .prepare_weight_region(&region_req, region_data)
        .unwrap();
    assert_eq!(region.len_bytes, bound);
    assert_eq!(adapter.allocated_bytes(), before_alloc + bound);
    assert_eq!(adapter.total_allocated_bytes(), before_total + bound);
    assert_eq!(adapter.alloc_count(), before_allocs + 1);
    assert_eq!(adapter.free_count(), before_frees);

    let x_vals = xorshift_f32s(0x4102, (tokens * cols) as usize);
    let x_bytes = f32_to_bytes(&x_vals);
    let x = allocate_and_write(&mut adapter, DType::F32, Alignment::F32, &x_bytes);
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

    submit_matmul(
        &mut adapter,
        whole,
        full_rows,
        cols,
        0,
        full_rows,
        tokens,
        x,
        whole_out,
    );
    submit_matmul(
        &mut adapter,
        region,
        region_rows,
        cols,
        0,
        region_rows,
        tokens,
        x,
        region_out,
    );

    let whole_bytes = read_bytes(&adapter, whole_out, (tokens * full_rows * 4) as usize);
    let region_bytes = read_bytes(&adapter, region_out, (tokens * region_rows * 4) as usize);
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
        expect_submit_err(
            &mut adapter,
            matmul_op(
                region,
                DType::F32,
                MatMulActivation::F32,
                full_rows,
                cols,
                0,
                full_rows,
                tokens,
                x,
                None,
                whole_out
            )
        ),
        BackendError::InvalidArgument("weight handle is not a prepared weight for this shape")
    );
    assert_eq!(
        expect_submit_err(
            &mut adapter,
            matmul_op(
                region,
                DType::F32,
                MatMulActivation::F32,
                region_rows,
                cols,
                1,
                region_rows,
                tokens,
                x,
                None,
                region_out
            )
        ),
        BackendError::InvalidArgument("prepared region handle does not match this request")
    );
    assert_eq!(
        expect_submit_err(
            &mut adapter,
            matmul_op(
                whole,
                DType::F32,
                MatMulActivation::F32,
                region_rows,
                cols,
                0,
                region_rows,
                tokens,
                x,
                None,
                region_out
            )
        ),
        BackendError::InvalidArgument("weight handle is not a prepared weight for this shape")
    );

    // A failed free must keep the handle and its accounting.
    let live_with_region =
        before_alloc + bound + x.len_bytes + whole_out.len_bytes + region_out.len_bytes;
    let forged = TensorHandle {
        len_bytes: region.len_bytes + 1,
        ..region
    };
    assert_eq!(adapter.free(forged), Err(BackendError::InvalidHandle));
    assert_eq!(adapter.allocated_bytes(), live_with_region);
    assert_eq!(adapter.free_count(), before_frees);
    assert_eq!(adapter.read(region, 0, &mut [0u8; 4]), Ok(()));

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
    assert_eq!(adapter.alloc_count(), adapter.free_count());
}

#[test]
fn prepared_region_refusals_are_typed_and_allocate_nothing() {
    let mut adapter = OunpuCpuBackend::new(SerialTaskPool);
    let valid = PreparedRegionRequest {
        weight_ty: DType::F32,
        activation: MatMulActivation::F32,
        rows: 32,
        cols: 32,
        row_start: 0,
        row_end: 8,
        source_len_bytes: 8 * 32 * 4,
    };
    let before_alloc = adapter.allocated_bytes();
    let before_total = adapter.total_allocated_bytes();
    let before_submissions = adapter.submission_count();
    let before_fences = adapter.retained_fence_count();
    let before_allocs = adapter.alloc_count();
    let before_frees = adapter.free_count();

    let q8_request = PreparedRegionRequest {
        weight_ty: DType::Q8_0,
        source_len_bytes: 8 * 34,
        ..valid
    };
    let f16_request = PreparedRegionRequest {
        weight_ty: DType::F16,
        source_len_bytes: 8 * 32 * 2,
        ..valid
    };
    for request in [q8_request, f16_request] {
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
            source_len_bytes: 7 * 32 * 4,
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
    assert_eq!(adapter.total_allocated_bytes(), before_total);
    assert_eq!(adapter.submission_count(), before_submissions);
    assert_eq!(adapter.retained_fence_count(), before_fences);
    assert_eq!(adapter.alloc_count(), before_allocs);
    assert_eq!(adapter.free_count(), before_frees);
}

#[test]
fn paged_session_with_real_adapter_matches_resident_accelerated_bits_and_cleans_up() {
    let bytes = build_paged_llama();
    let session_opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: 16,
        max_bytes: u64::MAX,
    };
    let prompt = [1u32, 2, 3];
    let next = 4u32;

    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let resident_model = Model::load(&gguf).unwrap();
    let resident_charged = Rc::new(Cell::new(0u64));
    let mut resident = Session::new(&resident_model, session_opts).unwrap();
    let resident_report = resident
        .attach_accelerator(
            Box::new(OunpuCpuBackend::new(SerialTaskPool)),
            f32_accel_config(FallbackPolicy::DISABLED),
            Box::new(ChargedMemory {
                charged: Rc::clone(&resident_charged),
            }),
        )
        .unwrap();
    assert_eq!(resident_report.fallback_reason, None);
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
    let paged_charged = Rc::new(Cell::new(0u64));
    let mut session = Session::new(&model, session_opts).unwrap();
    let report = session
        .attach_accelerator(
            Box::new(OunpuCpuBackend::new(SerialTaskPool)),
            f32_accel_config(FallbackPolicy::DISABLED),
            Box::new(ChargedMemory {
                charged: Rc::clone(&paged_charged),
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

    assert_eq!(
        session.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );
    assert_eq!(session.accelerator_memory(), 0);
    assert_eq!(paged_charged.get(), 0);
}

#[test]
fn paged_provider_strict_memory_budget_forces_eviction_with_real_adapter() {
    let bytes = build_paged_llama();
    let session_opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: 16,
        max_bytes: u64::MAX,
    };
    let prompt = [1u32, 2, 3];
    let mut provider = open_paged_provider_with(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let charged = Rc::new(Cell::new(0u64));
    let mut session = Session::new(&model, session_opts).unwrap();
    let report = session
        .attach_accelerator(
            Box::new(OunpuCpuBackend::new(SerialTaskPool)),
            f32_accel_config(FallbackPolicy::DISABLED),
            Box::new(ChargedMemory {
                charged: Rc::clone(&charged),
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
    assert_eq!(charged.get(), 0);
}
