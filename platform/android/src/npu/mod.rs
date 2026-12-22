//! OpenUnifiedNPU adapter seam for the Android app (Phase 20 Wave 4,
//! Workstream U).
//!
//! This module is pure host-testable Rust: a narrow accelerator trait for the
//! one operation in the first integration slice (`MatMulI8I32`), the exact
//! `Q8_0`-via-i8-blocks matvec built on it, explicit fallback accounting, and
//! a `npu`-feature-gated dlopen binding. Nothing here is wired into inference
//! execution yet; the Android engine does not call this module.
//!
//! Contract 11: no Android/NPU dependency is added to `kernel/`,
//! `platform/alioth`, `platform/qemu-virt` or any `no_std` crate. The real
//! dlopen binding is compiled only with `--features npu`, opens
//! `libcdsprpc.so` and `libounpu.so` at run time (no cargo dependency on the
//! private OpenUnifiedNPU repository), and is never executed on the host.

use std::fmt;
use std::ops::Range;

use backend_api::{BackendError, FenceId, FenceState, Timeout};
use compute::{Activation, Backend, GgmlType, WeightMatrix, Q8_0_BLOCK_BYTES, QK};

#[cfg(feature = "npu")]
pub mod ounpu_ffi;

#[cfg(test)]
mod mock_backend;
#[cfg(test)]
mod tests;

/// Capability answer for the `MatMulI8I32` accelerator contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct I8MatMulCapabilities {
    pub supports_matmul_i8_i32: bool,
    pub max_m: u32,
    pub max_k: u32,
    pub max_n: u32,
    pub max_tensor_bytes: u64,
    pub asynchronous: bool,
}

impl I8MatMulCapabilities {
    /// A backend that does not offer `MatMulI8I32`.
    pub const UNSUPPORTED: Self = Self {
        supports_matmul_i8_i32: false,
        max_m: 0,
        max_k: 0,
        max_n: 0,
        max_tensor_bytes: 0,
        asynchronous: false,
    };
}

/// Narrow accelerator interface needed by the first offload slice.
///
/// `submit_matmul_i8_i32` has the OpenUnifiedNPU C ABI `MATMUL_I8_I32`
/// semantics: `C[m,n] (i32) = A[m,k] (i8) * B[k,n] (i8)`, row-major, wrapping
/// i32 accumulation. Completion follows the `backend-api` fence contract:
/// `submit` either returns a fence or an error before acceptance; `poll` is
/// non-blocking; `wait` is bounded by `timeout.max_ticks` and leaves a pending
/// fence pending on `Timeout`; `read_output` is legal only after completion.
pub trait I8MatMulBackend {
    fn capabilities(&self) -> I8MatMulCapabilities;
    fn submit_matmul_i8_i32(
        &mut self,
        m: u32,
        k: u32,
        n: u32,
        a: &[i8],
        b: &[i8],
    ) -> Result<FenceId, BackendError>;
    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError>;
    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError>;
    fn read_output(&self, fence: FenceId, out: &mut [i32]) -> Result<(), BackendError>;
    fn release(&mut self, fence: FenceId) -> Result<(), BackendError>;
}

/// Why a logical operation was executed by the explicit CPU fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallbackReason {
    /// The backend declared `MatMulI8I32` unsupported or returned an
    /// unsupported-capability/op error.
    Unsupported,
    /// The request exceeded a declared capability limit (dimension or buffer
    /// size).
    CapabilityGap,
    /// A fence did not complete within the adapter's bounded wait.
    Timeout { waited_ticks: u64 },
    /// The backend failed before or during the operation (device error,
    /// poisoned state, invalid output, transport error, ...).
    BackendFailed(BackendError),
}

impl FallbackReason {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unsupported => "unsupported",
            Self::CapabilityGap => "capability_gap",
            Self::Timeout { .. } => "timeout",
            Self::BackendFailed(_) => "backend_error",
        }
    }
}

impl fmt::Display for FallbackReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => f.write_str("unsupported"),
            Self::CapabilityGap => f.write_str("capability_gap"),
            Self::Timeout { waited_ticks } => write!(f, "timeout (waited {waited_ticks} ticks)"),
            Self::BackendFailed(err) => write!(f, "backend_error: {err}"),
        }
    }
}

/// Per-logical-operation adapter counters, including explicit fallback counts
/// and the last fallback reason (Phase 20 contract 12: a fallback is never
/// silent).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AdapterCounters {
    /// Validated logical operations attempted through the adapter.
    pub total_ops: u64,
    /// Logical operations completed on the accelerator.
    pub backend_ops: u64,
    /// Logical operations completed by the explicit CPU fallback.
    pub fallback_ops: u64,
    pub fallback_unsupported: u64,
    pub fallback_capability_gap: u64,
    pub fallback_timeout: u64,
    pub fallback_backend_error: u64,
    /// Per-block `MatMulI8I32` submissions made to the accelerator (N blocks
    /// per Q8_0 matvec, including submissions that later failed or timed out).
    pub accelerator_block_calls: u64,
    /// Reason of the most recent fallback, if any.
    pub last_fallback: Option<FallbackReason>,
}

impl AdapterCounters {
    fn record_backend(&mut self) {
        self.total_ops += 1;
        self.backend_ops += 1;
    }

    fn record_fallback(&mut self, reason: FallbackReason) {
        self.total_ops += 1;
        self.fallback_ops += 1;
        match reason {
            FallbackReason::Unsupported => self.fallback_unsupported += 1,
            FallbackReason::CapabilityGap => self.fallback_capability_gap += 1,
            FallbackReason::Timeout { .. } => self.fallback_timeout += 1,
            FallbackReason::BackendFailed(_) => self.fallback_backend_error += 1,
        }
        self.last_fallback = Some(reason);
    }
}

/// Adapter execution policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdapterConfig {
    /// Bounded wait for one accelerator submission. The real dlopen binding is
    /// synchronous (its fence is already complete), so this only bounds the
    /// asynchronous/mock path.
    pub wait_timeout: Timeout,
    /// Whether an accelerator failure/timeout/unsupported answer may fall
    /// back to the CPU. The fallback is always counted and reported; when
    /// disabled the adapter returns `FallbackDisabled` instead.
    pub allow_cpu_fallback: bool,
}

impl Default for AdapterConfig {
    fn default() -> Self {
        Self {
            wait_timeout: Timeout::ticks(1_000),
            allow_cpu_fallback: true,
        }
    }
}

/// Which implementation produced the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionSite {
    Accelerator,
    CpuFallback,
}

/// Outcome of one logical Q8_0 matvec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatVecOutcome {
    pub site: ExecutionSite,
    pub fallback: Option<FallbackReason>,
}

impl MatVecOutcome {
    pub const ACCELERATOR: Self = Self {
        site: ExecutionSite::Accelerator,
        fallback: None,
    };

    pub const fn fallback(reason: FallbackReason) -> Self {
        Self {
            site: ExecutionSite::CpuFallback,
            fallback: Some(reason),
        }
    }
}

/// Adapter errors before any fallback policy decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdapterError {
    /// Invalid call/shape/weight type; no operation was attempted.
    InvalidArgument(String),
    /// The accelerator failed, the fallback would have been used, and
    /// `AdapterConfig::allow_cpu_fallback` is false.
    FallbackDisabled(FallbackReason),
}

impl fmt::Display for AdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(msg) => write!(f, "invalid argument: {msg}"),
            Self::FallbackDisabled(reason) => {
                write!(f, "CPU fallback disabled after accelerator {reason}")
            }
        }
    }
}

impl std::error::Error for AdapterError {}

fn classify_backend_error(err: BackendError) -> FallbackReason {
    match err {
        BackendError::UnsupportedOp { .. }
        | BackendError::UnsupportedDType(_)
        | BackendError::UnsupportedCapability(_) => FallbackReason::Unsupported,
        BackendError::ExceedsLimit { .. } => FallbackReason::CapabilityGap,
        BackendError::Timeout { waited_ticks, .. } => FallbackReason::Timeout { waited_ticks },
        other => FallbackReason::BackendFailed(other),
    }
}

/// Exact `Q8_0` matvec using `MatMulI8I32` with `K = 32` per 32-value block.
///
/// For each GGML `Q8_0` block `b` of a weight row `r` and activation block
/// `b`, the accelerator computes the exact integer dot
/// `sum_i qw[r,b,i] * qx[b,i]` as one `MatMulI8I32(1, 32, n)` submission: `A`
/// is the activation block's 32 quants, `B[i, r] = qw[r, b, i]`, `C[r]` is
/// the i32 block sum. The CPU keeps the binary16 scales and applies
/// `s += (block_sum as f32) * (d_w * d_x)` in increasing block order, exactly
/// the expression in `backend_scalar::dot_block_q8_0`, so the result is
/// bit-identical to `backend_scalar::Scalar::matvec` for Q8_0 weights.
///
/// Any accelerator error/timeout/unsupported answer executes the same
/// `backend_scalar` matvec on the CPU, is returned in the outcome and is
/// counted in `counters` with its reason.
#[allow(clippy::too_many_arguments)]
pub fn q8_0_matvec(
    backend: &mut dyn I8MatMulBackend,
    config: &AdapterConfig,
    counters: &mut AdapterCounters,
    weight: &WeightMatrix<'_>,
    x: &[f32],
    xq: &[u8],
    rows: Range<usize>,
    out: &mut [f32],
) -> Result<MatVecOutcome, AdapterError> {
    if weight.ty() != GgmlType::Q8_0 {
        return Err(AdapterError::InvalidArgument(format!(
            "q8_0_matvec requires Q8_0 weights, got {}",
            weight.ty().name()
        )));
    }
    if rows.start >= rows.end || rows.end > weight.rows() {
        return Err(AdapterError::InvalidArgument(format!(
            "invalid row range {}..{} for {} rows",
            rows.start,
            rows.end,
            weight.rows()
        )));
    }
    if rows.len() != out.len() {
        return Err(AdapterError::InvalidArgument(format!(
            "out length {} does not match rows {}",
            out.len(),
            rows.len()
        )));
    }
    let cols = weight.cols();
    if x.len() != cols {
        return Err(AdapterError::InvalidArgument(format!(
            "x length {} does not match cols {cols}",
            x.len()
        )));
    }
    let nb = cols / QK;
    let expected_xq = nb * Q8_0_BLOCK_BYTES;
    if xq.len() != expected_xq {
        return Err(AdapterError::InvalidArgument(format!(
            "xq length {} does not match expected {expected_xq}",
            xq.len()
        )));
    }

    match try_accelerator(backend, config, counters, weight, xq, rows.clone(), nb, out) {
        Ok(()) => {
            counters.record_backend();
            Ok(MatVecOutcome::ACCELERATOR)
        }
        Err(reason) => {
            if !config.allow_cpu_fallback {
                return Err(AdapterError::FallbackDisabled(reason));
            }
            backend_scalar::Scalar.matvec(
                weight,
                &Activation {
                    f32: x,
                    q8: Some(xq),
                    q8_k: None,
                },
                rows,
                out,
            );
            counters.record_fallback(reason);
            Ok(MatVecOutcome::fallback(reason))
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn try_accelerator(
    backend: &mut dyn I8MatMulBackend,
    config: &AdapterConfig,
    counters: &mut AdapterCounters,
    weight: &WeightMatrix<'_>,
    xq: &[u8],
    rows: Range<usize>,
    nb: usize,
    out: &mut [f32],
) -> Result<(), FallbackReason> {
    let caps = backend.capabilities();
    if !caps.supports_matmul_i8_i32 {
        return Err(FallbackReason::Unsupported);
    }
    let n = rows.len();
    let n_u32 = u32::try_from(n).map_err(|_| FallbackReason::CapabilityGap)?;
    if caps.max_m < 1 || caps.max_k < QK as u32 || caps.max_n < n_u32 {
        return Err(FallbackReason::CapabilityGap);
    }
    let activation_bytes = QK as u64;
    let weight_bytes = (QK as u64)
        .checked_mul(n_u32 as u64)
        .ok_or(FallbackReason::CapabilityGap)?;
    let output_bytes = 4u64
        .checked_mul(n_u32 as u64)
        .ok_or(FallbackReason::CapabilityGap)?;
    if activation_bytes > caps.max_tensor_bytes
        || weight_bytes > caps.max_tensor_bytes
        || output_bytes > caps.max_tensor_bytes
    {
        return Err(FallbackReason::CapabilityGap);
    }
    if nb == 0 {
        // Zero-width weight/activation: backend_scalar produces 0.0 for every
        // row without touching the accelerator.
        out.fill(0.0);
        return Ok(());
    }

    let mut block_sums: Vec<Vec<i32>> = Vec::with_capacity(nb);
    for block in 0..nb {
        let xb = &xq[block * Q8_0_BLOCK_BYTES..(block + 1) * Q8_0_BLOCK_BYTES];
        let mut a_block = [0i8; QK];
        for (dst, src) in a_block.iter_mut().zip(&xb[2..]) {
            *dst = *src as i8;
        }
        let mut b_block = vec![0i8; QK * n];
        for (r_idx, r) in rows.clone().enumerate() {
            let wrow = weight.row(r);
            let wb = &wrow[block * Q8_0_BLOCK_BYTES..(block + 1) * Q8_0_BLOCK_BYTES];
            for i in 0..QK {
                b_block[i * n + r_idx] = wb[2 + i] as i8;
            }
        }
        counters.accelerator_block_calls += 1;
        let fence = backend
            .submit_matmul_i8_i32(1, QK as u32, n_u32, &a_block, &b_block)
            .map_err(classify_backend_error)?;
        if let Err(err) = backend.wait(fence, config.wait_timeout) {
            let _ = backend.release(fence);
            return Err(classify_backend_error(err));
        }
        let mut block_out = vec![0i32; n];
        if let Err(err) = backend.read_output(fence, &mut block_out) {
            let _ = backend.release(fence);
            return Err(classify_backend_error(err));
        }
        let _ = backend.release(fence);
        block_sums.push(block_out);
    }

    // Same arithmetic order as backend_scalar::dot_block_q8_0 and
    // backend_scalar::Scalar::matvec for GgmlType::Q8_0.
    for (r_idx, r) in rows.enumerate() {
        let wrow = weight.row(r);
        let mut s = 0f32;
        for (block, sums) in block_sums.iter().enumerate() {
            let wb = &wrow[block * Q8_0_BLOCK_BYTES..(block + 1) * Q8_0_BLOCK_BYTES];
            let xb = &xq[block * Q8_0_BLOCK_BYTES..(block + 1) * Q8_0_BLOCK_BYTES];
            let d_w = backend_scalar::block_scale(wb);
            let d_x = backend_scalar::block_scale(xb);
            s += (sums[r_idx] as f32) * (d_w * d_x);
        }
        out[r_idx] = s;
    }
    Ok(())
}
