# Phase 26B source provenance

Date of research: 2026-12-23. Everything here is **SOURCE VERIFIED** or an
inference marked as one. Nothing was run on hardware: **NOT TESTED**.

Clones are sparse, shallow and uncommitted, under `target/research/`.

## Pins

The other Phase 26B documents cite facts as `TAG file:lines`.

| Tag | Repository | Commit (date) | License | Used for |
|---|---|---|---|---|
| L | `github.com/torvalds/linux` | `f9a8dc781b306222ea9e46d9128d067befdded7b` (2026-12-18) | drivers GPL-2.0; `sm8250.dtsi` BSD-3-Clause (SPDX line 1) | bring-up order, registers, SCM, thermal |
| M | `gitlab.freedesktop.org/mesa/mesa` | `fec8830e9c94b1d67f3d8469467d5529fb2978cd` (26.3.1, 2026-11-18) | MIT (file headers) | packets, state, ir3, KGSL user side |
| V | `github.com/LineageOS/android_kernel_xiaomi_sm8250` (lineage-23.2) | `71b13e62f057a649b77fe4062feb73ee72ad609c` (2026-07-13) | GPL-2.0; `msm_kgsl.h` with Linux-syscall-note | KGSL, downstream bring-up, vendor DT |
| X | `github.com/LineageOS/android_device_xiaomi_sm8250-common` | `b097978d9fd9fa3fab4f237de2e19803602d8b23` | Apache-2.0 tree (not re-checked per file) | firmware file names and mounts |
| F | `github.com/qualcomm/fastrpc` | `cee3789f0dad7238908acf3c6fded7d17a71ba6a` (2026-12-03) | BSD-3-Clause (`LICENSE.txt`) | DSP host side |
| LL | `github.com/llvm/llvm-project` (llvmorg-21.1.0) | `3623fe661ae35c6c80ac221f14d85be76aa870f1` | Apache-2.0 WITH LLVM-exception | Hexagon ISA features |

Added for `BRINGUP-VALUES.md`, which has the pins: OpenBSD (ISC), FreeBSD
(BSD-2-Clause) and a PureDarwin specification (facts only). Also there:
`Fsasdddd/lmi-uefi-touch-gpu`, read on 2026-12-23 with the owner's approval.
It is labelled MIT but names Linux and the vendor kernel as its sources, so it
is treated like L and V: facts, no code. The recordings in
`evidence-gpu-wake/` are our own, from the owner's phone; they hold register
writes and event names, no firmware.

Path prefixes: `msm/` = `drivers/gpu/drm/msm/`, `adreno/` = `msm/adreno/`,
`fd/` = `src/freedreno/`.

Downloaded single files (SHA-256):

- X `proprietary-files.txt`: `49ab7a0aaa0c46adf4f1a7ae3fc854ac3555d0f2a890c973fe1e2b82b6c8b679`
- LL `Hexagon.td`: `f036c65b8f23668ac507e177eeaed6bd39ee923aed733112f49acd22507ca4a8`
- LL `HexagonRegisterInfo.td`: `4233eef015539a90f4198a10086dcfa4eab74029c6b5e79341396761a8bda397`

The phone runs a PixelOS build with a 4.19 kernel. **Its exact kernel source
is unknown**; V is the closest public tree. Also seen, not cloned:
`MiCode/Xiaomi_Kernel_OpenSource` branch `alioth-r-oss` at
`2fdca387269615872d4ff798e8da7d33345c1338`.

## Licence rule for implementers

L and V are GPL. The documents record hardware facts (addresses, values,
order) with citations. **Do not copy their code.** Mesa's XML, headers and
`computerator` are MIT and may be used with their notices.

## Earlier claims checked at the source

| Where | Claim | Finding |
|---|---|---|
| `docs/hardware/alioth-capability-matrix.md:91` | TSENS TM at `0xc263000`/`0xc265000`/`0xc264000` | **Wrong for `0xc264000`.** `raw/proc-iomem.txt:45` shows it is `pshold-base` (power control). TSENS TM are `0x0c263000` and `0x0c265000` (L `sm8250.dtsi:5075-5096`). Never read or write it as a sensor. |
| `alioth-capability-matrix.md:98`, `docs/COMPATIBILITY.md:71`, `docs/phase18/accelerator-architecture.md:172`, `docs/phase21/adreno-feasibility.md:244,314` | the phone's ZAP is `a650_zap.mbn` | **Imprecise.** The stock Android list has split files `a650_zap.mdt`, `.b00`-`.b02`, `.elf` (X `proprietary-files.txt:293-300`). `.mbn` is the name used by Linux distributions. Not checked on the device. |
| `docs/phase21/adreno-feasibility.md` (bring-up order) | SMMU work listed beside or after GMU work | **Order matters.** The GMU runs behind the GPU SMMU (stream 5) and needs it mapped before boot (L `adreno/a6xx_gmu.c:1603-1616`, `sm8250.dtsi:3006-3044`). |
| `docs/phase21/sm8250-dsp-feasibility.md` | Linux line numbers for the SM8250 CDSP resource | Taken at v6.12. At pin L the same data is `drivers/remoteproc/qcom_q6v5_pas.c:1328-1341`. Not an error. |
| `docs/phase21/adreno-feasibility.md:448` | no shipped SPIR-V to IR3 command-line tool | Not fully re-verified. `fd/ir3/meson.build` at pin M builds tests (`ir3_disasm` among them); `computerator` takes IR3 assembly, not SPIR-V. |
| `docs/ounpu-audit.md` / `docs/blockers.md` | DP2ACC gives wrong signed/unsigned results on A650 | Recorded result of another project; no matching upstream Mesa report found. Neither confirmed nor refuted here. |
