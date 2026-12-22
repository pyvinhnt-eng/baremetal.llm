# Phase 20 — real out-of-core (paged) weights

Workstream **P**, scope 20F F1–F3, Wave 3 contract 10.

Status: **step 3 — Llama engine seam implemented** (`crates/paged-weights`,
`inference-core/src/weights.rs`, `Model::load_paged`, `Session::prefill_paged`
/ `decode_paged`, hosted `paged-bench run`). The step-1 design was approved
with decisions D1-D5 (see §7); Qwen3.5 paged loading/execution is refused with
`InvalidConfig` for now.

Evidence classes used here: **SOURCE VERIFIED** (code/line citations),
**HEADER COMPUTED** (GGUF header scan, command named in §5). Measured results
from real runs are **PENDING** until the implementation/demonstration step;
no performance number in this document is estimated or invented.

Contract 10: a paged engine never needs the whole GGUF resident; resident and
paged output are token-identical; zero-copy resident mode stays the default
and bit-identical.

---

## 1. Why the current prototype is not real paging

The prototype is `platform/hosted/src/paged.rs` (plus `BlockCache` in
`crates/model-store/src/cache.rs`). It is a measurement wrapper around a
fully resident model, not an out-of-core weight provider.

1. **The whole GGUF is still read into one `Vec<u8>` and parsed from that
   buffer.** `platform/hosted/src/paged.rs:400` calls
   `std::fs::read(path)`, `:401-402` parses the full `Gguf` over those bytes,
   and `:404` builds `Model::load(&gguf)` from resident tensor slices. The
   buffer is never dropped: `Model<'_>` borrows it and `PagedBackend::new`
   receives `bytes.as_ptr() as usize` and `bytes.len()` (`:444-452`) to map
   weight pointers back into it. Peak model memory therefore equals the whole
   file (`crates/model-store/src/load.rs:94-133` has the same whole-file
   allocation for the normal loader; the prototype additionally holds `bytes`
   for the entire run).

2. **Only `Backend::matvec` and `Backend::matmul` are intercepted.** The
   `Backend` impl (`paged.rs:197-261`) wraps those two methods; `rmsnorm`,
   `quantize_row_q8_0`, attention, etc. (`:228-245`) go straight to the
   inner backend. In the engine, the token embedding is read directly from
   the resident matrix with `dequantize_row` (`crates/inference-core/src/lib.rs:1139-1142`,
   and Qwen3.5 `qwen35.rs:620-621`), and every norm is a copied resident
   `Vec<f32>` (`load_norm`, `lib.rs:210-228`; Qwen3.5 small/conv tensors are
   copied at `qwen35.rs:235-270`). Those accesses are not paged at all.

3. **Each paged access copies the entire weight matrix into one scratch
   buffer.** `read_via_cache` resizes `scratch` to the full requested `len`
   (`paged.rs:82-105`) and `paged_weight` wraps all of it as one
   `WeightMatrix` (`:170-174`). For a fused/parallel row-range call the whole
   matrix is copied, so peak scratch is `max(weight matrix)` (for tied
   SmolLM2/Qwen output projections that is the entire 15.9 MB / 143.0 MB
   embedding matrix; see §5), independent of the cache budget. There is no
   row-range request: `Backend::matvec`/`matmul` receive row ranges but
   `with_paged` ignores them (`:202-225`).

4. **The cache cannot express pins or row-aligned frames.**
   `BlockCache` (`crates/model-store/src/cache.rs:39-46`) is a fixed-block
   LRU with no pin/unpin, no refcount, and eviction simply removes the
   least-recently-used block (`:129-142`). `read_into` copies requested
   bytes out of cached blocks (`:99-110`), so the prototype does two copies
   per access (store -> block cache -> scratch) and cannot hand a pinned
   in-place slice to the kernel. Blocks are keyed by `(block_index)` only
   (`:121`), not `(shard, offset)`, so split shards would collide.

5. **Errors are not propagated to the session.** Because `Backend::matvec`
   has no `Result`, a failed paged read is stored in `State::error`
   (`paged.rs:134-142`) and `with_paged` silently falls back to computing
   from the **resident** weights (`:182-187`). The driver only checks
   `take_error()` after the whole decode loop (`:454-456`), so the run
   silently succeeds with resident data and can report matching tokens for
   the wrong reason. Cancellation cannot interrupt an I/O read.

6. **No cancellation, no block-alignment contract, and repack is
   incompatible.** There is no cancellation check between reads. A
   `Q4_0x4`-repacked model keeps byte pointers into the loaded buffer, but
   the file still contains `Q4_0` layout; mapping `WeightMatrix` (typed
   `Q4_0x4`) to original file bytes would decode the wrong bytes. The
   prototype is only run on an unrepacked model (`paged.rs:400-404`,
   `441-453`), and nothing guards this.

7. **The design sketch in `model-store` is not an implementation.**
   `crates/model-store/src/provider.rs:85-104` says so explicitly; its
   `PagedWeightProvider` has no pin lifecycle, no cache, no row ranges, no
   store/shard abstraction, no error context beyond three variants
   (`:15-22`), and no implementation is called anywhere. It is read-only for
   workstream P in Wave 3 and is superseded by the API in §2 (see §6 for
   follow-up ownership).

So the prototype measures the cost of streaming weight bytes through a small
cache while paying the full file allocation and full-matrix copies. A real
provider must remove the resident copy entirely, serve pinned row ranges from
a bounded cache, route every tensor access (embedding, norms, projections,
output) through it, and propagate I/O/cancel errors through `Session`.

---

## 2. Weight-provider API (new crate `crates/paged-weights`)

New crate, owned by P: `#![no_std]`, `extern crate alloc`, `#![forbid(unsafe_code)]`,
no allocation on the steady-state decode path except frame fetches (fallible),
no panics on bad input or media errors. It depends on `storage-api` (for
`FileStore`/`StorageError`), `compute` (for `GgmlType`), and `model-format`
(for metadata/config types). It does not depend on `inference-core`; the
engine seam in §3 depends on this crate (or on a thin trait, see §3).

### 2.1 Header-only metadata and tensor descriptors

`open` reads only the GGUF header region of each shard through a bounded
64 KiB read window (same bounded pattern as `model-store`'s `ReadWindow`,
`crates/model-store/src/reader.rs:84-204`, and `InspectLimits::chunk = 64 KiB`,
`crates/model-store/src/inspect.rs:41-49`). It never reads a tensor byte.
Per-shard file sizes come from `FileStore::size`. Header arrays such as the
tokenizer vocabulary are skipped by seeking, not loaded. Bound checks happen
before any allocation (contract 3): tensor count, KV count, string lengths,
header end ≤ `max_header_bytes`, and every tensor `offset + len ≤ shard_size`.

Validation mirrors the frozen split rules: magic/version/alignment, unique
tensor names across shards, `split.no`/`split.count`/`split.tensors.count`
agreement, metadata from shard 0, non-overlapping in-shard ranges, and every
2-D tensor's column count a whole number of quantization blocks
(`GgmlType::row_bytes(cols).is_some()`, `compute/src/lib.rs:97-105`).
Unsupported tensor types are rejected at `open`, before any weight read.

```rust
// crates/paged-weights/src/lib.rs

pub const DEFAULT_HEADER_WINDOW: usize = 64 * 1024;
pub const DEFAULT_FRAME_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TensorId(pub u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TensorDesc {
    pub name: alloc::string::String,
    /// GGUF order: dims[0] is contiguous (columns), dims[1] rows for 2-D.
    pub dims: [u64; 4],
    pub n_dims: u8,
    pub ty: GgmlType,
    pub shard: u32,
    /// Absolute byte offset inside `shard`.
    pub offset: u64,
    pub len: u64,
    /// `None` for non-2-D tensors; validated whole blocks otherwise.
    pub row_bytes: Option<u64>,
    /// `Some(rows * row_bytes)` for 2-D tensors.
    pub matrix: Option<MatrixDesc>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatrixDesc {
    pub rows: u32,
    pub cols: u32,
    pub ty: GgmlType,
    pub row_bytes: u32,
}

/// Header-only view: descriptors + architecture config + shard geometry.
/// Never holds tensor data.
pub struct HeaderModel { /* descriptors, name index, config enums, shard sizes */ }

impl HeaderModel {
    pub fn tensor_id(&self, name: &str) -> Option<TensorId>;
    pub fn desc(&self, id: TensorId) -> &TensorDesc;
    /// Resident metadata bytes (descriptors + names + config), reported in
    /// the ledger's `Metadata` category.
    pub fn metadata_bytes(&self) -> u64;
    pub fn tensor_count(&self) -> usize;
    /// Architecture config derived from shard-0 metadata + descriptors.
    /// For qwen35 this reuses `model_format::qwen35_config_from_header`
    /// (`model-format/src/lib.rs:1042`) on a transient header-only view.
    pub fn llama_config(&self) -> Result<model_format::LlamaConfig, PagedError>;
    pub fn qwen35_config(&self) -> Result<model_format::Qwen35Config, PagedError>;
}
```

`HeaderLimits` mirrors `InspectLimits` (`max_tensors`, `max_metadata_kv`,
`max_string_len`, `max_array_len`, `max_header_bytes`, `chunk ≤ 64 KiB`) so
untrusted headers stay bounded.

**Outside-ownership follow-up:** `model-format` currently exposes
`qwen35_config_from_header(metadata, tensors)`
(`crates/model-format/src/lib.rs:1042-1046`) but no equivalent
`llama_config_from_header`; `LlamaConfig::from_gguf` (`:860`) requires a full
`Gguf`. P does not own `model-format`. Step 2 will either carry an equivalent
validated extractor inside `paged-weights` (unit-tested for equality against
`LlamaConfig::from_gguf` on fixtures) or consume an added
`llama_config_from_header` once the orchestrator assigns that change to the
`model-format` owner. Header parsing itself also needs either a public
header-only parser in `model-format` or a small bounded parser in
`paged-weights`; the design assumes the latter until reviewed.

### 2.2 Shard store abstraction

```rust
/// Exact-access shard source. One shard per index, paths resolved by the
/// caller. Implemented over `storage_api::FileStore` (std/hosted) and by
/// in-memory/fault-injecting stores in tests.
pub trait ShardStore {
    fn size(&mut self, shard: u32) -> Result<u64, storage_api::StorageError>;
    /// Fill `buf` exactly from `shard` at `offset`; short reads are errors.
    /// Every call is bounded by `buf.len()` (the provider enforces frame
    /// size) and never crosses a shard boundary.
    fn read_exact_at(
        &mut self,
        shard: u32,
        offset: u64,
        buf: &mut [u8],
    ) -> Result<(), storage_api::StorageError>;
}

/// `FileStore` adapter used by hosted/Android demos. Paths are the split
/// shard paths in index order; a single-file model is the 1-shard case.
pub struct FileStoreShards<'a> {
    store: &'a mut dyn storage_api::FileStore,
    paths: alloc::vec::Vec<alloc::string::String>,
}
```

`FileStoreShards` loops `FileStore::read_at` until the buffer is full,
returning `Truncated` on EOF, and surfaces `StorageError::Device` /
`Corrupt` unchanged. `FileStore::io_stats` (contract 2, additive) is
available to the demo driver for storage-side counters.

### 2.3 Resident vs paged storage

* **Resident (default, unchanged):** `Model::load(&Gguf)` keeps zero-copy
  `WeightMatrix<'a>` slices from the loaded shard buffers. No new allocation
  or code path on the default route; parity vectors stay bit-identical.
* **Paged:** `PagedWeights` owns a `HeaderModel`, a `ShardStore`, and a
  bounded frame cache. Only metadata, small non-matrix tensors (1-D norms,
  biases, Qwen3.5 conv/SSM scalars copied once as `Vec<f32>`, exactly the
  existing `load_norm`/`load_f32_flat` fields) and cache frames are resident.
  For the two reference models the small-tensor total is 140,544 B and
  2,004,224 B (§5); it is reported separately and never contains a 2-D
  weight matrix.
* Small-tensor reads at `open` go through the same provider
  (`read_small_f32(tensor) -> Result<Vec<f32>, PagedError>`) with fallible
  allocation; they are copied once into the existing `Vec<f32>` fields so
  the engine's `rmsnorm` calls are unchanged.

### 2.4 Bounded cache, frames, pin/unpin lifecycle

Frames are **row-range-aligned contiguous byte ranges** of one shard, not
fixed file pages: a request is a `RowSpan`, its byte range is
`offset + start_row * row_bytes .. offset + end_row * row_bytes`, and the
cache stores exactly that contiguous range as one frame. A row range request
is therefore served by a single `read_at`, `read amplification = 1` for the
fetch itself (no page over-fetch), and the frame bytes are handed to the
kernel in place with no copy. Overlapping ranges from different tile plans
are not coalesced; the engine's tile plan uses canonical row tiles so hits
repeat across tokens, and small tensors (embedding rows) are separate frames.
If a future configuration wants page-granular sub-range sharing, it can be
added behind the same `RowSpan` API; it is not needed for correctness.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowSpan {
    pub tensor: TensorId,
    /// Half-open row range, `0 <= start < end <= rows`.
    pub start_row: u32,
    pub end_row: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheConfig {
    /// Maximum cache bytes (frames + bookkeeping is reported separately).
    /// Must be >= max frame bytes; a frame larger than the budget fails
    /// with `BudgetTooSmall`, never by truncating a read.
    pub budget_bytes: u64,
    /// Target tile/frame byte cap; the engine tile planner never requests
    /// a span whose bytes exceed this. `0` selects `DEFAULT_FRAME_BYTES`.
    pub max_frame_bytes: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PagedStats {
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub bytes_requested: u64,
    pub bytes_read: u64,
    pub reads: u64,
    pub max_read_bytes: u64,
    pub cache_live_bytes: u64,
    pub pinned_bytes: u64,
    pub pinned_peak_bytes: u64,
    pub frames: usize,
    pub metadata_bytes: u64,
    pub small_weight_bytes: u64,
}
```

Frame key = `(shard, byte_start, byte_len)`, so identical ranges in different
shards never alias. A hit returns the cached frame with zero I/O; a miss
allocates the frame with `try_reserve_exact` (fallible, checked against
`max_frame_bytes` and `shard_size` before allocation), performs one bounded
`read_exact_at`, validates short reads/truncation, then inserts it. Bytes are
never copied to a second scratch buffer.

**Pin/unpin lifecycle.** The provider is single-threaded (one dispatch
thread; worker-pool kernels receive `WeightMatrix<'_>` views derived from a
lease and never touch the provider):

```rust
pub struct PinnedRows<'a> {
    /* borrows PagedWeights mutably; holds per-frame pin guards */
}

impl PagedWeights {
    /// Validate, fetch, and pin all spans in order. Earlier spans in the
    /// same call are already pinned while later spans are fetched, so
    /// eviction triggered by a later span can never evict an earlier one.
    /// Returns `BudgetTooSmall` / `Pinned` rather than evicting a pinned
    /// frame. On error/cancel, pins acquired so far are released before
    /// returning (no leaked pins), and `pinned_bytes` returns to its prior
    /// value.
    pub fn pin_rows<'a>(
        &'a mut self,
        spans: &[RowSpan],
        cancel: &dyn CancelToken,
    ) -> Result<PinnedRows<'a>, PagedError>;

    /// Optional non-caching hint for sequential layer sweeps. Checks the
    /// cancel token; failures are reported but never corrupt the cache.
    pub fn prefetch(
        &mut self,
        span: RowSpan,
        cancel: &dyn CancelToken,
    ) -> Result<(), PagedError>;

    /// Drop all unpinned frames (after file replacement/refresh). Refuses
    /// with `Pinned` if a lease is active (impossible to call while a
    /// `PinnedRows<'a>` borrow exists in safe Rust; kept as an explicit
    /// invariant and checked in tests through the internal cache API).
    pub fn invalidate(&mut self) -> Result<(), PagedError>;

    pub fn stats(&self) -> PagedStats;
    pub fn reset_stats(&mut self);
    pub fn resident_bytes(&self) -> ResidentBytes;
}

impl<'a> PinnedRows<'a> {
    pub fn len(&self) -> usize;
    /// Row-tile view for span `i`: `WeightMatrix` with `rows = end-start`
    /// and the original `cols`/`ty`, backed directly by the pinned frame.
    pub fn matrix(&self, i: usize) -> &WeightMatrix<'_>;
    /// Original row number of local row 0 (for debugging/tests).
    pub fn row_offset(&self, i: usize) -> u32;
}
// Drop releases every pin; a frame's LRU tick is refreshed on release.
```

While `PinnedRows<'a>` is alive the borrow checker prevents any other
provider call (no eviction is possible); within `pin_rows`, pins make the
eviction rule observable and testable across multi-span acquisitions (e.g.
fused Q/K/V or gate/up tiles). `PinnedRows` has no allocation after open when
the engine uses fixed-size span slices; at most one frame allocation per
miss.

### 2.5 Quantization-block-aligned row-range requests

* Requests are `RowSpan`s, never arbitrary byte offsets. `pin_rows` rejects
  `start >= end`, `end > rows`, non-2-D tensors, or unsupported types with a
  typed `PagedError` before touching the store.
* At `open`, every 2-D tensor must have `cols % GgmlType::block_elems == 0`
  and `len == rows * row_bytes`; `row_bytes = ty.row_bytes(cols)`
  (`compute/src/lib.rs:97-105`). For `Q4_0`/`Q8_0` each row is a whole number
  of 32-element blocks, so any row range is block-aligned; the byte range is
  `rows * row_bytes`.
* `GgmlType::Q4_0x4` never appears in a GGUF descriptor (it is an in-place
  repack layout, `compute/src/lib.rs:40-45`). Paged mode serves original
  `Q4_0` bytes in phase 1 and rejects `Q4_0x4` descriptors. If 4-row
  repacking is later wanted for paged execution, the tile planner must align
  `start_row`/`end_row` to groups of 4 (`ROW_GROUP`, `lib.rs:623`) and
  repack inside the frame with a frame-layout flag; that is a separate
  reviewed step. Resident repack remains untouched.
* The tile planner chooses `tile_rows` per matrix so
  `tile_rows * row_bytes <= max_frame_bytes`, rounds down to a multiple of 4
  for `Q4_0` when using pooled/repacked kernels, and never splits a row.
  Tiling rows changes no arithmetic: each output row is computed by the same
  kernel over the same bytes, so token outputs stay identical (and logits
  are expected bit-identical; the contract gate is token identity, §4).

### 2.6 Eviction rules

* Least-recently-used among **unpinned** frames only. Each frame has
  `pin: u32` and a tick updated on hit and on unpin.
* A frame with `pin > 0` is never a victim and its bytes stay counted in
  `pinned_bytes` and `cache_live_bytes` until released. If the frames needed
  by a `pin_rows` call cannot fit in `budget_bytes` even after evicting every
  unpinned frame, return `PagedError::Pinned { needed, pinned, budget }` or
  `BudgetTooSmall` with **no pinned frame removed** and no partial pin leak.
* Eviction happens only on a miss (after prefetch/current request validation),
  in a bounded scan; `evictions` and `cache_live_bytes` are updated exactly.
* `invalidate` drops only unpinned frames (and resets geometry-free cache
  state); a pinned frame prevents it.

### 2.7 I/O errors, cancellation, integrity

```rust
pub trait CancelToken {
    fn is_cancelled(&self) -> bool;
}
impl CancelToken for () {
    fn is_cancelled(&self) -> bool { false }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PagedError {
    BadHeader(&'static str),
    Split(&'static str),
    MissingTensor,
    UnsupportedTensorType(u32),
    InvalidRows { tensor: u32, start: u32, end: u32, rows: u32 },
    OutOfBounds { shard: u32, offset: u64, len: u64 },
    Truncated { shard: u32, offset: u64, wanted: u64, got: u64 },
    Io { shard: u32, offset: u64, error: storage_api::StorageError },
    BudgetTooSmall { needed: u64, budget: u64 },
    Pinned { needed: u64, pinned: u64, budget: u64 },
    AllocFailed { needed: u64 },
    ChecksumMismatch { shard: u32, offset: u64 },
    Cancelled,
}
```

* **I/O errors** from `ShardStore` are wrapped with shard/offset context and
  returned; a failed fetch never inserts a frame (cache stays coherent).
  `pin_rows` rolls back pins on error. The caller (`Session`) receives a
  typed engine error, not a silent resident fallback; the failed token/chunk
  is not committed (same position semantics as cancellation/errors).
* **Cancellation**: `CancelToken` is checked before every `ShardStore` read
  and between spans in `pin_rows`/`prefetch`. If set, return
  `PagedError::Cancelled` before reading (or before inserting a fetched
  frame); pins acquired so far are released. In the engine this maps to
  `InferenceError::Cancelled`, preserving existing hook semantics (Llama
  retries from unchanged position; Qwen3.5 resets the session because its
  recurrent state cannot rewind, `lib.rs:14-21`).
* **Integrity**: header validation rejects truncation/overlap/misalignment/
  duplicate/missing tensors/split mismatches before any tensor read.
  `open_verified(..., policy)` can additionally perform a streaming SHA-256
  pass over shards with a 64 KiB buffer (never resident; reuses the model
  identity/sidecar policy types conceptually) and reports
  `Unverified`/`Verified` without changing paged execution. An optional
  per-frame checksum (e.g. CRC32/FNV stored in the frame header, verified on
  insert and optionally before pin) detects post-open media corruption;
  with it enabled a changed byte surfaced to the engine returns
  `ChecksumMismatch` instead of computing on bad data. The demo records
  whether verification is off (default parity), streaming-hash, or
  per-frame checksum.

---

## 3. Engine seam (`inference-core`)

Goal: paged weights flow through the existing forward math without changing
the resident path, and Llama lands before Qwen3.5. Concretely, the smallest
change that lets `Model/forward` obtain weights per layer:

### 3.1 Weight handle instead of only `WeightMatrix<'a>`

In `crates/inference-core/src/lib.rs`, the per-layer fields currently are
`WeightMatrix<'a>` (`Layer` at `:70-81`, `LlamaWeights` `:83-88`, `Arch`
`:90-94`; Qwen3.5 equivalents in `qwen35.rs:87-149`). The norms are already
`Vec<f32>` (small, loaded once). Replace matrix fields with a small enum,
keeping the resident variant's exact data:

```rust
// new crates/inference-core/src/weights.rs (or gated in lib.rs)
#[derive(Clone, Copy, Debug)]
pub enum WeightRef<'a> {
    /// Default: zero-copy slice into a resident GGUF buffer.
    Resident(WeightMatrix<'a>),
    /// Paged: header descriptor only; rows fetched through the provider.
    Paged { id: paged_weights::TensorId, desc: paged_weights::MatrixDesc },
}
```

`Model::load(&Gguf)` constructs `WeightRef::Resident` exactly as today
(`load_matrix` `lib.rs:132-146`, `load_llama` `:269-345`,
`Qwen35Weights::load` `qwen35.rs:180-300`). Every existing test and caller
compiles with no signature change on the resident path.

```rust
impl<'a> Model<'a> {
    /// Existing default: zero-copy resident weights, unchanged.
    pub fn load(g: &Gguf<'a>) -> Result<Self, InferenceError>;

    /// New: header-only model + owned paged provider.
    /// Never holds tensor bytes in Model (only descriptors + config).
    pub fn load_paged(provider: paged_weights::PagedWeights) -> Result<Model<'static>, InferenceError>;
}
```

`Model<'static>` is the paged case; its `paged: Option<RefCell<PagedWeights>>`
field owns the provider. `Session<'m, 'a>` keeps its two lifetimes and all
`Session::new(&model, opts)` call sites (≈86 in the tree) are unchanged.
`forward`/`forward_qwen35` already take `&mut self` on `Session` and obtain
`self.model` (`&'m Model`), then borrow the provider through `RefCell` only
on the dispatch thread; worker-pool closures receive only `WeightMatrix`
views copied from a pinned lease, never the provider. (If the orchestrator
prefers no direct dependency from `inference-core` to `paged-weights`, the
same shape can be expressed with a `MatrixSource` trait defined in
`inference-core` and implemented by `paged-weights`; the method signatures
below are the contract either way.)

### 3.2 How forward obtains weights per layer

A small matrix-application seam reuses existing kernels and pools:

```rust
/// Resident: borrows the existing WeightMatrix unchanged.
/// Paged: pins a row tile and calls `f` with a tile WeightMatrix.
fn with_matrix_rows<R>(
    src: &mut WeightSource<'_>,
    w: &WeightRef<'_>,
    row_start: u32,
    row_end: u32,
    cancel: &dyn CancelToken,
    f: impl FnOnce(&WeightMatrix<'_>) -> R,
) -> Result<R, InferenceError>;
```

* **Embedding lookup** (`lib.rs:1139-1142`; Qwen3.5 `qwen35.rs:620-621`):
  instead of `token_embd.dequantize_row(token, ..)` on a resident matrix,
  call `with_matrix_rows` with the one-row span `token..token+1` and run
  `dequantize_row(0, ..)` on the tile. For a prefill chunk of `c ≤ 16`
  tokens, pin the distinct single-row spans in one `pin_rows` call (or one
  row at a time if distinct spans exceed the budget), then dequantize each;
  a repeated token row is deduplicated. Tied `output` (no `output.weight`)
  is the same `TensorId` as `token_embd`.
* **Norms**: `attn_norm`, `ffn_norm`, `post_attention_norm`, `output_norm`,
  Qwen3.5 `ssm_a`, `ssm_dt.bias`, `ssm_norm`, `q_norm`/`k_norm`, and
  `ssm_conv1d` stay as the existing `Vec<f32>` fields, loaded once through
  `PagedWeights::read_small_f32` at `Model::load_paged`. They are tiny and
  already copied by the resident loader; paging them would add hundreds of
  tiny frames with no memory benefit and change `rmsnorm` plumbing. Their
  bytes are accounted separately (`small_weight_bytes`), never as resident
  2-D weights.
* **Attention/FFN projections**: `matmul_pooled` (`lib.rs:625-704`) and
  `matvec_fused` (`:733-775`) currently take `&WeightMatrix`. Keep their
  internals; wrap them with a row-tiled driver:

  ```rust
  fn matmul_weight(
      exec: &CpuExecutor<'_, dyn Backend + '_>,
      pool: &dyn WorkerPool,
      src: &mut WeightSource<'_>,
      w: &WeightRef<'_>,
      x: &[f32], xq: Option<&[u8]>, tokens: usize,
      out: &mut [f32], staging: &[AtomicU32],
      cancel: &dyn CancelToken,
  ) -> Result<(), InferenceError>
  ```

  For each tile `rows = start..end` chosen by the tile planner:
  `with_matrix_rows` pins `start..end`; `matmul_pooled` runs with a row-tile
  `WeightMatrix` (`rows = end-start`) and writes `out[t*R + row]` for local
  rows (`tokens × tile_rows`). `xq` is unchanged because quantization is on
  the activation not the weights. `Q/K/V` and `gate/up` fused calls in
  resident mode (`matvec_fused`) can be preserved as an optimization for
  resident, or in paged mode run one tile per matrix (or decode a
  `pin_rows` multi-span when tile ranges fit) — correctness first; both use
  the same per-row kernels, so tokens match. `cancel` is checked before each
  tile fetch; `StepHook::between_layers` remains the layer boundary hook and
  is also checked before tiles so a cancel during a large tile sweep stops
  at a tile boundary and returns `InferenceError::Cancelled`.
* **Output projection** (`lib.rs:1448-1480`; Qwen3.5 `qwen35.rs:868-877`):
  the logits matvec over `vocab × dim` is itself row-tiled into
  `logits[tile]` slices. For tied SmolLM2/Qwen3.5 this streams the
  `token_embd` matrix through the same `TensorId`; with a small cache the
  output projection is a sequential sweep of the embedding rows, exactly
  like any other projection. Only the last token of a prefill chunk computes
  logits, unchanged (`lib.rs:1443-1479`).

### 3.3 Files that change (step 3, after review)

Minimise churn; no change to default behaviour:

* **New `crates/inference-core/src/weights.rs`**: `WeightRef`, `WeightSource`
  (resident pass-through + paged `RefCell` borrow), `with_matrix_rows`,
  `matmul_weight`, tile planner, error mapping `PagedError -> InferenceError`.
* **`crates/inference-core/src/lib.rs`**:
  * `Layer`, `LlamaWeights`, `Model` fields use `WeightRef`; add
    `Model::load_paged` and `paged: Option<RefCell<PagedWeights>>`.
  * `load_llama`: resolve descriptors by name from `HeaderModel`, build
    `WeightRef::Paged`, load small norms; resident path untouched.
  * `forward`: replace direct matrix uses with `matmul_weight` /
    `with_matrix_rows` (embedding rows, Q/K/V/output, gate/up/down, output
    projection). `matmul_pooled`/`matvec_fused` signatures stay.
  * `InferenceError`: add `Weights(PagedError)` or a small owned mapping;
    `PagedError::Cancelled` maps to `InferenceError::Cancelled`. Exhaustive
    matches outside `inference-core` need one new arm (see §6).
  * `memory.rs`: `fill_model_weights` counts only resident small weights +
    metadata for paged models, and cache bytes are reported under the
    existing `MemCategory::StorageCache` (contract 5), not `Weights`.
* **`crates/inference-core/src/qwen35.rs`** (second milestone): same
  `WeightRef` substitution in `DeltaNetWeights`, `AttnWeights`, `Layer`,
  `Qwen35Weights` (`qwen35.rs:87-149`); `Qwen35Weights::load` resolves
  descriptors and loads small/conv tensors through the provider; replace
  `matmul_pooled` calls in `forward_batch` (`:654-877`) and the single-token
  helpers (`:1257-1379`) with the tiled driver; keep `BATCH` scheduling,
  conv/DeltaNet recurrence and cancellation/reset semantics unchanged.
* **`crates/inference-core/src/repack.rs`**: no change for first milestone;
  paged models are never repacked to `Q4_0x4` (descriptor/type check in
  `load_paged`/`adopt_q4_0x4` refuses `WeightRef::Paged` until a row-group
  aligned repack design is approved).
* **Not changed**: `Model::load`, `Session::new`, `prefill`/`decode`
  signatures, resident weight layout, parity vectors, `qwen35` math, sampler.

### 3.4 Zero-copy resident default stays bit-identical

`Model::load(&Gguf)` emits only `WeightRef::Resident`, `weights.paged = None`;
`with_matrix_rows` for `Resident` returns the existing `WeightMatrix` slice
(no tile split when resident path doesn't need it) and `matmul_weight`
delegates straight to the current `matmul_pooled`/`matvec_fused` calls.
Existing token/logit parity tests (all parity vectors, conversation tests,
Qwen3.5 tests) run unchanged and must stay bit-identical. Kbench/repack
callers see no change. A compile-time `no_std` check for the new crate and
changed engine remains part of verification; `paged-weights` is additive and
only instantiated by `load_paged`/hosted demo.

For paged vs resident output: contract 10 requires token ids identical.
Because tiling only partitions output rows and every row is computed by the
same kernel on the same bytes, logits are expected bit-identical as well;
the test gate asserts token-id equality across prompts/lengths and reports
`max_abs_diff` for logits (a nonzero value would be investigated before
melding, never waived for tokens).

---

## 4. Test and demonstration plan

All tests are host-runnable (`cargo test -p paged-weights` plus hosted
driver/tests), and the crate keeps a `no_std` target build check. Every
metric reported in a later step is produced by a named command; no
pre-filled numbers here.

### 4.1 Provider unit tests (`crates/paged-weights`)

Use synthetic GGUF fixtures built in tests (small single-file and split
shards) plus real headers for descriptor parity:

* **Header-only open**: a counting `ShardStore` records every read; assert
  reads stay inside the header region (no tensor byte ever read), peak
  read ≤ 64 KiB window, truncated header/bad magic/oversized tensor count/
  string/array bounds rejected before allocation; descriptor table and
  `llama_config`/`qwen35_config` equal `Gguf::parse` results on fixtures.
* **Split and fragmented**: multi-shard fixture with tensors spread across
  shards, including same-offset tensors in different shards (cache key must
  include shard); split metadata order/count/duplicate/overlap checks;
  many tiny rows/tensors (fragmented) to exercise many frames and eviction
  churn.
* **Row ranges**: block-aligned spans, full tensor, single row, cross-frame
  ranges, rejected misaligned/out-of-range/empty/1-D/unsupported-type spans;
  cache hit/miss accounting and exact byte equality against a reference
  slice store; `max_frame_bytes` too small gives `BudgetTooSmall`; zero
  budget rejected.
* **Pinning and eviction**: pin ranges in one `pin_rows` call while later
  spans force eviction; assert earlier pinned frames are never evicted,
  `pinned_peak_bytes`/`pinned_bytes` track lifecycle, and content is
  unchanged; filling with all-pinned pressure returns `Pinned` with no pin
  leak and no eviction; dropping `PinnedRows` releases pins and a later
  eviction succeeds; `invalidate` never drops pinned frames.
* **Eviction-while-executing**: hold a multi-span lease representing a
  fused projection, trigger eviction pressure through a second span in the
  same `pin_rows`/`prefetch` call (and via internal cache-level test with an
  active pin), verify lease bytes stay valid and equal to the reference;
  verify `pin_rows` error/cancel leaves `pinned_bytes == 0`.
* **I/O failure**: fault-injecting store returns `Device`/`Corrupt` on a
  chosen read, short read/EOF, and size change after open; assert typed
  error with shard/offset, no frame inserted from failed read, cache remains
  coherent, pin rollback, and no panic.
* **Cancellation**: token flips before first read, between spans, and before
  a later span of `pin_rows`; assert `Cancelled`, bounded reads (no read
  after cancellation observed), no leaked pins, and partial frames never
  observed by a lease.
* **Integrity**: header corrupt/truncated/tensor-out-of-range/overlap/
  duplicate/split mismatch rejected at open before any tensor read;
  streaming verification detects a modified shard without residency; with
  per-frame checksum enabled a byte flipped after open produces
  `ChecksumMismatch` on pin; no-checksum default matches existing parity.
* **Allocation discipline**: counting allocator test proves no allocation
  on a repeated hit path (`pin_rows`/lease matrix access) and fallible
  `AllocFailed` is returned (not abort) when a frame reservation fails
  (host test hook), satisfying contract 3.

### 4.2 Engine parity tests

* Resident vs paged on small fixtures (stories260K/stories15M) and real
  `models/smollm2-135m-q4_0.gguf` / `models/qwen3.5-0.8b-q4_0.gguf`:
  prefill/decode with greedy sampling for several fixed prompts and length
  N; assert token ids identical to resident baseline for both; compare
  logits (`max_abs_diff`, expected 0 bits) and report; test tied-embedding
  paths, Llama first then Qwen3.5; test cancellation via `StepHook` during a
  layer/tile matches existing Llama rewind / Qwen3.5 reset semantics; test
  permissions: paged model refuses `adopt_q4_0x4` until supported.
* Default resident regression: existing parity/conversation/Qwen3.5 tests
  run unchanged and must pass bit-identically; `Model::load` allocates the
  same bytes as before.

### 4.3 Hosted demonstration driver (`platform/hosted/src/paged*.rs`)

Replace/extend the prototype CLI (new paged mode) using
`PagedWeights` + `Model::load_paged`; keep no resident `std::fs::read` path
for paged runs. Planned invocation (flags illustrative until step 2):

```sh
cargo run -p hosted -- paged-bench \
  --model models/smollm2-135m-q4_0.gguf \
  --budget-mib 4 --frame-kib 64 --prompt-tokens 16 --gen 16 \
  --backend scalar --verify none
```

and the same for `models/qwen3.5-0.8b-q4_0.gguf` with a small budget (e.g.
8 MiB vs the 447,418,944-byte file / 435,266,816 used tensor bytes, §5).
The run reports baseline vs paged token match, all metrics in §4.4, and a
hard failure if tokens differ or if a paged read error is swallowed.

**Measured proof the model was never fully resident** (model larger than the
resident budget):

1. Instrument the demo with a counting global allocator (host test) and
   record live heap before `open`, peak during `open` + prefill + decode,
   and after teardown; report peak delta attributable to weights/provider
   and separately total process peak. Assert no allocation ≥ the model's
   used tensor bytes / no buffer larger than `max_frame_bytes` (except
   session scratch/KV reported separately), and assert provider
   `resident_bytes <= metadata_bytes + small_weight_bytes + cache_live_bytes`
   with `cache_live_bytes <= budget_bytes` and `pinned_bytes <= budget_bytes`
   at every sample; assert the peak is strictly below the file/tensor size
   (e.g. 8 MiB budget vs 435,266,816 used bytes).
2. Wrap `ShardStore` to record every `(shard, offset, len)` read; assert
   every request is ≤ `max_frame_bytes`, never spans shards, and sum of
   distinct bytes read is consistent with the cache stats.
3. Assert `HeaderModel` metadata bytes are small and reported, and no call
   path touches `std::fs::read` / whole-file `LoadedModel` for the paged run
   (source check + read log).
4. Run with multiple random seeds/prompts and repeated decode to show the
   same bound holds across access patterns.

**Access-pattern matrix**: sequential decode (prompt then generated tokens),
random row-range requests (unit/fuzz), fragmented and split GGUF (synthetic
fixtures and, if `llama.cpp gguf-split` is available, a split real model),
cold cache vs warmed cache; small cache budgets chosen below the model's
used tensor bytes for both real models and above a single layer for a
partial-hit demonstration (to report nontrivial hit rate), plus a budget
below one frame/tile for `BudgetTooSmall` failure path. Real-model runs
use the read-only `models/` symlinks; any generated split fixtures go to a
temp directory, never into the repository.

### 4.4 Metrics to report

For every demonstration row (baseline resident and paged, per model, budget,
frame size, access pattern, verification mode):

* model file bytes, used tensor bytes, logical weight bytes;
* resident bytes breakdown: `metadata_bytes`, `small_weight_bytes`,
  `cache_unpinned_bytes`, `cache_pinned_bytes`, `cache_live_bytes`,
  `pinned_peak_bytes`, `peak_resident_bytes` (peak observed cache + metadata
  + small), cache budget, frame size;
* cache: hits, misses, hit rate (frame hits / requests; also byte hit rate =
  requested bytes served from cache / requested bytes), evictions, frames,
  `bytes_requested`, `bytes_read`, **read amplification = bytes_read /
  bytes_requested**, reads, `max_read_bytes`;
* **storage bytes per token**: `bytes_read / decoded_tokens` for decode;
  for prefill report `bytes_read` per chunk and per prompt token (weights are
  streamed once per chunk, not per token, so state both);
* timing (median of N runs, cold and warm separately, monotonic clock):
  `open_ms` (header-only), prefill ms and ms/token, **TTFT** = `open_ms` +
  prefill time to first sampled token (also report prefill-only TTFT without
  open), decode ms/token and tok/s, tokens_match and logits `max_abs_diff`;
* process peak heap / `resident_bytes` high-water (counting allocator) and
  session memory (KV/scratch, separately from weights);
* storage `FileStore::io_stats` fields (requests, bytes, read_calls,
  max_request_bytes, cache_hits/misses, ns) when the store reports them.

Baseline resident rows report the same timings/tokens (without storage
metrics), and the report must name the exact commands/arguments used to
produce every number.

---

## 5. Estimated storage bytes per decoded token (computed from GGUF headers)

Command (Python 3, run on 2026-12-18 from the repository root; it walks the
GGUF header KV/tensor tables only, never reads tensor data, and sums tensor
byte sizes from GGUF dims × type block layout; `Q4_0` = 18 B / 32 elements,
`F32` = 4 B/element):

```sh
wc -c models/smollm2-135m-q4_0.gguf models/qwen3.5-0.8b-q4_0.gguf
python3 - <<'PY'
import struct
T={'F32':(4,1),'F16':(2,1),'Q4_0':(18,32),'Q8_0':(34,32)}
IDS={0:'F32',1:'F16',2:'Q4_0',8:'Q8_0'}
def scan(path):
    b=open(path,'rb').read(); off=24
    ver,nt,nkv=struct.unpack_from('<IQQ',b,4)
    def s():
        nonlocal off
        n=struct.unpack_from('<Q',b,off)[0]; off+=8
        v=b[off:off+n].decode(); off+=n; return v
    def val(t):
        nonlocal off
        if t in (0,1,7): off+=1
        elif t in (2,3): off+=2
        elif t in (4,5,6): off+=4
        elif t in (10,11,12): off+=8
        elif t==8: off+=8+struct.unpack_from('<Q',b,off)[0]
        elif t==9:
            et,ln=struct.unpack_from('<IQ',b,off); off+=12
            for _ in range(ln): val(et)
            return '<array>'
        return 'scalar'
    for _ in range(nkv):
        s(); t=struct.unpack_from('<I',b,off)[0]; off+=4; val(t)
    ts=[]
    for _ in range(nt):
        name=s(); nd=struct.unpack_from('<I',b,off)[0]; off+=4
        dims=struct.unpack_from('<'+'Q'*nd,b,off); off+=8*nd
        ty=struct.unpack_from('<I',b,off)[0]; off+=4
        off+=8  # tensor offset
        tn=IDS[ty]; bs,be=T[tn]; ne=1
        for d in dims: ne*=d
        ts.append((name,dims,tn,ne//be*bs))
    return len(b),ts
for p in ['models/smollm2-135m-q4_0.gguf','models/qwen3.5-0.8b-q4_0.gguf']:
    flen,ts=scan(p)
    used=[t for t in ts if 'nextn' not in t[0]]
    d={t[0]:t for t in used}
    emb=d['token_embd.weight']; row=emb[1][0]//32*18
    tied='output.weight' not in d
    out=emb[3] if tied else d['output.weight'][3]
    mats=[t for t in used if t[0] not in ('token_embd.weight','output.weight')
          and len(t[1])==2 and t[2] in ('Q4_0','Q8_0','F16')]
    small=[t for t in used if t[0] not in ('token_embd.weight','output.weight')
           and not (len(t[1])==2 and t[2] in ('Q4_0','Q8_0','F16'))]
    total=row+sum(t[3] for t in mats)+sum(t[3] for t in small)+out
    print(p, 'file_bytes',flen,'used_tensor_bytes',sum(t[3] for t in used),
          'tied_output',tied,'embed_row',row,'output_projection',out,
          'layer_matrices',sum(t[3] for t in mats),'small_vectors',sum(t[3] for t in small),
          'per_decoded_token',total)
PY
```

Recorded output of the header scan (HEADER COMPUTED):

| model | file bytes | used tensor bytes | layers | tied output | embedding row | output projection | layer matrices | small vectors (norms/SSM) | per decoded token |
|---|---:|---:|---:|---|---:|---:|---:|---:|---:|
| SmolLM2-135M Q4_0 (`llama`) | 77,570,592 | 75,785,472 | 30 | yes | 324 | 15,925,248 | 59,719,680 | 140,544 | **75,785,796 B (72.27 MiB)** |
| Qwen3.5-0.8B Q4_0 (`qwen35`) | 447,418,944 | 435,266,816 | 25 (18 recurrent + 7 attention) | yes | 576 | 143,032,320 | 290,230,272 | 2,004,224 | **435,267,392 B (415.10 MiB)** |

Header facts from the same scan: SmolLM2 has 272 tensors (211 Q4_0, 61 F32),
Q4_0 bytes 75,644,928, F32 bytes 140,544, per-layer total 1,995,264 B each.
Qwen3.5 has 299 tensors (159 Q4_0, 140 F32), Q4_0 bytes 434,442,240, F32 bytes
2,016,512; 4 `blk.24.nextn.*` tensors (1,191,936 B total, including a
1,179,648 B Q4_0 projection) exist in the file but are not loaded/touched by
the engine, so they are excluded from used/per-token figures; loaded-layers
per-layer totals are 12,216,960 B (recurrent) or 10,332,160 B (attention).
Both models have no `output.weight`; logits use `token_embd.weight` (tied),
which is why the output projection streams the whole embedding matrix every
token.

Interpretation (derived from the table, not a measurement):

* **Per decoded token, no cross-token reuse:** all 2-D matrices are streamed
  once per token for matvec (embedding output projection included), plus one
  embedding row lookup and the small vectors. SmolLM2-135M: **75,785,796 B
  per token** (≈ 72.27 MiB; 73.4% of the file size and 100.0% of used tensor
  bytes + one 324 B row). Qwen3.5-0.8B: **435,267,392 B per token** (≈ 415.10
  MiB; 97.3% of the file size, 100.0% of used tensor bytes + one 576 B row).
  In both models the tied output projection alone is 15,925,248 B / 143,032,320 B
  per token (21.0% / 32.9% of the per-token figure).
* **With a cache:** a cache smaller than the per-token sequential working set
  gives near-zero reuse under LRU for the layer sweep (each token scans the
  matrices in the same order, evicting the start before reuse), so storage
  bytes/token approaches the table figure while paying frame boundary
  effects. A cache large enough to retain some layers/small vectors reduces
  traffic by the hit fraction; the small-vector bytes and embedding lookup
  row are the first bytes that stay warm. Prefill batches read each matrix
  once per 16-token chunk (see `PREFILL_BATCH`, `lib.rs:432`), so storage
  bytes per prefill token are lower than the decode figure; the demo reports
  both. Actual hit rates, read amplification (fetch-level 1.0 per frame),
  and bytes/token will be measured in step 2, not assumed here.

If a future engine drops the last-layer nextn tensors or un-ties output, the
per-token output projection term changes; the command above is the single
source for updating the table.

---

## 6. Ownership notes and open questions for orchestrator review

* **Step 1 scope:** this commit only adds `docs/phase20/paged-inference.md`;
  no code outside P's Wave 3 ownership was touched.
* **Needed outside P ownership during later steps** (reporting, not doing):
  1. `crates/model-format`: expose a header-only metadata parser and
     `llama_config_from_header` (mirroring the existing
     `qwen35_config_from_header`, `crates/model-format/src/lib.rs:1042`) or
     approve `paged-weights` carrying its own validated header extractor.
  2. `crates/model-store/src/provider.rs`: the old `PagedWeightProvider`
     sketch (`:85-104`) is superseded; owner should either deprecate/re-export
     the canonical types from `crates/paged-weights` or leave it untouched
     as a sketch (P does not edit `model-store` in Wave 3).
  3. Exhaustive `InferenceError` matches outside `inference-core` (e.g.
     `crates/tui/src/engine.rs:242-248` and any other crate) need a new arm
     if `InferenceError::Weights(..)` is added.
  4. `crates/inference-core/src/weights.rs`, `lib.rs`, `qwen35.rs`,
     `memory.rs`: only after orchestrator review of the seam in §3; P owns
     no `inference-core` files in Wave 3's table ("any `inference-core`
     weight-access seam only after orchestrator review").
  5. `kernel/src/*` / Android / TUI do not need changes for the step-2
     demo (hosted only); optional paged selection in frontends is out of
     scope for 20F F1–F3 unless the mission adds it.
* **Decision requested from review:**
  1. Approve `crates/paged-weights` as the owner of `HeaderModel`,
     `PagedWeights`, `RowSpan`, `PinnedRows`, `PagedStats`, `PagedError`
     (crate in P's ownership) and `inference-core` depending on it (vs a
     `MatrixSource` trait defined in `inference-core`).
  2. Approve the row-range frame cache (exact `RowSpan` frames, read
     amplification 1 per fetch, no page over-fetch) vs a fixed-page cache
     with copy-out; the design recommends row-range frames to avoid the
     prototype's full-matrix scratch copy and to make block-aligned pinning
     natural.
  3. Approve loading small 1-D/conv/SSM tensors once as resident `Vec<f32>`
     (reported separately, never 2-D matrices) vs paging them too.
  4. Approve `Model::load_paged` owning `RefCell<PagedWeights>` inside
     `Model` to keep `Session<'m,'a>` and all `Session::new` call sites
     unchanged.
  5. Approve the extra gated test/demo scope (`platform/hosted/src/paged*.rs`,
     counting allocator, split/fragmented fixtures in a temp dir) and the
     §4.4 metrics list for the step-2 results section.
* **Open questions:** (a) whether split-GGUF demonstration should generate
  split copies of the real models under `tools/models/.cache/` (git-ignored)
  or only synthetic split fixtures; (b) whether a per-frame checksum is
  required for 20F F3 integrity or streaming SHA-256 verification plus
  truncation/bounds checks suffices; (c) whether `Q4_0x4` repacking in paged
  mode is in scope for 20F or deferred.

---

## Appendix: source citations used in this design

* `platform/hosted/src/paged.rs:1-9` prototype disclaimer; `:56-64`
  constructor with resident base pointer; `:82-105` full-matrix scratch
  copy; `:134-142` deferred error; `:158-174` resident pointer offset +
  whole-matrix `WeightMatrix`; `:176-194` resident fallback; `:197-261`
  intercepted methods; `:400-404` whole-file read + `Model::load`;
  `:441-456` baseline vs paged on resident bytes; `:263-288` CLI defaults
  including 16 MiB budget / 256 KiB block.
* `crates/model-store/src/cache.rs:39-46,73-112,129-142,176-179` fixed-block
  LRU, copy-out, eviction, invalidation; `crates/model-store/src/load.rs:94-133,246-299`
  resident whole-model/shard allocation; `crates/model-store/src/reader.rs:84-204`
  64 KiB `ReadWindow`; `crates/model-store/src/inspect.rs:21-49` bounded
  inspect limits; `crates/model-store/src/split.rs:69` split header
  validation; `crates/model-store/src/provider.rs:15-22,85-104` design-only
  sketch.
* `crates/storage-api/src/lib.rs:121-179` `FileStore` (`read_at`, `size`,
  `io_stats`), `:16-33` `StorageError`, `:60-99` `IoStats`.
* `crates/model-format/src/lib.rs:208-226` `TensorInfo` (shard/offset/dims/
  type), `:738-835` `Gguf::parse_shards` split rules, `:837-860`
  `LlamaConfig::from_gguf`, `:1042-1046` `qwen35_config_from_header`.
* `crates/compute/src/lib.rs:34-105` `GgmlType` block geometry/`row_bytes`;
  `:116-218` `WeightMatrix` zero-copy view and `dequantize_row`; `:623`
  row-group constant.
* `crates/inference-core/src/lib.rs:48-62` `InferenceError`; `:70-104`
  `Layer`/`LlamaWeights`/`Arch`/`Model`; `:132-146` `load_matrix`;
  `:210-228` `load_norm` copies to `Vec<f32>`; `:232-240` `Model::load`;
  `:269-345` `load_llama`; `:387-428` `StepHook`; `:430-432` `PREFILL_BATCH`;
  `:625-704` `matmul_pooled`; `:733-775` `matvec_fused`; `:1092-1485`
  `forward` (embedding row `:1139-1142`, norms `:1148-1157`, projections,
  output `:1448-1480`); `crates/inference-core/src/memory.rs:97` session
  memory fill.
* `crates/inference-core/src/qwen35.rs:87-149` Qwen3.5 weight structs;
  `:180-300` load; `:568-877` `forward_batch`; `:1035-1379` single-token
  attention/DeltaNet paths.


---

## 7. Step 2 implementation status and measured results

The design in §2 was approved with these decisions: D1 `inference-core` may
depend on `crates/paged-weights` (no `MatrixSource` trait); D2 exact row-range
frames (read amplification 1 per fetch); D3 small 1-D/conv/SSM tensors load
once as resident `Vec<f32>` and are reported as `small_weight_bytes`; D4
`Model` stays `Send + Sync` and does not hold the provider (the provider is
owned by the Session/driver; `Model<'static>: Send + Sync` will be asserted
in the engine step); D5(a) synthetic split/fragmented fixtures in a temp dir,
(b) streaming SHA-256 verification at open plus size/bounds/short-read checks
suffice (no per-frame checksum), (c) `Q4_0x4` repacking in paged mode is
deferred (`read_small_f32`/spans reject it; original `Q4_0` bytes are served).

### 7.1 Implemented (evidence: SOURCE VERIFIED / HOST TESTED)

* `crates/paged-weights`: `#![no_std]`, `extern crate alloc`,
  `#![forbid(unsafe_code)]`; depends on `storage-api`, `compute`,
  `model-format`. Contains `HeaderModel` (header-only descriptors, split
  validation, `llama_config`/`qwen35_config`), `HeaderLimits`,
  `ShardStore`, `FileStoreShards`, `PagedWeights`, `RowSpan`,
  `CacheConfig`, `PinnedRows`, `PagedStats`, `PagedError`, `CancelToken`,
  `IntegrityPolicy`/`Integrity`, `open_verified` streaming SHA-256, and
  `read_small_f32`. Header parsing uses a bounded 64 KiB window and never
  reads a tensor byte; string arrays (tokenizer vocabulary) are skipped by
  advancing the position; only small fixed arrays needed by config
  validation (e.g. Qwen3.5 rope sections / recurrent layers) are retained.
* `crates/model-format`: additive `llama_config_from_header` (mirrors
  `qwen35_config_from_header`; `LlamaConfig::from_gguf` now shares the same
  validation path).
* Tests (`cargo test -p paged-weights`): 20 tests across unit and integration
  binaries (`src/lib.rs` unit tests, `tests/header.rs`, `tests/provider.rs`,
  `tests/alloc.rs`, `tests/fs_adapter.rs`) covering header-only open and
  descriptor/config parity with `Gguf::parse`, corrupt/truncated/overlap/
  duplicate/split-mismatch rejection, split shards with identical offsets,
  fragmented tensors with bounded eviction, row-range validation and
  accounting, pin/eviction semantics (pinned frames never evicted, rollback,
  `invalidate` refuses while pinned), I/O fault injection
  (`Device`/`Corrupt`/short-read/truncated file), cancellation before a read
  and between spans with pin release, zero allocation on a repeated hit path,
  fallible `AllocFailed` on frame allocation failure, and a temp-dir split
  fixture through `FileStoreShards`.
* `platform/hosted/src/paged_stream.rs` (included from `paged.rs`) streams
  every 2-D matrix of a model through `PagedWeights` in row tiles, re-reads
  each exact row range from the shard file (bounded buffer, never the whole
  file) and fails on any byte mismatch. `bmllm paged-bench` dispatches to it.
  A dedicated `paged-bench` binary (`src/paged_cli.rs`)
  wraps the same run with `benchmark::alloc_counter::CountingAlloc` and
  prints process peak heap bytes.

### 7.2 Implementation notes / deviations from the §2 sketch

* `PinnedRows::matrix(i)` returns `WeightMatrix<'_>` by value (a Copy view)
  rather than `&WeightMatrix<'_>`: safe Rust cannot store a self-referential
  matrix inside the lease while also mutably borrowing the provider, and the
  value return still passes a `&WeightMatrix` to kernels without copying
  bytes or allocating.
* `ShardStore` adds `fn shard_count(&self) -> u32` so `HeaderModel::open` can
  discover split shards. Short reads/EOF are reported as
  `StorageError::Corrupt(SHORT_READ)` and mapped to `PagedError::Truncated`
  (the trait keeps the designed `StorageError` return type).
* `PagedWeights` owns `Box<dyn ShardStore + 'a>`; `FileStoreShards<'a>`
  borrows the caller's `FileStore`. `PinnedRows` has two lifetimes
  (`'p` lease borrow, `'a` store lifetime).
* `open_verified(store, config, limits, expected: &[Option<&str>], policy)`
  takes optional per-shard lowercase hex digests (read from sidecars by the
  caller) because `ShardStore` has no file paths. `RequireSidecar` with a
  missing digest returns `PagedError::BadHeader("missing sha256 sidecar")`;
  a digest mismatch returns `PagedError::ChecksumMismatch { shard, offset: 0 }`.
* `crates/model-store/src/provider.rs` is untouched and remains a
  design-only sketch superseded by this crate (Wave 3 ownership).
* Manifest/wiring edits outside P's table were required and are reported:
  workspace `Cargo.toml` (new member + workspace dependency),
  `platform/hosted/Cargo.toml` (dependency, `paged-bench` bin,
  `default-run = "bmllm"` so `cargo run -p platform-hosted -- paged-bench`
  keeps selecting `bmllm`), and `tools/ci/nostd.sh` `no-std-core` list.
  `platform/hosted/src/main.rs` was not edited (it already routes
  `paged-bench` to `platform_hosted::paged::run_cli`); its `USAGE` text still
  shows the old prototype flags and is a follow-up for its owner.
* The main `bmllm` binary's global counting allocator lives in
  `platform/hosted/src/bench.rs` (`static ALLOC`, private, outside P
  ownership). `bmllm paged-bench` reports the provider's accounted
  `peak_resident_bytes`; the separate `paged-bench` binary reports the
  counting-allocator process peak. Sharing `bench.rs`'s allocator with the
  main CLI requires an out-of-ownership follow-up.

### 7.3 Measured results (HOST TESTED)

Command (debug build, repository root):

```sh
cargo run -q -p platform-hosted --bin paged-bench -- \
  --model models/smollm2-135m-q4_0.gguf --budget-mib 4 --frame-kib 64 --verify none
```

Recorded output:

```
paged-bench model=models/smollm2-135m-q4_0.gguf shards=1 file_bytes=77570592 tensors=272 matrices=211 matrix_bytes=75644928 budget_bytes=4194304 frame_bytes=65536 verify=none
weights_verified: bytes=75644928 rows=204672 row_ranges=1204 mismatches=0
open_ms=9.108 stream_ms=268.143 read_amplification=1.0000
paged_stats: hits=0 misses=1204 evictions=1137 bytes_requested=75644928 bytes_read=75644928 reads=1204 max_read_bytes=65448 cache_live_bytes=4151736 pinned_bytes=0 pinned_peak_bytes=65448 frames=67 metadata_bytes=40100 small_weight_bytes=0
resident_bytes: metadata_bytes=40100 small_weight_bytes=0 cache_unpinned_bytes=4151736 cache_pinned_bytes=0 cache_live_bytes=4151736 pinned_peak_bytes=65448 peak_resident_bytes=4228772
storage_io_stats: none
paged_bench_summary: shards=1 file_bytes=77570592 matrices=211 matrix_bytes=75644928 row_ranges=1204 bytes_verified=75644928 open_ms=9.108 stream_ms=268.143
counting_allocator: peak_heap_bytes=4340996 live_heap_bytes_at_exit=1966 alloc_calls=6082
```

The same run with `--verify sha256` streamed the SHA-256 digest
`49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1` (and
reported `integrity shard=0 status=unverified` because no sidecar exists);
`shasum -a 256 models/smollm2-135m-q4_0.gguf` printed the same digest. The
counting-allocator peak (4,340,996 B) is below the matrix bytes
(75,644,928 B); every one of the 1,204 frame fetches had
`read_amplification = 1.0000` and all 75,644,928 matrix bytes matched the
resident file bytes exactly.

Command: `bmllm paged-bench` via the default binary:

```sh
cargo run -q -p platform-hosted -- paged-bench --model models/smollm2-135m-q4_0.gguf --budget-mib 4 --frame-kib 64 --verify none
```

printed the same `paged_stats`, `resident_bytes` (`peak_resident_bytes=4228772`)
and `weights_verified: bytes=75644928 rows=204672 row_ranges=1204 mismatches=0`
(`open_ms=9.603 stream_ms=273.791` on that run).

No `std::fs::read` of the model is used by the paged run: header parsing and
frame reads go through `ShardStore`/`FileStoreShards`; verification uses a
bounded 64 KiB comparison buffer reading one row range at a time from a
`File` handle.

### 7.4 Verification commands run

* `cargo fmt --all`
* `cargo clippy --workspace --all-targets -- -D warnings`
* `cargo test -p paged-weights` — all tests pass (2 unit + 1 alloc + 1
  fs_adapter + 7 header + 9 provider).
* `cargo test -p model-format` — all tests pass.
* `cargo build --release --target aarch64-unknown-none -p paged-weights` —
  pass (no_std target).


---

## 8. Step 3 implementation: Llama engine seam (D4)

### 8.1 What changed

* New `crates/inference-core/src/weights.rs`:
  * `WeightRef<'a> { Resident(WeightMatrix<'a>), Paged { id, desc } }` with
    `ty/rows/cols/is_paged/resident/resident_mut/len_bytes`.
  * `matmul_weight`: resident matrices call the existing `matmul_pooled`
    unchanged (bit-identical resident path; `matvec_fused` stays at the
    original call sites for resident `c == 1`). Paged matrices are pinned one
    canonical row tile at a time (`tile_rows = floor(max_frame_bytes /
    row_bytes)`, rounded down to a multiple of 4 when >= 4), checked against
    the `StepHook` before each tile fetch, and each tile is multiplied per
    token into `out[t*rows + start..end]`. Embedding rows use
    `dequantize_token_row` (one-row pin or resident `dequantize_row`).
  * `map_paged_error` maps provider failures into existing `InferenceError`
    variants (no new variant this wave): `Cancelled -> Cancelled`,
    `AllocFailed -> AllocFailed`, budget/pin exhaustion ->
    `OutOfMemoryBudget { requested: needed }`, header/split/I/O/checksum ->
    `Model(InvalidConfig("..."))`, missing/unsupported/shape/range errors to
    the matching `GgufError`.
  * `Session::prefill_paged` / `Session::decode_paged` take
    `&mut PagedWeights<'_>` (provider owned by the caller / paged forward
    driver) and drive the same `forward` body with Llama chunking, input
    validation and cancellation semantics.
* `crates/inference-core/src/lib.rs`:
  * `Layer`/`LlamaWeights` matrix fields are `WeightRef<'a>`.
  * `Model::load_paged(provider: &mut PagedWeights<'_>) -> Result<Model<'static>, InferenceError>`
    validates the header (`architecture == "llama"`, `llama_config`),
    resolves every tensor to a `WeightRef::Paged` descriptor, loads the small
    norms once via `read_small_f32`, and never owns the provider.
  * `pub fn is_paged(&self)`; compile-time assertion
    `Model<'static>: Send + Sync` (D4).
  * `forward` takes `Option<&mut PagedWeights<'_>>` and routes embedding,
    Q/K/V, output, gate/up, down and final logits projection through the
    weight helpers; existing `prefill`/`decode` pass `None` and keep the
    resident fused/pooled path bit-identical. Session struct,
    `SessionOptions`, KV storage and attention code are untouched.
  * `Model::load_paged` refuses non-Llama architectures (including Qwen3.5)
    with `InferenceError::Model(GgufError::InvalidConfig(...))`;
    `prefill_paged`/`decode_paged` also refuse Qwen3.5 state.
  * `for_each_matrix_mut` keeps its resident `&mut WeightMatrix` visitor;
    paged models return `InvalidConfig("paged weights cannot be modified in
    place")`, so `adopt_q4_0x4` refuses paged models (D5c). `kbench` skips
    paged models (returns zero cases); `memory.rs` and `repack.rs` needed no
    edits.
* `crates/paged-weights/src/header.rs`: additive `HeaderModel::architecture()`
  accessor used by `load_paged`.
* `platform/hosted/src/paged_stream.rs`: new `paged-bench run` mode
  (also reachable as `bmllm paged-bench run`) runs real Llama inference via
  `Model::load_paged` + `Session::prefill_paged`/`decode_paged` and reports
  timings, storage bytes/token, hit rate, evictions and resident bytes.
  Prompt tokens are supplied with `--prompt-ids` so the paged run never reads
  the whole GGUF for a resident tokenizer; the ids used below were obtained
  with the separate command
  `cargo run -q --release -p platform-hosted -- tokenize --model models/smollm2-135m-q4_0.gguf --text 'Once upon a time' --ids`
  -> `[6403, 1980, 253, 655]`.
* `platform/hosted/src/main.rs`: stale prototype `USAGE` text replaced with
  the current `paged-bench` flags and the `paged-bench run` form. No other
  `main.rs` logic changed.
* `platform/hosted/src/paged_cli.rs`: dispatches `run` to the paged inference
  driver and keeps the counting-allocator peak line.
* New test `platform/hosted/tests/paged_parity.rs` (real SmolLM2 Q4_0 release
  parity + Qwen3.5 refusal) and a debug synthetic Llama fixture test in
  `crates/inference-core/src/weights.rs` (20-token multi-chunk prompt,
  resident vs paged tokens/logits, paged repack refusal, hook cancellation).

### 8.2 Measured results (HOST TESTED, release)

Synthetic fixture (`cargo test -p inference-core --lib weights::tests -- --nocapture`):

```
synthetic paged: max_logit_abs_diff=0 hits=0 misses=388 evictions=384 reads=388 bytes_read=44416 peak_resident_bytes=4627 small_weight_bytes=160 metadata_bytes=3955 model_weight_bytes=5024
```

Real model parity (`cargo test --release -p platform-hosted --test paged_parity -- --nocapture`,
SmolLM2-135M Q4_0, 4 MiB budget / 64 KiB frames, 64 greedy tokens):

```
paged_parity: tokens_match=true max_logit_abs_diff=0.000000000 prompt_tokens=4 generated=64 open_ms=2.936 prefill_ms=21.846
paged_parity_stats: hits=0 misses=77251 evictions=77187 bytes_requested=4841297100 bytes_read=4841297100 reads=77251 max_read_bytes=64800 cache_live_bytes=4131648 pinned_bytes=0 pinned_peak_bytes=64800 frames=64 metadata_bytes=40100 small_weight_bytes=140544
paged_parity_resident: metadata_bytes=40100 small_weight_bytes=140544 cache_unpinned_bytes=4131648 cache_pinned_bytes=0 cache_live_bytes=4131648 pinned_peak_bytes=64800 peak_resident_bytes=4374824
paged_parity_heap: counting_alloc_peak_delta=8375114 live_delta=8312412 model_weight_bytes=75785472 budget_bytes=4194304 frame_bytes=65536
```

Provider weight-resident peak is **4,374,824 B** (`metadata 40,100 + small
norms 140,544 + live cache 4,131,648`) vs **75,785,472 B** logical model
weight bytes; the counting-allocator delta around the paged pass
(**8,375,114 B**) additionally includes session KV/scratch and stays far below
the model bytes. Token ids and logits were identical to the resident run
(`max_logit_abs_diff = 0`).

Hosted paged inference (`cargo run -q --release -p platform-hosted --bin
paged-bench -- run --model models/smollm2-135m-q4_0.gguf --budget-mib 4
--frame-kib 64 --prompt-ids 6403,1980,253,655 --gen 64`):

```
paged-run model=models/smollm2-135m-q4_0.gguf shards=1 file_bytes=77570592 model_weight_bytes=75785472 budget_bytes=4194304 frame_bytes=65536 workers=10 backend=aarch64 context_len=128 prompt_tokens=4 gen=64
tokens=[28, 260, 905, 436, 253, 1035, 896, 1379, 30, 1385, 592, 787, 5989, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444, 28, 787, 13444]
timings_ms: open=5.208 model_load=0.952 prefill=25.136 ttft=31.745 decode_total=1050.765 decode_per_token=16.679 prefill_tok_s=159.13 decode_tok_s=59.96
storage: prefill_bytes=75646224 decode_bytes=4765650876 bytes_per_prefill_token=18911556 bytes_per_decode_token=75645252 total_bytes_read=4841297100 bytes_requested=4841297100 reads=77251 read_amplification=1.0000
cache: hits=0 misses=77251 hit_rate=0.000000 evictions=77187 max_read_bytes=64800 frames=64 cache_live_bytes=4131648 pinned_bytes=0 pinned_peak_bytes=64800
resident_bytes: metadata_bytes=40100 small_weight_bytes=140544 cache_unpinned_bytes=4131648 cache_pinned_bytes=0 cache_live_bytes=4131648 pinned_peak_bytes=64800 peak_resident_bytes=4374824
storage_io_stats: none
counting_allocator: peak_heap_bytes=11052798 live_heap_bytes_at_exit=2065 alloc_calls=310384
```

TTFT = `open + model_load + prefill` ≈ 31.745 ms (prefill 159.13 tok/s,
decode 59.96 tok/s on this host, 10 workers, aarch64 backend); storage bytes
per decoded token = 75,645,252 B (matrix sweep 75,644,928 B + embedding row
324 B) and per prefill token of the 4-token chunk = 18,911,556 B (chunk
streams matrices once); hit rate 0 with a 4 MiB cache smaller than the
sweep working set; 77,187 evictions; `read_amplification = 1.0000`.
`counting_allocator peak_heap_bytes` (11,052,798 B) includes the paged
session scratch/KV plus provider; the provider's own resident peak is
4,374,824 B vs 75,785,472 B model weight bytes.

Commands run in this step: `cargo fmt --all`, `cargo clippy --workspace
--all-targets -- -D warnings` (pass), `cargo test -p inference-core` (all
pass incl. new synthetic paged test), `cargo test -p paged-weights` (all
pass), `cargo test --release -p inference-core --test qwen35_parity` (4
passed), `cargo test --release -p platform-hosted --test parity --test
engine_parity` (parity 1 passed, engine_parity 3 passed), `cargo test
--release -p platform-hosted --test paged_parity` (2 passed),
`tools/ci/nostd.sh no-std-core` (pass).

### 8.3 Out-of-ownership edits reported

Required mechanical edits outside the Wave 3 P row: `kbench.rs` adapted to
`WeightRef::resident()` (paged models return zero kbench cases);
`inference-core/Cargo.toml` adds `paged-weights` dependency (D1) and
`storage-api` dev-dependency for the synthetic `ShardStore`; Cargo.lock;
`platform/hosted/Cargo.toml`/`src/paged_cli.rs` from step 2; `main.rs` USAGE
line as requested; new test file `platform/hosted/tests/paged_parity.rs`.
`memory.rs` was left untouched (paged-model ledger accounting remains a
follow-up); `Session`/`SessionOptions`/KV/attention code and
`matmul_pooled`/`fused_chunk` internals were not modified.

---

## 9. Step 4 implementation: Qwen3.5 paged engine + ledger

### 9.1 What changed (SOURCE VERIFIED / HOST TESTED)

* `crates/inference-core/src/qwen35.rs`:
  * Large matrices in `DeltaNetWeights` (`qkv_gate`, `beta_alpha`,
    `ssm_out`), `AttnWeights` (`q`, `k`, `v`, `out`), `Layer`
    (`ffn_gate`, `ffn_up`, `ffn_down`) and `Qwen35Weights` (`token_embd`,
    `output`) are `WeightRef<'a>`. Resident `Qwen35Weights::load` wraps each
    `WeightMatrix` in `WeightRef::Resident` with no other change, so the
    resident path stays bit-identical. Small conv/SSM/norm tensors
    (`ssm_conv1d.weight`, `ssm_a`, `ssm_dt.bias`, `ssm_norm`, `q_norm`,
    `k_norm`, layer/output norms) stay resident `Vec<f32>` (decision D3).
  * New `Qwen35Weights::load_paged` resolves every large matrix to a
    `WeightRef::Paged` descriptor from the header (`paged_matrix` /
    `paged_layer_matrix`) and reads the small vectors once through
    `PagedWeights::read_small_f32`; returned logical `weight_bytes()` equals
    the resident model's.
  * `forward_batch` obtains embedding rows via `dequantize_token_row` and
    calls the row-tiled `matmul_weight` driver for every projection and the
    output logits projection, for both paged and resident weights (resident
    delegates straight to `matmul_pooled`). `BATCH` scheduling, conv,
    DeltaNet recurrence and attention math are unchanged; cancellation/reset
    semantics match the resident Qwen3.5 path.
  * `Qwen35Weights::for_each_matrix_mut` visits `WeightRef`s and refuses
    paged weights with `InvalidConfig`, so `adopt_q4_0x4` / Q4_0x4 repack
    stays refused for paged Qwen3.5 models.
* `crates/inference-core/src/weights.rs`:
  * `Session::prefill_paged` / `Session::decode_paged` now dispatch
    Qwen3.5 (`BATCH`-sized chunks, logits only on the final chunk) through
    `forward_qwen35` with the caller's provider; Llama paged paths are
    unchanged.
  * `matmul_weight` bit-identical resident delegation is unchanged.
* `crates/inference-core/src/memory.rs`:
  * `fill_model_weights` returns zero weight bytes for paged models instead
    of the full logical file size (resident models unchanged).
  * New `fill_paged_model_weights(stats, budget_bytes, out)` reports paged
    weights honestly: `Weights` = frame-cache bytes in use
    (`cache_live_bytes`, capped at `budget_bytes`) + resident small tensors
    (`small_weight_bytes`); `Metadata` = provider `metadata_bytes`;
    `RepackedWeights` = 0; `StorageCache` stays 0 (no double count).
  * New synthetic unit test
    `memory::tests::paged_model_ledger_counts_resident_bytes_not_file_size`.
* `platform/hosted/src/paged_stream.rs`: `paged-bench run` usage text now
  says Llama or Qwen3.5.
* `platform/hosted/tests/paged_parity.rs`: the old Qwen3.5 refusal test is
  replaced by the real `qwen3.5-0.8b-q4_0` release parity test (64 MiB
  budget, 64 KiB frames, 4-worker `ThreadPool`, tokenizer prompt
  `"Once upon a time"` -> `[12162, 5028, 264, 854]`, 64 greedy tokens):
  asserts token-id equality, logit max abs diff, Q4_0x4 refusal, zero pinned
  bytes, provider peak resident below weight bytes, and counting-allocator
  peak below weight bytes.

### 9.2 Measured results (HOST TESTED)

Synthetic Qwen3.5 fixture (debug):

```sh
cargo test -p inference-core --lib \
  qwen35::tests::synthetic_paged_qwen35_matches_resident_tokens_and_logits -- --nocapture
```

Recorded output (20-token multi-chunk prompt, 8 more greedy tokens, 4-worker
threaded pool, 512 B budget / 128 B frames):

```
synthetic paged qwen35: max_logit_abs_diff=0 hits=8 misses=1396 evictions=1392 reads=1396 bytes_read=167168 peak_resident_bytes=6777 small_weight_bytes=800 metadata_bytes=5465 model_weight_bytes=17440
```

Paged ledger unit test:

```sh
cargo test -p inference-core --lib \
  memory::tests::paged_model_ledger_counts_resident_bytes_not_file_size -- --nocapture
```

Recorded output:

```
paged ledger: weights=608 metadata=2726 logical_weight_bytes=2400 budget=512 cache_live=512 small=96
```

Real `qwen3.5-0.8b-q4_0.gguf` paged parity (release, single test thread so
the counting allocator is not shared with another test):

```sh
cargo test --release -p platform-hosted --test paged_parity qwen35 \
  -- --nocapture --test-threads=1
```

Recorded output:

```
qwen35_paged_parity: tokens_match=true max_logit_abs_diff=0.000000000 prompt_tokens=4 generated=64 workers=4 open_ms=15.409 prefill_ms=158.486
qwen35_paged_parity_stats: hits=0 misses=423107 evictions=422066 bytes_requested=27068241600 bytes_read=27068241600 reads=423107 max_read_bytes=64512 cache_live_bytes=67101696 pinned_bytes=0 pinned_peak_bytes=64512 frames=1041 metadata_bytes=52799 small_weight_bytes=1993984
qwen35_paged_parity_resident: metadata_bytes=52799 small_weight_bytes=1993984 cache_unpinned_bytes=67101696 cache_pinned_bytes=0 cache_live_bytes=67101696 pinned_peak_bytes=64512 peak_resident_bytes=69149055
qwen35_paged_parity_heap: counting_alloc_peak_delta=94617737 live_delta=94616991 model_weight_bytes=424934656 budget_bytes=67108864 frame_bytes=65536
```

Token ids and logits are identical to resident (`max_logit_abs_diff = 0`);
provider resident peak is **69,149,055 B** (`metadata 52,799 + small
1,993,984 + live cache 67,101,696`, cache budget 67,108,864 B) vs
**424,934,656 B** model weight bytes; counting-allocator peak delta around
the paged phase is **94,617,737 B**. The SmolLM2 parity test in the same
binary still passes unchanged (tokens match, `max_logit_abs_diff = 0`).

Hosted `paged-bench run` on Qwen3.5 (prompt ids from
`cargo run -q --release -p platform-hosted -- tokenize --model
models/qwen3.5-0.8b-q4_0.gguf --text 'Once upon a time' --ids` ->
`[12162, 5028, 264, 854]`):

```sh
cargo run -q --release -p platform-hosted --bin paged-bench -- run \
  --model models/qwen3.5-0.8b-q4_0.gguf --budget-mib 64 --frame-kib 64 \
  --prompt-ids 12162,5028,264,854 --gen 64
```

Recorded output:

```
paged-run model=models/qwen3.5-0.8b-q4_0.gguf shards=1 file_bytes=447418944 model_weight_bytes=424934656 budget_bytes=67108864 frame_bytes=65536 workers=10 backend=aarch64 context_len=128 prompt_tokens=4 gen=64
tokens=[11, 1017, 557, 264, 3777, 855, 6725, 8254, 13, 8254, 995, 264, 1546, 3175, 30490, 13, 1216, 9939, 310, 1432, 440, 780, 4627, 13, 3648, 1834, 11, 8254, 6426, 310, 1432, 440, 780, 4627, 13, 198, 3833, 1834, 11, 8254, 6426, 310, 1432, 440, 780, 4627, 13, 198, 3833, 1834, 11, 8254, 6426, 310, 1432, 440, 780, 4627, 13, 198, 3833, 1834, 11, 8254]
timings_ms: open=26.482 model_load=2.779 prefill=155.585 ttft=186.891 decode_total=7263.847 decode_per_token=115.299 prefill_tok_s=25.71 decode_tok_s=8.67
storage: prefill_bytes=422942976 decode_bytes=26645298624 bytes_per_prefill_token=105735744 bytes_per_decode_token=422941248 total_bytes_read=27068241600 bytes_requested=27068241600 reads=423107 read_amplification=1.0000
cache: hits=0 misses=423107 hit_rate=0.000000 evictions=422066 max_read_bytes=64512 frames=1041 cache_live_bytes=67101696 pinned_bytes=0 pinned_peak_bytes=64512
resident_bytes: metadata_bytes=52799 small_weight_bytes=1993984 cache_unpinned_bytes=67101696 cache_pinned_bytes=0 cache_live_bytes=67101696 pinned_peak_bytes=64512 peak_resident_bytes=69149055
storage_io_stats: none
counting_allocator: peak_heap_bytes=96048802 live_heap_bytes_at_exit=2067 alloc_calls=1696891
```

Results table (SmolLM2 row from the step 3 command in §8.2; Qwen3.5 row from
the two commands above):

| model | file bytes | model weight bytes | budget bytes | frame bytes | workers / backend | TTFT ms | prefill tok/s | decode tok/s | storage B/decode token | storage B/prefill token | hit rate | evictions | provider peak resident B | counting-allocator peak heap B |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| SmolLM2-135M Q4_0 | 77,570,592 | 75,785,472 | 4,194,304 | 65,536 | 10 / aarch64 | 31.745 | 159.13 | 59.96 | 75,645,252 | 18,911,556 | 0.000000 | 77,187 | 4,374,824 | 11,052,798 |
| Qwen3.5-0.8B Q4_0 | 447,418,944 | 424,934,656 | 67,108,864 | 65,536 | 10 / aarch64 | 186.891 | 25.71 | 8.67 | 422,941,248 | 105,735,744 | 0.000000 | 422,066 | 69,149,055 | 96,048,802 |

For Qwen3.5 the paged provider keeps at most **69,149,055 B** resident
(metadata + small tensors + bounded frame cache inside the 64 MiB budget)
and the process counting-allocator peak is **96,048,802 B**, both far below
the **424,934,656 B** model weight bytes / **447,418,944 B** file;
`read_amplification = 1.0000`. The cache is smaller than the per-token sweep
(≈423 MB), so hit rate is 0 and every tile is evicted as the sweep advances;
TTFT = `open + model_load + prefill` = 26.482 + 2.779 + 155.585 ms ≈ 186.891
ms.

### 9.3 Verification commands run in this step

* `cargo fmt --all`
* `cargo clippy --workspace --all-targets -- -D warnings` (pass)
* `cargo test -p inference-core` (all pass; includes new synthetic Qwen3.5
  paged test and paged ledger unit test)
* `cargo test -p paged-weights` (all pass)
* `cargo test --release -p inference-core --test qwen35_parity` (4 passed)
* `cargo test --release -p platform-hosted --test parity --test
  engine_parity` (parity 1 passed, engine_parity 3 passed)
* `cargo test --release -p platform-hosted --test paged_parity` (2 passed)
* `cargo test --workspace` (all pass)
* `tools/ci/nostd.sh no-std-core` (pass)

### 9.4 Out-of-ownership edits reported

`crates/inference-core/src/lib.rs` is not in the Wave 3 P ownership list,
but `Model::load_paged` (which lives there from step 3) rejects every
architecture except `llama`, `Model::is_paged` returns `false` for Qwen3.5,
and `Session::forward_qwen35` is the only place that constructs the Qwen3.5
`CpuExecutor`/state and owns the cancel-reset semantics. Minimal seam edits
were therefore required there and made: `is_paged` checks the Qwen3.5
weight, `load_paged` dispatches `llama` (body moved to `load_paged_llama`)
or `qwen35`, and `forward_qwen35` takes an optional provider passed to
`forward_batch` with resident `prefill`/`decode` passing `None`. No other
`lib.rs` code changed; `attention_chunk`, `delta_net_chunk`, conv/DeltaNet
math, KV code, `checkpoint.rs`, `conversation.rs`, `repack.rs`, `kbench.rs`
and `Cargo.toml`/`Cargo.lock` were not modified. `platform/hosted/src/
paged_stream.rs` only had its usage text updated (owned).

## 10. Eviction policy for cyclic scans (orchestrator, wave 4)

A dense decoder reads every weight row range once per token in the same
order. With a cache budget below the weight bytes, LRU always evicts the
frame that is needed soonest, so every Qwen3.5 and SmolLM2 paged run above
reports `hit_rate=0`. `PagedWeights::set_eviction_policy(EvictionPolicy::Mru)`
evicts the most recently used unpinned frame instead, which keeps the frames
admitted first resident across tokens; the expected hit rate for a cyclic scan
is about budget / weight bytes. `EvictionPolicy::Lru` stays the crate default
(MoE and other reuse-heavy patterns may prefer it); `paged-bench run` now
defaults to `--policy mru`. Pinned frames are never evicted under either
policy (unchanged). Test:
`crates/paged-weights/tests/provider.rs::mru_policy_hits_on_cyclic_scan_where_lru_never_does`
(4 single-row frames, budget 2 frames, 4 passes: LRU 0 hits, MRU >= 3).

Measured (host M-series, load ~3, one run each, `--workers 4 --frame-kib 64
--prompt-ids 6403,1980,253,655 --gen 32`):

```
target/release/paged-bench run --model models/<m>.gguf --budget-mib <N> --policy lru|mru ...
```

| model | budget | policy | hit_rate | decode tok/s | prefill tok/s |
|---|---|---|---|---|---|
| smollm2-135m-q4_0 | 4 MiB | lru | 0.000000 | 29.09 | 44.82 |
| smollm2-135m-q4_0 | 4 MiB | mru | 0.053719 | 30.10 | 91.78 |
| smollm2-135m-q4_0 | 32 MiB | lru | 0.000000 | 23.60 | 84.46 |
| smollm2-135m-q4_0 | 32 MiB | mru | 0.432521 | 40.39 | 63.91 |
| qwen3.5-0.8b-q4_0 | 64 MiB | lru | 0.000000 | 4.27 | 11.19 |
| qwen3.5-0.8b-q4_0 | 64 MiB | mru | 0.154546 | 5.04 | 14.24 |
| qwen3.5-0.8b-q4_0 | 256 MiB | lru | 0.000000 | 3.04 | 11.14 |
| qwen3.5-0.8b-q4_0 | 256 MiB | mru | 0.617300 | 6.19 | 11.04 |

Token ids are identical under both policies for each model. Hit rates match
budget / weight bytes (SmolLM2 75.6 MB, Qwen3.5 424.9 MB). The tok/s columns
are single runs on a loaded host (four wave-4 workers active) and the prefill
of 4 tokens is too short to compare; the hit-rate change is the result, the
decode speed-up at large budgets (SmolLM2 32 MiB 23.6 -> 40.4, Qwen3.5
256 MiB 3.0 -> 6.2) is indicative only.
