# alioth first bare-metal boot (stage 1) — 2026-12-16

**Result: success.** The bmllm stage-1 kernel ran bare-metal on the POCO F3
(alioth, SM8250) via a RAM-only `fastboot boot`; nothing was flashed or
erased. This is the first PhysicalDevice bare-metal evidence for the project.

## What was run

- `main` at `14c7696`, `tools/alioth-bootimg.sh --dtb target/alioth/alioth.dtb`
  (the user's own DTB), default image: `--features alioth`, stage 2 OFF.
- Boot image SHA-256
  `dfd07f92ce40ea3f45639cd43df1846a1b6ac90aca2e5385b2430d4bd3fa704c`.
- Phone: unlocked (`fastboot getvar unlocked: yes`), slot `a`, battery 100 %.
- `adb reboot bootloader`, then at 2026-12-16T00:51:21Z
  `fastboot -s device-A boot target/alioth/bmllm-alioth-boot.img`
  → `Sending OKAY`, `Booting OKAY`; USB dropped 4–7 s later (ABL jumped).

## Observed (photo: `alioth-stage1-first-boot.jpg`, cropped to the screen)

| Item | Observed | Meaning |
|--|--|--|
| Screen | Full stage-1 diagnostic screen | Kernel entry, self-relocation, BSS/stack, stage 1 all work on hardware |
| Colour bars | Every bar shows its labelled colour | Panel scanout format is **XRGB8888** (default build correct; `fb-xbgr8888` not needed) |
| `CurrentEL` | `0x1` (EL1) | ABL enters the kernel at EL1 (EL2 held by the Qualcomm hypervisor); the EL2-drop path is unused here |
| `x0` (DTB) | `0x00000000afdff000`, magic valid, parsed, board match **true** | ABL passes the DTB in x0 as per the arm64 boot protocol |
| DTB model / compatible | "Qualcomm Technologies, Inc. xiaomi alioth" / "qcom,kona-mtp" | Built-in geometry constants confirmed by the DTB |
| `MIDR_EL1` | `0x51df805e` (impl 0x51 Qualcomm, part 0x805) | Boot CPU is a Kryo 585 **Silver** (efficiency) core |
| `CNTFRQ_EL0` | 19 200 000 Hz | Matches the DT `arm,armv8-timer` |
| Hold | Stayed on the stage-1 screen until the owner reset it manually | No self-reset observed while held: no watchdog bite seen at handoff |

The DTB sits at `0xafdff000`, directly after the image area ABL reserves.
The fix in `14c7696` (image header `image_size` now includes `.bss`/`.stacks`)
was made just before this boot so the BSS clear and the boot stack cannot
overlap the DTB.

## ramoops / pstore: not recovered (expected)

After the manual hold-Power reset, Android's `/sys/fs/pstore` was empty.
Android's ramoops is at the assumed place (`dmesg`: `attached
0x400000@0xb0000000`, `console_size=2097152`, `record_size=0`, so the
console zone starts at `0xb0000000`), but the PMIC reported **"Triggered from
PON1 ... and 'cold' boot"**: the 10–15 s Power hold is a hard power cycle,
and DRAM contents (including the record) do not survive it. Getting the
record back needs a warm reset (e.g. a later stage that requests PSCI
`SYSTEM_RESET`); stage 1 deliberately makes no PSCI calls.

## Still unverified

Stage 2 (MMU, heap, GICv3, timer, TUI, on-screen inference) and PSCI
secondaries have not run on hardware. Stage 2 is enabled per boot with the
bootarg `bmllm.stage=2` or the `alioth-stage2` build feature.

# Stage 2 + inference on the phone — 2026-12-16

**Result: success.** `main` at `eeaecdf`, image
`tools/alioth-bootimg.sh --dtb target/alioth/alioth.dtb --cmdline 'bmllm.stage=2 bmllm.mode=infer'`
(SHA-256 `662f5399daea52ec…`), RAM-only `fastboot boot` at
2026-12-16T01:50:23Z. Photo: `alioth-stage2-infer-first-boot.jpg`.

Observed on the stage-2 screen console:

| Item | Observed |
|--|--|
| DTB | `/memory` 0x80000000+0x3bb00000 and 0xc0000000+0x1c0000000; **22 reserved-memory nodes**, all excluded; heap 9 extents, 26 exclusions, ~7.6 GiB free |
| CPU features | neon, fp16, dotprod; no i8mm, no sve |
| GICv3 | dist 0x17a00000, redist 0x17a60000 (from the DT) |
| Timer | intid 27, CNTFRQ 19.2 MHz |
| PSCI | SMC conduit; secondaries disabled (default), `smp online=1/8 workers=1` |
| Inference | stories15M q4_0, prompt "Once upon a time", 64 tokens: **`INFER PASS`** — token ids identical to the llama.cpp reference vectors (same as QEMU) |
| Speed | prefill **77.35 tok/s**, decode **21.50 tok/s**, TTFT 64.8 ms |
| End | `alioth stage2 DONE; holding screen` |

Caveats: 1 worker on the boot core, a Kryo 585 **Silver** core, at whatever
clock ABL left (no DCVS); thermal not sampled. Not comparable with the
Android SmolLM2 baseline (different model and core). The record printed
`label="Emulated (QEMU TCG)…"`; that label was wrong (hard-coded in
`kernel/src/infer.rs`), and the run was physical hardware. It is fixed to follow
the boot environment ("Physical bare metal (unvalidated thermal)").

Why the first stage-2 attempt showed only the stage-1 screen: ABL places
~1.3 KiB of its own arguments **before** the boot-image cmdline
(`… androidboot.cert=M2012K11AG bmllm.stage=2 bmllm.mode=infer …`), and the
DT parser kept only 127 bytes of `/chosen/bootargs`, so `bmllm.stage=2`
was cut off. Fixed by raising the capacity to 2048 (which exposed the
64 KiB stack overflow fixed in `eeaecdf`).

# USB CDC-ACM bring-up triage — 2026-12-16

| Run | Observed |
|--|--|
| `bmllm.usb=acm` (b94faf6) | DWC3 probed (GSNPSID 0x33313130, DSTS.DEVCTRLHLT set by ABL), INIT OK, no events, host saw nothing; inference + hold fine |
| + QSCRATCH VBUS override (5b27629) | ABL left HS_PHY_CTRL=0 / SS_PHY_CTRL=0; override → 0x10100000 / 0x01000000; **phone reset within ~1 s of RUN_STOP**, before any event was handled; pstore empty (reset clears DDR region) |
| `bmllm.usbtest=nodma` + `bmllm.smmu=dump` (f957dcb) | apps SMMU sCR0=0x00260406 (CLIENTPD=0, **USFCFG=1**), IDR0=0x4c017e57 (87 SMRs), 5 valid SMRs, **none for USB SID 0**, sGFSR=0. With events disabled RUN_STOP **survived 10 s**, DSTS SOF counter advancing (link up, high speed); inference PASS |

Conclusion: the reset is the first DWC3 event-ring DMA hitting the apps SMMU
as an unmatched stream (USFCFG=1 → global fault → firmware reset). Next:
`bmllm.smmu=usb-bypass` maps SID 0 through an unused S1 context bank with
translation disabled.
| `bmllm.smmu=usb-bypass` (95396ae) | **USB serial works**: macOS enumerated `BMLLM alioth CDC-ACM` 1209:0001 as `/dev/tty.usbmodem1101`; device side 81 events, 0 errors, `configured=1`; full stage-2 log + `INFER PASS` received over USB (`benchmarks/results/alioth-baremetal/2026-12-16-usb-acm/`) |

Serial reboot (40dec94): `reboot bootloader` over CDC-ACM reached the
kernel and PSCI SYSTEM_RESET rebooted the phone, but it came back into
**Android**, not fastboot: ABL on this unit does not honour the IMEM
`restart_reason` cell alone (likely reads the PMIC PON reason instead).
Workable loop today: `reboot` over serial → Android → `adb reboot
bootloader` → `fastboot boot`, with no physical button presses. Host
note: open `/dev/tty.usbmodem*` with `O_NONBLOCK` (a blocking open waits
for carrier) and then write.
