# alioth bare-metal SMP — 2026-12-16

Same-session A/B on the POCO F3, both images built from one kernel (main
6e1b3f0 + core-label fix), RAM-only `fastboot boot` via
`tools/alioth-run.sh`, no manual interaction. stories15M q4_0, prompt "Once
upon a time", 64 tokens, greedy; clocks as left by ABL (no DCVS), thermal not
sampled.

| run | workers | prefill tok/s | decode tok/s | result |
|--|--|--|--|--|
| smp/a | 8 | 598.20 | 187.13 | INFER PASS |
| 1-core/a | 1 | 75.17 | 21.26 | INFER PASS |
| smp/b | 8 | 609.38 | 186.62 | INFER PASS |
| 1-core/b | 1 | 76.19 | 21.28 | INFER PASS |

8 cores vs 1: prefill ~8.0x, decode ~8.8x. More than 8x because the boot
core (core 0) is a Silver Cortex-A55 while cores 4-7 are Gold/Prime
Cortex-A77 (MIDR 0x411fd0d0); cores 0-3 report 0x51df805e (Kryo 585
Silver). Tokens are reference-identical in every run.

Enablers: secondaries enable core 0's MMU regime (`BMLLM_SECONDARY_MMU`)
before running Rust; `bmllm.smp=on` bootarg. Logs: `ab-*.log`.
