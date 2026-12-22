//! Phase 22 A1: core quarantine depot adversarial tests (contracts C22-2..6).
//!
//! A tracking mock wraps `mock-accel`, records every `free` attempt and its own
//! `Drop`, and lets the test drive delayed fence completion through a shared
//! `Rc<RefCell<MockAccel>>`. A counting allocator proves the unclean
//! `AcceleratorState` drop path allocates nothing.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use backend_api::{
    AcceleratorBackend, BackendError, BufferRequest, Capabilities, DeviceClass, FallbackPolicy,
    FenceId, FenceState, GraphIo, OpGraph, PreparedRegionRequest, Submission, TensorHandle,
    Timeout, WeightRequest,
};
use backend_scalar::Scalar;
use inference_core::memory::{BackendMemory, DEFAULT_INFLIGHT_CAPACITY};
use inference_core::{
    AcceleratorAttachReport, AcceleratorConfig, AcceleratorDetachOutcome, AcceleratorFailure,
    AcceleratorFailureReason, InferenceError, KvType, Model, NoHook, QuarantineAttachError,
    QuarantineDepot, QuarantineDepotError, Session, SessionOptions, StepHook,
};
use mock_accel::{MockAccel, MockConfig, MockI8Capabilities};
use model_format::{Gguf, Limits};
use paged_weights::{CacheConfig, HeaderLimits, PagedWeights, ShardStore};
use platform_api::InlinePool;
use storage_api::StorageError;

static ALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
static TEST_LOCK: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct CountingAlloc;

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

// SAFETY: every method forwards to `System` with unchanged arguments and only
// updates the allocation-call counter.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: layout is forwarded unchanged to the system allocator.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: layout is forwarded unchanged to the system allocator.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: ptr/layout come from a matching allocation in this wrapper.
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: ptr/layout/new_size are forwarded unchanged to `System`.
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        }
        new_ptr
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LogEvent {
    Admit(u64),
    Release(u64),
    Free { bytes: u64, ok: bool },
}

#[derive(Debug, Default)]
struct Control {
    allocate_calls: u64,
    prepare_calls: u64,
    prepare_region_calls: u64,
    free_calls: u64,
    free_attempts: u64,
    submit_calls: u64,
    quarantine_calls: u64,
    backend_drops: u64,
    fail_frees_remaining: u64,
    quarantine_unsupported: bool,
    fail_reset: bool,
    poll_invalid_fence: bool,
    complete_in_flight_before_poll: bool,
}

struct TrackedBackend {
    inner: Rc<RefCell<MockAccel>>,
    control: Rc<RefCell<Control>>,
    log: Rc<RefCell<Vec<LogEvent>>>,
}

impl Drop for TrackedBackend {
    fn drop(&mut self) {
        // Records that the backend box itself was dropped (never while an entry
        // is still quarantined).
        self.control.borrow_mut().backend_drops += 1;
    }
}

impl AcceleratorBackend for TrackedBackend {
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
        self.control.borrow_mut().free_attempts += 1;
        if self.control.borrow().fail_frees_remaining > 0 {
            self.control.borrow_mut().fail_frees_remaining -= 1;
            self.log.borrow_mut().push(LogEvent::Free {
                bytes: handle.len_bytes,
                ok: false,
            });
            return Err(BackendError::Device("injected tracked free failure"));
        }
        let result = AcceleratorBackend::free(&mut *self.inner.borrow_mut(), handle);
        let ok = result.is_ok();
        if ok {
            self.control.borrow_mut().free_calls += 1;
        }
        self.log.borrow_mut().push(LogEvent::Free {
            bytes: handle.len_bytes,
            ok,
        });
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
        self.control.borrow_mut().submit_calls += 1;
        AcceleratorBackend::submit_graph(&mut *self.inner.borrow_mut(), graph, io, policy)
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        if self.control.borrow().poll_invalid_fence {
            return Err(BackendError::InvalidFence(fence));
        }
        if self.control.borrow().complete_in_flight_before_poll {
            let _ = self.inner.borrow_mut().complete_in_flight();
        }
        AcceleratorBackend::poll(&*self.inner.borrow(), fence)
    }

    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError> {
        AcceleratorBackend::wait(&mut *self.inner.borrow_mut(), fence, timeout)
    }

    fn release_fence(&mut self, fence: FenceId) -> Result<(), BackendError> {
        AcceleratorBackend::release_fence(&mut *self.inner.borrow_mut(), fence)
    }

    fn quarantine(&mut self) -> Result<(), BackendError> {
        self.control.borrow_mut().quarantine_calls += 1;
        if self.control.borrow().quarantine_unsupported {
            return Err(BackendError::UnsupportedCapability("no adapter reset"));
        }
        if self.control.borrow().fail_reset {
            return Err(BackendError::Device("injected reset failure"));
        }
        AcceleratorBackend::quarantine(&mut *self.inner.borrow_mut())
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
}

struct LedgerBridge {
    charged: Rc<Cell<u64>>,
    releases: Rc<Cell<u64>>,
    log: Rc<RefCell<Vec<LogEvent>>>,
}

impl BackendMemory for LedgerBridge {
    fn admit_and_charge(&mut self, bytes: u64) -> bool {
        self.charged.set(self.charged.get().saturating_add(bytes));
        self.log.borrow_mut().push(LogEvent::Admit(bytes));
        true
    }

    fn release(&mut self, bytes: u64) {
        self.charged.set(self.charged.get().saturating_sub(bytes));
        self.releases.set(self.releases.get().saturating_add(1));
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

fn timeout_config() -> AcceleratorConfig {
    AcceleratorConfig {
        allow_f32_matmul: true,
        allow_numeric_change: true,
        fallback: FallbackPolicy::DISABLED,
        max_wait_ticks: 0,
        in_flight_capacity: DEFAULT_INFLIGHT_CAPACITY,
        ..AcceleratorConfig::default()
    }
}

fn latency_config(latency_ticks: u64) -> MockConfig {
    MockConfig {
        capabilities: MockI8Capabilities::default(),
        latency_ticks,
        ..MockConfig::default()
    }
}

fn attach_fixture<'m, 'a>(
    session: &mut Session<'m, 'a>,
    control: Rc<RefCell<Control>>,
    log: Rc<RefCell<Vec<LogEvent>>>,
    charged: Rc<Cell<u64>>,
    releases: Rc<Cell<u64>>,
    depot: &QuarantineDepot,
    config: AcceleratorConfig,
) -> (
    Result<AcceleratorAttachReport, QuarantineAttachError>,
    Rc<RefCell<MockAccel>>,
) {
    let inner = Rc::new(RefCell::new(MockAccel::new(latency_config(100))));
    let backend = TrackedBackend {
        inner: inner.clone(),
        control,
        log: log.clone(),
    };
    let report = session.attach_accelerator_with_quarantine_depot(
        Box::new(backend),
        config,
        Box::new(LedgerBridge {
            charged,
            releases,
            log,
        }),
        depot,
    );
    (report, inner)
}

fn make_model(bytes: &[u8]) -> (Gguf<'_>, Model<'_>) {
    let gguf = Gguf::parse(bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    (gguf, model)
}

fn trigger_timeout(session: &mut Session<'_, '_>) {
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
}

fn assert_ledger(charged: &Rc<Cell<u64>>, expected: u64) {
    assert_eq!(charged.get(), expected);
}

#[test]
fn timeout_drop_holds_backend_until_confirmed_completion_then_releases() {
    let _guard = serial();
    let bytes = build_llama();
    let (_gguf, model) = make_model(&bytes);
    let depot = QuarantineDepot::new(1).unwrap();
    let control = Rc::new(RefCell::new(Control {
        quarantine_unsupported: true,
        ..Control::default()
    }));
    let log = Rc::new(RefCell::new(Vec::new()));
    let charged = Rc::new(Cell::new(0));
    let releases = Rc::new(Cell::new(0));
    let mut session = Session::new(&model, opts()).unwrap();
    let (report, inner) = attach_fixture(
        &mut session,
        control.clone(),
        log.clone(),
        charged.clone(),
        releases.clone(),
        &depot,
        timeout_config(),
    );
    let report = report.unwrap();
    let total = report.total_charged_bytes;
    assert!(total > 0);
    assert_ledger(&charged, total);
    assert_eq!(depot.occupied(), 1);
    trigger_timeout(&mut session);
    let held = charged.get();
    assert_eq!(held, total);
    assert!(session.accelerator_inflight().active);

    // Pending session/model drop moves the whole state into the reserved slot.
    drop(session);
    assert_eq!(depot.occupied(), 1);
    assert_eq!(control.borrow().backend_drops, 0);
    assert_eq!(control.borrow().free_calls, 0);
    assert_eq!(control.borrow().free_attempts, 0);
    assert_ledger(&charged, held);
    assert!(inner.borrow().live_bytes() > 0);

    // Unconfirmed timeout: reclaim retains everything.
    let report = depot.reclaim();
    assert_eq!(report.released, 0);
    assert_eq!(report.retained, 1);
    assert_eq!(report.retained_bytes, held);
    assert_eq!(control.borrow().backend_drops, 0);
    assert_eq!(control.borrow().free_calls, 0);
    assert_ledger(&charged, held);
    assert!(inner.borrow().live_bytes() > 0);

    // Delayed completion is confirmed by poll; reclaim now frees and releases.
    inner.borrow_mut().complete_in_flight().unwrap();
    let report = depot.reclaim();
    assert_eq!(report.released, 1);
    assert_eq!(report.retained, 0);
    assert_eq!(report.retained_bytes, 0);
    assert_eq!(control.borrow().backend_drops, 1);
    assert!(control.borrow().free_calls > 0);
    assert_ledger(&charged, 0);
    assert_eq!(depot.occupied(), 0);
    let mock = inner.borrow();
    assert_eq!(mock.live_bytes(), 0);
    assert_eq!(mock.free_count(), mock.alloc_count());
}

#[test]
fn invalid_fence_is_not_proof_and_keeps_entry_retained() {
    let _guard = serial();
    let bytes = build_llama();
    let (_gguf, model) = make_model(&bytes);
    let depot = QuarantineDepot::new(1).unwrap();
    let control = Rc::new(RefCell::new(Control {
        quarantine_unsupported: true,
        ..Control::default()
    }));
    let log = Rc::new(RefCell::new(Vec::new()));
    let charged = Rc::new(Cell::new(0));
    let releases = Rc::new(Cell::new(0));
    let mut session = Session::new(&model, opts()).unwrap();
    let (report, inner) = attach_fixture(
        &mut session,
        control.clone(),
        log.clone(),
        charged.clone(),
        releases.clone(),
        &depot,
        timeout_config(),
    );
    report.unwrap();
    trigger_timeout(&mut session);
    drop(session);
    let held = charged.get();
    inner.borrow_mut().complete_in_flight().unwrap();
    control.borrow_mut().poll_invalid_fence = true;
    let report = depot.reclaim();
    assert_eq!(report.released, 0);
    assert_eq!(report.retained, 1);
    assert_eq!(report.retained_bytes, held);
    assert_eq!(control.borrow().backend_drops, 0);
    assert_eq!(control.borrow().free_calls, 0);
    assert_ledger(&charged, held);

    // Once poll can see Complete, the same entry releases cleanly.
    control.borrow_mut().poll_invalid_fence = false;
    let report = depot.reclaim();
    assert_eq!(report.released, 1);
    assert_eq!(report.retained, 0);
    assert_eq!(control.borrow().backend_drops, 1);
    assert_ledger(&charged, 0);
}

#[test]
fn failed_reset_retains_until_fence_completion_confirms_stop() {
    let _guard = serial();
    let bytes = build_llama();
    let (_gguf, model) = make_model(&bytes);
    let depot = QuarantineDepot::new(1).unwrap();
    let control = Rc::new(RefCell::new(Control {
        fail_reset: true,
        ..Control::default()
    }));
    let log = Rc::new(RefCell::new(Vec::new()));
    let charged = Rc::new(Cell::new(0));
    let releases = Rc::new(Cell::new(0));
    let mut session = Session::new(&model, opts()).unwrap();
    let (report, inner) = attach_fixture(
        &mut session,
        control.clone(),
        log.clone(),
        charged.clone(),
        releases.clone(),
        &depot,
        timeout_config(),
    );
    report.unwrap();
    trigger_timeout(&mut session);
    drop(session);
    let held = charged.get();
    let report = depot.reclaim();
    assert_eq!(report.released, 0);
    assert_eq!(report.retained, 1);
    assert_eq!(report.retained_bytes, held);
    assert_eq!(control.borrow().quarantine_calls, 1);
    assert_eq!(control.borrow().backend_drops, 0);
    assert_ledger(&charged, held);

    control.borrow_mut().fail_reset = false;
    control.borrow_mut().quarantine_unsupported = true;
    inner.borrow_mut().complete_in_flight().unwrap();
    let report = depot.reclaim();
    assert_eq!(report.released, 1);
    assert_eq!(report.retained, 0);
    assert_eq!(control.borrow().backend_drops, 1);
    assert_ledger(&charged, 0);
}

#[test]
fn repeated_reclaim_with_adapter_quarantine_and_failed_free_is_idempotent() {
    let _guard = serial();
    let bytes = build_llama();
    let (_gguf, model) = make_model(&bytes);
    let depot = QuarantineDepot::new(1).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let charged = Rc::new(Cell::new(0));
    let releases = Rc::new(Cell::new(0));
    let mut session = Session::new(&model, opts()).unwrap();
    let (report, _inner) = attach_fixture(
        &mut session,
        control.clone(),
        log.clone(),
        charged.clone(),
        releases.clone(),
        &depot,
        timeout_config(),
    );
    let report = report.unwrap();
    let total = report.total_charged_bytes;
    trigger_timeout(&mut session);
    drop(session);
    assert_ledger(&charged, total);

    // Adapter quarantine succeeds, but every free fails: entry stays charged.
    control.borrow_mut().fail_frees_remaining = 1_000;
    let report = depot.reclaim();
    assert_eq!(report.released, 0);
    assert_eq!(report.retained, 1);
    assert_eq!(report.retained_bytes, total);
    assert_eq!(control.borrow().backend_drops, 0);
    assert_eq!(control.borrow().free_calls, 0);
    assert!(control.borrow().quarantine_calls >= 1);
    assert_ledger(&charged, total);

    // A second reclaim retries quarantine and frees after the failures clear.
    control.borrow_mut().fail_frees_remaining = 0;
    let report = depot.reclaim();
    assert_eq!(report.released, 1);
    assert_eq!(report.retained, 0);
    assert_eq!(control.borrow().backend_drops, 1);
    assert_ledger(&charged, 0);
    let drops = control.borrow().backend_drops;
    let frees = control.borrow().free_calls;
    let quarantines = control.borrow().quarantine_calls;

    // Repeated reclaim after release is a no-op.
    let report = depot.reclaim();
    assert_eq!(report.released, 0);
    assert_eq!(report.retained, 0);
    assert_eq!(report.retained_bytes, 0);
    assert_eq!(control.borrow().backend_drops, drops);
    assert_eq!(control.borrow().free_calls, frees);
    assert_eq!(control.borrow().quarantine_calls, quarantines);
}

#[test]
fn pending_session_drop_with_internal_depot_leaks_unresolved_entry() {
    let _guard = serial();
    let bytes = build_llama();
    let (_gguf, model) = make_model(&bytes);
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let charged = Rc::new(Cell::new(0));
    let releases = Rc::new(Cell::new(0));
    let inner = Rc::new(RefCell::new(MockAccel::new(latency_config(100))));
    let backend = TrackedBackend {
        inner: inner.clone(),
        control: control.clone(),
        log: log.clone(),
    };
    let mut session = Session::new(&model, opts()).unwrap();
    let report = session
        .attach_accelerator(
            Box::new(backend),
            timeout_config(),
            Box::new(LedgerBridge {
                charged: charged.clone(),
                releases,
                log,
            }),
        )
        .unwrap();
    assert!(session.quarantine_depot().is_some());
    assert_eq!(session.quarantine_depot().unwrap().capacity(), 1);
    trigger_timeout(&mut session);
    let held = charged.get();
    assert_eq!(held, report.total_charged_bytes);

    // Dropping the last depot handle with an unresolved entry must leak it:
    // the backend box is not dropped and no free/release occurs.
    drop(session);
    assert_eq!(control.borrow().backend_drops, 0);
    assert_eq!(control.borrow().free_calls, 0);
    assert_eq!(control.borrow().free_attempts, 0);
    assert_ledger(&charged, held);
    assert!(inner.borrow().live_bytes() > 0);
}

#[test]
fn model_and_session_both_dropped_still_reclaim_via_caller_depot() {
    let _guard = serial();
    let bytes = build_llama();
    let depot = QuarantineDepot::new(1).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let charged = Rc::new(Cell::new(0));
    let releases = Rc::new(Cell::new(0));
    let inner = {
        let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
        let model = Model::load(&gguf).unwrap();
        let mut session = Session::new(&model, opts()).unwrap();
        let (report, backend_inner) = attach_fixture(
            &mut session,
            control.clone(),
            log.clone(),
            charged.clone(),
            releases.clone(),
            &depot,
            timeout_config(),
        );
        report.unwrap();
        trigger_timeout(&mut session);
        drop(session);
        drop(model);
        drop(gguf);
        backend_inner
    };
    let held = charged.get();
    assert!(held > 0);
    assert_eq!(depot.occupied(), 1);
    assert_eq!(control.borrow().backend_drops, 0);
    assert_eq!(control.borrow().free_calls, 0);
    assert_ledger(&charged, held);

    inner.borrow_mut().complete_in_flight().unwrap();
    let report = depot.reclaim();
    assert_eq!(report.released, 1);
    assert_eq!(report.retained, 0);
    assert_eq!(control.borrow().backend_drops, 1);
    assert_ledger(&charged, 0);
}

#[test]
fn cancellation_drop_is_clean_and_frees_as_before() {
    let _guard = serial();
    let bytes = build_llama();
    let (_gguf, model) = make_model(&bytes);
    let depot = QuarantineDepot::new(1).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let charged = Rc::new(Cell::new(0));
    let releases = Rc::new(Cell::new(0));
    let mut session = Session::new(&model, opts()).unwrap();
    let (report, _inner) = attach_fixture(
        &mut session,
        control.clone(),
        log.clone(),
        charged.clone(),
        releases.clone(),
        &depot,
        AcceleratorConfig {
            allow_f32_matmul: true,
            allow_numeric_change: true,
            fallback: FallbackPolicy::DISABLED,
            max_wait_ticks: 100,
            ..AcceleratorConfig::default()
        },
    );
    let report = report.unwrap();
    assert_eq!(charged.get(), report.total_charged_bytes);
    session
        .prefill(&[1, 2], &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    struct CancelAtFirstLayer;
    impl StepHook for CancelAtFirstLayer {
        fn between_layers(&mut self, layer: usize) -> bool {
            layer != 0
        }
    }
    let err = session
        .decode(3, &Scalar, &InlinePool, &mut CancelAtFirstLayer)
        .unwrap_err();
    assert_eq!(err, InferenceError::Cancelled);
    let charged_before_drop = charged.get();
    assert_eq!(charged_before_drop, report.total_charged_bytes);

    drop(session);
    // Clean state: release_all ran in Drop, slot was never committed.
    assert_eq!(depot.occupied(), 0);
    assert_eq!(control.borrow().backend_drops, 1);
    assert!(control.borrow().free_calls > 0);
    assert_ledger(&charged, 0);
    let report = depot.reclaim();
    assert_eq!(
        (report.released, report.retained, report.retained_bytes),
        (0, 0, 0)
    );
}

#[test]
fn depot_exhaustion_refuses_attach_before_any_backend_allocation() {
    let _guard = serial();
    let bytes = build_llama();
    let (_gguf, model) = make_model(&bytes);
    let depot = QuarantineDepot::new(1).unwrap();
    let control1 = Rc::new(RefCell::new(Control::default()));
    let log1 = Rc::new(RefCell::new(Vec::new()));
    let charged1 = Rc::new(Cell::new(0));
    let releases1 = Rc::new(Cell::new(0));
    let mut session1 = Session::new(&model, opts()).unwrap();
    let (report, inner1) = attach_fixture(
        &mut session1,
        control1.clone(),
        log1.clone(),
        charged1.clone(),
        releases1.clone(),
        &depot,
        timeout_config(),
    );
    report.unwrap();
    trigger_timeout(&mut session1);
    drop(session1);
    assert_eq!(depot.occupied(), 1);
    let held1 = charged1.get();
    assert!(held1 > 0);

    let control2 = Rc::new(RefCell::new(Control::default()));
    let log2 = Rc::new(RefCell::new(Vec::new()));
    let charged2 = Rc::new(Cell::new(0));
    let releases2 = Rc::new(Cell::new(0));
    let mut session2 = Session::new(&model, opts()).unwrap();
    let (result, inner2) = attach_fixture(
        &mut session2,
        control2.clone(),
        log2.clone(),
        charged2.clone(),
        releases2.clone(),
        &depot,
        timeout_config(),
    );
    assert_eq!(
        result.unwrap_err(),
        QuarantineAttachError::QuarantineDepotFull { capacity: 1 }
    );
    assert_eq!(control2.borrow().allocate_calls, 0);
    assert_eq!(control2.borrow().prepare_calls, 0);
    assert_eq!(control2.borrow().prepare_region_calls, 0);
    assert_eq!(control2.borrow().submit_calls, 0);
    assert_eq!(control2.borrow().free_attempts, 0);
    assert_eq!(charged2.get(), 0);
    // The refused backend box is dropped (it was never attached).
    assert_eq!(control2.borrow().backend_drops, 1);
    // The pending entry in the depot is untouched and still not dropped.
    assert_eq!(control1.borrow().backend_drops, 0);
    assert_eq!(charged1.get(), held1);
    assert!(inner1.borrow().live_bytes() > 0);
    assert_eq!(inner2.borrow().live_bytes(), 0);

    // Dropping an unused reservation frees the slot for the next attach.
    let depot2 = QuarantineDepot::new(1).unwrap();
    let reservation = depot2.reserve().unwrap();
    assert_eq!(
        depot2.reserve().unwrap_err(),
        QuarantineDepotError::DepotFull { capacity: 1 }
    );
    drop(reservation);
    let reservation2 = depot2.reserve().unwrap();
    drop(reservation2);
    let zero = QuarantineDepot::new(0).unwrap();
    assert_eq!(
        zero.reserve().unwrap_err(),
        QuarantineDepotError::DepotFull { capacity: 0 }
    );
}

#[test]
fn no_allocation_on_pending_drop_path() {
    let _guard = serial();
    let bytes = build_llama();
    let (_gguf, model) = make_model(&bytes);
    let depot = QuarantineDepot::new(1).unwrap();
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let charged = Rc::new(Cell::new(0));
    let releases = Rc::new(Cell::new(0));
    let mut session = Session::new(&model, opts()).unwrap();
    let (report, inner) = attach_fixture(
        &mut session,
        control.clone(),
        log.clone(),
        charged.clone(),
        releases.clone(),
        &depot,
        timeout_config(),
    );
    report.unwrap();
    trigger_timeout(&mut session);
    let held = charged.get();
    assert!(held > 0);

    let before = ALLOC_CALLS.load(Ordering::Relaxed);
    drop(session);
    let after = ALLOC_CALLS.load(Ordering::Relaxed);
    assert_eq!(after, before, "pending drop path allocated");
    assert_eq!(depot.occupied(), 1);
    assert_eq!(control.borrow().backend_drops, 0);
    assert_eq!(control.borrow().free_attempts, 0);
    assert_ledger(&charged, held);
    assert!(inner.borrow().live_bytes() > 0);
}

fn exercise_delayed_completion_before_poll() {
    // Documents the delayed-completion path explicitly even when poll is what
    // advances the mock clock.
    let _guard = serial();
    let bytes = build_llama();
    let (_gguf, model) = make_model(&bytes);
    let depot = QuarantineDepot::new(1).unwrap();
    let control = Rc::new(RefCell::new(Control {
        quarantine_unsupported: true,
        complete_in_flight_before_poll: true,
        ..Control::default()
    }));
    let log = Rc::new(RefCell::new(Vec::new()));
    let charged = Rc::new(Cell::new(0));
    let releases = Rc::new(Cell::new(0));
    let mut session = Session::new(&model, opts()).unwrap();
    let (report, _inner) = attach_fixture(
        &mut session,
        control.clone(),
        log.clone(),
        charged.clone(),
        releases.clone(),
        &depot,
        timeout_config(),
    );
    report.unwrap();
    trigger_timeout(&mut session);
    drop(session);
    let report = depot.reclaim();
    assert_eq!(report.released, 1);
    assert_eq!(report.retained, 0);
    assert_eq!(control.borrow().backend_drops, 1);
    assert_ledger(&charged, 0);
}

#[test]
fn delayed_completion_releases_entry_after_depot_drop_of_session() {
    exercise_delayed_completion_before_poll();
}

// Paged model subset for the paged pin-ownership test.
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
    PagedWeights::open(
        Box::new(MemStore {
            bytes: Rc::new(bytes.to_vec()),
        }),
        CacheConfig {
            budget_bytes: budget,
            max_frame_bytes: frame,
        },
        &HeaderLimits::default(),
    )
    .unwrap()
}

#[test]
fn paged_pins_stay_held_after_session_drop_and_release_on_confirmed_completion() {
    let _guard = serial();
    let bytes = build_llama();
    let mut provider = open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let depot = QuarantineDepot::new(1).unwrap();
    let control = Rc::new(RefCell::new(Control {
        quarantine_unsupported: true,
        ..Control::default()
    }));
    let log = Rc::new(RefCell::new(Vec::new()));
    let charged = Rc::new(Cell::new(0));
    let releases = Rc::new(Cell::new(0));
    let inner = Rc::new(RefCell::new(MockAccel::new(MockConfig {
        latency_ticks: 100,
        ..latency_config(100)
    })));
    let backend = TrackedBackend {
        inner: inner.clone(),
        control: control.clone(),
        log: log.clone(),
    };
    let mut session = Session::new(&model, opts()).unwrap();
    let report = session
        .attach_accelerator_with_quarantine_depot(
            Box::new(backend),
            timeout_config(),
            Box::new(LedgerBridge {
                charged: charged.clone(),
                releases,
                log,
            }),
            &depot,
        )
        .unwrap();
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
    assert!(provider.stats().pinned_bytes > 0);
    assert!(session.accelerator_inflight().active);
    let held = charged.get();
    assert!(held > 0);
    assert!(report.total_charged_bytes > 0);
    assert!(held >= report.total_charged_bytes);

    drop(session);
    // The depot entry owns the in-flight table with its pin tokens; the source
    // frames must stay pinned after the session is gone.
    assert!(provider.stats().pinned_bytes > 0);
    assert_eq!(depot.occupied(), 1);
    assert_eq!(control.borrow().backend_drops, 0);
    assert_eq!(control.borrow().free_calls, 0);
    assert_eq!(charged.get(), held);
    let report = depot.reclaim();
    assert_eq!(report.released, 0);
    assert_eq!(report.retained, 1);
    assert_eq!(report.retained_bytes, held);
    assert!(provider.stats().pinned_bytes > 0);
    assert_eq!(control.borrow().backend_drops, 0);
    assert_eq!(charged.get(), held);

    // Confirmed late completion releases the pin and every paged destination.
    inner.borrow_mut().complete_in_flight().unwrap();
    let report = depot.reclaim();
    assert_eq!(report.released, 1);
    assert_eq!(report.retained, 0);
    assert_eq!(report.retained_bytes, 0);
    assert_eq!(provider.stats().pinned_bytes, 0);
    assert_eq!(control.borrow().backend_drops, 1);
    assert_eq!(charged.get(), 0);
    let mock = inner.borrow();
    assert_eq!(mock.live_bytes(), 0);
    assert_eq!(mock.free_count(), mock.alloc_count());
}

/// Work that finished after its timeout must not be leaked by the session's
/// own depot, and no reset may be issued from a drop.
#[test]
fn late_completion_before_session_drop_frees_everything_without_a_reset() {
    let _guard = serial();
    let bytes = build_llama();
    let (_gguf, model) = make_model(&bytes);
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let charged = Rc::new(Cell::new(0));
    let inner = Rc::new(RefCell::new(MockAccel::new(latency_config(100))));
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(TrackedBackend {
                inner: inner.clone(),
                control: control.clone(),
                log: log.clone(),
            }),
            timeout_config(),
            Box::new(LedgerBridge {
                charged: charged.clone(),
                releases: Rc::new(Cell::new(0)),
                log,
            }),
        )
        .unwrap();
    trigger_timeout(&mut session);
    assert!(charged.get() > 0);
    inner.borrow_mut().complete_in_flight().unwrap();
    drop(session);
    assert_eq!(control.borrow().backend_drops, 1);
    assert_eq!(control.borrow().quarantine_calls, 0);
    assert_ledger(&charged, 0);
    assert_eq!(inner.borrow().live_bytes(), 0);
}

/// The internal depot is heap memory too: a clean detach must return it, or
/// the kernel's heap baseline check fails.
#[test]
fn clean_detach_returns_the_internal_depot() {
    let _guard = serial();
    let bytes = build_llama();
    let (_gguf, model) = make_model(&bytes);
    let control = Rc::new(RefCell::new(Control::default()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let charged = Rc::new(Cell::new(0));
    let inner = Rc::new(RefCell::new(MockAccel::new(latency_config(100))));
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(TrackedBackend {
                inner: inner.clone(),
                control: control.clone(),
                log: log.clone(),
            }),
            timeout_config(),
            Box::new(LedgerBridge {
                charged: charged.clone(),
                releases: Rc::new(Cell::new(0)),
                log,
            }),
        )
        .unwrap();
    assert!(session.quarantine_depot().is_some());
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert!(session.quarantine_depot().is_none());
    assert_ledger(&charged, 0);
    assert_eq!(inner.borrow().live_bytes(), 0);
}
