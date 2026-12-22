# QEMU filesystem decision

Use FAT32 over the raw virtio-blk image. macOS can read and write FAT volumes, and mtools can copy model files directly into a raw image. FAT32 has a 4 GiB minus one byte file limit, which covers the Phase 17 models. Host and guest must take turns owning the image. [Apple Disk Utility formats](https://support.apple.com/guide/disk-utility/file-system-formats-dsku19ed921c/22.7/mac/27), [Microsoft FAT specification](https://www.pcjs.org/documents/papers/microsoft/MS_FAT_OVERVIEW_103-2000-12-06.pdf)

| Option | Implementation and crash behavior | License, runtime and host tools |
| --- | --- | --- |
| In-tree FAT32 | Implement BPB validation, cluster chains, VFAT names and directory entries. Publish a replacement by updating a single short directory entry after the new chain is durable. Recover unpublished chains and retired chains at mount. | Apache-2.0, `no_std` with `alloc` for directory results and recovery. Native macOS FAT support. |
| `fatfs` | Full FAT and VFAT support would reduce parsing work, but the public file and rename APIs do not give the sector-level publication and recovery ordering required for replacement. | MIT. The released 0.3.6 uses the older `core_io` path for `no_std` and makes `alloc` optional. Upstream has moved past `core_io` since that release. [Release](https://docs.rs/crate/fatfs/0.3.6), [upstream changelog](https://github.com/rafalh/rust-fatfs/blob/master/CHANGELOG.md) |
| `embedded-sdmmc` | Active embedded FAT16/32 implementation with its own block trait. Its write interface would still need a publication mechanism, and short-name operations would complicate model and application paths. | MIT OR Apache-2.0, `no_std` without `alloc`. Upstream version 0.10 documents VFAT name iteration and 8.3 file handling. [Upstream](https://github.com/rust-embedded-community/embedded-sdmmc-rs), [release documentation](https://docs.rs/crate/embedded-sdmmc/0.10.0) |
| ext2 | Adds inode, block map and group metadata handling. ext2 has no journal, so crash-atomic replacement still needs guest-side transaction ordering and recovery. | An original Rust implementation could use Apache-2.0 and `no_std`. The Linux implementation is GPL and macOS has no native ext2 workflow. [Linux ext2 documentation](https://www.kernel.org/doc/html/latest/filesystems/ext2.html) |
| littlefs | Copy-on-write data and metadata logging provide power-loss resilience. A Rust port or binding and a host image importer would still be needed. | Upstream C is freestanding with optional static buffers, but its BSD-3-Clause license is outside the phase allowlist. macOS needs additional tooling. [Upstream design and license](https://github.com/littlefs-project/littlefs) |
| Custom log-structured store | Append new data, flush, then publish a checksummed root. Compaction, free-space accounting and recovery need their own format and tests. | Apache-2.0 and `no_std` are straightforward. Model imports would always require a dedicated tool. |

## Crash model

The storage contract models power loss at a logical block boundary and requires `flush` to make completed writes durable. Use 512–4096 byte logical blocks matching the FAT sector size. The kernel owns the image exclusively while mounted.

Set and flush the primary FAT dirty marker before changing metadata. Treat the primary FAT as authoritative if power is lost between mirrored writes. For replacement, use an unpublished FAT cluster chain as the temporary file. Flush its data and FAT links, then publish its first cluster and size together in one short-directory-entry block write and flush again. Release the old chain after publication. For a newly created path, stage its VFAT entries first and publish the short entry last. Remove files by retiring their short entries before releasing data.

On a dirty mount, walk the reachable directory tree and file chains, reject invalid links and cross-links, reclaim unreachable allocations, and synchronize the FAT copies before marking the volume clean. The same recovery can restart after a second interruption. A clean volume uses ordinary FAT32 metadata and can be edited with host FAT tools after detaching it from QEMU. No third-party crate is needed.


## Implementation and host tooling

`crates/fs-fat32` implements the FAT32 `FileStore` over any
`block_device::BlockDevice`: `mount` validates the BPB/geometry and recovers a
dirty volume before use; `list`, `size`, `read_at`, `write_atomic`, `remove`,
`create_dir_all` and `info` are exposed with bounded reads and no panics on
corrupt media. `write_atomic` builds a complete new cluster chain in
unpublished clusters, flushes its data and FAT links, then publishes the new
first cluster and size by rewriting one short directory entry and flushing
again; the old chain is freed only after publication. New paths stage VFAT
long entries before the short entry, and `remove` retires the short entry
before freeing clusters. At mount, a dirty volume's directory tree is walked
with loop/cross-link checks and unreachable chains (including interrupted
publications or retirements) are reclaimed before the clean marker is set;
there are no temporary directory entries to clean up because the temporary
data is an unpublished chain. The crate is Apache-2.0, `no_std + alloc`; no
third-party crate is used, so no license file was added.

`tools/mkdisk.sh <image> [--size-mib N] [--add <host-file> <guest-path>]...`
is a small std Rust host tool (`tools/mkdisk`, Apache-2.0) that creates a
disposable raw FAT32 image from scratch (boot sector, FSInfo, two FATs, VFAT
long names) and copies host files (for example a GGUF) into it; it needs no
`mformat`/`mtools`/`hdiutil` and never touches a physical disk. By default it
sizes the image automatically and enforces the FAT32 minimum cluster count;
`target/disks/` is a convenient disposable location.

`platform/qemu-virt/src/virtio_blk.rs` drives QEMU's virtio-mmio v2 block
transport: DTB discovery of `virtio,mmio` slots, `VIRTIO_F_VERSION_1` feature
negotiation (plus optional `RO`/`FLUSH`), bounded polling, validated DMA
rings/bounce buffer, and `BlockDevice::read_blocks`/`write_blocks`/`flush`.
The QEMU scripts accept an opt-in raw disk with
`BMLLM_DISK_IMAGE=<image>`, adding
`-drive if=none,file=<image>,format=raw,id=d0 -device virtio-blk-device,drive=d0`
and `-global virtio-mmio.force-legacy=false`.

## Verification evidence

| Check | Evidence |
|---|---|
| `cargo test -p fs-fat32`: reverse/replace/create at every write boundary torn-write recovery; corrupt boot, cluster loops, out-of-range clusters, cross-links, corrupt directory entries; `MemBlockDevice::TimeoutAfter` -> `Device` errors; 64 deterministic random corruptions without panic | HOST TESTED |
| `cargo test -p mkdisk`: image build, mount/list/read/replace/remove round trip, bad path/size rejection | HOST TESTED |
| `cargo test` in `platform/qemu-virt`: DMA layout validation, request/descriptor encoding, DTB scan | HOST TESTED |
| `tools/qemu-disk.sh`: `bmllm.disk=selftest` mounts the image, lists root, writes and reads back `selftest/persist.bin`, then a second QEMU boot on the same image with `bmllm.disk=verify` reads the persisted bytes | EMULATED |
