//! Tensor declarations for the execution graph.

use backend_api::{Alignment, DType};
use telemetry::memory::MemCategory;

/// Symbolic tensor identifier within one graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TensorId(pub u32);

/// Dense dimension list (`dims[0]..dims[rank-1]` are meaningful).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub dims: [u32; 4],
    pub rank: u8,
}

impl Shape {
    /// Constructs a shape from raw dims/rank; `Graph::build` validates the
    /// rank and that active dimensions are non-zero.
    pub const fn new(dims: [u32; 4], rank: u8) -> Self {
        Self { dims, rank }
    }

    /// One-dimensional vector of `len` elements.
    pub const fn vector(len: u32) -> Self {
        Self {
            dims: [len, 0, 0, 0],
            rank: 1,
        }
    }

    /// Two-dimensional matrix with `rows` rows and `cols` columns.
    pub const fn matrix(rows: u32, cols: u32) -> Self {
        Self {
            dims: [rows, cols, 0, 0],
            rank: 2,
        }
    }
}

/// Memory layout of a tensor. `DType::Q4_0x4` additionally implies the
/// interleaved four-row group layout of repacked weights.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Plain row-major (f32 vectors, Q8_0 activation rows, plain GGML weights).
    RowMajor,
    /// `[kv_head][ctx][head_dim]` contiguous per-head KV time sequence.
    KvHeadMajor,
    /// Interleaved four-row group layout of repacked Q4_0 weights.
    Q4_0x4Grouped,
    /// GGML Q8_0 block rows (`f16` scale + `i8[32]` per 32 values).
    Q8_0BlockedRow,
    /// GGML Q8_K super-block rows (`f32` scale + `i8[256]` + 16 `i16`
    /// 16-element sums per 256 values).
    Q8_KBlockedRow,
}

/// Who owns the backing storage of a tensor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Residency {
    /// Borrowed from the model/session for the duration of a forward.
    HostBorrowed,
    /// Owned host allocation planned by the session/graph.
    HostOwned,
    /// Backend-owned device buffer (`slot` is backend-private).
    Device { backend: u8, slot: u16 },
}

/// Role used by build-time validation and memory planning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TensorRole {
    /// Read-only model weights (never written by a node).
    Weight,
    /// Graph input supplied externally for one execution (produced outside
    /// this graph). Not written by any node.
    Input,
    /// One-shot activation produced and consumed in the forward.
    Activation,
    /// Persistent mutable state (KV cache, recurrent/conv state).
    State,
    /// Scratch buffer that may be rewritten/reused during the forward.
    Scratch,
    /// Graph output (written once).
    Output,
}

/// Inclusive node-index interval over which a tensor is live (static
/// liveness computed by [`crate::Graph::build`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Liveness {
    /// First node index that reads or writes the tensor.
    pub first: u32,
    /// Last node index that reads or writes the tensor.
    pub last: u32,
}

/// Description of one graph tensor / arena slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TensorSpec {
    /// Identifier; must equal the tensor's index in the build slice.
    pub id: TensorId,
    /// Element/storage dtype.
    pub dtype: DType,
    /// Storage layout.
    pub layout: Layout,
    /// Shape (effective maximum extent for this graph).
    pub shape: Shape,
    /// Role used for dependency/alias validation.
    pub role: TensorRole,
    /// Ownership/residency class.
    pub residency: Residency,
    /// Planned byte size used for memory admission.
    pub bytes: u64,
    /// Required alignment.
    pub align: Alignment,
    /// If `Some(category)`, [`crate::Graph::build`] admits a new allocation
    /// of `bytes` into the memory plan under this ledger category. `None`
    /// marks externally owned/borrowed memory that is not newly allocated.
    pub mem_category: Option<MemCategory>,
    /// Static liveness; ignored as input to `Graph::build` and filled by it.
    pub liveness: Option<Liveness>,
}
