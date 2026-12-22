//! Phase 22 A3: adversarial review regressions for accelerator ownership and
//! teardown. The two tests here are ignored because they prove open findings
//! and must fail until the production code is fixed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use backend_api::{
    AcceleratorBackend, BackendError, BufferRequest, Capabilities, DeviceClass, FallbackPolicy,
    FenceId, FenceState, GraphIo, OpGraph, OpKind, PreparedRegionRequest, Submission, TensorHandle,
    Timeout, WeightRequest,
};
use backend_scalar::Scalar;
use inference_core::memory::{BackendMemory, DEFAULT_INFLIGHT_CAPACITY};
use inference_core::{
    AcceleratorConfig, BackendCosts, InferenceError, KvType, Model, NoHook, OpTimingSample,
    PlacementCosts, PlacementMode, PlacementPhaseCosts, PlacementPolicy, QuarantineDepot, Session,
    SessionOptions,
};
use mock_accel::{MockAccel, MockConfig};
use model_format::{Gguf, Limits};
use paged_weights::{CacheConfig, HeaderLimits, PagedWeights, ShardStore};
use platform_api::InlinePool;
use storage_api::StorageError;

struct Ledger {
    charged: Rc<Cell<u64>>,
}

impl BackendMemory for Ledger {
    fn admit_and_charge(&mut self, bytes: u64) -> bool {
        self.charged.set(self.charged.get().saturating_add(bytes));
        true
    }

    fn release(&mut self, bytes: u64) {
        self.charged.set(self.charged.get().saturating_sub(bytes));
    }
}

struct Control {
    panic_poll: bool,
    panic_free: bool,
    backend_drops: u64,
}

struct PanicBackend {
    inner: Rc<RefCell<MockAccel>>,
    control: Rc<RefCell<Control>>,
}

impl Drop for PanicBackend {
    fn drop(&mut self) {
        self.control.borrow_mut().backend_drops += 1;
    }
}

impl AcceleratorBackend for PanicBackend {
    fn capabilities(&self) -> Capabilities {
        self.inner.borrow().capabilities()
    }

    fn device_class(&self) -> DeviceClass {
        AcceleratorBackend::device_class(&*self.inner.borrow())
    }

    fn allocate(&mut self, request: BufferRequest) -> Result<TensorHandle, BackendError> {
        AcceleratorBackend::allocate(&mut *self.inner.borrow_mut(), request)
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        if self.control.borrow().panic_free {
            panic!("A3r injected free panic during state teardown");
        }
        AcceleratorBackend::free(&mut *self.inner.borrow_mut(), handle)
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
        AcceleratorBackend::submit_graph(&mut *self.inner.borrow_mut(), graph, io, policy)
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        if self.control.borrow().panic_poll {
            panic!("A3 injected poll panic during depot drop");
        }
        AcceleratorBackend::poll(&*self.inner.borrow(), fence)
    }

    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError> {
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
}

struct BadFreeControl {
    bad_handle: Option<TensorHandle>,
}

struct BadLenBackend {
    inner: Rc<RefCell<MockAccel>>,
    control: Rc<RefCell<BadFreeControl>>,
}

impl AcceleratorBackend for BadLenBackend {
    fn capabilities(&self) -> Capabilities {
        self.inner.borrow().capabilities()
    }

    fn device_class(&self) -> DeviceClass {
        AcceleratorBackend::device_class(&*self.inner.borrow())
    }

    fn allocate(&mut self, request: BufferRequest) -> Result<TensorHandle, BackendError> {
        let handle = AcceleratorBackend::allocate(&mut *self.inner.borrow_mut(), request)?;
        // Report a length that cannot match the plan, keeping the real
        // allocation live in the inner backend.
        let bad = TensorHandle {
            len_bytes: handle.len_bytes.saturating_add(1),
            ..handle
        };
        self.control.borrow_mut().bad_handle = Some(bad);
        Ok(bad)
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        let reject = self.control.borrow().bad_handle == Some(handle);
        if reject {
            return Err(BackendError::Device("A3 injected free failure"));
        }
        AcceleratorBackend::free(&mut *self.inner.borrow_mut(), handle)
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
        AcceleratorBackend::submit_graph(&mut *self.inner.borrow_mut(), graph, io, policy)
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        AcceleratorBackend::poll(&*self.inner.borrow(), fence)
    }

    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError> {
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

#[test]
fn depot_drop_panic_unwind_must_not_free_remaining_unresolved_entries() {
    let bytes = build_llama();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let depot = QuarantineDepot::new(2).unwrap();
    let mut controls = Vec::new();
    let mut sessions = Vec::new();
    let mut ledgers = Vec::new();
    for _ in 0..2 {
        let control = Rc::new(RefCell::new(Control {
            panic_poll: false,
            panic_free: false,
            backend_drops: 0,
        }));
        let inner = Rc::new(RefCell::new(MockAccel::new(MockConfig {
            latency_ticks: 100,
            ..MockConfig::default()
        })));
        let charged = Rc::new(Cell::new(0u64));
        let mut session = Session::new(&model, opts()).unwrap();
        session
            .attach_accelerator_with_quarantine_depot(
                Box::new(PanicBackend {
                    inner,
                    control: control.clone(),
                }),
                timeout_config(),
                Box::new(Ledger {
                    charged: charged.clone(),
                }),
                &depot,
            )
            .unwrap();
        let err = session
            .prefill(&[1, 2], &Scalar, &InlinePool, &mut NoHook)
            .unwrap_err();
        assert!(matches!(err, InferenceError::Accelerator(_)));
        controls.push(control);
        ledgers.push(charged);
        sessions.push(session);
    }
    assert_eq!(depot.occupied(), 2);
    drop(sessions);
    assert_eq!(depot.occupied(), 2);
    // First entry's poll panics while the depot is dropping. The remaining
    // unresolved second entry must stay alive, not be freed by unwind.
    controls[0].borrow_mut().panic_poll = true;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(depot)));
    assert!(result.is_err(), "injected poll panic did not propagate");
    assert_eq!(
        controls[1].borrow().backend_drops,
        0,
        "unresolved second entry's backend was dropped during panic unwind"
    );
    assert!(ledgers[1].get() > 0);
}

#[test]
fn state_drop_free_panic_must_quarantine_not_free_entry() {
    let bytes = build_llama();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let depot = QuarantineDepot::new(1).unwrap();
    let control = Rc::new(RefCell::new(Control {
        panic_poll: false,
        panic_free: false,
        backend_drops: 0,
    }));
    let inner = Rc::new(RefCell::new(MockAccel::new(MockConfig::default())));
    let charged = Rc::new(Cell::new(0u64));
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator_with_quarantine_depot(
            Box::new(PanicBackend {
                inner,
                control: control.clone(),
            }),
            timeout_config(),
            Box::new(Ledger {
                charged: charged.clone(),
            }),
            &depot,
        )
        .unwrap();
    control.borrow_mut().panic_free = true;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(session)));
    assert!(result.is_err(), "injected free panic did not propagate");
    assert_eq!(
        control.borrow().backend_drops,
        0,
        "AcceleratorState drop freed the backend during free-panic unwind instead of quarantining"
    );
    assert_eq!(
        depot.occupied(),
        1,
        "AcceleratorState drop freed its reservation instead of committing to the depot"
    );
    // The interrupted cleanup must still be able to finish exactly once.
    assert!(charged.get() > 0);
    control.borrow_mut().panic_free = false;
    let report = depot.reclaim();
    assert_eq!((report.released, report.retained), (1, 0));
    assert_eq!(charged.get(), 0);
    assert_eq!(control.borrow().backend_drops, 1);
    assert_eq!(depot.occupied(), 0);
}

#[test]
fn attach_wrong_length_handle_free_error_must_not_release_charge() {
    let bytes = build_llama();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let depot = QuarantineDepot::new(1).unwrap();
    let inner = Rc::new(RefCell::new(MockAccel::new(MockConfig::default())));
    let control = Rc::new(RefCell::new(BadFreeControl { bad_handle: None }));
    let charged = Rc::new(Cell::new(0u64));
    let mut session = Session::new(&model, opts()).unwrap();
    let result = session.attach_accelerator_with_quarantine_depot(
        Box::new(BadLenBackend {
            inner: inner.clone(),
            control,
        }),
        timeout_config(),
        Box::new(Ledger {
            charged: charged.clone(),
        }),
        &depot,
    );
    assert!(result.is_err(), "mismatched handle should fail attach");
    let live = inner.borrow().live_bytes();
    assert!(live > 0, "injected free failure left memory held");
    assert!(
        charged.get() >= live,
        "ledger charge {} was released while backend memory {} is still held",
        charged.get(),
        live
    );
}

#[derive(Default)]
struct ReviewControl {
    prepare_calls: u32,
    fail_prepare_at: u32,
    panic_free: bool,
    paged_handles: Vec<TensorHandle>,
    panic_paged_free: bool,
    backend_drops: u64,
}

struct ReviewBackend {
    inner: Rc<RefCell<MockAccel>>,
    control: Rc<RefCell<ReviewControl>>,
}

impl Drop for ReviewBackend {
    fn drop(&mut self) {
        self.control.borrow_mut().backend_drops += 1;
    }
}

impl AcceleratorBackend for ReviewBackend {
    fn capabilities(&self) -> Capabilities {
        self.inner.borrow().capabilities()
    }

    fn device_class(&self) -> DeviceClass {
        AcceleratorBackend::device_class(&*self.inner.borrow())
    }

    fn allocate(&mut self, request: BufferRequest) -> Result<TensorHandle, BackendError> {
        AcceleratorBackend::allocate(&mut *self.inner.borrow_mut(), request)
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        {
            let control = self.control.borrow();
            if control.panic_free
                || (control.panic_paged_free && control.paged_handles.contains(&handle))
            {
                panic!("A3f injected free panic");
            }
        }
        AcceleratorBackend::free(&mut *self.inner.borrow_mut(), handle)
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
        AcceleratorBackend::submit_graph(&mut *self.inner.borrow_mut(), graph, io, policy)
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        AcceleratorBackend::poll(&*self.inner.borrow(), fence)
    }

    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError> {
        AcceleratorBackend::wait(&mut *self.inner.borrow_mut(), fence, timeout)
    }

    fn release_fence(&mut self, fence: FenceId) -> Result<(), BackendError> {
        AcceleratorBackend::release_fence(&mut *self.inner.borrow_mut(), fence)
    }

    fn quarantine(&mut self) -> Result<(), BackendError> {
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
        {
            let mut control = self.control.borrow_mut();
            control.prepare_calls += 1;
            if control.fail_prepare_at != 0 && control.prepare_calls == control.fail_prepare_at {
                return Err(BackendError::Device("A3f injected prepare failure"));
            }
        }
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
        let handle = AcceleratorBackend::prepare_weight_region(
            &mut *self.inner.borrow_mut(),
            request,
            data,
        )?;
        self.control.borrow_mut().paged_handles.push(handle);
        Ok(handle)
    }
}

#[derive(Clone)]
struct ReviewMemStore {
    bytes: Rc<Vec<u8>>,
}

impl ShardStore for ReviewMemStore {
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

fn review_open_provider(bytes: &[u8], budget: u64, frame: u32) -> PagedWeights<'static> {
    PagedWeights::open(
        Box::new(ReviewMemStore {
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
fn attach_failure_cleanup_free_panic_quarantines_not_double_free() {
    let bytes = build_llama();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let depot = QuarantineDepot::new(1).unwrap();
    let control = Rc::new(RefCell::new(ReviewControl {
        fail_prepare_at: 2,
        panic_free: true,
        ..ReviewControl::default()
    }));
    let inner = Rc::new(RefCell::new(MockAccel::new(MockConfig::default())));
    let charged = Rc::new(Cell::new(0u64));
    let mut session = Session::new(&model, opts()).unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        session.attach_accelerator_with_quarantine_depot(
            Box::new(ReviewBackend {
                inner: inner.clone(),
                control: control.clone(),
            }),
            timeout_config(),
            Box::new(Ledger {
                charged: charged.clone(),
            }),
            &depot,
        )
    }));
    assert!(
        result.is_err(),
        "injected free panic during attach cleanup did not propagate"
    );
    assert_eq!(
        control.borrow().backend_drops,
        0,
        "attach cleanup dropped the backend instead of quarantining it"
    );
    assert_eq!(depot.occupied(), 1);
    assert!(charged.get() > 0);
    assert!(inner.borrow().live_bytes() > 0);
    assert!(!session.accelerator_attached());

    control.borrow_mut().panic_free = false;
    let report = depot.reclaim();
    assert_eq!((report.released, report.retained), (1, 0));
    assert_eq!(charged.get(), 0);
    assert_eq!(control.borrow().backend_drops, 1);
    assert_eq!(depot.occupied(), 0);
    assert_eq!(inner.borrow().live_bytes(), 0);
}

#[test]
fn paged_region_free_panic_on_drop_quarantines_and_reclaims() {
    let bytes = build_llama();
    let mut provider = review_open_provider(&bytes, 640, 512);
    let model = Model::load_paged(&mut provider).unwrap();
    let control = Rc::new(RefCell::new(ReviewControl::default()));
    let inner = Rc::new(RefCell::new(MockAccel::new(MockConfig::default())));
    let charged = Rc::new(Cell::new(0u64));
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
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator_with_policy(
            Box::new(ReviewBackend {
                inner: inner.clone(),
                control: control.clone(),
            }),
            timeout_config(),
            Box::new(Ledger {
                charged: charged.clone(),
            }),
            policy,
        )
        .unwrap();
    let depot = session.quarantine_depot().unwrap().clone();
    session
        .prefill_paged(&[1, 2, 3], &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    assert!(session.paged_accel_retained_regions() > 0);
    assert!(!control.borrow().paged_handles.is_empty());
    let held = charged.get();
    assert!(held > 0);
    assert!(inner.borrow().live_bytes() > 0);

    control.borrow_mut().panic_paged_free = true;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(session)));
    assert!(
        result.is_err(),
        "injected paged-region free panic did not propagate"
    );
    assert_eq!(
        control.borrow().backend_drops,
        0,
        "paged free-panic drop freed the backend instead of quarantining it"
    );
    assert_eq!(depot.occupied(), 1);
    assert!(
        charged.get() > 0,
        "held charges were released on a failed paged free"
    );
    assert!(
        charged.get() < held,
        "some freed handles released their charges"
    );

    control.borrow_mut().panic_paged_free = false;
    let report = depot.reclaim();
    assert_eq!((report.released, report.retained), (1, 0));
    assert_eq!(charged.get(), 0);
    assert_eq!(control.borrow().backend_drops, 1);
    assert_eq!(depot.occupied(), 0);
    assert_eq!(inner.borrow().live_bytes(), 0);
}
