# Phase 17 C — model loading, discovery, integrity, bounded memory

Owner: Agent C (`p17/c`). Status of each claim is tagged with an evidence class
(SOURCE VERIFIED / HOST TESTED / EMULATED / PHYSICAL VERIFIED / BLOCKED; see `docs/ARCHITECTURE.md` §5). Nothing here is PHYSICAL VERIFIED. The final section
(evidence and numbers) is filled in at the end of the work.

## 1. How models are loaded today (SOURCE VERIFIED)

Contract: `platform_api::ModelStore` (`crates/platform-api/src/lib.rs:334`):
`count()`, `name(i)`, `bytes(i) -> Option<&[u8]>` — the *whole* GGUF as one
contiguous slice. Every consumer then calls `Gguf::parse(bytes)`, which
borrows tensors zero-copy out of that slice (`crates/model-format/src/lib.rs:428`,
tensor `data = &bytes[start..end]`), and `Model::load(&gguf)` keeps those
borrows (`Model<'a>`, `crates/inference-core/src/lib.rs:75`). So one
contiguous, fully-resident, immutable buffer is the architecture's basic
assumption; weights are never copied or streamed.

| Platform | Where the bytes come from | Cite |
|---|---|---|
| QEMU virt / alioth kernel | `include_bytes!` of one GGUF into a 32-byte-aligned `static` (feature `embed-model`); `ModelStore` with `count()==1`, name `embedded-model.gguf` | `platform/qemu-virt/src/model_store.rs:10-56`, accessor `platform/qemu-virt/src/lib.rs:101` |
| Hosted CLI | `FileModelStore::add_file` = `std::fs::read` into a `Vec<u8>` (whole file on heap) | `platform/hosted/src/lib.rs:71-120`; CLI `load_store` `platform/hosted/src/main.rs:122`; used at `main.rs:143,196,254,469`, `bench.rs:254` |
| Android | `std::fs::read(path)` → `Box<[u8]>`, then `unsafe` transmute of the slice to `&'static [u8]` (owner dropped last in `ModelHandle`) | `platform/android/src/engine.rs:108-125` |

Kernel consumers all take `store.bytes(0)` — model index 0 only, no selection:
`kernel/src/infer.rs:77-81` and `:231`, `kernel/src/bench_mode.rs:129-133`,
`kernel/src/chat_mode.rs:69`, `kernel/src/tui_mode.rs:234-238`,
`kernel/src/perf_probe.rs:178`, `kernel/src/selftests.rs:417-424`.

### Where `&'static [u8]` is assumed

* `ModelStore` impl on QEMU/alioth is `&'static dyn ModelStore`
  (`platform/qemu-virt/src/lib.rs:101`) — because the blob is a `static`.
* TUI mode leaks the parsed model: `Box::leak(Box::new(model))` →
  `&'static Model<'static>` (`kernel/src/tui_mode.rs:294`), needed because
  the TUI/driver structures hold `'static` references. A storage-loaded
  model therefore needs its byte buffer leaked (or otherwise pinned for the
  rest of the boot) in TUI mode; the other modes (`infer`, `bench`, `chat`)
  only need the buffer to outlive the function.
* Android's `Model<'static>` (`engine.rs:73,121,627`) is a self-referential
  handle made sound by field order + never-mutated heap buffer.

None of this needs to change for correctness: a `Vec<u8>` that is never
resized or mutated is a valid backing store (hosted already does this and
`Gguf::parse` does not check the address alignment of the buffer, only
file-relative offsets). The design therefore *adds* a loader that produces an
owned, 32-byte-aligned buffer and leaves `Gguf`/`Model` untouched, so
**numerical behaviour cannot change**: the same bytes yield the same tokens.

## 2. Design

New crate `crates/model-store` (no_std + alloc, `#![forbid(unsafe_code)]`),
sitting beside — not replacing — `platform_api::ModelStore`.

### 2.1 Catalogue of sources

```
ModelSource::Embedded { name, bytes: &'static [u8] }   // compiled-in fallback
ModelSource::File     { path }                          // FileStore path, e.g. "models/qwen.gguf"
```

`ModelCatalog` holds embedded blobs (from the platform `ModelStore`) plus
entries discovered by `list("models")` on any `storage_api::FileStore`
(`*.gguf`, case-insensitive; sub-directories ignored; paths validated with
`storage_api::validate_path`). Ids are stable: embedded first, then files in
sorted-name order. A missing `models/` directory is not an error (empty
discovery). The catalogue never reads model bodies.

### 2.2 Metadata without a full load

`inspect()` reads only the GGUF header, KV region and tensor-info table through
a buffered reader that issues `read_at` in fixed chunks (default 16 KiB),
*skipping* large arrays (tokenizer vocab/merges) by seeking instead of
buffering them. Bounded by the same `Limits` as `Gguf::parse` plus a header
byte cap. It yields:

* `name` (`general.name`, else the file stem), `arch` (`general.architecture`)
* `quant`: the dominant tensor type by bytes (e.g. `Q4_0`), plus
  `general.file_type` when present
* `params`: sum of tensor element counts
* `context_len` (`<arch>.context_length`), `embedding`, `layers`, `vocab`
* `tokenizer` (`tokenizer.ggml.model`, e.g. `llama`/`gpt2`)
* `file_size`, `data_offset` (aligned end of the tensor-info table)
* `supported`: whether the engine's `LlamaConfig`/`GgmlType` support covers it

Peak memory of `inspect` is chunk buffer + a handful of strings (independent of
file size). Truncated or malformed headers return `ModelError`, never panic.

### 2.3 SHA-256 integrity

`verify_sha256()` streams the file through `benchmark::sha256::Sha256` in
chunks (constant memory). Optional sidecar `<file>.sha256` (first
whitespace-separated token, 64 hex chars — the `sha256sum` format). States:

* `Verified` — sidecar present and equal
* `Mismatch { expected, actual }` — sidecar present, different (refuse to load
  by default)
* `Unverified` — no sidecar (digest still computed and reported)
* `BadSidecar` — sidecar present but unparsable (treated as Mismatch-class
  error, never silently ignored)

For embedded blobs the digest is computed over the slice; there is no sidecar.
At kernel boot the default policy is **require** a sidecar: a disk model
without `<file>.sha256` is refused (`ModelError::Unverified`) unless the
bootarg `bmllm.model_integrity=allow-unverified` is present. A malformed or
mismatching sidecar is always refused. The host `bmllm models` CLI remains
report-only and reports `unverified` when no sidecar exists.

### 2.4 Bounded loading

`load(source, budget)` where `MemoryBudget { available: u64, reserve: u64 }`
(the platform fills `available` from its heap statistics; `reserve` is the
headroom inference needs for KV cache, activations and stack — callers can
compute it from `Session::memory()` / `MemoryUsage` for a given context).
Refusal rule: `file_size + alignment_slack > available - reserve` ⇒
`ModelError::OutOfBudget { needed, available, reserve }`, whose `Display`
says why. Allocation uses `try_reserve_exact`, so an allocator that cannot
satisfy the request returns an error instead of aborting (with
`panic = "abort"` an OOM would otherwise kill the kernel). Reads go through
`read_at` in chunks directly into the final buffer (no second copy); the
result is a `LoadedModel` owning a `Vec<u8>` whose usable slice starts on a
32-byte boundary. Limitation, documented honestly: the QEMU/alioth heap is a
free-list, so *total free* can exceed the *largest contiguous block*; the
budget check is necessary, not sufficient, and `try_reserve_exact` is the final
arbiter.

### 2.5 Kernel / platform wiring (additive)

* `bmllm.model=<path>` bootarg: the kernel loads that path from the platform
  `FileStore` (QEMU virtio-blk + FAT32) under a memory budget and uses the
  loaded slice in place of `store.bytes(0)`. If the bootarg names a disk model
  and loading fails for any reason (missing file, checksum mismatch, malformed
  `.sha256` sidecar, FAT mount error, or a missing sidecar without the
  `bmllm.model_integrity=allow-unverified` opt-out), the kernel prints
  `BMLLM: MODEL_SOURCE refused path=<path> reason=<reason>`, returns no model
  and the selected mode halts cleanly without generating tokens. Fallback to
  the embedded model happens only when no `bmllm.model=` bootarg was given.
* Hosted CLI: `bmllm models list|inspect|verify <dir>`.

### 2.6 Streaming / cache (investigation only)

See step 4 and the evidence section: a tensor-block cache over `read_at`
with an LRU byte budget, benchmarked against fully-loaded. Not wired into any
default path.

Implemented as:

* `crates/model-store/src/cache.rs`: `BlockCache` (no_std + alloc), fixed-size
  blocks keyed by aligned file offset, LRU eviction to a byte budget, one
  `read_at` per missed block (clamped to file size for the last block),
  counters (`hits`, `misses`, `evictions`, `bytes_read`, `bytes_copied`).
* `platform/hosted/src/paged.rs`: `PagedBackend`, a host-only `Backend`
  wrapper that maps each `WeightMatrix::data` slice back to its file offset,
  streams the matrix through `BlockCache` into a reusable scratch buffer and
  delegates `matvec`/`matmul` to the real backend. It is exposed only as the
  separate `bmllm paged-bench` command; no kernel/hosted inference path uses
  it.
* `platform/hosted/tests/paged_cache.rs`: paged decode on stories260K must
  produce the exact greedy token sequence of the fully-loaded model.

Limitations of this prototype, stated plainly: it still needs a fully-loaded
copy of the GGUF to construct `Model` and its tensor slices, so it measures the
*read/copy cost* of paging, not a memory saving. The token-embedding row
gather (`model.token_embd.row(...)`) and RMS-norm weights are not intercepted
(norms are copied into `Vec<f32>` at `Model::load`; the embedding row is read
directly inside `inference_core::forward`). A production streaming path would
need a weight-provider abstraction in `inference-core` that returns slices
from a pinned buffer or applies matvecs block-by-block, plus prefetching to
overlap storage reads with compute.

## 3. Evidence and numbers

All results below are from this worktree on the host Mac (`aarch64`, Apple
Silicon), unless stated otherwise. No physical device was touched. Nothing
here is EMULATED or PHYSICAL VERIFIED; the QEMU storage-boot acceptance item
is BLOCKED on Agent B's `FileStore` (see 3.3).

### 3.1 Current loading and design (steps 1–2) — SOURCE VERIFIED / HOST TESTED

* Section 1 citations are SOURCE VERIFIED against the files named there. The
  `&'static [u8]` assumptions are as listed: QEMU/alioth static blob, TUI
  `Box::leak`, Android self-referential `Model<'static>` handle.
* The new crate `crates/model-store` is no_std + alloc, `#![forbid(unsafe_code)]`,
  and returns `Result<_, ModelError>` for every failure (no panics). SOURCE
  VERIFIED.
* `cargo test -p model-store --all-features`: 6 tests PASS (3 catalogue, 3
  cache). Coverage: discovery of `models/*.gguf` with no read calls; header-only
  inspect of the real SmolLM2-135M Q4_0 and stories260K Q4_0 GGUFs at
  `chunk = 17` with `read_limit = 11` short reads, asserting equality with
  in-memory inspection, `max_read <= 17`, reads stay before `data_offset`, and
  total bytes read `< file_size / 20`; streaming SHA-256 with known `abc` vector,
  sidecar verified/mismatch/malformed states; budget refusal
  (`OutOfBudget { needed: 34, available: 64, reserve: 31 }`); aligned load
  (`align_offset(32) == 0`); malformed/truncated headers return errors. HOST
  TESTED.
* Real-file digest cross-check: `bmllm models verify` on
  `smollm2-135m-q4_0.gguf` reports
  `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, equal
  to macOS `shasum -a 256`. State without sidecar is `unverified`. HOST TESTED.
* `bmllm models inspect` on the shared models directory prints metadata for
  all 17 GGUFs without loading weights; for example SmolLM2-135M Q4_0 =
  `arch=llama quant=Q4_0 params=134515008 context=8192 bytes=77570592
  tokenizer=gpt2`, and Qwen3.5-0.8B Q4_0 is reported
  `unsupported: architecture is not llama`. HOST TESTED.

### 3.2 Hosted parity, storage-loaded vs embedded (step 3) — HOST TESTED

`BMLLM_TEST_MODELS=<models> cargo test --release -p platform-hosted --test
model_storage -- --nocapture` PASS: file loaded through `DirStore` + `ModelCatalog`
into an aligned `Vec<u8>` gives bit-exact logits and identical greedy tokens to
the static embedded slice for 16 tokens on stories260K Q4_0 and 64 tokens on
SmolLM2-135M Q4_0 and Q8_0. HOST TESTED.
`bmllm models list|inspect|verify <dir>` work on the host models directory. HOST
TESTED.

### 3.3 Kernel bootarg wiring — SOURCE VERIFIED; QEMU run BLOCKED

`bmllm.model=<path>` is parsed in `kernel/src/model_store.rs`; when a platform
`FileStore` is present it loads with `load_verified_file_with_policy` and a
`MemoryBudget` sampled after the DMA allocation (`available = heap_free_bytes`,
`reserve = 64 MiB`). The default policy requires a `.sha256` sidecar (a
mismatch, malformed sidecar or missing sidecar refuses the load unless
`bmllm.model_integrity=allow-unverified` was given). On success it prints
`BMLLM: MODEL_SOURCE file ...` with integrity state and SHA-256; on any
failure (missing file, checksum mismatch, bad sidecar, mount error) it prints
`BMLLM: MODEL_SOURCE refused path=... reason=...` and returns no model so the
mode halts cleanly. Embedded fallback is used only when no `bmllm.model=`
bootarg was given.
On this base the QEMU hook `platform/qemu-virt/src/model_store.rs::file_store`
returns `None` (Agent B's virtio-blk `FileStore` is not on this base) and the
alioth build compiles the hook out. Compilation is checked by `tools/verify.sh`
(see final verification below). The QEMU "find GGUF on virtio-blk disk image,
verify SHA-256, same tokens as embedded" acceptance step was **BLOCKED** on
the workstream base until Agent B's store merged. Integration update (commit
`0d06839` on `phase17`): `kernel/src/model_store.rs` now mounts the first
virtio-blk disk as FAT32 through `kernel/src/disk_mode.rs`, and
`tools/qemu-disk-model.sh` (part of `tools/verify.sh`) boots with stories15M
embedded, loads SmolLM2-135M Q4_0 from a FAT32 disk image, requires
`MODEL_SOURCE file ... integrity=verified`, and checks 64/64 llama.cpp
reference tokens — **EMULATED PASS**. The same script now also boots a second
disk with a corrupt `.sha256` sidecar (negative case, under 60 s) and requires
`MODEL_SOURCE refused path=models/smollm2.gguf reason=malformed .sha256 sidecar`,
no embedded fallback and no generated tokens — **EMULATED PASS**.

### 3.4 Streaming / cached access prototype (step 4) — HOST TESTED

Options considered for models larger than RAM:

1. **Layer-wise streaming**: read one transformer layer's tensors (Q/K/V/O,
   gate/up/down, norms) into a bounded buffer right before its forward pass and
   release it after. Bounded by the largest layer (SmolLM2-135M Q4_0 ≈ 2.5 MiB
   per layer) and simple to reason about, but every token re-reads all weights
   and there is no reuse across tokens; overlapping I/O with compute would need
   prefetching of the next layer, and `Model`/`Layer` in `inference-core` currently
   borrows weights from one contiguous slice so this needs an API change.
2. **Tensor-block page cache** (implemented prototype): fixed-size blocks over
   `read_at`, LRU to a byte budget, shared across tensors whose ranges share a
   block. Reuse works when the budget covers part of the working set; on a pure
   cyclic scan larger than the budget it degrades to reading the full model per
   token. Because `WeightMatrix` needs a contiguous `&[u8]`, each matrix is
   copied out of cached blocks into a scratch buffer (unless the whole matrix
   happens to fit one block), which adds a memory copy per matrix access.

Benchmark: `bmllm paged-bench --model smollm2-135m-q4_0.gguf --budget-mib B
--block-kib 256 --prompt-tokens 16 --gen 16` (prompt tokenized to 4 tokens,
16 measured greedy decode tokens after prefill, single worker, aarch64 backend,
greedy; baseline and paged runs in the same process, tokens compared exactly).
Model file 77,570,592 bytes, `model.weight_bytes()` 75,785,472. Host is a
shared Mac, so absolute tok/s varied between runs (baseline 102–181 tok/s);
ratios within one run are the meaningful numbers.

| Budget (block 256 KiB) | Baseline decode | Paged decode | Slowdown | Bytes read / token | Bytes copied / token | Cache result (16 decode steps) |
|---|---:|---:|---:|---:|---:|---|
| 16 MiB | 6.354 ms/tok (157.4 tok/s) | 22.944 ms/tok (43.6 tok/s) | 3.6× | 75,997,728 (≈ whole model) | 75,644,928 | 3344 hits, 4640 misses, 4640 evictions, 64 blocks |
| 32 MiB | 9.746 ms/tok (102.6 tok/s) | 23.227 ms/tok (43.1 tok/s) | 2.4× | 75,997,728 (≈ whole model) | 75,644,928 | 3344 hits, 4640 misses, 4640 evictions, 128 blocks |
| 80 MiB (> 72.3 MiB weights) | 5.522 ms/tok (181.1 tok/s) | 8.535 ms/tok (117.2 tok/s) | 1.5× | 0 after warm-up | 75,644,928 | 7984 hits, 0 misses, 0 evictions, 290 blocks |

Interpretation, honestly reported: with a budget below the model working set,
paging is about 2.4–3.6× slower on this host because each decode token reads
the entire 76 MB model again through `read_at` and copies it; the ~209 hits
per token at 16/32 MiB are boundary blocks shared between adjacent tensors
(290 unique blocks per token, ~76 MB), not cross-token reuse. Even when the
cache holds the whole model (80 MiB), the prototype is ~1.5× slower than fully
loaded because every matrix is copied out of cache blocks on every access.
Storage on the phone will be far slower than host page cache, so a streaming
path cannot match fully-loaded tok/s for models that fit in RAM; it is only a
fallback for models larger than RAM, and would need to avoid the per-matrix
copy and overlap I/O to be useful. `tokens_match=true` for every run;
`platform/hosted/tests/paged_cache.rs` also asserts bit-exact tokens with the
32 KiB cache on stories260K (host test). HOST TESTED. Not wired into default
paths.

### 3.5 Final verification

`tools/verify.sh` on this worktree (all stages PASS):

```
PASS  fmt
PASS  clippy
PASS  host tests
PASS  no_std core (aarch64-unknown-none)
PASS  kernel clippy (aarch64-unknown-none)
PASS  platform qemu-virt clippy (aarch64-unknown-none)
PASS  platform alioth clippy/build (aarch64-unknown-none)
PASS  tools safety guard
PASS  kernel build
PASS  qemu smoke
PASS  qemu inference parity
PASS  android lib
```

That list is the workstream's original 12-stage output. On the integrated
`phase17` base `tools/verify.sh` also runs `qemu disk selftest`,
`qemu model from disk (parity)` (the EMULATED PASS from §3.3) and
`cargo test --workspace` includes the new storage/persistence crates.
SOURCE VERIFIED for the kernel wiring, HOST TESTED for everything else, nothing
PHYSICAL VERIFIED.

