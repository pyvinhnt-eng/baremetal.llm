//! Opt-in `TQ1_0` x `Q8_K` offload of rotated Qwen3.5 projections.

#[path = "support/tq1_fixture.rs"]
mod tq1_fixture;

use std::cell::RefCell;
use std::rc::Rc;

use backend_api::{
    AcceleratorBackend, BackendError, BufferRequest, Capabilities, DType, DeviceClass,
    ExecutionReport, FallbackPolicy, FenceId, FenceState, GraphIo, OpDisposition, OpGraph, OpKind,
    Submission, TensorHandle, Timeout, Tq1Q8KMatmul, Tq1Q8KWeight, WeightRequest,
};
use backend_scalar::Scalar;
use inference_core::memory::BackendMemory;
use inference_core::{
    AcceleratorConfig, InferenceError, KvType, Model, NoHook, Session, SessionOptions,
};
use model_format::{Gguf, Limits};
use platform_api::InlinePool;
use tq1_fixture::{Tq1Fixture, VOCAB};

const ROTATED: Tq1Fixture = Tq1Fixture {
    rotated: true,
    split: false,
    f32_output: false,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    None,
    /// The backend refuses the submission.
    Submit,
    /// The fence fails.
    Fence,
    /// The fence never completes within the wait budget.
    Timeout,
    /// The report admits a fallback.
    Report,
    /// Mutation: the backend rotates the already-rotated activations again.
    RotateAgain,
}

#[derive(Debug, Default)]
struct Log {
    allocations: u32,
    tq1_prepares: u32,
    tq1_submits: u32,
    dense_calls: u32,
    live: u32,
}

/// Test backend whose ternary kernel is written from the decoded trits, not
/// from any engine kernel.
struct Tq1Mock {
    declares: bool,
    fault: Fault,
    buffers: Vec<Option<Vec<u8>>>,
    failed: Vec<u32>,
    next_fence: u32,
    log: Rc<RefCell<Log>>,
}

impl Tq1Mock {
    fn new(declares: bool, fault: Fault) -> (Self, Rc<RefCell<Log>>) {
        let log = Rc::new(RefCell::new(Log::default()));
        let mock = Self {
            declares,
            fault,
            buffers: Vec::new(),
            failed: Vec::new(),
            next_fence: 0,
            log: log.clone(),
        };
        (mock, log)
    }

    fn insert(&mut self, data: Vec<u8>) -> TensorHandle {
        let len = data.len() as u64;
        self.buffers.push(Some(data));
        self.log.borrow_mut().live += 1;
        TensorHandle {
            slot: self.buffers.len() as u32 - 1,
            generation: 1,
            len_bytes: len,
            alignment: backend_api::Alignment::BYTE,
        }
    }

    fn data(&self, h: TensorHandle) -> &[u8] {
        self.buffers[h.slot as usize].as_ref().expect("live handle")
    }
}

fn kernel(w: &[u8], x: &[u8]) -> f32 {
    let mut acc = 0.0f32;
    for (wb, xb) in w.chunks_exact(54).zip(x.chunks_exact(292)) {
        let sum: i32 = compute::tq1_0_trits(wb)
            .iter()
            .zip(&xb[4..260])
            .map(|(&t, &q)| i32::from(t) * i32::from(q as i8))
            .sum();
        let dx = f32::from_le_bytes(xb[..4].try_into().unwrap());
        let dw = compute::f16::f16_to_f32(u16::from_le_bytes([wb[52], wb[53]]));
        acc += sum as f32 * (dw * dx);
    }
    acc
}

/// Dequantizes, applies the block-4 Hadamard once more and requantizes.
fn rotate_again(x: &[u8], cols: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for row in x.chunks_exact(cols / 256 * 292) {
        let mut values = Vec::new();
        for block in row.chunks_exact(292) {
            let d = f32::from_le_bytes(block[..4].try_into().unwrap());
            values.extend(block[4..260].iter().map(|&q| f32::from(q as i8) * d));
        }
        for v in values.chunks_exact_mut(4) {
            let [a, b, c, d] = [v[0], v[1], v[2], v[3]];
            v.copy_from_slice(&[a + b + c + d, a - b + c - d, a + b - c - d, a - b - c + d]);
            v.iter_mut().for_each(|x| *x *= 0.5);
        }
        let mut q = vec![0u8; cols / 256 * 292];
        compute::Backend::quantize_row_q8_k(&Scalar, &values, &mut q);
        out.extend(q);
    }
    out
}

impl AcceleratorBackend for Tq1Mock {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            ops: OpKind::MatMul.bit(),
            weight_dtypes: DType::F32.bit() | DType::Q8_0.bit(),
            activation_dtypes: DType::F32.bit(),
            q8_0_f32_activation: true,
            supports_device_buffers: true,
            ..Capabilities::cpu_reference("tq1-mock", 1 << 30, u32::MAX)
        }
    }

    fn device_class(&self) -> DeviceClass {
        DeviceClass::Gpu
    }

    fn allocate(&mut self, request: BufferRequest) -> Result<TensorHandle, BackendError> {
        self.log.borrow_mut().allocations += 1;
        Ok(self.insert(vec![0; request.len_bytes as usize]))
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        self.buffers[handle.slot as usize]
            .take()
            .ok_or(BackendError::InvalidArgument("double free"))?;
        self.log.borrow_mut().live -= 1;
        Ok(())
    }

    fn write(&mut self, h: TensorHandle, offset: u64, src: &[u8]) -> Result<(), BackendError> {
        let at = offset as usize;
        self.buffers[h.slot as usize].as_mut().expect("live handle")[at..at + src.len()]
            .copy_from_slice(src);
        Ok(())
    }

    fn read(&self, h: TensorHandle, offset: u64, dst: &mut [u8]) -> Result<(), BackendError> {
        let at = offset as usize;
        dst.copy_from_slice(&self.data(h)[at..at + dst.len()]);
        Ok(())
    }

    fn submit_graph(
        &mut self,
        _: &OpGraph<'_>,
        _: &mut dyn GraphIo,
        _: FallbackPolicy,
    ) -> Result<Submission, BackendError> {
        self.log.borrow_mut().dense_calls += 1;
        Err(BackendError::UnsupportedCapability("dense work refused"))
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        if self.fault == Fault::Timeout {
            return Ok(FenceState::Pending);
        }
        Ok(if self.failed.contains(&fence.0) {
            FenceState::Failed(BackendError::Device("injected fence failure"))
        } else {
            FenceState::Complete
        })
    }

    fn wait(&mut self, fence: FenceId, _: Timeout) -> Result<(), BackendError> {
        if self.fault == Fault::Timeout {
            return Err(BackendError::Timeout {
                fence,
                waited_ticks: 0,
            });
        }
        if self.failed.contains(&fence.0) {
            return Err(BackendError::Device("injected fence failure"));
        }
        Ok(())
    }

    fn prepare_weight(
        &mut self,
        _: &WeightRequest,
        _: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        self.log.borrow_mut().dense_calls += 1;
        Err(BackendError::UnsupportedCapability("dense work refused"))
    }

    fn tq1_q8_k(&self) -> bool {
        self.declares
    }

    fn tq1_q8_k_weight_bytes(&self, request: &Tq1Q8KWeight) -> Result<u64, BackendError> {
        request.validate_for(&self.capabilities())?;
        Ok(request.source_len_bytes)
    }

    fn prepare_tq1_q8_k_weight(
        &mut self,
        request: &Tq1Q8KWeight,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        assert_eq!(data.len() as u64, request.source_len_bytes);
        self.log.borrow_mut().tq1_prepares += 1;
        Ok(self.insert(data.to_vec()))
    }

    fn submit_tq1_q8_k(&mut self, op: &Tq1Q8KMatmul<'_>) -> Result<Submission, BackendError> {
        self.log.borrow_mut().tq1_submits += 1;
        if self.fault == Fault::Submit {
            return Err(BackendError::Device("injected submit failure"));
        }
        op.validate()?;
        let x = if self.fault == Fault::RotateAgain {
            rotate_again(op.activations, op.cols as usize)
        } else {
            op.activations.to_vec()
        };
        let row_bytes = op.cols as usize / 256 * 54;
        let mut out = Vec::new();
        for row in x.chunks_exact(op.cols as usize / 256 * 292) {
            for w in self.data(op.weight).chunks_exact(row_bytes) {
                out.extend(kernel(w, row).to_le_bytes());
            }
        }
        self.write(op.out, 0, &out)?;
        self.next_fence += 1;
        if self.fault == Fault::Fence {
            self.failed.push(self.next_fence);
        }
        let fell_back = u32::from(self.fault == Fault::Report);
        Ok(Submission {
            fence: FenceId(self.next_fence),
            report: ExecutionReport {
                backend_ops: 1 - fell_back,
                fallback_ops: fell_back,
                numerical_change: false,
                dispositions: vec![OpDisposition::Backend],
            },
        })
    }
}

#[derive(Debug)]
struct Budget {
    limit: u64,
    live: Rc<RefCell<u64>>,
}

impl BackendMemory for Budget {
    fn admit_and_charge(&mut self, bytes: u64) -> bool {
        let mut live = self.live.borrow_mut();
        if *live + bytes > self.limit {
            return false;
        }
        *live += bytes;
        true
    }
    fn release(&mut self, bytes: u64) {
        *self.live.borrow_mut() -= bytes;
    }
}

fn budget(limit: u64) -> (Box<Budget>, Rc<RefCell<u64>>) {
    let live = Rc::new(RefCell::new(0));
    let memory = Budget {
        limit,
        live: live.clone(),
    };
    (Box::new(memory), live)
}

fn opts() -> SessionOptions {
    SessionOptions {
        context_len: tq1_fixture::MAX_SEQ,
        max_bytes: u64::MAX,
        kv_type: KvType::F32,
    }
}

/// Every opt-in the engine has, with exact fallback only.
fn config() -> AcceleratorConfig {
    AcceleratorConfig {
        allow_f32_matmul: true,
        allow_q8_0_f32_matmul: true,
        allow_numeric_change: true,
        allow_tq1_q8_k: true,
        fallback: FallbackPolicy::PER_OP_EXACT,
        ..AcceleratorConfig::default()
    }
}

fn prompt() -> Vec<u32> {
    (0..19).map(|i| (i * 7 + 3) % VOCAB as u32).collect()
}

/// Logits bits after a two-chunk prefill and four decodes.
fn run(session: &mut Session<'_, '_>) -> Result<Vec<u32>, InferenceError> {
    let mut out = Vec::new();
    session.prefill(&prompt(), &Scalar, &InlinePool, &mut NoHook)?;
    out.extend(session.logits().iter().map(|v| v.to_bits()));
    for token in [5u32, 11, 2, 30] {
        session.decode(token, &Scalar, &InlinePool, &mut NoHook)?;
        out.extend(session.logits().iter().map(|v| v.to_bits()));
    }
    Ok(out)
}

fn with_model<R>(fixture: Tq1Fixture, f: impl FnOnce(&Model<'_>) -> R) -> R {
    let bytes = fixture.build();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    f(&Model::load(&gguf).unwrap())
}

fn cpu(model: &Model<'_>) -> Vec<u32> {
    run(&mut Session::new(model, opts()).unwrap()).unwrap()
}

fn fallbacks(session: &Session<'_, '_>) -> u64 {
    session.fallback_counts().total()
}

#[test]
fn offloaded_rotated_projections_are_bit_identical_to_the_cpu() {
    for split in [false, true] {
        let fixture = Tq1Fixture { split, ..ROTATED };
        let unrotated = with_model(
            Tq1Fixture {
                rotated: false,
                ..fixture
            },
            cpu,
        );
        with_model(fixture, |model| {
            let expected = cpu(model);
            assert_ne!(expected, unrotated, "the rotation must matter");
            let (mock, log) = Tq1Mock::new(true, Fault::None);
            let (memory, live) = budget(u64::MAX);
            let mut session = Session::new(model, opts()).unwrap();
            let report = session
                .attach_accelerator(Box::new(mock), config(), memory)
                .unwrap();
            assert!(report.prepared_weights > 0);
            assert_eq!(run(&mut session).unwrap(), expected, "split={split}");
            let routed = session.backend_execution_report();
            assert_eq!(
                routed.matmul_ops_per_backend[1],
                u64::from(log.borrow().tq1_submits),
                "{routed:?}"
            );
            assert!(log.borrow().tq1_submits > 0);
            assert_eq!(log.borrow().dense_calls, 0);
            assert_eq!(fallbacks(&session), 0);
            session.detach_accelerator().unwrap();
            assert_eq!(*live.borrow(), 0);
            assert_eq!(log.borrow().live, 0);
        });
    }
}

#[test]
fn rotating_a_second_time_is_detected() {
    with_model(ROTATED, |model| {
        let (mock, log) = Tq1Mock::new(true, Fault::RotateAgain);
        let (memory, _) = budget(u64::MAX);
        let mut session = Session::new(model, opts()).unwrap();
        session
            .attach_accelerator(Box::new(mock), config(), memory)
            .unwrap();
        assert_ne!(run(&mut session).unwrap(), cpu(model));
        assert!(log.borrow().tq1_submits > 0);
    });
}

#[test]
fn other_rows_of_a_rotated_model_stay_on_the_cpu() {
    let fixture = Tq1Fixture {
        f32_output: true,
        ..ROTATED
    };
    with_model(fixture, |model| {
        let (mock, log) = Tq1Mock::new(true, Fault::None);
        let (memory, _) = budget(u64::MAX);
        let mut session = Session::new(model, opts()).unwrap();
        session
            .attach_accelerator(Box::new(mock), config(), memory)
            .unwrap();
        assert_eq!(run(&mut session).unwrap(), cpu(model));
        assert!(log.borrow().tq1_submits > 0);
        assert_eq!(log.borrow().dense_calls, 0, "the F32 head stays on the CPU");
    });
}

#[test]
fn nothing_is_submitted_without_both_the_opt_in_and_the_declaration() {
    with_model(ROTATED, |model| {
        let expected = cpu(model);
        let defaults = AcceleratorConfig::default();
        assert!(!defaults.allow_tq1_q8_k);
        let no_opt_in = AcceleratorConfig {
            allow_tq1_q8_k: false,
            ..config()
        };
        for (declares, config) in [(true, defaults), (true, no_opt_in), (false, config())] {
            let (mock, log) = Tq1Mock::new(declares, Fault::None);
            let (memory, live) = budget(u64::MAX);
            let mut session = Session::new(model, opts()).unwrap();
            let report = session
                .attach_accelerator(Box::new(mock), config, memory)
                .unwrap();
            assert_eq!(report.prepared_weights, 0);
            assert_eq!(run(&mut session).unwrap(), expected);
            let log = log.borrow();
            assert_eq!(
                (log.tq1_submits, log.tq1_prepares, log.dense_calls),
                (0, 0, 0)
            );
            assert_eq!((log.allocations, *live.borrow()), (0, 0));
        }
    });
}

#[test]
fn injected_failures_fall_back_to_identical_bits_and_are_counted() {
    with_model(ROTATED, |model| {
        let expected = cpu(model);
        for fault in [Fault::Submit, Fault::Fence, Fault::Report, Fault::Timeout] {
            let (mock, log) = Tq1Mock::new(true, fault);
            let (memory, _) = budget(u64::MAX);
            let mut session = Session::new(model, opts()).unwrap();
            session
                .attach_accelerator(Box::new(mock), config(), memory)
                .unwrap();
            assert_eq!(run(&mut session).unwrap(), expected, "{fault:?}");
            assert!(log.borrow().tq1_submits > 0, "{fault:?}");
            assert!(fallbacks(&session) > 0, "{fault:?}");

            // Without a fallback policy the failure is a typed error.
            let (mock, _) = Tq1Mock::new(true, fault);
            let (memory, _) = budget(u64::MAX);
            let mut session = Session::new(model, opts()).unwrap();
            let strict = AcceleratorConfig {
                fallback: FallbackPolicy::DISABLED,
                ..config()
            };
            session
                .attach_accelerator(Box::new(mock), strict, memory)
                .unwrap();
            let error = run(&mut session).unwrap_err();
            assert!(error.is_accelerator_failure(), "{fault:?}: {error:?}");
        }
    });
}

#[test]
fn copied_weights_are_charged_and_refused_before_any_allocation() {
    with_model(ROTATED, |model| {
        let (mock, _) = Tq1Mock::new(true, Fault::None);
        let plan = Session::plan_with_accelerator(model, &opts(), &mock, &config()).unwrap();
        let plan = plan.accelerator();
        // Every TQ1_0 projection is copied: 54 bytes per 256 weights.
        let weights = plan.prepared_weight_bytes();
        assert!(weights > 0 && weights.is_multiple_of(54));
        let total = plan.total_bytes();

        // One byte short of the whole set: far more than the first weight.
        for limit in [weights, total - 1] {
            let (mock, log) = Tq1Mock::new(true, Fault::None);
            let (memory, live) = budget(limit);
            let mut session = Session::new(model, opts()).unwrap();
            let error = session
                .attach_accelerator(Box::new(mock), config(), memory)
                .unwrap_err();
            assert_eq!(
                error,
                InferenceError::OutOfMemoryBudget { requested: total }
            );
            let log = log.borrow();
            assert_eq!(
                (log.allocations, log.tq1_prepares, *live.borrow()),
                (0, 0, 0)
            );
            assert_eq!(run(&mut session).unwrap(), cpu(model));
        }

        let (mock, _) = Tq1Mock::new(true, Fault::None);
        let (memory, live) = budget(total);
        let mut session = Session::new(model, opts()).unwrap();
        let report = session
            .attach_accelerator(Box::new(mock), config(), memory)
            .unwrap();
        assert_eq!(report.prepared_weight_bytes, weights);
        assert_eq!((*live.borrow(), report.total_charged_bytes), (total, total));
    });
}

struct MemShard(Vec<u8>);

impl paged_weights::ShardStore for MemShard {
    fn shard_count(&self) -> u32 {
        1
    }
    fn size(&mut self, _: u32) -> Result<u64, storage_api::StorageError> {
        Ok(self.0.len() as u64)
    }
    fn read_exact_at(
        &mut self,
        _: u32,
        offset: u64,
        buf: &mut [u8],
    ) -> Result<(), storage_api::StorageError> {
        let at = offset as usize;
        let data = self
            .0
            .get(at..at + buf.len())
            .ok_or(storage_api::StorageError::Corrupt(
                paged_weights::SHORT_READ,
            ))?;
        buf.copy_from_slice(data);
        Ok(())
    }
}

#[test]
fn paged_rotated_models_stay_on_the_cpu() {
    let expected = with_model(ROTATED, cpu);
    let mut provider = paged_weights::PagedWeights::open(
        Box::new(MemShard(ROTATED.build())),
        paged_weights::CacheConfig {
            budget_bytes: 8 << 20,
            max_frame_bytes: 1 << 20,
        },
        &paged_weights::HeaderLimits::default(),
    )
    .unwrap();
    let model = Model::load_paged(&mut provider).unwrap();
    let (mock, log) = Tq1Mock::new(true, Fault::None);
    let (memory, _) = budget(u64::MAX);
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(Box::new(mock), config(), memory)
        .unwrap();
    session
        .prefill_paged(&prompt(), &Scalar, &InlinePool, &mut NoHook, &mut provider)
        .unwrap();
    let mut out: Vec<u32> = session.logits().iter().map(|v| v.to_bits()).collect();
    for token in [5u32, 11, 2, 30] {
        session
            .decode_paged(token, &Scalar, &InlinePool, &mut NoHook, &mut provider)
            .unwrap();
        out.extend(session.logits().iter().map(|v| v.to_bits()));
    }
    assert_eq!(out, expected);
    let log = log.borrow();
    assert_eq!(
        (log.tq1_submits, log.tq1_prepares, log.dense_calls),
        (0, 0, 0)
    );
}
