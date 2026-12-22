# Large models on bare metal: split GGUF, 64-bit offsets, memory estimator

Phase 18 workstream D (mission 18E). Evidence classes follow the Phase 18
plan: **HOST TESTED** (host `cargo test`, CountingAlloc), **SOURCE VERIFIED**
(code paths and formulas read against `crates/inference-core`), **EMULATED**
(QEMU) and **PENDING** (needs device/CI).

Nothing here changes the RAM-only boot or read-only storage rules. Larger
models come from storage through `storage_api::FileStore`'s u64 offsets; the
kernel still never writes to UFS or any partition.

## 1. 64-bit audit (`crates/model-format`)

Every length, count, dimension, offset and byte range parsed from an
untrusted GGUF is handled as `u64` with checked arithmetic:

- tensor element counts (`dims` product) and byte sizes
  (`elements / block_elems * block_bytes`) use `checked_mul`;
  `TensorInfo::checked_n_elements()` returns `None` on overflow (the legacy
  `n_elements()` still returns 0 so existing behaviour is unchanged);
- data-section alignment (`general.alignment`, a non-zero power of two) uses
  `checked_add` before masking, so a huge alignment reports `Truncated`
  instead of wrapping;
- `data_start + tensor_offset` and `+ tensor_bytes` are checked additions and
  must lie inside the buffer (`TensorOutOfBounds`); a slice is only formed
  after `usize::try_from` on both ends succeeds;
- metadata array byte lengths, string lengths and object counts are bounded
  by `Limits` and checked;
- tensor data ranges must not overlap.

Crafted-header unit tests cover a 4 GiB tensor offset (rejected as out of
file, not truncated to u32), `u64::MAX` offsets, overflowing dimension
products in both orders, huge `general.alignment`, zero/non-power-of-two
alignment and `align_up` overflow. Valid files parse byte-identically to
before (existing tests unchanged).

Limits: `Limits` defaults cap tensors and metadata KVs at 65,536, strings at
1 MiB, arrays at 4 Mi elements and dimensions at 4. `InspectLimits` adds a
64 MiB header-walk cap. Split shards count is capped at `u16::MAX`.
Offsets are `u64`; individual files larger than 4 GiB work through the u64
`FileStore` API (FAT32 is still 4 GiB per file, so large models should be
split; exFAT support is a separate workstream).

## 2. Split GGUF (`llama.cpp` `gguf-split` convention)

Files are named `<name>-00001-of-0000N.gguf` (five digits, one-based shard
number, `N` total). Every shard carries:

| key | type | meaning |
|---|---|---|
| `split.no` | u16 | zero-based shard index |
| `split.count` | u16 | total shard count |
| `split.tensors.count` | i32 | total tensor count across all shards |

Matching `llama.cpp`, the original model metadata (architecture, tokenizer,
hyper-parameters) is stored in shard 0 only. `split.tensors.count` is the
total across all shards, not the per-shard count.

### Model view and tensor mapping

`model_format::Gguf::parse_shards(&[&[u8]], &Limits)` parses each shard against
its own buffer (so every tensor is bounds-checked inside its shard), validates
the split metadata, and returns one `Gguf` whose metadata comes from shard 0
and whose tensors come from every shard. Every `TensorInfo` carries
`shard: u32` and `offset: u64` (absolute offset in that shard's file), and
`Gguf::tensor_location(name)` returns `(shard, offset)`.

A single-file model is simply the 1-shard case: `Gguf::parse` and the existing
single-file loading path are unchanged (`shard = 0`). A single-file shard
that also carries `split.*` metadata must declare `split.count = 1`,
`split.no = 0` and a matching tensor count. Because `inference-core::Model`
only needs `&[u8]` per tensor and `Gguf` is a plain borrowed view, no change
to `inference-core` is required: `Model::load(&gguf)` works unchanged on the
multi-shard view.

Validation (`model_format` + `model-store`) rejects:

- incomplete `split.*` metadata on any shard;
- `split.count` not equal to the number of shards / filenames, or inconsistent
  between shards;
- `split.no` out of order (shards must be passed in filename order) or
  mismatching the filename index/count; a plain GGUF without `split.*` keys
  whose name matches `-0000X-of-0000N.gguf` is rejected unless `N == 1` and
  `X == 1` (`Split("shard_count_mismatch")`);
- a tensor name present in two shards (or twice in one shard);
- the sum of per-shard tensor counts differing from `split.tensors.count`;
- per-shard alignment/version mismatches;
- missing shard files (`Split("missing_shard")`), truncated shard headers,
  and corrupt/truncated tensor payloads.

Error reasons are reported as `ModelError::Split(&'static str)`; discovery
groups an invalid shard group into one catalogue entry with
`split_error: Some(reason)` and `inspect`/`load` refuse it.

### Catalogue discovery

`ModelCatalog::discover` groups shard files by base name into one
`CatalogEntry`: `name` is the base name, `shard_count` is the declared count,
`size` is the summed total, `shards` lists ordered paths, and `source` stays
`ModelSource::File` (first shard path) so existing callers keep working.
Missing/inconsistent/duplicate shard names are flagged. For a structurally
complete split group, discovery reads shard headers only to validate split
metadata, shard order, duplicate tensors and the total tensor count; tensor
data is never read. Non-split discovery remains entry-only (`read_calls == 0`).

For a split entry, `catalog.inspect` validates all shards and reports the
first shard's metadata with aggregate `file_size`, `tensor_count` and
`shard_count`. `catalog.load` remains for single-file models (a split entry
returns `Split("use_load_shards")`); `catalog.load_shards` returns
`LoadedShards`. `catalog.verify_split_sha256` returns per-shard integrity;
`load_split_verified_file_with_policy` verifies each shard against its own
`<shard>.sha256` sidecar (requiring every sidecar under `RequireSidecar`).

### Loading and bounded reads

Each shard is loaded into its own 32-byte-aligned owned buffer
(`LoadedShards`). The memory budget check sums `size + 31` per shard and
refuses with `ModelError::OutOfBudget { needed, available, reserve }` before
allocating. `LoadedShards::parse_gguf` builds the multi-shard view.

`LoadConfig::new(chunk_size)` sets the sequential read-ahead chunk: each
`read_at` request is at most `chunk_size` bytes and is read straight into the
final buffer (no extra copy). The default stays 256 KiB (`DEFAULT_CHUNK`), so
existing single-file loading behaviour is unchanged; `load_file_with_config`
and `load_split_file_with_config` expose it. Full sequential chunks are more
efficient than the random-access `BlockCache` (which copies through cached
blocks and is intended for the future paged path), so the loader reuses the
shared `ReadAt`/`FileStore` bounded-read primitives instead; `BlockCache`
remains available for tensor-range pages.

Tests (**HOST TESTED**, `cargo test -p model-store --test split`: 5 passed;
the real SmolLM2 fixture is present via the `models/` symlink): split synthetic
llama GGUF into 3 shards, discover one catalogue entry (shard count 3, summed
size), inspect aggregate info, load per-shard aligned buffers, verify tensor
shard mapping and split-vs-unsplit bit-identical weights, and assert the same
first 16 greedy tokens. `real_smollm2_split_if_present` also ran and passed:
`models/smollm2-135m-instruct-q4_0.gguf` (77,571,104 bytes) split into 2
shards and produced the same 16 greedy tokens as the unsplit model. Also
tested: unrepresentable shard paths, plain GGUF with shard-style name, missing
shard, corrupt header, truncated shard, duplicate tensor, inconsistent
counts, per-shard sidecar checksum mismatch, and bounded reads over short
reads with a 64-byte chunk config.

## 3. Memory estimator (`model_store::estimate`)

`estimate(&ModelInfo, &RuntimeConfig) -> Result<MemoryEstimate, EstimateError>`
runs from header-only inspection, so a model can be refused before reading
tensor bytes. `RuntimeConfig { context_len, platform_reserve }`.

```text
MemoryEstimate {
  weights, kv_cache, runtime_buffers, tokenizer, temporary,
  platform_reserve, total, storage
}
```

`storage` is the on-disk sum of shard files and is NOT part of `total`.
`total` is the runtime heap requirement:

```text
total = weights + kv_cache + runtime_buffers + tokenizer
      + temporary + platform_reserve
```

Formulas mirror `crates/inference-core/src/lib.rs` (`SOURCE VERIFIED`; the
host test asserts exact equality with `Session::memory()`):

- `kv_dim = n_kv_heads * head_dim`;
  `kv_cache = n_layers * 2 * context_len * kv_dim * 4`;
- `PREFILL_BATCH = 16`, `ATTN_MAX_SLOTS = 8`;
  `x = 16*dim`, `k/v = 16*kv_dim`, `gate/up = 16*hidden`,
  `logits = vocab`, `scores = (context_len + head_dim) * 8`,
  `rope/head_out = head_dim` floats each, `q8 = 16 * ceil(max(dim,hidden)/32) * 34`
  bytes, `staging = max(vocab, 16*max(dim,hidden)) * 4` bytes;
- `runtime_buffers` is the sum of those f32 buffers + q8 + staging;
- `weights` = loaded GGUF bytes (sum of shard sizes + 31-byte alignment slack
  per shard) + `Model` norm copies `(1 + 2*n_layers) * dim * 4` + approximate
  `Vec<Layer>` descriptors (`336 * n_layers`);
- `tokenizer` = conservative estimate from the GGUF token/merge string
  payloads and counts (`2*token_bytes + 88*vocab + merge_bytes + 64*merges +
  4096`);
- `temporary` = bounded header/parse working set per shard
  (`64*kv_count + 96*tensor_count` per shard + 64 KiB + default loader chunk);
- `platform_reserve` = caller reserve (kernel: 64 MiB inference reserve).

The estimator rejects missing geometry, zero dimensions, odd `head_dim`,
`context_len > model.context_length`, and u64 overflow.

Validation (**HOST TESTED**): `tests/estimate_alloc.rs` installs the shared
`CountingAlloc` global allocator and compares the estimate against real
allocations for `load_bytes + Gguf::parse + Tokenizer::from_gguf +
Model::load + Session::new` on the synthetic llama fixture (context 32):
estimated resident = **21,343 B**, measured live = **20,751 B** (diff 592 B),
allowed 5% or 4 KiB; measured peak = 23,071 B and total estimate 351,583 B
is conservative (the estimate includes the temporary/parse working set).
`Session::memory()` equals the estimated `kv_cache` and `runtime_buffers`
exactly. The real SmolLM2 allocator check also **ran and passed** in this
worktree (`cargo test -p model-store --test estimate_alloc -- --nocapture`,
fixture `models/smollm2-135m-instruct-q4_0.gguf`, 77,571,104 bytes, context
512, 10% or 64 KiB tolerance): estimate
`weights: 77721759, kv_cache: 23592960, runtime_buffers: 770048,
tokenizer: 8614889, temporary: 355904, total: 111055560, storage: 77571104`;
measured `estimated=110699656 actual=109018736 diff=1680920
allowed=10901873`. The SmolLM2 geometry formula test also asserts
KV = 23,592,960 B at context 512 and scratch = 770,048 B, matching the
measured real-weight run above.

### Loader gate and kernel wiring

`load_verified_file_with_policy_estimated` (and the permissive
`load_verified_file_estimated`) inspects the header, clamps `context_len` to
the model's context, estimates, and refuses with
`ModelError::OutOfBudgetEstimate { estimate, available }` (Display prints the
full breakdown) before calling the normal loader. A test proves the refusal
reads only header bytes (`max_end <= data_offset`). Other loaders keep their
existing budget semantics (`ModelError::OutOfBudget { needed, available,
reserve }`) so existing callers/tests are unchanged.

`kernel/src/model_store.rs` uses this gate for boot models from disk, both
QEMU/FAT32 and alioth DSU, with the estimator context capped at 2048 tokens
(chat's default; clamped to the model context) and `platform_reserve` equal to
the 64 MiB inference reserve. `MODEL_SOURCE` logs the estimate breakdown.
Evidence for the kernel path: **SOURCE VERIFIED** and **EMULATED**: in this
worktree `tools/qemu-disk-model.sh` printed `BMLLM: MODEL_SOURCE file
path=models/smollm2.gguf bytes=77570592 integrity=verified
sha256=49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1
est_total=248991752 est_weights=77721247 est_kv=94371840 est_runtime=819200
est_tokenizer=8614889 est_temporary=355712 est_reserve=67108864`, then
`PASS: 64 tokens vs tests/vectors/smollm2-135m-q4_0.json (smollm2-135m q4_0)`
and `qemu-disk-model: PASS (disk model verified + corrupt-sidecar refusal)`.
Physical-device run remains **PENDING** (hardware checklist).

## 4. Weight-provider interface (`model_store::provider`)

- `WeightProvider` — `tensor(&self, name) -> Result<&[u8], WeightError>` plus
  `descriptor(&self, name) -> Result<TensorDescriptor, WeightError>`.
  `TensorDescriptor` carries dims/type and the `(shard, offset, len)` origin.
  `ResidentWeights<'g, 'a>` implements it over `&Gguf` (single-file or split).
- `PagedWeightProvider` — **design sketch only**: `descriptor`,
  `read_tensor_range(name, offset, dst)` and optional `prefetch`.
- **Out-of-core execution is NOT implemented.** No inference path uses the
  paged trait; every loaded model is still fully resident in RAM and passed to
  `inference-core` as byte slices.

## 5. Future out-of-core design (not implemented)

1. Discovery/inspection and the estimator stay header-only and reject models
   that cannot fit the resident budget up front.
2. A future `PagedWeights` implements `PagedWeightProvider` over per-shard
   `ReadAt` + `BlockCache` (page size 1–4 MiB, LRU byte budget), mapping each
   tensor to `(shard, offset)` using `TensorDescriptor` from the split view.
   Pages would be fetched with bounded `read_at` calls through the same u64
   `FileStore` API.
3. `inference-core` would need an additive `Model` constructor that holds a
   provider instead of `&'a [u8]` slices (for example a per-matmul weight
   adapter that resolves rows on demand). Token parity with resident models
   must remain bit-identical because the same bytes are multiplied in the
   same order.
4. A layer-wise prefetch queue could overlap storage reads with compute on the
   next layer's matrices, bounded by the same memory budget; the estimator
   would add the page-cache budget to `runtime_buffers` instead of resident
   `weights`.
5. Until that work lands, split loading is the way to run models larger than
   one FAT32 file (<= 4 GiB per shard) or larger than a single contiguous
   RAM buffer, provided the summed shards still fit the resident budget.

## 6. Provenance

Split-GGUF support (`crates/model-format/src/lib.rs`,
`crates/model-store/src/{split,load,catalog,inspect,provider}.rs`) follows the
`llama.cpp` `gguf-split` convention. Reference pin used to check the convention
and `split.*` key semantics:

* **Repository:** `ggml-org/llama.cpp` (MIT licence).
* **Commit:** `0dd4d22689a7583fc6ffed2e2259b4179c8152b3` (the `LLAMACPP` pin in
  `docs/provenance.md`).
* **File:** `tools/gguf-split/gguf-split.cpp` — shard splitting/merging,
  `split.no` / `split.count` / `split.tensors.count` metadata, and keeping the
  original model metadata in the first shard only.

The Rust implementation, split filename parser, validation and tests are
original work under the repository's Apache-2.0 licence. **No llama.cpp source
code was copied**; llama.cpp was consulted as a format/convention reference
only (MIT is in any case compatible with Apache-2.0). Split test fixtures are
synthetic, generated by `crates/model-store/tests/support/mod.rs`; no model
weights are committed.
