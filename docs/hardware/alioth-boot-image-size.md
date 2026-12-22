# alioth: largest RAM-boot image (measured 2026-12-16, PHYSICAL)

`fastboot boot` of header-v1 images whose kernel Image embeds a random-data blob
(`tools/alioth-bootimg.sh`, gzip kernel + appended DTB). Fastboot reports
`max-download-size: 805306368`; `boot_b` partition is 0xC000000.

| Embedded blob | Result |
|---|---|
| 185 MB | boots (image 0xa0080000..0xabc027e0), serial up after ~65 s |
| 240 MB | boots (image 0xa0080000..0xaf3027e0), serial up after ~85 s |
| 300 MB | ABL never starts the kernel; phone falls back to fastboot |
| 520 MB | same as 300 MB |

ABL loads the Image at 0xa0080000 and places the DTB at 0xafdff000, so the
decompressed kernel (including .bss/stacks) must end below ~0xafdff000:
about 250 MB. ABL gunzip of incompressible data is slow (~3 MB/s), so large
images need `ALIOTH_RUN_PORT_WAIT_S` (e.g. 240) in `tools/alioth-run.sh`.

Consequence: Qwen3.5-0.8B at Q4_0 (447 MB) cannot be embedded in the boot
image; it needs a runtime loader (USB) or a storage driver.
