//! Phase 21 M4: paged weights with accelerator region-prepared execution.
//!
//! Synthetic Llama/Qwen paged models are executed on the exact-f32 mock and
//! compared bit-for-bit with the CPU paged driver. Recording wrappers verify
//! region-only uploads, admission ordering, owned source pins, failure/cancel
//! rollback, timeout quarantine, bounded retention and zero decode allocation.

use std::cell::RefCell;
use std::rc::Rc;

use backend_api::{
    AcceleratorBackend, BackendError, BufferRequest, Capabilities, DeviceClass, FallbackPolicy,
    FallbackReason, FenceId, FenceState, GraphIo, OpGraph, OpKind, PreparedRegionRequest,
    Submission, TensorHandle, Timeout, WeightRequest,
};
use backend_scalar::Scalar;
use inference_core::memory::{BackendBufferClass, BackendMemory};
use inference_core::{
    AcceleratorConfig, AcceleratorDetachOutcome, AcceleratorFailure, AcceleratorFailureReason,
    BackendCosts, InferenceError, KvType, MemoryPressure, Model, NoHook, OpTimingSample,
    PlacementCosts, PlacementMode, PlacementPhaseCosts, PlacementPolicy, Session, SessionOptions,
    StepHook,
};
use mock_accel::{MockAccel, MockConfig, MockFailure, MockI8Capabilities};

use paged_weights::{CacheConfig, HeaderLimits, PagedWeights, ShardStore};
use platform_api::InlinePool;
use storage_api::StorageError;

#[derive(Clone)]
struct MemStore {
    bytes: Rc<Vec<u8>>,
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
        bytes: Rc::new(bytes.to_vec()),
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

#[derive(Clone, Debug, PartialEq, Eq)]
enum LogEvent {
    Admit(u64),
    Release(u64),
    PrepareRegion(u64),
    Allocate(u64),
    Free(u64),
}

#[derive(Clone, Debug, Default)]
struct Control {
    /// Makes the wrapper report that it cannot reset its device.
    reset_unsupported: bool,
    prepare_region_calls: u64,
    prepare_region_bytes: u64,
    allocate_calls: u64,
    free_calls: u64,
    submit_calls: u64,
    fail_next_submit: bool,
    timeout_next_wait: bool,
    poll_invalid_fence: bool,
    fail_frees_remaining: u64,
    last_region: Option<PreparedRegionRequest>,
}

struct RecordingBackend {
    inner: Rc<RefCell<MockAccel>>,
    control: Rc<RefCell<Control>>,
    log: Rc<RefCell<Vec<LogEvent>>>,
}

impl RecordingBackend {
    fn new(
        config: MockConfig,
        control: Rc<RefCell<Control>>,
        log: Rc<RefCell<Vec<LogEvent>>>,
    ) -> Self {
        Self {
            inner: Rc::new(RefCell::new(MockAccel::new(config))),
            control,
            log,
        }
    }

    fn with_inner(
        inner: Rc<RefCell<MockAccel>>,
        control: Rc<RefCell<Control>>,
        log: Rc<RefCell<Vec<LogEvent>>>,
    ) -> Self {
        Self {
            inner,
            control,
            log,
        }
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
        if let Ok(handle) = result {
            self.control.borrow_mut().allocate_calls += 1;
            self.log
                .borrow_mut()
                .push(LogEvent::Allocate(handle.len_bytes));
        }
        result
    }
    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        if self.control.borrow().fail_frees_remaining > 0 {
            self.control.borrow_mut().fail_frees_remaining -= 1;
            return Err(BackendError::Device("injected paged free failure"));
        }
        let result = AcceleratorBackend::free(&mut *self.inner.borrow_mut(), handle);
        if result.is_ok() {
            self.control.borrow_mut().free_calls += 1;
            self.log.borrow_mut().push(LogEvent::Free(handle.len_bytes));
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
                return Err(BackendError::Device("injected paged submit failure"));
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
        if self.control.borrow_mut().timeout_next_wait {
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
        AcceleratorBackend::prepare_weight(&mut *self.inner.borrow_mut(), request, data)
    }
    fn quarantine(&mut self) -> Result<(), BackendError> {
        if self.control.borrow().reset_unsupported {
            return Err(BackendError::UnsupportedCapability("no reset"));
        }
        AcceleratorBackend::quarantine(&mut *self.inner.borrow_mut())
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
        if let Ok(handle) = result {
            let mut ctl = self.control.borrow_mut();
            ctl.prepare_region_calls += 1;
            ctl.prepare_region_bytes += handle.len_bytes;
            ctl.last_region = Some(*request);
            self.log
                .borrow_mut()
                .push(LogEvent::PrepareRegion(handle.len_bytes));
        }
        result
    }
}

struct LedgerBridge {
    charged: u64,
    log: Rc<RefCell<Vec<LogEvent>>>,
    admit_calls: u64,
    refuse_at: Option<u64>,
    release_calls: u64,
}

impl LedgerBridge {
    fn new(log: Rc<RefCell<Vec<LogEvent>>>) -> Self {
        Self {
            charged: 0,
            log,
            admit_calls: 0,
            refuse_at: None,
            release_calls: 0,
        }
    }
}

impl BackendMemory for LedgerBridge {
    fn admit_and_charge(&mut self, bytes: u64) -> bool {
        self.admit_calls += 1;
        if self.refuse_at == Some(self.admit_calls) {
            return false;
        }
        self.charged += bytes;
        self.log.borrow_mut().push(LogEvent::Admit(bytes));
        true
    }
    fn release(&mut self, bytes: u64) {
        self.charged -= bytes;
        self.release_calls += 1;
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

const VOCAB: usize = 16;
const DIM: usize = 64;
const HIDDEN: usize = 96;
const N_HEADS: usize = 2;
const N_KV_HEADS: usize = 1;
const HEAD_DIM: usize = DIM / N_HEADS;
const MAX_SEQ: usize = 64;
const KV_DIM: usize = N_KV_HEADS * HEAD_DIM;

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

fn opts() -> SessionOptions {
    SessionOptions {
        context_len: 16,
        max_bytes: u64::MAX,
        kv_type: KvType::F32,
    }
}

fn f32_config() -> AcceleratorConfig {
    AcceleratorConfig {
        allow_f32_matmul: true,
        allow_numeric_change: true,
        ..AcceleratorConfig::default()
    }
}

fn mock_config() -> MockConfig {
    MockConfig {
        capabilities: MockI8Capabilities::default(),
        ..MockConfig::default()
    }
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

#[test]
fn llama_paged_exact_f32_region_execution_matches_cpu_and_charges_before_prepare() {
    let bytes = build_llama();
    let prompt = [1u32, 2, 3, 4];
    let next = 5u32;

    let mut cpu_provider = open_provider(&bytes, 640, 512);
    let cpu_model = Model::load_paged(&mut cpu_provider).unwrap();
    assert!(cpu_model.is_paged());
    let mut cpu = Session::new(&cpu_model, opts()).unwrap();
    cpu.prefill_paged(
        &prompt,
        &Scalar,
        &InlinePool,
        &mut NoHook,
        &mut cpu_provider,
    )
    .unwrap();
    let prefill = bits(cpu.logits());
    cpu.decode_paged(next, &Scalar, &InlinePool, &mut NoHook, &mut cpu_provider)
        .unwrap();
    let decode = bits(cpu.logits());
    assert_eq!(cpu_provider.stats().pinned_bytes, 0);

    let mut provider = open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(mock_config(), control.clone(), log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    let report = session
        .attach_accelerator(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log.clone())),
        )
        .unwrap();
    assert_eq!(report.prepared_weights, 0);
    assert!(report.activation_device_bytes > 0);
    assert!(report.host_staging_bytes > 0);
    assert_eq!(control.borrow().prepare_region_calls, 0);

    session
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(bits(session.logits()), prefill);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert!(provider.stats().pinned_peak_bytes > 0);
    let ctl = control.borrow().clone();
    assert!(ctl.prepare_region_calls > 0);
    assert!(ctl.submit_calls > 0);
    assert!(ctl.last_region.unwrap().row_end > ctl.last_region.unwrap().row_start);
    let last = ctl.last_region.unwrap();
    assert!(
        last.row_end - last.row_start < last.rows
            || last.source_len_bytes < last.rows as u64 * (last.cols as u64 * 4)
    );
    // Every region prepare was immediately preceded by a matching admission.
    let events = log.borrow().clone();
    for (i, event) in events.iter().enumerate() {
        if let LogEvent::PrepareRegion(bytes) = event {
            assert_eq!(events[i - 1], LogEvent::Admit(*bytes));
        }
    }
    let matmul_ops = session.backend_execution_report().matmul_ops_per_backend;
    assert!(matmul_ops[1] > 0);
    assert_eq!(session.fallback_counts().total(), 0);

    session
        .decode_paged(next, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(bits(session.logits()), decode);
    assert_eq!(provider.stats().pinned_bytes, 0);
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(detach.retained_handles, 0);
    assert_eq!(session.accelerator_memory(), 0);
    assert!(session.accelerator_breakdown().is_empty());
}

#[test]
fn llama_paged_failure_and_cancel_unpin_and_release() {
    let bytes = build_llama();
    let prompt = [1u32, 2, 3, 4];
    let mut provider = open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(mock_config(), control.clone(), log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log)),
        )
        .unwrap();
    control.borrow_mut().fail_next_submit = true;
    let err = session
        .decode_paged(1, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap_err();
    assert!(err.is_accelerator_failure(), "unexpected: {err:?}");
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert_eq!(session.paged_accel_retained_regions(), 0);
    // Healthy after a rejected submit: only activation/staging remain charged.
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(session.accelerator_memory(), 0);

    // Cancellation inside the paged driver releases pins and destinations.
    let mut provider = open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(mock_config(), control, log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log)),
        )
        .unwrap();
    struct Cancel;
    impl StepHook for Cancel {
        fn between_layers(&mut self, layer: usize) -> bool {
            layer == 0
        }
    }
    // First layer hook passes, tile hooks pass; cancellation via flag after
    // first decode can be tested with hook that never passes the first layer.
    struct Never;
    impl StepHook for Never {
        fn between_layers(&mut self, _layer: usize) -> bool {
            false
        }
    }
    let err = session
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut Never, &mut provider)
        .unwrap_err();
    assert_eq!(err, InferenceError::Cancelled);
    assert_eq!(provider.stats().pinned_bytes, 0);
    let _ = Cancel;
}

#[test]
fn llama_paged_timeout_retains_hold_and_quarantines_until_confirmed() {
    let bytes = build_llama();
    for quarantine in [false, true] {
        let mut provider = open_provider(&bytes, 640, 512);
        let model = Model::load_paged(&mut provider).unwrap();
        let control = Rc::new(RefCell::new(Control::default()));
        let log = Rc::new(RefCell::new(Vec::new()));
        let inner = Rc::new(RefCell::new(MockAccel::new(MockConfig {
            latency_ticks: 100,
            ..mock_config()
        })));
        let backend = RecordingBackend::with_inner(inner.clone(), control.clone(), log.clone());
        let cfg = AcceleratorConfig {
            max_wait_ticks: 0,
            ..f32_config()
        };
        let mut session = Session::new(&model, opts()).unwrap();
        let report = session
            .attach_accelerator(
                Box::new(backend),
                cfg,
                Box::new(LedgerBridge::new(log.clone())),
            )
            .unwrap();
        let err = session
            .decode_paged(1, &Scalar, &InlinePool, &mut NoHook, &mut provider)
            .unwrap_err();
        assert!(err.is_accelerator_failure(), "unexpected: {err:?}");
        assert_eq!(
            err,
            InferenceError::Accelerator(AcceleratorFailure {
                backend_id: 1,
                reason: AcceleratorFailureReason::Timeout,
            })
        );
        assert!(provider.stats().pinned_bytes > 0);
        // Pinned frame cannot be evicted while quarantined.
        assert!(matches!(
            provider.prefetch(
                paged_weights::RowSpan {
                    tensor: provider
                        .header()
                        .tensor_id("blk.0.ffn_down.weight")
                        .unwrap(),
                    start_row: 0,
                    end_row: 1,
                },
                &(),
            ),
            Err(paged_weights::PagedError::Pinned { .. })
                | Err(paged_weights::PagedError::BudgetTooSmall { .. })
        ));
        let hold = session.accelerator_inflight();
        assert!(hold.active);
        assert!(hold.fence.is_some());
        assert!(hold.held.get(BackendBufferClass::CpuPrepared) > 0);
        assert!(hold.held.get(BackendBufferClass::DeviceBuffer) > 0);
        assert!(session.accelerator_memory() > report.activation_device_bytes);
        let detach = session.detach_accelerator().unwrap();
        assert_eq!(detach.outcome, AcceleratorDetachOutcome::QuarantinedPending);
        assert_eq!(detach.freed_handles, 0);
        assert!(detach.retained_handles >= 3);
        assert!(detach.retained_bytes > 0);
        assert!(provider.stats().pinned_bytes > 0);
        assert!(session.accelerator_attached());

        if quarantine {
            // C22-4: without a verified reset the caller's word frees nothing.
            control.borrow_mut().reset_unsupported = true;
            assert!(!session.abandon_paged_hold_after_adapter_quarantine(&mut provider));
            assert!(provider.stats().pinned_bytes > 0);
            assert!(session.accelerator_inflight().active);
            control.borrow_mut().reset_unsupported = false;
            inner.borrow_mut().quarantine();
            // The caller reset/quarantined the adapter, so it explicitly
            // abandons the live fence through the dedicated method.
            assert!(session.abandon_paged_hold_after_adapter_quarantine(&mut provider));
        } else {
            inner.borrow_mut().complete_in_flight().unwrap();
            // Confirmed completion can also be resolved explicitly before
            // detaching; this releases the source pin and paged destinations.
            assert!(session.release_confirmed_paged_hold(&mut provider));
        }
        assert_eq!(provider.stats().pinned_bytes, 0);
        assert!(!session.accelerator_inflight().active);
        assert_eq!(session.paged_accel_retained_regions(), 0);
        let detach = session.detach_accelerator().unwrap();
        assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
        assert!(detach.freed_handles > 0);
        assert!(detach.released_bytes > 0);
        assert_eq!(detach.retained_handles, 0);
        assert_eq!(detach.retained_bytes, 0);
        assert_eq!(provider.stats().pinned_bytes, 0);
        assert_eq!(session.accelerator_memory(), 0);
        assert!(session.accelerator_breakdown().is_empty());
        assert!(!session.accelerator_attached());
        let mock = inner.borrow();
        assert_eq!(mock.live_bytes(), 0);
        assert_eq!(mock.free_count(), mock.alloc_count());
    }
}

#[test]
fn llama_paged_retention_is_bounded_when_measured_win_enables_reuse() {
    let bytes = build_llama();
    let prompt = [1u32, 2];
    let mut provider = open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(
        MockConfig {
            capabilities: MockI8Capabilities {
                q8_0_f32_activation: false,
                ..MockI8Capabilities::default()
            },
            ..mock_config()
        },
        control.clone(),
        log.clone(),
    );
    let mut costs = PlacementCosts::default();
    let phase = PlacementPhaseCosts {
        cpu: {
            let mut b = BackendCosts::default();
            b.timing[backend_api::OpKind::MatMul.index()] = Some(OpTimingSample::new(4_000, 1));
            b
        },
        accelerator: {
            let mut b = BackendCosts::default();
            b.timing[backend_api::OpKind::MatMul.index()] = Some(OpTimingSample::new(1_000, 1));
            b
        },
    };
    costs.prefill = phase;
    costs.decode = phase;
    let policy = PlacementPolicy {
        prefill: PlacementMode::HybridAutomatic,
        decode: PlacementMode::HybridAutomatic,
        costs,
        ..PlacementPolicy::default()
    };
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator_with_policy(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log)),
            policy,
        )
        .unwrap();
    session
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    let first = control.borrow().prepare_region_calls;
    assert!(first > 0);
    assert!(session.paged_accel_retained_regions() > 0);
    assert!(session.paged_accel_retained_regions() <= 64);
    assert!(session.paged_accel_retained_bytes() <= 1024 * 1024);
    for tok in 3..9u32 {
        session
            .decode_paged(tok % 16, &Scalar, &InlinePool, &mut NoHook, &mut provider)
            .unwrap();
        assert!(session.paged_accel_retained_regions() <= 64);
        assert!(session.paged_accel_retained_bytes() <= 1024 * 1024);
    }
    assert_eq!(provider.stats().pinned_bytes, 0);
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(session.accelerator_memory(), 0);
    assert_eq!(session.paged_accel_retained_regions(), 0);
}

#[test]
fn llama_paged_admission_refusal_before_upload_allocates_nothing() {
    let bytes = build_llama();
    let mut provider = open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(mock_config(), control.clone(), log.clone());
    // Attach allocates two activation buffers after 3 admits (in,out,input
    // staging,output staging => 4 admits). Refuse the first per-region admit.
    let bridge = LedgerBridge {
        refuse_at: Some(5),
        ..LedgerBridge::new(log)
    };
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(Box::new(backend), f32_config(), Box::new(bridge))
        .unwrap();
    let err = session
        .decode_paged(1, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap_err();
    assert!(err.is_accelerator_failure(), "unexpected: {err:?}");
    assert_eq!(control.borrow().prepare_region_calls, 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    let _ = MockFailure::Device;
}

mod qwen_paged {
    use super::*;
    use model_format::{Qwen35Config, Qwen35Ssm};

    const Q_VOCAB: usize = 16;
    const Q_DIM: usize = 32;
    const Q_HIDDEN: usize = 32;
    const Q_LAYERS: usize = 2;
    const Q_MAX_SEQ: usize = 32;
    const Q_HEADS: usize = 2;
    const Q_KV_HEADS: usize = 1;
    const Q_HEAD_DIM: usize = 16;
    const Q_ROPE_DIMS: usize = 8;
    const Q_CONV: usize = 4;
    const Q_STATE: usize = 4;
    const Q_GROUPS: usize = 2;
    const Q_VHEADS: usize = 8;
    const Q_INNER: usize = Q_VHEADS * Q_STATE;

    fn config() -> Qwen35Config {
        let mut recurrent = [false; model_format::QWEN35_MAX_LAYERS];
        recurrent[0] = true;
        recurrent[1] = false;
        Qwen35Config {
            vocab_size: Q_VOCAB,
            dim: Q_DIM,
            hidden_dim: Q_HIDDEN,
            n_layers: Q_LAYERS,
            n_layers_all: Q_LAYERS,
            n_heads: Q_HEADS,
            n_kv_heads: Q_KV_HEADS,
            head_dim: Q_HEAD_DIM,
            rope_dims: Q_ROPE_DIMS,
            rope_sections: [1, 1, 0, 0],
            rope_theta: 10_000.0,
            rms_eps: 1e-5,
            max_seq_len: Q_MAX_SEQ,
            ssm: Qwen35Ssm {
                conv_kernel: Q_CONV,
                state_size: Q_STATE,
                groups: Q_GROUPS,
                v_heads: Q_VHEADS,
                inner: Q_INNER,
            },
            recurrent,
            tied_embeddings: true,
        }
    }

    fn qgen(seed: u64, n: usize, scale: f32, bias: f32) -> Vec<f32> {
        let mut x = seed;
        let mut out = Vec::with_capacity(n);
        for _ in 1..=n {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let u = ((x >> 33) as u32) as f32 / (u32::MAX as f32 * 0.5) - 1.0;
            out.push(bias + u * scale);
        }
        out
    }

    fn qkv_array(out: &mut Vec<u8>, key: &str, vals: &[String]) {
        push_str(out, key);
        out.extend_from_slice(&9u32.to_le_bytes());
        out.extend_from_slice(&8u32.to_le_bytes());
        out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
        for v in vals {
            push_str(out, v);
        }
    }

    fn build(cfg: &Qwen35Config) -> Vec<u8> {
        struct Entry {
            name: String,
            dims: Vec<u64>,
            data: Vec<u8>,
        }
        let mut entries = Vec::new();
        let mut add = |name: String, dims: Vec<u64>, vals: Vec<f32>| {
            entries.push(Entry {
                name,
                dims,
                data: vals.iter().flat_map(|v| v.to_le_bytes()).collect(),
            });
        };
        let mat =
            |name: &str, rows: usize, cols: usize, seed: u64| -> (String, Vec<u64>, Vec<f32>) {
                (
                    name.to_string(),
                    vec![cols as u64, rows as u64],
                    qgen(seed, rows * cols, 0.08, 0.0),
                )
            };
        add(
            "token_embd.weight".into(),
            vec![cfg.dim as u64, cfg.vocab_size as u64],
            qgen(1, cfg.vocab_size * cfg.dim, 0.2, 0.0),
        );
        add(
            "output_norm.weight".into(),
            vec![cfg.dim as u64],
            qgen(2, cfg.dim, 0.05, 1.0),
        );
        let key_dim = cfg.ssm.groups * cfg.ssm.state_size;
        let conv_channels = 2 * key_dim + cfg.ssm.inner;
        let qkvz_rows = conv_channels + cfg.ssm.inner;
        let attn_heads_dim = cfg.n_heads * cfg.head_dim;
        let kv_dim = cfg.n_kv_heads * cfg.head_dim;
        let mut seed = 100u64;
        for i in 0..cfg.n_layers {
            add(
                format!("blk.{i}.attn_norm.weight"),
                vec![cfg.dim as u64],
                qgen(10 + i as u64 * 30 + 1, cfg.dim, 0.05, 1.0),
            );
            add(
                format!("blk.{i}.post_attention_norm.weight"),
                vec![cfg.dim as u64],
                qgen(10 + i as u64 * 30 + 2, cfg.dim, 0.05, 1.0),
            );
            for suffix in ["ffn_gate.weight", "ffn_up.weight"] {
                let (name, dims, vals) =
                    mat(&format!("blk.{i}.{suffix}"), cfg.hidden_dim, cfg.dim, seed);
                seed += 1;
                add(name, dims, vals);
            }
            let (name, dims, vals) = mat(
                &format!("blk.{i}.ffn_down.weight"),
                cfg.dim,
                cfg.hidden_dim,
                seed,
            );
            seed += 1;
            add(name, dims, vals);
            if cfg.recurrent[i] {
                let (name, dims, vals) = mat(
                    &format!("blk.{i}.attn_qkv_gate.weight"),
                    qkvz_rows,
                    cfg.dim,
                    seed,
                );
                seed += 1;
                add(name, dims, vals);
                add(
                    format!("blk.{i}.ssm_conv1d.weight"),
                    vec![cfg.ssm.conv_kernel as u64, conv_channels as u64],
                    qgen(
                        100 + i as u64,
                        cfg.ssm.conv_kernel * conv_channels,
                        0.1,
                        0.0,
                    ),
                );
                add(
                    format!("blk.{i}.ssm_a"),
                    vec![cfg.ssm.v_heads as u64],
                    qgen(200 + i as u64, cfg.ssm.v_heads, 0.05, -0.5),
                );
                add(
                    format!("blk.{i}.ssm_dt.bias"),
                    vec![cfg.ssm.v_heads as u64],
                    qgen(300 + i as u64, cfg.ssm.v_heads, 0.1, 0.0),
                );
                let (name, dims, vals) = mat(
                    &format!("blk.{i}.ssm_beta_alpha.weight"),
                    cfg.ssm.v_heads * 2,
                    cfg.dim,
                    seed,
                );
                seed += 1;
                add(name, dims, vals);
                add(
                    format!("blk.{i}.ssm_norm.weight"),
                    vec![cfg.ssm.state_size as u64],
                    qgen(400 + i as u64, cfg.ssm.state_size, 0.05, 1.0),
                );
                let (name, dims, vals) = mat(
                    &format!("blk.{i}.ssm_out.weight"),
                    cfg.dim,
                    cfg.ssm.inner,
                    seed,
                );
                seed += 1;
                add(name, dims, vals);
            } else {
                let (name, dims, vals) = mat(
                    &format!("blk.{i}.attn_q.weight"),
                    attn_heads_dim * 2,
                    cfg.dim,
                    seed,
                );
                seed += 1;
                add(name, dims, vals);
                for suffix in ["attn_k.weight", "attn_v.weight"] {
                    let (name, dims, vals) =
                        mat(&format!("blk.{i}.{suffix}"), kv_dim, cfg.dim, seed);
                    seed += 1;
                    add(name, dims, vals);
                }
                add(
                    format!("blk.{i}.attn_q_norm.weight"),
                    vec![cfg.head_dim as u64],
                    qgen(500 + i as u64, cfg.head_dim, 0.05, 1.0),
                );
                add(
                    format!("blk.{i}.attn_k_norm.weight"),
                    vec![cfg.head_dim as u64],
                    qgen(600 + i as u64, cfg.head_dim, 0.05, 1.0),
                );
                let (name, dims, vals) = mat(
                    &format!("blk.{i}.attn_output.weight"),
                    cfg.dim,
                    attn_heads_dim,
                    seed,
                );
                seed += 1;
                add(name, dims, vals);
            }
        }
        let mut kv = Vec::new();
        kv_str(&mut kv, "general.architecture", "qwen35");
        kv_u32(&mut kv, "qwen35.block_count", cfg.n_layers_all as u32);
        kv_u32(&mut kv, "qwen35.context_length", cfg.max_seq_len as u32);
        kv_u32(&mut kv, "qwen35.embedding_length", cfg.dim as u32);
        kv_u32(&mut kv, "qwen35.feed_forward_length", cfg.hidden_dim as u32);
        kv_u32(&mut kv, "qwen35.attention.head_count", cfg.n_heads as u32);
        kv_u32(
            &mut kv,
            "qwen35.attention.head_count_kv",
            cfg.n_kv_heads as u32,
        );
        kv_u32(&mut kv, "qwen35.attention.key_length", cfg.head_dim as u32);
        kv_u32(
            &mut kv,
            "qwen35.attention.value_length",
            cfg.head_dim as u32,
        );
        kv_u32(
            &mut kv,
            "qwen35.nextn_predict_layers",
            (cfg.n_layers_all - cfg.n_layers) as u32,
        );
        kv_u32(&mut kv, "qwen35.rope.dimension_count", cfg.rope_dims as u32);
        kv_u32(
            &mut kv,
            "qwen35.ssm.conv_kernel",
            cfg.ssm.conv_kernel as u32,
        );
        kv_u32(&mut kv, "qwen35.ssm.state_size", cfg.ssm.state_size as u32);
        kv_u32(&mut kv, "qwen35.ssm.group_count", cfg.ssm.groups as u32);
        kv_u32(&mut kv, "qwen35.ssm.time_step_rank", cfg.ssm.v_heads as u32);
        kv_u32(&mut kv, "qwen35.ssm.inner_size", cfg.ssm.inner as u32);
        kv_f32(
            &mut kv,
            "qwen35.attention.layer_norm_rms_epsilon",
            cfg.rms_eps,
        );
        kv_f32(&mut kv, "qwen35.rope.freq_base", 10_000.0);
        push_str(&mut kv, "qwen35.rope.dimension_sections");
        kv.extend_from_slice(&9u32.to_le_bytes());
        kv.extend_from_slice(&5u32.to_le_bytes());
        kv.extend_from_slice(&4u64.to_le_bytes());
        for &s in &[1i32, 1, 0, 0] {
            kv.extend_from_slice(&s.to_le_bytes());
        }
        push_str(&mut kv, "qwen35.attention.recurrent_layers");
        kv.extend_from_slice(&9u32.to_le_bytes());
        kv.extend_from_slice(&7u32.to_le_bytes());
        kv.extend_from_slice(&(cfg.n_layers_all as u64).to_le_bytes());
        for i in 0..cfg.n_layers_all {
            kv.push(u8::from(cfg.recurrent[i]));
        }
        let tokens: Vec<String> = (0..cfg.vocab_size).map(|i| format!("t{i}")).collect();
        qkv_array(&mut kv, "tokenizer.ggml.tokens", &tokens);
        let mut offsets = Vec::new();
        let mut off = 0u64;
        for e in &entries {
            offsets.push(off);
            off = (off + e.data.len() as u64).div_ceil(32) * 32;
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"GGUF");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
        out.extend_from_slice(&21u64.to_le_bytes());
        out.extend_from_slice(&kv);
        for (e, offset) in entries.iter().zip(offsets.iter()) {
            push_str(&mut out, &e.name);
            out.extend_from_slice(&(e.dims.len() as u32).to_le_bytes());
            for &d in &e.dims {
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

    fn qopts() -> SessionOptions {
        SessionOptions {
            context_len: Q_MAX_SEQ,
            max_bytes: u64::MAX,
            kv_type: KvType::F32,
        }
    }

    fn rec_len(cfg: &Qwen35Config) -> (usize, usize) {
        let rec_layers = cfg.recurrent[..cfg.n_layers].iter().filter(|r| **r).count();
        let conv_channels = 2 * cfg.ssm.groups * cfg.ssm.state_size + cfg.ssm.inner;
        (
            rec_layers * cfg.ssm.v_heads * cfg.ssm.state_size * cfg.ssm.state_size,
            rec_layers * conv_channels * (cfg.ssm.conv_kernel - 1),
        )
    }

    #[test]
    fn qwen_paged_exact_f32_matches_cpu_logits_and_recurrent_state() {
        let cfg = config();
        let bytes = build(&cfg);
        let prompt = [1u32, 2, 3, 5, 7];

        let mut cpu_provider = open_provider(&bytes, 2048, 512);
        let cpu_model = Model::load_paged(&mut cpu_provider).unwrap();
        assert!(cpu_model.is_qwen35());
        let mut cpu = Session::new(&cpu_model, qopts()).unwrap();
        cpu.prefill_paged(
            &prompt,
            &Scalar,
            &InlinePool,
            &mut NoHook,
            &mut cpu_provider,
        )
        .unwrap();
        let prefill = bits(cpu.logits());
        cpu.decode_paged(9, &Scalar, &InlinePool, &mut NoHook, &mut cpu_provider)
            .unwrap();
        let decode = bits(cpu.logits());
        let (rlen, clen) = rec_len(&cfg);
        let mut cpu_rec = vec![0f32; rlen];
        let mut cpu_conv = vec![0f32; clen];
        assert!(cpu.copy_qwen35_recurrent_state(&mut cpu_rec, &mut cpu_conv));
        assert_eq!(cpu_provider.stats().pinned_bytes, 0);

        let mut provider = open_provider(&bytes, 2048, 512);
        let model = Model::load_paged(&mut provider).unwrap();
        let control = Rc::new(RefCell::new(Control::default()));
        let log = Rc::new(RefCell::new(Vec::new()));
        let backend = RecordingBackend::new(mock_config(), control.clone(), log.clone());
        let mut session = Session::new(&model, qopts()).unwrap();
        let report = session
            .attach_accelerator(
                Box::new(backend),
                f32_config(),
                Box::new(LedgerBridge::new(log.clone())),
            )
            .unwrap();
        assert_eq!(report.prepared_weights, 0);
        assert_eq!(control.borrow().prepare_region_calls, 0);
        session
            .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
            .unwrap();
        assert_eq!(bits(session.logits()), prefill);
        assert_eq!(provider.stats().pinned_bytes, 0);
        assert!(provider.stats().pinned_peak_bytes > 0);
        assert!(control.borrow().prepare_region_calls > 0);
        session
            .decode_paged(9, &Scalar, &InlinePool, &mut NoHook, &mut provider)
            .unwrap();
        assert_eq!(bits(session.logits()), decode);
        let mut acc_rec = vec![0f32; rlen];
        let mut acc_conv = vec![0f32; clen];
        assert!(session.copy_qwen35_recurrent_state(&mut acc_rec, &mut acc_conv));
        assert_eq!(bits(&acc_rec), bits(&cpu_rec));
        assert_eq!(bits(&acc_conv), bits(&cpu_conv));
        let ops = session.backend_execution_report().matmul_ops_per_backend;
        assert!(ops[1] > 0);
        assert_eq!(session.fallback_counts().total(), 0);
        assert_eq!(provider.stats().pinned_bytes, 0);
        let detach = session.detach_accelerator().unwrap();
        assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
        assert_eq!(session.accelerator_memory(), 0);
    }
}

#[test]
fn llama_paged_policy_demotes_hybrid_without_win_and_pressure_refuses_preferred() {
    let bytes = build_llama();
    let prompt = [1u32, 2, 3];
    let next = 4u32;

    let mut cpu_provider = open_provider(&bytes, 640, 512);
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
    let cpu_prefill = bits(cpu.logits());
    cpu.decode_paged(next, &Scalar, &InlinePool, &mut NoHook, &mut cpu_provider)
        .unwrap();
    let cpu_decode = bits(cpu.logits());

    // Hybrid with no supplied timing table demotes before allocating anything.
    let mut provider = open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(mock_config(), control.clone(), log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    let report = session
        .attach_accelerator_with_policy(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log.clone())),
            PlacementPolicy::with_modes(
                PlacementMode::HybridAutomatic,
                PlacementMode::HybridAutomatic,
            ),
        )
        .unwrap();
    assert_eq!(report, inference_core::AcceleratorAttachReport::default());
    assert_eq!(control.borrow().allocate_calls, 0);
    assert_eq!(control.borrow().prepare_region_calls, 0);
    session
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(bits(session.logits()), cpu_prefill);
    session
        .decode_paged(next, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(bits(session.logits()), cpu_decode);
    assert_eq!(control.borrow().submit_calls, 0);
    assert_eq!(
        session.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );

    // Preferred matching class refuses under pressure before any allocation.
    let planned = Session::plan_with_accelerator(
        &model,
        &opts(),
        &MockAccel::new(MockConfig {
            device_class: DeviceClass::Gpu,
            ..mock_config()
        }),
        &f32_config(),
    )
    .unwrap();
    let total = planned.backend_buffers_bytes();
    assert!(total > 0);
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(
        MockConfig {
            device_class: DeviceClass::Gpu,
            ..mock_config()
        },
        control.clone(),
        log.clone(),
    );
    let mut session = Session::new(&model, opts()).unwrap();
    let err = session
        .attach_accelerator_with_policy(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log.clone())),
            PlacementPolicy {
                prefill: PlacementMode::GpuPreferred,
                decode: PlacementMode::GpuPreferred,
                memory_pressure: MemoryPressure {
                    budget_headroom: Some(total - 1),
                    largest_free_block: None,
                },
                ..PlacementPolicy::default()
            },
        )
        .unwrap_err();
    assert_eq!(err, InferenceError::OutOfMemoryBudget { requested: total });
    assert!(!session.accelerator_attached());
    assert_eq!(control.borrow().allocate_calls, 0);
    assert_eq!(control.borrow().prepare_region_calls, 0);
    assert!(log.borrow().is_empty());
}

#[test]
fn llama_paged_invalid_fence_poll_is_not_stopped_and_keeps_quarantine() {
    let bytes = build_llama();
    let mut provider = open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let inner = Rc::new(RefCell::new(MockAccel::new(MockConfig {
        latency_ticks: 100,
        ..mock_config()
    })));
    let backend = RecordingBackend::with_inner(inner.clone(), control.clone(), log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            AcceleratorConfig {
                max_wait_ticks: 0,
                ..f32_config()
            },
            Box::new(LedgerBridge::new(log)),
        )
        .unwrap();
    control.borrow_mut().poll_invalid_fence = true;
    let err = session
        .decode_paged(1, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap_err();
    assert!(err.is_accelerator_failure(), "unexpected: {err:?}");
    assert!(provider.stats().pinned_bytes > 0);
    let before_live = inner.borrow().live_bytes();
    let before_memory = session.accelerator_memory();
    let before_handles = session.accelerator_inflight();
    assert!(before_handles.active);
    assert!(before_live > 0);
    assert!(before_memory > 0);
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::QuarantinedPending);
    assert_eq!(detach.freed_handles, 0);
    assert_eq!(detach.released_bytes, 0);
    assert!(detach.retained_handles > 0);
    assert_eq!(detach.retained_bytes, before_memory);
    assert_eq!(inner.borrow().live_bytes(), before_live);
    assert!(provider.stats().pinned_bytes > 0);
    assert!(session.accelerator_attached());
    assert_eq!(session.accelerator_memory(), before_memory);
    assert_eq!(session.accelerator_inflight(), before_handles);
    assert_eq!(control.borrow().free_calls, 0);
}

#[test]
fn llama_paged_late_completion_keeps_poison_sticky_for_next_decode() {
    let bytes = build_llama();
    let mut provider = open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let inner = Rc::new(RefCell::new(MockAccel::new(MockConfig {
        latency_ticks: 100,
        ..mock_config()
    })));
    let backend = RecordingBackend::with_inner(inner.clone(), control.clone(), log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            AcceleratorConfig {
                max_wait_ticks: 0,
                ..f32_config()
            },
            Box::new(LedgerBridge::new(log)),
        )
        .unwrap();
    let timeout = session
        .decode_paged(1, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap_err();
    assert_eq!(
        timeout,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Timeout,
        })
    );
    assert!(provider.stats().pinned_bytes > 0);
    inner.borrow_mut().complete_in_flight().unwrap();
    let submits_before = control.borrow().submit_calls;
    let prepares_before = control.borrow().prepare_region_calls;
    let next = session
        .decode_paged(2, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap_err();
    assert_eq!(
        next,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Poisoned,
        })
    );
    assert_eq!(control.borrow().submit_calls, submits_before);
    assert_eq!(control.borrow().prepare_region_calls, prepares_before);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert!(!session.accelerator_inflight().active);
    assert!(session.accelerator_attached());
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(session.accelerator_memory(), 0);
    assert_eq!(inner.borrow().live_bytes(), 0);
}

#[test]
fn llama_paged_two_failed_frees_keep_every_live_handle_tracked() {
    let bytes = build_llama();
    let mut provider = open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let inner = Rc::new(RefCell::new(MockAccel::new(mock_config())));
    let backend = RecordingBackend::with_inner(inner.clone(), control.clone(), log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log.clone())),
        )
        .unwrap();
    control.borrow_mut().fail_frees_remaining = 2;
    let err = session
        .decode_paged(1, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Poisoned,
        })
    );
    assert_eq!(control.borrow().prepare_region_calls, 1);
    assert_eq!(control.borrow().submit_calls, 1);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert!(!session.accelerator_inflight().active);
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::QuarantinedPending);
    assert_eq!(detach.retained_handles, 1);
    let mock = inner.borrow();
    assert_eq!(
        mock.alloc_count() - mock.free_count(),
        u64::from(detach.retained_handles)
    );
    assert_eq!(mock.live_bytes(), 6144);
    drop(mock);
    let net: i64 = log
        .borrow()
        .iter()
        .map(|event| match event {
            LogEvent::Admit(bytes) => *bytes as i64,
            LogEvent::Release(bytes) => -(*bytes as i64),
            _ => 0,
        })
        .sum();
    assert_eq!(net as u64, session.accelerator_memory());
    assert_eq!(detach.retained_bytes, session.accelerator_memory());
    assert_eq!(
        session.accelerator_breakdown().total(),
        session.accelerator_memory()
    );

    assert_eq!(control.borrow().fail_frees_remaining, 0);
}

#[test]
fn llama_paged_retained_hit_skips_source_pin_and_provider_storage_stats() {
    let bytes = build_llama();
    let mut provider = open_provider(&bytes, 1024 * 1024, 64 * 1024);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(mock_config(), control, log.clone());
    let mut costs = PlacementCosts::default();
    let phase = PlacementPhaseCosts {
        cpu: {
            let mut b = BackendCosts::default();
            b.timing[backend_api::OpKind::MatMul.index()] = Some(OpTimingSample::new(4_000, 1));
            b
        },
        accelerator: {
            let mut b = BackendCosts::default();
            b.timing[backend_api::OpKind::MatMul.index()] = Some(OpTimingSample::new(1_000, 1));
            b
        },
    };
    costs.prefill = phase;
    costs.decode = phase;
    let policy = PlacementPolicy {
        prefill: PlacementMode::HybridAutomatic,
        decode: PlacementMode::HybridAutomatic,
        costs,
        ..PlacementPolicy::default()
    };
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator_with_policy(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log)),
            policy,
        )
        .unwrap();
    session
        .prefill_paged(&[1, 2, 3], &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(session.paged_accel_retained_regions(), 8);
    assert_eq!(provider.stats().pinned_bytes, 0);
    provider.reset_stats();
    session
        .decode_paged(1, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    let stats = provider.stats();
    assert_eq!(stats.misses, 0);
    assert_eq!(stats.reads, 0);
    // Only the existing paged CPU token-embedding lookup pins a row; every
    // retained projection region is served from the device cache without
    // pinning or reading the source rows.
    assert_eq!(stats.hits, 1);
    assert_eq!(stats.bytes_requested, (DIM * 4) as u64);
    assert_eq!(stats.pinned_bytes, 0);
    assert_eq!(session.paged_accel_retained_regions(), 8);
}

#[test]
fn llama_paged_limit_exceeded_falls_back_or_refuses_and_attach_refuses_known_dim_limit() {
    let bytes = build_llama();
    let prompt = [1u32, 2, 3];
    let mut cpu_provider = open_provider(&bytes, 640, 512);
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

    // caps.max_batch_tokens = 2 < prefill chunk tokens (3): under PerOp the
    // limit refusal is counted as a typed ExceedsLimit fallback.
    let limited = MockConfig {
        capabilities: MockI8Capabilities {
            max_m: 2,
            ..MockI8Capabilities::default()
        },
        ..mock_config()
    };
    let mut provider = open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(limited.clone(), control.clone(), log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            AcceleratorConfig {
                fallback: FallbackPolicy::PER_OP_EXACT,
                max_wait_ticks: 1000,
                ..f32_config()
            },
            Box::new(LedgerBridge::new(log)),
        )
        .unwrap();
    session
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert_eq!(bits(session.logits()), cpu_bits);
    let fallback = session.fallback_counts();
    assert!(fallback.get(OpKind::MatMul, FallbackReason::ExceedsLimit) > 0);

    // Under DISABLED the same limit is a typed accelerator ExceedsLimit error.
    let mut provider = open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(limited, control.clone(), log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log)),
        )
        .unwrap();
    let err = session
        .prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Backend(FallbackReason::ExceedsLimit),
        })
    );
    assert_eq!(control.borrow().submit_calls, 0);
    assert_eq!(control.borrow().prepare_region_calls, 0);
    assert_eq!(session.fallback_counts().total(), 0);

    // Dimensions are already known at attach; refuse there before allocating.
    let too_small = MockConfig {
        capabilities: MockI8Capabilities {
            max_m: 1,
            max_k: 1,
            max_n: 1,
            ..MockI8Capabilities::default()
        },
        ..mock_config()
    };
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(too_small, control.clone(), log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    let err = session
        .attach_accelerator(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log.clone())),
        )
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::Backend(FallbackReason::ExceedsLimit),
        })
    );
    assert!(!session.accelerator_attached());
    assert_eq!(control.borrow().allocate_calls, 0);
    assert_eq!(control.borrow().prepare_region_calls, 0);
    assert!(log.borrow().is_empty());
}

#[test]
fn llama_paged_pressure_plan_includes_largest_region_and_retention_cap() {
    let bytes = build_llama();
    let mut provider = open_provider(&bytes, 1024 * 1024, 64 * 1024);
    let model = Model::load_paged(&mut provider).unwrap();
    let mock = MockConfig {
        device_class: DeviceClass::Gpu,
        ..mock_config()
    };
    let plan = Session::plan_with_accelerator(
        &model,
        &opts(),
        &MockAccel::new(mock.clone()),
        &f32_config(),
    )
    .unwrap();
    // Largest single projection region is ffn_gate/up (96 x 64 f32 = 24576)
    // or ffn_down (64 x 96 f32 = 24576).
    assert_eq!(plan.accelerator().prepared_weight_bytes(), 24_576);
    let base = plan
        .accelerator()
        .activation_device_bytes()
        .saturating_add(plan.accelerator().host_staging_bytes());
    assert!(base > 0);
    assert_eq!(
        plan.accelerator().total_bytes(),
        base + plan.accelerator().prepared_weight_bytes()
    );

    // GPU-preferred with headroom covering only activation/staging must be
    // refused at attach because the largest prepared region does not fit.
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(mock.clone(), control.clone(), log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    let err = session
        .attach_accelerator_with_policy(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log.clone())),
            PlacementPolicy {
                prefill: PlacementMode::GpuPreferred,
                decode: PlacementMode::GpuPreferred,
                memory_pressure: MemoryPressure {
                    budget_headroom: Some(base),
                    largest_free_block: None,
                },
                ..PlacementPolicy::default()
            },
        )
        .unwrap_err();
    assert_eq!(
        err,
        InferenceError::OutOfMemoryBudget {
            requested: plan.accelerator().total_bytes()
        }
    );
    assert!(!session.accelerator_attached());
    assert_eq!(control.borrow().allocate_calls, 0);
    assert_eq!(control.borrow().prepare_region_calls, 0);
    assert!(log.borrow().is_empty());

    // Hybrid with a measured win would retain regions up to the retention cap;
    // pressure covering only the no-retention plan demotes before allocating.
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
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(mock, control.clone(), log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    let report = session
        .attach_accelerator_with_policy(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log)),
            PlacementPolicy {
                prefill: PlacementMode::HybridAutomatic,
                decode: PlacementMode::HybridAutomatic,
                costs,
                memory_pressure: MemoryPressure {
                    budget_headroom: Some(plan.accelerator().total_bytes()),
                    largest_free_block: None,
                },
                ..PlacementPolicy::default()
            },
        )
        .unwrap();
    assert_eq!(report, inference_core::AcceleratorAttachReport::default());
    assert_eq!(control.borrow().allocate_calls, 0);
    assert_eq!(control.borrow().prepare_region_calls, 0);
}

#[test]
fn llama_paged_timeout_on_retained_hit_resolves_late_completion_and_abandon() {
    let bytes = build_llama();
    for quarantine in [false, true] {
        let mut provider = open_provider(&bytes, 1024 * 1024, 64 * 1024);
        let model = Model::load_paged(&mut provider).unwrap();
        let control = Rc::new(RefCell::new(Control::default()));
        let log = Rc::new(RefCell::new(Vec::new()));
        let inner = Rc::new(RefCell::new(MockAccel::new(MockConfig {
            latency_ticks: 10,
            ..mock_config()
        })));
        let backend = RecordingBackend::with_inner(inner.clone(), control.clone(), log.clone());
        let mut session = Session::new(&model, opts()).unwrap();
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
        let policy = PlacementPolicy {
            prefill: PlacementMode::HybridAutomatic,
            decode: PlacementMode::HybridAutomatic,
            costs,
            ..PlacementPolicy::default()
        };
        session
            .attach_accelerator_with_policy(
                Box::new(backend),
                AcceleratorConfig {
                    max_wait_ticks: 1_000,
                    ..f32_config()
                },
                Box::new(LedgerBridge::new(log.clone())),
                policy,
            )
            .unwrap();
        session
            .prefill_paged(&[1, 2], &Scalar, &InlinePool, &mut NoHook, &mut provider)
            .unwrap();
        assert_eq!(session.paged_accel_retained_regions(), 8);
        assert_eq!(provider.stats().pinned_bytes, 0);
        // Inject a bounded timeout on the next wait without advancing the
        // mock clock, so the live retained-hit fence polls Pending.
        control.borrow_mut().timeout_next_wait = true;
        let err = session
            .decode_paged(1, &Scalar, &InlinePool, &mut NoHook, &mut provider)
            .unwrap_err();
        assert_eq!(
            err,
            InferenceError::Accelerator(AcceleratorFailure {
                backend_id: 1,
                reason: AcceleratorFailureReason::Timeout,
            })
        );
        let submits = control.borrow().submit_calls;
        let free_calls = control.borrow().free_calls;
        let live = inner.borrow().live_bytes();
        assert_eq!(control.borrow().fail_frees_remaining, 0);
        assert_eq!(session.paged_accel_retained_regions(), 8);
        assert!(session.accelerator_inflight().active);

        // While unresolved the retained region is not freed or evicted.
        let pending = session.detach_accelerator().unwrap();
        assert_eq!(
            pending.outcome,
            AcceleratorDetachOutcome::QuarantinedPending
        );
        assert_eq!(pending.freed_handles, 0);
        assert_eq!(session.paged_accel_retained_regions(), 8);
        assert_eq!(control.borrow().free_calls, free_calls);
        assert_eq!(inner.borrow().live_bytes(), live);
        assert_eq!(control.borrow().submit_calls, submits);
        assert_eq!(provider.stats().pinned_bytes, 0);

        if quarantine {
            inner.borrow_mut().quarantine();
            assert!(session.abandon_paged_hold_after_adapter_quarantine(&mut provider));
        } else {
            inner.borrow_mut().complete_in_flight().unwrap();
            assert!(session.release_confirmed_paged_hold(&mut provider));
        }
        assert_eq!(session.paged_accel_retained_regions(), 0);
        assert!(!session.accelerator_inflight().active);
        assert_eq!(provider.stats().pinned_bytes, 0);
        let detach = session.detach_accelerator().unwrap();
        assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
        assert_eq!(detach.freed_handles, 2);
        assert_eq!(detach.retained_handles, 0);
        assert_eq!(detach.retained_bytes, 0);
        assert_eq!(session.accelerator_memory(), 0);
        assert!(session.accelerator_breakdown().is_empty());
        assert_eq!(provider.stats().pinned_bytes, 0);
        let mock = inner.borrow();
        assert_eq!(mock.live_bytes(), 0);
        assert_eq!(mock.free_count(), mock.alloc_count());
    }
}

#[test]
fn llama_paged_planned_region_bound_equals_largest_charged_tile() {
    let bytes = build_llama();
    let mut provider = open_provider(&bytes, 32 * 1024, 1024);
    let model = Model::load_paged(&mut provider).unwrap();
    let planned = Session::plan_with_accelerator(
        &model,
        &opts(),
        &MockAccel::new(mock_config()),
        &f32_config(),
    )
    .unwrap();
    // The output/ffn matrices are much larger than one 1024-byte frame tile;
    // the plan must reserve only the largest single tile bound.
    assert_eq!(planned.accelerator().prepared_weight_bytes(), 1024);

    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let backend = RecordingBackend::new(mock_config(), control, log.clone());
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            f32_config(),
            Box::new(LedgerBridge::new(log.clone())),
        )
        .unwrap();
    session
        .prefill_paged(&[1, 2], &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    let events = log.borrow();
    let mut largest_charged = 0u64;
    let mut region_count = 0usize;
    for (i, event) in events.iter().enumerate() {
        if matches!(event, LogEvent::PrepareRegion(_)) {
            region_count += 1;
            if let Some(LogEvent::Admit(bytes)) = i.checked_sub(1).and_then(|j| events.get(j)) {
                largest_charged = largest_charged.max(*bytes);
            }
        }
    }
    assert!(region_count > 1);
    assert_eq!(
        largest_charged,
        planned.accelerator().prepared_weight_bytes()
    );
    assert_eq!(largest_charged, 1024);
}

/// `bytes` with `prism.hadamard.version = 1` inserted as the first metadata
/// entry, padded to 64 bytes so tensor data stays aligned.
fn declare_rotation(bytes: &[u8]) -> Vec<u8> {
    let mut extra = Vec::new();
    kv_u32(&mut extra, "prism.hadamard.version", 1);
    kv_str(&mut extra, "x.pad", "p");
    assert_eq!(extra.len() % 32, 0);
    let count = u64::from_le_bytes(bytes[16..24].try_into().unwrap()) + 2;
    let mut out = bytes[..16].to_vec();
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&extra);
    out.extend_from_slice(&bytes[24..]);
    out
}

#[test]
fn rotation_metadata_on_llama_is_refused_resident_and_paged() {
    let bytes = build_llama();
    let gguf = model_format::Gguf::parse(&bytes, &model_format::Limits::default()).unwrap();
    assert!(Model::load(&gguf).is_ok());
    let rotated = declare_rotation(&bytes);
    let gguf = model_format::Gguf::parse(&rotated, &model_format::Limits::default()).unwrap();
    let want = "prism.hadamard: unsupported architecture";
    let resident = Model::load(&gguf).map(|_| ()).unwrap_err();
    assert!(format!("{resident:?}").contains(want), "{resident:?}");
    let mut provider = open_provider(&rotated, 1 << 20, 4096);
    let paged = Model::load_paged(&mut provider).map(|_| ()).unwrap_err();
    assert!(format!("{paged:?}").contains(want), "{paged:?}");
}
