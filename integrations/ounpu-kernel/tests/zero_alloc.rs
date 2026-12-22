//! K4: prove the OUNPU CPU adapter performs no hidden heap allocations in
//! steady-state decode (full-row `MatMulPrepared`, m=1 GEMV path) and no
//! transient allocations in `prepare_weight` or partial-row execution when
//! caller scratch is supplied.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

use backend_api::{
    AcceleratorBackend, Alignment, DType, FallbackPolicy, GraphIo, GraphOp, MatMulActivation,
    OpGraph,
};
use ounpu_kernel_adapter::{
    OunpuCpuBackend, OunpuCpuConfig, SerialTaskPool, KERNEL_MATMUL_F32_PREPARED,
};

static ALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
static ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);
static LIVE_BYTES: AtomicU64 = AtomicU64::new(0);

struct CountingAlloc;

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

// SAFETY: every method forwards to `System` with unchanged arguments and only
// updates bookkeeping atomics.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: layout is forwarded unchanged to the system allocator.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: layout is forwarded unchanged to the system allocator.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: ptr/layout come from a matching allocation in this wrapper.
        unsafe { System.dealloc(ptr, layout) };
        LIVE_BYTES.fetch_sub(layout.size() as u64, Ordering::Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: ptr/layout/new_size are forwarded unchanged to `System`.
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
            LIVE_BYTES.fetch_sub(layout.size() as u64, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        }
        new_ptr
    }
}

struct EmptyGraphIo;

impl GraphIo for EmptyGraphIo {
    fn matvec(
        &mut self,
        weight: backend_api::TensorId,
        _x: backend_api::TensorId,
        _q8: Option<backend_api::TensorId>,
        _out: backend_api::TensorId,
        _f: &mut backend_api::MatMulFn<'_>,
    ) -> Result<(), backend_api::BackendError> {
        Err(backend_api::BackendError::MissingTensor(weight))
    }

    fn matmul(
        &mut self,
        weight: backend_api::TensorId,
        _x: backend_api::TensorId,
        _q8: Option<backend_api::TensorId>,
        _out: backend_api::TensorId,
        _f: &mut backend_api::MatMulFn<'_>,
    ) -> Result<(), backend_api::BackendError> {
        Err(backend_api::BackendError::MissingTensor(weight))
    }

    fn quantize_row_q8_0(
        &mut self,
        x: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::QuantizeFn<'_>,
    ) -> Result<(), backend_api::BackendError> {
        Err(backend_api::BackendError::MissingTensor(x))
    }

    fn quantize_row_q8_k(
        &mut self,
        x: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::QuantizeFn<'_>,
    ) -> Result<(), backend_api::BackendError> {
        Err(backend_api::BackendError::MissingTensor(x))
    }

    fn rmsnorm(
        &mut self,
        x: backend_api::TensorId,
        _weight: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::F32PairFn<'_>,
    ) -> Result<(), backend_api::BackendError> {
        Err(backend_api::BackendError::MissingTensor(x))
    }

    fn softmax(
        &mut self,
        x: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::F32UnaryFn<'_>,
    ) -> Result<(), backend_api::BackendError> {
        Err(backend_api::BackendError::MissingTensor(x))
    }

    fn dot(
        &mut self,
        a: backend_api::TensorId,
        _b: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::F32PairFn<'_>,
    ) -> Result<(), backend_api::BackendError> {
        Err(backend_api::BackendError::MissingTensor(a))
    }

    fn axpy(
        &mut self,
        _alpha: f32,
        x: backend_api::TensorId,
        _y: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::AxpyFn<'_>,
    ) -> Result<(), backend_api::BackendError> {
        Err(backend_api::BackendError::MissingTensor(x))
    }

    fn silu_mul(
        &mut self,
        gate: backend_api::TensorId,
        _up: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::F32PairFn<'_>,
    ) -> Result<(), backend_api::BackendError> {
        Err(backend_api::BackendError::MissingTensor(gate))
    }

    #[allow(clippy::too_many_arguments)]
    fn delta_net_step(
        &mut self,
        state: backend_api::TensorId,
        _q: backend_api::TensorId,
        _k: backend_api::TensorId,
        _v: backend_api::TensorId,
        _beta: f32,
        _gate: f32,
        _delta: backend_api::TensorId,
        _out: backend_api::TensorId,
        _f: &mut backend_api::DeltaNetFn<'_>,
    ) -> Result<(), backend_api::BackendError> {
        Err(backend_api::BackendError::MissingTensor(state))
    }

    #[allow(clippy::too_many_arguments)]
    fn attention_head(
        &mut self,
        q: backend_api::TensorId,
        _k: backend_api::TensorId,
        _v: backend_api::TensorId,
        _scores: backend_api::TensorId,
        _out: backend_api::TensorId,
        _kv_len: usize,
        _head_dim: usize,
        _scale: f32,
        _f: &mut backend_api::AttentionFn<'_>,
    ) -> Result<(), backend_api::BackendError> {
        Err(backend_api::BackendError::MissingTensor(q))
    }
}

fn snapshot() -> (u64, u64, u64) {
    (
        ALLOC_CALLS.load(Ordering::Relaxed),
        ALLOC_BYTES.load(Ordering::Relaxed),
        LIVE_BYTES.load(Ordering::Relaxed),
    )
}

fn assert_no_alloc(label: &str, before: (u64, u64, u64), after: (u64, u64, u64)) {
    assert_eq!(after.0, before.0, "{label}: allocation calls changed");
    assert_eq!(after.1, before.1, "{label}: allocated bytes changed");
    assert_eq!(after.2, before.2, "{label}: live bytes changed");
}

#[test]
fn adapter_decode_and_prepare_are_zero_transient_alloc() {
    let (tokens, rows, cols) = (1u32, 64u32, 128u32);
    let weight = vec![0x3f; rows as usize * cols as usize * 4];
    let request = backend_api::WeightRequest {
        weight_ty: DType::F32,
        activation: MatMulActivation::F32,
        rows,
        cols,
        source_len_bytes: weight.len() as u64,
    };
    let mut backend = OunpuCpuBackend::new(SerialTaskPool);
    assert_eq!(backend.provenance().kernel_id, KERNEL_MATMUL_F32_PREPARED);

    // prepare_weight: exactly one persistent allocation of OUNPU's bound
    // (packed panels); no transposed/transient Vec.
    let bound = backend.prepared_weight_bytes(&request).unwrap();
    let before = snapshot();
    let w = backend.prepare_weight(&request, &weight).unwrap();
    let after = snapshot();
    assert_eq!(
        after.0 - before.0,
        1,
        "prepare_weight must allocate only the packed handle"
    );
    assert_eq!(
        after.1 - before.1,
        bound,
        "prepare_weight must not allocate a transient transpose"
    );
    assert_eq!(w.len_bytes, bound);

    let x = backend
        .allocate(backend_api::BufferRequest {
            dtype: DType::F32,
            len_bytes: u64::from(tokens * cols) * 4,
            alignment: Alignment::F32,
        })
        .unwrap();
    let out = backend
        .allocate(backend_api::BufferRequest {
            dtype: DType::F32,
            len_bytes: u64::from(tokens * rows) * 4,
            alignment: Alignment::F32,
        })
        .unwrap();
    backend
        .write(x, 0, &vec![0u8; tokens as usize * cols as usize * 4])
        .unwrap();
    let mut out_bytes = vec![0u8; tokens as usize * rows as usize * 4];

    let op = GraphOp::MatMulPrepared {
        weight: w,
        weight_ty: DType::F32,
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
    let ops = [op];
    let mut io = EmptyGraphIo;
    // Warm state before measuring (still zero-alloc path, but guard against
    // one-time laziness in the standard library/thread local state).
    let warm = backend
        .submit_op(&op, &mut io, FallbackPolicy::DISABLED)
        .unwrap();
    backend
        .wait(warm.fence, backend_api::Timeout::ZERO)
        .unwrap();
    backend.read(out, 0, &mut out_bytes).unwrap();

    let before = snapshot();
    for _ in 0..32 {
        let sub = backend
            .submit_graph(&OpGraph::new(&ops), &mut io, FallbackPolicy::DISABLED)
            .unwrap();
        assert_eq!(sub.report.backend_ops, 1);
        assert!(sub.report.dispositions.is_empty());
        backend.wait(sub.fence, backend_api::Timeout::ZERO).unwrap();
        backend.read(out, 0, &mut out_bytes).unwrap();
    }
    let after = snapshot();
    assert_no_alloc("full-row decode MatMulPrepared", before, after);

    backend.free(out).unwrap();
    backend.free(x).unwrap();
    backend.free(w).unwrap();
    assert_eq!(backend.allocated_bytes(), 0);

    // Partial-row scratch is caller-owned: constructing the backend with the
    // scratch preallocated (and ledger-admissible by the caller) must keep
    // execution allocation-free.
    let scratch = vec![0u8; tokens as usize * rows as usize * 4].into_boxed_slice();
    let mut partial =
        OunpuCpuBackend::with_scratch(SerialTaskPool, OunpuCpuConfig::default(), scratch);
    assert_eq!(partial.scratch_capacity(), u64::from(tokens * rows) * 4);
    let w = partial.prepare_weight(&request, &weight).unwrap();
    let x = partial
        .allocate(backend_api::BufferRequest {
            dtype: DType::F32,
            len_bytes: u64::from(tokens * cols) * 4,
            alignment: Alignment::F32,
        })
        .unwrap();
    let out = partial
        .allocate(backend_api::BufferRequest {
            dtype: DType::F32,
            len_bytes: u64::from(tokens * rows) * 4,
            alignment: Alignment::F32,
        })
        .unwrap();
    partial
        .write(x, 0, &vec![0u8; tokens as usize * cols as usize * 4])
        .unwrap();
    let partial_op = GraphOp::MatMulPrepared {
        weight: w,
        weight_ty: DType::F32,
        activation: MatMulActivation::F32,
        rows,
        cols,
        row_start: 8,
        row_end: 40,
        tokens,
        x,
        q8: None,
        out,
    };
    let partial_ops = [partial_op];
    let before = snapshot();
    let sub = partial
        .submit_graph(
            &OpGraph::new(&partial_ops),
            &mut io,
            FallbackPolicy::DISABLED,
        )
        .unwrap();
    assert_eq!(sub.report.backend_ops, 1);
    let after = snapshot();
    assert_no_alloc("partial-row caller-scratch MatMulPrepared", before, after);
    partial.wait(sub.fence, backend_api::Timeout::ZERO).unwrap();
    partial.free(out).unwrap();
    partial.free(x).unwrap();
    partial.free(w).unwrap();
    assert_eq!(partial.allocated_bytes(), 0);

    // A backend without caller scratch rejects partial-row ranges explicitly
    // rather than allocating internally.
    let mut no_scratch = OunpuCpuBackend::new(SerialTaskPool);
    let w = no_scratch.prepare_weight(&request, &weight).unwrap();
    let x = no_scratch
        .allocate(backend_api::BufferRequest {
            dtype: DType::F32,
            len_bytes: u64::from(tokens * cols) * 4,
            alignment: Alignment::F32,
        })
        .unwrap();
    let out = no_scratch
        .allocate(backend_api::BufferRequest {
            dtype: DType::F32,
            len_bytes: u64::from(tokens * rows) * 4,
            alignment: Alignment::F32,
        })
        .unwrap();
    let partial_op = GraphOp::MatMulPrepared {
        weight: w,
        weight_ty: DType::F32,
        activation: MatMulActivation::F32,
        rows,
        cols,
        row_start: 8,
        row_end: 40,
        tokens,
        x,
        q8: None,
        out,
    };
    let ops = [partial_op];
    let err = no_scratch
        .submit_graph(&OpGraph::new(&ops), &mut io, FallbackPolicy::DISABLED)
        .unwrap_err();
    assert_eq!(
        err,
        backend_api::BackendError::UnsupportedCapability(
            "partial row range requires caller scratch"
        )
    );
}
