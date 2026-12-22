//! Phase 21 X5: accelerator lifecycle core (no routing yet).
//!
//! Host-only tests use `mock-accel` counters plus a recording backend wrapper
//! and a `telemetry::memory::MemoryLedger` bridge to prove admission ordering,
//! plan/allocation byte equality, rollback and detach bookkeeping.

use std::cell::RefCell;
use std::rc::Rc;

use backend_api::{
    AcceleratorBackend, BackendError, BufferRequest, Capabilities, FallbackPolicy, FenceId,
    FenceState, GraphIo, OpGraph, Submission, TensorHandle, Timeout, WeightRequest,
};
use inference_core::memory::{fill_session_memory, BackendMemory, BACKEND_BUFFERS, LEDGER_LEN};
use inference_core::{
    AcceleratorBufferKind, AcceleratorConfig, AcceleratorDetachOutcome, KvType, Model, Session,
    SessionOptions,
};
use mock_accel::{MockAccel, MockConfig, MockI8Capabilities};
use model_format::{Gguf, Limits};
use telemetry::memory::{MemCategory, MemoryLedger};

const VOCAB: usize = 16;
const DIM: usize = 64;
const HIDDEN: usize = 96;
const N_HEADS: usize = 2;
const N_KV_HEADS: usize = 1;
const HEAD_DIM: usize = DIM / N_HEADS;
const MAX_SEQ: usize = 64;
const KV_DIM: usize = N_KV_HEADS * HEAD_DIM;

#[derive(Clone, Debug, PartialEq, Eq)]
enum LogEvent {
    Admit(u64),
    Release(u64),
    Prepare(u64),
    Allocate(u64),
    Free(u64),
}

#[derive(Clone, Copy, Debug, Default)]
struct BackendSnapshot {
    prepare_calls: u64,
    prepare_bytes: u64,
    allocate_calls: u64,
    allocate_bytes: u64,
    free_calls: u64,
    free_bytes: u64,
    alloc_count: u64,
    free_count: u64,
    live_bytes: u64,
    total_allocated_bytes: u64,
}

struct RecordingBackend {
    inner: MockAccel,
    log: Rc<RefCell<Vec<LogEvent>>>,
    snapshot: Rc<RefCell<BackendSnapshot>>,
}

impl RecordingBackend {
    fn new(
        config: MockConfig,
        log: Rc<RefCell<Vec<LogEvent>>>,
        snapshot: Rc<RefCell<BackendSnapshot>>,
    ) -> Self {
        Self {
            inner: MockAccel::new(config),
            log,
            snapshot,
        }
    }

    fn refresh_snapshot(&self) {
        let mut snap = self.snapshot.borrow_mut();
        snap.alloc_count = self.inner.alloc_count();
        snap.free_count = self.inner.free_count();
        snap.live_bytes = self.inner.live_bytes();
        snap.total_allocated_bytes = self.inner.total_allocated_bytes();
    }
}

impl AcceleratorBackend for RecordingBackend {
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }

    fn allocate(&mut self, request: BufferRequest) -> Result<TensorHandle, BackendError> {
        let result = AcceleratorBackend::allocate(&mut self.inner, request);
        if let Ok(handle) = result {
            self.log
                .borrow_mut()
                .push(LogEvent::Allocate(handle.len_bytes));
            self.snapshot.borrow_mut().allocate_calls += 1;
            self.snapshot.borrow_mut().allocate_bytes += handle.len_bytes;
        }
        self.refresh_snapshot();
        result
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        let result = AcceleratorBackend::free(&mut self.inner, handle);
        if result.is_ok() {
            self.log.borrow_mut().push(LogEvent::Free(handle.len_bytes));
            self.snapshot.borrow_mut().free_calls += 1;
            self.snapshot.borrow_mut().free_bytes += handle.len_bytes;
        }
        self.refresh_snapshot();
        result
    }

    fn write(&mut self, handle: TensorHandle, offset: u64, src: &[u8]) -> Result<(), BackendError> {
        AcceleratorBackend::write(&mut self.inner, handle, offset, src)
    }

    fn read(&self, handle: TensorHandle, offset: u64, dst: &mut [u8]) -> Result<(), BackendError> {
        AcceleratorBackend::read(&self.inner, handle, offset, dst)
    }

    fn submit_graph(
        &mut self,
        graph: &OpGraph<'_>,
        io: &mut dyn GraphIo,
        policy: FallbackPolicy,
    ) -> Result<Submission, BackendError> {
        AcceleratorBackend::submit_graph(&mut self.inner, graph, io, policy)
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        AcceleratorBackend::poll(&self.inner, fence)
    }

    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError> {
        AcceleratorBackend::wait(&mut self.inner, fence, timeout)
    }

    fn prepared_weight_bytes(&self, request: &WeightRequest) -> Result<u64, BackendError> {
        AcceleratorBackend::prepared_weight_bytes(&self.inner, request)
    }

    fn prepare_weight(
        &mut self,
        request: &WeightRequest,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        let result = AcceleratorBackend::prepare_weight(&mut self.inner, request, data);
        if let Ok(handle) = result {
            self.log
                .borrow_mut()
                .push(LogEvent::Prepare(handle.len_bytes));
            self.snapshot.borrow_mut().prepare_calls += 1;
            self.snapshot.borrow_mut().prepare_bytes += handle.len_bytes;
        }
        self.refresh_snapshot();
        result
    }
}

struct LedgerBridge {
    ledger: Rc<RefCell<MemoryLedger>>,
    log: Rc<RefCell<Vec<LogEvent>>>,
    admit_calls: usize,
    refuse_at: Option<usize>,
}

impl LedgerBridge {
    fn new(
        ledger: Rc<RefCell<MemoryLedger>>,
        log: Rc<RefCell<Vec<LogEvent>>>,
        refuse_at: Option<usize>,
    ) -> Self {
        Self {
            ledger,
            log,
            admit_calls: 0,
            refuse_at,
        }
    }
}

impl BackendMemory for LedgerBridge {
    fn admit_and_charge(&mut self, bytes: u64) -> bool {
        self.admit_calls += 1;
        let mut ledger = self.ledger.borrow_mut();
        if self.refuse_at == Some(self.admit_calls) {
            ledger.admission_refusals = ledger.admission_refusals.saturating_add(1);
            return false;
        }
        if !ledger.admit(bytes) {
            return false;
        }
        ledger.add(MemCategory::BackendBuffers, bytes);
        self.log.borrow_mut().push(LogEvent::Admit(bytes));
        true
    }

    fn release(&mut self, bytes: u64) {
        self.ledger
            .borrow_mut()
            .sub(MemCategory::BackendBuffers, bytes);
        self.log.borrow_mut().push(LogEvent::Release(bytes));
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
        let vals = gen_f32(seed, rows * cols);
        vals.iter().flat_map(|v| v.to_le_bytes()).collect()
    } else {
        // Raw GGML Q8_0 blocks (f16 scale + 32 i8 values); lifecycle tests do
        // not execute the weights.
        let mut out = vec![0u8; rows * (cols / 32) * 34];
        for row in 0..rows {
            for block in 0..cols / 32 {
                let base = row * (cols / 32) * 34 + block * 34;
                out[base..base + 2].copy_from_slice(&0x3800u16.to_le_bytes());
                for i in 0..32 {
                    out[base + 2 + i] = ((row + block + i + 1) % 11) as u8;
                }
            }
        }
        out
    }
}

/// Builds a tiny synthetic Llama GGUF. `proj_ty` is the GGML type id for the
/// seven per-layer projection tensors (0 = F32, 8 = Q8_0); token embedding,
/// output head and norms remain F32.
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
        context_len: 16,
        max_bytes: u64::MAX,
        kv_type: KvType::F32,
    }
}

fn mock_config(q8_f32: bool) -> MockConfig {
    MockConfig {
        capabilities: MockI8Capabilities {
            q8_0_f32_activation: q8_f32,
            ..MockI8Capabilities::default()
        },
        ..MockConfig::default()
    }
}

fn f32_config() -> AcceleratorConfig {
    AcceleratorConfig {
        allow_f32_matmul: true,
        allow_numeric_change: true,
        ..AcceleratorConfig::default()
    }
}

#[test]
fn read_only_visitor_and_default_config_leave_base_plan_unchanged() {
    let bytes = build_llama(0, 2);
    let (_gguf, model) = load_model(&bytes);
    let mut visited = 0usize;
    let mut visited_bytes = 0u64;
    model
        .for_each_matrix(&mut |w| {
            visited += 1;
            visited_bytes = visited_bytes.saturating_add(w.data().len() as u64);
            Ok(())
        })
        .unwrap();
    // 2 layers * 7 projections + token_embd + output.
    assert_eq!(visited, 2 * 7 + 2);
    assert!(visited_bytes > 0);

    let base = Session::plan(&model, &opts()).unwrap();
    let mock = MockAccel::new(mock_config(false));
    let plan =
        Session::plan_with_accelerator(&model, &opts(), &mock, &AcceleratorConfig::default())
            .unwrap();
    assert_eq!(plan.base(), &base);
    assert_eq!(plan.base_plan(), base);
    assert_eq!(plan.accelerator().prepared_weight_count(), 0);
    assert!(plan.accelerator().buffers().is_empty());
    assert_eq!(plan.accelerator().device_bytes(), 0);
    assert_eq!(plan.accelerator().total_bytes(), 0);
    assert_eq!(plan.backend_buffers_bytes(), 0);
    assert_eq!(plan.total_bytes(), base.total_bytes());

    let log = Rc::new(RefCell::new(Vec::new()));
    let snapshot = Rc::new(RefCell::new(BackendSnapshot::default()));
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let backend = RecordingBackend::new(mock_config(false), log.clone(), snapshot.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    let report = session
        .attach_accelerator(
            Box::new(backend),
            AcceleratorConfig::default(),
            Box::new(LedgerBridge::new(ledger.clone(), log.clone(), None)),
        )
        .unwrap();
    assert_eq!(report, Default::default());
    assert_eq!(snapshot.borrow().prepare_calls, 0);
    assert_eq!(snapshot.borrow().allocate_calls, 0);
    assert_eq!(session.accelerator_memory(), 0);
    assert!(session.accelerator_attached());
    let mut out = [0u64; LEDGER_LEN];
    fill_session_memory(&session, &mut out);
    assert_eq!(out[BACKEND_BUFFERS], 0);
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(detach.freed_handles, 0);
    assert_eq!(detach.released_bytes, 0);
    assert!(!session.accelerator_attached());
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);
}

#[test]
fn f32_lifecycle_admits_before_allocate_matches_mock_counters_and_detaches_cleanly() {
    let bytes = build_llama(0, 2);
    let (_gguf, model) = load_model(&bytes);
    let opts = opts();
    let log = Rc::new(RefCell::new(Vec::new()));
    let snapshot = Rc::new(RefCell::new(BackendSnapshot::default()));
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let backend = RecordingBackend::new(mock_config(false), log.clone(), snapshot.clone());
    let plan = Session::plan_with_accelerator(&model, &opts, &backend, &f32_config()).unwrap();
    let ap = plan.accelerator();
    assert_eq!(ap.prepared_weight_count(), 2 * 7 + 1);
    assert_eq!(snapshot.borrow().prepare_calls, 0);
    assert_eq!(snapshot.borrow().allocate_calls, 0);
    let weight_entry_bytes: u64 = ap
        .buffers()
        .iter()
        .filter(|b| b.kind == AcceleratorBufferKind::PreparedWeight)
        .map(|b| b.bytes)
        .sum();
    assert_eq!(weight_entry_bytes, ap.prepared_weight_bytes());
    assert_eq!(ap.buffers().len(), 2 * 7 + 1 + 5);
    assert!(ap.prepared_table_bytes() > 0);
    // PREFILL_BATCH (16) rows * max cols/rows (96) * 4 bytes.
    assert_eq!(ap.activation_device_bytes(), 16 * 96 * 4 * 2);
    assert_eq!(ap.host_staging_bytes(), ap.activation_device_bytes());
    assert_eq!(
        ap.device_bytes(),
        ap.prepared_weight_bytes() + ap.activation_device_bytes()
    );
    assert_eq!(
        ap.total_bytes(),
        ap.device_bytes() + ap.host_staging_bytes() + ap.prepared_table_bytes()
    );
    assert_eq!(plan.backend_buffers_bytes(), ap.total_bytes());

    let mut session = Session::new(&model, opts).unwrap();
    let report = session
        .attach_accelerator(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(ledger.clone(), log.clone(), None)),
        )
        .unwrap();
    assert_eq!(report.prepared_weights, ap.prepared_weight_count());
    assert_eq!(report.prepared_weight_bytes, ap.prepared_weight_bytes());
    assert_eq!(report.activation_device_bytes, ap.activation_device_bytes());
    assert_eq!(report.host_staging_bytes, ap.host_staging_bytes());
    assert_eq!(report.prepared_table_bytes, ap.prepared_table_bytes());
    assert_eq!(report.device_bytes, ap.device_bytes());
    assert_eq!(report.total_charged_bytes, ap.total_bytes());

    let snap = *snapshot.borrow();
    assert_eq!(snap.prepare_calls, report.prepared_weights as u64);
    assert_eq!(snap.prepare_bytes, ap.prepared_weight_bytes());
    assert_eq!(snap.allocate_calls, 2);
    assert_eq!(snap.allocate_bytes, ap.activation_device_bytes());
    assert_eq!(snap.live_bytes, ap.device_bytes());
    assert_eq!(snap.total_allocated_bytes, ap.device_bytes());
    assert_eq!(snap.alloc_count, 15 + 2);
    assert_eq!(snap.free_calls, 0);
    assert_eq!(
        ledger.borrow().category(MemCategory::BackendBuffers),
        ap.total_bytes()
    );
    assert_eq!(session.accelerator_memory(), ap.total_bytes());
    let mut out = [0u64; LEDGER_LEN];
    fill_session_memory(&session, &mut out);
    assert_eq!(out[BACKEND_BUFFERS], ap.total_bytes());

    // Every backend allocation (prepare_weight or device allocate) was
    // immediately preceded by a matching admission/charge.
    let events = log.borrow().clone();
    let mut admits = 0usize;
    let mut prepares = 0usize;
    let mut allocates = 0usize;
    let mut violations = 0usize;
    for (i, event) in events.iter().enumerate() {
        match event {
            LogEvent::Admit(_) => admits += 1,
            LogEvent::Prepare(bytes) => {
                prepares += 1;
                if i == 0 || events[i - 1] != LogEvent::Admit(*bytes) {
                    violations += 1;
                }
            }
            LogEvent::Allocate(bytes) => {
                allocates += 1;
                if i == 0 || events[i - 1] != LogEvent::Admit(*bytes) {
                    violations += 1;
                }
            }
            LogEvent::Release(_) | LogEvent::Free(_) => {}
        }
    }
    assert_eq!(violations, 0);
    assert_eq!(prepares, 15);
    assert_eq!(allocates, 2);
    // 15 weight admissions + 2 activation device + 2 host staging + table.
    assert_eq!(admits, 15 + 2 + 2 + 1);

    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(detach.freed_handles, 17);
    assert_eq!(detach.released_bytes, ap.total_bytes());
    assert_eq!(detach.retained_handles, 0);
    assert_eq!(detach.retained_bytes, 0);
    assert!(!session.accelerator_attached());
    assert_eq!(session.accelerator_memory(), 0);
    let snap = *snapshot.borrow();
    assert_eq!(snap.free_calls, 17);
    assert_eq!(snap.free_bytes, ap.device_bytes());
    assert_eq!(snap.live_bytes, 0);
    assert_eq!(snap.free_count, snap.alloc_count);
    let ledger = ledger.borrow();
    assert_eq!(ledger.category(MemCategory::BackendBuffers), 0);
    let releases = log
        .borrow()
        .iter()
        .filter(|event| matches!(event, LogEvent::Release(_)))
        .count();
    assert_eq!(releases, admits);
    let mut out = [0u64; LEDGER_LEN];
    fill_session_memory(&session, &mut out);
    assert_eq!(out[BACKEND_BUFFERS], 0);
}

#[test]
fn q8_f32_uploads_only_with_capability_and_config_opt_in() {
    let bytes = build_llama(8, 1);
    let (_gguf, model) = load_model(&bytes);
    let opts = opts();
    let q8_config = AcceleratorConfig {
        allow_q8_0_f32_matmul: true,
        allow_numeric_change: true,
        ..AcceleratorConfig::default()
    };

    // Backend lacks q8_0_f32_activation: nothing uploaded.
    let no_flag = MockAccel::new(mock_config(false));
    let plan = Session::plan_with_accelerator(&model, &opts, &no_flag, &q8_config).unwrap();
    assert_eq!(plan.accelerator().prepared_weight_count(), 0);
    assert_eq!(plan.accelerator().total_bytes(), 0);

    // Backend declares q8_0_f32_activation, but config does not opt in.
    let with_flag = MockAccel::new(mock_config(true));
    let no_opt_in = AcceleratorConfig {
        allow_numeric_change: true,
        ..AcceleratorConfig::default()
    };
    let plan = Session::plan_with_accelerator(&model, &opts, &with_flag, &no_opt_in).unwrap();
    assert_eq!(plan.accelerator().prepared_weight_count(), 0);
    let no_numeric = AcceleratorConfig {
        allow_q8_0_f32_matmul: true,
        ..AcceleratorConfig::default()
    };
    let plan = Session::plan_with_accelerator(&model, &opts, &with_flag, &no_numeric).unwrap();
    assert_eq!(plan.accelerator().prepared_weight_count(), 0);

    // F32-only config on the Q8_0 fixture uploads only the F32 output head.
    let f32_only =
        Session::plan_with_accelerator(&model, &opts, &with_flag, &f32_config()).unwrap();
    assert_eq!(f32_only.accelerator().prepared_weight_count(), 1);
    assert_eq!(
        f32_only.accelerator().prepared_weight_bytes(),
        (VOCAB * DIM * 4) as u64
    );

    // Both capability and config enabled: all seven Q8_0 layer projections.
    let log = Rc::new(RefCell::new(Vec::new()));
    let snapshot = Rc::new(RefCell::new(BackendSnapshot::default()));
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let backend = RecordingBackend::new(mock_config(true), log.clone(), snapshot.clone());
    let plan = Session::plan_with_accelerator(&model, &opts, &backend, &q8_config).unwrap();
    let ap = plan.accelerator();
    assert_eq!(ap.prepared_weight_count(), 7);
    assert_eq!(ap.prepared_weight_bytes(), 32_640);
    assert_eq!(ap.activation_device_bytes(), 16 * 96 * 4 * 2);
    let mut session = Session::new(&model, opts).unwrap();
    let report = session
        .attach_accelerator(
            Box::new(backend),
            q8_config,
            Box::new(LedgerBridge::new(ledger.clone(), log.clone(), None)),
        )
        .unwrap();
    assert_eq!(report.prepared_weights, 7);
    assert_eq!(report.device_bytes, ap.device_bytes());
    let snap = *snapshot.borrow();
    assert_eq!(snap.prepare_calls, 7);
    assert_eq!(snap.allocate_calls, 2);
    assert_eq!(snap.total_allocated_bytes, ap.device_bytes());
    assert_eq!(snap.live_bytes, ap.device_bytes());
    assert_eq!(
        session.detach_accelerator().unwrap().released_bytes,
        ap.total_bytes()
    );
    assert_eq!(snapshot.borrow().live_bytes, 0);
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);
}

#[test]
fn refused_attach_rolls_back_handles_and_ledger_charges() {
    let bytes = build_llama(0, 1);
    let (_gguf, model) = load_model(&bytes);
    let log = Rc::new(RefCell::new(Vec::new()));
    let snapshot = Rc::new(RefCell::new(BackendSnapshot::default()));
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let backend = RecordingBackend::new(mock_config(false), log.clone(), snapshot.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    // Admission 1 = table, admission 2 = first weight (succeeds and prepares),
    // admission 3 = second weight (refused).
    let err = session
        .attach_accelerator(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(ledger.clone(), log.clone(), Some(3))),
        )
        .unwrap_err();
    assert!(matches!(
        err,
        inference_core::InferenceError::OutOfMemoryBudget { .. }
    ));
    assert!(!session.accelerator_attached());
    assert_eq!(session.accelerator_memory(), 0);
    let snap = *snapshot.borrow();
    assert_eq!(snap.prepare_calls, 1);
    assert_eq!(snap.free_calls, 1);
    assert_eq!(snap.live_bytes, 0);
    assert_eq!(snap.free_count, snap.alloc_count);
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);
    let events = log.borrow();
    let releases = events
        .iter()
        .filter(|event| matches!(event, LogEvent::Release(_)))
        .count();
    // Released table + first prepared weight.
    assert_eq!(releases, 2);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, LogEvent::Free(_)))
            .count(),
        1
    );
}
