# Adreno 650 bring-up values

Date: 2026-12-23. Two steps: a search of permitted sources, then a recording
of Android's own GPU start on the phone. The driver that uses them starts the
GPU without Android ("The first starts" below).

A value is **settled** if this phone showed it, if it is architectural, or if
independent sources agree and nothing suggests that it depends on the chip.
**Reported** means seen on another A650, not on this phone. Everything else is
open.

## Sources

| Tag | Source | Licence | Chip |
|---|---|---|---|
| M | Mesa at the pin of `SOURCE-PROVENANCE.md`: `decode/crashdec-hfi.c`, `registers/adreno/*.xml` | MIT | family |
| M630, M618 | M `tests/reference/crash.log`, `crash_prefetch.log`: dumps of running GPUs | MIT | A630, A618 |
| P690 | PureDarwin `86007baf83b42032b9c59e5f298fc53fab9ffdd9`, `src/Kernel/Extensions/Graphics/PDDRMmsm/spec/a690-sc8280xp-bringup.md` (sha256 `6910e12a...af5145`) | see below | A690 |
| O | OpenBSD `02929982bfd310cee7e4310a0a84ee56e7f6aefb`, `sys/arch/arm64/dev/smmureg.h`, `smmu.c`, `sys/dev/fdt/qcscm.c` | ISC | SMMU-500 |
| B | FreeBSD `8243322ec1fe55e5d8dffc3a9e624bd934ab68f5`, `sys/dev/qcom_clk/` | BSD-2-Clause | Qualcomm clocks |

P690 is a clean-room specification: its authors state that they recorded the
register writes of a running Linux driver and did not read its source, and it
cites a capture for each value. Its driver is described as MIT; the text itself
carries no licence line. Only facts are taken from it, no text or code.

| Tag | Source |
|---|---|
| **P** | This phone, under Android with root: ftrace of six GPU wake-ups (`evidence-gpu-wake/`), device tree, block headers and version word of its `a650_gmu.bin` |
| **F2** | `github.com/Fsasdddd/lmi-uefi-touch-gpu` `cc95b64b59e3e5eed36350bd4afc4841d85e159f`: an A650 on SM8250 (POCO F2 Pro) started without Linux |

**P.** All six wake-ups gave the same 194 register writes in the same order.
The only difference was the value of `GMU_PWR_COL_CP_RESP`. The trace shows
writes, not reads, and only a wake from sleep. What Android does once per boot
is not in it: loading the firmware, the RSCC/PDC words, the SMMU, the ZAP.
Tracing was switched off again and the files were removed from the phone.

**F2.** Read with the owner's approval on 2026-12-23. It is labelled MIT, but
its notice says that the register work drew on Linux and on the vendor kernel,
so facts are used and no code is copied. It pins its three firmware files by
CRC-32, and **this phone's files have the same three CRC-32 values**. Its
results are its author's claims; they were not reproduced.

## Settled

| Input | Value | Sources |
|---|---|---|
| Queue table header | version 0, size in **bytes**, first header at word 6, 12 words per header, queue count twice | M, M618, P690 |
| Queue header | status 1, address, type `0xa00` + id, 1024, 0, 0, watermarks 1 and 1, receive request 1, 0, read index, write index | M, M618, P690 |
| Message size field | does not count the padding | M, M618, P690 |
| ACK | id 126, type 1 or 2; word 1 is the acknowledged header, word 2 the error | M, M618, P690 |
| Payload layouts | PERF_TABLE 59 words, BW_TABLE 160, CORE_FW_START 2, START 1 (**no payload**), GX_BW_PERF_VOTE 4, header included | M, P690 |
| GPU OOB | request `HOST2GMU_INTR_SET` bit 30; granted `GMU2HOST_INTR_INFO` bit 31, cleared through `INTR_CLR`; release `HOST2GMU_INTR_SET` bit 31 | **P**, P690, F2 |
| `ahb_fence_range0` | `0x80a008a0`. The first version of this document had `0x802800a0`, which three other chips use: **wrong for this one** | **P**, F2 |
| `pwr_col_cp_msg` | log address, plus its size in 4 KiB pages minus 1 | **P** (`0x60006000`), M618, P690 |
| `rpmh_ctrl` | `0xf11` | **P**, M630, M618, P690 |
| `rsc.match_lo`, `match_hi` | `0x4510`, `0x4514` in that order | P690; the same two values as our summary |
| `cbcr_enable`, `cbcr_off` | bit 0, bit 31 | B, P690 |
| `gdsc_on` | bit 31 of `0x1540` | P690 |
| `rbbm_idle_ignore` | bit 0, `CP_AHB_BUSY_CX_MASTER` | M (name), P690 (an idle GPU reads 1) |
| `rb_cntl` | `0x20c`: log2(bytes / 8) for 32 KiB, plus `0x200` | **P**, M630, P690 |
| SMMU offsets, `CBA2R`, `CBAR` = `0x1f300`, `S2CR`, `SMR` | in `smmu.rs`; the banks start where `IDR1` says | O, P690 |
| `gmu.layout` | 16-byte header, sizes in bytes. Nine headers without data list the memory to map, then seven blocks to load | **P** |
| Firmware version | `0x20010008`, at `DTCM_START + 0xff8` | **P**, F2 |
| `HFI_SFR_ADDR` | `0x06050200` | **P**, F2 |
| `gmu.gbif_list` | only `GBIF_HALT = 0`, last before the start | **P** |
| `hfi.queue_ids` | response queue 1 | F2 (same firmware), P690 |
| HFI message sizes | 59, 160, 2, 1 and 4 words, as our payloads give | **P** |
| GPU speeds and levels | 305 to 670 MHz, levels 64 to 320; `a650::GX_LEVELS` | **P** (device tree, sysfs) |
| `BW_ADDRS` | `MC0` `0x50000`, `SH0` `0x50004`, `ACV` `0x5007c`, `CN0` **`0x50074`** | **P**: CMD-DB, probe boot; compared again at every boot |
| `cp.init_*`, `hang_detect`, `protect` | `a650.rs`. **34 of the 48 protect slots**, the last one among them | **P** |
| SQE microcode version | second word of the file, `0x016dd093`: version `0x93` | **P** |
| Voltage levels | read at boot from CMD-DB, never assumed | **P** at run time |
| Stream ids | GPU 0 mask `0x401`, GMU 5 mask `0x400` | **P** (device tree) |
| `stop.gbif_halt` and normal power-off | `sleep.txt`: halt 1, 2, 0; message 33; interrupts off; GMU in reset; RSCC request 1, then 0; clocks; CX off | **P**, P690 |
| SCM call `0x0c`/`0x1b` before each CP start | not made on this phone | **P** |

## Reported, not seen on this phone

| Input | Value | Sources |
|---|---|---|
| `rsc.hidden_tcs_*`, `rest` | address 0, data 0, `rpmh::RSC_REST`, in this order before the sequencer start address | F2 and P690 give the same list; our summary agrees where it has an entry. **Still the riskiest writes** |
| `gmu.expected_init_result` | `0x100` under mask `0x1ff` | F2, same firmware |
| GMU clock | 200 MHz without the GPU PLL: GPUCC `0x1124` = `0x100602` under mask `0x10371f`, update through `0x1120` bit 0, GCC `0x52000` bit 16 on | F2, P690. P shows the same clock parents and 200 MHz in the device tree |
| Order of the GMU clock | F2 sets it after the CXO and GMU branch clocks were enabled | F2 |
| Power rails | F2 first votes `mx.lvl` and `cx.lvl` to their lowest working level through the GPU's own RSC | F2. Whether our boot needs it is unknown |
| Page tables | 4 KiB pages, `MAIR` slot 0 non-cacheable, outer shareable. GMU privileged and executable where the firmware is; GPU unprivileged, microcode read-only | F2, P690 |
| SMMU context | `TCR` `0x803519`, `TCR2` `0x38071`, `MAIR0` `0xf404ff44`, `SCTLR` `0xc000e7`; one ASID per bank; TLB flush by ASID before `SCTLR` | F2 |
| ZAP call | function id `0x42000200` + command, SMC32 yielding; result 1 means "call again" | F2; P shows other SCM calls in the same form |
| SMMU | `IDR1` = `0x20000005`: five banks, six stream entries, banks from `0x8000`; GMU on bank 0, GPU on bank 1 | F2. Conflicts with "the hypervisor holds banks 5 to 7" in our summary. `IDR1` must be read at boot |

## Open

- `stop.force_off` after a hang. An empty list is now allowed: memory stays
  quarantined and the phone has to be reset.
- `fence_dropped`: every source saw only 0. Treating any other value as
  "dropped" (`!0`) is the safe reading.
- `gmu.rpmh_wake`: Android does the RSCC handshake at every wake from sleep.
  F2 never does it at a cold start, so it is now optional.
- `GMU_PWR_COL_CP_RESP` before the start: Android writes a different value
  every time (`0x33` to `0x93`), we write 0 as P690 does. Meaning unknown.
- Android writes only 34 of the 48 protect slots, and no clock gating list
  appears in the trace. Both are taken as they are.

## Changed in the driver

The search showed that `drivers/adreno` could not have worked as it was:

1. `hfi` wrote neither the status, type nor request words of the queue headers.
   It now writes the full layout, checked against the recorded A690 table.
2. The configuration refused a START message without a payload, which is the
   only correct one.
3. `smmu` had no `CBA2R` or `TCR2`, so a bank was not set to 64-bit tables.
4. Queue layout, size field and ACK format are no longer inputs.

The recording then showed five more faults:

5. The firmware parser refused headers without data, so it would have refused
   this phone's real image. It now returns them as memory to map. The real
   image (not in the repository) was parsed with it.
6. The configuration insisted on 48 protect entries.
7. A healthy 64-bit SMMU bank was taken for a fault: `FSR` reads `0x400`
   there, the table format.
8. `CX_FALNEXT_INTF` was written; this phone never writes it. Removed.
9. The start result had to match in all 32 bits. It is now a mask and a value.

Writing the kernel part and running its real settings against the phone's
three files (on the Mac, with a made-up GPU) showed four more:

10. The SQE version was taken from the file's header word, which is 0 on this
    phone. The real file would have been refused.
11. The minimum SQE version was `0x95`, Linux's rule. This phone's Android runs
    `0x93`. The newer version is asked for because of fixes that matter when
    untrusted programs submit commands (from memory, not checked again); here
    only our kernel submits. The minimum is now `0x93`.
12. The ZAP calls used the SMC64 fast form, and did not handle "interrupted".
13. `HFI_SFR_ADDR` was given the plain chip id; the patch level belongs one
    byte higher.

New refusals before the first SMMU write: another `IDR1`, or a stream entry
that is already in use.

The recorded values are in `drivers/adreno/src/a650.rs`, with builders for the
PERF_TABLE and BW_TABLE payloads.

## The first probe boot (2026-12-23)

`evidence-gpu-probe/probe-1.txt`: `bmllm.gpu=probe` from commit `9025b3dd`, RAM
boot, nothing written to the GPU, self-tests passed, phone back in Android after
36 s. It is the first of these results that comes from the phone without Android.

- The boot loader leaves the GPU off, as expected: CX has no power, the GMU
  clock runs from the crystal (`0x1124` = 1). So `IDR1` is still only reported.
- `gpu_cfg_ahb` runs. The memory clocks are enabled but **halted**.
- 28.3 C; the ZAP region is reserved.
- CMD-DB gives `CN0` = `0x50074`. We had `0x500a4`, and the probe refused the
  table. Android votes on both addresses, so "this phone votes on it" had not
  shown that it was `CN0`.

Two faults were fixed because of it:

14. The `CN0` address.
15. The bring-up waited for the memory clocks before CX had power. They cannot
    run then, so every start would have ended in a timeout. The order is now
    `cfg_ahb`, CX, GPUCC clocks, memory clocks, as F2 and P690 do it. The
    halted bit of GPUCC `AHB` is no longer waited for (F2).

The probe now also prints the voltage levels, which this boot did not show.

## The kernel part

`platform/alioth/src/gpu/`, chosen by a boot argument and off without it.

| Argument | Does | Build |
|---|---|---|
| `bmllm.gpu=probe` | **Reads only**: voltage tables, GPU temperature, clock and power state, and the SMMU's `IDR0`, `IDR1` and stream entries | every alioth build |
| `bmllm.gpu=start` | the probe, then the bring-up once | only with the kernel feature `alioth-gpu-start` |

- The probe is given a read function and nothing to write with. A block is read
  only after the clocks and power before it were seen to be on, because reading
  a block that is off can hang the phone. If the boot loader leaves the GPU off,
  which is likely, the probe shows clocks, temperature and voltage tables but
  **not** `IDR1`. The start then checks `IDR1` itself after powering the block.
- The start refuses: no voltage table, GPU at 60 C or more, a ZAP region that
  the device tree does not reserve, or firmware files that are not exactly this
  phone's (size and SHA-256). They are read from `/gpu/` on the model disk and
  are never in the repository. A local build can carry them
  instead (`BMLLM_GPU_FW=DIR`, feature `alioth-gpu-start-fw`); such an image must
  not be published.
- After any start, good or bad, the phone must be reset.

Check with the real files: `BMLLM_GPU_FW=DIR cargo test --features gpu-start --
--ignored` in `platform/alioth`. It runs the real settings up to the point where
the GMU has to answer.

## The first starts (2026-12-23)

**The GPU runs without Android.** Logs: `evidence-gpu-start/`. What the boots showed:

1. The first start timed out on the first GMU message: the acknowledgement repeats the
   message's id, which the driver refused.
2. The next ones froze the phone at the first SMMU context register. The hypervisor traps that
   block and emulates only plain loads and stores; the compiler had made one with writeback
   (`ldr w8, [x23], #4`). GPU registers are now read and written in inline assembly.
3. Since then every start came up. GX power is checked before the first GPU register.

So the reported values are confirmed as far as a working start confirms them, the RSCC/PDC
writes included; the `mx` and `cx` rails needed no votes of ours. Still unknown: how to switch
a hung GPU off. The phone is reset after each boot that used it.

`gpu-suite` (`alioth-gpu-suite`): all 12 kernels are exact at 305 and 670 MHz.
`bmllm.gpu=infer` (`alioth-gpu-infer`) lends the GPU to the kernel; see
[`LOYAL-GPU.md`](LOYAL-GPU.md).
