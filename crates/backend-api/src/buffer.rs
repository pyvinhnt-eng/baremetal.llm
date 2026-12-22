//! Tensor buffer ownership, alignment and handles.
//!
//! # Ownership and borrow rules
//!
//! * **Host-owned** (`BufferOwner::Host`): the caller owns the memory and
//!   passes borrowed slices to `submit_*` through a [`crate::graph::GraphIo`]
//!   binding. The buffer must outlive the call; an asynchronous backend must
//!   copy it into backend-owned memory before `submit_*` returns (it must not
//!   retain the borrow). Host buffers must satisfy
//!   [`Capabilities::host_alignment`](crate::capabilities::Capabilities::host_alignment)
//!   and must not alias an output buffer of the same operation (graph ops are
//!   out-of-place; in-place use is expressed as `out` being a distinct tensor
//!   that the caller copies or swaps afterwards). Writes to an output buffer
//!   are visible to the caller only after the submission completes (return of a
//!   synchronous `submit_*` or `wait`/completed `poll` for an asynchronous
//!   one).
//! * **Backend-owned** (`BufferOwner::Backend`): allocated by
//!   `AcceleratorBackend::allocate`, identified by a [`TensorHandle`] carrying
//!   a slot index and generation. The handle is valid until `free`; every use
//!   after `free` (or with a stale generation) fails with
//!   [`BackendError::InvalidHandle`]. Callers must wait for every submission
//!   that references a handle before freeing it. Backend-owned buffers are not
//!   directly addressable by the host: use `write` to upload and `read` to
//!   download, or bind them through a backend-specific `GraphIo`.
//!
//! No pointer is ever retained by this crate; it contains no `unsafe`.

use crate::capabilities::{DType, OpKind};
use crate::sync::FenceId;

/// Required or preferred buffer alignment, always a power of two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Alignment(usize);

impl Alignment {
    /// 1 byte: no alignment requirement.
    pub const BYTE: Self = Self(1);
    /// 4 bytes: `f32` element alignment.
    pub const F32: Self = Self(4);
    /// 32 bytes: common SIMD/DMA cache line multiple.
    pub const SIMD32: Self = Self(32);
    /// 4 KiB: page alignment for accelerator DMA buffers.
    pub const PAGE4K: Self = Self(4096);

    /// Constructs an alignment; `None` for zero or non-power-of-two values.
    pub const fn new(bytes: usize) -> Option<Self> {
        if bytes != 0 && (bytes & (bytes - 1)) == 0 {
            Some(Self(bytes))
        } else {
            None
        }
    }

    pub const fn bytes(self) -> usize {
        self.0
    }

    /// True when `slice`'s base address satisfies this alignment.
    pub fn accepts_slice(self, slice: &[u8]) -> bool {
        (slice.as_ptr() as usize).is_multiple_of(self.0)
    }

    /// Returns the smallest multiple of this alignment `>= value`.
    pub const fn align_up(self, value: u64) -> Option<u64> {
        let mask = (self.0 as u64) - 1;
        match value.checked_add(mask) {
            Some(v) => Some(v & !mask),
            None => None,
        }
    }
}

/// Who owns and is responsible for the lifetime of a tensor buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferOwner {
    /// Caller-owned memory borrowed for the duration of one submission.
    Host,
    /// Backend-owned allocation created by `allocate`.
    Backend,
}

/// Description of a tensor buffer independent of its storage location.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TensorDesc {
    pub dtype: DType,
    /// Length in bytes (not elements).
    pub len_bytes: u64,
    pub alignment: Alignment,
    pub owner: BufferOwner,
}

impl TensorDesc {
    pub const fn new(
        dtype: DType,
        len_bytes: u64,
        alignment: Alignment,
        owner: BufferOwner,
    ) -> Self {
        Self {
            dtype,
            len_bytes,
            alignment,
            owner,
        }
    }
}

/// Request to allocate a backend-owned tensor buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BufferRequest {
    pub dtype: DType,
    pub len_bytes: u64,
    pub alignment: Alignment,
}

/// Opaque handle to a backend-owned buffer. Never forge one: a handle with an
/// unknown slot or stale generation is rejected with `InvalidHandle`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TensorHandle {
    pub slot: u32,
    pub generation: u32,
    pub len_bytes: u64,
    pub alignment: Alignment,
}

/// Failure returned by every backend-API operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendError {
    /// The backend does not implement this operation itself.
    UnsupportedOp { op: OpKind, op_index: u32 },
    /// CPU fallback is disabled (or unavailable) by policy.
    FallbackDisabled { op: OpKind, op_index: u32 },
    /// A fallback would change numerics and the caller did not set
    /// `allow_numerical_change`.
    NumericalChangeNotAllowed {
        op: OpKind,
        op_index: u32,
        numerical: crate::fallback::NumericalClass,
    },
    /// Dtype or op shape is outside the backend's declared capabilities.
    UnsupportedDType(DType),
    /// Malformed graph/op or shape mismatch detected before execution.
    InvalidArgument(&'static str),
    /// Handle was freed, never allocated, or has a stale generation.
    InvalidHandle,
    /// Offset + length is outside the buffer.
    OutOfBounds {
        offset: u64,
        len: u64,
        capacity: u64,
    },
    /// Host buffer does not meet the required alignment.
    Misaligned { required: usize, actual: usize },
    /// Single buffer exceeds `max_tensor_bytes`.
    ExceedsLimit { requested: u64, limit: u64 },
    /// Backend memory budget cannot satisfy the request.
    OutOfMemory { requested: u64, available: u64 },
    /// Operation or allocation not supported by this backend kind.
    UnsupportedCapability(&'static str),
    /// Admission refused: in-flight table full or planned reservation denied.
    AdmissionRefused,
    /// Graph references a tensor id the `GraphIo` bindings do not provide.
    MissingTensor(crate::graph::TensorId),
    /// An operating-system/device/driver error reported by the backend.
    Device(&'static str),
    /// An operation failed; propagated by `poll`/`wait` for the submission.
    OpFailed { op: OpKind, op_index: u32 },
    /// Fence is unknown or has been retired.
    InvalidFence(FenceId),
    /// `wait` reached its bounded timeout while the fence is still pending.
    Timeout { fence: FenceId, waited_ticks: u64 },
    /// Backend is quarantined after an unrecoverable timeout/error and
    /// refuses further work until reset/reboot.
    Poisoned,
}

impl core::fmt::Display for BackendError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnsupportedOp { op, op_index } => {
                write!(f, "unsupported op {} at index {}", op.name(), op_index)
            }
            Self::FallbackDisabled { op, op_index } => {
                write!(
                    f,
                    "fallback disabled for {} at index {}",
                    op.name(),
                    op_index
                )
            }
            Self::NumericalChangeNotAllowed {
                op,
                op_index,
                numerical,
            } => write!(
                f,
                "fallback for {} at index {} would change numerics ({:?})",
                op.name(),
                op_index,
                numerical
            ),
            Self::UnsupportedDType(t) => write!(f, "unsupported dtype {}", t.name()),
            Self::InvalidArgument(s) => write!(f, "invalid argument: {s}"),
            Self::InvalidHandle => f.write_str("invalid tensor handle"),
            Self::OutOfBounds {
                offset,
                len,
                capacity,
            } => write!(f, "range {offset}+{len} outside capacity {capacity}"),
            Self::Misaligned { required, actual } => {
                write!(f, "alignment {actual} does not satisfy {required}")
            }
            Self::ExceedsLimit { requested, limit } => {
                write!(f, "request {requested} exceeds limit {limit}")
            }
            Self::OutOfMemory {
                requested,
                available,
            } => write!(
                f,
                "out of memory: requested {requested}, available {available}"
            ),
            Self::UnsupportedCapability(s) => write!(f, "unsupported capability: {s}"),
            Self::AdmissionRefused => f.write_str("admission refused"),
            Self::MissingTensor(id) => write!(f, "missing tensor {}", id.0),
            Self::Device(s) => write!(f, "device error: {s}"),
            Self::OpFailed { op, op_index } => {
                write!(f, "op {} at index {} failed", op.name(), op_index)
            }
            Self::InvalidFence(id) => write!(f, "invalid fence {}", id.0),
            Self::Timeout {
                fence,
                waited_ticks,
            } => write!(f, "fence {} timed out after {waited_ticks} ticks", fence.0),
            Self::Poisoned => f.write_str("backend is poisoned after a fatal timeout/error"),
        }
    }
}

/// Checks a host-owned byte slice against a required alignment.
pub fn check_host_alignment(slice: &[u8], required: Alignment) -> Result<(), BackendError> {
    if required.accepts_slice(slice) {
        Ok(())
    } else {
        Err(BackendError::Misaligned {
            required: required.bytes(),
            actual: slice.as_ptr() as usize,
        })
    }
}
