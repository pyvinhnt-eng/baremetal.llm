//! Bounded out-of-core GGUF weight provider (Phase 20F).
//!
//! Header-only metadata (`HeaderModel`) plus a row-range-aligned frame cache
//! with pinning, prefetch, cancellation and bounded allocation (`PagedWeights`).
//! `no_std + alloc`, no `unsafe`, no panics on bad input or media errors.
//!
//! See `docs/phase20/paged-inference.md` for the approved design (decisions
//! D1-D5). The provider never holds a whole weight matrix resident: only
//! metadata, small scalar/conv tensors read once through
//! [`PagedWeights::read_small_f32`], and the bounded frame cache.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod cache;
pub mod header;
mod sha256;

use alloc::string::String;
use core::fmt;
use storage_api::StorageError;

pub use cache::{
    CacheConfig, CancelToken, EvictionPolicy, ExpertRowSpan, OwnedPinToken, PagedStats,
    PagedWeights, PinnedRows, ResidentBytes, RowSpan,
};
pub use header::{
    ExpertMatrixDesc, FileStoreShards, HeaderLimits, HeaderModel, MatrixDesc, ShardStore,
    TensorDesc, TensorId, HEADER_CHUNK, MIN_KV_BYTES, MIN_TENSOR_BYTES,
};

/// Default bounded read window for header parsing and streaming verification.
pub const DEFAULT_HEADER_WINDOW: usize = 64 * 1024;
/// Default target frame byte cap for row-range tiles.
pub const DEFAULT_FRAME_BYTES: usize = 64 * 1024;
/// Sentinel message returned by [`ShardStore::read_exact_at`] implementations
/// for a short read/EOF (the trait's error type is [`StorageError`], which has
/// no dedicated EOF variant). [`PagedWeights`] maps it to
/// [`PagedError::Truncated`].
pub const SHORT_READ: &str = "short read";

/// How missing `.sha256` sidecars are treated by
/// [`PagedWeights::open_verified`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntegrityPolicy {
    /// A missing sidecar digest is refused.
    RequireSidecar,
    /// A missing sidecar digest is allowed and reported as `Unverified`.
    AllowUnverified,
}

/// Streaming SHA-256 result for one shard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Integrity {
    /// An expected digest was provided and matches.
    Verified { sha256: String },
    /// No expected digest was provided or configured.
    Unverified { sha256: String },
}

impl Integrity {
    pub fn sha256(&self) -> &str {
        match self {
            Self::Verified { sha256 } | Self::Unverified { sha256 } => sha256,
        }
    }
    pub fn is_verified(&self) -> bool {
        matches!(self, Self::Verified { .. })
    }
}

/// Every failure of the paged provider. Never a panic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PagedError {
    BadHeader(&'static str),
    Split(&'static str),
    MissingTensor,
    UnsupportedTensorType(u32),
    InvalidRows {
        tensor: u32,
        start: u32,
        end: u32,
        rows: u32,
    },
    OutOfBounds {
        shard: u32,
        offset: u64,
        len: u64,
    },
    Truncated {
        shard: u32,
        offset: u64,
        wanted: u64,
        got: u64,
    },
    Io {
        shard: u32,
        offset: u64,
        error: StorageError,
    },
    BudgetTooSmall {
        needed: u64,
        budget: u64,
    },
    Pinned {
        needed: u64,
        pinned: u64,
        budget: u64,
    },
    AllocFailed {
        needed: u64,
    },
    ChecksumMismatch {
        shard: u32,
        offset: u64,
    },
    Cancelled,
}

impl fmt::Display for PagedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadHeader(r) => write!(f, "bad GGUF header: {r}"),
            Self::Split(r) => write!(f, "invalid split GGUF: {r}"),
            Self::MissingTensor => f.write_str("missing tensor"),
            Self::UnsupportedTensorType(t) => write!(f, "unsupported tensor type {t}"),
            Self::InvalidRows {
                tensor,
                start,
                end,
                rows,
            } => write!(
                f,
                "invalid rows [{start}, {end}) for tensor {tensor} with {rows} rows"
            ),
            Self::OutOfBounds { shard, offset, len } => {
                write!(
                    f,
                    "range at shard {shard} offset {offset} len {len} out of bounds"
                )
            }
            Self::Truncated {
                shard,
                offset,
                wanted,
                got,
            } => write!(
                f,
                "truncated read at shard {shard} offset {offset}: wanted {wanted}, got {got}"
            ),
            Self::Io {
                shard,
                offset,
                error,
            } => write!(f, "I/O error at shard {shard} offset {offset}: {error}"),
            Self::BudgetTooSmall { needed, budget } => {
                write!(f, "frame needs {needed} bytes but budget is {budget}")
            }
            Self::Pinned {
                needed,
                pinned,
                budget,
            } => write!(
                f,
                "request needs {needed} bytes with {pinned} pinned; budget is {budget}"
            ),
            Self::AllocFailed { needed } => write!(f, "allocation of {needed} bytes failed"),
            Self::ChecksumMismatch { shard, offset } => {
                write!(f, "SHA-256 mismatch in shard {shard} at offset {offset}")
            }
            Self::Cancelled => f.write_str("cancelled"),
        }
    }
}

pub(crate) fn map_read_error(
    shard: u32,
    offset: u64,
    wanted: usize,
    error: StorageError,
) -> PagedError {
    match error {
        StorageError::Corrupt(SHORT_READ) => PagedError::Truncated {
            shard,
            offset,
            wanted: wanted as u64,
            got: 0,
        },
        other => PagedError::Io {
            shard,
            offset,
            error: other,
        },
    }
}
