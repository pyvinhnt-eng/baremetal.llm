# Storage performance

## Cache keys and invalidation (STEP 3b)

Every cache on the storage path is either scoped to a single operation or
keyed so that a same-size replacement is detected. `FileStore::refresh()` (an
additive default-`Ok` method in `storage-api`) is the catalogue refresh hook;
`ModelCatalog::discover_in` calls it before every directory scan, and the
filesystem implementations drop their caches and re-read volume metadata.

| Cache | Where | Key | Invalidated when |
|---|---|---|---|
| FAT32 FAT sector LRU (8 sectors, 4 KiB buffer each) | `crates/fs-fat32/src/fat.rs` | FAT page number in the active FAT | Every write path (`write_sector`, `write_fat_page`, `begin`/`finish`, `write_from`, `remove`, `create_dir_all`) via `invalidate_caches`, and on `Fat32::refresh()` (catalogue refresh) |
| FAT32 read cursor | `crates/fs-fat32/src/lib.rs` (`ReadCursor`) | `(cache_epoch, first_cluster, size)` | `cache_epoch` is bumped and the cursor cleared by every `invalidate_caches` (any write or `refresh`); a remount constructs a fresh `Fat32` with no cursor |
| FAT32 `next_free` allocation hint | `crates/fs-fat32/src/lib.rs` | not a correctness cache (allocation scans the FAT for a free entry) | reset to 2 on `refresh` |
| exFAT FAT sector LRU (8 sectors) | `crates/fs-exfat/src/fat.rs` | FAT page number in the FAT | `ExFat::refresh()` clears `fat_valid`; the volume is read-only, so mounts only change via `refresh` or a new mount |
| exFAT validated stream chain | `crates/fs-exfat/src/lib.rs` (`validated`) | `(FileKey: first_cluster, data_length, valid_data_length, no_fat_chain; cache_epoch)` | Cleared and `cache_epoch` bumped by `ExFat::refresh()`; new mount starts empty |
| exFAT read cursor | `crates/fs-exfat/src/lib.rs` (`ReadCursor`) | `(cache_epoch, FileKey)` | Cleared and `cache_epoch` bumped by `ExFat::refresh()`; new mount starts empty |
| exFAT up-case table, allocation bitmap, cached free-space scan | `crates/fs-exfat/src/lib.rs` | derived from root directory entries / bitmap on disk | `ExFat::refresh()` drops `free_scan`, re-reads the boot region, root critical entries, up-case table and active bitmap |
| catalogue entries / inspection | `crates/model-store/src/catalog.rs` | no persistent inspect cache: `discover_in` rebuilds every file entry from the directory list; `inspect`/`identity`/`verify` read the store live | `discover_in` calls `store.refresh()` before listing, so all filesystem caches above are dropped on catalogue refresh |
| GGUF inspection read window (<= 64 KiB) | `crates/model-store/src/reader.rs` (`ReadWindow`) | per-inspection local object; snapshots `file_size` at creation, refills bounded by `min(aligned + capacity, file_size, limit)` | Dropped at the end of `inspect_file`/`read_shard_header_file`; reads ending past `file_size` return `ModelError::Truncated` without touching the source |
| prototype `BlockCache` | `crates/model-store/src/cache.rs` | block index + caller-supplied `file_size` (not wired into default load paths) | Caller creates a new cache or calls `BlockCache::invalidate()` after the file changes |

`refresh()` reparses the BPB/boot region and revalidates the FAT32 root chain.
Remounting constructs a new filesystem object, so all per-mount caches are
empty; the catalogue refresh path is what covers a mounted volume whose backing
image changed in place. `fs-mount`'s `AnyFs` wrapper forwards `refresh()` to
the inner `Fat32` or `ExFat` filesystem (`crates/fs-mount/src/lib.rs`), covered
by the host test `crates/fs-mount/tests/refresh.rs`.

### Tests (HOST TESTED)

Host tests replace a model with a different GGUF of the same byte size (same
file name, same directory entry size; the replacement is fragmented so stale
FAT sectors/cursors would follow the old chain), refresh the catalogue, and
assert that `inspect` returns the new metadata and `identity`/`verify` return
the new SHA-256, never the cached old values. The read-window unit test uses a
file of `2 * 64 KiB + 12345` bytes and checks window-boundary crossing, exact
EOF clamping, and refusal of every read past EOF with no block-device read past
EOF.

Commands run on 2026-12-18:

```sh
cargo test -p fs-fat32 --test cache_invalidation -- --nocapture
cargo test -p fs-exfat --test cache_invalidation -- --nocapture
cargo test -p model-store --lib reader::tests -- --nocapture
cargo test -p model-store --test cache -- --nocapture
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p storage-api -p model-store -p fs-fat32 -p fs-exfat
```

Results: `fs-fat32` `cache_invalidation` 2 passed; `fs-exfat`
`cache_invalidation` 2 passed; `model-store` `reader::tests` 5 passed;
`model-store` `cache` 4 passed; workspace clippy clean; all tests in
`storage-api`, `model-store`, `fs-fat32`, `fs-exfat` passed (including
existing `host_baseline` tests).

Commands run on 2026-12-18 for the `AnyFs` refresh forwarding (STEP 3c):

```sh
cargo test -p fs-mount --test refresh
cargo test -p fs-mount -p fs-fat32 -p fs-exfat -p model-store
```

Results: `fs-mount` `refresh` 2 passed (FAT32 and exFAT same-size replacement
through `AnyFs`); all tests in `fs-mount`, `fs-fat32`, `fs-exfat`,
`model-store` passed.


## Host baseline (HOST TESTED)

Measured on the host over an in-memory `MemBlockDevice` holding a freshly built
`mkdisk` image. `IoStats` is cumulative per mounted store and the test prints
the mount snapshot plus the delta for each phase. `ns` is 0 on this host path;
`cache_hits`/`cache_misses` were 0 before the FAT sector cache existed and are
counted afterwards. The small GGUF fixture is a valid 2-tensor llama file of
3264 bytes.

Commands, run on branch `p20/s` on 2026-12-18 (the "before" numbers were
recorded at commit 7af98a3 with the same commands):

```sh
cargo test -p fs-fat32 --test host_baseline -- --nocapture
cargo test -p fs-exfat --test host_baseline -- --nocapture
```

### After buffered GGUF read window (STEP 3a)

`model_store::inspect` and `read_shard_header_file` now read through one
fixed-size `reader::ReadWindow` allocated once per inspection with a fallible
allocation (at most 64 KiB and never larger than the file). Small metadata
reads are served from memory and a window miss refills with one aligned read.
Read-ahead is bounded by the minimum encoded size of the header entries still
to be read (including remaining string-array elements), so a refill never
reads past `data_offset` into tensor data; the final fields are read exactly.
The default `InspectLimits::chunk` is 64 KiB and still caps each `read_at`
request; the catalog test with `chunk: 17` continues to pass unchanged.

Commands, run on branch `p20/s` on 2026-12-18:

```sh
cargo test -p fs-fat32 --test host_baseline -- --nocapture
cargo test -p fs-exfat --test host_baseline -- --nocapture
```

Tiny fixture after the read window (mount and sequential 4 MiB lines are
unchanged from STEP 2 in requests/bytes/read_calls):

```text
FAT32 model-store inspect tiny.gguf (3264 bytes, arch=Some("llama")): IoStats { requests: 52, bytes: 26624, read_calls: 15, max_request_bytes: 512, cache_hits: 56, cache_misses: 1, ns: 0 }
exFAT model-store inspect tiny.gguf (3264 bytes, arch=Some("llama")): IoStats { requests: 51, bytes: 26112, read_calls: 15, max_request_bytes: 512, cache_hits: 34, cache_misses: 0, ns: 0 }
```

#### Real models in `models/`: before vs after the read window

Command (same test, before numbers measured with the library at commit
`ff0de94` and the real-model test harness added in this step; after numbers
measured with the read window):

```sh
cargo test -p fs-fat32 --test host_baseline host_baseline_inspects_real_models_print_io_stats -- --nocapture
```

The host test builds a sparse FAT32 image per model with the real file size
and the first 64 MiB of the model (the `InspectLimits::max_header_bytes`
bound) so real headers go through the FAT32 reader without copying multi-GiB
weights. Numbers are the per-inspection `IoStats` delta (mount excluded):
`requests`/`bytes` count block-device reads including metadata, and
`read_calls` counts `FileStore::read_at` calls. The after run also checked that
every inspected `ModelInfo` matches the pre-change snapshot in
`crates/fs-fat32/tests/host_baseline_real_models.snapshot` (including the tiny
fixture); the host test also passed with `BMLLM_WRITE_SNAPSHOT=1` before the
change and without it after the change.

| Model | File bytes | Before requests | Before bytes | Before read_calls | After requests | After bytes | After read_calls |
|---|---:|---:|---:|---:|---:|---:|---:|
| `qwen3.5-0.8b-q4_0.gguf` | 447418944 | 1003140 | 513607680 | 498048 | 713 | 10261504 | 180 |
| `smollm2-135m-f16.gguf` | 270885408 | 200969 | 102896128 | 99753 | 315 | 1770496 | 48 |
| `smollm2-135m-instruct-q4_0.gguf` | 77571104 | 200960 | 102891520 | 99765 | 179 | 1701376 | 49 |
| `smollm2-135m-instruct-q8_0.gguf` | 144811040 | 200992 | 102907904 | 99765 | 227 | 1725952 | 49 |
| `smollm2-135m-q4_0.gguf` | 77570592 | 200948 | 102885376 | 99753 | 179 | 1700864 | 49 |
| `smollm2-135m-q8_0.gguf` | 144810528 | 200980 | 102901760 | 99753 | 227 | 1725440 | 49 |
| `stories15M-f16.gguf` | 49550048 | 65330 | 33448960 | 32419 | 108 | 526848 | 28 |
| `stories15M-f32.gguf` | 98357920 | 65337 | 33452544 | 32411 | 144 | 545280 | 28 |
| `stories15M-q4_0.gguf` | 19077344 | 65310 | 33438720 | 32419 | 76 | 510464 | 28 |
| `stories15M-q8_0.gguf` | 26671328 | 65312 | 33439744 | 32419 | 78 | 511488 | 28 |
| `stories260K-f16.gguf` | 601248 | 1778 | 910336 | 883 | 49 | 33280 | 18 |
| `stories260K-f32.gguf` | 1185376 | 1762 | 902144 | 875 | 49 | 33280 | 18 |
| `stories260K-q4_0.gguf` | 277024 | 1778 | 910336 | 883 | 49 | 33280 | 18 |
| `stories260K-q8_0.gguf` | 379168 | 1778 | 910336 | 883 | 49 | 33280 | 18 |
| `tinyllama-1.1b-f16.gguf` | 2201017632 | 68075 | 34854400 | 33291 | 1646 | 1331200 | 28 |
| `tinyllama-1.1b-q4_0.gguf` | 619830560 | 67354 | 34485248 | 33291 | 517 | 752640 | 28 |
| `tinyllama-1.1b-q8_0.gguf` | 1169808672 | 67616 | 34619392 | 33291 | 910 | 953856 | 28 |

### After coalesced reads (STEP 2)

`read_at` walks the chain once per call and coalesces physically consecutive
clusters into runs (split at `MAX_REQUEST_BYTES = 256 KiB`; the 64 KiB baseline
chunks fit one request), uses the 1-block bounce buffer only for partial
sectors, and caches 8 FAT sectors in an LRU with hit/miss counters. ExFAT
NoFatChain streams map clusters without FAT lookups. Phase order in the test is
inspect, fragmented, contiguous so the cumulative `max_request_bytes` printed
with each delta is that phase's actual maximum.

```text
FAT32 mount: IoStats { requests: 2, bytes: 1024, read_calls: 0, max_request_bytes: 512, cache_hits: 2, cache_misses: 1, ns: 0 }
FAT32 model-store inspect tiny.gguf (3264 bytes, arch=Some("llama")): IoStats { requests: 349, bytes: 178688, read_calls: 115, max_request_bytes: 512, cache_hits: 247, cache_misses: 1, ns: 0 }
FAT32 fragmented 4 MiB in 64 KiB read_at calls: IoStats { requests: 8577, bytes: 4391424, read_calls: 64, max_request_bytes: 512, cache_hits: 16127, cache_misses: 257, ns: 0 }
FAT32 contiguous 4 MiB in 64 KiB read_at calls: IoStats { requests: 321, bytes: 4325888, read_calls: 64, max_request_bytes: 65536, cache_hits: 16255, cache_misses: 129, ns: 0 }
```

```text
exFAT mount: IoStats { requests: 16, bytes: 8192, read_calls: 0, max_request_bytes: 512, cache_hits: 0, cache_misses: 1, ns: 0 }
exFAT model-store inspect tiny.gguf (3264 bytes, arch=Some("llama")): IoStats { requests: 348, bytes: 178176, read_calls: 115, max_request_bytes: 512, cache_hits: 232, cache_misses: 0, ns: 0 }
exFAT fragmented 4 MiB in 64 KiB read_at calls: IoStats { requests: 1187, bytes: 4277760, read_calls: 64, max_request_bytes: 4096, cache_hits: 2125, cache_misses: 35, ns: 0 }
exFAT contiguous 4 MiB in 64 KiB read_at calls: IoStats { requests: 192, bytes: 4259840, read_calls: 64, max_request_bytes: 65536, cache_hits: 128, cache_misses: 0, ns: 0 }
```

### Before coalesced reads (STEP 1, commit 7af98a3)

Phase order was contiguous, fragmented, inspect; every device read was one
512-byte sector and the FAT sector cache did not yet exist.

```text
FAT32 mount: IoStats { requests: 2, bytes: 1024, read_calls: 0, max_request_bytes: 512, cache_hits: 0, cache_misses: 0, ns: 0 }
FAT32 contiguous 4 MiB in 64 KiB read_at calls: IoStats { requests: 8575, bytes: 4390400, read_calls: 64, max_request_bytes: 512, cache_hits: 0, cache_misses: 0, ns: 0 }
FAT32 fragmented 4 MiB in 64 KiB read_at calls: IoStats { requests: 8705, bytes: 4456960, read_calls: 64, max_request_bytes: 512, cache_hits: 0, cache_misses: 0, ns: 0 }
FAT32 model-store inspect tiny.gguf (3264 bytes, arch=Some("llama")): IoStats { requests: 357, bytes: 182784, read_calls: 115, max_request_bytes: 512, cache_hits: 0, cache_misses: 0, ns: 0 }
```

```text
exFAT mount: IoStats { requests: 16, bytes: 8192, read_calls: 0, max_request_bytes: 512, cache_hits: 0, cache_misses: 0, ns: 0 }
exFAT contiguous 4 MiB in 64 KiB read_at calls: IoStats { requests: 8320, bytes: 4259840, read_calls: 64, max_request_bytes: 512, cache_hits: 0, cache_misses: 0, ns: 0 }
exFAT fragmented 4 MiB in 64 KiB read_at calls: IoStats { requests: 8480, bytes: 4341760, read_calls: 64, max_request_bytes: 512, cache_hits: 0, cache_misses: 0, ns: 0 }
exFAT model-store inspect tiny.gguf (3264 bytes, arch=Some("llama")): IoStats { requests: 349, bytes: 178688, read_calls: 115, max_request_bytes: 512, cache_hits: 0, cache_misses: 0, ns: 0 }
```

Each test reads `models/contiguous.bin` and `models/fragmented.bin` (4 MiB
each, 64 KiB `read_at` calls, byte-compared against the host payload) and runs
`model_store::inspect_file` with `InspectLimits::default()` over
`models/tiny.gguf`. Mount is reported separately from the read and inspection
phases.
