//! Phase 21 M3: placement policy modes, separate prefill/decode plans,
//! caller-supplied measured costs, pressure/thermal demotion and no mixed Q8_0
//! contracts. Host-only tests use `mock-accel` and exact-f32 parity.

use std::cell::RefCell;
use std::rc::Rc;

use backend_api::{
    AcceleratorBackend, BackendError, BufferRequest, Capabilities, DeviceClass, FallbackPolicy,
    FenceId, FenceState, GraphIo, OpGraph, OpKind, Submission, TensorHandle, Timeout,
    WeightRequest,
};
use backend_scalar::Scalar;
use inference_core::memory::{fill_session_memory, BackendMemory, BACKEND_BUFFERS, LEDGER_LEN};
use inference_core::{
    AcceleratorAttachReport, AcceleratorConfig, AcceleratorDetachOutcome, AcceleratorFailure,
    AcceleratorFailureReason, BackendCosts, InferenceError, KvType, MemoryPressure, Model, NoHook,
    OpTimingSample, PlacementCosts, PlacementMode, PlacementPhaseCosts, PlacementPolicy, Session,
    SessionOptions, ThermalPlacement, ThermalSnapshot,
};
use mock_accel::{MockAccel, MockConfig, MockI8Capabilities};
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

#[derive(Clone, Copy, Debug, Default)]
struct Control {
    prepare_calls: u64,
    allocate_calls: u64,
    submit_calls: u64,
    free_calls: u64,
    live_bytes: u64,
}

struct RecordingBackend {
    inner: MockAccel,
    class: DeviceClass,
    control: Rc<RefCell<Control>>,
}

impl RecordingBackend {
    fn new(config: MockConfig, class: DeviceClass, control: Rc<RefCell<Control>>) -> Self {
        Self {
            inner: MockAccel::new(config),
            class,
            control,
        }
    }

    fn refresh(&self) {
        let mut ctl = self.control.borrow_mut();
        ctl.live_bytes = self.inner.live_bytes();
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
        let result = AcceleratorBackend::allocate(&mut self.inner, request);
        if result.is_ok() {
            self.control.borrow_mut().allocate_calls += 1;
        }
        self.refresh();
        result
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        let result = AcceleratorBackend::free(&mut self.inner, handle);
        if result.is_ok() {
            self.control.borrow_mut().free_calls += 1;
        }
        self.refresh();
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
        let result = AcceleratorBackend::submit_graph(&mut self.inner, graph, io, policy);
        if result.is_ok() {
            self.control.borrow_mut().submit_calls += 1;
        }
        self.refresh();
        result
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
        if result.is_ok() {
            self.control.borrow_mut().prepare_calls += 1;
        }
        self.refresh();
        result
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

struct AttachStats {
    result: Result<AcceleratorAttachReport, InferenceError>,
    control: Rc<RefCell<Control>>,
    ledger: Rc<RefCell<MemoryLedger>>,
}

fn attach(
    session: &mut Session<'_, '_>,
    config: AcceleratorConfig,
    mock: MockConfig,
    class: DeviceClass,
    policy: PlacementPolicy,
) -> AttachStats {
    let control = Rc::new(RefCell::new(Control::default()));
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let backend = RecordingBackend::new(mock, class, control.clone());
    let result = session.attach_accelerator_with_policy(
        Box::new(backend),
        config,
        Box::new(LedgerBridge {
            ledger: ledger.clone(),
        }),
        policy,
    );
    AttachStats {
        result,
        control,
        ledger,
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
        // Raw GGML Q8_0 blocks (f16 scale + 32 i8 values); placement tests do
        // not compare Q8 accelerator output bits.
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

/// Tiny synthetic one-layer Llama; `proj_ty` is 0 (F32) or 8 (Q8_0).
fn build_llama(proj_ty: u32) -> Vec<u8> {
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
        push(
            &mut entries,
            format!("blk.0.{suffix}"),
            cols,
            rows,
            proj_ty,
            seed,
        );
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

fn mock_config(class: DeviceClass, q8_f32: bool) -> MockConfig {
    MockConfig {
        capabilities: MockI8Capabilities {
            q8_0_f32_activation: q8_f32,
            ..MockI8Capabilities::default()
        },
        device_class: class,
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

fn q8_config() -> AcceleratorConfig {
    AcceleratorConfig {
        allow_q8_0_f32_matmul: true,
        allow_numeric_change: true,
        ..AcceleratorConfig::default()
    }
}

fn f32_bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn run_cpu_reference(model: &Model<'_>, prompt: &[u32], next: u32) -> (Vec<u32>, Vec<u32>) {
    let mut session = Session::new(model, opts()).unwrap();
    session
        .prefill(prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let prefill = f32_bits(session.logits());
    session
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let decode = f32_bits(session.logits());
    (prefill, decode)
}

fn measured_cost(tok_per_sec_x10: u64) -> BackendCosts {
    let mut costs = BackendCosts::default();
    costs.timing[OpKind::MatMul.index()] =
        Some(OpTimingSample::new(10_000_000_000, tok_per_sec_x10));
    costs
}

fn measured_phase(cpu_x10: u64, accel_x10: u64) -> PlacementPhaseCosts {
    PlacementPhaseCosts {
        cpu: measured_cost(cpu_x10),
        accelerator: measured_cost(accel_x10),
    }
}

fn timing_costs(cpu_ns: u64, accel_ns: u64) -> PlacementCosts {
    let mut cpu = BackendCosts::default();
    cpu.timing[OpKind::MatMul.index()] = Some(OpTimingSample::new(cpu_ns, 1));
    let mut accelerator = BackendCosts::default();
    accelerator.timing[OpKind::MatMul.index()] = Some(OpTimingSample::new(accel_ns, 1));
    let phase = PlacementPhaseCosts { cpu, accelerator };
    PlacementCosts {
        prefill: phase,
        decode: phase,
    }
}

#[test]
fn poco_f3_measured_costs_hybrid_chooses_cpu_for_both_phases() {
    // benchmarks/results/alioth-baremetal/phase21-hardware/2026-12-19/README.md:
    // SmolLM2-135M Q8_0, 1 worker, native CPU 218.4/58.2 tok/s prefill/decode;
    // OUNPU cpu 36.7/26.0; OUNPU vulkan 5.8-5.9/5.1-5.2. Costs are per-token
    // ns samples derived from those measured rates (rates x10 are calls over a
    // fixed 10 s window, avoiding rounded decimals).
    let bytes = build_llama(8);
    let (_gguf, model) = load_model(&bytes);
    let prompt = [1u32, 2, 3, 4];
    let next = 5u32;
    let (cpu_prefill, cpu_decode) = run_cpu_reference(&model, &prompt, next);

    for (label, accel_prefill_x10, accel_decode_x10) in [
        ("ounpu-cpu", 367, 260),
        ("ounpu-vulkan-low", 58, 51),
        ("ounpu-vulkan-high", 59, 52),
    ] {
        let policy = PlacementPolicy {
            prefill: PlacementMode::HybridAutomatic,
            decode: PlacementMode::HybridAutomatic,
            costs: PlacementCosts {
                prefill: measured_phase(2184, accel_prefill_x10),
                decode: measured_phase(582, accel_decode_x10),
            },
            ..PlacementPolicy::default()
        };
        let mut session = Session::new(&model, opts()).unwrap();
        let stats = attach(
            &mut session,
            q8_config(),
            mock_config(DeviceClass::Gpu, true),
            DeviceClass::Gpu,
            policy,
        );
        let report = stats.result.unwrap();
        assert_eq!(
            report,
            AcceleratorAttachReport::default(),
            "{label}: demoted hybrid must prepare nothing"
        );
        assert_eq!(stats.control.borrow().prepare_calls, 0, "{label}");
        assert_eq!(stats.control.borrow().allocate_calls, 0, "{label}");
        assert_eq!(
            stats.ledger.borrow().category(MemCategory::BackendBuffers),
            0,
            "{label}: ledger unchanged"
        );
        assert!(session.accelerator_breakdown().is_empty(), "{label}");
        assert_eq!(session.accelerator_memory(), 0, "{label}");
        session
            .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        assert_eq!(
            f32_bits(session.logits()),
            cpu_prefill,
            "{label}: hybrid must choose CPU for prefill"
        );
        session
            .decode(next, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        assert_eq!(
            f32_bits(session.logits()),
            cpu_decode,
            "{label}: hybrid must choose CPU for decode"
        );
        let exec = session.backend_execution_report();
        assert_eq!(exec.node_ops_per_backend[1], 0, "{label}");
        assert_eq!(exec.matmul_ops_per_backend[1], 0, "{label}");
        assert_eq!(stats.control.borrow().submit_calls, 0, "{label}");
        assert_eq!(session.fallback_counts().total(), 0, "{label}");
        assert_eq!(
            stats.ledger.borrow().category(MemCategory::BackendBuffers),
            0
        );
        assert_eq!(
            session.detach_accelerator().unwrap().outcome,
            AcceleratorDetachOutcome::Released
        );
    }
}

fn assert_hybrid_cost_case(costs: PlacementCosts, expect_accelerator: bool, pre_demoted: bool) {
    let bytes = build_llama(0);
    let (_gguf, model) = load_model(&bytes);
    let prompt = [1u32, 2, 3, 4];
    let next = 5u32;
    let (cpu_prefill, cpu_decode) = run_cpu_reference(&model, &prompt, next);
    let policy = PlacementPolicy {
        prefill: PlacementMode::HybridAutomatic,
        decode: PlacementMode::HybridAutomatic,
        costs,
        ..PlacementPolicy::default()
    };
    let mut session = Session::new(&model, opts()).unwrap();
    let stats = attach(
        &mut session,
        f32_config(),
        mock_config(DeviceClass::Gpu, false),
        DeviceClass::Gpu,
        policy,
    );
    let report = stats.result.unwrap();
    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_prefill);
    session
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_decode);
    let exec = session.backend_execution_report();
    if expect_accelerator {
        assert!(report.prepared_weights > 0);
        assert!(stats.control.borrow().prepare_calls > 0);
        assert!(stats.control.borrow().allocate_calls > 0);
        assert!(exec.matmul_ops_per_backend[1] > 0);
        assert!(stats.control.borrow().submit_calls > 0);
        assert!(stats.ledger.borrow().category(MemCategory::BackendBuffers) > 0);
    } else {
        assert_eq!(report, AcceleratorAttachReport::default());
        assert_eq!(session.accelerator_memory(), 0);
        assert!(session.accelerator_breakdown().is_empty());
        assert_eq!(
            stats.ledger.borrow().category(MemCategory::BackendBuffers),
            0
        );
        assert_eq!(exec.node_ops_per_backend[1], 0);
        assert_eq!(exec.matmul_ops_per_backend[1], 0);
        assert_eq!(stats.control.borrow().submit_calls, 0);
        if pre_demoted {
            assert_eq!(stats.control.borrow().prepare_calls, 0);
            assert_eq!(stats.control.borrow().allocate_calls, 0);
        } else {
            // (b): planning needed the prepared set, then released it all.
            assert!(stats.control.borrow().prepare_calls > 0);
            assert!(stats.control.borrow().allocate_calls > 0);
            assert!(stats.control.borrow().free_calls > 0);
        }
    }
    assert_eq!(session.fallback_counts().total(), 0);
}

#[test]
fn hybrid_cpu_on_missing_tied_or_worse_and_accelerator_only_on_measured_win() {
    assert_hybrid_cost_case(PlacementCosts::default(), false, true);
    let mut cpu_missing = timing_costs(4_000, 1_000);
    cpu_missing.prefill.cpu.timing[OpKind::MatMul.index()] = None;
    cpu_missing.decode.cpu.timing[OpKind::MatMul.index()] = None;
    assert_hybrid_cost_case(cpu_missing, false, true);
    let mut accel_missing = timing_costs(4_000, 1_000);
    accel_missing.prefill.accelerator.timing[OpKind::MatMul.index()] = None;
    accel_missing.decode.accelerator.timing[OpKind::MatMul.index()] = None;
    assert_hybrid_cost_case(accel_missing, false, true);
    assert_hybrid_cost_case(timing_costs(1_000, 1_000), false, true);
    assert_hybrid_cost_case(timing_costs(1_000, 2_000), false, true);
    let mut overhead_worse = timing_costs(4_000, 1_000);
    overhead_worse.prefill.accelerator.queue_ns = 5_000;
    overhead_worse.decode.accelerator.queue_ns = 5_000;
    // Accelerator MatMul timing is lower, so (a) does not pre-demote; the
    // plan sees queue overhead and chooses CPU, then (b) releases everything.
    assert_hybrid_cost_case(overhead_worse, false, false);
    assert_hybrid_cost_case(timing_costs(4_000, 1_000), true, false);
}

#[test]
fn cpu_only_is_default_mode_and_attaches_without_allocating_or_submitting() {
    let bytes = build_llama(0);
    let (_gguf, model) = load_model(&bytes);
    let prompt = [1u32, 2, 3, 4];
    let next = 5u32;
    let (cpu_prefill, cpu_decode) = run_cpu_reference(&model, &prompt, next);
    let mut session = Session::new(&model, opts()).unwrap();
    let policy = PlacementPolicy::default();
    assert_eq!(policy.prefill, PlacementMode::CpuOnly);
    assert_eq!(policy.decode, PlacementMode::CpuOnly);
    let stats = attach(
        &mut session,
        f32_config(),
        mock_config(DeviceClass::Gpu, false),
        DeviceClass::Gpu,
        policy,
    );
    let report = stats.result.unwrap();
    assert_eq!(report, AcceleratorAttachReport::default());
    assert_eq!(stats.control.borrow().prepare_calls, 0);
    assert_eq!(stats.control.borrow().allocate_calls, 0);
    assert_eq!(
        stats.ledger.borrow().category(MemCategory::BackendBuffers),
        0
    );
    assert!(session.accelerator_attached());
    assert_eq!(session.accelerator_memory(), 0);
    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_prefill);
    session
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_decode);
    let exec = session.backend_execution_report();
    assert_eq!(exec.node_ops_per_backend[1], 0);
    assert_eq!(exec.matmul_ops_per_backend[1], 0);
    assert_eq!(stats.control.borrow().submit_calls, 0);
    assert_eq!(session.fallback_counts().total(), 0);
    assert_eq!(
        session.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );
}

#[test]
fn preferred_modes_require_matching_device_class() {
    let bytes = build_llama(0);
    let (_gguf, model) = load_model(&bytes);
    let prompt = [1u32, 2, 3, 4];
    let next = 5u32;
    let (cpu_prefill, cpu_decode) = run_cpu_reference(&model, &prompt, next);

    for (mode, class, expect_accel) in [
        (PlacementMode::GpuPreferred, DeviceClass::Gpu, true),
        (PlacementMode::DspPreferred, DeviceClass::Dsp, true),
        (PlacementMode::GpuPreferred, DeviceClass::Cpu, false),
        (PlacementMode::DspPreferred, DeviceClass::Gpu, false),
    ] {
        let policy = PlacementPolicy::with_modes(mode, mode);
        let mut session = Session::new(&model, opts()).unwrap();
        let stats = attach(
            &mut session,
            f32_config(),
            mock_config(class, false),
            class,
            policy,
        );
        let report = stats.result.unwrap();
        if expect_accel {
            assert!(report.total_charged_bytes > 0, "{mode:?}/{class:?}");
            assert!(stats.control.borrow().prepare_calls > 0);
        } else {
            assert_eq!(
                report,
                AcceleratorAttachReport::default(),
                "{mode:?}/{class:?}"
            );
            assert_eq!(stats.control.borrow().prepare_calls, 0);
            assert_eq!(stats.control.borrow().allocate_calls, 0);
            assert_eq!(
                stats.ledger.borrow().category(MemCategory::BackendBuffers),
                0
            );
        }
        session
            .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        assert_eq!(f32_bits(session.logits()), cpu_prefill);
        session
            .decode(next, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        assert_eq!(f32_bits(session.logits()), cpu_decode);
        let exec = session.backend_execution_report();
        if expect_accel {
            assert!(exec.matmul_ops_per_backend[1] > 0);
            assert!(stats.control.borrow().submit_calls > 0);
        } else {
            assert_eq!(exec.node_ops_per_backend[1], 0);
            assert_eq!(exec.matmul_ops_per_backend[1], 0);
            assert_eq!(stats.control.borrow().submit_calls, 0);
        }
        assert_eq!(
            session.detach_accelerator().unwrap().outcome,
            AcceleratorDetachOutcome::Released
        );
    }

    // Preferred does not bypass contract/config eligibility: with default
    // config no weights are eligible, so nothing is allocated or accelerated.
    let policy =
        PlacementPolicy::with_modes(PlacementMode::GpuPreferred, PlacementMode::GpuPreferred);
    let mut session = Session::new(&model, opts()).unwrap();
    let stats = attach(
        &mut session,
        AcceleratorConfig::default(),
        mock_config(DeviceClass::Gpu, false),
        DeviceClass::Gpu,
        policy,
    );
    assert_eq!(stats.result.unwrap(), AcceleratorAttachReport::default());
    assert_eq!(stats.control.borrow().prepare_calls, 0);
    assert_eq!(stats.control.borrow().allocate_calls, 0);
    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_prefill);
    assert_eq!(
        session.backend_execution_report().matmul_ops_per_backend[1],
        0
    );
    assert_eq!(stats.control.borrow().submit_calls, 0);
}

#[test]
fn prefill_and_decode_placement_are_independent() {
    let bytes = build_llama(0);
    let (_gguf, model) = load_model(&bytes);
    let prompt = [1u32, 6, 7, 2];
    let next = 5u32;
    let (cpu_prefill, cpu_decode) = run_cpu_reference(&model, &prompt, next);

    // Prefill GPU-preferred, decode CPU-only.
    let policy = PlacementPolicy::with_modes(PlacementMode::GpuPreferred, PlacementMode::CpuOnly);
    let mut session = Session::new(&model, opts()).unwrap();
    let stats = attach(
        &mut session,
        f32_config(),
        mock_config(DeviceClass::Gpu, false),
        DeviceClass::Gpu,
        policy,
    );
    stats.result.unwrap();
    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_prefill);
    let after_prefill = session.backend_execution_report();
    let prefill_submits = stats.control.borrow().submit_calls;
    assert!(after_prefill.matmul_ops_per_backend[1] > 0);
    assert!(prefill_submits > 0);
    session
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_decode);
    let after_decode = session.backend_execution_report();
    assert_eq!(
        after_decode.matmul_ops_per_backend[1], after_prefill.matmul_ops_per_backend[1],
        "decode is CPU-only and must add no accelerator matmuls"
    );
    assert_eq!(
        stats.control.borrow().submit_calls,
        prefill_submits,
        "decode must not submit to the accelerator"
    );
    assert_eq!(
        session.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );

    // Prefill CPU-only, decode GPU-preferred (including the head plan).
    let policy = PlacementPolicy::with_modes(PlacementMode::CpuOnly, PlacementMode::GpuPreferred);
    let mut session = Session::new(&model, opts()).unwrap();
    let stats = attach(
        &mut session,
        f32_config(),
        mock_config(DeviceClass::Gpu, false),
        DeviceClass::Gpu,
        policy,
    );
    stats.result.unwrap();
    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_prefill);
    let after_prefill = session.backend_execution_report();
    assert_eq!(after_prefill.matmul_ops_per_backend[1], 0);
    assert_eq!(stats.control.borrow().submit_calls, 0);
    session
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_decode);
    let after_decode = session.backend_execution_report();
    assert!(after_decode.matmul_ops_per_backend[1] > 0);
    assert!(stats.control.borrow().submit_calls > 0);
}

#[test]
fn memory_pressure_refuses_preferred_without_allocating_and_demotes_hybrid() {
    let bytes = build_llama(0);
    let (_gguf, model) = load_model(&bytes);
    let prompt = [1u32, 2, 3, 4];
    let next = 5u32;
    let (cpu_prefill, cpu_decode) = run_cpu_reference(&model, &prompt, next);
    let planned = Session::plan_with_accelerator(
        &model,
        &opts(),
        &MockAccel::new(mock_config(DeviceClass::Gpu, false)),
        &f32_config(),
    )
    .unwrap();
    let total = planned.backend_buffers_bytes();
    assert!(total > 0);

    let pressure = MemoryPressure {
        budget_headroom: Some(total - 1),
        largest_free_block: None,
    };
    let policy = PlacementPolicy {
        prefill: PlacementMode::GpuPreferred,
        decode: PlacementMode::GpuPreferred,
        memory_pressure: pressure,
        ..PlacementPolicy::default()
    };
    let mut session = Session::new(&model, opts()).unwrap();
    let stats = attach(
        &mut session,
        f32_config(),
        mock_config(DeviceClass::Gpu, false),
        DeviceClass::Gpu,
        policy,
    );
    assert_eq!(
        stats.result.unwrap_err(),
        InferenceError::OutOfMemoryBudget { requested: total }
    );
    assert_eq!(stats.control.borrow().prepare_calls, 0);
    assert_eq!(stats.control.borrow().allocate_calls, 0);
    assert_eq!(stats.control.borrow().submit_calls, 0);
    assert!(!session.accelerator_attached());
    assert_eq!(session.accelerator_memory(), 0);
    assert_eq!(
        stats.ledger.borrow().category(MemCategory::BackendBuffers),
        0
    );

    let policy = PlacementPolicy {
        prefill: PlacementMode::HybridAutomatic,
        decode: PlacementMode::HybridAutomatic,
        costs: timing_costs(4_000, 1_000),
        memory_pressure: pressure,
        ..PlacementPolicy::default()
    };
    let mut session = Session::new(&model, opts()).unwrap();
    let stats = attach(
        &mut session,
        f32_config(),
        mock_config(DeviceClass::Gpu, false),
        DeviceClass::Gpu,
        policy,
    );
    assert_eq!(stats.result.unwrap(), AcceleratorAttachReport::default());
    assert_eq!(stats.control.borrow().prepare_calls, 0);
    assert_eq!(stats.control.borrow().allocate_calls, 0);
    assert_eq!(
        stats.ledger.borrow().category(MemCategory::BackendBuffers),
        0
    );
    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_prefill);
    session
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_decode);
    let exec = session.backend_execution_report();
    assert_eq!(exec.node_ops_per_backend[1], 0);
    assert_eq!(exec.matmul_ops_per_backend[1], 0);
    assert_eq!(stats.control.borrow().submit_calls, 0);
    assert_eq!(
        session.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );
}

#[test]
fn thermal_throttle_only_demotes_placement_to_cpu() {
    let bytes = build_llama(0);
    let (_gguf, model) = load_model(&bytes);
    let prompt = [1u32, 2, 3, 4];
    let next = 5u32;
    let (cpu_prefill, cpu_decode) = run_cpu_reference(&model, &prompt, next);
    let throttled = ThermalPlacement {
        snapshot: ThermalSnapshot {
            temperature_millicelsius: Some(60_000),
            current_khz: Some(1_000_000),
            max_khz: Some(2_000_000),
        },
        accelerator_throttled: true,
    };
    for policy in [
        PlacementPolicy {
            prefill: PlacementMode::GpuPreferred,
            decode: PlacementMode::GpuPreferred,
            thermal: throttled,
            ..PlacementPolicy::default()
        },
        PlacementPolicy {
            prefill: PlacementMode::HybridAutomatic,
            decode: PlacementMode::HybridAutomatic,
            costs: timing_costs(4_000, 1_000),
            thermal: throttled,
            ..PlacementPolicy::default()
        },
    ] {
        let mut session = Session::new(&model, opts()).unwrap();
        let stats = attach(
            &mut session,
            f32_config(),
            mock_config(DeviceClass::Gpu, false),
            DeviceClass::Gpu,
            policy,
        );
        assert_eq!(stats.result.unwrap(), AcceleratorAttachReport::default());
        assert_eq!(stats.control.borrow().prepare_calls, 0);
        assert_eq!(stats.control.borrow().allocate_calls, 0);
        assert_eq!(
            stats.ledger.borrow().category(MemCategory::BackendBuffers),
            0
        );
        session
            .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        assert_eq!(f32_bits(session.logits()), cpu_prefill);
        session
            .decode(next, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        assert_eq!(f32_bits(session.logits()), cpu_decode);
        let exec = session.backend_execution_report();
        assert_eq!(exec.node_ops_per_backend[1], 0);
        assert_eq!(exec.matmul_ops_per_backend[1], 0);
        assert_eq!(stats.control.borrow().submit_calls, 0);
        assert_eq!(
            session.detach_accelerator().unwrap().outcome,
            AcceleratorDetachOutcome::Released
        );
    }
}

#[test]
fn mixed_q8_0_contract_across_phases_is_refused_numerical_refusal() {
    let bytes = build_llama(8);
    let (_gguf, model) = load_model(&bytes);
    let prompt = [1u32, 2, 3, 4];
    let next = 5u32;
    let (cpu_prefill, cpu_decode) = run_cpu_reference(&model, &prompt, next);
    let policy = PlacementPolicy::with_modes(PlacementMode::GpuPreferred, PlacementMode::CpuOnly);
    let mut session = Session::new(&model, opts()).unwrap();
    let stats = attach(
        &mut session,
        q8_config(),
        mock_config(DeviceClass::Gpu, true),
        DeviceClass::Gpu,
        policy,
    );
    let err = stats.result.unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::NumericalRefusal,
        })
    );
    assert_eq!(stats.control.borrow().submit_calls, 0);
    assert!(!session.accelerator_attached());
    assert_eq!(session.accelerator_memory(), 0);
    assert!(session.accelerator_breakdown().is_empty());
    assert_eq!(
        stats.ledger.borrow().category(MemCategory::BackendBuffers),
        0
    );
    let mut out = [0u64; LEDGER_LEN];
    fill_session_memory(&session, &mut out);
    assert_eq!(out[BACKEND_BUFFERS], 0);

    // The refused policy left the session usable on the CPU path.
    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_prefill);
    session
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(f32_bits(session.logits()), cpu_decode);

    // Hybrid is also refused if its per-phase measurements select different
    // Q8_0 contracts (accelerator f32 prefill, CPU SDOT decode).
    let policy = PlacementPolicy {
        prefill: PlacementMode::HybridAutomatic,
        decode: PlacementMode::HybridAutomatic,
        costs: PlacementCosts {
            prefill: PlacementPhaseCosts {
                cpu: measured_cost(400),
                accelerator: measured_cost(100),
            },
            decode: PlacementPhaseCosts {
                cpu: measured_cost(100),
                accelerator: measured_cost(400),
            },
        },
        ..PlacementPolicy::default()
    };
    let mut session = Session::new(&model, opts()).unwrap();
    let stats = attach(
        &mut session,
        q8_config(),
        mock_config(DeviceClass::Gpu, true),
        DeviceClass::Gpu,
        policy,
    );
    assert_eq!(
        stats.result.unwrap_err(),
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::NumericalRefusal,
        })
    );
    assert_eq!(stats.control.borrow().submit_calls, 0);
    assert!(!session.accelerator_attached());
    assert_eq!(
        stats.ledger.borrow().category(MemCategory::BackendBuffers),
        0
    );
}
