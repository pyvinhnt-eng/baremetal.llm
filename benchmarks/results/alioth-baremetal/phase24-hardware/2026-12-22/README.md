# Loyal 27B on the POCO F3, bare metal (2026-12-22)

HARDWARE VERIFIED, one run, owner approved. 8 GB alioth, RAM-only boot, kernel
at commit `64590b0`; read-only phone storage. `loyal-6gb.gguf` is the original
file (SHA-256 `fd6c4ab8...`), read from an exFAT disk image.

| Item | Result |
|---|---|
| Load, SHA-256 included | 80.1 s for 6163839520 bytes, 73.4 MiB/s |
| Tokens | 8 of 8 equal to this engine on an M5 (same prompt): `198 760 3841 13477 37550 33075 888 279` |
| Prefill | 0.68 tok/s (10 tokens) |
| Decode | 0.51 tok/s (7 steps) |
| CPU temperature | 41.5 to 53.5 C, no throttle steps |
| Memory after the run | 6.40e9 bytes live, 1.70e9 free, largest free block 1.35e9 |

`bmllm.cpufreq=10 bmllm.ramp=on bmllm.memclk=2092`, 4 workers. The clocks were
still ramping up: 979/1478/1632 MHz at the end, so this is not the fastest the
phone can do. Eight tokens are too few for a sustained figure.

## Model disk

The DSU `system_gsi` image was replaced with owner approval: 6656 MiB exFAT with
Loyal, Qwen3.5-0.8B Q4_K_M and SmolLM2-135M-Instruct Q8_0, then disabled. It has
124 extents; `lp_metadata` matched the file system's own map before the raw
write, and the read-back SHA-256 equals the image.

`gsi_tool install` restarts the phone by default. That explains the restart
noted on 2026-12-19; use `--no-reboot`.

macOS refuses to mount images from `mkdisk --fs exfat`: its checker wants a
full up-case table and ours covers 128 characters. This engine reads them.
