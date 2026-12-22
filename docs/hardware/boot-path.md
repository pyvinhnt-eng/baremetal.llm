# alioth boot-path and continuous-splash feasibility audit (Phase 0)

Date: 2026-12-15. Scope: read-only research; no boot/fastboot/flash performed in Phase 0.
Reference keys are pinned in [`docs/provenance.md`](../provenance.md). Device facts are in
[`device-inventory.md`](device-inventory.md); matrix labels in
[`alioth-capability-matrix.md`](alioth-capability-matrix.md).

## 1. Answer summary

* **RAM-only boot is feasible**: `fastboot boot <boot.img>` is device-verified on alioth by two independent
  projects (HakiOS alioth and UniXNU-alioth). Both build an Android **boot header v1** image with
  `page_size=2048`, `base=0x10000000`, `kernel_offset=0x8000` (kernel load address `0x10008000`),
  `tags_offset=0x100`, a **gzip-compressed kernel blob with an embedded ARM64 Image header**, and the
  **alioth DTB appended after the gzip stream**. Nothing is written; a power cycle/reboot returns to Android.
  Sources: `HAKIOS` `tools/mkimage.py`, `UNIXNU` `scripts/unixnu/bootimg.py`, `UEFI-ALIOTH`
  `Resources/Configs/alioth.toml`; HakiOS `README.md`/`docs/alioth/status.md`, UniXNU-alioth `porting.toml`.
* **Contradictory data point**: `STEAMOS` tried `fastboot boot` with a legacy **header v0**, `page_size=4096`,
  `base=0`, `kernel_addr=0x8000`, `tags=0x100` image and observed `OKAY` but no USB disconnect (ABL stayed in
  its fastboot loop); a deliberately corrupted image that host `fastboot` re-wrapped with default 2048 page size
  did cause a real jump/crash. SteamOS therefore used the verified **flash** path (boot_a, `erase dtbo_a`,
  `boot_a` image booted). Conclusion: do **not** use the SteamOS flash-image geometry for `fastboot boot`;
  use the HakiOS/UniXNU v1/2048/0x10000000 geometry. Unresolved why ABL didn't jump on SteamOS's v0 image.
* **Panel is already lit and scanning out at ABL handoff**, from the continuous-splash framebuffer at
  **`0x9c000000`**, **1080x2400**, **stride 4320 bytes**, **32 bpp**, DTS format string `a8r8g8b8`, inside the
  `cont_splash_region@9c000000` (`0x2300000` = 35 MiB; UEFI "Display Reserved" maps 36 MiB at `0x9C000000`).
  External alioth evidence: mainline `simpledrm` took over `9c000000.framebuffer` at 0.77 s and displayed fbcon
  (`STEAMOS` first-boot dmesg); HakiOS UEFI GOP is 1080x2400 at `0x9C000000`; UniXNU DPU probe reads VIG0
  scanning `src0=0x9c000000`, `SRC_YSTRIDE0=0x10e0`. Reusing it requires no DSI/MDSS panel bring-up in Phase 1.
  Direct verification on *this* unit is a Phase 1 experiment (write an identifiable pattern to `0x9c000000` and
  observe the screen).
* **DTB handoff**: ABL selects the DTB by `qcom,msm-id` + `qcom,board-id`. This phone's live FDT reports
  `qcom,msm-id = <0x164 0x20001>` (356 / SM8250 v2.1) and `qcom,board-id = <0x2c 0x00>` (44 / 0). Append a DTB
  carrying those exact properties (and `compatible`/`model`) after the gzip kernel; ABL log from SteamOS shows
  `Best match DTB tags 356/0000002C/0x00000000/20001/...`. A DTB missing/mismatching these ids is not matched
  (or may pick another board's DTB from a multi-DTB image). Do not use a multi-DTB image; append only alioth's DTB.
* **Exception level**: Linux/our kernel enters at **EL1 non-secure**. `STEAMOS` first-boot dmesg on alioth:
  `CPU: All CPU(s) started at EL1`; PSCI conduit is SMC (`method="smc"`, PSCI v1.1, SMC v1.1); the Qualcomm
  hypervisor is loaded by XBL from `hyp_a/b` and occupies EL2 (HakiOS: kernels run "under the Qualcomm
  hypervisor", which traps the EL1 physical timer; Linaro: SBL1 loads TrustZone, hypervisor, EDK2; Linux is the
  primary VM at EL1 unless the hyp partition is replaced). Plan for EL1-only: no EL2/EL3 access, use SMC for
  PSCI and SCM calls, use the virtual timer/system counter if the physical timer traps.
* **Recommended boot path (Phase 1)**: `fastboot boot alioth-boot.img` (RAM only, zero writes) using the
  exact HakiOS/UniXNU-proven boot-header geometry, with a minimal/debug alioth DTB appended, direct writes to
  the ABL splash framebuffer for console output. Recovery: **hold Power ~10 s** (force reset) or
  `fastboot reboot`/power-cycle; because nothing was flashed, Android on active slot `_a` boots normally.
  Never flash/erase partitions in the non-destructive path.
* **Debug output**: primary = ABL continuous-splash framebuffer (`0x9c000000`); secondary = USB DWC3 gadget
  CDC-ACM serial at `a600000.dwc3` (USB 2.0 high-speed) — proven feasible by SteamOS/HakiOS/UniXNU; tertiary
  speculative = ramoops region `0xB0000000` (4 MiB reserved by Android at runtime), but persistence across
  resets is questionable on non-Android reset paths (see §8). UART is not exposed (PCB test pad only).
* **Watchdog**: no evidence ABL leaves a short-bark APSS WDT armed that would reset a non-petting kernel; the
  Android kernel driver arms APSS WDT itself (bark 20 s, pet 15 s), while the Qualcomm hypervisor's "Haven"
  virtual watchdog is armed by HakiOS explicitly via SMC (30 s bite, 5 s pet). Still treat handoff WDT state
  as unresolved: read `WDT0_EN/STS` early and either leave it disabled, pet it, or explicitly arm the
  hypervisor watchdog for hang recovery. Details in §9.

## 2. Boot chain and handoff on this phone

```
XBL (sbl1, EL3/TZ, EL2 hypervisor from hyp) → ABL (EDK2/LinuxLoader.efi, EL1 non-secure)
  → selects kernel + DTB (msm-id/board-id) → jumps to kernel at EL1 non-secure, MMU off, x0=DTB
```

Evidence on this phone:

* Partition list contains `xbl_a/b`, `abl_a/b`, `tz_a/b`, `hyp_a/b`, `aop_a/b`, `devcfg_a/b`, `modem_a/b`,
  `dsp_a/b`, `uefisecapp_a/b` (`raw/block-by-name.txt`); live DT reserves `hyp_region@80000000` 6 MiB.
* Live DT: `psci { compatible="arm,psci-1.0"; method="smc"; }`; CPU nodes `enable-method="psci"`.
* This phone's active slot is `_a` on Android 17 (custom PixelOS-style build) with boot/vendor_boot header v3;
  this does not constrain a temporary `fastboot boot` image (ABL accepts v0 on flash and v1 on fastboot boot per
  external alioth evidence).

## 3. Boot image format that ABL accepts (and that we should use)

### 3.1 Proven geometries

| Project | Image geometry | Kernel payload | Verified how | Source |
|---|---|---|---|---|
| HakiOS alioth (`xiongnemo/hakios-alioth`) | Magic `ANDROID!`, **header v1**, `page_size=2048`, `base=0x10000000`, `kernel_offset=0x8000` => `kernel_addr=0x10008000`, `ramdisk_addr=0x11000000`, `tags_addr=0x10000100`, board name `HACKiOS`, ramdisk tiny | gzip(BootShim + UEFI FD + XNUP payload) ++ alioth DTB | Boots iOS on alioth via `fastboot boot`; hundreds of runs, screenshots; README: "Nothing is flashed. The loader goes into RAM through `fastboot boot`" | `HAKIOS` `devices/redmi-k40/tools/mkimage.py`, `devices/poco-x5-pro/prebuilt/mkbootimg.py` defaults, `README.md`, `docs/alioth/status.md` |
| UniXNU-alioth (`FFT-infra/UniXNU-alioth` + `FFT-infra/UniXNU`) | **header v1**, `base=0x10000000`, `kernel_offset=0x8000`, `ramdisk_offset=0x16000000`, `tags_offset=0x100`, `pagesize=2048` | gzip(BootShim + UEFI FD) ++ alioth DTB (BootShim has valid ARM64 Image header `ARM\x64` at offset 0x38) | Device logs repeatedly say `fastboot boot tmp/boot-*.img`, writes no slot; deskop reached; occasional fastboot boot failures needing power cycle | `UEFI-ALIOTH` `Resources/Configs/alioth.toml`, `BootShim/BootShim.S`; `UNIXNU` `scripts/unixnu/bootimg.py`; `UNIXNU-DEV` `porting.toml` (geometry + fastboot boot evidence) |
| SteamOS for alioth (`xmkxabc/steamosforalioth`) | **header v0**, `page_size=4096`, `base=0`, `kernel_addr=0x8000`, `ramdisk_addr=0x01000000`, `second_addr=0x00f00000`, `tags_addr=0x00000100`, single alioth DTB appended after gzip(raw Image) | proven when **flashed to boot_a** after `erase dtbo_a`; `fastboot boot` with this image returned OKAY without jumping | `STEAMOS` `docs/alioth.md`, `docs/alioth-journal.md:309-402`, `mkbootimg-v0.py` |
| Stock Android on this phone | `boot_a` header v3 (empty cmdline), `vendor_boot_a` header v3 (`page_size=4096`, kernel_addr 0x8000, ramdisk_addr 0x01000000, tags 0x100, dtb_size 1,425,070 @0x01f00000) | normal Android boot path | read-only header dump | `raw/boot-image-headers.txt` |

### 3.2 Recommended image layout for baremetal.llm Phase 1

Use the HakiOS/UniXNU fastboot-boot-proven geometry, not SteamOS's failed fastboot-boot v0 geometry:

* Android boot image magic `ANDROID!`, **header version 1**, `page_size=2048`.
* `base=0x10000000`, `kernel_offset=0x8000` (`kernel_addr=0x10008000`), `ramdisk_offset=0x16000000`
  (or 0x01000000; both proven by HakiOS/UniXNU), `tags_addr=0x10000100`, `board="HACKiOS"` or empty.
* Kernel section = **gzip(arm64 `Image`) ++ single alioth `.dtb`** (uncompressed `Image` + DTB is also accepted
  by ABL per SteamOS log, but gzip+DTB is the common proven path in all three projects).
* `Image` must begin with a valid ARM64 Linux Image header: `code0`, `code1`, `text_offset`, `image_size`,
  `flags`, reserved fields, magic `0x644d5241` (`"ARMd"`) at offset `0x38` (`LINUX` `booting.rst`;
  `UNIXNU` `bootimg.py` checks `shim[56:60] == b"ARM\x64"`). Little-endian, 4 KiB page flag optional.
  ABL's proven load address is `0x10008000` (32 KiB offset from a 2 MB aligned base `0x10000000`); mainline
  prints `[Firmware Bug]: Kernel image misaligned at boot` but boots anyway, so our kernel entry code must
  not require 2 MB alignment of its own load address (`STEAMOS` dmesg line 6).
* `ramdisk` optional/empty for a bare-metal kernel; no initrd needed. If using a stub loader instead of
  a raw Linux Image, keep the same geometry and put a valid ARM64 header on the stub (as UniXNU/HakiOS do).
* No `vendor_boot` or `dtbo` changes. `vendor_boot_a` contains Android's DTB but the custom kernel image
  carries its own appended DTB.

### 3.3 Kernel entry requirements

Per `LINUX` `Documentation/arch/arm64/booting.rst` (and confirmed by SteamOS's alioth mainline log):

* `x0` = physical address of DTB in RAM; `x1=x2=x3=0`; CPU at EL1 non-secure, all DAIF masked, MMU off,
  instruction cache may be on/off but must not hold stale lines; image cleaned to PoC; GICv3 EL1 sysreg access
  enabled by higher EL (`ICC_SRE_EL2` etc. — external Linux boot has working GICv3 CPU interface).
* `CNTFRQ_EL0` = 19.2 MHz (dmesg / DT); `CNTVOFF` consistent across CPUs; EL1 physical timer is trapped by the
  Qualcomm hypervisor (`HAKIOS` loader.c:658), so use the virtual timer (`CNTV_*`) or system counter.
* **Unresolved**: the two fastboot-boot UEFI shims ignore `x0` and carry their own DTB inside/alongside UEFI,
  so no one has logged `x0` on the `fastboot boot` path. ARM64 contract + SteamOS's Linux boot (flashed path)
  say it should be the DTB physical address. Phase 1 stub must read and log `x0`, `CurrentEL`, `SCTLR_EL1`,
  `CNTFRQ_EL0`, and validate `x0` points at an FDT (`magic 0xd00dfeed`, big-endian; expected anywhere in first
  RAM bank or appended-DTB region). If `x0` is not a valid FDT, scan the kernel image/DTB region for the
  appended DTB (ABL places the appended DTB right after the uncompressed kernel image) or build a fallback
  DTB parser path.

## 4. DTB requirements (from live FDT and ABL logs)

From `raw/dt-key-facts.txt` and `raw/boot-image-headers.txt`:

* Root `model = "Qualcomm Technologies, Inc. xiaomi alioth"`;
  `compatible = "qcom,kona-mtp", "qcom,kona", "qcom,mtp"`;
  **`qcom,msm-id = <0x164 0x20001>`** (356, SM8250 v2.1);
  **`qcom,board-id = <0x2c 0x00>`** (44, subtype 0).
* Memory: two banks `0x80000000` size `0x3bb00000` and `0xc0000000` size `0x1c0000000`.
* Must keep `reserved-memory` with at least `cont_splash_region@9c000000` (`0x9c000000` size `0x2300000`)
  marked **`no-map`** for the framebuffer path (SteamOS notes that without no-map/simple-framebuffer
  reservation the kernel hands those pages to someone else, causing random corruption). Also reserve all
  firmware/PIL/shared regions from the live FDT (especially `hyp_region`, `smem`, `removed_region`, `pil_*`,
  `cdsp_secure_heap`, `disp_rdump`) or the allocator may overwrite firmware memory.
* `psci` node `arm,psci-1.0`, `method="smc"`; `cpus` with 8 nodes / `psci`; `interrupt-controller@17a00000`
  GICv3; `timer` 19.2 MHz; `qcom,wdt@17c10000`; optionally a `simple-framebuffer` node at `0x9c000000`
  1080x2400 stride 4320 `a8r8g8b8` if we want a Linux-like description (bare-metal driver can hardcode or
  read it from DTB). Add `ramoops@b0000000` if we attempt pstore.
* ABL matches on `msm-id` + `board-id`; SteamOS UART log: `Best match DTB tags 356/0000002C/0x00000000/20001/...`.
  ABL also merges/applies the vendor `dtbo` overlay on normal boot; for the flash path SteamOS had to
  `erase dtbo_<slot>` because the vendor overlay corrupts a mainline DTB. On the **`fastboot boot` path no
  dtbo erase is possible**; HakiOS/UniXNU boot successfully with stock dtbo untouched, but whether ABL
  applied the overlay to their appended DTB is not documented. Phase 1 must check the DTB passed in `x0`
  (dump `/chosen`, `/soc`, panel/touch nodes); if the overlay is applied, include/normalize nodes or start
  from a saved copy of the live merged FDT (minus Android-only junk) rather than a minimal hand-written DTB.

## 5. Display / continuous-splash framebuffer reuse

Facts:

* Region: `cont_splash_region@9c000000`, base **`0x9c000000`**, size **`0x2300000`** (35 MiB; 36 MiB in
  UEFI memory map as "Display Reserved"). It sits in the first RAM bank between the last static reserved
  region (`cdsp_secure_heap` ends `0x92700000`) and `disp_rdump` (`0xb0400000`).
* Format on alioth: **1080 x 2400**, **stride 4320 bytes** (`0x10e0`, 4 bytes/pixel), **32 bpp**,
  SteamOS DTS `format = "a8r8g8b8"` (DRM ARGB8888). Frame byte size 10,368,000 (`0xA00000`) fits in the
  35 MiB region. HakiOS/UniXNU UEFI GOP reports 1080x2400 at `0x9C000000` and 32 bpp; UniXNU DPU/VIG readback
  confirms `SRC0_ADDR=0x9c000000`, `SRC_YSTRIDE0=0x10e0` (4320 B/row).
* **Is it still scanning out at handoff?** External alioth evidence says yes: ABL leaves its splash image in
  `cont_splash_region` and the panel/DSI remains scanning out; Linux `simpledrm` initializes on
  `9c000000.framebuffer` at 0.77 s and shows fbcon text before msm DRM takes over at 1.34 s (SteamOS first-boot
  dmesg). The display controller keeps scanning from this memory until something reprograms DSI/MDSS.
* Caveats:
  1. The panel is a command-mode DSC AMOLED; ABL already configured DSI/PLL/DSC and PMIC rails. Do not touch
     DSI/MDSS/PMIC in Phase 1 — only write pixels to `0x9c000000`.
  2. Pixel channel order: verify with a known solid-color test (e.g. fill with `0x00FF0000`, `0x0000FF00`,
     `0x000000FF`, white) and inspect screen. `a8r8g8b8` may be B,G,R,X in little-endian memory; do not assume
     RGB byte order for UI.
  3. Cache: map framebuffer as device-nGnRE or normal non-cacheable (or write-back + `dc cvac`/`dsb` flush)
     to guarantee scanout sees writes. Do not use cacheable write-back without cleaning to PoC because the
     display engine is not coherent with CPU caches.
  4. The 35 MiB region is larger than one frame; Android later uses `disp_rdump`/`dfps_data` separately. If
     we use only one frame at `0x9c000000` we stay within the reserved `cont_splash` area; check ABL does not
     repaint the logo from another buffer after handoff (it does not once booted; Phase 1 verify).
  5. Direct framebuffer write test on first boot is both the framebuffer verification and the first debug
     channel; have a timeout/fail path (e.g. write a pattern and also attempt USB gadget serial if possible).

## 6. Debug output without UART

Options ranked for Phase 1:

1. **ABL continuous-splash framebuffer (`0x9c000000`)** — requires no new hardware or firmware; write
   text/pixels directly; proven feasible by SteamOS `simpledrm` and UniXNU/HakiOS GOP. Use this as primary
   early console. Caveat: no input needed; just render.
2. **USB gadget CDC-ACM serial on DWC3 `a600000.dwc3`** — hardware present and USB 2.0 high-speed DRD
   (HS PHY at `0x88e3000`); Android currently uses configfs gadget `g1`. External alioth projects prove USB device mode works for console/debug:
   SteamOS enables `console=ttyGS0` with `USB_CONFIGFS_ACM` and confirmed host receives full kmsg buffer once
   enabled (`STEAMOS` `docs/alioth.md` "日志通道的真相"); HakiOS implements fastboot/serial over DWC3 in its
   loader; UniXNU has QcomXnuUsbDebug. Requires bare-metal DWC3 device-mode init (clocks, PHY, UDC, FIFO,
   endpoint handling, CDC class) — larger than framebuffer but very useful for automation. Do not expect
   `/dev/ttyACM0` to be a kernel console automatically: the console must be explicitly attached/enabled in the
   kernel; HakiOS-style custom fastboot/USB protocol is another option later.
3. **pstore/ramoops at `0xB0000000`, 4 MiB** — Android runtime exposes `/sys/module/ramoops/parameters`:
   `mem_address=0xB0000000` (2952790016), `mem_size=4194304`, `console_size=2097152`, `pmsg_size=2097152`,
   `record_size=0`, `ecc=0`, `dump_oops=1`; `/proc/iomem` marks `b0000000-b03fffff : reserved`; `/sys/fs/pstore`
   is mounted and empty. Note the **live FDT has no `/reserved-memory/ramoops` node** (unlike the older
   MIUI/K40 trees in SteamOS/HakiOS docs which show `ramoops@b0000000` 1 MiB); Android's 4 MiB region is
   reserved by cmdline `ramoops_memreserve=4M` and platform params. For our DTB, add a `ramoops@b0000000`
   node with `reg = <0 0xb0000000 0 0x400000>` (or 1 MiB, matching Android's params) and `no-map`? Actually
   ramoops needs normal map (not no-map), preserved region; use reg + compatible `ramoops`, console-size etc.
   If our kernel writes standard pstore/ramoops records into that RAM, next Android boot with same cmdline
   could expose them in `/sys/fs/pstore` (Android's pstore backend is already active).
   **Persistence caveat**: SteamOS tested ramoops on alioth (fastboot reboot, long power reset, deliberate
   panic with automatic warm reset) and `/sys/fs/pstore` was always empty on the next boot; they attribute
   this to XBL redoing DDR training on cold resets when the reset path lacks Qualcomm IMEM `restart_reason`
   writes (stock Android writes that, so the region survives normal Android warm boot). Without writing the
   IMEM restart reason, a bare-metal crash may reboot cold and wipe `0xB0000000`. Treat ramoops as a
   **speculative secondary** channel, not the sole debug path; verify with a controlled test before relying on it.
4. **UART** — none exposed; pmOS wiki/README documents a 1.8 V 115200 TX test pad under the sub-board
   connector (and RX under a shield), requiring soldering; not available without hardware modification
   (`PMOS` README, `WIKI`).
5. **Android pstore MTD / `oops` partition** — cmdline sets `block2mtd` on `/dev/block/sda15` (the 2 MiB
   `oops` partition, exposed as 16 MiB mtd0) and `mtdoops`; this is a flash-backed pstore path used by Android.
   Writing it from our bare-metal kernel would write flash, which Phase 1 must not do; not recommended.
6. **HakiOS-style own loader** — boot a shim/UEFI/loader image via `fastboot boot` that exposes USB fastboot
   `oem log`/screenshot and loads our bare-metal kernel as a payload. This is the richest debug setup but adds
   a UEFI loader implementation; useful later if direct framebuffer/USB proves insufficient.

## 7. Recommended supported, reversible, non-destructive boot path (Phase 1)

**Recommendation: `fastboot boot` of a RAM-only Android boot image v1** built with HakiOS/UniXNU geometry,
host-side only, with nothing written to any partition.

Status update (2026-12-16): this path was executed on the phone with the
project's host-only builder `tools/alioth-bootimg.sh`; committed records cover
stage 1, stage 2 inference, SMP, opt-in clocks, USB serial and chat
(`docs/hardware/alioth-first-boot.md`, `benchmarks/results/alioth-baremetal/`).
The recipe below is retained as the Phase 0 design note; current procedure is
`docs/deployment.md`.

Concrete recipe to implement later (not executed in Phase 0):

1. Build a single alioth DTB with root `qcom,msm-id=<356 0x20001>`, `qcom,board-id=<44 0>`, memory, PSCI, GIC,
   timer, reserved-memory (including `cont_splash_region@9c000000` marked reserved/no-map), WDT node, panel/touch
   nodes as needed. Prefer starting from the live merged FDT snapshot and pruning Android-only bits, or a
   minimal DTB that includes all reserved regions; verify with `dtc -I dtb -O dts`.
2. Build the kernel `Image` with a valid ARM64 Image header (`ARMd` at 0x38), entry supporting load at
   `0x10008000` (not necessarily 2 MB aligned), EL1, MMU off, x0 DTB, DAIF masked, vector table, stack, BSS clear.
3. Pack: `gzip -n Image` ++ `alioth.dtb` as the kernel payload; create boot image header v1:
   `ANDROID!`, `kernel_size`, `kernel_addr=0x10008000`, `ramdisk_size=0` (or tiny dummy), `ramdisk_addr=0x11000000`
   or `0x11600000`, `second_size=0`, `tags_addr=0x10000100`, `page_size=2048`, `header_version=1`,
   `header_size=1648` (AOSP v1 size; use a known-good mkbootimg script from HakiOS/UniXNU/AOSP as reference
   documentation, do not copy GPL code; our own writer is simple). Confirm the host `fastboot boot` sees the
   `ANDROID!` magic and does not re-wrap it (check `fastboot` output; if it prints `creating boot image`, the
   file was not recognized).
4. Put phone in bootloader (`adb reboot bootloader`, or volume-down + power from off), verify `fastboot devices`
   shows the alioth device and `getvar product` is `alioth`. Do not run `--set-active`, `flash`, `erase`.
5. Run `fastboot boot <image>`. Evidence of an actual jump: **USB disconnect** (ABL hands off USB) within a few
   seconds, then framebuffer pattern appears. Do not trust `Booting OKAY` alone: SteamOS measured ABL
   returning `OKAY` and staying in its fastboot loop; UniXNU saw occasional fastboot boot failures needing a
   manual power cycle. If no USB disconnect/framebuffer after ~10-20 s, treat as load failure; proceed to recovery.
6. **Recovery procedure**: nothing was flashed, so recovery is always:
   * If device is still in fastboot: `fastboot reboot`, or unplug and **hold Power ~10 s** to force power-off/reset;
   * If device is in a hung custom kernel: **hold Power ~10 s** (force reset) or let battery/PMIC reset; the
     bootloader will boot the active Android slot `_a` normally because no partition, slot flag, or vbmeta changed;
   * If USB/ADB does not come back, hold Power ~15 s, then boot normally; don't enter fastboot flashing.
   * Do **not** hold volume-down during recovery unless deliberately entering fastboot; do not use
     `fastboot --set-active` (HakiOS warns slot switching on this bootloader swaps `_a/_b` GUIDs/boot LUN and
     caused a unit to need partition table restore).
7. If `fastboot boot` fails silently twice (no USB disconnect), stop and investigate rather than flashing.
   Contingency only with explicit owner approval and a stock backup: the SteamOS-proven flash path writes
   spare slot (currently `_b` is inactive; active is `_a`) after `erase dtbo_b` + `flash boot_b` +
   `--set-active=b`; it is reversible via `fastboot --set-active=a`, but it *is* a write and can mark slot
   flags on failed boots (see `STEAMOS` recovery notes). It is not the Phase 1 default.

## 8. Ramoops/pstore address summary (for quick reference)

| Item | Value | Source |
|---|---|---|
| RAM region Android calls ramoops | `0xB0000000` .. `0xB03FFFFF` (4 MiB) | `/sys/module/ramoops/parameters`: mem_address=2952790016, mem_size=4194304; `/proc/iomem` `b0000000-b03fffff : reserved` |
| Sub-layout Android uses | console_size 2 MiB, pmsg_size 2 MiB, record_size 0, ecc 0, dump_oops 1 | same sysfs params |
| Live FDT node | **absent** from `/reserved-memory` in this unit's Android 17 FDT; add our own node if using it | live FDT extract |
| `/sys/fs/pstore` | mounted, empty at read time | device inventory |
| Persistence finding | SteamOS alioth: registered and written during boot, but empty after 3 reset types (flash reboot, power reset, panic+auto warm reboot); attributed to XBL DDR training without IMEM restart reason | `STEAMOS` `docs/alioth.md` "ramoops 不能用" |

## 9. Watchdog audit

### 9.1 Hardware blocks and driver behavior

* **APSS watchdog**: DT on this phone `qcom,wdt@17c10000` `compatible="qcom,msm-watchdog"`, reg
  `0x17c10000+0x1000`, GIC SPI 0 bark (`apps_wdog_bark`, Linux IRQ 14), SPI 1 bite; `qcom,bark-time=20000 ms`,
  `qcom,pet-time=15000 ms`, `qcom,wakeup-enable`, `qcom,ipi-ping`. Android's downstream driver
  `drivers/soc/qcom/watchdog_v2.c` (`msm_watchdog`, bound at `17c10000.qcom,wdt`) explicitly arms it at probe:
  `WDT0_BARK_TIME = bark*rate`, `WDT0_BITE_TIME = bark+3s`, writes `WDT0_EN = BIT(EN)|BIT(UNMASKED_INT_EN)`,
  `WDT0_RST=1`, schedules a pet timer every 15 s and a kthread; `disable=0` in sysfs means enabled under
  Android. Register layout (KPSS/APCS): RST `0x04`, EN `0x08`, STS `0x0C`, BARK `0x10`, BITE `0x14`.
* **Mainline Linux**: `drivers/watchdog/qcom-wdt.c` matches `qcom,apss-wdt-sm8250`/`qcom,kpss-wdt`
  (DT in `LINUX` `sm8250.dtsi`), uses the same KPSS offsets; at probe, **if the WDT is already running**
  (`WDT_EN & 1`) it calls `qcom_wdt_start()` and sets `WDOG_HW_RUNNING` so watchdog core pings it; if it is
  not running it only registers the watchdog device and leaves the hardware disabled until `/dev/watchdog`
  is opened.
* **Hypervisor virtual watchdog ("Haven")**: HakiOS's alioth loader uses SMC calls
  `0x86000005` CONTROL, `0x86000006` STATUS, `0x86000007` PET, `0x86000008` SET_TIME (16-bit ms, max 65000);
  it calls `wdt_arm()` at loader start: `SET_TIME(30000)` both bark/bite, `CONTROL(3)`, `PET`, caches
  `wdt_armed = (pet returns 0)`, pets every 5 s during loader/kernel run, and passes `hv_wdt_pet=1` to XNU
  which continues petting from a thread. HakiOS says the loader arms this watchdog "for the whole stay ...
  any hang ends in a reset without a human". UniXNU's 2026-10-31 log records `watchdog: not armed; kona has
  no Gunyah and the APSS watchdog protocol is not implemented (deadline 240s)` and its self-reset came from
  PS_HOLD, not a watchdog.

### 9.2 Does ABL/the hypervisor leave a watchdog running that resets a non-petting kernel?

* **No positive evidence that ABL leaves an APSS WDT armed at handoff**: mainline SteamOS boots and runs on
  alioth without arming/petting APSS WDT (its first-boot dmesg has no watchdog activity and it runs to
  userspace/Game Mode), and HakiOS/XNU runs for minutes without petting the APSS WDT — HakiOS only pets the
  hypervisor virtual watchdog that *it* armed. UniXNU's record says watchdog "not armed". Android's
  `msm_watchdog` driver arms the APSS WDT itself during kernel init (its probe explicitly writes EN/RST).
* **Qualcomm hypervisor** exposes the Haven virtual watchdog, but HakiOS has to arm it via SMC; it is not
  reported as armed by the bootloader (and UniXNU states "not armed").
* **Unresolved / Phase 1 hazard**: the exact `WDT0_EN`/`WDT0_STS` register values immediately at ABL handoff
  and whether any secure/Haven watchdog is armed cannot be read from Android userspace. Our kernel should:
  1. very early (before long init), map `0x17c10000` (4 KiB) and read `STS` (0x0C) and `EN` (0x08); log them
     to framebuffer;
  2. if `EN & 1`, either pet `RST` (0x04) periodically within <20 s or clear `EN`; prefer explicit policy:
     do not rely on default 20 s timeout; if we want a real safety watchdog use either APSS WDT with known
     rate/timeout or the SMC Haven interface with 30 s/60 s and pet from core 0 timer, as HakiOS does;
  3. note that the Android DTB compatible string differs from mainline (`qcom,msm-watchdog` vs
     `qcom,apss-wdt-sm8250`,`qcom,kpss-wdt`) — our own bare-metal driver should key off address/registers
     rather than the compatible string, or update the DTB if using a Linux-like driver later.
  Bottom line: **plan to check it; do not assume a watchdog will reset you, and do not assume it won't.**
