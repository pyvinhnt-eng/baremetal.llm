# Phase 18 B — native read-only exFAT

Status: implementation complete in `crates/fs-exfat` (behind the frozen public
API in `src/lib.rs`) and host image output in `tools/mkdisk` (`--fs exfat`).
Evidence labels: **HOST TESTED** for the crate tests and `mkdisk` round trip;
an optional, author-run cross-check against a locally generated macOS image runs
only when `BMLLM_EXFAT_MAC_IMAGE` is supplied and is skipped by default (no
image, hash or log is committed; not part of CI); QEMU boot from an exFAT disk
is **PENDING** (workstream B). No phone-specific or UFS code is involved.

## Design

The crate is `#![no_std]` + `alloc`, contains no `unsafe`, and depends only on
`block-device` and `storage-api`. It never calls `BlockDevice::write_blocks`;
every `FileStore` write method returns `StorageError::ReadOnly` immediately.

| Module | Responsibility |
|---|---|
| `layout.rs` | Boot region parse/validate, geometry checks with checked `u64` arithmetic, main boot checksum (sectors 0..10 vs 11) and backup boot region fallback (sectors 12..23). |
| `fat.rs` | Active-FAT sector cache, 32-bit FAT entry classification, bounded chain walk with cycle detection (max steps = `ClusterCount`), stream-chain validation for FAT chains and `NoFatChain` runs, and a cluster-run iterator coalescing consecutive clusters for directories and files. |
| `dir.rs` | Directory entry sets: primary File (`0x85`) + Stream Extension (`0xC0`) + File Name (`0xC1`) × N; 16-bit SetChecksum; `NameLength`/`NameHash`; root critical entries Allocation Bitmap (`0x81`) and Up-case Table (`0x82`), Volume Label (`0x83`) ignored; deleted entries skipped, entry `0x00` ends the directory; bounded entry cap (`131072` raw entries per directory). |
| `upcase.rs` | Up-case Table decode and checksum validation, NameHash computation, case-insensitive comparison, and the spec's default ASCII mapping when the table is absent. |
| `bitmap.rs` | Allocation Bitmap validation and streaming free-cluster count (bounded by bitmap bytes, no volume-sized allocation). |
| `builder.rs` (feature `image-builder`, also `cfg(test)`) | Deterministic exFAT metadata image builder shared by crate tests and `tools/mkdisk`. Writes boot/FAT/bitmap/upcase/directories through a caller callback and returns file placement (`BuiltFile`), so tests can place file bytes sparsely. |

### Boot region and geometry

`parse_boot_region` requires a device block size of 512/1024/2048/4096 bytes,
reads the main boot sector, validates it, verifies the 32-bit rotate/add boot
checksum over sectors 0..10 (skipping VolumeFlags bytes 106–107 and
PercentInUse byte 112 in sector 0) against sector 11, and falls back to the
backup region at sector 12 (checksum at sector 23) if the main region is
malformed or has a bad checksum. Validation covers:

- `JumpBoot` `EB 76 90`, `FileSystemName` `"EXFAT   "`, `0xAA55` signature,
  zeroed `MustBeZero` bytes 11..64;
- `FileSystemRevision` major version 1 (`1.x`);
- `BytesPerSectorShift` 9..12 and equal to the device block size;
- `SectorsPerClusterShift` such that cluster size ≤ 32 MiB;
- `NumberOfFats` 1 or 2, with `VolumeFlags` bit 0 selecting an existing active
  FAT;
- `VolumeLength` fits the device; FAT offset/lengths and cluster heap offset
  fit inside `VolumeLength`; the FAT has at least `ClusterCount + 2` entries;
- `ClusterCount` nonzero and ≤ `0xFFFF_FFF5`; cluster heap fits the volume;
- `FirstClusterOfRootDirectory` in `2..=ClusterCount + 1`;
- PercentInUse either ≤ 100 or `0xFF`.

All offsets are computed in `u64` with `checked_*` arithmetic.

### Directories, up-case and lookup rules

Entry sets are validated for SetChecksum, secondary count (stream + exact
File Name entry count), NameLength `1..=255`, UTF-16 validity (unpaired
surrogates and embedded NUL rejected), NameHash and stream bounds. A stream's
`DataLength` must fit the cluster heap; `ValidDataLength` must not exceed
`DataLength`. FAT chains are validated to the end of chain on first use
(detecting cycles and truncated chains); `NoFatChain` streams are extent
checked in O(1). A single-entry validation cache and a sequential read cursor
keyed by file identity avoid re-walking the FAT on every `read_at` call (the
large contiguous GGUF case is O(1) per call anyway).

Path handling follows the frozen `storage-api` contract (P18-R-01):

- `list` decodes UTF-16 names to UTF-8 and returns all valid names, including
  non-ASCII names such as `模型.gguf` and `Ünïcode.txt`. Callers that can only
  handle the ASCII store contract (for example `ModelCatalog::discover`) filter
  such entries themselves.
- Path arguments to `list`, `size`, and `read_at` are validated through
  `storage_api::validate_path` exactly like `fs-fat32`: `/`-separated,
  non-empty components of ASCII `[A-Za-z0-9._-]`, no `.`/`..` components, and at
  most 255 bytes total (`""` is accepted only by `list` as the root). Anything
  else — including otherwise valid UTF-8 names on disk — returns
  `StorageError::BadPath`; missing components return `NotFound`.
- Lookup of an ASCII path stays case-insensitive through the loaded Up-case
  Table (NameHash style mapping), so `MODELS/HELLO.GGUF` finds
  `models/hello.gguf` and `models/mixedcase.txt` finds `models/MixedCase.TXT`.
  Unicode-named files remain listable and readable through the crate-internal
  entry lookup (covered by a test-only accessor in crate tests), but they are
  not addressable through the frozen `FileStore` path API.
- If the root directory has no Up-case Table entry, the spec's mandatory
  default mapping for ASCII (`a`–`z` → `A`–`Z`, everything else identity) is
  used. A present table is checksum-verified (bad checksum fails mount) and
  loaded up to 128 KiB; code units beyond a shorter table map to themselves
  (this matches macOS's 5836-byte table).
- If the root has no Allocation Bitmap entry, `info().free_bytes` is `None`
  and the volume is still readable. A present bitmap must have
  `DataLength = ceil(ClusterCount / 8)` and is scanned in bounded blocks.

### Reading

`read_at` supports 64-bit offsets and lengths. Bytes in
`[ValidDataLength, DataLength)` are zero-filled without touching the device;
reads stop at `DataLength` and return `Ok(0)` at or past EOF. Data is read from
FAT chains or contiguous `NoFatChain` runs; direct block reads are used for
aligned ranges, with a sector scratch buffer for partial blocks. `size`
returns `DataLength` after chain validation.

`info()` reports `total_bytes = ClusterCount × ClusterSize`, `free_bytes` from
the Allocation Bitmap when present, and `read_only: true`.

## Limits and unsupported features

- Read-only: all mutation methods return `ReadOnly`; no write path exists and
  no UFS/platform code is linked.
- No support for exFAT volume GUID entries, TexFAT, or vendor extensions;
  unknown in-use primary entries are ignored.
- Timestamps, drive select, partition offset, serial number, volume dirty /
  media-failure flags, and PercentInUse are parsed/ignored (only basic range
  validation on PercentInUse).
- Allocation bitmap bits are not cross-checked against FAT/stream chains at
  mount; the bitmap is used only to report free space.
- Directory traversal is capped at 131072 raw entries per directory; streams
  and chains are bounded by `ClusterCount`.
- One validated-file cache and one read cursor per mounted volume; switching
  files restarts the cursor.
- The `image-builder` feature is the only public addition beyond the frozen
  API; `ExFat`, `probe`, `mount`, `into_device` and the `FileStore` impl keep
  their frozen signatures.

## Provenance

The implementation, image builder, tests and `tools/mkdisk` exFAT writer were
written from scratch for this repository from Microsoft's published "exFAT
file system specification" (2019, open specification, docs.microsoft.com), plus
the repository's existing `crates/storage-api` and `crates/block-device`
contracts. No GPL code (including Linux `fs/exfat`) was copied or consulted as
source; no third-party crate was added and there are no new dependencies beyond
the existing workspace crates. License: Apache-2.0 (repository license). The
host image builder uses the same metadata layout as the reader and is not
derived from `mkfs.exfat`/`newfs_exfat`.

Optional macOS cross-check (not CI): the test
`integration_tests::macos_generated_image_if_present` returns immediately unless
`BMLLM_EXFAT_MAC_IMAGE` is set to a readable path of raw exFAT filesystem bytes
(a disposable image generated locally on macOS, for example with `hdiutil
create -fs ExFAT` and populated with the optional files below). No image, hash,
log or table-size assertion is committed, and the default `cargo test` run
exercises none of this path. When the variable is set, the test only asserts
that the image mounts, `list("")` is non-empty and `info().total_bytes > 0`; if
a listed `models/hello.gguf` exists it checks its 5120-byte contents and ASCII
case-insensitive `MODELS/HELLO.GGUF` size, and if the listed `模型.gguf` /
`models/nested/Ünïcode.txt` names exist it reads them through the crate-local
relaxed lookup (the public `FileStore` path API rejects non-ASCII paths). It
does not assert the Up-case Table length/checksum or internal `NoFatChain`
flags. To reproduce locally:

```sh
hdiutil create -size 16m -fs ExFAT -volname BMLLM /tmp/bmllm-mac.dmg
hdiutil attach /tmp/bmllm-mac.dmg
# create the optional fixtures under /Volumes/BMLLM/models:
#   hello.gguf = 5120 bytes (0..255 repeated 20 times)
#   模型.gguf = "unicode payload"
#   nested/Ünïcode.txt = "abc"
hdiutil detach /Volumes/BMLLM
hdiutil convert /tmp/bmllm-mac.dmg -format UDRW -o /tmp/bmllm-mac.dmg.raw
# pass the raw filesystem bytes (e.g. the partitionless volume bytes) to:
BMLLM_EXFAT_MAC_IMAGE=/path/to/raw-exfat.bin cargo test -p fs-exfat macos_generated
```

The exact raw extraction step depends on the `hdiutil` layout chosen; the test
does not invoke `hdiutil` or `newfs_exfat` itself and skips when the variable is
unset or unreadable.

## `tools/mkdisk` exFAT mode

```
tools/mkdisk.sh <image.raw> --fs exfat [--size-mib N] \
  --add model.gguf models/model.gguf \
  --add model.gguf.sha256 models/model.gguf.sha256
```

FAT32 remains the default (`--fs fat32` or no `--fs`). The exFAT mode uses the
shared `fs_exfat::builder` metadata writer and streams host files into their
allocated offsets, producing the same `models/*.gguf` + `.sha256` layout as
the FAT32 disk, without the 4 GiB − 1 file-size limit. The CLI accepts `--fs`
before or after other arguments; `parse_args` remains available with the
FAT32 default and `parse_args_with_fs` returns the selected format.

## Test matrix

All tests below are **HOST TESTED** on this machine (`cargo test -p fs-exfat`,
`cargo test -p mkdisk`).

| Test | Coverage |
|---|---|
| `layout::tests::parses_valid_main_boot_region` | Valid boot region/geometry/layout offsets. |
| `layout::tests::falls_back_to_backup_boot_region` | Bad main checksum/signature falls back to backup; both bad → `Err`. |
| `layout::tests::rejects_bad_geometry_and_checksum` | Checked geometry, boot checksum, absurd fields, wrong block size. |
| `layout::tests::two_fats_use_active_fat_flag` | Two FATs with `VolumeFlags` active FAT selection. |
| `fat::tests::chain_runs_and_contiguous_ranges` | Coalesced FAT runs, expected-length truncation, `NoFatChain` extent checks. |
| `fat::tests::cyclic_truncated_bad_and_out_of_range_chains` | Self/mutual loops, truncated chain, free/bad/out-of-range FAT entries, bounded iteration. |
| `dir::tests::set_checksum_skips_only_primary_checksum_bytes` | SetChecksum excludes primary bytes 2–3 only. |
| `upcase::tests::*` | Default/table mapping, NameHash case/order, 32-bit table checksum. |
| `integration_tests::lists_reads_unicode_and_case_insensitive_paths` | Contiguous + fragmented files, nested dirs, UTF-8 listing of `模型.gguf`/`Ünïcode.txt` (public `FileStore` args reject them with `BadPath`; test-only relaxed lookup reads their bytes), ASCII case-insensitive lookup, `list`/`size`/`read_at`, info, all writes `ReadOnly` with a panicking-on-write device. |
| `integration_tests::many_entries_in_multiple_directory_clusters` | 40 entries spanning multiple directory clusters with FAT chain. |
| `integration_tests::valid_data_length_reads_zero_past_vdl` | `ValidDataLength < DataLength` zero fill, size remains `DataLength`. |
| `integration_tests::sparse_five_gib_file_reads_beyond_four_gib` | 5 GiB `NoFatChain` file on a `HashMap`-backed sparse device, reads at offsets > 4 GiB, 4 GiB boundary crossing, sequential chunk cursor, random backward access. |
| `integration_tests::malformed_metadata_is_rejected_without_panics` | Bad boot checksum (main fallback and both bad), absurd geometry, bad Up-case checksum, missing Up-case default, missing/validated bitmap, bad SetChecksum, bad NameHash, NameLength 0, cluster out of range, DataLength past heap, VDL > DataLength, truncated chain, cyclic FAT. |
| `integration_tests::mutation_fuzz_never_panics` | 400 deterministic xorshift-mutated images; mount/list/size/read/info/write never panic. |
| `integration_tests::macos_generated_image_if_present` | Optional author-run macOS image cross-check when `BMLLM_EXFAT_MAC_IMAGE` is set; skips by default (no image/log committed). |
| `mkdisk::tests::*` | Existing FAT32 geometry/long-name tests unchanged. |
| `mkdisk::created_image_mounts_and_replaces_files` | Existing FAT32 round trip unchanged. |
| `mkdisk::created_exfat_image_mounts_and_reads_models_with_sidecar` | `--fs exfat` equivalent image with model + `.sha256` mounts in `fs-exfat` and reads back verbatim; writes refused; bad path rejection. |
| `mkdisk::cli_fs_mode_defaults_to_fat32_and_accepts_exfat` | CLI default FAT32, `--fs exfat`, invalid `--fs`. |

Not tested here: QEMU virtio-blk boot/mount of an exFAT image (workstream B,
EMULATED), any physical-device usage (out of scope/PENDING), and the full
Phase 18 acceptance suite.
