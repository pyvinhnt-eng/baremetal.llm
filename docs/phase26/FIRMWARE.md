# Signed firmware for the GPU and CDSP

**SOURCE VERIFIED** unless marked; **NOT TESTED**; no file was read from the
phone. Tags: `SOURCE-PROVENANCE.md`. The files are proprietary: they may be
read on the owner's own phone, never committed or redistributed.

## Files

| Use | Files | Stock location | Signed and checked by |
|---|---|---|---|
| GMU firmware | `a650_gmu.bin` | `/vendor/firmware` | not authenticated by the CPU path: Linux copies it into GMU memory |
| CP (SQE) ucode | `a650_sqe.fw` | `/vendor/firmware` | same: copied to a GPU buffer |
| ZAP shader | `a650_zap.mdt`, `.b00`, `.b01`, `.b02` (also `.elf`) | `/vendor/firmware` | secure world, PAS id **13** |
| CDSP | `cdsp.mdt`, `cdsp.bNN` | `modem` partition, `image/` (**inference**) | secure world, PAS id **18** |
| DSP user-side shell | `fastrpc_shell_unsigned_3` / `fastrpc_shell_3` | `dsp` partition (**inference**) | checked by the DSP side, not by our loader |

GPU names: X `proprietary-files.txt:293-300`; L `a6xx_catalog.c` a650 entry;
V `adreno-gpulist.h` near line 1221. Mounts: X `rootdir/etc/fstab.qcom:53-54`
(`modem` on `/vendor/firmware_mnt`, vfat read-only; `dsp` on `/vendor/dsp`,
ext4 read-only). CDSP name and id: L `qcom_q6v5_pas.c:1328-1341`; V
`kona.dtsi:3956-3990`. ZAP id: L `a6xx_gpu.c:17`; V `kona-gpu.dtsi:5-9`.

"Not authenticated" means no PAS call exists for it in L. It does not prove
that no hardware check exists.

## The PAS calls

SMC through SCM, service `0x02` (PIL), owner SIP (L
`drivers/firmware/qcom/qcom_scm.h:101-108`):

| Command | Id | Arguments |
|---|---|---|
| INIT_IMAGE | 0x01 | pas_id (value); physical address of a buffer holding the MDT metadata (ELF header, program headers, hash segment) (`qcom_scm.c:579-600`) |
| MEM_SETUP | 0x02 | pas_id; load address; size (relocatable images) (`:689-706`) |
| AUTH_AND_RESET | 0x05 | pas_id (`:858-872`) |
| SHUTDOWN | 0x06 | pas_id (`:936-946`) |
| IS_SUPPORTED | 0x07 | pas_id (`:965-980`) |

Order (`drivers/soc/qcom/mdt_loader.c:231-468`): INIT_IMAGE, MEM_SETUP if
relocatable, copy loadable segments and zero the rest into the reserved
region, AUTH_AND_RESET. Split segments are the `.bNN` files.
With SMC64 fast calls the function id is `0xC2000000 | svc<<8 | cmd`, for
example `0xC2000205` (derived from the SMCCC encoding; check against the
project's SCM code before use).

Regions: ZAP `0x8681a000` + 0x2000; CDSP `0x87800000` + 0x1400000 (L
`sm8250.dtsi:822`; V `kona.dtsi:430,454`; `raw/dt-key-facts.txt:153,157`).

Failure: the call returns an error and the processor does not start. That ends
the attempt. **No retry with altered images, no other key, no bypass.**

## Can the phone's own copy be used without redistribution?

Yes in principle. It was not tried.

- **Via Android (simplest):** the owner copies the files from `/vendor` to
  their own computer (read-only on the phone), and our RAM boot image or a USB
  transfer supplies them at run time. They must stay out of the repository
  and out of any published image.
- **From our kernel:** `/vendor` is a logical partition inside `super`, so we
  would need a read-only GPT + LP-metadata + erofs/ext4 reader (which
  filesystem the phone uses is not checked). `modem` is FAT, which is easier.
  Our current UFS path is read-only and built around the DSU image; it has no
  general partition file reader.
- Firmware from another device or `linux-firmware` is signed for other keys:
  the secure world is expected to refuse it (recorded at
  `alioth-capability-matrix.md:98`; not re-verified).

## Compute without the ZAP shader

**There is no documented way on a production-fused device.**

- L: if the board has **no** `zap-shader` node, the driver writes
  `RBBM_SECVID_TRUST_CNTL = 0` itself, and its own comment warns that this
  crashes where the secure world forbids it (`a6xx_gpu.c`, hw_init, after
  `a6xx_cp_init`). That path is for hardware without that restriction. The
  SM8250 device tree has the node, and the phone's Android stack uses ZAP.
- V: if ZAP fails to load, GPU initialization fails
  (`adreno_a6xx.c:656-680`).

We do not propose trying the register write on this phone.
