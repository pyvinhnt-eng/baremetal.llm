//! Direct synchronous CPU execution through `backend-api`.
//!
//! [`CpuExecutor`] wraps any `compute::Backend` (notably `backend_scalar::Scalar`
//! and `backend_aarch64::Aarch64`) and forwards each operation with borrowed
//! host buffers and zero copies/allocation. It complements the graph contract
//! in [`crate::graph`] for the inference hot path, where building a
//! [`crate::graph::GraphOp`] graph and an `ExecutionReport` per operation would
//! allocate.
//!
//! # Counter semantics (logical ops)
//!
//! Counters count **logical operations executed through backend-api**, not
//! kernel invocations. Counted methods (`matmul`, `rmsnorm`, ...) record one
//! op per call. Callers that fan one logical operation out over a worker pool
//! record once at the dispatch site (the thread that calls `pool.run`/the
//! serial call) and call the kernel directly inside worker tasks via
//! [`CpuExecutor::kernel`]:
//!
//! ```ignore
//! exec.record(OpKind::Matmul);
//! let kernel = exec.kernel();
//! pool.run(tasks, &|i| { kernel.matmul(w, x, xq, tokens, r..r + n, slot); });
//! ```
//!
//! This keeps atomic counter updates on the dispatch thread only; worker tasks
//! never touch the counter cache line. Internal delegation inside a kernel
//! (for example `attention_head` composing `dot`/`softmax`/`axpy`, or `matmul`
//! calling `matvec` for one token) is not counted separately.

use core::fmt;
use core::ops::Range;
use core::sync::atomic::{AtomicU64, AtomicU8, Ordering};

use compute::{Activation, Backend, WeightMatrix};

use crate::capabilities::OpKind;
use crate::fallback::{FallbackCounts, FallbackReason};

/// Snapshot of per-op logical execution counts. One field per [`OpKind`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpCounts {
    pub matvec: u64,
    pub matmul: u64,
    pub quantize_row_q8_0: u64,
    pub quantize_row_q8_k: u64,
    pub rmsnorm: u64,
    pub softmax: u64,
    pub dot: u64,
    pub axpy: u64,
    pub silu_mul: u64,
    pub attention_head: u64,
    pub delta_net_step: u64,
    pub embedding: u64,
    pub rope: u64,
    pub kv_store: u64,
    pub conv_silu: u64,
    pub l2_norm: u64,
    pub gated_silu: u64,
    pub sigmoid_mul: u64,
}

impl OpCounts {
    /// Count for one operation kind.
    pub fn get(&self, op: OpKind) -> u64 {
        match op {
            OpKind::MatVec => self.matvec,
            OpKind::MatMul => self.matmul,
            OpKind::QuantizeRowQ8_0 => self.quantize_row_q8_0,
            OpKind::QuantizeRowQ8_K => self.quantize_row_q8_k,
            OpKind::RmsNorm => self.rmsnorm,
            OpKind::Softmax => self.softmax,
            OpKind::Dot => self.dot,
            OpKind::Axpy => self.axpy,
            OpKind::SiluMul => self.silu_mul,
            OpKind::AttentionHead => self.attention_head,
            OpKind::DeltaNetStep => self.delta_net_step,
            OpKind::Embedding => self.embedding,
            OpKind::Rope => self.rope,
            OpKind::KvStore => self.kv_store,
            OpKind::ConvSilu => self.conv_silu,
            OpKind::L2Norm => self.l2_norm,
            OpKind::GatedSilu => self.gated_silu,
            OpKind::SigmoidMul => self.sigmoid_mul,
        }
    }

    /// Sum of all counts, saturating on overflow.
    pub fn total(&self) -> u64 {
        OpKind::ALL
            .iter()
            .fold(0u64, |acc, &op| acc.saturating_add(self.get(op)))
    }
}

/// Shared, allocation-free per-op counters. Updates are relaxed `AtomicU64`
/// increments issued by the dispatch thread(s); [`CpuExecutor::kernel`] lets
/// pooled worker tasks run without updating counters.
#[derive(Default)]
pub struct OpCounters {
    counts: [AtomicU64; OpKind::COUNT],
    fallback_counts: [[AtomicU64; FallbackReason::COUNT]; OpKind::COUNT],
    /// Encoded index+1 of the most recent explicit fallback reason; 0 = none.
    last_fallback_reason: AtomicU8,
}

impl OpCounters {
    /// Zero-initialised counters.
    pub const fn new() -> Self {
        Self {
            counts: [const { AtomicU64::new(0) }; OpKind::COUNT],
            fallback_counts: [const { [const { AtomicU64::new(0) }; FallbackReason::COUNT] };
                OpKind::COUNT],
            last_fallback_reason: AtomicU8::new(0),
        }
    }

    /// Relaxed snapshot of all counters.
    pub fn snapshot(&self) -> OpCounts {
        OpCounts {
            matvec: self.load(OpKind::MatVec),
            matmul: self.load(OpKind::MatMul),
            quantize_row_q8_0: self.load(OpKind::QuantizeRowQ8_0),
            quantize_row_q8_k: self.load(OpKind::QuantizeRowQ8_K),
            rmsnorm: self.load(OpKind::RmsNorm),
            softmax: self.load(OpKind::Softmax),
            dot: self.load(OpKind::Dot),
            axpy: self.load(OpKind::Axpy),
            silu_mul: self.load(OpKind::SiluMul),
            attention_head: self.load(OpKind::AttentionHead),
            delta_net_step: self.load(OpKind::DeltaNetStep),
            embedding: self.load(OpKind::Embedding),
            rope: self.load(OpKind::Rope),
            kv_store: self.load(OpKind::KvStore),
            conv_silu: self.load(OpKind::ConvSilu),
            l2_norm: self.load(OpKind::L2Norm),
            gated_silu: self.load(OpKind::GatedSilu),
            sigmoid_mul: self.load(OpKind::SigmoidMul),
        }
    }

    /// Relaxed snapshot of explicit fallback counts (contract 12).
    pub fn fallback_snapshot(&self) -> FallbackCounts {
        let mut counts = [[0u64; FallbackReason::COUNT]; OpKind::COUNT];
        for op in OpKind::ALL {
            for reason in FallbackReason::ALL {
                counts[op.index()][reason.index()] =
                    self.fallback_counts[op.index()][reason.index()].load(Ordering::Relaxed);
            }
        }
        FallbackCounts { counts }
    }

    /// Zeroes all logical-op and fallback counters (relaxed stores).
    pub fn reset(&self) {
        for op in OpKind::ALL {
            self.counts[op.index()].store(0, Ordering::Relaxed);
        }
        self.reset_fallback();
    }

    /// Zeroes only the fallback counters.
    pub fn reset_fallback(&self) {
        for op in OpKind::ALL {
            for reason in FallbackReason::ALL {
                self.fallback_counts[op.index()][reason.index()].store(0, Ordering::Relaxed);
            }
        }
        self.last_fallback_reason.store(0, Ordering::Relaxed);
    }

    /// Most recent explicit fallback reason recorded since creation or the last
    /// fallback counter reset.
    pub fn last_fallback_reason(&self) -> Option<FallbackReason> {
        let encoded = self.last_fallback_reason.load(Ordering::Relaxed);
        if encoded == 0 {
            None
        } else {
            FallbackReason::ALL.get(usize::from(encoded) - 1).copied()
        }
    }

    fn load(&self, op: OpKind) -> u64 {
        self.counts[op.index()].load(Ordering::Relaxed)
    }

    pub(crate) fn record(&self, op: OpKind) {
        self.counts[op.index()].fetch_add(1, Ordering::Relaxed);
    }

    /// Records one explicit fallback for `op` with `reason` (contract 12).
    pub fn record_fallback(&self, op: OpKind, reason: FallbackReason) {
        self.fallback_counts[op.index()][reason.index()].fetch_add(1, Ordering::Relaxed);
        self.last_fallback_reason
            .store(reason.index() as u8 + 1, Ordering::Relaxed);
    }
}

impl fmt::Debug for OpCounters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpCounters")
            .field("counts", &self.snapshot())
            .finish()
    }
}

/// Synchronous CPU executor over a borrowed [`compute::Backend`].
///
/// Methods have the same signatures and panic-on-shape-mismatch contract as
/// `compute::Backend` (no duplicate validation, no copies, no allocation); each
/// counted method increments the matching [`OpCounters`] entry once and then
/// forwards the exact arguments. `B` may be `dyn Backend`.
pub struct CpuExecutor<'a, B: Backend + ?Sized> {
    backend: &'a B,
    counters: &'a OpCounters,
}

impl<B: Backend + ?Sized> fmt::Debug for CpuExecutor<'_, B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CpuExecutor")
            .field("backend", &self.backend.name())
            .field("counters", &self.counters)
            .finish()
    }
}

impl<'a, B: Backend + ?Sized> CpuExecutor<'a, B> {
    /// Wraps `backend`, recording logical ops into `counters`.
    pub const fn new(backend: &'a B, counters: &'a OpCounters) -> Self {
        Self { backend, counters }
    }

    /// The counter set this executor records into.
    pub const fn counters(&self) -> &'a OpCounters {
        self.counters
    }

    /// Direct, uncounted access to the wrapped backend for pooled worker
    /// tasks; the dispatch site must call [`CpuExecutor::record`] once per
    /// logical op.
    pub const fn kernel(&self) -> &'a B {
        self.backend
    }

    /// Records one logical execution of `op` without running a kernel.
    pub fn record(&self, op: OpKind) {
        self.counters.record(op);
    }

    /// Counted `compute::Backend::matvec`.
    #[inline]
    pub fn matvec(
        &self,
        w: &WeightMatrix<'_>,
        x: &Activation<'_>,
        rows: Range<usize>,
        out: &mut [f32],
    ) {
        self.record(OpKind::MatVec);
        self.backend.matvec(w, x, rows, out);
    }

    /// Counted `compute::Backend::matmul`.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn matmul(
        &self,
        w: &WeightMatrix<'_>,
        x: &[f32],
        xq: Option<&[u8]>,
        xq_k: Option<&[u8]>,
        tokens: usize,
        rows: Range<usize>,
        out: &mut [f32],
    ) {
        self.record(OpKind::MatMul);
        self.backend.matmul(w, x, xq, xq_k, tokens, rows, out);
    }

    /// Counted `compute::Backend::quantize_row_q8_0`.
    #[inline]
    pub fn quantize_row_q8_0(&self, x: &[f32], out: &mut [u8]) {
        self.record(OpKind::QuantizeRowQ8_0);
        self.backend.quantize_row_q8_0(x, out);
    }

    /// Counted `compute::Backend::quantize_row_q8_k`.
    #[inline]
    pub fn quantize_row_q8_k(&self, x: &[f32], out: &mut [u8]) {
        self.record(OpKind::QuantizeRowQ8_K);
        self.backend.quantize_row_q8_k(x, out);
    }

    /// Counted `compute::Backend::rmsnorm`.
    #[inline]
    pub fn rmsnorm(&self, out: &mut [f32], x: &[f32], weight: &[f32], eps: f32) {
        self.record(OpKind::RmsNorm);
        self.backend.rmsnorm(out, x, weight, eps);
    }

    /// Counted `compute::Backend::softmax`.
    #[inline]
    pub fn softmax(&self, x: &mut [f32]) {
        self.record(OpKind::Softmax);
        self.backend.softmax(x);
    }

    /// Counted `compute::Backend::dot`.
    #[inline]
    pub fn dot(&self, a: &[f32], b: &[f32]) -> f32 {
        self.record(OpKind::Dot);
        self.backend.dot(a, b)
    }

    /// Counted `compute::Backend::axpy`.
    #[inline]
    pub fn axpy(&self, a: f32, x: &[f32], y: &mut [f32]) {
        self.record(OpKind::Axpy);
        self.backend.axpy(a, x, y);
    }

    /// Counted `compute::Backend::silu_mul`.
    #[inline]
    pub fn silu_mul(&self, gate: &mut [f32], up: &[f32]) {
        self.record(OpKind::SiluMul);
        self.backend.silu_mul(gate, up);
    }

    /// Counted `compute::Backend::attention_head`.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn attention_head(
        &self,
        q: &[f32],
        k: &[f32],
        v: &[f32],
        kv_len: usize,
        head_dim: usize,
        scale: f32,
        scores: &mut [f32],
        out: &mut [f32],
    ) {
        self.record(OpKind::AttentionHead);
        self.backend
            .attention_head(q, k, v, kv_len, head_dim, scale, scores, out);
    }

    /// Counted `compute::Backend::attention_head_f16` (F16 KV cache).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn attention_head_f16(
        &self,
        q: &[f32],
        k: &[u16],
        v: &[u16],
        kv_len: usize,
        head_dim: usize,
        scale: f32,
        scores: &mut [f32],
        out: &mut [f32],
    ) {
        self.record(OpKind::AttentionHead);
        self.backend
            .attention_head_f16(q, k, v, kv_len, head_dim, scale, scores, out);
    }

    /// Counted `compute::Backend::attention_head_q8` (Q8_0 KV cache).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn attention_head_q8(
        &self,
        q: &[f32],
        k: &[u8],
        v: &[u8],
        kv_len: usize,
        head_dim: usize,
        scale: f32,
        scores: &mut [f32],
        out: &mut [f32],
    ) {
        self.record(OpKind::AttentionHead);
        self.backend
            .attention_head_q8(q, k, v, kv_len, head_dim, scale, scores, out);
    }

    /// Records one logical embedding-row dequantisation (direct CPU op).
    #[inline]
    pub fn embedding(&self) {
        self.record(OpKind::Embedding);
    }

    /// Records one logical RoPE application (direct CPU op).
    #[inline]
    pub fn rope(&self) {
        self.record(OpKind::Rope);
    }

    /// Records one logical KV-cache row store/conversion (direct CPU op).
    #[inline]
    pub fn kv_store(&self) {
        self.record(OpKind::KvStore);
    }

    /// Records one logical causal-conv + SiLU operation (direct CPU op).
    #[inline]
    pub fn conv_silu(&self) {
        self.record(OpKind::ConvSilu);
    }

    /// Records one logical per-group L2 normalisation (direct CPU op).
    #[inline]
    pub fn l2_norm(&self) {
        self.record(OpKind::L2Norm);
    }

    /// Records one logical gated RMSNorm post-multiply (direct CPU op).
    #[inline]
    pub fn gated_silu(&self) {
        self.record(OpKind::GatedSilu);
    }

    /// Records one logical attention sigmoid gate multiply (direct CPU op).
    #[inline]
    pub fn sigmoid_mul(&self) {
        self.record(OpKind::SigmoidMul);
    }

    /// Counted `compute::Backend::delta_net_step`.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn delta_net_step(
        &self,
        state: &mut [f32],
        q: &[f32],
        k: &[f32],
        v: &[f32],
        beta: f32,
        gate: f32,
        delta: &mut [f32],
        out: &mut [f32],
    ) {
        self.record(OpKind::DeltaNetStep);
        self.backend
            .delta_net_step(state, q, k, v, beta, gate, delta, out);
    }
}
