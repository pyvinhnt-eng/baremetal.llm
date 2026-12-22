//! Phase 21 X6: zero heap allocation per decoded token with an accelerator
//! attached and routing active. A preallocated allocation-free exact f32
//! backend double isolates the inference-core hot path (mock-accel's
//! `Submission.report`/handle Vecs allocate per submission by design).

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

use backend_api::{
    AcceleratorBackend, Alignment, BackendError, BackendKind, BufferRequest, Capabilities, DType,
    ExecutionReport, FallbackPolicy, FenceId, FenceState, GraphIo, GraphOp, MatMulActivation,
    OpGraph, OpKind, Submission, TensorHandle, Timeout, WeightRequest,
};
use backend_scalar::Scalar;
use inference_core::memory::BackendMemory;
use inference_core::{AcceleratorConfig, KvType, Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::InlinePool;

static ALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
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
            LIVE_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: layout is forwarded unchanged to the system allocator.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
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
            LIVE_BYTES.fetch_sub(layout.size() as u64, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        }
        new_ptr
    }
}

struct Slot {
    data: Option<Vec<u8>>,
}

struct AllocFreeBackend {
    slots: Vec<Slot>,
    next_fence: u32,
}

impl AllocFreeBackend {
    fn new() -> Self {
        Self {
            slots: Vec::new(),
            next_fence: 0,
        }
    }

    fn slot(&self, handle: TensorHandle) -> Result<&Vec<u8>, BackendError> {
        self.slots
            .get(handle.slot as usize)
            .and_then(|slot| slot.data.as_ref())
            .ok_or(BackendError::InvalidHandle)
    }

    fn slot_mut(&mut self, handle: TensorHandle) -> Result<&mut Vec<u8>, BackendError> {
        self.slots
            .get_mut(handle.slot as usize)
            .and_then(|slot| slot.data.as_mut())
            .ok_or(BackendError::InvalidHandle)
    }
}

impl AcceleratorBackend for AllocFreeBackend {
    fn capabilities(&self) -> Capabilities {
        let mut caps = Capabilities::cpu_reference("alloc-free-exact-f32", u64::MAX / 4, u32::MAX);
        caps.kind = BackendKind::Accelerator;
        caps.ops = OpKind::MatMul.bit();
        caps.weight_dtypes = DType::F32.bit();
        caps.activation_dtypes = DType::F32.bit();
        caps.q8_0_f32_activation = false;
        caps.supports_device_buffers = true;
        caps.accepts_whole_graph = true;
        caps.asynchronous = false;
        caps.host_alignment = Alignment::BYTE;
        caps.max_graph_ops = 4096;
        caps
    }

    fn allocate(&mut self, request: BufferRequest) -> Result<TensorHandle, BackendError> {
        if request.len_bytes == 0 {
            return Err(BackendError::InvalidArgument("zero-length buffer"));
        }
        let len = usize::try_from(request.len_bytes).map_err(|_| BackendError::ExceedsLimit {
            requested: request.len_bytes,
            limit: usize::MAX as u64,
        })?;
        self.slots.push(Slot {
            data: Some(vec![0u8; len]),
        });
        Ok(TensorHandle {
            slot: (self.slots.len() - 1) as u32,
            generation: 1,
            len_bytes: request.len_bytes,
            alignment: request.alignment,
        })
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        let slot = self
            .slots
            .get_mut(handle.slot as usize)
            .ok_or(BackendError::InvalidHandle)?;
        if slot.data.is_none() {
            return Err(BackendError::InvalidHandle);
        }
        slot.data = None;
        Ok(())
    }

    fn write(&mut self, handle: TensorHandle, offset: u64, src: &[u8]) -> Result<(), BackendError> {
        let data = self.slot_mut(handle)?;
        let start = usize::try_from(offset).map_err(|_| BackendError::OutOfBounds {
            offset,
            len: src.len() as u64,
            capacity: handle.len_bytes,
        })?;
        let end = start
            .checked_add(src.len())
            .filter(|&end| end <= handle.len_bytes as usize && end <= data.len())
            .ok_or(BackendError::OutOfBounds {
                offset,
                len: src.len() as u64,
                capacity: handle.len_bytes,
            })?;
        data[start..end].copy_from_slice(src);
        Ok(())
    }

    fn read(&self, handle: TensorHandle, offset: u64, dst: &mut [u8]) -> Result<(), BackendError> {
        let data = self.slot(handle)?;
        let start = usize::try_from(offset).map_err(|_| BackendError::OutOfBounds {
            offset,
            len: dst.len() as u64,
            capacity: handle.len_bytes,
        })?;
        let end = start
            .checked_add(dst.len())
            .filter(|&end| end <= handle.len_bytes as usize && end <= data.len())
            .ok_or(BackendError::OutOfBounds {
                offset,
                len: dst.len() as u64,
                capacity: handle.len_bytes,
            })?;
        dst.copy_from_slice(&data[start..end]);
        Ok(())
    }

    fn submit_graph(
        &mut self,
        _graph: &OpGraph<'_>,
        _io: &mut dyn GraphIo,
        _policy: FallbackPolicy,
    ) -> Result<Submission, BackendError> {
        Err(BackendError::UnsupportedCapability(
            "single-op prepared path only in zero-alloc test backend",
        ))
    }

    fn submit_op(
        &mut self,
        op: &GraphOp,
        _io: &mut dyn GraphIo,
        _policy: FallbackPolicy,
    ) -> Result<Submission, BackendError> {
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
                op_index: 0,
            });
        };
        if weight_ty != DType::F32 || activation != MatMulActivation::F32 || q8.is_some() {
            return Err(BackendError::UnsupportedDType(weight_ty));
        }
        if tokens == 0 || rows == 0 || cols == 0 || row_start >= row_end || row_end > rows {
            return Err(BackendError::InvalidArgument("bad matmul_prepared shape"));
        }
        let cols = cols as usize;
        let rows = rows as usize;
        let tokens = tokens as usize;
        let row_count = (row_end - row_start) as usize;
        let weight_bytes = rows
            .checked_mul(cols)
            .and_then(|n| n.checked_mul(4))
            .ok_or(BackendError::ExceedsLimit {
                requested: u64::MAX,
                limit: u64::MAX,
            })?;
        let x_bytes = tokens
            .checked_mul(cols)
            .and_then(|n| n.checked_mul(4))
            .ok_or(BackendError::ExceedsLimit {
                requested: u64::MAX,
                limit: u64::MAX,
            })?;
        let out_bytes = tokens
            .checked_mul(row_count)
            .and_then(|n| n.checked_mul(4))
            .ok_or(BackendError::ExceedsLimit {
                requested: u64::MAX,
                limit: u64::MAX,
            })?;
        let weight_slot = weight.slot as usize;
        let x_slot = x.slot as usize;
        let out_slot = out.slot as usize;
        let mut out_vec = self
            .slots
            .get_mut(out_slot)
            .and_then(|s| s.data.take())
            .filter(|d| d.len() >= out_bytes)
            .ok_or(BackendError::InvalidArgument("out buffer too small"))?;
        let wdata = self
            .slots
            .get(weight_slot)
            .and_then(|s| s.data.as_ref())
            .filter(|d| d.len() >= weight_bytes)
            .ok_or(BackendError::InvalidArgument("weight buffer too small"))?;
        let xdata = self
            .slots
            .get(x_slot)
            .and_then(|s| s.data.as_ref())
            .filter(|d| d.len() >= x_bytes)
            .ok_or(BackendError::InvalidArgument("x buffer too small"))?;
        let read_f32 = |bytes: &[u8], index: usize| -> f32 {
            let o = index * 4;
            f32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]])
        };
        let mut offset = 0usize;
        for t in 0..tokens {
            for r in row_start as usize..row_end as usize {
                let mut s = 0f32;
                for c in 0..cols {
                    s += read_f32(wdata, r * cols + c) * read_f32(xdata, t * cols + c);
                }
                out_vec[offset..offset + 4].copy_from_slice(&s.to_le_bytes());
                offset += 4;
            }
        }
        self.slots[out_slot].data = Some(out_vec);
        self.next_fence = self.next_fence.wrapping_add(1).max(1);
        Ok(Submission {
            fence: FenceId(self.next_fence),
            report: ExecutionReport {
                dispositions: Vec::new(),
                backend_ops: 1,
                fallback_ops: 0,
                numerical_change: false,
            },
        })
    }

    fn poll(&self, _fence: FenceId) -> Result<FenceState, BackendError> {
        Ok(FenceState::Complete)
    }

    fn wait(&mut self, _fence: FenceId, _timeout: Timeout) -> Result<(), BackendError> {
        Ok(())
    }

    fn prepared_weight_bytes(&self, request: &WeightRequest) -> Result<u64, BackendError> {
        Ok(request.source_len_bytes)
    }

    fn prepare_weight(
        &mut self,
        request: &WeightRequest,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        if data.len() as u64 != request.source_len_bytes {
            return Err(BackendError::InvalidArgument("weight length mismatch"));
        }
        let handle = self.allocate(BufferRequest {
            dtype: request.weight_ty,
            len_bytes: request.source_len_bytes,
            alignment: Alignment::BYTE,
        })?;
        self.write(handle, 0, data)?;
        Ok(handle)
    }
}

struct TestMemory;

impl BackendMemory for TestMemory {
    fn admit_and_charge(&mut self, _bytes: u64) -> bool {
        true
    }
    fn release(&mut self, _bytes: u64) {}
}

fn build_llama() -> Vec<u8> {
    const VOCAB: usize = 16;
    const DIM: usize = 64;
    const HIDDEN: usize = 96;
    const N_HEADS: usize = 2;
    const N_KV_HEADS: usize = 1;
    const HEAD_DIM: usize = DIM / N_HEADS;
    const KV_DIM: usize = N_KV_HEADS * HEAD_DIM;
    let mut seed = 0u64;
    let mut gen = |n: usize| -> Vec<f32> {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let u = ((seed >> 33) as u32) as f32 / (u32::MAX as f32 * 0.5) - 1.0;
            out.push(u * 0.25);
        }
        out
    };
    struct Entry {
        name: String,
        dims: Vec<u64>,
        data: Vec<u8>,
    }
    let mut entries = Vec::new();
    let mut add = |name: String, dims: Vec<u64>, vals: &[f32]| {
        entries.push(Entry {
            name,
            dims,
            data: vals.iter().flat_map(|v| v.to_le_bytes()).collect(),
        });
    };
    add(
        "token_embd.weight".into(),
        vec![DIM as u64, VOCAB as u64],
        &gen(VOCAB * DIM),
    );
    add("output_norm.weight".into(), vec![DIM as u64], &gen(DIM));
    add(
        "output.weight".into(),
        vec![DIM as u64, VOCAB as u64],
        &gen(VOCAB * DIM),
    );
    add("blk.0.attn_norm.weight".into(), vec![DIM as u64], &gen(DIM));
    add("blk.0.ffn_norm.weight".into(), vec![DIM as u64], &gen(DIM));
    for (suffix, rows, cols) in [
        ("attn_q.weight", DIM, DIM),
        ("attn_k.weight", KV_DIM, DIM),
        ("attn_v.weight", KV_DIM, DIM),
        ("attn_output.weight", DIM, DIM),
        ("ffn_gate.weight", HIDDEN, DIM),
        ("ffn_up.weight", HIDDEN, DIM),
        ("ffn_down.weight", DIM, HIDDEN),
    ] {
        add(
            format!("blk.0.{suffix}"),
            vec![cols as u64, rows as u64],
            &gen(rows * cols),
        );
    }
    let mut offsets = Vec::new();
    let mut off = 0u64;
    for e in &entries {
        offsets.push(off);
        off += e.data.len() as u64;
        off = off.div_ceil(32) * 32;
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    out.extend_from_slice(&11u64.to_le_bytes());
    let mut kv = Vec::new();
    let push_str = |out: &mut Vec<u8>, s: &str| {
        out.extend_from_slice(&(s.len() as u64).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    };
    let kv_str = |out: &mut Vec<u8>, k: &str, v: &str| {
        push_str(out, k);
        out.extend_from_slice(&8u32.to_le_bytes());
        push_str(out, v);
    };
    let kv_u32 = |out: &mut Vec<u8>, k: &str, v: u32| {
        push_str(out, k);
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&v.to_le_bytes());
    };
    let kv_f32 = |out: &mut Vec<u8>, k: &str, v: f32| {
        push_str(out, k);
        out.extend_from_slice(&6u32.to_le_bytes());
        out.extend_from_slice(&v.to_le_bytes());
    };
    kv_str(&mut kv, "general.architecture", "llama");
    push_str(&mut kv, "tokenizer.ggml.tokens");
    kv.extend_from_slice(&9u32.to_le_bytes());
    kv.extend_from_slice(&8u32.to_le_bytes());
    kv.extend_from_slice(&(VOCAB as u64).to_le_bytes());
    for i in 0..VOCAB {
        push_str(&mut kv, &format!("t{i}"));
    }
    kv_u32(&mut kv, "llama.embedding_length", DIM as u32);
    kv_u32(&mut kv, "llama.feed_forward_length", HIDDEN as u32);
    kv_u32(&mut kv, "llama.block_count", 1);
    kv_u32(&mut kv, "llama.attention.head_count", N_HEADS as u32);
    kv_u32(&mut kv, "llama.attention.head_count_kv", N_KV_HEADS as u32);
    kv_u32(&mut kv, "llama.context_length", 64);
    kv_f32(&mut kv, "llama.rope.freq_base", 10_000.0);
    kv_f32(&mut kv, "llama.attention.layer_norm_rms_epsilon", 1e-5);
    kv_u32(&mut kv, "llama.rope.dimension_count", HEAD_DIM as u32);
    out.extend_from_slice(&kv);
    for (e, offset) in entries.iter().zip(offsets.iter()) {
        push_str(&mut out, &e.name);
        out.extend_from_slice(&(e.dims.len() as u32).to_le_bytes());
        for d in &e.dims {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&0u32.to_le_bytes());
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
        out.extend_from_slice(&e.data);
    }
    out
}

#[test]
fn accelerated_decode_allocates_nothing_per_token() {
    let bytes = build_llama();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let opts = SessionOptions {
        context_len: 16,
        max_bytes: u64::MAX,
        kv_type: KvType::F32,
    };
    let mut session = Session::new(&model, opts).unwrap();
    let config = AcceleratorConfig {
        allow_f32_matmul: true,
        allow_numeric_change: true,
        fallback: FallbackPolicy::DISABLED,
        ..AcceleratorConfig::default()
    };
    session
        .attach_accelerator(
            Box::new(AllocFreeBackend::new()),
            config,
            Box::new(TestMemory),
        )
        .unwrap();
    session
        .prefill(&[1, 2, 3], &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    // Warm up decode once before taking the allocation baseline.
    session
        .decode(4, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let calls_before = ALLOC_CALLS.load(Ordering::Relaxed);
    let live_before = LIVE_BYTES.load(Ordering::Relaxed);
    let mut token = 5u32;
    for _ in 0..8 {
        session
            .decode(token, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        token = (token + 1) % 16;
    }
    let calls_after = ALLOC_CALLS.load(Ordering::Relaxed);
    let live_after = LIVE_BYTES.load(Ordering::Relaxed);
    assert_eq!(
        calls_after,
        calls_before,
        "accelerated decode performed {} allocations",
        calls_after - calls_before
    );
    assert_eq!(live_after, live_before);
    let report = session.backend_execution_report();
    assert_eq!(report.backend_id, Some(1));
    assert!(report.matmul_ops_per_backend[1] > 0);
    assert_eq!(session.position(), 12);
}
