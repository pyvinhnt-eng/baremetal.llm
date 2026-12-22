//! Phase 21 M2: per-class accelerator memory breakdown sidecar.
//!
//! Host-only tests with `mock-accel` and a `telemetry::memory::MemoryLedger`
//! bridge prove that the inference-core-only breakdown sums exactly to the
//! frozen `BackendBuffers` category, keeps shared raw weights counted once,
//! charges CPU/GPU prepared copies in separate device-class rows, and clears on
//! healthy detach.

use std::cell::RefCell;
use std::rc::Rc;

use backend_api::{
    AcceleratorBackend, BackendError, BufferRequest, Capabilities, DeviceClass, FallbackPolicy,
    FenceId, FenceState, GraphIo, OpGraph, Submission, TensorHandle, Timeout, WeightRequest,
};
use backend_scalar::Scalar;
use inference_core::memory::{
    fill_model_weights, fill_session_memory, BackendBufferBreakdown, BackendBufferClass,
    BackendMemory, BACKEND_BUFFERS, LEDGER_LEN, WEIGHTS,
};
use inference_core::{
    AcceleratorConfig, AcceleratorDetachOutcome, AcceleratorFailure, AcceleratorFailureReason,
    InferenceError, KvType, Model, NoHook, Session, SessionOptions,
};
use mock_accel::{MockAccel, MockConfig, MockFailure, MockI8Capabilities, MockWaitError};
use model_format::{Gguf, Limits};
use platform_api::InlinePool;
use telemetry::memory::{MemCategory, MemoryLedger};

const VOCAB: usize = 16;
const DIM: usize = 64;
const HIDDEN: usize = 96;
const N_HEADS: usize = 2;
const N_KV_HEADS: usize = 1;
const HEAD_DIM: usize = DIM / N_HEADS;
const MAX_SEQ: usize = 64;
const KV_DIM: usize = N_KV_HEADS * HEAD_DIM;

struct RecordingBackend {
    inner: MockAccel,
    class: DeviceClass,
}

impl RecordingBackend {
    fn new(config: MockConfig, class: DeviceClass) -> Self {
        Self {
            inner: MockAccel::new(config),
            class,
        }
    }
}

impl AcceleratorBackend for RecordingBackend {
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }

    fn device_class(&self) -> DeviceClass {
        self.class
    }

    fn allocate(&mut self, request: BufferRequest) -> Result<TensorHandle, BackendError> {
        AcceleratorBackend::allocate(&mut self.inner, request)
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        AcceleratorBackend::free(&mut self.inner, handle)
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
        AcceleratorBackend::prepare_weight(&mut self.inner, request, data)
    }
}

struct LedgerBridge {
    ledger: Rc<RefCell<MemoryLedger>>,
}

impl BackendMemory for LedgerBridge {
    fn admit_and_charge(&mut self, bytes: u64) -> bool {
        let mut ledger = self.ledger.borrow_mut();
        if !ledger.admit(bytes) {
            return false;
        }
        ledger.add(MemCategory::BackendBuffers, bytes);
        true
    }

    fn release(&mut self, bytes: u64) {
        self.ledger
            .borrow_mut()
            .sub(MemCategory::BackendBuffers, bytes);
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

/// Builds a tiny synthetic one-layer F32 Llama GGUF.
fn build_llama() -> Vec<u8> {
    struct Entry {
        name: String,
        dims: Vec<u64>,
        data: Vec<u8>,
    }
    let mut entries = Vec::new();
    let push = |entries: &mut Vec<Entry>, name: String, cols: usize, rows: usize, seed: u64| {
        entries.push(Entry {
            name,
            dims: vec![cols as u64, rows as u64],
            data: gen_f32(seed, rows * cols)
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        });
    };
    let push_norm = |entries: &mut Vec<Entry>, name: String, dim: usize, seed: u64| {
        entries.push(Entry {
            name,
            dims: vec![dim as u64],
            data: gen_f32(seed, dim)
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        });
    };
    push(&mut entries, "token_embd.weight".into(), DIM, VOCAB, 1);
    push_norm(&mut entries, "output_norm.weight".into(), DIM, 2);
    push(&mut entries, "output.weight".into(), DIM, VOCAB, 3);
    let mut seed = 10u64;
    push_norm(&mut entries, "blk.0.attn_norm.weight".into(), DIM, seed);
    seed += 1;
    push_norm(&mut entries, "blk.0.ffn_norm.weight".into(), DIM, seed);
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
        push(&mut entries, format!("blk.0.{suffix}"), cols, rows, seed);
        seed += 1;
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
    kv_u32(&mut kv, "llama.block_count", 1);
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

fn mock_config_with(latency_ticks: u64, fail_at_call: Option<u32>) -> MockConfig {
    MockConfig {
        capabilities: MockI8Capabilities {
            q8_0_f32_activation: false,
            ..MockI8Capabilities::default()
        },
        latency_ticks,
        fail_at_call,
        ..MockConfig::default()
    }
}

fn mock_config() -> MockConfig {
    mock_config_with(0, None)
}

fn f32_config() -> AcceleratorConfig {
    AcceleratorConfig {
        allow_f32_matmul: true,
        allow_numeric_change: true,
        ..AcceleratorConfig::default()
    }
}

fn assert_breakdown_zero(breakdown: BackendBufferBreakdown) {
    assert!(breakdown.is_empty());
    assert_eq!(breakdown, BackendBufferBreakdown::new());
    assert_eq!(breakdown.total(), 0);
    for class in BackendBufferClass::ALL {
        assert_eq!(breakdown.get(class), 0, "class {:?}", class);
    }
}

#[test]
fn class_mapping_and_breakdown_arithmetic_are_fixed_and_saturating() {
    assert_eq!(
        BackendBufferClass::prepared_for(DeviceClass::Cpu),
        BackendBufferClass::CpuPrepared
    );
    assert_eq!(
        BackendBufferClass::prepared_for(DeviceClass::Gpu),
        BackendBufferClass::GpuPrepared
    );
    assert_eq!(
        BackendBufferClass::prepared_for(DeviceClass::Dsp),
        BackendBufferClass::DspPrepared
    );
    assert_eq!(
        BackendBufferClass::CpuPrepared.device_class(),
        Some(DeviceClass::Cpu)
    );
    assert_eq!(BackendBufferClass::DeviceBuffer.device_class(), None);
    let mut b = BackendBufferBreakdown::new();
    assert_eq!(b.add(BackendBufferClass::GpuPrepared, 100), 100);
    assert_eq!(b.add(BackendBufferClass::GpuPrepared, 24), 124);
    assert_eq!(b.add(BackendBufferClass::DeviceBuffer, 76), 76);
    assert_eq!(b.total(), 200);
    assert_eq!(b.prepared_total(DeviceClass::Gpu), 124);
    assert_eq!(b.sub(BackendBufferClass::GpuPrepared, 500), 0);
    assert_eq!(b.total(), 76);
    assert!(!b.is_empty());
    assert_eq!(b.sub(BackendBufferClass::DeviceBuffer, 76), 0);
    assert!(b.is_empty());
}

#[test]
fn sidecar_tracks_classes_sums_to_backend_buffers_and_clears_on_detach() {
    let bytes = build_llama();
    let (_gguf, mut model) = load_model(&bytes);
    let mut raw = [0u64; LEDGER_LEN];
    fill_model_weights(&mut model, &mut raw);
    assert_eq!(
        raw[WEIGHTS],
        model.weight_bytes(),
        "one-layer fixture has no repacked weights"
    );
    assert_eq!(raw[BACKEND_BUFFERS], 0);

    let opts = opts();
    let cfg = f32_config();
    let mut session = Session::new(&model, opts).unwrap();
    let base = {
        let mut out = [0u64; LEDGER_LEN];
        fill_session_memory(&session, &mut out);
        out
    };
    assert_eq!(base[BACKEND_BUFFERS], 0);
    assert_breakdown_zero(session.accelerator_breakdown());

    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let backend = RecordingBackend::new(mock_config(), DeviceClass::Cpu);
    let plan = Session::plan_with_accelerator(&model, &opts, &backend, &cfg).unwrap();
    let ap = plan.accelerator();
    assert_eq!(ap.prepared_weight_count(), 7 + 1);
    let report = session
        .attach_accelerator(
            Box::new(backend),
            cfg,
            Box::new(LedgerBridge {
                ledger: ledger.clone(),
            }),
        )
        .unwrap();

    let b = session.accelerator_breakdown();
    assert_eq!(
        b.get(BackendBufferClass::CpuPrepared),
        ap.prepared_weight_bytes()
    );
    assert_eq!(b.get(BackendBufferClass::GpuPrepared), 0);
    assert_eq!(b.get(BackendBufferClass::DspPrepared), 0);
    assert_eq!(
        b.get(BackendBufferClass::DeviceBuffer),
        ap.activation_device_bytes()
    );
    assert_eq!(
        b.get(BackendBufferClass::HostStaging),
        ap.host_staging_bytes()
    );
    assert_eq!(b.get(BackendBufferClass::DmaBuffer), 0);
    assert_eq!(
        b.get(BackendBufferClass::PreparedTable),
        ap.prepared_table_bytes()
    );
    assert_eq!(
        b.prepared_total(DeviceClass::Cpu),
        ap.prepared_weight_bytes()
    );
    assert_eq!(b.prepared_total(DeviceClass::Gpu), 0);
    assert_eq!(b.total(), report.total_charged_bytes);
    assert_eq!(b.total(), ap.total_bytes());
    assert_eq!(b.total(), session.accelerator_memory());
    assert_eq!(
        ledger.borrow().category(MemCategory::BackendBuffers),
        b.total()
    );
    let mut out = base;
    fill_session_memory(&session, &mut out);
    assert_eq!(out[BACKEND_BUFFERS], b.total());
    assert_eq!(out[WEIGHTS], 0);
    assert_eq!(raw[WEIGHTS], model.weight_bytes());

    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(detach.released_bytes, report.total_charged_bytes);
    assert_eq!(session.accelerator_memory(), 0);
    assert_breakdown_zero(session.accelerator_breakdown());
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);
    let mut after = base;
    fill_session_memory(&session, &mut after);
    assert_eq!(after[BACKEND_BUFFERS], 0);
    assert_eq!(after[WEIGHTS], 0);
}

#[test]
fn cpu_and_gpu_prepared_copies_are_charged_per_class_without_double_counting_raw_weights() {
    let bytes = build_llama();
    let (_gguf, mut model) = load_model(&bytes);
    let mut raw = [0u64; LEDGER_LEN];
    fill_model_weights(&mut model, &mut raw);
    let weight_bytes_before = model.weight_bytes();
    assert_eq!(raw[WEIGHTS], weight_bytes_before);
    let opts = opts();
    let cfg = f32_config();
    let planned =
        Session::plan_with_accelerator(&model, &opts, &MockAccel::new(mock_config()), &cfg)
            .unwrap();
    let expected_prepared = planned.accelerator().prepared_weight_bytes();
    assert!(expected_prepared > 0);

    let cpu_ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let gpu_ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    {
        let mut cpu = Session::new(&model, opts).unwrap();
        let mut gpu = Session::new(&model, opts).unwrap();
        let cpu_report = cpu
            .attach_accelerator(
                Box::new(RecordingBackend::new(mock_config(), DeviceClass::Cpu)),
                cfg,
                Box::new(LedgerBridge {
                    ledger: cpu_ledger.clone(),
                }),
            )
            .unwrap();
        let gpu_report = gpu
            .attach_accelerator(
                Box::new(RecordingBackend::new(mock_config(), DeviceClass::Gpu)),
                cfg,
                Box::new(LedgerBridge {
                    ledger: gpu_ledger.clone(),
                }),
            )
            .unwrap();

        let cpu_b = cpu.accelerator_breakdown();
        let gpu_b = gpu.accelerator_breakdown();
        assert_eq!(
            cpu_b.get(BackendBufferClass::CpuPrepared),
            expected_prepared
        );
        assert_eq!(cpu_b.get(BackendBufferClass::GpuPrepared), 0);
        assert_eq!(gpu_b.get(BackendBufferClass::CpuPrepared), 0);
        assert_eq!(
            gpu_b.get(BackendBufferClass::GpuPrepared),
            expected_prepared
        );
        assert_eq!(
            cpu_b.prepared_total(DeviceClass::Cpu) + gpu_b.prepared_total(DeviceClass::Gpu),
            expected_prepared * 2,
            "each actual device prepared copy is charged once in its own class row"
        );
        assert_eq!(cpu_b.total(), cpu_report.total_charged_bytes);
        assert_eq!(gpu_b.total(), gpu_report.total_charged_bytes);
        assert_eq!(
            cpu_ledger.borrow().category(MemCategory::BackendBuffers),
            cpu_b.total()
        );
        assert_eq!(
            gpu_ledger.borrow().category(MemCategory::BackendBuffers),
            gpu_b.total()
        );

        assert_eq!(
            cpu.detach_accelerator().unwrap().outcome,
            AcceleratorDetachOutcome::Released
        );
        assert_eq!(
            gpu.detach_accelerator().unwrap().outcome,
            AcceleratorDetachOutcome::Released
        );
        assert_breakdown_zero(cpu.accelerator_breakdown());
        assert_breakdown_zero(gpu.accelerator_breakdown());
        assert_eq!(cpu_ledger.borrow().category(MemCategory::BackendBuffers), 0);
        assert_eq!(gpu_ledger.borrow().category(MemCategory::BackendBuffers), 0);
    }
    // The shared raw model weights are still counted once, independent of the
    // two backend prepared copies.
    let mut raw_after = [0u64; LEDGER_LEN];
    fill_model_weights(&mut model, &mut raw_after);
    assert_eq!(raw_after[WEIGHTS], weight_bytes_before);
    assert_eq!(raw_after[BACKEND_BUFFERS], 0);
}

#[test]
fn no_accelerator_and_default_config_leave_breakdown_and_ledger_unchanged() {
    let bytes = build_llama();
    let (_gguf, model) = load_model(&bytes);
    let opts = opts();
    let mut session = Session::new(&model, opts).unwrap();
    let mut out = [0u64; LEDGER_LEN];
    fill_session_memory(&session, &mut out);
    assert_eq!(out[BACKEND_BUFFERS], 0);
    assert_breakdown_zero(session.accelerator_breakdown());
    assert_eq!(session.accelerator_memory(), 0);

    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let report = session
        .attach_accelerator(
            Box::new(RecordingBackend::new(mock_config(), DeviceClass::Dsp)),
            AcceleratorConfig::default(),
            Box::new(LedgerBridge {
                ledger: ledger.clone(),
            }),
        )
        .unwrap();
    assert_eq!(report, Default::default());
    assert_eq!(session.accelerator_memory(), 0);
    assert_breakdown_zero(session.accelerator_breakdown());
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);
    let mut out = [0u64; LEDGER_LEN];
    fill_session_memory(&session, &mut out);
    assert_eq!(out[BACKEND_BUFFERS], 0);
}

#[test]
fn healthy_submission_clears_inflight_hold_and_detach_releases_all() {
    let bytes = build_llama();
    let (_gguf, model) = load_model(&bytes);
    let options = opts();
    let mut session = Session::new(&model, options).unwrap();
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let backend = RecordingBackend::new(mock_config(), DeviceClass::Cpu);
    let report = session
        .attach_accelerator(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge {
                ledger: ledger.clone(),
            }),
        )
        .unwrap();
    let attached = session.accelerator_breakdown();
    assert_eq!(attached.total(), report.total_charged_bytes);
    let empty_hold = session.accelerator_inflight();
    assert!(!empty_hold.active);
    assert_eq!(empty_hold.fence, None);
    assert!(empty_hold.held.is_empty());
    assert_eq!(empty_hold.held_bytes(), 0);

    session
        .prefill(&[1, 2], &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let hold = session.accelerator_inflight();
    assert!(!hold.active);
    assert_eq!(hold.fence, None);
    assert_eq!(hold.held_bytes(), 0);
    assert_eq!(session.accelerator_breakdown(), attached);
    assert_eq!(session.accelerator_memory(), report.total_charged_bytes);

    session
        .decode(3, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert!(!session.accelerator_inflight().active);
    assert_eq!(session.accelerator_breakdown(), attached);

    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(detach.released_bytes, report.total_charged_bytes);
    assert_eq!(detach.retained_handles, 0);
    assert_eq!(session.accelerator_memory(), 0);
    assert_breakdown_zero(session.accelerator_breakdown());
    assert_eq!(session.accelerator_inflight(), Default::default());
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);
}

#[test]
fn timeout_retains_inflight_hold_charges_and_quarantine_without_double_count() {
    let bytes = build_llama();
    let (_gguf, model) = load_model(&bytes);
    let mut session = Session::new(&model, opts()).unwrap();
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let backend = RecordingBackend::new(mock_config_with(100, None), DeviceClass::Gpu);
    let report = session
        .attach_accelerator(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge {
                ledger: ledger.clone(),
            }),
        )
        .unwrap();
    let before = session.accelerator_breakdown();
    assert_eq!(
        before.get(BackendBufferClass::GpuPrepared),
        report.prepared_weight_bytes
    );
    assert_eq!(before.total(), report.total_charged_bytes);
    assert!(!session.accelerator_inflight().active);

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
    let hold = session.accelerator_inflight();
    assert!(hold.active);
    assert!(hold.fence.is_some());
    assert!(hold.held.get(BackendBufferClass::GpuPrepared) > 0);
    assert_eq!(hold.held.get(BackendBufferClass::CpuPrepared), 0);
    assert!(hold.held.get(BackendBufferClass::DeviceBuffer) > 0);
    assert_eq!(hold.held.get(BackendBufferClass::HostStaging), 0);
    assert_eq!(hold.held.get(BackendBufferClass::DmaBuffer), 0);
    assert_eq!(hold.held.get(BackendBufferClass::PreparedTable), 0);
    assert_eq!(
        hold.held_bytes(),
        hold.held.get(BackendBufferClass::GpuPrepared)
            + hold.held.get(BackendBufferClass::DeviceBuffer)
    );
    assert!(hold.held_bytes() < before.total());

    // The hold is a view over already-charged bytes: charges stay live and
    // are never added to the breakdown or ledger a second time.
    assert_eq!(session.accelerator_breakdown(), before);
    assert_eq!(session.accelerator_memory(), report.total_charged_bytes);
    assert_eq!(
        ledger.borrow().category(MemCategory::BackendBuffers),
        report.total_charged_bytes
    );
    let mut out = [0u64; LEDGER_LEN];
    fill_session_memory(&session, &mut out);
    assert_eq!(out[BACKEND_BUFFERS], report.total_charged_bytes);

    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::QuarantinedPending);
    assert_eq!(detach.retained_handles, report.prepared_weights as u32 + 2);
    assert_eq!(detach.retained_bytes, report.total_charged_bytes);
    assert_eq!(detach.freed_handles, 0);
    assert_eq!(detach.released_bytes, 0);
    assert!(session.accelerator_attached());
    assert_eq!(session.accelerator_inflight(), hold);
    assert_eq!(session.accelerator_breakdown(), before);
    assert_eq!(session.accelerator_memory(), report.total_charged_bytes);
    assert_eq!(
        ledger.borrow().category(MemCategory::BackendBuffers),
        report.total_charged_bytes
    );
}

#[test]
fn submit_failure_clears_hold_without_releasing_charges() {
    let bytes = build_llama();
    let (_gguf, model) = load_model(&bytes);
    let mut session = Session::new(&model, opts()).unwrap();
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let backend = RecordingBackend::new(mock_config_with(0, Some(1)), DeviceClass::Cpu);
    let report = session
        .attach_accelerator(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge {
                ledger: ledger.clone(),
            }),
        )
        .unwrap();
    let before = session.accelerator_breakdown();
    assert_eq!(before.total(), report.total_charged_bytes);

    let err = session
        .prefill(&[1, 2], &Scalar, &InlinePool, &mut NoHook)
        .unwrap_err();
    assert!(err.is_accelerator_failure(), "unexpected error: {err:?}");
    let hold = session.accelerator_inflight();
    assert!(!hold.active, "a rejected submit has no accepted fence");
    assert_eq!(hold.fence, None);
    assert_eq!(hold.held_bytes(), 0);
    assert_eq!(session.accelerator_breakdown(), before);
    assert_eq!(session.accelerator_memory(), report.total_charged_bytes);
    assert_eq!(
        ledger.borrow().category(MemCategory::BackendBuffers),
        report.total_charged_bytes
    );

    // The backend was not poisoned by the pre-acceptance failure, so healthy
    // detach still frees every handle and releases every charge.
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(detach.released_bytes, report.total_charged_bytes);
    assert_breakdown_zero(session.accelerator_breakdown());
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);
}

fn assert_unresolved_wait_error_retains_and_quarantines(kind: MockWaitError, class: DeviceClass) {
    let bytes = build_llama();
    let (_gguf, model) = load_model(&bytes);
    let mut session = Session::new(&model, opts()).unwrap();
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let config = MockConfig {
        latency_ticks: 10,
        wait_error_at_call: Some(1),
        wait_error: kind,
        ..mock_config()
    };
    let report = session
        .attach_accelerator(
            Box::new(RecordingBackend::new(config, class)),
            f32_config(),
            Box::new(LedgerBridge {
                ledger: ledger.clone(),
            }),
        )
        .unwrap();
    let before = session.accelerator_breakdown();
    assert_eq!(before.total(), report.total_charged_bytes);

    let err = session
        .prefill(&[1, 2], &Scalar, &InlinePool, &mut NoHook)
        .unwrap_err();
    assert!(err.is_accelerator_failure(), "unexpected error: {err:?}");
    let hold = session.accelerator_inflight();
    assert!(hold.active, "{kind:?}: unresolved wait must keep the hold");
    assert!(hold.fence.is_some());
    assert!(hold.held_bytes() > 0);
    assert_eq!(session.accelerator_breakdown(), before);
    assert_eq!(session.accelerator_memory(), report.total_charged_bytes);
    assert_eq!(
        ledger.borrow().category(MemCategory::BackendBuffers),
        report.total_charged_bytes
    );

    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::QuarantinedPending);
    assert_eq!(detach.freed_handles, 0);
    assert_eq!(detach.released_bytes, 0);
    assert_eq!(detach.retained_handles, report.prepared_weights as u32 + 2);
    assert_eq!(detach.retained_bytes, report.total_charged_bytes);
    assert_eq!(session.accelerator_inflight(), hold);
    assert_eq!(session.accelerator_breakdown(), before);
    assert_eq!(
        ledger.borrow().category(MemCategory::BackendBuffers),
        report.total_charged_bytes
    );
}

#[test]
fn wait_device_error_with_pending_fence_keeps_hold_and_poisons() {
    assert_unresolved_wait_error_retains_and_quarantines(MockWaitError::Device, DeviceClass::Cpu);
}

#[test]
fn wait_invalid_fence_error_with_pending_fence_keeps_hold_and_poisons() {
    assert_unresolved_wait_error_retains_and_quarantines(
        MockWaitError::InvalidFence,
        DeviceClass::Gpu,
    );
}

#[test]
fn real_failed_fence_clears_hold_and_allows_healthy_detach() {
    let bytes = build_llama();
    let (_gguf, model) = load_model(&bytes);
    let mut session = Session::new(&model, opts()).unwrap();
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let config = MockConfig {
        fail_completion_at_call: Some(1),
        failure: MockFailure::OpFailed,
        ..mock_config()
    };
    let report = session
        .attach_accelerator(
            Box::new(RecordingBackend::new(config, DeviceClass::Cpu)),
            f32_config(),
            Box::new(LedgerBridge {
                ledger: ledger.clone(),
            }),
        )
        .unwrap();
    let before = session.accelerator_breakdown();
    assert_eq!(before.total(), report.total_charged_bytes);

    let err = session
        .prefill(&[1, 2], &Scalar, &InlinePool, &mut NoHook)
        .unwrap_err();
    assert!(err.is_accelerator_failure(), "unexpected error: {err:?}");
    let hold = session.accelerator_inflight();
    assert!(
        !hold.active,
        "a confirmed failed fence proves the device stopped"
    );
    assert_eq!(hold.fence, None);
    assert_eq!(hold.held_bytes(), 0);
    assert_eq!(session.accelerator_breakdown(), before);
    assert_eq!(
        ledger.borrow().category(MemCategory::BackendBuffers),
        report.total_charged_bytes
    );

    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(detach.freed_handles, report.prepared_weights as u32 + 2);
    assert_eq!(detach.released_bytes, report.total_charged_bytes);
    assert_breakdown_zero(session.accelerator_breakdown());
    assert_eq!(session.accelerator_inflight(), Default::default());
    assert_eq!(ledger.borrow().category(MemCategory::BackendBuffers), 0);
}
