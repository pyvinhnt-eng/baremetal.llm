# Phase 17: model loaded from the phone's UFS via a DSU image (2026-12-16)

Owner-approved ("sure lets do it"). Classes: **PHYSICAL VERIFIED** (bare-metal side read-only).

## Setup (Android side, owner's root shell)
1. `tools/mkdisk.sh models.img --size-mib 600` with smollm2-135m-instruct-q4_0,
   stories15M-q4_0, qwen3.5-0.8b-q4_0 and `.sha256` sidecars under `models/`
   (image sha256 4fb751cd35b74838305e072818857999e4bb56b3d04af359fb72073ca9649950).
2. `cat models.img | gsi_tool install --gsi-size 629145600 --userdata-size 2147483648`
   (redirecting a file in /data/local/tmp straight into gsi_tool is denied by
   SELinux for gsid; the install then never commits and Android deletes it on
   next boot. Piping through `cat` works.) Then `gsi_tool disable`.
   Status after an Android reboot: `installed` / `disabled`, slot `_b`.
3. gsid writes the image through f2fs file encryption, so the raw blocks are
   ciphertext. The plaintext image was written once through a temporary
   linear device-mapper target built from the DSU's own `lp_metadata` extents
   (9 extents, all inside `userdata`, 4 KiB aligned), then removed. Raw
   `userdata` first block and the whole mapped range match the image sha256.
   Nothing outside the DSU's allocated extents was written.

## Bare metal (`bmllm.model=<path>` on alioth)
`platform/alioth/src/ufs_dsu.rs`: LUN0 GPT -> `metadata` partition scanned for
LP geometry -> `gpt::lp` parse (3 SHA-256 checksums) -> `system_gsi` extents
checked (linear, single `userdata` device, aligned, in range, FAT32 boot
sector) -> read-only extent-mapped block device -> `fs-fat32` read-only mount
-> `model_store` sidecar verification. No UFS writes.

## Results
| log | model | result |
|---|---|---|
| smollm2-dsu-boot1.log | smollm2-135m-instruct q4_0, 77,571,104 B, sha256 verified | INFER PASS, decode 207.9 tok/s, prefill 489.5 tok/s (47-extent first install) |
| smollm2-dsu-boot2.log | same | INFER PASS, decode 207.4 tok/s (9-extent reinstall, after an Android boot) |
| qwen-dsu-boot.log | qwen3.5-0.8b q4_0, 447,418,944 B, sha256 verified | loaded + verified; `bmllm.mode=infer` refuses it (`llama config UnsupportedArchitecture`): that mode's engine is llama-only, not a storage issue |

Thermal: unvalidated (label printed by the kernel).
