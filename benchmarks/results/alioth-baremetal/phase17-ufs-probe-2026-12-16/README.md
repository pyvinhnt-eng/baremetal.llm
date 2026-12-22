# Read-only UFS host-controller snapshot on alioth (2026-12-16)

Evidence class: **PHYSICAL VERIFIED** (read-only MMIO visibility only).

Owner-approved RAM-only `fastboot boot` (nothing flashed). Image built from
`phase17` with
`bmllm.stage=2 bmllm.mode=tui bmllm.smp=on bmllm.cpufreq=max bmllm.usb=acm bmllm.smmu=usb-bypass bmllm.failsafe=reset bmllm.wdt=on bmllm.deadline=600 bmllm.ufs=probe`,
sha256 `4d5f3868fe4ce7461f966f6af0f4fc982858356da8700630cc24612ef76521c9`.
An earlier boot (`bf385974…`) also completed normally. Its values went only
to the screen, because the probe runs before the USB console exists. The
kernel now repeats the values once USB is up, without reading them again.

The probe does four aligned 32-bit reads at UFSHCI `0x01d84000`: no writes,
no DMA, no UTP requests. The phone continued booting, held in the TUI and
returned to Android.

```
BMLLM: ufs-probe (earlier, repeated): CAP=0x1587031f VER=0x00000300 HCS=0x0000010f HCE=0x00000001
```

Decoded with the JEDEC UFSHCI register layout:

| Register | Value | Meaning |
| --- | --- | --- |
| CAP `+0x00` | `0x1587031f` | NUTRS 32 transfer slots, NORTT 4, NUTMRS 8 task-management slots, auto-hibernate supported (bit 23), 64-bit addressing (bit 24), out-of-order data delivery (bit 25), crypto/ICE supported (bit 28) |
| VER `+0x08` | `0x00000300` | UFSHCI 3.0 |
| HCS `+0x30` | `0x0000010f` | device present, transfer and task-management request lists ready, UIC command ready, UPMCRS = 1 (local power-mode change completed) |
| HCE `+0x34` | `0x00000001` | host controller enabled |

Interpretation: ABL hands off the UFS host controller enabled, with the
link up and a device attached. The window is readable from EL1 without a
fault. This shows **MMIO visibility and handoff state only**. It does not
establish safe ownership (ABL's request lists and doorbells are not
inspected), DMA/SMMU readiness, ICE key state or a safe partition. Every
storage write remains BLOCKED (`docs/phase17/storage-ufs.md`).

## Controller and SMMU state (`bmllm.ufs=state`, read-only)

`ufs-state-boot.log`: ABL leaves the transfer request list running
(`UTRLRSR=1`) and idle (`UTRLDBR=0`), with the task-management list stopped,
interrupts disabled (`IE=0`) and `IS=0x400` (UIC power-mode status). The
list sits in DRAM, and its address changes between boots (`0x9b14d000`,
`0x9b146000`). The apps SMMU routes the UFS stream IDs `0x4e0` and `0x0e0`
to context banks 2 and 3. Both have `SCTLR.M=0` (translation disabled, so
device address equals physical address) and no fault status.

## Partition tables (`bmllm.ufs=gpt`, read-only commands)

`ufs-gpt-boot.log`, image sha256
`30af020e1138d2d5d4cdfc7cc13b9c3284cf3b8a1fcd32a0a5c844ea0113fe59`.
`sm8250::ufs` uses slot 0 of ABL's request list, which is kept out of the
heap. It issues only READ CAPACITY(10) and READ(10), with no crypto and no
interrupts, and reads only the protective MBR, the GPT headers and the entry
arrays. No partition contents are read, and there is no write command in the
driver.

| LUN | Block | Size | GPT entries | Partitions |
| --- | --- | --- | --- | --- |
| 0 | 4096 | 241720 MiB | 64 | 35 (incl. `super`, `userdata`) |
| 1 | 4096 | 16 MiB | 32 | xbl_a etc. |
| 2 | 4096 | 16 MiB | 32 | xbl_b etc. |
| 3 | 4096 | 32 MiB | 32 | |
| 4 | 4096 | 2176 MiB | 96 | boot/vendor_boot/firmware slots |
| 5 | 4096 | 64 MiB | 32 | |
| 6, 7 | — | — | — | not present (CHECK CONDITION, ILLEGAL REQUEST) |

All six primary GPTs are valid (no fallback to backup). Cross-check: every
one of the 119 partitions matches Android's
`docs/hardware/raw/block-by-name.txt` exactly, by name, LUN (`sda`..`sdf`)
and index. Evidence class: **PHYSICAL VERIFIED** (read-only).
