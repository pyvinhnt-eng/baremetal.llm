//! CPU fallback policy and execution reporting.
//!
//! Fallback is always explicit and per op. A backend may only execute an op
//! through the CPU reference when `policy.mode == FallbackMode::PerOp`; an
//! unsupported op with `FallbackMode::Disabled` returns
//! [`BackendError::UnsupportedOp`] (or `FallbackDisabled` if no CPU fallback is
//! attached).
//!
//! The CPU reference defines the engine's numerical contract, so a scalar
//! fallback is normally bit-identical for integer quantized blocks and within
//! the documented f32 tolerance for other operations. If a backend's fallback
//! would change numerics (`NumericalClass::Different`), it MUST refuse unless
//! the caller explicitly set `allow_numerical_change = true`; when allowed,
//! the change is recorded in [`ExecutionReport`] so it is never silent.

use alloc::vec::Vec;

use crate::capabilities::OpKind;
use crate::graph::GraphOp;

/// Whether and how CPU fallback is permitted for a submission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FallbackPolicy {
    pub mode: FallbackMode,
    /// Explicit opt-in for a fallback whose numeric result differs from the
    /// backend's own contract. Never implied by `mode`.
    pub allow_numerical_change: bool,
}

impl FallbackPolicy {
    /// No fallback: an unsupported op is an error.
    pub const DISABLED: Self = Self {
        mode: FallbackMode::Disabled,
        allow_numerical_change: false,
    };

    /// Per-op CPU fallback, only where behaviour is numerically equivalent.
    pub const PER_OP_EXACT: Self = Self {
        mode: FallbackMode::PerOp,
        allow_numerical_change: false,
    };

    /// Per-op CPU fallback with an explicit flag allowing numeric change.
    pub const PER_OP_ALLOW_NUMERIC_CHANGE: Self = Self {
        mode: FallbackMode::PerOp,
        allow_numerical_change: true,
    };
}

impl Default for FallbackPolicy {
    fn default() -> Self {
        Self::DISABLED
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallbackMode {
    Disabled,
    PerOp,
}

/// Upper bound on the numeric difference a CPU fallback introduces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumericalClass {
    /// Same arithmetic order: bit-identical output to the backend contract.
    BitExact,
    /// Within the tolerance documented for that operation/backend.
    WithinTolerance,
    /// Not numerically equivalent (requires explicit opt-in).
    Different,
}

/// How one graph op was executed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpDisposition {
    /// Executed on the backend itself.
    Backend,
    /// Executed by the CPU fallback.
    CpuFallback { numerical: NumericalClass },
}

/// Per-submission execution summary. `dispositions` has one entry per op in
/// graph order; `numerical_change` is true only when a `Different` fallback
/// was executed with explicit opt-in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutionReport {
    pub dispositions: Vec<OpDisposition>,
    pub backend_ops: u32,
    pub fallback_ops: u32,
    pub numerical_change: bool,
}

impl ExecutionReport {
    pub fn new(op_count: usize) -> Self {
        Self {
            dispositions: Vec::with_capacity(op_count),
            backend_ops: 0,
            fallback_ops: 0,
            numerical_change: false,
        }
    }

    pub fn record(&mut self, disposition: OpDisposition) {
        match disposition {
            OpDisposition::Backend => self.backend_ops += 1,
            OpDisposition::CpuFallback { numerical } => {
                self.fallback_ops += 1;
                if numerical == NumericalClass::Different {
                    self.numerical_change = true;
                }
            }
        }
        self.dispositions.push(disposition);
    }
}

/// Decision for one op before execution.
pub fn fallback_disposition(
    policy: FallbackPolicy,
    op_index: u32,
    op: OpKind,
    numerical: NumericalClass,
) -> Result<OpDisposition, crate::buffer::BackendError> {
    use crate::buffer::BackendError;
    match policy.mode {
        FallbackMode::Disabled => Err(BackendError::UnsupportedOp { op, op_index }),
        FallbackMode::PerOp => match numerical {
            NumericalClass::Different if !policy.allow_numerical_change => {
                Err(BackendError::NumericalChangeNotAllowed {
                    op,
                    op_index,
                    numerical,
                })
            }
            numerical => Ok(OpDisposition::CpuFallback { numerical }),
        },
    }
}

/// Why a node was not executed on the backend it was placed on (Phase 20
/// frozen Wave 4 contract 12). Every fallback is counted under one of these
/// reasons; the enum order is stable for counter arrays.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallbackReason {
    /// The backend does not implement the operation.
    UnsupportedOp = 0,
    /// The backend does not accept the activation/weight dtype.
    UnsupportedDType,
    /// A shape or tensor-size limit was exceeded.
    ExceedsLimit,
    /// Host buffer alignment did not satisfy the backend's requirement.
    HostAlignment,
    /// A required backend-owned buffer was unavailable.
    DeviceBufferUnavailable,
    /// Memory admission refused a required buffer.
    AdmissionRefused,
    /// The backend was already poisoned/unavailable.
    BackendPoisoned,
    /// The backend rejected or failed the submission.
    SubmissionRejected,
    /// A bounded wait expired while the backend was still pending.
    Timeout,
    /// The fallback was refused because its numerics would change.
    NumericalRefusal,
}

impl FallbackReason {
    /// All reasons in stable counter-array order.
    pub const ALL: [FallbackReason; 10] = [
        Self::UnsupportedOp,
        Self::UnsupportedDType,
        Self::ExceedsLimit,
        Self::HostAlignment,
        Self::DeviceBufferUnavailable,
        Self::AdmissionRefused,
        Self::BackendPoisoned,
        Self::SubmissionRejected,
        Self::Timeout,
        Self::NumericalRefusal,
    ];
    /// Number of fallback reasons (counter array width).
    pub const COUNT: usize = Self::ALL.len();

    /// Dense index in `0..COUNT`.
    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::UnsupportedOp => "unsupported_op",
            Self::UnsupportedDType => "unsupported_dtype",
            Self::ExceedsLimit => "exceeds_limit",
            Self::HostAlignment => "host_alignment",
            Self::DeviceBufferUnavailable => "device_buffer_unavailable",
            Self::AdmissionRefused => "admission_refused",
            Self::BackendPoisoned => "backend_poisoned",
            Self::SubmissionRejected => "submission_rejected",
            Self::Timeout => "timeout",
            Self::NumericalRefusal => "numerical_refusal",
        }
    }
}

/// Allocation-free snapshot of fallback counts indexed by
/// `[OpKind::index()][FallbackReason::index()]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FallbackCounts {
    pub counts: [[u64; FallbackReason::COUNT]; OpKind::COUNT],
}

impl FallbackCounts {
    /// Count for one `(op, reason)` pair.
    pub fn get(&self, op: OpKind, reason: FallbackReason) -> u64 {
        self.counts[op.index()][reason.index()]
    }

    /// Total fallbacks for one operation kind.
    pub fn op_total(&self, op: OpKind) -> u64 {
        self.counts[op.index()]
            .iter()
            .fold(0u64, |acc, &n| acc.saturating_add(n))
    }

    /// Total fallbacks for one reason across all operations.
    pub fn reason_total(&self, reason: FallbackReason) -> u64 {
        self.counts
            .iter()
            .fold(0u64, |acc, row| acc.saturating_add(row[reason.index()]))
    }

    /// Total fallbacks across every op and reason.
    pub fn total(&self) -> u64 {
        OpKind::ALL
            .iter()
            .fold(0u64, |acc, &op| acc.saturating_add(self.op_total(op)))
    }
}

/// A CPU fallback executor attached to an accelerator backend.
pub trait CpuFallback {
    /// Numeric class of executing `op` on this fallback.
    fn numerical_class(&self, op: OpKind) -> NumericalClass;

    /// Execute one op against host bindings.
    fn execute_op(
        &mut self,
        op: &GraphOp,
        io: &mut dyn crate::graph::GraphIo,
    ) -> Result<(), crate::buffer::BackendError>;
}
