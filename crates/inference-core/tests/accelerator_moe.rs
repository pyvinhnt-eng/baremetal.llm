//! Phase 21 M6: MoE route-first active-only paged/accelerator execution and
//! deterministic accumulation.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use backend_api::{
    AcceleratorBackend, BackendError, BufferRequest, Capabilities, CpuExecutor, DeviceClass,
    FallbackPolicy, FenceId, FenceState, GraphIo, OpGraph, OpKind, PreparedRegionRequest,
    Submission, TensorHandle, Timeout, WeightRequest,
};
use backend_scalar::Scalar;
use compute::{Backend, GgmlType, Q8_0_BLOCK_BYTES, QK};
use inference_core::memory::BackendMemory;
use inference_core::moe::{
    expert_ffn_paged, route, ExpertTensorRef, GatingFunc, MoeConfig, MoeScratch, Route,
};
use inference_core::{
    AcceleratorConfig, AcceleratorDetachOutcome, AcceleratorFailure, AcceleratorFailureReason,
    BackendCosts, FallbackReason, InferenceError, KvType, Model, NoHook, OpTimingSample,
    PlacementCosts, PlacementMode, PlacementPhaseCosts, PlacementPolicy, Session, SessionOptions,
    StepHook,
};
use mock_accel::{MockAccel, MockConfig, MockI8Capabilities};
use model_format::{Gguf, Limits};
use paged_weights::{CacheConfig, HeaderLimits, PagedWeights, ShardStore};
use platform_api::InlinePool;
use storage_api::StorageError;

const DIM: usize = 32;
const N_FF: usize = 32;
const N_EXPERT: usize = 4;
const TOP_K: usize = 2;
const GR_VOCAB: usize = 8;
const GR_LAYERS: usize = 2;
const GR_HEADS: usize = 2;
const GR_KV_HEADS: usize = 1;
const GR_HEAD_DIM: usize = DIM / GR_HEADS;
const GR_KV_DIM: usize = GR_KV_HEADS * GR_HEAD_DIM;
const GR_MAX_SEQ: usize = 32;
const GR_ROPE_THETA: f32 = 10_000.0;
const GR_RMS_EPS: f32 = 1e-6;

#[derive(Clone, Debug)]
struct GraniteScalars {
    embedding: Option<f32>,
    residual: Option<f32>,
    attention: Option<f32>,
    logit_scale: f32,
}

fn test_scalars() -> GraniteScalars {
    GraniteScalars {
        embedding: Some(1.5),
        residual: Some(0.5),
        attention: Some(0.25),
        logit_scale: 2.0,
    }
}

fn push_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}
fn kv_str(out: &mut Vec<u8>, key: &str, val: &str) {
    push_str(out, key);
    out.extend_from_slice(&8u32.to_le_bytes());
    push_str(out, val);
}
fn kv_u32(out: &mut Vec<u8>, key: &str, val: u32) {
    push_str(out, key);
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&val.to_le_bytes());
}
fn kv_f32(out: &mut Vec<u8>, key: &str, val: f32) {
    push_str(out, key);
    out.extend_from_slice(&6u32.to_le_bytes());
    out.extend_from_slice(&val.to_le_bytes());
}

fn gen(seed: u64, n: usize, scale: f32) -> Vec<f32> {
    let mut x = seed;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let u = ((x >> 33) as u32) as f32 / (u32::MAX as f32 * 0.5) - 1.0;
        out.push(u * scale);
    }
    out
}

fn f32_bytes(vals: &[f32]) -> Vec<u8> {
    vals.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn matrix_bytes(ty: GgmlType, rows: usize, cols: usize, vals: &[f32]) -> Vec<u8> {
    assert_eq!(vals.len(), rows * cols);
    match ty {
        GgmlType::F32 => f32_bytes(vals),
        GgmlType::Q8_0 => {
            assert!(cols.is_multiple_of(QK));
            let mut out = Vec::with_capacity(rows * cols / QK * Q8_0_BLOCK_BYTES);
            for (r, row) in vals.chunks_exact(cols).enumerate() {
                for (b, _block) in row.chunks_exact(QK).enumerate() {
                    let mut blk = [0u8; Q8_0_BLOCK_BYTES];
                    blk[..2].copy_from_slice(&0x3800u16.to_le_bytes());
                    for i in 0..QK {
                        let q = (((r + b + i + 1) % 17) as i32 - 8) as i8;
                        blk[2 + i] = q as u8;
                    }
                    out.extend_from_slice(&blk);
                }
            }
            out
        }
        other => panic!("unsupported synthetic type {other:?}"),
    }
}

fn expert_stack_bytes(
    ty: GgmlType,
    n_expert: usize,
    rows: usize,
    cols: usize,
    seed0: u64,
) -> Vec<u8> {
    let mut out = Vec::new();
    for e in 0..n_expert {
        let vals = gen(seed0 + e as u64 * 17, rows * cols, 0.08);
        out.extend_from_slice(&matrix_bytes(ty, rows, cols, &vals));
    }
    out
}

fn build_granite_gguf(ty: GgmlType, s: &GraniteScalars) -> Vec<u8> {
    let mut tensors: Vec<(String, Vec<u64>, GgmlType, Vec<u8>)> = Vec::new();
    let embedding = gen(101, GR_VOCAB * DIM, 0.35);
    tensors.push((
        String::from("token_embd.weight"),
        vec![DIM as u64, GR_VOCAB as u64],
        ty,
        matrix_bytes(ty, GR_VOCAB, DIM, &embedding),
    ));
    let output_norm: Vec<f32> = gen(102, DIM, 0.05).iter().map(|v| v + 1.0).collect();
    tensors.push((
        String::from("output_norm.weight"),
        vec![DIM as u64],
        GgmlType::F32,
        f32_bytes(&output_norm),
    ));
    for layer in 0..GR_LAYERS {
        let base = 1000u64 + layer as u64 * 100;
        let attn_norm: Vec<f32> = gen(base + 1, DIM, 0.05).iter().map(|v| v + 1.0).collect();
        let ffn_norm: Vec<f32> = gen(base + 2, DIM, 0.05).iter().map(|v| v + 1.0).collect();
        tensors.push((
            format!("blk.{layer}.attn_norm.weight"),
            vec![DIM as u64],
            GgmlType::F32,
            f32_bytes(&attn_norm),
        ));
        tensors.push((
            format!("blk.{layer}.ffn_norm.weight"),
            vec![DIM as u64],
            GgmlType::F32,
            f32_bytes(&ffn_norm),
        ));
        tensors.push((
            format!("blk.{layer}.attn_q.weight"),
            vec![DIM as u64, DIM as u64],
            ty,
            matrix_bytes(ty, DIM, DIM, &gen(base + 3, DIM * DIM, 0.15)),
        ));
        tensors.push((
            format!("blk.{layer}.attn_k.weight"),
            vec![DIM as u64, GR_KV_DIM as u64],
            ty,
            matrix_bytes(ty, GR_KV_DIM, DIM, &gen(base + 4, GR_KV_DIM * DIM, 0.15)),
        ));
        tensors.push((
            format!("blk.{layer}.attn_v.weight"),
            vec![DIM as u64, GR_KV_DIM as u64],
            ty,
            matrix_bytes(ty, GR_KV_DIM, DIM, &gen(base + 5, GR_KV_DIM * DIM, 0.15)),
        ));
        tensors.push((
            format!("blk.{layer}.attn_output.weight"),
            vec![DIM as u64, DIM as u64],
            ty,
            matrix_bytes(ty, DIM, DIM, &gen(base + 6, DIM * DIM, 0.15)),
        ));
        tensors.push((
            format!("blk.{layer}.ffn_gate_inp.weight"),
            vec![DIM as u64, N_EXPERT as u64],
            GgmlType::F32,
            f32_bytes(&gen(base + 7, N_EXPERT * DIM, 0.45)),
        ));
        tensors.push((
            format!("blk.{layer}.ffn_gate_exps.weight"),
            vec![DIM as u64, N_FF as u64, N_EXPERT as u64],
            ty,
            expert_stack_bytes(ty, N_EXPERT, N_FF, DIM, base + 10),
        ));
        tensors.push((
            format!("blk.{layer}.ffn_up_exps.weight"),
            vec![DIM as u64, N_FF as u64, N_EXPERT as u64],
            ty,
            expert_stack_bytes(ty, N_EXPERT, N_FF, DIM, base + 20),
        ));
        tensors.push((
            format!("blk.{layer}.ffn_down_exps.weight"),
            vec![N_FF as u64, DIM as u64, N_EXPERT as u64],
            ty,
            expert_stack_bytes(ty, N_EXPERT, DIM, N_FF, base + 30),
        ));
    }

    let mut kv = Vec::new();
    kv_str(&mut kv, "general.architecture", "granitemoe");
    kv_str(&mut kv, "general.name", "synthetic tiny granite moe");
    kv_u32(&mut kv, "granitemoe.block_count", GR_LAYERS as u32);
    kv_u32(&mut kv, "granitemoe.embedding_length", DIM as u32);
    kv_u32(&mut kv, "granitemoe.feed_forward_length", N_FF as u32);
    kv_u32(&mut kv, "granitemoe.expert_count", N_EXPERT as u32);
    kv_u32(&mut kv, "granitemoe.expert_used_count", TOP_K as u32);
    kv_u32(&mut kv, "granitemoe.attention.head_count", GR_HEADS as u32);
    kv_u32(
        &mut kv,
        "granitemoe.attention.head_count_kv",
        GR_KV_HEADS as u32,
    );
    kv_f32(
        &mut kv,
        "granitemoe.attention.layer_norm_rms_epsilon",
        GR_RMS_EPS,
    );
    kv_u32(&mut kv, "granitemoe.context_length", GR_MAX_SEQ as u32);
    kv_f32(&mut kv, "granitemoe.rope.freq_base", GR_ROPE_THETA);
    kv_u32(
        &mut kv,
        "granitemoe.rope.dimension_count",
        GR_HEAD_DIM as u32,
    );
    kv_u32(&mut kv, "granitemoe.vocab_size", GR_VOCAB as u32);
    kv_f32(&mut kv, "granitemoe.logit_scale", s.logit_scale);
    if let Some(v) = s.embedding {
        kv_f32(&mut kv, "granitemoe.embedding_scale", v);
    }
    if let Some(v) = s.residual {
        kv_f32(&mut kv, "granitemoe.residual_scale", v);
    }
    if let Some(v) = s.attention {
        kv_f32(&mut kv, "granitemoe.attention.scale", v);
    }
    let kv_count = 15
        + s.embedding.is_some() as u64
        + s.residual.is_some() as u64
        + s.attention.is_some() as u64;

    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    out.extend_from_slice(&kv_count.to_le_bytes());
    out.extend_from_slice(&kv);
    let mut offsets = Vec::with_capacity(tensors.len());
    let mut data_len = 0usize;
    for (_, _, _, bytes) in &tensors {
        data_len = data_len.div_ceil(32) * 32;
        offsets.push(data_len as u64);
        data_len += bytes.len();
    }
    for (i, (name, dims, tensor_ty, _)) in tensors.iter().enumerate() {
        push_str(&mut out, name);
        out.extend_from_slice(&(dims.len() as u32).to_le_bytes());
        for d in dims {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&tensor_ty.id().to_le_bytes());
        out.extend_from_slice(&offsets[i].to_le_bytes());
    }
    let data_start = out.len().div_ceil(32) * 32;
    out.resize(data_start + data_len, 0);
    for (i, (_, _, _, bytes)) in tensors.iter().enumerate() {
        let start = data_start + offsets[i] as usize;
        out[start..start + bytes.len()].copy_from_slice(bytes);
    }
    out
}

type ReadLog = Arc<Mutex<Vec<(u64, u64)>>>;
type ByteRanges = Vec<(u64, u64)>;

#[derive(Clone)]
struct MemStore {
    bytes: Arc<Vec<u8>>,
    reads: ReadLog,
}

impl ShardStore for MemStore {
    fn shard_count(&self) -> u32 {
        1
    }
    fn size(&mut self, shard: u32) -> Result<u64, StorageError> {
        if shard == 0 {
            Ok(self.bytes.len() as u64)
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
        self.reads.lock().unwrap().push((offset, buf.len() as u64));
        let start = offset as usize;
        let end = start
            .checked_add(buf.len())
            .ok_or(StorageError::Corrupt("short read"))?;
        if end > self.bytes.len() {
            return Err(StorageError::Corrupt("short read"));
        }
        buf.copy_from_slice(&self.bytes[start..end]);
        Ok(())
    }
}

fn open_provider(bytes: &[u8], budget: u64, frame: u32) -> (PagedWeights<'static>, ReadLog) {
    let reads = Arc::new(Mutex::new(Vec::new()));
    let store = MemStore {
        bytes: Arc::new(bytes.to_vec()),
        reads: reads.clone(),
    };
    let provider = PagedWeights::open(
        Box::new(store),
        CacheConfig {
            budget_bytes: budget,
            max_frame_bytes: frame,
        },
        &HeaderLimits::default(),
    )
    .unwrap();
    (provider, reads)
}

fn opts() -> SessionOptions {
    SessionOptions {
        context_len: GR_MAX_SEQ,
        max_bytes: u64::MAX,
        kv_type: KvType::F32,
    }
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|v| v.to_bits()).collect()
}

fn argmax(v: &[f32]) -> u32 {
    let mut best = 0usize;
    for i in 1..v.len() {
        if v[i] > v[best] {
            best = i;
        }
    }
    best as u32
}

fn run_resident_granite(bytes: &[u8], prompt: &[u32], steps: usize) -> Vec<Vec<u32>> {
    let gguf = Gguf::parse(bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .prefill(prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let mut out = Vec::new();
    let mut tok = argmax(session.logits());
    for step in 0..steps {
        out.push(bits(session.logits()));
        if step + 1 < steps {
            session
                .decode(tok, &Scalar, &InlinePool, &mut NoHook)
                .unwrap();
            tok = argmax(session.logits());
        }
    }
    out
}

fn assert_granite_paged_matches_resident(ty: GgmlType) {
    let bytes = build_granite_gguf(ty, &test_scalars());
    let prompt = [1u32, 4, 2, 7, 3];
    let resident = run_resident_granite(&bytes, &prompt, 4);

    let (mut provider, _) = open_provider(&bytes, 1024 * 1024, 64 * 1024);
    let model = Model::load_paged(&mut provider).unwrap();
    assert!(model.is_paged());
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    let mut tok = argmax(session.logits());
    for (step, expected) in resident.iter().enumerate() {
        let got = bits(session.logits());
        assert_eq!(
            &got, expected,
            "paged granite {ty:?} logits differ at step {step}"
        );
        if step + 1 < 4 {
            session
                .decode_paged(tok, &Scalar, &InlinePool, &mut NoHook, &mut provider)
                .unwrap();
            tok = argmax(session.logits());
        }
    }
    assert_eq!(provider.stats().pinned_bytes, 0);
}

#[test]
fn granite_paged_cpu_matches_resident_bit_for_bit() {
    assert_granite_paged_matches_resident(GgmlType::F32);
    assert_granite_paged_matches_resident(GgmlType::Q8_0);
}

fn selected_expert_slices(
    gguf: &Gguf<'_>,
    layer: usize,
    names: &[&str],
    selected: &[u16],
) -> (ByteRanges, ByteRanges) {
    let mut selected_ranges = Vec::new();
    let mut unselected_ranges = Vec::new();
    for name in names {
        let tensor_name = format!("blk.{layer}.{name}");
        let t = gguf.tensor(&tensor_name).unwrap();
        let per_expert = (t.data.len() as u64) / (N_EXPERT as u64);
        for e in 0..N_EXPERT as u16 {
            let range = (t.offset + u64::from(e) * per_expert, per_expert);
            if selected.contains(&e) {
                selected_ranges.push(range);
            } else {
                unselected_ranges.push(range);
            }
        }
    }
    (selected_ranges, unselected_ranges)
}

#[test]
fn paged_expert_ffn_reads_only_selected_expert_spans() {
    let bytes = build_granite_gguf(GgmlType::F32, &test_scalars());
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let cfg = MoeConfig {
        n_expert: N_EXPERT as u16,
        n_expert_used: TOP_K as u16,
        n_ff_exp: N_FF as u32,
        n_ff_shexp: 0,
        gating: GatingFunc::Softmax,
        norm_topk: true,
        weight_scale: 0.0,
        shared_gate: false,
    };
    let router = gguf
        .tensor("blk.0.ffn_gate_inp.weight")
        .unwrap()
        .as_matrix()
        .unwrap();
    let backend: &dyn Backend = &Scalar;
    let counters = backend_api::OpCounters::new();
    let exec = CpuExecutor::new(backend, &counters);
    let x: Vec<f32> = (0..DIM).map(|i| (i as f32 * 0.13 - 1.7) * 0.4).collect();
    let mut logits = vec![0.0f32; N_EXPERT];
    exec.matmul(&router, &x, None, None, 1, 0..N_EXPERT, &mut logits);
    let mut r = Route::empty();
    route(&cfg, &logits, &mut r).unwrap();
    assert_eq!(r.len as usize, TOP_K);
    let selected: Vec<u16> = r.choices().iter().map(|c| c.expert).collect();

    let gate_r = ExpertTensorRef::load(&gguf, "blk.0.ffn_gate_exps.weight").unwrap();
    let up_r = ExpertTensorRef::load(&gguf, "blk.0.ffn_up_exps.weight").unwrap();
    let down_r = ExpertTensorRef::load(&gguf, "blk.0.ffn_down_exps.weight").unwrap();
    let mut gate = vec![0.0f32; N_FF];
    let mut up = vec![0.0f32; N_FF];
    let mut tmp = vec![0.0f32; DIM];
    let mut resident_out = vec![0.0f32; DIM];
    let mut scratch = MoeScratch {
        gate: &mut gate,
        up: &mut up,
        expert_out: &mut tmp,
        q8_d: &mut [],
        q8_h: &mut [],
    };
    inference_core::moe::expert_ffn(
        &exec,
        &x,
        &cfg,
        &r,
        &gate_r,
        &up_r,
        &down_r,
        &mut scratch,
        &mut resident_out,
    )
    .unwrap();

    // Fresh provider with an empty cache so every read is attributable.
    let (mut provider, reads) = open_provider(&bytes, 128 * 1024, 1024);
    let gate_p = ExpertTensorRef::load_paged(&provider, "blk.0.ffn_gate_exps.weight").unwrap();
    let up_p = ExpertTensorRef::load_paged(&provider, "blk.0.ffn_up_exps.weight").unwrap();
    let down_p = ExpertTensorRef::load_paged(&provider, "blk.0.ffn_down_exps.weight").unwrap();
    reads.lock().unwrap().clear();
    let mut gate = vec![0.0f32; N_FF];
    let mut up = vec![0.0f32; N_FF];
    let mut tmp = vec![0.0f32; DIM];
    let mut paged_out = vec![0.0f32; DIM];
    let mut scratch = MoeScratch {
        gate: &mut gate,
        up: &mut up,
        expert_out: &mut tmp,
        q8_d: &mut [],
        q8_h: &mut [],
    };
    expert_ffn_paged(
        &exec,
        &x,
        &cfg,
        &r,
        &gate_p,
        &up_p,
        &down_p,
        &mut provider,
        &mut scratch,
        &mut paged_out,
    )
    .unwrap();
    assert_eq!(provider.stats().pinned_bytes, 0);
    let (selected_ranges, unselected_ranges) = selected_expert_slices(
        &gguf,
        0,
        &[
            "ffn_gate_exps.weight",
            "ffn_up_exps.weight",
            "ffn_down_exps.weight",
        ],
        &selected,
    );
    {
        let log = reads.lock().unwrap();
        assert!(!log.is_empty(), "paged expert ffn must read selected spans");
        for &(off, len) in log.iter() {
            for &(bad_off, bad_len) in &unselected_ranges {
                assert!(
                    off + len <= bad_off || bad_off + bad_len <= off,
                    "read [{off}, {}) touched unselected expert bytes [{bad_off}, {})",
                    off + len,
                    bad_off + bad_len
                );
            }
            assert!(
                selected_ranges
                    .iter()
                    .any(|&(so, sl)| off >= so && off + len <= so + sl),
                "read [{off}, {}) outside selected expert spans",
                off + len
            );
        }
    }
    for (a, b) in paged_out.iter().zip(&resident_out) {
        assert_eq!(a.to_bits(), b.to_bits());
    }

    // Rejected expert routes fail before touching storage or pinning.
    let mut bad = r;
    bad.choices[0].expert = N_EXPERT as u16;
    reads.lock().unwrap().clear();
    let before = provider.stats().pinned_bytes;
    let mut scratch = MoeScratch {
        gate: &mut gate,
        up: &mut up,
        expert_out: &mut tmp,
        q8_d: &mut [],
        q8_h: &mut [],
    };
    let err = expert_ffn_paged(
        &exec,
        &x,
        &cfg,
        &bad,
        &gate_p,
        &up_p,
        &down_p,
        &mut provider,
        &mut scratch,
        &mut paged_out,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        inference_core::moe::MoeError::InvalidExpert { .. }
    ));
    assert!(reads.lock().unwrap().is_empty());
    assert_eq!(provider.stats().pinned_bytes, before);
}

#[derive(Clone, Debug, Default)]
struct AccelControl {
    prepare_region_calls: u64,
    allocate_calls: u64,
    free_calls: u64,
    submit_calls: u64,
    wait_calls: u64,
    fail_at_submit: Option<u64>,
    timeout_at_wait: Option<u64>,
    last_region: Option<PreparedRegionRequest>,
}

struct RecordingBackend {
    inner: Rc<RefCell<MockAccel>>,
    control: Rc<RefCell<AccelControl>>,
}

impl RecordingBackend {
    fn new(config: MockConfig, control: Rc<RefCell<AccelControl>>) -> Self {
        Self {
            inner: Rc::new(RefCell::new(MockAccel::new(config))),
            control,
        }
    }

    fn with_inner(inner: Rc<RefCell<MockAccel>>, control: Rc<RefCell<AccelControl>>) -> Self {
        Self { inner, control }
    }
}

impl AcceleratorBackend for RecordingBackend {
    fn capabilities(&self) -> Capabilities {
        self.inner.borrow().capabilities()
    }
    fn device_class(&self) -> DeviceClass {
        AcceleratorBackend::device_class(&*self.inner.borrow())
    }
    fn allocate(&mut self, request: BufferRequest) -> Result<TensorHandle, BackendError> {
        let result = AcceleratorBackend::allocate(&mut *self.inner.borrow_mut(), request);
        if result.is_ok() {
            self.control.borrow_mut().allocate_calls += 1;
        }
        result
    }
    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        let result = AcceleratorBackend::free(&mut *self.inner.borrow_mut(), handle);
        if result.is_ok() {
            self.control.borrow_mut().free_calls += 1;
        }
        result
    }
    fn write(&mut self, handle: TensorHandle, offset: u64, src: &[u8]) -> Result<(), BackendError> {
        AcceleratorBackend::write(&mut *self.inner.borrow_mut(), handle, offset, src)
    }
    fn read(&self, handle: TensorHandle, offset: u64, dst: &mut [u8]) -> Result<(), BackendError> {
        AcceleratorBackend::read(&*self.inner.borrow(), handle, offset, dst)
    }
    fn submit_graph(
        &mut self,
        graph: &OpGraph<'_>,
        io: &mut dyn GraphIo,
        policy: FallbackPolicy,
    ) -> Result<Submission, BackendError> {
        {
            let mut ctl = self.control.borrow_mut();
            ctl.submit_calls += 1;
            if ctl.fail_at_submit == Some(ctl.submit_calls) {
                return Err(BackendError::Device("injected moe submit failure"));
            }
        }
        AcceleratorBackend::submit_graph(&mut *self.inner.borrow_mut(), graph, io, policy)
    }
    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        AcceleratorBackend::poll(&*self.inner.borrow(), fence)
    }
    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError> {
        {
            let mut ctl = self.control.borrow_mut();
            ctl.wait_calls += 1;
            if ctl.timeout_at_wait == Some(ctl.wait_calls) {
                return Err(BackendError::Timeout {
                    fence,
                    waited_ticks: timeout.max_ticks,
                });
            }
        }
        AcceleratorBackend::wait(&mut *self.inner.borrow_mut(), fence, timeout)
    }
    fn prepared_weight_bytes(&self, request: &WeightRequest) -> Result<u64, BackendError> {
        AcceleratorBackend::prepared_weight_bytes(&*self.inner.borrow(), request)
    }
    fn prepare_weight(
        &mut self,
        request: &WeightRequest,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        AcceleratorBackend::prepare_weight(&mut *self.inner.borrow_mut(), request, data)
    }
    fn prepared_region_bytes(&self, request: &PreparedRegionRequest) -> Result<u64, BackendError> {
        AcceleratorBackend::prepared_region_bytes(&*self.inner.borrow(), request)
    }
    fn prepare_weight_region(
        &mut self,
        request: &PreparedRegionRequest,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        let result =
            AcceleratorBackend::prepare_weight_region(&mut *self.inner.borrow_mut(), request, data);
        if result.is_ok() {
            let mut ctl = self.control.borrow_mut();
            ctl.prepare_region_calls += 1;
            ctl.last_region = Some(*request);
        }
        result
    }
    fn quarantine(&mut self) -> Result<(), BackendError> {
        AcceleratorBackend::quarantine(&mut *self.inner.borrow_mut())
    }
}

struct LedgerMemory {
    charged: Rc<Cell<u64>>,
}

impl BackendMemory for LedgerMemory {
    fn admit_and_charge(&mut self, bytes: u64) -> bool {
        self.charged.set(self.charged.get().saturating_add(bytes));
        true
    }
    fn release(&mut self, bytes: u64) {
        self.charged.set(self.charged.get().saturating_sub(bytes));
    }
}

fn f32_config(fallback: FallbackPolicy, max_wait_ticks: u64) -> AcceleratorConfig {
    AcceleratorConfig {
        allow_f32_matmul: true,
        allow_numeric_change: true,
        fallback,
        max_wait_ticks,
        ..AcceleratorConfig::default()
    }
}

fn q8_config(fallback: FallbackPolicy, max_wait_ticks: u64) -> AcceleratorConfig {
    AcceleratorConfig {
        allow_q8_0_f32_matmul: true,
        allow_numeric_change: true,
        fallback,
        max_wait_ticks,
        ..AcceleratorConfig::default()
    }
}

fn mock_config(q8_f32: bool, latency_ticks: u64) -> MockConfig {
    MockConfig {
        capabilities: MockI8Capabilities {
            q8_0_f32_activation: q8_f32,
            ..MockI8Capabilities::default()
        },
        latency_ticks,
        ..MockConfig::default()
    }
}

fn attach_accel(
    session: &mut Session<'_, '_>,
    backend: RecordingBackend,
    config: AcceleratorConfig,
    charged: Rc<Cell<u64>>,
) {
    session
        .attach_accelerator(
            Box::new(backend),
            config,
            Box::new(LedgerMemory { charged }),
        )
        .unwrap();
}

fn win_policy() -> PlacementPolicy {
    let mut costs = PlacementCosts::default();
    let phase = PlacementPhaseCosts {
        cpu: {
            let mut b = BackendCosts::default();
            b.timing[OpKind::MatMul.index()] = Some(OpTimingSample::new(4_000, 1));
            b
        },
        accelerator: {
            let mut b = BackendCosts::default();
            b.timing[OpKind::MatMul.index()] = Some(OpTimingSample::new(1_000, 1));
            b
        },
    };
    costs.prefill = phase;
    costs.decode = phase;
    PlacementPolicy {
        prefill: PlacementMode::HybridAutomatic,
        decode: PlacementMode::HybridAutomatic,
        costs,
        ..PlacementPolicy::default()
    }
}

fn tensor_expert_id(gguf: &Gguf<'_>, offset: u64, len: u64) -> Option<(String, u16)> {
    for t in gguf.tensors() {
        if t.n_dims == 3 && offset >= t.offset && offset + len <= t.offset + t.data.len() as u64 {
            let per_expert = (t.data.len() as u64) / N_EXPERT as u64;
            let local = offset - t.offset;
            let expert = (local / per_expert) as u16;
            assert!(
                local % per_expert + len <= per_expert,
                "read [{offset}, {}) spans two expert slices of {}",
                offset + len,
                t.name
            );
            return Some((t.name.to_string(), expert));
        }
    }
    None
}

fn assert_only_selected_experts_read(log: &[(u64, u64)], gguf: &Gguf<'_>) {
    let mut per_tensor: Vec<(String, Vec<u16>, u64)> = Vec::new();
    for &(offset, len) in log {
        if let Some((name, expert)) = tensor_expert_id(gguf, offset, len) {
            if !name.contains("ffn_gate_exps")
                && !name.contains("ffn_up_exps")
                && !name.contains("ffn_down_exps")
            {
                continue;
            }
            let entry = match per_tensor.iter_mut().find(|(n, _, _)| *n == name) {
                Some(entry) => entry,
                None => {
                    per_tensor.push((name, Vec::new(), 0));
                    per_tensor.last_mut().unwrap()
                }
            };
            if !entry.1.contains(&expert) {
                entry.1.push(expert);
            }
            entry.2 += len;
        }
    }
    assert!(
        !per_tensor.is_empty(),
        "expert accelerator path read no expert bytes"
    );
    for (name, experts, bytes) in per_tensor {
        assert_eq!(
            experts.len(),
            TOP_K,
            "{name} read experts {experts:?}, expected only {TOP_K} selected"
        );
        let t = gguf.tensor(&name).unwrap();
        let per_expert = (t.data.len() as u64) / N_EXPERT as u64;
        assert_eq!(
            bytes,
            per_expert * TOP_K as u64,
            "{name} read {bytes} bytes, expected only selected expert slices"
        );
    }
}

fn cpu_paged_logits(
    bytes: &[u8],
    prompt: &[u32],
    next: Option<u32>,
) -> (Vec<u32>, Option<Vec<u32>>) {
    let (mut provider, _) = open_provider(bytes, 1024 * 1024, 64 * 1024);
    let model = Model::load_paged(&mut provider).unwrap();
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .prefill_paged(prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    let prefill = bits(session.logits());
    let decode = next.map(|tok| {
        session
            .decode_paged(tok, &Scalar, &InlinePool, &mut NoHook, &mut provider)
            .unwrap();
        bits(session.logits())
    });
    (prefill, decode)
}

#[test]
fn granite_paged_f32_accelerator_exact_region_path_and_selected_reads() {
    let bytes = build_granite_gguf(GgmlType::F32, &test_scalars());
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let (cpu_prefill, cpu_decode) = cpu_paged_logits(&bytes, &[1], Some(2));

    let (mut provider, reads) = open_provider(&bytes, 1024 * 1024, 1024);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(AccelControl::default()));
    let backend = RecordingBackend::new(mock_config(false, 0), control.clone());
    let charged = Rc::new(Cell::new(0u64));
    let mut session = Session::new(&model, opts()).unwrap();
    attach_accel(
        &mut session,
        backend,
        f32_config(FallbackPolicy::DISABLED, 1000),
        charged.clone(),
    );
    let plan = Session::plan_with_accelerator(
        &model,
        &opts(),
        &MockAccel::new(mock_config(false, 0)),
        &f32_config(FallbackPolicy::DISABLED, 1000),
    )
    .unwrap();
    assert!(plan.accelerator().prepared_weight_bytes() > 0);
    assert!(plan.accelerator().activation_device_bytes() > 0);

    reads.lock().unwrap().clear();
    session
        .prefill_paged(&[1], &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(bits(session.logits()), cpu_prefill);
    {
        let log = reads.lock().unwrap();
        assert_only_selected_experts_read(&log, &gguf);
    }
    session
        .decode_paged(2, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(bits(session.logits()), cpu_decode.unwrap());
    assert_eq!(session.fallback_counts().total(), 0);
    let ctl = control.borrow().clone();
    assert!(
        ctl.prepare_region_calls >= (GR_LAYERS * 3 * TOP_K) as u64,
        "expected accelerator expert regions to be prepared"
    );
    let last = ctl.last_region.unwrap();
    assert!(last.row_end > last.row_start && last.row_end <= last.rows);
    assert!(last.source_len_bytes <= u64::from(last.rows) * u64::from(last.cols) * 4);
    let report = session.backend_execution_report();
    assert!(report.matmul_ops_per_backend[1] > 0);
    assert!(report.node_ops_per_backend[1] > 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(session.accelerator_memory(), 0);
    assert_eq!(charged.get(), 0);
}

#[test]
fn granite_paged_retention_distinguishes_experts_with_same_rows() {
    let bytes = build_granite_gguf(GgmlType::F32, &test_scalars());
    let (cpu_prefill, cpu_decode) = cpu_paged_logits(&bytes, &[1, 2], Some(3));
    let (mut provider, _) = open_provider(&bytes, 1024 * 1024, 64 * 1024);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(AccelControl::default()));
    let backend = RecordingBackend::new(mock_config(false, 0), control.clone());
    let charged = Rc::new(Cell::new(0u64));
    let mut session = Session::new(&model, opts()).unwrap();
    let report = session
        .attach_accelerator_with_policy(
            Box::new(backend),
            f32_config(FallbackPolicy::DISABLED, 1000),
            Box::new(LedgerMemory { charged }),
            win_policy(),
        )
        .unwrap();
    assert_eq!(report.prepared_weights, 0);
    session
        .prefill_paged(&[1, 2], &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(bits(session.logits()), cpu_prefill);
    // With frame=64K each expert tensor region has the same row span for
    // every expert. If the retained-region key omitted the expert index, the
    // second selected expert would reuse the first expert's prepared handle.
    assert!(
        control.borrow().prepare_region_calls >= (GR_LAYERS * 3 * TOP_K) as u64,
        "expected distinct retained expert regions, got {:?}",
        control.borrow()
    );
    assert!(session.paged_accel_retained_regions() > 0);
    session
        .decode_paged(3, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(bits(session.logits()), cpu_decode.unwrap());
    assert_eq!(session.fallback_counts().total(), 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert_eq!(
        session.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );
    assert_eq!(session.accelerator_memory(), 0);
}

#[test]
fn granite_paged_q8_0_contract_and_expert_refusal_rules() {
    let bytes = build_granite_gguf(GgmlType::Q8_0, &test_scalars());
    let (mut provider, _) = open_provider(&bytes, 1024 * 1024, 64 * 1024);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(AccelControl::default()));
    let backend = RecordingBackend::new(mock_config(true, 0), control.clone());
    let charged = Rc::new(Cell::new(0u64));
    let mut session = Session::new(&model, opts()).unwrap();
    attach_accel(
        &mut session,
        backend,
        q8_config(FallbackPolicy::DISABLED, 1000),
        charged,
    );
    session
        .prefill_paged(&[1], &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert!(session.logits().iter().all(|v| v.is_finite()));
    assert_eq!(session.fallback_counts().total(), 0);
    assert!(session.backend_execution_report().matmul_ops_per_backend[1] > 0);
    assert!(control.borrow().prepare_region_calls > 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert_eq!(
        session.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );
    assert_eq!(session.accelerator_memory(), 0);

    // Q8_0 f32-activation expert failure is a typed NumericalRefusal and
    // never falls back to the CPU SDOT path.
    let (mut provider, _) = open_provider(&bytes, 1024 * 1024, 64 * 1024);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(AccelControl::default()));
    control.borrow_mut().fail_at_submit = Some(5); // first selected-expert gate submit
    let backend = RecordingBackend::new(mock_config(true, 0), control.clone());
    let charged = Rc::new(Cell::new(0u64));
    let mut session = Session::new(&model, opts()).unwrap();
    attach_accel(
        &mut session,
        backend,
        q8_config(FallbackPolicy::PER_OP_ALLOW_NUMERIC_CHANGE, 1000),
        charged,
    );
    let err = session
        .prefill_paged(&[1], &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::NumericalRefusal,
        })
    );
    assert_eq!(session.fallback_counts().total(), 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert_eq!(session.accelerator_inflight_table().active, 0);
    assert!(control.borrow().prepare_region_calls > 0);
}

#[test]
fn granite_paged_f32_expert_failure_falls_back_once_and_matches_cpu() {
    let bytes = build_granite_gguf(GgmlType::F32, &test_scalars());
    let (cpu_prefill, _) = cpu_paged_logits(&bytes, &[1], None);
    let (mut provider, _) = open_provider(&bytes, 1024 * 1024, 64 * 1024);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(AccelControl::default()));
    control.borrow_mut().fail_at_submit = Some(5); // first selected-expert gate submit
    let backend = RecordingBackend::new(mock_config(false, 0), control.clone());
    let charged = Rc::new(Cell::new(0u64));
    let mut session = Session::new(&model, opts()).unwrap();
    attach_accel(
        &mut session,
        backend,
        f32_config(FallbackPolicy::PER_OP_EXACT, 1000),
        charged,
    );
    session
        .prefill_paged(&[1], &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(bits(session.logits()), cpu_prefill);
    let fallback = session.fallback_counts();
    assert_eq!(
        fallback.get(OpKind::MatMul, FallbackReason::SubmissionRejected),
        1
    );
    assert_eq!(fallback.total(), 1);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert!(session.backend_execution_report().matmul_ops_per_backend[1] > 0);
    assert_eq!(
        session.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );
}

#[test]
fn granite_paged_expert_timeout_retains_pin_until_quarantine() {
    let bytes = build_granite_gguf(GgmlType::F32, &test_scalars());
    let (mut provider, _) = open_provider(&bytes, 1024 * 1024, 64 * 1024);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(AccelControl::default()));
    let inner = Rc::new(RefCell::new(MockAccel::new(mock_config(false, 100))));
    let backend = RecordingBackend::with_inner(inner.clone(), control.clone());
    let charged = Rc::new(Cell::new(0u64));
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            f32_config(FallbackPolicy::DISABLED, 0),
            Box::new(LedgerMemory {
                charged: charged.clone(),
            }),
        )
        .unwrap();
    control.borrow_mut().timeout_at_wait = Some(5); // first expert region wait
    let err = session
        .prefill_paged(&[1], &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Timeout,
        })
    );
    assert!(provider.stats().pinned_bytes > 0);
    let table = session.accelerator_inflight_table();
    assert_eq!((table.capacity, table.active, table.free), (1, 1, 0));
    assert!(table.slots[0].has_source_pin);
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::QuarantinedPending);
    assert_eq!(detach.freed_handles, 0);
    assert!(charged.get() > 0);
    inner.borrow_mut().quarantine();
    let report = session.quarantine_accelerator().unwrap();
    assert_eq!(report.outcome, AcceleratorDetachOutcome::Released);
    assert!(report.freed_handles > 0);
    assert_eq!(report.retained_handles, 0);
    assert_eq!(charged.get(), 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    let mock = inner.borrow();
    assert_eq!(mock.live_bytes(), 0);
    assert_eq!(mock.free_count(), mock.alloc_count());
}

struct CancelOnCall {
    calls: usize,
    cancel_at: usize,
    cancelled_layer: Option<usize>,
    reads: ReadLog,
    read_snapshot: usize,
    control: Option<Rc<RefCell<AccelControl>>>,
    submit_snapshot: u64,
}

impl CancelOnCall {
    fn new(cancel_at: usize, reads: ReadLog, control: Option<Rc<RefCell<AccelControl>>>) -> Self {
        Self {
            calls: 0,
            cancel_at,
            cancelled_layer: None,
            reads,
            read_snapshot: 0,
            control,
            submit_snapshot: 0,
        }
    }
}

impl StepHook for CancelOnCall {
    fn between_layers(&mut self, layer: usize) -> bool {
        self.calls += 1;
        if self.calls == self.cancel_at {
            self.cancelled_layer = Some(layer);
            self.read_snapshot = self.reads.lock().unwrap().len();
            if let Some(control) = &self.control {
                self.submit_snapshot = control.borrow().submit_calls;
            }
            return false;
        }
        true
    }
}

#[test]
fn granite_paged_moe_cancels_between_expert_tiles_cpu_and_accelerator() {
    let bytes = build_granite_gguf(GgmlType::F32, &test_scalars());
    for use_accelerator in [false, true] {
        // Frame 64K gives one tile per attention projection and expert matrix:
        // layer 0 start + Q/K/V/attn_output hooks are calls 1..=5, gate is 6,
        // and up is 7, so cancellation lands inside layer 0's expert FFN.
        let (mut provider, reads) = open_provider(&bytes, 1024 * 1024, 64 * 1024);
        let model = Model::load_paged(&mut provider).unwrap();
        reads.lock().unwrap().clear();
        let control = Rc::new(RefCell::new(AccelControl::default()));
        let charged = Rc::new(Cell::new(0u64));
        let mut session = Session::new(&model, opts()).unwrap();
        if use_accelerator {
            let backend = RecordingBackend::new(mock_config(false, 0), control.clone());
            attach_accel(
                &mut session,
                backend,
                f32_config(FallbackPolicy::DISABLED, 1000),
                charged.clone(),
            );
        }
        let mut hook =
            CancelOnCall::new(7, reads.clone(), use_accelerator.then(|| control.clone()));
        let err = session
            .prefill_paged(&[1], &Scalar, &InlinePool, &mut hook, &mut provider)
            .unwrap_err();
        assert_eq!(err, InferenceError::Cancelled);
        assert_eq!(hook.cancelled_layer, Some(0));
        let partial_reads = reads.lock().unwrap().len();
        assert!(partial_reads > 0);
        assert_eq!(
            partial_reads, hook.read_snapshot,
            "no storage reads may happen after cancellation"
        );
        assert_eq!(provider.stats().pinned_bytes, 0);
        if use_accelerator {
            assert_eq!(
                control.borrow().submit_calls,
                hook.submit_snapshot,
                "no accelerator submissions may happen after cancellation"
            );
            let partial_submits = control.borrow().submit_calls;
            assert!(partial_submits > 0);
            assert_eq!(session.accelerator_inflight_table().active, 0);
            assert_eq!(
                session.detach_accelerator().unwrap().outcome,
                AcceleratorDetachOutcome::Released
            );
            assert_eq!(charged.get(), 0);
            assert_eq!(session.accelerator_memory(), 0);

            let (mut full_provider, full_reads) = open_provider(&bytes, 1024 * 1024, 64 * 1024);
            let full_model = Model::load_paged(&mut full_provider).unwrap();
            full_reads.lock().unwrap().clear();
            let full_control = Rc::new(RefCell::new(AccelControl::default()));
            let full_charged = Rc::new(Cell::new(0u64));
            let mut full = Session::new(&full_model, opts()).unwrap();
            let backend = RecordingBackend::new(mock_config(false, 0), full_control.clone());
            attach_accel(
                &mut full,
                backend,
                f32_config(FallbackPolicy::DISABLED, 1000),
                full_charged,
            );
            full.prefill_paged(&[1], &Scalar, &InlinePool, &mut NoHook, &mut full_provider)
                .unwrap();
            assert!(partial_reads < full_reads.lock().unwrap().len());
            assert!(partial_submits < full_control.borrow().submit_calls);
        } else {
            let (mut full_provider, full_reads) = open_provider(&bytes, 1024 * 1024, 64 * 1024);
            let full_model = Model::load_paged(&mut full_provider).unwrap();
            full_reads.lock().unwrap().clear();
            let mut full = Session::new(&full_model, opts()).unwrap();
            full.prefill_paged(&[1], &Scalar, &InlinePool, &mut NoHook, &mut full_provider)
                .unwrap();
            assert!(partial_reads < full_reads.lock().unwrap().len());
        }
    }
}
