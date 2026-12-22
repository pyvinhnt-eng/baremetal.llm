//! Phase 21 X6: multi-backend Llama dispatch through `MatMulPrepared`.
//!
//! Host-only tests use `mock-accel`: exact f32 parity against CPU, injected
//! failures with counted f32 fallback, Q8_0 contract refusal + Conversation
//! rollback, timeout poison/quarantine, and cancellation.

use std::cell::RefCell;
use std::rc::Rc;

use backend_api::{
    AcceleratorBackend, BackendError, BufferRequest, Capabilities, FallbackPolicy, FenceId,
    FenceState, GraphIo, OpGraph, Submission, TensorHandle, Timeout, WeightRequest,
};
use backend_scalar::Scalar;
use inference_core::conversation::{Conversation, Recovery};
use inference_core::memory::{BackendMemory, BACKEND_BUFFERS, LEDGER_LEN};
use inference_core::{
    repack_q8_0x4, AcceleratorConfig, AcceleratorDetachOutcome, AcceleratorFailure,
    AcceleratorFailureReason, InferenceError, KvType, Model, NoHook, Sampler, SamplerConfig,
    Session, SessionOptions, StepHook,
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

#[derive(Clone, Debug, Default)]
struct Control {
    fail_next_submit: bool,
    timeout_next_wait: bool,
    submissions: u64,
    prepare_calls: u64,
    allocate_calls: u64,
    free_calls: u64,
    alloc_count: u64,
    free_count: u64,
    live_bytes: u64,
    total_allocated_bytes: u64,
    poisoned: bool,
}

struct SharedBackend {
    inner: MockAccel,
    control: Rc<RefCell<Control>>,
}

impl SharedBackend {
    fn new(config: MockConfig, control: Rc<RefCell<Control>>) -> Self {
        Self {
            inner: MockAccel::new(config),
            control,
        }
    }

    fn refresh(&self) {
        let mut ctl = self.control.borrow_mut();
        ctl.alloc_count = self.inner.alloc_count();
        ctl.free_count = self.inner.free_count();
        ctl.live_bytes = self.inner.live_bytes();
        ctl.total_allocated_bytes = self.inner.total_allocated_bytes();
        ctl.poisoned = self.inner.is_poisoned();
        ctl.submissions = u64::from(self.inner.submissions());
    }
}

impl AcceleratorBackend for SharedBackend {
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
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
        {
            let mut ctl = self.control.borrow_mut();
            if ctl.fail_next_submit {
                ctl.fail_next_submit = false;
                return Err(BackendError::Device("injected test failure"));
            }
        }
        let result = AcceleratorBackend::submit_graph(&mut self.inner, graph, io, policy);
        self.refresh();
        result
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        AcceleratorBackend::poll(&self.inner, fence)
    }

    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError> {
        {
            let mut ctl = self.control.borrow_mut();
            if ctl.timeout_next_wait {
                ctl.timeout_next_wait = false;
                return Err(BackendError::Timeout {
                    fence,
                    waited_ticks: timeout.max_ticks,
                });
            }
        }
        let result = AcceleratorBackend::wait(&mut self.inner, fence, timeout);
        self.refresh();
        result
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
        context_len: 40,
        max_bytes: u64::MAX,
        kv_type: KvType::F32,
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

struct AttachedSessionStats {
    control: Rc<RefCell<Control>>,
    ledger: Rc<RefCell<MemoryLedger>>,
    detach: inference_core::AcceleratorAttachReport,
    total_bytes: u64,
}

fn attach_backend(
    session: &mut Session<'_, '_>,
    config: AcceleratorConfig,
    q8_f32: bool,
    latency_ticks: u64,
) -> AttachedSessionStats {
    let control = Rc::new(RefCell::new(Control::default()));
    let ledger = Rc::new(RefCell::new(MemoryLedger::new()));
    let backend = SharedBackend::new(mock_config(q8_f32, latency_ticks), control.clone());
    let report = session
        .attach_accelerator(
            Box::new(backend),
            config,
            Box::new(LedgerBridge {
                ledger: ledger.clone(),
            }),
        )
        .unwrap();
    AttachedSessionStats {
        control,
        ledger,
        total_bytes: report.total_charged_bytes,
        detach: report,
    }
}

fn assert_bits_equal(a: &[f32], b: &[f32]) {
    assert_eq!(a.len(), b.len());
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        assert_eq!(x.to_bits(), y.to_bits(), "logit {i}: {x} bits != {y} bits");
    }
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

#[test]
fn no_accelerator_path_matches_default_attach_and_plan_is_unchanged() {
    let bytes = build_llama(0, 2);
    let (_gguf, model) = load_model(&bytes);
    let opts = opts();
    let prompt: Vec<u32> = (0..17).map(|i| ((i * 7 + 3) % VOCAB) as u32).collect();

    let base_plan = Session::plan(&model, &opts).unwrap();
    let mut cpu = Session::new(&model, opts).unwrap();
    cpu.prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let mut cpu_logits = vec![cpu.logits().to_vec()];
    let mut tok = argmax(cpu.logits());
    let mut cpu_tokens = vec![tok];
    for _ in 0..4 {
        cpu.decode(tok, &Scalar, &InlinePool, &mut NoHook).unwrap();
        cpu_logits.push(cpu.logits().to_vec());
        tok = argmax(cpu.logits());
        cpu_tokens.push(tok);
    }
    assert_eq!(cpu.backend_execution_report().backend_id, None);

    let mock = MockAccel::new(mock_config(false, 0));
    let plan = Session::plan_with_accelerator(&model, &opts, &mock, &AcceleratorConfig::default())
        .unwrap();
    assert_eq!(plan.base(), &base_plan);
    assert_eq!(plan.accelerator().prepared_weight_count(), 0);
    assert_eq!(plan.accelerator().total_bytes(), 0);

    let mut attached = Session::new(&model, opts).unwrap();
    let stats = attach_backend(&mut attached, AcceleratorConfig::default(), false, 0);
    assert_eq!(stats.control.borrow().prepare_calls, 0);
    assert_eq!(stats.control.borrow().allocate_calls, 0);
    attached
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_bits_equal(attached.logits(), &cpu_logits[0]);
    let mut tok = argmax(attached.logits());
    assert_eq!(tok, cpu_tokens[0]);
    for step in 0..4 {
        attached
            .decode(tok, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        assert_bits_equal(attached.logits(), &cpu_logits[step + 1]);
        tok = argmax(attached.logits());
        assert_eq!(tok, cpu_tokens[step + 1]);
    }
    assert_eq!(attached.op_counters(), cpu.op_counters());
    assert_eq!(attached.fallback_counts().total(), 0);
    let report = attached.backend_execution_report();
    assert_eq!(report.backend_id, Some(1));
    assert!(report.node_ops_per_backend[0] > 0);
    assert_eq!(report.matmul_ops_per_backend[1], 0);
    assert_eq!(attached.schedule_stats().fallback_nodes, 0);
    let detach = attached.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(detach.released_bytes, 0);
}

#[test]
fn exact_f32_mock_matches_cpu_logits_bit_for_bit_and_reports_provenance() {
    let bytes = build_llama(0, 2);
    let (_gguf, model) = load_model(&bytes);
    let opts = opts();
    let prompt: Vec<u32> = (0..17).map(|i| ((i * 7 + 3) % VOCAB) as u32).collect();

    let mut cpu = Session::new(&model, opts).unwrap();
    cpu.prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let mut cpu_logits = vec![cpu.logits().to_vec()];
    let mut tok = argmax(cpu.logits());
    let mut cpu_tokens = vec![tok];
    for _ in 0..8 {
        cpu.decode(tok, &Scalar, &InlinePool, &mut NoHook).unwrap();
        cpu_logits.push(cpu.logits().to_vec());
        tok = argmax(cpu.logits());
        cpu_tokens.push(tok);
    }

    let config = f32_config(FallbackPolicy::DISABLED, 0);
    let mut accel = Session::new(&model, opts).unwrap();
    let stats = attach_backend(&mut accel, config, false, 0);
    assert_eq!(stats.detach.prepared_weights, 15);
    assert!(stats.detach.device_bytes > 0);
    accel
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_bits_equal(accel.logits(), &cpu_logits[0]);
    let mut tok = argmax(accel.logits());
    assert_eq!(tok, cpu_tokens[0]);
    for step in 0..8 {
        accel
            .decode(tok, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        assert_bits_equal(accel.logits(), &cpu_logits[step + 1]);
        tok = argmax(accel.logits());
        assert_eq!(tok, cpu_tokens[step + 1]);
    }
    assert_eq!(accel.op_counters(), cpu.op_counters());
    assert_eq!(accel.fallback_counts().total(), 0);
    let sched = accel.schedule_stats();
    assert_eq!(sched.fallback_nodes, 0);
    assert_eq!(sched.placed_nodes, sched.executed_nodes);
    let report = accel.backend_execution_report();
    assert_eq!(report.backend_id, Some(1));
    assert_eq!(report.matmul_ops_per_backend[1], cpu.op_counters().matmul);
    assert_eq!(report.matmul_ops_per_backend[0], 0);
    assert!(report.node_ops_per_backend[1] > 0);
    assert!(report.node_ops_per_backend[0] > 0);
    assert_eq!(stats.control.borrow().free_calls, 0);
    assert_eq!(stats.control.borrow().live_bytes, stats.detach.device_bytes);
    assert_eq!(
        stats.ledger.borrow().category(MemCategory::BackendBuffers),
        stats.total_bytes
    );

    // Detach frees every handle, releases ledger charge and restores CPU plans.
    let detach = accel.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(detach.freed_handles, 17);
    assert_eq!(detach.released_bytes, stats.total_bytes);
    assert_eq!(stats.control.borrow().free_calls, 17);
    assert_eq!(stats.control.borrow().live_bytes, 0);
    assert_eq!(
        stats.control.borrow().free_count,
        stats.control.borrow().alloc_count
    );
    assert_eq!(
        stats.ledger.borrow().category(MemCategory::BackendBuffers),
        0
    );
    let next = (tok + 1) % VOCAB as u32;
    cpu.decode(next, &Scalar, &InlinePool, &mut NoHook).unwrap();
    accel
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_bits_equal(accel.logits(), cpu.logits());
    assert_eq!(accel.detach_accelerator().unwrap().released_bytes, 0);
}

#[test]
fn f32_injected_failure_counts_one_fallback_and_still_matches_cpu() {
    let bytes = build_llama(0, 2);
    let (_gguf, model) = load_model(&bytes);
    let opts = opts();
    let prompt: Vec<u32> = (0..8).map(|i| (i % VOCAB) as u32).collect();

    let mut cpu = Session::new(&model, opts).unwrap();
    cpu.prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let next = 5u32;
    cpu.decode(next, &Scalar, &InlinePool, &mut NoHook).unwrap();

    let mut accel = Session::new(&model, opts).unwrap();
    let stats = attach_backend(
        &mut accel,
        f32_config(FallbackPolicy::PER_OP_EXACT, 0),
        false,
        0,
    );
    accel
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    stats.control.borrow_mut().fail_next_submit = true;
    accel
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_bits_equal(accel.logits(), cpu.logits());
    let fallback = accel.fallback_counts();
    assert_eq!(
        fallback.get(
            backend_api::OpKind::MatMul,
            inference_core::FallbackReason::SubmissionRejected
        ),
        1
    );
    assert_eq!(fallback.total(), 1);
    let sched = accel.schedule_stats();
    assert_eq!(sched.fallback_nodes, 1);
    assert_eq!(
        sched.placed_nodes + sched.fallback_nodes,
        sched.executed_nodes
    );
    let report = accel.backend_execution_report();
    // The CPU fallback ran the full failing fused node (3 matrices).
    assert_eq!(report.matmul_ops_per_backend[0], 3);
    assert_eq!(
        report.matmul_ops_per_backend[0] + report.matmul_ops_per_backend[1],
        accel.op_counters().matmul
    );
}

#[test]
fn q8_f32_failure_is_typed_and_conversation_rolls_back_to_boundary() {
    let bytes = build_llama(8, 1);
    let (_gguf, model) = load_model(&bytes);
    let mut session = Session::new(&model, opts()).unwrap();
    let stats = attach_backend(
        &mut session,
        q8_config(FallbackPolicy::PER_OP_ALLOW_NUMERIC_CHANGE),
        true,
        0,
    );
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
    stats.control.borrow_mut().fail_next_submit = true;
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
    // The Q8_0 contract never falls back to the CPU SDOT kernel.
    assert_eq!(conv.session().fallback_counts().total(), 0);
    assert_eq!(conv.session().schedule_stats().fallback_nodes, 0);
    assert_eq!(stats.control.borrow().free_calls, 0);
    assert_eq!(conv.session().accelerator_memory(), stats.total_bytes);
}

#[test]
fn timeout_poisons_retains_buffers_and_rolls_back() {
    let bytes = build_llama(0, 2);
    let (_gguf, model) = load_model(&bytes);
    let cfg = AcceleratorConfig {
        max_wait_ticks: 0,
        ..f32_config(FallbackPolicy::DISABLED, 0)
    };
    let mut session = Session::new(&model, opts()).unwrap();
    let stats = attach_backend(&mut session, cfg, false, 100);
    let sampler = Sampler::new(SamplerConfig::GREEDY, model.config.vocab_size);
    let mut conv = Conversation::new(session, &Scalar, &InlinePool, sampler, None);
    conv.begin_user_turn(&[1, 2]).unwrap();
    let err = conv.prefill_step(2).unwrap_err();
    assert!(err.is_accelerator_failure(), "unexpected error: {err:?}");
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Timeout,
        })
    );
    assert_eq!(conv.session().position(), 0);
    let sched = conv.session().schedule_stats();
    assert_eq!(sched.timeouts, 1);
    assert!(sched.poison_events >= 1);
    let ctl = stats.control.borrow().clone();
    assert!(ctl.poisoned);
    assert_eq!(ctl.free_calls, 0);
    assert_eq!(ctl.live_bytes, stats.detach.device_bytes);
    assert_eq!(conv.session().accelerator_memory(), stats.total_bytes);
    assert!(conv.session().accelerator_attached());
    assert_eq!(stats.control.borrow().free_calls, 0);
    assert_eq!(
        stats.ledger.borrow().category(MemCategory::BackendBuffers),
        stats.total_bytes
    );
    let mut out = [0u64; LEDGER_LEN];
    inference_core::memory::fill_session_memory(conv.session(), &mut out);
    assert_eq!(out[BACKEND_BUFFERS], stats.total_bytes);
}

#[test]
fn timeout_with_f32_per_op_policy_falls_back_and_quarantines() {
    let bytes = build_llama(0, 2);
    let (_gguf, model) = load_model(&bytes);
    let opts = opts();
    let prompt: Vec<u32> = (0..8).map(|i| (i % VOCAB) as u32).collect();
    let mut session = Session::new(&model, opts).unwrap();
    let stats = attach_backend(
        &mut session,
        f32_config(FallbackPolicy::PER_OP_EXACT, 7),
        false,
        0,
    );
    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(session.position(), 8);
    stats.control.borrow_mut().timeout_next_wait = true;
    session
        .decode(5, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(session.position(), 9);
    let fallback = session.fallback_counts();
    assert_eq!(
        fallback.get(
            backend_api::OpKind::MatMul,
            inference_core::FallbackReason::Timeout
        ),
        1
    );
    assert_eq!(
        fallback.get(
            backend_api::OpKind::MatMul,
            inference_core::FallbackReason::BackendPoisoned
        ),
        8
    );
    assert_eq!(fallback.total(), 9);
    let sched = session.schedule_stats();
    assert_eq!(sched.fallback_nodes, 9);
    assert!(!session.logits().iter().any(|v| v.is_nan()));
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::QuarantinedPending);
    assert_eq!(detach.retained_handles, 17);
    assert_eq!(detach.retained_bytes, stats.total_bytes);
    assert_eq!(stats.control.borrow().free_calls, 0);
    assert_eq!(stats.control.borrow().live_bytes, stats.detach.device_bytes);
}

#[test]
fn cancel_mid_decode_stops_submissions_and_does_not_count_fallback() {
    let bytes = build_llama(0, 2);
    let (_gguf, model) = load_model(&bytes);
    let opts = opts();
    let prompt: Vec<u32> = (0..8).map(|i| (i % VOCAB) as u32).collect();
    let mut session = Session::new(&model, opts).unwrap();
    let stats = attach_backend(
        &mut session,
        f32_config(FallbackPolicy::PER_OP_EXACT, 0),
        false,
        0,
    );
    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let before = stats.control.borrow().submissions;
    struct CancelLayer {
        control: Rc<RefCell<Control>>,
        at: Option<u64>,
    }
    impl StepHook for CancelLayer {
        fn between_layers(&mut self, layer: usize) -> bool {
            if layer == 1 {
                self.at = Some(self.control.borrow().submissions);
                false
            } else {
                true
            }
        }
    }
    let mut hook = CancelLayer {
        control: stats.control.clone(),
        at: None,
    };
    let err = session
        .decode(5, &Scalar, &InlinePool, &mut hook)
        .unwrap_err();
    assert_eq!(err, InferenceError::Cancelled);
    assert_eq!(session.position(), 8);
    let after = stats.control.borrow().submissions;
    assert_eq!(hook.at, Some(after));
    assert!(after > before);
    assert_eq!(session.fallback_counts().total(), 0);
    assert_eq!(session.schedule_stats().fallback_nodes, 0);
}

#[test]
fn repacked_q8_0x4_is_not_treated_as_plain_q8_0_by_accelerator() {
    let bytes = build_llama(8, 1);
    let mock = MockAccel::new(mock_config(true, 0));
    let plain_plan = {
        let (_gguf, model) = load_model(&bytes);
        Session::plan_with_accelerator(
            &model,
            &opts(),
            &mock,
            &q8_config(FallbackPolicy::PER_OP_ALLOW_NUMERIC_CHANGE),
        )
        .unwrap()
    };
    assert!(
        plain_plan.accelerator().prepared_weight_count() > 0,
        "plain Q8_0 projections must be eligible for the Q8_0 accelerator contract"
    );

    let mut packed = bytes.clone();
    let proof = repack_q8_0x4(&mut [&mut packed[..]], &Limits::default(), &mut || true).unwrap();
    assert!(proof.tensors() > 0);
    let gguf = Gguf::parse(&packed, &Limits::default()).unwrap();
    let mut model = Model::load(&gguf).unwrap();
    model.adopt_q8_0x4(&proof).unwrap();
    let packed_plan = Session::plan_with_accelerator(
        &model,
        &opts(),
        &mock,
        &q8_config(FallbackPolicy::PER_OP_ALLOW_NUMERIC_CHANGE),
    )
    .unwrap();
    assert_eq!(
        packed_plan.accelerator().prepared_weight_count(),
        0,
        "repacked Q8_0x4 weights must not be reinterpreted as plain Q8_0"
    );

    let prompt: Vec<u32> = (0..8).map(|i| (i % VOCAB) as u32).collect();
    let mut session = Session::new(&model, opts()).unwrap();
    let stats = attach_backend(
        &mut session,
        q8_config(FallbackPolicy::PER_OP_ALLOW_NUMERIC_CHANGE),
        true,
        0,
    );
    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_eq!(stats.control.borrow().prepare_calls, 0);
    assert_eq!(
        session.backend_execution_report().matmul_ops_per_backend[1],
        0
    );
    assert_eq!(session.fallback_counts().total(), 0);
}
