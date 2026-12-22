# Phase 18 B — universal model storage, TUI and DSU exFAT study

Status: **HOST TESTED** (`fs-mount`, `tui`, lifecycle switch test),
**EMULATED** (QEMU FAT32/exFAT model load and model-switch lifecycle),
**SOURCE VERIFIED** (AOSP DSU behaviour, alioth read path), **PENDING**
(alioth physical re-verification of the generalised DSU mount; no phone was
touched for this workstream).

Nothing here adds a write path to physical UFS/phone storage: `fs-mount`
delegates writes to FAT32 only; exFAT returns `ReadOnly`; the alioth DSU
`DsuDisk` remains read-only 512-byte block device.

## 1. Unified mount (`crates/fs-mount`)

`no_std + alloc`, no `unsafe`. Public API:

- `FsKind { Fat32, ExFat }` with `as_str()` (`fat32` / `exfat`) and `Display`;
- `AnyFs<D> { Fat32(Fat32<D>), ExFat(ExFat<D>) }`, `impl FileStore` by
  delegation, `kind()`, `into_device()`;
- `probe_kind(sector0) -> Option<FsKind>` — cheap signature classification
  (`fs_exfat::probe`, or FAT32 BPB `"FAT32   "` at offset 82 + `0x55AA`);
- `mount_auto(device) -> Result<AnyFs<D>, MountError>` — reads sector 0
  **once** (`read_blocks(0)` with device block size), selects exFAT or FAT32,
  mounts the chosen filesystem and preserves mount failure details;
- `MountError::{UnknownFilesystem, Fat32(StorageError), ExFat(StorageError),
  Device(BlockError)}` with readable `Display` messages;
- `fat32_probe(sector0)` helper.

Device block sizes other than 512..=4096 are rejected as
`MountError::Device(BadBuffer)` before any I/O. Host tests (**HOST TESTED**,
6 passed) cover: FAT32 image from `mkdisk` (mount, list, read, write), real
exFAT image from `mkdisk --fs exfat` (detected, read, all writes `ReadOnly`),
synthetic exFAT signature selecting the exFAT path (`ExFat(Corrupt("exFAT
boot signature"))`), FAT32 signature with corrupt BPB, unknown filesystem,
timeout device error and unsupported block size.

## 2. Kernel / QEMU integration

- `kernel/src/disk_mode.rs` mounts virtio-blk through `fs_mount::mount_auto`
  (`with_store` / `with_store_kind_dtb`) and logs:
  `BMLLM: STORAGE fs=<fat32|exfat> source=virtio-blk read_only=<bool>
  device_bytes=...` (device geometry only; `FileStore::info()` is not called
  on mount because FAT32 `info()` scans the entire FAT for free space)
- Model loading (`kernel/src/model_store.rs`) and the TUI model catalogue use
  the unified store; persistence also mounts through it, so an exFAT disk
  reports `read_only=true` cleanly (exFAT `FileStore` writes return
  `ReadOnly`; the TUI store host logs
  `BMLLM: TUI STORAGE read_only=true (persistence keeps FAT32-only writes)`).
  Persistence mounts use a cheap-info wrapper (`StoreHost::with_store_persist`)
  that reports capacity as unknown so `persist::check_write` does not trigger
  a full FAT free-space scan on every settings save (which blocked the event
  loop for hundreds of ms); the Storage screen still queries full capacity.
- Disk selftest/verify remain FAT32-write capable and report
  `BMLLM: DISK SELFTEST PASS fs=fat32 ...`; an exFAT disk reports a clear
  read-only refusal instead of attempting a write.
- `tools/qemu-disk.sh` (**EMULATED**): PASS (selftest + persisted file verified
  after QEMU reboot), log shows `fs=fat32`.
- `tools/qemu-exfat-model.sh` (**EMULATED**): builds a 160 MiB exFAT image
  with `mkdisk --fs exfat` containing SmolLM2-135M Q4_0 + `.sha256`, boots
  `bmllm.mode=infer ... bmllm.model=models/smollm2.gguf`, requires
  `BMLLM: STORAGE fs=exfat source=virtio-blk read_only=true`, verified
  `MODEL_SOURCE` and llama.cpp 64-token parity. Result: PASS
  (`STORAGE fs=exfat ... read_only=true`, `integrity=verified`,
  `PASS: 64 tokens`). Skips cleanly if `mkdisk` has no `--fs exfat` option.
  Added as a `tools/verify.sh` stage.

## 3. Alioth DSU generalisation

`platform/alioth/src/ufs_dsu.rs`:

- `find` keeps every existing check (GPT validation/`validate_entries`,
  three liblp SHA-256 checksums, single `userdata` device, `map_extents`
  linear/4 KiB-aligned/in-range/overflow checks, ambiguity refusal) and
  accepts a first sector matching `fs_mount::probe_kind` (FAT32 **or**
  exFAT) instead of FAT32 only.
- `with_store` mounts `DsuDisk` with `fs_mount::mount_auto` and logs
  `BMLLM: STORAGE fs=<fat32|exfat> source=dsu read_only=true sectors=...`
  over the alioth UART console. `with_fat32` remains a thin wrapper.
- Kernel model loading and the TUI model disk call `with_store`.
- For the existing FAT32 DSU image the extent validation, `DsuDisk` read
  path and FAT32 mount are unchanged byte-for-byte; only the mount wrapper
  and console line changed. **PENDING physical re-verification** (owner
  device window) for both FAT32 and exFAT DSU images. No phone access was
  used here.

## 4. TUI model/storage views and lifecycle (P18-L-05)

`crates/tui` + `kernel/src/tui_mode.rs`:

- **Model list**: shows filesystem kind (`fat32`/`exfat`/`-`), size,
  shard count (`xN` from `CatalogEntry::shard_count`), arch, quant, source
  and integrity; header shows `disk=present/fat32|exfat` or `no storage`.
- **Inspect detail**: filesystem, shard count and header-only memory
  estimate breakdown from `model_store::estimate` (weights, KV, runtime
  buffers, tokenizer, temporary, reserve, total, storage, context, available
  heap, fits yes/NO) using the kernel's 2048-token context cap and 64 MiB
  reserve. The detail view reuses the header-only `ModelInfo` from the last
  catalogue `list()` when the entry's path/size/shard set/filesystem is
  unchanged, so opening detail does not block the event loop re-reading a
  large header over slow FAT reads.
- **Integrity verify / select+load** remain explicit; select is now gated by
  the header-only estimator before reading tensor bytes.
- **Readable storage errors**: `ModelErrorKind::{UnknownFilesystem, Device,
  Corrupt, OutOfBudget, ChecksumMismatch, Unsupported,...}` map to
  `"unknown filesystem: ..."`, `"device error: ..."`, `"corrupt model: ..."`,
  `"over memory budget: ..."`, etc.; `MountError` is classified into the
  same kinds instead of collapsing into a generic disk-unavailable note.
- **P18-L-05 fixed**: removed `Box::leak(Box::new(model))` and
  `LoadedModel::leak()` (and dead `BootModel::into_boot_bytes`). A
  heap-pinned `PinnedModel` owns the shard buffers (`LoadedShards` or
  embedded bytes) and the borrowed `Model<'static>`; it drops the `Model`
  (norm Vecs/layer descriptors) before the bytes. `SelectedModel` and
  `AppConfig` keep the opaque owner after `engine` and `bench` so engine,
  session/KV and benchmark runner drop first. `confirm_model_select` releases
  the previous engine/session/KV, bench and owner **before** calling
  `ModelHost::select`; a failed load drops the new owner too. The 1-switch
  per-boot cap is lifted.
- **Split GGUF in the kernel catalogue path**: `KernelModelHost::select`
  detects split entries (`shard_count > 1`, multiple shard paths, or a shard
  filename), calls `ModelCatalog::load_shards` and builds the multi-shard
  view with `Gguf::parse_shards` in `PinnedModel`. Console boot modes
  (`infer`/`chat`/`bench`) still use single-file `BootModel` because their
  consumers parse one contiguous slice; that wiring is an open follow-up.
- **TUI metrics view**: `ModelHost::profile_snapshot` exposes E's
  `telemetry::ProfileSnapshot`; `KernelModelHost` records TUI model
  selection/load time, fs-mount window, storage throughput, peak heap and
  allocator failures. `App` merges TTFT, prefill/decode tok/s and KV
  usage/bytes, and System -> Diagnostics renders the
  `METRICS (PROFILER on|off)` section (unmeasured values `N/A`).

Tests (**HOST TESTED**):

- `crates/tui`: `runtime_model_switch_releases_previous_model_before_next_load`
  switches 10 times in one boot, asserts the previous owner is dropped before
  each next `select` (drops seen = 0,1,...,9), and dropping the App frees the
  last owner; also tests for profiler metrics formatting, readable errors
  (unknown fs/device/over-budget) and models/details fields.
- `crates/fs-mount`: 6 tests (above).
- QEMU lifecycle selftest (`bmllm.tui_model_switch_test=N`,
  `tools/qemu-disk-lifecycle.sh`, **EMULATED**, also a `tools/verify.sh`
  stage): loads/drops the `stories260K` disk model 4 times with the real
  catalogue host. Result: PASS. `CountingAlloc` live bytes return to the
  exact baseline on every iteration, proving model bytes, norms and
  session/KV are freed. QEMU heap free bytes show small run-dependent
  free-list fragmentation (the QEMU heap has a fixed 64-entry free list);
  the kernel selftest bounds the drift to 4 KiB and the wrapper parses every
  iteration line and the summary to require exact live-byte equality. No
  bytes are leaked.

## 5. DSU exFAT provisioning study (SOURCE VERIFIED only)

Question: can Android's DSU (`gsi_tool` / `DynamicSystemClient`) install an
image whose payload is an exFAT filesystem?

**Yes — DSU treats `system_gsi` as an opaque byte stream.** Sources reviewed
2026-12-17 (no phone access):

- AOSP `platform/system/gsid/gsi_tool.cpp`: `gsi_tool install` requires root,
  `--gsi-size` (positive), optional `--userdata-size`; it checks `--gsi-size
  % LP_SECTOR_SIZE (512) == 0`, opens an install, creates `userdata` and
  `system_gsi` partitions, and streams stdin bytes with
  `commitGsiChunkFromStream(stream, gsiSize)`. It does not parse or validate
  the payload filesystem.
- AOSP `platform/system/gsid/gsi_service.cpp` / `gsi_installer.cpp`:
  `GsiInstaller::PreallocateFiles` preallocates a fiemap-backed `system_gsi`
  file of `gsi_size` bytes in `/data/gsi` (attributes `LP_PARTITION_ATTR_READONLY`)
  plus `userdata_gsi`, records extents in `liblp` metadata
  (`/metadata/gsi/dsu/<slot>/lp_metadata` on block device `userdata`), and
  maps `system_gsi` through a dm-linear target to write the raw bytes.
  `PerformSanityChecks`: free space in the install directory must be strictly
  greater than `gsi_size + userdata_size` and at least 40% of the filesystem
  must be free; `gsi_size` must be a multiple of 512 bytes. Default
  `userdata_gsi` is 2 GiB in `gsi_installer.cpp` (`kDefaultUserdataSize`),
  and the Phase 17 install passed `--userdata-size 2147483648` explicitly
  (CLI help text mentions 8 GiB as a default in some versions; passing the
  value explicitly avoids ambiguity).
- The existing Phase 17 observations agree: `gsi_tool install` accepts a raw
  600 MiB image (not an Android GSI), extents are 512-byte sectors on
  `userdata`, and gsid writes through f2fs encryption so the plaintext image
  was written through the DSU's own dm-linear extents
  (`docs/provenance.md` "Android DSU / liblp facts",
  `benchmarks/results/alioth-baremetal/phase17-dsu-model-2026-12-16/README.md`).

Consequences for an exFAT model image:

1. Provisioning steps are identical to Phase 17; build the image with
   `tools/mkdisk.sh <image> --fs exfat --size-mib N --add ...`. Its first
   sector carries the exFAT signature and its size is a multiple of 512 bytes
   (MiB multiples), satisfying the install checks.
2. Android/AVB never boots the disabled DSU slot, so no ext4/AVB footer is
   required for our use (`gsi_tool disable` after install, as in Phase 17).
   The owner must keep the slot disabled; enabling a boot of an exFAT
   `system_gsi` would fail (Android expects a system filesystem/AVB image).
3. On bare metal, `find` accepts the exFAT boot signature via
   `fs_mount::probe_kind`, `mount_auto` mounts it read-only, and model loading
   runs the same sidecar verification. `system_gsi` remains read-only; exFAT
   write methods return `ReadOnly` and no bare-metal write path exists.

Size limits and open measurements:

- `gsi_size` must be a multiple of 512 bytes and fit in `/data/gsi`; must
  satisfy free space `> gsi_size + userdata_size` and >= 40% free on `/data`.
- Host-side `ufs_dsu.rs` supports at most `MAX_EXTENTS = 128` extents for
  `system_gsi` (AOSP limits DSU fragmentation to `kMaximumExtents = 512`);
  fiemap fragmentation beyond 128 extents would be rejected as `"extent
  count"` even if gsid accepted it.
- exFAT removes the FAT32 4 GiB per-file limit, but DSU image size is still
  bounded by `/data` free space and the kernel's 64 MiB inference reserve
  plus model RAM budget (see `docs/phase18/large-models.md`).
- The actual `/data` free space on the target alioth unit is not measured in
  this worktree; the Phase 17 install used a 600 MiB `gsi_size` and 2 GiB
  `userdata_size`. A larger exFAT image needs an owner check of `df -h /data`
  before install (**PENDING** device window).

Blockers: none on the source path. If a future gsid build did reject a
non-Android payload, the fallback provisioning design keeps the phone
untouched beyond the owner-run DSU install: build the exFAT image on the host,
have the owner install a same-sized placeholder image through `gsi_tool`
(which allocates the extents), then write the exFAT image's plaintext bytes
host-side through the DSU-allocated extents only (for example via the owner's
root shell and the DSU dm-linear target, mirroring the Phase 17 step). Bare
metal never writes; this repository ships no command that writes phone
partitions, and no such command was used.
