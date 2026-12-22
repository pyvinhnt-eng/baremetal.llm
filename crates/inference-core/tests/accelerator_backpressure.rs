//! Phase 21 M5: bounded in-flight submission table, explicit backpressure and
//! refusal paths, and quarantine release discipline.

use std::cell::RefCell;
use std::rc::Rc;

use backend_api::{
    AcceleratorBackend, BackendError, BufferRequest, Capabilities, DeviceClass, FallbackPolicy,
    FenceId, FenceState, GraphIo, OpGraph, OpKind, PreparedRegionRequest, Submission, TensorHandle,
    Timeout, WeightRequest,
};
use backend_scalar::Scalar;
use inference_core::memory::{BackendMemory, DEFAULT_INFLIGHT_CAPACITY};
use inference_core::{
    AcceleratorConfig, AcceleratorDetachOutcome, AcceleratorFailure, AcceleratorFailureReason,
    FallbackReason, InferenceError, KvType, Model, NoHook, Session, SessionOptions,
};
use mock_accel::{MockAccel, MockConfig, MockI8Capabilities};
use model_format::{Gguf, Limits};
use paged_weights::{CacheConfig, HeaderLimits, PagedWeights, RowSpan, ShardStore};
use platform_api::InlinePool;
use storage_api::StorageError;

const VOCAB: usize = 16;
const DIM: usize = 64;
const HIDDEN: usize = 96;
const N_HEADS: usize = 2;
const N_KV_HEADS: usize = 1;
const HEAD_DIM: usize = DIM / N_HEADS;
const MAX_SEQ: usize = 64;
const KV_DIM: usize = N_KV_HEADS * HEAD_DIM;

#[derive(Clone, Debug, Default)]
struct Control {
    allocate_calls: u64,
    free_calls: u64,
    submit_calls: u64,
    prepare_calls: u64,
    prepare_region_calls: u64,
    fail_next_submit: bool,
    timeout_next_wait: bool,
    poll_invalid_fence: bool,
    quarantine_unsupported: bool,
    fail_frees_remaining: u64,
}

struct SharedBackend {
    inner: Rc<RefCell<MockAccel>>,
    control: Rc<RefCell<Control>>,
}

impl SharedBackend {
    fn new(config: MockConfig, control: Rc<RefCell<Control>>) -> Self {
        Self {
            inner: Rc::new(RefCell::new(MockAccel::new(config))),
            control,
        }
    }

    fn with_inner(inner: Rc<RefCell<MockAccel>>, control: Rc<RefCell<Control>>) -> Self {
        Self { inner, control }
    }
}

impl AcceleratorBackend for SharedBackend {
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
        if self.control.borrow().fail_frees_remaining > 0 {
            self.control.borrow_mut().fail_frees_remaining -= 1;
            return Err(BackendError::Device("injected backpressure free failure"));
        }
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
            if ctl.fail_next_submit {
                ctl.fail_next_submit = false;
                return Err(BackendError::Device("injected backpressure submit failure"));
            }
            ctl.submit_calls += 1;
        }
        AcceleratorBackend::submit_graph(&mut *self.inner.borrow_mut(), graph, io, policy)
    }
    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        if self.control.borrow().poll_invalid_fence {
            return Err(BackendError::InvalidFence(fence));
        }
        AcceleratorBackend::poll(&*self.inner.borrow(), fence)
    }
    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError> {
        if self.control.borrow().timeout_next_wait {
            self.control.borrow_mut().timeout_next_wait = false;
            return Err(BackendError::Timeout {
                fence,
                waited_ticks: timeout.max_ticks,
            });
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
        let result =
            AcceleratorBackend::prepare_weight(&mut *self.inner.borrow_mut(), request, data);
        if result.is_ok() {
            self.control.borrow_mut().prepare_calls += 1;
        }
        result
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
            self.control.borrow_mut().prepare_region_calls += 1;
        }
        result
    }
    fn release_fence(&mut self, fence: FenceId) -> Result<(), BackendError> {
        AcceleratorBackend::release_fence(&mut *self.inner.borrow_mut(), fence)
    }
    fn quarantine(&mut self) -> Result<(), BackendError> {
        if self.control.borrow().quarantine_unsupported {
            return Err(BackendError::UnsupportedCapability("no reset"));
        }
        AcceleratorBackend::quarantine(&mut *self.inner.borrow_mut())
    }
}

struct CountingMemory {
    charged: Rc<RefCell<u64>>,
    admit_calls: Rc<RefCell<u64>>,
    refuse_at: Rc<RefCell<Option<u64>>>,
}

impl BackendMemory for CountingMemory {
    fn admit_and_charge(&mut self, bytes: u64) -> bool {
        let mut calls = self.admit_calls.borrow_mut();
        *calls += 1;
        if *self.refuse_at.borrow() == Some(*calls) {
            return false;
        }
        *self.charged.borrow_mut() += bytes;
        true
    }
    fn release(&mut self, bytes: u64) {
        *self.charged.borrow_mut() -= bytes;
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

fn tensor_bytes(ty: u32, rows: usize, cols: usize, seed: u64) -> Vec<u8> {
    if ty == 0 {
        gen_f32(seed, rows * cols)
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    } else {
        let mut out = vec![0u8; rows * (cols / 32) * 34];
        for row in 0..rows {
            for block in 0..cols / 32 {
                let base = row * (cols / 32) * 34 + block * 34;
                out[base..base + 2].copy_from_slice(&0x3800u16.to_le_bytes());
                for i in 0..32 {
                    let q = (((row + block + i + seed as usize) % 19) as i32 - 9) as i8;
                    out[base + 2 + i] = q as u8;
                }
            }
        }
        out
    }
}

fn build_llama(proj_ty: u32, n_layers: usize) -> Vec<u8> {
    struct Entry {
        name: String,
        dims: Vec<u64>,
        ty: u32,
        data: Vec<u8>,
    }
    let mut entries = Vec::new();
    let push =
        |entries: &mut Vec<Entry>, name: String, cols: usize, rows: usize, ty: u32, seed: u64| {
            entries.push(Entry {
                name,
                dims: vec![cols as u64, rows as u64],
                ty,
                data: tensor_bytes(ty, rows, cols, seed),
            });
        };
    let push_norm = |entries: &mut Vec<Entry>, name: String, dim: usize, seed: u64| {
        entries.push(Entry {
            name,
            dims: vec![dim as u64],
            ty: 0,
            data: gen_f32(seed, dim)
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        });
    };
    push(&mut entries, "token_embd.weight".into(), DIM, VOCAB, 0, 1);
    push_norm(&mut entries, "output_norm.weight".into(), DIM, 2);
    push(&mut entries, "output.weight".into(), DIM, VOCAB, 0, 3);
    let mut seed = 10u64;
    for i in 0..n_layers {
        push_norm(&mut entries, format!("blk.{i}.attn_norm.weight"), DIM, seed);
        seed += 1;
        push_norm(&mut entries, format!("blk.{i}.ffn_norm.weight"), DIM, seed);
        seed += 1;
        for (suffix, rows, cols) in [
            ("attn_q.weight", DIM, DIM),
            ("attn_k.weight", KV_DIM, DIM),
            ("attn_v.weight", KV_DIM, DIM),
            ("attn_output.weight", DIM, DIM),
            ("ffn_gate.weight", HIDDEN, DIM),
            ("ffn_up.weight", HIDDEN, DIM),
            ("ffn_down.weight", DIM, HIDDEN),
        ] {
            push(
                &mut entries,
                format!("blk.{i}.{suffix}"),
                cols,
                rows,
                proj_ty,
                seed,
            );
            seed += 1;
        }
    }
    let mut offsets = Vec::with_capacity(entries.len());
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
    kv_u32(&mut kv, "llama.block_count", n_layers as u32);
    kv_u32(&mut kv, "llama.attention.head_count", N_HEADS as u32);
    kv_u32(&mut kv, "llama.attention.head_count_kv", N_KV_HEADS as u32);
    kv_u32(&mut kv, "llama.context_length", MAX_SEQ as u32);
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
        out.extend_from_slice(&e.ty.to_le_bytes());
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

fn load_model(bytes: &[u8]) -> (Gguf<'_>, Model<'_>) {
    let gguf = Gguf::parse(bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    (gguf, model)
}

fn opts() -> SessionOptions {
    SessionOptions {
        context_len: 32,
        max_bytes: u64::MAX,
        kv_type: KvType::F32,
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

fn q8_config(fallback: FallbackPolicy) -> AcceleratorConfig {
    AcceleratorConfig {
        allow_q8_0_f32_matmul: true,
        allow_numeric_change: true,
        fallback,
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

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

type MemoryFixture = (
    CountingMemory,
    Rc<RefCell<u64>>,
    Rc<RefCell<u64>>,
    Rc<RefCell<Option<u64>>>,
);

fn new_memory() -> MemoryFixture {
    let charged = Rc::new(RefCell::new(0u64));
    let admits = Rc::new(RefCell::new(0u64));
    let refuse_at = Rc::new(RefCell::new(None));
    let memory = CountingMemory {
        charged: charged.clone(),
        admit_calls: admits.clone(),
        refuse_at: refuse_at.clone(),
    };
    (memory, charged, admits, refuse_at)
}

#[derive(Clone)]
struct MemStore {
    bytes: std::sync::Arc<Vec<u8>>,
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
        let start = offset as usize;
        let end = start.saturating_add(buf.len());
        if end > self.bytes.len() {
            return Err(StorageError::Corrupt("short read"));
        }
        buf.copy_from_slice(&self.bytes[start..end]);
        Ok(())
    }
}

fn open_provider(bytes: &[u8], budget: u64, frame: u32) -> PagedWeights<'static> {
    let store = MemStore {
        bytes: std::sync::Arc::new(bytes.to_vec()),
    };
    PagedWeights::open(
        Box::new(store),
        CacheConfig {
            budget_bytes: budget,
            max_frame_bytes: frame,
        },
        &HeaderLimits::default(),
    )
    .unwrap()
}

#[test]
fn capacity_one_default_preserves_synchronous_behavior_and_reports_table() {
    let bytes = build_llama(0, 1);
    let (_gguf, model) = load_model(&bytes);
    let prompt = [1u32, 2, 3, 4];
    let next = 5u32;
    let mut cpu = Session::new(&model, opts()).unwrap();
    cpu.prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let cpu_prefill = bits(cpu.logits());
    cpu.decode(next, &Scalar, &InlinePool, &mut NoHook).unwrap();
    let cpu_decode = bits(cpu.logits());

    assert_eq!(
        AcceleratorConfig::default().in_flight_capacity,
        DEFAULT_INFLIGHT_CAPACITY
    );
    assert_eq!(DEFAULT_INFLIGHT_CAPACITY, 1);
    let control = Rc::new(RefCell::new(Control::default()));
    let backend = SharedBackend::new(mock_config(false, 0), control.clone());
    let (memory, _charged, _admits, _refuse) = new_memory();
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            f32_config(FallbackPolicy::DISABLED, 0),
            Box::new(memory),
        )
        .unwrap();
    assert_eq!(session.accelerator_inflight_capacity(), 1);
    assert_eq!(session.accelerator_inflight_free_slots(), 1);
    let empty = session.accelerator_inflight_table();
    assert_eq!(empty.capacity, 1);
    assert_eq!(empty.active, 0);
    assert_eq!(empty.free, 1);
    assert_eq!(empty.slots.len(), 1);
    assert!(!empty.slots[0].active);
    assert!(empty.held.is_empty());

    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(bits(session.logits()), cpu_prefill);
    session
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(bits(session.logits()), cpu_decode);
    assert_eq!(session.fallback_counts().total(), 0);
    let after = session.accelerator_inflight_table();
    assert_eq!(after.active, 0);
    assert_eq!(after.free, 1);
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(session.accelerator_memory(), 0);
}

#[test]
fn timeout_retains_populated_table_slot_until_quarantine() {
    let bytes = build_llama(0, 1);
    let (_gguf, model) = load_model(&bytes);
    let control = Rc::new(RefCell::new(Control::default()));
    let backend = SharedBackend::new(mock_config(false, 100), control.clone());
    let (memory, charged, _admits, _refuse) = new_memory();
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            AcceleratorConfig {
                max_wait_ticks: 0,
                ..f32_config(FallbackPolicy::DISABLED, 0)
            },
            Box::new(memory),
        )
        .unwrap();
    let attached_charge = *charged.borrow();
    let allocated_before = control.borrow().allocate_calls;
    let free_before = control.borrow().free_calls;
    let err = session
        .prefill(&[1, 2], &Scalar, &InlinePool, &mut NoHook)
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Timeout,
        })
    );
    let table = session.accelerator_inflight_table();
    assert_eq!(table.capacity, 1);
    assert_eq!(table.active, 1);
    assert_eq!(table.free, 0);
    let slot = table.slots[0];
    assert!(slot.active);
    assert!(slot.fence.is_some());
    assert_eq!(slot.handle_count, 3);
    assert!(slot.handles.iter().flatten().count() == 3);
    assert!(!slot.has_source_pin);
    assert_eq!(slot.wait_budget_ticks, 0);
    assert!(slot.held.total() > 0);
    assert!(slot.held.prepared_total(DeviceClass::Cpu) > 0);
    let hold = session.accelerator_inflight();
    assert!(hold.active);
    assert_eq!(hold.fence, slot.fence);
    assert_eq!(hold.held, table.held);
    assert_eq!(control.borrow().allocate_calls, allocated_before);
    assert_eq!(control.borrow().free_calls, free_before);
    assert_eq!(*charged.borrow(), attached_charge);

    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::QuarantinedPending);
    assert_eq!(session.accelerator_inflight_table().active, 1);
    assert_eq!(control.borrow().free_calls, free_before);
    assert_eq!(*charged.borrow(), attached_charge);
}

#[test]
fn capacity_zero_refuses_full_table_without_allocations_or_submissions() {
    let bytes = build_llama(0, 1);
    let (_gguf, model) = load_model(&bytes);
    let prompt = [1u32, 2, 3, 4];
    let mut cpu = Session::new(&model, opts()).unwrap();
    cpu.prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let cpu_bits = bits(cpu.logits());

    // Disabled fallback: typed AdmissionRefused, no submission/allocation.
    let control = Rc::new(RefCell::new(Control::default()));
    let backend = SharedBackend::new(mock_config(false, 0), control.clone());
    let (memory, charged, _admits, _refuse) = new_memory();
    let mut session = Session::new(&model, opts()).unwrap();
    let mut cfg = f32_config(FallbackPolicy::DISABLED, 0);
    cfg.in_flight_capacity = 0;
    session
        .attach_accelerator(Box::new(backend), cfg, Box::new(memory))
        .unwrap();
    let table = session.accelerator_inflight_table();
    assert_eq!(table.capacity, 0);
    assert_eq!(table.free, 0);
    assert!(table.slots.is_empty());
    let before = control.borrow().clone();
    let charge_before = *charged.borrow();
    let err = session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Backend(FallbackReason::AdmissionRefused),
        })
    );
    assert_eq!(control.borrow().allocate_calls, before.allocate_calls);
    assert_eq!(control.borrow().free_calls, before.free_calls);
    assert_eq!(control.borrow().submit_calls, 0);
    assert_eq!(*charged.borrow(), charge_before);
    assert_eq!(session.fallback_counts().total(), 0);

    // Per-op fallback: normal CPU output, each refused node counted once.
    let control = Rc::new(RefCell::new(Control::default()));
    let backend = SharedBackend::new(mock_config(false, 0), control.clone());
    let (memory, charged, _admits, _refuse) = new_memory();
    let mut session = Session::new(&model, opts()).unwrap();
    let mut cfg = f32_config(FallbackPolicy::PER_OP_EXACT, 0);
    cfg.in_flight_capacity = 0;
    session
        .attach_accelerator(Box::new(backend), cfg, Box::new(memory))
        .unwrap();
    let before = control.borrow().clone();
    let charge_before = *charged.borrow();
    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(bits(session.logits()), cpu_bits);
    let fallback = session.fallback_counts();
    let refused = fallback.get(OpKind::MatMul, FallbackReason::AdmissionRefused);
    assert!(refused > 0);
    assert_eq!(fallback.total(), refused);
    assert_eq!(control.borrow().allocate_calls, before.allocate_calls);
    assert_eq!(control.borrow().free_calls, before.free_calls);
    assert_eq!(control.borrow().submit_calls, 0);
    assert_eq!(*charged.borrow(), charge_before);

    // Q8_0 f32 nodes stay non-fallback: NumericalRefusal.
    let q8_bytes = build_llama(8, 1);
    let (_gguf, q8_model) = load_model(&q8_bytes);
    let control = Rc::new(RefCell::new(Control::default()));
    let backend = SharedBackend::new(mock_config(true, 0), control.clone());
    let (memory, charged, _admits, _refuse) = new_memory();
    let mut session = Session::new(&q8_model, opts()).unwrap();
    let mut cfg = q8_config(FallbackPolicy::PER_OP_ALLOW_NUMERIC_CHANGE);
    cfg.in_flight_capacity = 0;
    session
        .attach_accelerator(Box::new(backend), cfg, Box::new(memory))
        .unwrap();
    let before = control.borrow().clone();
    let charge_before = *charged.borrow();
    let err = session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::NumericalRefusal,
        })
    );
    assert_eq!(control.borrow().submit_calls, 0);
    assert_eq!(control.borrow().allocate_calls, before.allocate_calls);
    assert_eq!(control.borrow().free_calls, before.free_calls);
    assert_eq!(*charged.borrow(), charge_before);
    assert_eq!(session.fallback_counts().total(), 0);
}

#[test]
fn paged_full_table_and_ledger_refusal_are_typed_without_side_effects() {
    let bytes = build_llama(0, 1);
    let prompt = [1u32, 2, 3];

    let mut cpu_provider = open_provider(&bytes, 64 * 1024, 4096);
    let cpu_model = Model::load_paged(&mut cpu_provider).unwrap();
    let mut cpu = Session::new(&cpu_model, opts()).unwrap();
    cpu.prefill_paged(
        &prompt,
        &Scalar,
        &InlinePool,
        &mut NoHook,
        &mut cpu_provider,
    )
    .unwrap();
    let cpu_bits = bits(cpu.logits());

    // Full table with fallback DISABLED: typed AdmissionRefused, no work.
    let mut provider = open_provider(&bytes, 64 * 1024, 4096);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let backend = SharedBackend::new(mock_config(false, 0), control.clone());
    let (memory, charged, _admits, _refuse) = new_memory();
    let mut cfg = f32_config(FallbackPolicy::DISABLED, 0);
    cfg.in_flight_capacity = 0;
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(Box::new(backend), cfg, Box::new(memory))
        .unwrap();
    let before = control.borrow().clone();
    let charge_before = *charged.borrow();
    let err = session
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Backend(FallbackReason::AdmissionRefused),
        })
    );
    assert_eq!(control.borrow().prepare_region_calls, 0);
    assert_eq!(control.borrow().submit_calls, 0);
    assert_eq!(control.borrow().allocate_calls, before.allocate_calls);
    assert_eq!(control.borrow().free_calls, before.free_calls);
    assert_eq!(*charged.borrow(), charge_before);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert_eq!(session.fallback_counts().total(), 0);
    assert_eq!(session.accelerator_inflight_table().active, 0);

    // Full table with PerOp fallback: normal CPU bits, counted refusal only.
    let mut provider = open_provider(&bytes, 64 * 1024, 4096);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let backend = SharedBackend::new(mock_config(false, 0), control.clone());
    let (memory, charged, _admits, _refuse) = new_memory();
    let mut cfg = f32_config(FallbackPolicy::PER_OP_EXACT, 0);
    cfg.in_flight_capacity = 0;
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(Box::new(backend), cfg, Box::new(memory))
        .unwrap();
    let before = control.borrow().clone();
    let charge_before = *charged.borrow();
    session
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(bits(session.logits()), cpu_bits);
    let fallback = session.fallback_counts();
    assert!(fallback.get(OpKind::MatMul, FallbackReason::AdmissionRefused) > 0);
    assert_eq!(control.borrow().prepare_region_calls, 0);
    assert_eq!(control.borrow().submit_calls, 0);
    assert_eq!(control.borrow().allocate_calls, before.allocate_calls);
    assert_eq!(control.borrow().free_calls, before.free_calls);
    assert_eq!(*charged.borrow(), charge_before);
    assert_eq!(provider.stats().pinned_bytes, 0);

    // Ledger admission refusal for the destination region: releases the pin,
    // makes no backend prepare/submit/allocation call.
    let mut provider = open_provider(&bytes, 64 * 1024, 4096);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let backend = SharedBackend::new(mock_config(false, 0), control.clone());
    let (memory, charged, admits, refuse_at) = new_memory();
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            f32_config(FallbackPolicy::DISABLED, 0),
            Box::new(memory),
        )
        .unwrap();
    *refuse_at.borrow_mut() = Some(*admits.borrow() + 1);
    let before = control.borrow().clone();
    let charge_before = *charged.borrow();
    let err = session
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Backend(FallbackReason::AdmissionRefused),
        })
    );
    assert_eq!(control.borrow().prepare_region_calls, 0);
    assert_eq!(control.borrow().submit_calls, 0);
    assert_eq!(control.borrow().allocate_calls, before.allocate_calls);
    assert_eq!(control.borrow().free_calls, before.free_calls);
    assert_eq!(*charged.borrow(), charge_before);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert_eq!(session.accelerator_inflight_table().active, 0);
    assert_eq!(session.accelerator_inflight_table().free, 1);
}

#[test]
fn paged_cache_pinned_refusal_keeps_pinned_frame_and_does_not_prepare() {
    let bytes = build_llama(0, 1);
    let mut provider = open_provider(&bytes, 600, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let backend = SharedBackend::new(mock_config(false, 0), control.clone());
    let (memory, charged, _admits, _refuse) = new_memory();
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            f32_config(FallbackPolicy::DISABLED, 0),
            Box::new(memory),
        )
        .unwrap();
    let token_embd = provider.header().tensor_id("token_embd.weight").unwrap();
    let mut pinned = provider
        .pin_rows_owned(
            &[RowSpan {
                tensor: token_embd,
                start_row: 1,
                end_row: 2,
            }],
            &(),
        )
        .unwrap();
    assert_eq!(provider.stats().pinned_bytes, 256);
    let before = control.borrow().clone();
    let charge_before = *charged.borrow();
    let err = session
        .prefill_paged(&[1], &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Backend(FallbackReason::AdmissionRefused),
        })
    );
    assert_eq!(provider.stats().pinned_bytes, 256);
    assert_eq!(control.borrow().prepare_region_calls, 0);
    assert_eq!(control.borrow().submit_calls, 0);
    assert_eq!(control.borrow().allocate_calls, before.allocate_calls);
    assert_eq!(*charged.borrow(), charge_before);
    provider.release_owned_pins(&mut pinned);
    assert_eq!(provider.stats().pinned_bytes, 0);
}

#[test]
fn paged_timeout_slot_tracks_pin_handles_and_quarantine_release_is_clean() {
    let bytes = build_llama(0, 1);
    let mut provider = open_provider(&bytes, 64 * 1024, 4096);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let inner = Rc::new(RefCell::new(MockAccel::new(mock_config(false, 100))));
    let backend = SharedBackend::with_inner(inner.clone(), control.clone());
    let (memory, charged, _admits, _refuse) = new_memory();
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            AcceleratorConfig {
                max_wait_ticks: 0,
                ..f32_config(FallbackPolicy::DISABLED, 0)
            },
            Box::new(memory),
        )
        .unwrap();
    let attached_charge = *charged.borrow();
    let allocated_before = control.borrow().allocate_calls;
    let free_before = control.borrow().free_calls;
    let err = session
        .prefill_paged(&[1, 2], &Scalar, &InlinePool, &mut NoHook, &mut provider)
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
    let slot = table.slots[0];
    assert!(slot.active);
    assert!(slot.fence.is_some());
    assert!(slot.has_source_pin);
    assert_eq!(slot.handle_count, 3);
    assert_eq!(slot.wait_budget_ticks, 0);
    assert!(slot.held.total() > 0);
    assert!(*charged.borrow() > attached_charge);

    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::QuarantinedPending);
    assert_eq!(session.accelerator_inflight_table().active, 1);
    assert_eq!(control.borrow().free_calls, free_before);
    assert_eq!(control.borrow().allocate_calls, allocated_before);
    assert_eq!(detach.retained_bytes, *charged.borrow());

    // Explicit adapter quarantine then caller-directed release path.
    inner.borrow_mut().quarantine();
    let report = session.quarantine_accelerator().unwrap();
    assert_eq!(report.outcome, AcceleratorDetachOutcome::Released);
    assert!(report.freed_handles > 0);
    assert!(report.released_bytes > 0);
    assert_eq!(report.retained_handles, 0);
    assert_eq!(report.retained_bytes, 0);
    assert!(!session.accelerator_attached());
    assert_eq!(*charged.borrow(), 0);
    assert_eq!(session.accelerator_memory(), 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    let mock = inner.borrow();
    assert_eq!(mock.live_bytes(), 0);
    assert_eq!(mock.free_count(), mock.alloc_count());
}

#[test]
fn resident_timeout_quarantine_release_frees_handles_charges_and_table() {
    let bytes = build_llama(0, 1);
    let (_gguf, model) = load_model(&bytes);
    let control = Rc::new(RefCell::new(Control::default()));
    let inner = Rc::new(RefCell::new(MockAccel::new(mock_config(false, 100))));
    let backend = SharedBackend::with_inner(inner.clone(), control);
    let (memory, charged, _admits, _refuse) = new_memory();
    let mut session = Session::new(&model, opts()).unwrap();
    let attached = session
        .attach_accelerator(
            Box::new(backend),
            AcceleratorConfig {
                max_wait_ticks: 0,
                ..f32_config(FallbackPolicy::DISABLED, 0)
            },
            Box::new(memory),
        )
        .unwrap();
    let err = session
        .prefill(&[1, 2], &Scalar, &InlinePool, &mut NoHook)
        .unwrap_err();
    assert!(err.is_accelerator_failure());
    assert_eq!(session.accelerator_inflight_table().active, 1);
    assert_eq!(
        session.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::QuarantinedPending
    );
    inner.borrow_mut().quarantine();
    let report = session.quarantine_accelerator().unwrap();
    assert_eq!(report.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(report.freed_handles, attached.prepared_weights as u32 + 2);
    assert_eq!(report.released_bytes, attached.total_charged_bytes);
    assert_eq!(report.retained_handles, 0);
    assert_eq!(report.retained_bytes, 0);
    assert!(!session.accelerator_attached());
    assert_eq!(*charged.borrow(), 0);
    assert_eq!(session.accelerator_memory(), 0);
    let mock = inner.borrow();
    assert_eq!(mock.live_bytes(), 0);
    assert_eq!(mock.free_count(), mock.alloc_count());
}

struct AlwaysCancel;

impl paged_weights::CancelToken for AlwaysCancel {
    fn is_cancelled(&self) -> bool {
        true
    }
}

#[test]
fn bounded_prefetch_admission_respects_table_pins_budget_and_cancel() {
    let bytes = build_llama(0, 1);
    let span = RowSpan {
        tensor: paged_weights::TensorId(0),
        start_row: 0,
        end_row: 2,
    };

    // Full table refuses prefetch admission before touching storage.
    let mut provider = open_provider(&bytes, 600, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let attn_q = provider.header().tensor_id("blk.0.attn_q.weight").unwrap();
    let span = RowSpan {
        tensor: attn_q,
        ..span
    };
    let control = Rc::new(RefCell::new(Control::default()));
    let backend = SharedBackend::new(mock_config(false, 0), control.clone());
    let (memory, _charged, _admits, _refuse) = new_memory();
    let mut session = Session::new(&model, opts()).unwrap();
    let mut cfg = f32_config(FallbackPolicy::DISABLED, 0);
    cfg.in_flight_capacity = 0;
    session
        .attach_accelerator(Box::new(backend), cfg, Box::new(memory))
        .unwrap();
    let stats_before = provider.stats();
    let err = session
        .prefetch_paged_row(&mut provider, span, &())
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Backend(FallbackReason::AdmissionRefused),
        })
    );
    let stats_after = provider.stats();
    assert_eq!(stats_after.reads, stats_before.reads);
    assert_eq!(stats_after.misses, stats_before.misses);
    assert_eq!(stats_after.bytes_requested, stats_before.bytes_requested);
    assert_eq!(stats_after.frames, 0);
    assert_eq!(control.borrow().submit_calls, 0);

    // Admitted prefetch never evicts a pinned frame and cancellation stops
    // before every read.
    let mut provider = open_provider(&bytes, 600, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let backend = SharedBackend::new(mock_config(false, 0), control.clone());
    let (memory, _charged, _admits, _refuse) = new_memory();
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            f32_config(FallbackPolicy::DISABLED, 0),
            Box::new(memory),
        )
        .unwrap();
    let token_embd = provider.header().tensor_id("token_embd.weight").unwrap();
    let mut pinned = provider
        .pin_rows_owned(
            &[RowSpan {
                tensor: token_embd,
                start_row: 1,
                end_row: 2,
            }],
            &(),
        )
        .unwrap();
    let reads_before = provider.stats().reads;
    let err = session
        .prefetch_paged_row(&mut provider, span, &AlwaysCancel)
        .unwrap_err();
    assert_eq!(err, InferenceError::Cancelled);
    assert_eq!(provider.stats().reads, reads_before);
    assert_eq!(provider.stats().pinned_bytes, 256);
    assert_eq!(provider.stats().frames, 1);

    let err = session
        .prefetch_paged_row(&mut provider, span, &())
        .unwrap_err();
    assert_eq!(err, InferenceError::OutOfMemoryBudget { requested: 768 });
    assert_eq!(provider.stats().pinned_bytes, 256);
    assert_eq!(provider.stats().frames, 1);
    assert_eq!(provider.stats().evictions, 0);
    assert!(provider.token_matrix(&pinned, 0).is_some());
    assert_eq!(session.accelerator_inflight_table().active, 0);
    assert_eq!(session.accelerator_inflight_table().free, 1);

    provider.release_owned_pins(&mut pinned);
    session
        .prefetch_paged_row(&mut provider, span, &())
        .unwrap();
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert_eq!(provider.stats().frames, 1);
    assert_eq!(session.accelerator_inflight_table().active, 0);
    assert_eq!(control.borrow().submit_calls, 0);
}

#[test]
fn repeated_turns_keep_table_and_mock_fence_records_bounded() {
    let bytes = build_llama(0, 1);
    let (_gguf, model) = load_model(&bytes);
    let control = Rc::new(RefCell::new(Control::default()));
    let inner = Rc::new(RefCell::new(MockAccel::new(mock_config(false, 0))));
    let backend = SharedBackend::with_inner(inner.clone(), control.clone());
    let (memory, charged, _admits, _refuse) = new_memory();
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            f32_config(FallbackPolicy::DISABLED, 0),
            Box::new(memory),
        )
        .unwrap();
    session
        .prefill(&[1, 2, 3, 4], &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    for tok in 0..16u32 {
        session
            .decode(tok % VOCAB as u32, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        let table = session.accelerator_inflight_table();
        assert_eq!(table.capacity, 1);
        assert_eq!(table.active, 0);
        assert_eq!(table.free, 1);
        assert_eq!(inner.borrow().stored_fence_count(), 0);
    }
    assert!(control.borrow().submit_calls > 50);
    assert!(inner.borrow().submissions() > 50);
    assert_eq!(*charged.borrow(), session.accelerator_memory());
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(*charged.borrow(), 0);
    let mock = inner.borrow();
    assert_eq!(mock.live_bytes(), 0);
    assert_eq!(mock.stored_fence_count(), 0);
}

#[test]
fn quarantine_without_adapter_reset_frees_nothing_until_fence_confirmed() {
    let bytes = build_llama(0, 1);
    let (_gguf, model) = load_model(&bytes);
    let control = Rc::new(RefCell::new(Control {
        quarantine_unsupported: true,
        ..Control::default()
    }));
    let inner = Rc::new(RefCell::new(MockAccel::new(mock_config(false, 100))));
    let backend = SharedBackend::with_inner(inner.clone(), control.clone());
    let (memory, charged, _admits, _refuse) = new_memory();
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            f32_config(FallbackPolicy::DISABLED, 0),
            Box::new(memory),
        )
        .unwrap();
    session
        .prefill(&[1, 2], &Scalar, &InlinePool, &mut NoHook)
        .unwrap_err();
    let held = *charged.borrow();
    assert!(held > 0);

    let report = session.quarantine_accelerator().unwrap();
    assert_eq!(report.outcome, AcceleratorDetachOutcome::QuarantinedPending);
    assert_eq!((report.freed_handles, report.released_bytes), (0, 0));
    assert_eq!(report.retained_bytes, held);
    assert_eq!(control.borrow().free_calls, 0);
    assert_eq!(*charged.borrow(), held);
    assert_eq!(session.accelerator_inflight_table().active, 1);

    inner.borrow_mut().complete_in_flight().unwrap();
    let report = session.quarantine_accelerator().unwrap();
    assert_eq!(report.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(*charged.borrow(), 0);
    assert_eq!(inner.borrow().live_bytes(), 0);
}
