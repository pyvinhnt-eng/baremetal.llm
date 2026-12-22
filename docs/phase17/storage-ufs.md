# Phase 17 A — storage abstraction review, GPT discovery, UFS feasibility

Evidence classes: SOURCE VERIFIED / HOST TESTED / EMULATED / PHYSICAL VERIFIED /
BLOCKED (see `docs/ARCHITECTURE.md` §5). Nothing in this document is PHYSICAL
VERIFIED. No phone was touched while writing it.

## 1. Review of the frozen contracts (`block-device`, `storage-api`)

Scope: no_std suitability, bounds handling, DMA / cache concerns for real
hardware. The contracts are **not changed**; proposals are listed at the end
and are for the orchestrator to accept or reject. Evidence: SOURCE VERIFIED.

### 1.1 no_std suitability

* `block-device` is `#![no_std]`, no alloc, no dependencies; only `core::fmt`.
  `MemBlockDevice` borrows a caller buffer, so it needs no allocator. OK.
* `storage-api` is `no_std` + `alloc` (needs `String`/`Vec`); acceptable for the
  kernel, which already has a heap. `Device(&'static str)` / `Corrupt(&'static
  str)` keep errors allocation-free and `Clone`. OK.
* Traits take `&mut self` and are not `Send`/`Sync`-bounded. Fine for a
  single-threaded boot path; a shared device behind worker threads would need a
  lock owned by the backend (not the contract).

### 1.2 Bounds and validation

* `check_request` rejects zero block size, zero length, non-multiple length
  (`BadBuffer`), `lba + count` overflow and `end > block_count`
  (`OutOfRange`) using `checked_add`. `lba = u64::MAX` is covered by a test.
  Validation runs before any side effect in `MemBlockDevice` (read and write).
* `MemBlockDevice::read_blocks` converts with `lba as usize * block_size as
  usize`; on the 64-bit targets we ship this cannot overflow because
  `check_request` already bounded `end <= data.len() / block_size`. The same
  bound applies on 32-bit hosts. The 32-bit fault-injection path separately
  multiplies `blocks_written` before clamping it, so an extreme injected
  count can overflow there. The `u32` request counters can also wrap or
  panic after enough operations. These are implementation limits in the
  test device.
* Error precedence: a write to a read-only device with a bad range returns
  `OutOfRange`, not `ReadOnly` (validation first). Harmless, but a policy
  wrapper that must guarantee `ReadOnly` for every write should check
  `read_only` before `check_request`. Real physical backends should do that:
  the UFS read-only path should never reach range logic on a write.
* `MemBlockDevice::new` does not reject `block_size == 0`; `info()` guards the
  division with `max(1)` and `check_request` then yields `BadBuffer`. No
  panic path was found. OK.
* `TimeoutAfter` counts only requests that passed validation; a malformed
  request never consumes the budget. Matches "validate before touching
  hardware".

### 1.3 DMA and cache concerns for real hardware

The trait passes a caller `&mut [u8]` straight to `read_blocks`. For
MemBlockDevice that is a copy; for a DMA-capable controller (UFSHCI,
virtio-blk) it is a hazard. Findings:

1. **Caller buffers may be cacheable (Normal-WB).** The alioth MMU
   (`platform/alioth/src/mmu.rs`) maps RAM Normal-WB and supports a separate
   Normal Non-cacheable DMA range, currently reserved for USB. A UFS backend
   should own its descriptor and bounce buffers and copy into the caller's
   slice after completion. Until UFS coherency is established, use a dedicated
   non-cacheable mapping or whole cache-line-aligned buffers with direction-
   appropriate maintenance. Clean CPU-written descriptors before submission,
   prepare receive lines before DMA, and invalidate device-written completion
   and data lines before CPU access. `mmu.rs` has cache-maintenance primitives.
   DMA address translation and submission/completion ordering still apply.
2. **Timeout while a DMA is in flight.** `BlockError::Timeout` returns control
   to the caller, who may free or reuse `buf`. If the controller is still
   running it will later write into that memory. A bounce buffer owned by the
   driver keeps this hazard away from caller memory. After timeout the driver
   must retain and quarantine every exposed buffer until it can prove the
   controller is quiescent. It must reject new requests while recovery is
   unresolved.
3. **Alignment.** `BadBuffer` documents "misaligned for DMA", but a `&mut [u8]`
   has only 1-byte alignment and the contract exposes no alignment
   requirement, so callers cannot know it. With rule 1 (bounce buffers) the
   backend never needs to reject for alignment, so `BadBuffer` stays purely a
   length error. Hardware alignment requirements the backend must itself
   satisfy (UFSHCI, JESD223): UTRD list base 1 KiB-aligned, UCD (command
   descriptor) base 128-byte-aligned, PRDT data base dword-aligned, byte count
   a dword multiple, and at most 256 KiB per PRDT entry. These bounce-buffer
   constraints are internal to the UFS backend.
4. **Transfer size.** A caller may pass an arbitrarily large `buf`. The
   backend must chunk to its own limit (bounce buffer size and PRDT/READ(10)
   limits) inside `read_blocks`. Nothing in the contract forbids this, so it
   works; callers (GPT, filesystem) should still read in modest chunks.
5. **Time source.** "Return `Timeout` instead of waiting forever" needs a
   monotonic timer; the trait has none. Backends must carry their own timer
   handle (e.g. a counter-based deadline from `platform-api`'s timer) at
   construction. Not a contract bug, but each backend must document its bound.
6. **Block size.** The external 128 GB alioth log records 4096-byte logical
   blocks. The local 256 GB capacity dump uses Linux's 512-byte reporting units
   and leaves its logical size open (`docs/hardware/alioth-capability-matrix.md`
   §6). Consumers use `info().block_size`. The backend must measure geometry
   per LUN.
7. **`flush` default is `Ok(())`** even on a read-only device. Reasonable;
   a read-only UFS backend should keep the default and return `ReadOnly` from
   `write_blocks` before touching any register.

### 1.4 `storage-api`

* `validate_path` is strict (ASCII `[A-Za-z0-9._-]`, no `.`/`..`, <= 255 bytes);
  rejects empty components, leading/trailing `/`. No panic paths.
* `read_all` allocates `size` bytes up front: a corrupt or hostile size on
  media (up to `usize::MAX`) would abort on allocation failure. The
  implementation (Agent B) must validate sizes against the medium before
  returning them from `size()`; `read_all` itself is a convenience and model
  loading should use `read_at` (the documented bounded-memory path). The
  `QuotaExceeded` mapping only covers `u64 -> usize` truncation.
* `read_at` returns bytes read (short reads allowed); `read_all` handles short
  reads and EOF (`Corrupt("file shorter than its size")`). OK.
* `write_atomic` needs a verified durability boundary on writable backends.
  Filesystem metadata and device flush ordering matter in addition to writing
  the new file contents. A read-only backend can return `ReadOnly`.

### 1.5 Proposed contract changes (NOT applied)

| # | Proposal | Reason | Verdict |
|---|---|---|---|
| P1 | Add `BlockInfo::max_transfer_blocks: u32` (or a default method `fn max_transfer_blocks(&self) -> u32 { u32::MAX }`) | Lets callers size reads to a backend's bounce buffer instead of relying on hidden chunking | optional; a default method is source-compatible |
| P2 | Document in the trait doc: "backends must not DMA directly into `buf`; a `Timeout` leaves `buf` contents unspecified" | Stops the in-flight-DMA hazard (§1.3.2) being re-introduced by a zero-copy optimisation | doc-only, no code change |
| P3 | In `BlockError::BadBuffer` doc, drop "or misaligned for DMA" | Callers cannot satisfy an alignment they cannot see (§1.3.3) | doc-only |
| P4 | Say that read-only devices check `read_only` before range validation (precedence) | Deterministic `ReadOnly` for writes (§1.2) | doc-only |
| P5 | `FileStore::read_all`: note it must not be used on untrusted/unbounded sizes | §1.4 | doc-only |

None of these blocks Phase 17. The contract is workable as frozen.

## 2. Physical UFS feasibility on alioth

### 2.1 Controller dependencies and ABL handoff

| Dependency | Evidence | Finding |
|---|---|---|
| SM8250 host interface | SOURCE VERIFIED | The Android DT lists `qcom,ufshc`, two lanes per direction, `ufs_mem` at `0x01d84000` (size `0x3000`), and GIC SPI 265. The Android [`/proc/iomem` dump](../hardware/raw/proc-iomem.txt) independently lists `01d84000–01d86fff`. The standard interface is [JEDEC JESD223, UFSHCI](https://www.intertekinform.com/en-us/standards/jedec-jesd223g-2026-1137237_saig_jedec_jedec_3914220/). The [vendor DT facts](../hardware/raw/dt-key-facts.txt) and [Linux SM8250 DTS](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/arm64/boot/dts/qcom/sm8250.dtsi#L2369-L2407) agree on the host window. |
| PHY, clocks and interconnect dependencies | SOURCE VERIFIED | The QMP UFS PHY starts at `0x01d87000`. Linux describes GCC UFS PHY reset and GDSC, AXI/AHB, UniPro core and lane symbol clocks, RPMh CXO and PHY reference clocks, host operating points and `cpu-ufs`/`ufs-ddr` interconnect votes. The PHY is the M-PHY endpoint for UniPro link startup. See the [SM8250 DTS](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/arm64/boot/dts/qcom/sm8250.dtsi#L2369-L2453) and [Qualcomm host-driver reference](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/drivers/ufs/host/ufs-qcom.c). |
| Regulator dependencies | SOURCE VERIFIED | The vendor host node has `vcc-supply`. The independent alioth Linux DTS supplies device `vcc`, `vccq`, `vccq2` from `l17a_3p0`, `l6a_1p2`, `s4a_1p8` respectively, and PHY analog/PLL from `l5a_0p88`, `l9a_1p2`. These are board DTS references, with actual rail state and requirements across device variants unresolved. See the [alioth DTS overrides](https://github.com/xmkxabc/steamosforalioth/blob/febf41c9c6fccad3f348bd224c47aad93f324709/external-and-mods/kernel-sm8250/dts/sm8250-xiaomi-alioth.dts#L1518-L1532). |
| Qualcomm inline crypto engine (ICE) | SOURCE VERIFIED | Android DT and `/proc/iomem` give `0x01d90000` (size `0x8000`). Linux treats inline crypto as a separate capability and uses Qualcomm secure firmware calls for its key slots. Plain GPT and known plaintext blocks require no encrypted request or key programming. See the [Linux Qualcomm host](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/drivers/ufs/host/ufs-qcom.c#L100-L165) and [ICE reference](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/drivers/soc/qcom/ice.c). |
| Boot firmware handoff | BLOCKED | The Android boot path uses UFS, as recorded by `androidboot.bootdevice=1d84000.ufshc` and the captured `boot_a`/`vendor_boot_a` v3 [headers](../hardware/raw/boot-image-headers.txt). ABL's temporary RAM-boot handoff has no recorded UFS power, clock, reset, HCE, HCS, link, outstanding DMA, list ownership or ICE state. Android's later controller state and the external Linux boot log cannot establish the handoff state. |
| EL1 hardware access and bring-up | BLOCKED | The kernel can map the CPU MMIO window. Whether EL1 can read it on this boot path is unmeasured. If firmware shuts the host down or leaves it without an operational link, an independent Qualcomm power, clock, reset, PHY and interconnect bring-up sequence is required. The owner-approved snapshot in §3 is the first test. |
| Apps SMMU routing | SOURCE VERIFIED | The Linux SM8250 host node lists stream IDs `0x0e0` and `0x4e0` at the apps SMMU (`0x15000000`). These are reference DT facts. See the [UFS node](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/arm64/boot/dts/qcom/sm8250.dtsi#L2374-L2385) and [apps SMMU node](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/arm64/boot/dts/qcom/sm8250.dtsi#L5554-L5558). |
| UFS DMA ownership and translation | BLOCKED | The running firmware's stream routing, access rights and active mappings are unknown. A future backend needs an authorized, verified DMA mapping for its private descriptor/data pool and proof that firmware relinquished the controller. The CPU identity map in `platform/alioth/src/mmu.rs` only translates CPU accesses. |

### 2.2 LUNs and useful contents

The local [Android by-name inventory](../hardware/raw/block-by-name.txt) records
the partition paths, and the external [128 GB WDC alioth Linux log](https://github.com/xmkxabc/steamosforalioth/blob/febf41c9c6fccad3f348bd224c47aad93f324709/docs/logs/2026-10-23-first-boot-dmesg.log#L701-L783)
maps Linux disks to SCSI LUNs and reports 4096-byte logical blocks on all six.
The LUN numbers below come from that log. Confirm the numbering, capacities
and logical block size on the target 256 GB Micron unit through enumeration
before any raw read. Its local size record uses 512-byte reporting units
([capability matrix §6](../hardware/alioth-capability-matrix.md#6-ufs-partitions-usb)).

| Regular LUN (external log) | Local Android disk | Representative local partitions | Evidence |
|---|---|---|---|
| 0 | `sda` | `userdata` `sda35`, `super` `sda30`, `metadata` `sda18`, `persist` `sda22`, `splash` `sda20` | SOURCE VERIFIED |
| 1 | `sdb` | Early boot `xbl_a` `sdb1`, `xbl_config_a` `sdb2` | SOURCE VERIFIED |
| 2 | `sdc` | Early boot `xbl_b` `sdc1`, `xbl_config_b` `sdc2` | SOURCE VERIFIED |
| 3 | `sdd` | `cdt` `sdd2`, `ddr` `sdd3`, `mdmddr` `sdd4` | SOURCE VERIFIED |
| 4 | `sde` | ABL `sde9`/`sde34`, Android `boot_a`/`boot_b` `sde12`/`sde37`, `vendor_boot_a`/`vendor_boot_b` `sde25`/`sde49`, plus `dtbo`, `vbmeta`, firmware | SOURCE VERIFIED |
| 5 | `sdf` | `modemst1` `sdf2`, `modemst2` `sdf3`, `fsg` `sdf4` | SOURCE VERIFIED |

**SOURCE VERIFIED.** Android uses file-based encryption for `userdata`.
The board-family reference fstab for `/data` includes inline crypto, wrapped
keys and a metadata-key directory. The current custom Android build's exact
fstab and key configuration are **BLOCKED** on the available captures. Raw
LUN reads cannot provide access to model files placed in encrypted `/data`.
The `metadata` partition is part of Android's key-management and boot setup.
Android's storage stack owns these files and keys. See [Android FBE](https://source.android.com/docs/security/features/encryption/file-based),
[Android metadata encryption](https://source.android.com/docs/security/features/encryption/metadata)
and the [alioth-family reference fstab](https://github.com/LineageOS/android_device_xiaomi_sm8250-common/blob/da4ba935256abcc07973fb17d6b7729058fc9f9b/rootdir/etc/fstab.qcom#L40-L43).

**SOURCE VERIFIED.** GPT sectors and known plaintext headers such as `boot_a`
can provide read-only checks after a backend exists. Model storage requires a
dedicated, already-provisioned plaintext partition with sufficient capacity,
or an existing partition whose unused status, capacity and ownership have
been verified. The inventory establishes neither for this phone, so a usable
physical model partition is **BLOCKED**. The `bk*` labels, inactive boot slot
and apparent gaps establish no permission to repurpose those blocks. The
protocol's well-known boot LUN and RPMB are outside the regular LUN layout
above, and active boot-LUN selection is also **BLOCKED**.

### 2.3 Minimum future data-in path

| Dependency | Evidence | Required work |
|---|---|---|
| Host and device protocol | SOURCE VERIFIED | A legacy UTP transfer uses a transfer request descriptor (UTRD), a command descriptor with command/response UPIUs, and a physical region descriptor table (PRDT) that describes the DMA data buffer. Use the version and capabilities to select the interface and address width. Allocate an aligned driver-owned DMA pool as in §1. The [UFSHCI definitions](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/ufs/ufshci.h) and [T10 SCSI Block Commands](https://t10.org/ftp/t10/document.05/05-344r0.pdf) give the format and command semantics. |
| Handoff, link and device readiness | BLOCKED | Establish exclusive ownership and quiesce firmware DMA before managing transfer lists. Verify link startup and device readiness. Full bring-up may need UIC link startup, NOP exchange and the device-initialization flag. A ready bit alone establishes no safe reuse of the firmware's DMA lists. The [Linux UFS core](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/drivers/ufs/core/ufshcd.c) is a protocol reference. |
| Enumerating and reading one LUN | BLOCKED | After DMA mapping and transport are validated, enumerate regular LUNs, use SCSI READ CAPACITY (10/16), and issue a bounded data-in SCSI READ (10/16) to a known LBA on one LUN. Validate completion, UPIU/SCSI status, sense and residual before copying out. Chunk to command and bounce-buffer limits. GPT can then discover that LUN's partitions through `BlockDevice`. |
| Completion, timeout and media policy | BLOCKED | Provide ordering and cache maintenance, a finite deadline and a way to stop or quarantine outstanding DMA. A read-only media path still needs controller programming and a transfer submission register write in any future driver. Return `ReadOnly` for writes, and exclude media-mutating commands and secure or firmware-owned LUNs from the first backend. |

## 3. Owner-approved handoff probe

**SOURCE VERIFIED.** The stage-2 alioth boot accepts the exact `bmllm.ufs=probe`
token. For a build with stage 2 disabled by default, also pass `bmllm.stage=2`
in `/chosen/bootargs`. The probe runs after the CPU maps the host window as
Device-nGnRE and starts the screen console. It prints a marker before the
first volatile load, then prints one raw snapshot from the DT-backed base
`0x01d84000`. The four aligned 32-bit loads are the entire UFS operation.

| Register | Offset | What to record |
|---|---|---|
| CAP | `0x00` | Host capabilities, including addressing and transfer-slot support |
| VER | `0x08` | Reported UFSHCI revision |
| HCS | `0x30` | Device-present and UIC/transfer/task-list readiness status |
| HCE | `0x34` | Controller enabled state (`bit 0`) |

The implementation makes no MMIO writes, starts no DMA and issues no UTP
request. It performs no polling or retry. A single MMIO load can still abort
or stall if firmware has gated or denied access. The load count gives a
software bound while bus completion remains a hardware dependency.

**BLOCKED.** Physical execution requires an owner-approved window and is for
the orchestrator. First record a normal stage-2 RAM boot without the token.
Then use the token during one RAM boot and capture the pre-read marker and
four values from the display. A marker with no following snapshot, an abort,
or all-zero/all-one values are inconclusive. Even plausible values establish
only MMIO visibility and a status snapshot. They leave link ownership,
transfer-list state and DMA unresolved. Stop after this snapshot and record
whether normal boot resumes. Keep USB-specific experimental boot arguments
off for this run so their initialization cannot confound the result.

## 4. Recommendation

**BLOCKED for Phase 17.** Physical read-only UFS is technically feasible as a
separate bring-up project. The alioth Linux reference shows that software can
initialize and enumerate the hardware with the platform drivers in place.
This kernel still needs reliable MMIO access, exclusive host/link ownership,
known DMA translation and coherency, bounded recovery, and an approved
plaintext partition for model storage. Android `userdata` cannot fill that
role.

Use virtio-blk and the GPT parser for Phase 17 storage validation. The
owner-approved UFSHCI snapshot is the next physical milestone. A reusable
firmware handoff and DMA route would still leave several engineering days
for a one-slot polled transport, geometry and GPT validation, and timeout
testing across boots. Independent Qualcomm power, clock, PHY, interconnect
and SMMU bring-up would be a multi-week effort with several device windows.
These are planning estimates. An EL1 access or firmware ownership restriction
could require a separately authorized firmware integration before a backend
is possible.

## Physical snapshot result (2026-12-16)

Owner-approved RAM-only boot with `bmllm.ufs=probe`:
`CAP=0x1587031f VER=0x00000300 HCS=0x0000010f HCE=0x00000001`. UFSHCI 3.0,
controller enabled by ABL, device present, UTRL/UTMRL/UIC ready, 32 transfer
slots, crypto (ICE) capability set. No fault; boot continued and the phone
returned to Android. Evidence class PHYSICAL VERIFIED for read-only MMIO
visibility only; the ownership, DMA/SMMU, ICE and partition blockers above
are unchanged. Evidence:
`benchmarks/results/alioth-baremetal/phase17-ufs-probe-2026-12-16/`.

## Read-only GPT access (2026-12-16, owner-approved)

`bmllm.ufs=gpt` reuses the controller and the link exactly as ABL left them
(`sm8250::ufs`: one slot of ABL's request list, READ CAPACITY(10) and
READ(10) only, polled, no crypto, aborts through UTRLCLR on timeout). The
SMMU contexts for UFS SIDs `0x0e0`/`0x4e0` have translation disabled, so
DMA is identity-mapped. On the phone it listed all six LUNs (4096-byte
blocks) and their 119 partitions, matching Android's by-name list exactly.
**PHYSICAL VERIFIED (read-only)**. Evidence:
`benchmarks/results/alioth-baremetal/phase17-ufs-probe-2026-12-16/`.

What this resolves and what it does not:

* Resolved: MMIO visibility, ABL handoff state (controller enabled, link up,
  request list running and idle), DMA path through the SMMU, and read
  commands with cache maintenance.
* Still open before any persistent storage on the phone: a partition we are
  allowed to use. Android partitions must not be written, `userdata` is
  file-based-encrypted, and repurposing `bk*`/inactive slots is prohibited.
  Write commands also need their own owner approval. No write path exists.

### Owner decision (2026-12-16): stay RAM-only

Options reviewed with the owner after the GPT read:

* Shrinking `userdata` (LUN 0) to add a dedicated partition requires an
  Android factory reset.
* An unallocated 151 MiB tail exists on LUN 4 (also 28 MiB on LUN 3 and
  31 MiB on LUN 5), but those LUNs hold boot, TrustZone and modem
  calibration data, so a driver bug there could brick the phone.

The owner chose to keep the phone RAM-only. The driver stays read-only, and
no write command will be added without a new owner decision.

## Model disk via Android DSU (2026-12-16, owner-approved)

A FAT32 model image is installed as the phone's DSU `system_gsi` (`gsi_tool
install`, then `disable`; Android never boots it) and written as plaintext
through the DSU's own extents. On alioth, `bmllm.model=<path>` now finds it
read-only: GPT `metadata` -> verified `liblp` metadata -> `system_gsi`
extents in `userdata` -> FAT32 -> sidecar-verified model. SmolLM2-135M loaded
and passed inference twice, the second time after an Android reboot;
Qwen3.5-0.8B loaded and verified (447 MB). See
`benchmarks/results/alioth-baremetal/phase17-dsu-model-2026-12-16/`.

Limits: read-only; an Android-side DSU wipe or reinstall removes or moves
the image (bare metal then refuses with "no valid DSU model image"); the
plaintext write needs root on Android. Writes from bare metal (for example
to `userdata_gsi`) are not implemented and need separate approval.
