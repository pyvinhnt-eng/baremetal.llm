use crate::BackendError;

/// Every failure of this crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemError {
    Overflow,
    Misaligned,
    /// Zero length, bad configuration or out-of-range request.
    Invalid,
    OutOfBounds,
    /// A region overlaps an excluded or already used range.
    Overlap,
    OutOfMemory,
    OutOfIova,
    /// The fixed buffer, in-flight or page-table capacity is used up.
    Exhausted,
    AlreadyMapped,
    NotMapped,
    /// Freed, reclaimed, or from another pool.
    StaleHandle,
    /// The buffer still has submissions without a confirmed completion.
    Busy,
    Quarantined,
    InvalidFence,
    /// Bounded wait expired. Nothing was released.
    Timeout,
    /// The device reported a failed submission. Its buffers are quarantined.
    DeviceFailed,
    /// TLB invalidation was not confirmed. The memory is quarantined.
    TlbTimeout,
    /// Reset could not prove the device stopped. Nothing was freed.
    ResetFailed,
    DeviceRemoved,
    /// The pool refuses new work until [`crate::Pool::recover`] succeeds.
    Faulted,
}

impl MemError {
    /// Maps onto the accelerator backend contract's error type.
    pub fn to_backend_error(self) -> BackendError {
        match self {
            Self::StaleHandle => BackendError::InvalidHandle,
            Self::Exhausted => BackendError::AdmissionRefused,
            Self::Quarantined | Self::Faulted | Self::DeviceRemoved | Self::TlbTimeout => {
                BackendError::Poisoned
            }
            Self::Overflow | Self::Invalid | Self::Misaligned => {
                BackendError::InvalidArgument("device memory request")
            }
            Self::OutOfMemory => BackendError::Device("device memory: out of memory"),
            Self::OutOfIova => BackendError::Device("device memory: out of IOVA space"),
            _ => BackendError::Device("device memory"),
        }
    }
}
