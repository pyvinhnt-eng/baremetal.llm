//! Synchronization contract: submit, fence, poll/wait, bounded timeouts.
//!
//! * `submit_graph`/`submit_op` return either an immediate error (the graph
//!   was rejected before any work was accepted; no fence is issued) or a
//!   [`Submission`] carrying a [`FenceId`] and an [`ExecutionReport`].
//! * A synchronous backend may return a fence that is already `Complete`
//!   (or `Failed` for a failure detected during `submit` after acceptance).
//! * `poll` is non-blocking and returns `Pending`, `Complete` or `Failed`.
//! * `wait(fence, timeout)` blocks for at most `timeout.max_ticks` of the
//!   backend's monotonic clock. `Timeout { max_ticks: 0 }` is a single poll.
//!   On timeout it returns `Err(BackendError::Timeout { fence, waited_ticks })`
//!   and the fence stays `Pending`; the caller may call `wait` again. The
//!   backend must not block longer than the timeout and must not lose or
//!   duplicate the submission.
//! * Failure of an accepted submission is sticky on its fence: `poll` returns
//!   `FenceState::Failed(error)` and every `wait` returns that same error.
//!   A failed fence does not corrupt later fences unless the backend returns
//!   [`BackendError::Poisoned`].
//! * Trim is not part of Phase 18; fences are never reused within a boot.

use crate::buffer::BackendError;
use crate::fallback::ExecutionReport;

/// Identifier of a submitted operation graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FenceId(pub u32);

/// State of a submission observed without blocking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FenceState {
    Pending,
    Complete,
    Failed(BackendError),
}

/// Result of an accepted submission. The report is available immediately;
/// output buffers must not be read until the fence completes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Submission {
    pub fence: FenceId,
    pub report: ExecutionReport,
}

/// Bounded wait budget in backend clock ticks. The backend owns the clock;
/// callers choose the bound and must treat `Timeout` as "still pending", not
/// as "failed".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeout {
    pub max_ticks: u64,
}

impl Timeout {
    /// Poll once without blocking.
    pub const ZERO: Self = Self { max_ticks: 0 };

    pub const fn ticks(max_ticks: u64) -> Self {
        Self { max_ticks }
    }
}

/// Monotonic tick source used by asynchronous backends for bounded waits.
pub trait TickClock {
    /// Must never go backwards.
    fn now_ticks(&self) -> u64;
}

pub use crate::buffer::BackendError as SyncError;
