# baremetal.llm benchmark report — 2026-12-15 host/QEMU/Android-emulator (no physical device)

> **Evidence levels are mandatory context.** `host-development` and `emulated` (QEMU/Android emulator) results are **NOT hardware measurements** and are never used to claim hardware speedups. Speedups and latency reductions are only computed for pairs of `physical-device` records: android-hosted vs physical bare-metal. Missing values are printed as `N/A`; nothing is inferred.

## Primary comparison: Android physical device vs physical bare metal

**not yet measured — physical device required**

No `physical-device` android-hosted record paired with a `physical-device` physical-bare-metal record is present in these inputs. Every primary-comparison field is `N/A`; no value is estimated from host, QEMU or emulator data.

| metric | android-hosted (physical-device) | physical bare metal | speedup / reduction |
|---|---|---|---|
| prefill tok/s (median) | N/A | N/A | N/A |
| decode tok/s (median) | N/A | N/A | N/A |
| TTFT ms (median) | N/A | N/A | N/A |
| decode ms/token (median) | N/A | N/A | N/A |
| generated-token parity | N/A | N/A | N/A |

## Cross-platform token parity (functional only; not a hardware comparison)

Greedy token ids from the first measured run are compared across records sharing model/prompt/gen/sampler. Matching tokens across host, QEMU and Android emulator are functional determinism evidence only and never hardware performance claims. Details: `parity.md`.

| group | model | quant | prompt tokens | gen | records (evidence/platform) | first divergence index | status |
|---|---|---|---|---|---|---|---|
| #0 | 49c84fe2890d | f32,q4_0 | 32 | 16 | host-development/macos-hosted, NOT hardware (hosted-macos); emulated/qemu-virt, NOT hardware (qemu-virt) | none | match |
| #1 | 49c84fe2890d | f32,q4_0 | 32 | 32 | host-development/macos-hosted, NOT hardware (hosted-macos); emulated/android-hosted, NOT hardware (android-emulator) | none | match |
| #2 | 49c84fe2890d | f32,q4_0 | 32 | 128 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #3 | 49c84fe2890d | f32,q4_0 | 32 | 256 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #4 | 49c84fe2890d | f32,q4_0 | 1024 | 32 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #5 | 49c84fe2890d | f32,q4_0 | 1024 | 128 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #6 | 49c84fe2890d | f32,q4_0 | 1024 | 256 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #7 | 49c84fe2890d | f32,q4_0 | 128 | 32 | host-development/macos-hosted, NOT hardware (hosted-macos); emulated/android-hosted, NOT hardware (android-emulator) | none | match |
| #8 | 49c84fe2890d | f32,q4_0 | 128 | 128 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #9 | 49c84fe2890d | f32,q4_0 | 128 | 256 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #10 | 49c84fe2890d | f32,q4_0 | 512 | 32 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #11 | 49c84fe2890d | f32,q4_0 | 512 | 128 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #12 | 49c84fe2890d | f32,q4_0 | 512 | 256 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #13 | a4209a9ccf61 | f32,q4_0,q8_0 | 32 | 16 | host-development/macos-hosted, NOT hardware (hosted-macos); emulated/qemu-virt, NOT hardware (qemu-virt) | none | match |
| #14 | c835c7830779 | f32,q4_0 | 32 | 32 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #15 | c835c7830779 | f32,q4_0 | 32 | 128 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #16 | c835c7830779 | f32,q4_0 | 128 | 32 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |
| #17 | c835c7830779 | f32,q4_0 | 128 | 128 | host-development/macos-hosted, NOT hardware (hosted-macos) | none | match |

## Inputs

- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g128-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g128-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g128-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g128-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g256-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g256-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g256-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g256-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g32-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g32-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g32-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g32-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g128-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g128-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g128-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g128-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g256-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g256-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g256-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g256-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g128-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g128-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g128-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g128-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g16-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g16-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g256-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g256-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g256-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g256-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w4-c2048-scalar.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `scalar`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g128-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g128-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g128-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g128-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g256-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g256-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g256-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g256-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g32-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g32-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g32-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g32-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-smollm2-135m-q8_0-p32-g32-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `8833bee0ec29`, quant `f32,q8_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-stories15M-q4_0-p32-g16-w1-c128-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `a4209a9ccf61`, quant `f32,q4_0,q8_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-stories15M-q4_0-p32-g16-w4-c128-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `a4209a9ccf61`, quant `f32,q4_0,q8_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p1024-g32-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g128-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g128-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g128-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g128-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g256-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g32-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g32-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g32-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g32-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g128-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g128-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g128-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g128-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g32-w1-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g32-w2-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g32-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g32-w8-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p512-g32-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `c835c7830779`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q8_0-p32-g32-w4-c2048-aarch64.json` — device `hosted-macos`, boot_env `macos-hosted`, evidence: **host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `08c06d5988fb`, quant `f32,q8_0`, failure `none`
- `benchmarks/results/qemu/2026-12-15/qemu-virt-smollm2-135m-q4_0-smp1.json` — device `qemu-virt`, boot_env `qemu-virt`, evidence: **emulated (boot_env=qemu-virt, evidence=emulated) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/qemu/2026-12-15/qemu-virt-smollm2-135m-q4_0-smp4.json` — device `qemu-virt`, boot_env `qemu-virt`, evidence: **emulated (boot_env=qemu-virt, evidence=emulated) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/qemu/2026-12-15/qemu-virt-stories15M-q4_0-smp1.json` — device `qemu-virt`, boot_env `qemu-virt`, evidence: **emulated (boot_env=qemu-virt, evidence=emulated) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `a4209a9ccf61`, quant `f32,q4_0,q8_0`, failure `none`
- `benchmarks/results/qemu/2026-12-15/qemu-virt-stories15M-q4_0-smp4.json` — device `qemu-virt`, boot_env `qemu-virt`, evidence: **emulated (boot_env=qemu-virt, evidence=emulated) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `a4209a9ccf61`, quant `f32,q4_0,q8_0`, failure `none`
- `benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w1-c2048-aarch64.json` — device `android-emulator`, boot_env `android-hosted`, evidence: **android-hosted (evidence=emulated) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w2-c2048-aarch64.json` — device `android-emulator`, boot_env `android-hosted`, evidence: **android-hosted (evidence=emulated) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w4-c2048-aarch64.json` — device `android-emulator`, boot_env `android-hosted`, evidence: **android-hosted (evidence=emulated) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w1-c2048-aarch64.json` — device `android-emulator`, boot_env `android-hosted`, evidence: **android-hosted (evidence=emulated) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w2-c2048-aarch64.json` — device `android-emulator`, boot_env `android-hosted`, evidence: **android-hosted (evidence=emulated) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w4-c2048-aarch64.json` — device `android-emulator`, boot_env `android-hosted`, evidence: **android-hosted (evidence=emulated) — NOT hardware**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`

## Refused comparisons

- Refusing to compare `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w1-c2048-aarch64.json` vs `benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w1-c2048-aarch64.json`: not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w1-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w1-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development
- Refusing to compare `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w2-c2048-aarch64.json` vs `benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w2-c2048-aarch64.json`: not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w2-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w2-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development
- Refusing to compare `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w4-c2048-aarch64.json` vs `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w4-c2048-scalar.json` vs `benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w4-c2048-aarch64.json`: backend differs (aarch64-neon-dotprod-fp16 vs scalar); not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w4-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w4-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w4-c2048-scalar.json as hardware: boot_env=macos-hosted evidence=host-development
- Refusing to compare `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w1-c2048-aarch64.json` vs `benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w1-c2048-aarch64.json`: not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w1-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w1-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development
- Refusing to compare `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w2-c2048-aarch64.json` vs `benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w2-c2048-aarch64.json`: not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w2-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w2-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development
- Refusing to compare `benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w4-c2048-aarch64.json` vs `benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w4-c2048-aarch64.json`: not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w4-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w4-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development

## Group 0: quant `f32,q8_0`, prompt `1df7c799c839` (32 tokens), gen 32, workers 4, ctx 2048

Model SHA-256 `08c06d5988fb11667b6af194c1505dac0df41897128af8732680fc2b9e791772`, prompt SHA-256 `1df7c799c8395f9fd3604a51adea5483ec700b5d5e757289259f788fa0699851`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q8_0-p32-g32-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 86.581697 | 30.370218 | 369.622042 / 381.260791 | 33.7455 / 37.246916 | 1263086592 | 94271048 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 1: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 16, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g16-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 506.3625 | 227.335586 | 63.221375 / 64.105667 | 4.438917 / 4.47775 | 170917120 | 95525056 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 2: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 16, workers 1, ctx 8192

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/qemu/2026-12-15/qemu-virt-smollm2-135m-q4_0-smp1.json | emulated (boot_env=qemu-virt, evidence=emulated) — NOT hardware | qemu-virt | aarch64-neon-dotprod-fp16 | 13.459539 | 7.721807 | 2377.741496 / 2392.456 | 129.367496 / 130.566992 | 454057216 | 378665152 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 3: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 16, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g16-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 812.24803 | 186.513616 | 39.426625 / 39.841667 | 5.308458 / 5.596792 | 170917120 | 95525256 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 4: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 16, workers 4, ctx 8192

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/qemu/2026-12-15/qemu-virt-smollm2-135m-q4_0-smp4.json | emulated (boot_env=qemu-virt, evidence=emulated) — NOT hardware | qemu-virt | aarch64-neon-dotprod-fp16 | 34.399416 | 16.276509 | 930.782504 / 948.847008 | 59.903 / 78.151008 | 454057216 | 378665152 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 5: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 32, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

**Comparison refused:** not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w1-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w1-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| android | benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w1-c2048-aarch64.json | android-hosted (evidence=emulated) — NOT hardware | android-emulator | aarch64-neon-dotprod-fp16 | 348.474268 | 160.568618 | 91.858958 / 195.978041 | 5.739 / 20.240583 | 170917120 | 95529448 |
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 561.703251 | 241.156691 | 56.992541 / 64.504208 | 3.978375 / 5.531666 | 170917120 | 95525248 |

**Comparison status:** `refused: not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w1-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w1-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 6: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 32, workers 2, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

**Comparison refused:** not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w2-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w2-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| android | benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w2-c2048-aarch64.json | android-hosted (evidence=emulated) — NOT hardware | android-emulator | aarch64-neon-dotprod-fp16 | 433.322993 | 51.210509 | 73.871083 / 84.775709 | 20.027084 / 26.584625 | 170917120 | 95529448 |
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 855.608293 | 288.038395 | 37.42475 / 38.132208 | 3.475166 / 3.674084 | 170917120 | 95525460 |

**Comparison status:** `refused: not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w2-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w2-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 7: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 32, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

**Comparison refused:** backend differs (aarch64-neon-dotprod-fp16 vs scalar); not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w4-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w4-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w4-c2048-scalar.json as hardware: boot_env=macos-hosted evidence=host-development

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| android | benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w4-c2048-aarch64.json | android-hosted (evidence=emulated) — NOT hardware | android-emulator | aarch64-neon-dotprod-fp16 | 400.826705 | 28.203246 | 79.859583 / 119.137542 | 34.638584 / 42.243 | 170917120 | 95529448 |
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 702.538194 | 169.137651 | 45.579042 / 49.690625 | 5.720833 / 7.2785 | 170917120 | 95525436 |
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w4-c2048-scalar.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | scalar | 40.752056 | 26.145801 | 785.2715 / 890.750708 | 37.53025 / 44.655292 | 170917120 | 95525460 |

**Comparison status:** `refused: backend differs (aarch64-neon-dotprod-fp16 vs scalar); not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p32-g32-w4-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w4-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w4-c2048-scalar.json as hardware: boot_env=macos-hosted evidence=host-development`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 8: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 32, workers 8, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g32-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 627.326954 | 129.251266 | 51.047833 / 55.421333 | 7.76325 / 9.616292 | 170917120 | 95525348 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 9: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 128, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g128-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 483.411376 | 210.735523 | 66.234042 / 71.69575 | 4.419417 / 7.024625 | 170917120 | 95526400 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 10: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 128, workers 2, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g128-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 851.933323 | 276.355297 | 37.586083 / 38.744375 | 3.595542 / 3.8385 | 170917120 | 95526612 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 11: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 128, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g128-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 574.040363 | 148.910834 | 55.782875 / 99.512333 | 6.499041 / 8.008 | 170917120 | 95526600 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 12: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 128, workers 8, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g128-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 651.180217 | 132.733437 | 49.179334 / 50.299 | 7.357167 / 8.827667 | 170917120 | 95526500 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 13: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 256, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g256-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 482.758666 | 208.149189 | 66.310541 / 67.541041 | 4.523042 / 7.491417 | 170917120 | 95527936 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 14: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 256, workers 2, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g256-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 848.022833 | 259.8117 | 37.759333 / 40.459125 | 3.765125 / 4.370291 | 170917120 | 95528148 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 15: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 256, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g256-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 546.2083 | 128.289405 | 58.615666 / 60.067791 | 7.953708 / 9.716125 | 170917120 | 95528136 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 16: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 256, workers 8, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p32-g256-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 639.063248 | 114.77727 | 50.111583 / 66.182292 | 8.892542 / 11.2945 | 170917120 | 95528036 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 17: quant `f32,q4_0`, prompt `ae56001d6f70` (1024 tokens), gen 32, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `ae56001d6f70f7c8ba4910b11c1554b6d264ab878bb438558a9b2cc91a9dc821`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g32-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 365.884199 | 157.346029 | 2798.723042 / 2807.748458 | 6.323959 / 6.468417 | 170917120 | 95525248 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 18: quant `f32,q4_0`, prompt `ae56001d6f70` (1024 tokens), gen 32, workers 2, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `ae56001d6f70f7c8ba4910b11c1554b6d264ab878bb438558a9b2cc91a9dc821`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g32-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 396.16829 | 149.024819 | 2584.78675 / 3536.650125 | 6.701334 / 11.970167 | 170917120 | 95525360 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 19: quant `f32,q4_0`, prompt `ae56001d6f70` (1024 tokens), gen 32, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `ae56001d6f70f7c8ba4910b11c1554b6d264ab878bb438558a9b2cc91a9dc821`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g32-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 408.749794 | 123.126724 | 2505.232166 / 2799.239 | 8.104292 / 12.27775 | 170917120 | 95525336 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 20: quant `f32,q4_0`, prompt `ae56001d6f70` (1024 tokens), gen 32, workers 8, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `ae56001d6f70f7c8ba4910b11c1554b6d264ab878bb438558a9b2cc91a9dc821`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g32-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 257.610946 | 71.692304 | 3975.026292 / 4071.803333 | 13.636791 / 14.827791 | 170917120 | 95525348 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 21: quant `f32,q4_0`, prompt `ae56001d6f70` (1024 tokens), gen 128, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `ae56001d6f70f7c8ba4910b11c1554b6d264ab878bb438558a9b2cc91a9dc821`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g128-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 352.588608 | 146.695115 | 2904.25775 / 3118.881417 | 6.623042 / 8.12225 | 170917120 | 95526400 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 22: quant `f32,q4_0`, prompt `ae56001d6f70` (1024 tokens), gen 128, workers 2, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `ae56001d6f70f7c8ba4910b11c1554b6d264ab878bb438558a9b2cc91a9dc821`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g128-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 409.292321 | 148.191547 | 2501.905875 / 3410.775291 | 6.760667 / 13.835209 | 170917120 | 95526612 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 23: quant `f32,q4_0`, prompt `ae56001d6f70` (1024 tokens), gen 128, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `ae56001d6f70f7c8ba4910b11c1554b6d264ab878bb438558a9b2cc91a9dc821`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g128-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 418.840501 | 123.354105 | 2444.871417 / 2782.845333 | 8.068417 / 9.059208 | 170917120 | 95526500 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 24: quant `f32,q4_0`, prompt `ae56001d6f70` (1024 tokens), gen 128, workers 8, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `ae56001d6f70f7c8ba4910b11c1554b6d264ab878bb438558a9b2cc91a9dc821`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g128-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 281.365495 | 71.183323 | 3639.432167 / 3940.622791 | 13.904916 / 15.379083 | 170917120 | 95526500 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 25: quant `f32,q4_0`, prompt `ae56001d6f70` (1024 tokens), gen 256, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `ae56001d6f70f7c8ba4910b11c1554b6d264ab878bb438558a9b2cc91a9dc821`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g256-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 332.912817 | 138.228124 | 3075.905458 / 3118.223416 | 7.223292 / 7.759917 | 170917120 | 95527936 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 26: quant `f32,q4_0`, prompt `ae56001d6f70` (1024 tokens), gen 256, workers 2, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `ae56001d6f70f7c8ba4910b11c1554b6d264ab878bb438558a9b2cc91a9dc821`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g256-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 234.259833 | 74.653262 | 4371.253458 / 5472.865833 | 12.592917 / 16.015333 | 170917120 | 95528148 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 27: quant `f32,q4_0`, prompt `ae56001d6f70` (1024 tokens), gen 256, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `ae56001d6f70f7c8ba4910b11c1554b6d264ab878bb438558a9b2cc91a9dc821`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g256-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 405.268717 | 99.303715 | 2526.746709 / 3999.486083 | 9.284417 / 13.401667 | 170917120 | 95528136 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 28: quant `f32,q4_0`, prompt `ae56001d6f70` (1024 tokens), gen 256, workers 8, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `ae56001d6f70f7c8ba4910b11c1554b6d264ab878bb438558a9b2cc91a9dc821`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p1024-g256-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 314.0135 | 72.555259 | 3261.04125 / 3971.064875 | 13.297584 / 15.750833 | 170917120 | 95528036 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 29: quant `f32,q4_0`, prompt `c91feacb1f41` (128 tokens), gen 32, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `c91feacb1f41b8e9bd9fc76ef055286028c46234e6892ebf67437d739c8de543`.

**Comparison refused:** not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w1-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w1-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| android | benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w1-c2048-aarch64.json | android-hosted (evidence=emulated) — NOT hardware | android-emulator | aarch64-neon-dotprod-fp16 | 550.43465 | 260.195813 | 232.567042 / 237.457542 | 3.826125 / 4.20975 | 170917120 | 95529448 |
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 475.750506 | 213.387119 | 269.073167 / 275.822625 | 4.525708 / 5.42175 | 170917120 | 95525248 |

**Comparison status:** `refused: not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w1-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w1-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 30: quant `f32,q4_0`, prompt `c91feacb1f41` (128 tokens), gen 32, workers 2, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `c91feacb1f41b8e9bd9fc76ef055286028c46234e6892ebf67437d739c8de543`.

**Comparison refused:** not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w2-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w2-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| android | benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w2-c2048-aarch64.json | android-hosted (evidence=emulated) — NOT hardware | android-emulator | aarch64-neon-dotprod-fp16 | 579.646045 | 90.928445 | 220.84725 / 229.251417 | 10.91225 / 12.004916 | 170917120 | 95529448 |
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 716.607089 | 250.542588 | 178.644958 / 193.088375 | 3.944292 / 5.93125 | 170917120 | 95525460 |

**Comparison status:** `refused: not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w2-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w2-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 31: quant `f32,q4_0`, prompt `c91feacb1f41` (128 tokens), gen 32, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `c91feacb1f41b8e9bd9fc76ef055286028c46234e6892ebf67437d739c8de543`.

**Comparison refused:** not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w4-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w4-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| android | benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w4-c2048-aarch64.json | android-hosted (evidence=emulated) — NOT hardware | android-emulator | aarch64-neon-dotprod-fp16 | 426.391407 | 29.89269 | 300.218292 / 302.468042 | 33.356125 / 34.954875 | 170917120 | 95529448 |
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 491.741322 | 117.081775 | 260.352875 / 266.335083 | 8.655542 / 9.604542 | 170917120 | 95525448 |

**Comparison status:** `refused: not a hardware comparison: benchmarks/results/android-emulator/2026-12-15/android-smollm2-135m-q4_0-p128-g32-w4-c2048-aarch64.json has boot_env=android-hosted evidence=emulated; not comparing benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w4-c2048-aarch64.json as hardware: boot_env=macos-hosted evidence=host-development`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 32: quant `f32,q4_0`, prompt `c91feacb1f41` (128 tokens), gen 32, workers 8, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `c91feacb1f41b8e9bd9fc76ef055286028c46234e6892ebf67437d739c8de543`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g32-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 644.172492 | 105.67577 | 198.736542 / 209.0275 | 9.675209 / 10.375292 | 170917120 | 95525336 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 33: quant `f32,q4_0`, prompt `c91feacb1f41` (128 tokens), gen 128, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `c91feacb1f41b8e9bd9fc76ef055286028c46234e6892ebf67437d739c8de543`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g128-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 458.482348 | 202.409818 | 279.207584 / 290.850375 | 4.659208 / 6.376333 | 170917120 | 95526400 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 34: quant `f32,q4_0`, prompt `c91feacb1f41` (128 tokens), gen 128, workers 2, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `c91feacb1f41b8e9bd9fc76ef055286028c46234e6892ebf67437d739c8de543`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g128-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 773.487119 | 255.063531 | 165.509666 / 175.20225 | 3.874291 / 4.473167 | 170917120 | 95526612 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 35: quant `f32,q4_0`, prompt `c91feacb1f41` (128 tokens), gen 128, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `c91feacb1f41b8e9bd9fc76ef055286028c46234e6892ebf67437d739c8de543`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g128-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 641.790998 | 156.268752 | 199.46975 / 201.539416 | 6.283084 / 7.987541 | 170917120 | 95526588 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 36: quant `f32,q4_0`, prompt `c91feacb1f41` (128 tokens), gen 128, workers 8, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `c91feacb1f41b8e9bd9fc76ef055286028c46234e6892ebf67437d739c8de543`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g128-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 503.549929 | 115.753681 | 254.234208 / 268.887083 | 8.465375 / 10.16675 | 170917120 | 95526512 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 37: quant `f32,q4_0`, prompt `c91feacb1f41` (128 tokens), gen 256, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `c91feacb1f41b8e9bd9fc76ef055286028c46234e6892ebf67437d739c8de543`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g256-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 507.253879 | 220.92545 | 252.362625 / 261.820875 | 4.577209 / 5.07125 | 170917120 | 95527936 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 38: quant `f32,q4_0`, prompt `c91feacb1f41` (128 tokens), gen 256, workers 2, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `c91feacb1f41b8e9bd9fc76ef055286028c46234e6892ebf67437d739c8de543`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g256-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 775.022282 | 236.785493 | 165.181875 / 195.885167 | 4.14575 / 5.08625 | 170917120 | 95528148 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 39: quant `f32,q4_0`, prompt `c91feacb1f41` (128 tokens), gen 256, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `c91feacb1f41b8e9bd9fc76ef055286028c46234e6892ebf67437d739c8de543`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g256-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 551.905529 | 141.455204 | 231.955959 / 269.977958 | 6.849541 / 10.598416 | 170917120 | 95528024 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 40: quant `f32,q4_0`, prompt `c91feacb1f41` (128 tokens), gen 256, workers 8, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `c91feacb1f41b8e9bd9fc76ef055286028c46234e6892ebf67437d739c8de543`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p128-g256-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 483.775869 | 105.05423 | 264.628125 / 278.763584 | 9.121416 / 11.663833 | 170917120 | 95528036 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 41: quant `f32,q4_0`, prompt `e539c1f16ab1` (512 tokens), gen 32, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `e539c1f16ab1e599895ed5a1d8745a43421d1d931a5c2d14e9b720689e5c2cd4`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g32-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 434.627073 | 193.171344 | 1178.044542 / 1291.321084 | 5.157542 / 5.698459 | 170917120 | 95525248 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 42: quant `f32,q4_0`, prompt `e539c1f16ab1` (512 tokens), gen 32, workers 2, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `e539c1f16ab1e599895ed5a1d8745a43421d1d931a5c2d14e9b720689e5c2cd4`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g32-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 572.46598 | 185.199426 | 894.400875 / 1061.92275 | 4.91975 / 9.600084 | 170917120 | 95525460 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 43: quant `f32,q4_0`, prompt `e539c1f16ab1` (512 tokens), gen 32, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `e539c1f16ab1e599895ed5a1d8745a43421d1d931a5c2d14e9b720689e5c2cd4`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g32-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 399.851422 | 106.105502 | 1280.510625 / 1471.021917 | 9.427125 / 9.989333 | 170917120 | 95525448 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 44: quant `f32,q4_0`, prompt `e539c1f16ab1` (512 tokens), gen 32, workers 8, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `e539c1f16ab1e599895ed5a1d8745a43421d1d931a5c2d14e9b720689e5c2cd4`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g32-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 320.337673 | 90.34355 | 1598.361625 / 1614.812 | 10.609667 / 12.287083 | 170917120 | 95525348 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 45: quant `f32,q4_0`, prompt `e539c1f16ab1` (512 tokens), gen 128, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `e539c1f16ab1e599895ed5a1d8745a43421d1d931a5c2d14e9b720689e5c2cd4`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g128-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 425.235763 | 180.482286 | 1204.061375 / 1419.884 | 5.565458 / 6.087542 | 170917120 | 95526400 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 46: quant `f32,q4_0`, prompt `e539c1f16ab1` (512 tokens), gen 128, workers 2, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `e539c1f16ab1e599895ed5a1d8745a43421d1d931a5c2d14e9b720689e5c2cd4`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g128-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 365.590551 | 110.658489 | 1400.511708 / 1633.111125 | 9.025083 / 11.241084 | 170917120 | 95526612 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 47: quant `f32,q4_0`, prompt `e539c1f16ab1` (512 tokens), gen 128, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `e539c1f16ab1e599895ed5a1d8745a43421d1d931a5c2d14e9b720689e5c2cd4`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g128-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 417.614623 | 128.157265 | 1226.042834 / 1288.352542 | 7.795375 / 10.008708 | 170917120 | 95526600 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 48: quant `f32,q4_0`, prompt `e539c1f16ab1` (512 tokens), gen 128, workers 8, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `e539c1f16ab1e599895ed5a1d8745a43421d1d931a5c2d14e9b720689e5c2cd4`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g128-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 321.205256 | 87.736147 | 1594.035417 / 1723.226083 | 11.227291 / 14.900292 | 170917120 | 95526500 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 49: quant `f32,q4_0`, prompt `e539c1f16ab1` (512 tokens), gen 256, workers 1, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `e539c1f16ab1e599895ed5a1d8745a43421d1d931a5c2d14e9b720689e5c2cd4`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g256-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 446.109578 | 187.949703 | 1147.723166 / 1164.410208 | 5.312541 / 5.660584 | 170917120 | 95527936 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 50: quant `f32,q4_0`, prompt `e539c1f16ab1` (512 tokens), gen 256, workers 2, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `e539c1f16ab1e599895ed5a1d8745a43421d1d931a5c2d14e9b720689e5c2cd4`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g256-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 293.945568 | 96.616889 | 1741.847084 / 4592.257625 | 10.630708 / 32.1285 | 170917120 | 95528148 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 51: quant `f32,q4_0`, prompt `e539c1f16ab1` (512 tokens), gen 256, workers 4, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `e539c1f16ab1e599895ed5a1d8745a43421d1d931a5c2d14e9b720689e5c2cd4`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g256-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 484.01029 | 123.795717 | 1057.860834 / 1076.62475 | 7.971375 / 10.368375 | 170917120 | 95528136 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 52: quant `f32,q4_0`, prompt `e539c1f16ab1` (512 tokens), gen 256, workers 8, ctx 2048

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `e539c1f16ab1e599895ed5a1d8745a43421d1d931a5c2d14e9b720689e5c2cd4`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q4_0-p512-g256-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 302.266244 | 83.493632 | 1693.912833 / 1758.523709 | 11.80825 / 14.963583 | 170917120 | 95528036 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 53: quant `f32,q8_0`, prompt `8c5e287a6c30` (32 tokens), gen 32, workers 4, ctx 2048

Model SHA-256 `8833bee0ec29a661ef38e1969d75d38dc6a7d86ca80c76a90c75297545efa5ec`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-smollm2-135m-q8_0-p32-g32-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 581.193399 | 134.497581 | 55.097 / 57.430292 | 7.368834 / 7.932792 | 238157056 | 95525460 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 54: quant `f32,q4_0,q8_0`, prompt `1df7c799c839` (32 tokens), gen 16, workers 1, ctx 128

Model SHA-256 `a4209a9ccf610ba3ab1b4978fe5338545af280f49659e86c42ff18921ae89bc2`, prompt SHA-256 `1df7c799c8395f9fd3604a51adea5483ec700b5d5e757289259f788fa0699851`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-stories15M-q4_0-p32-g16-w1-c128-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 6558.889088 | 1787.682865 | 4.89825 / 4.944958 | 0.556541 / 0.566125 | 20580096 | 2486080 |
| other | benchmarks/results/qemu/2026-12-15/qemu-virt-stories15M-q4_0-smp1.json | emulated (boot_env=qemu-virt, evidence=emulated) — NOT hardware | qemu-virt | aarch64-neon-dotprod-fp16 | 226.152423 | 63.123338 | 141.720496 / 145.848992 | 15.763 / 16.506992 | 20580096 | 2486080 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 55: quant `f32,q4_0,q8_0`, prompt `1df7c799c839` (32 tokens), gen 16, workers 4, ctx 128

Model SHA-256 `a4209a9ccf610ba3ab1b4978fe5338545af280f49659e86c42ff18921ae89bc2`, prompt SHA-256 `1df7c799c8395f9fd3604a51adea5483ec700b5d5e757289259f788fa0699851`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-stories15M-q4_0-p32-g16-w4-c128-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 9217.365055 | 1173.781753 | 3.49 / 3.505625 | 0.861292 / 0.925375 | 20580096 | 2486280 |
| other | benchmarks/results/qemu/2026-12-15/qemu-virt-stories15M-q4_0-smp4.json | emulated (boot_env=qemu-virt, evidence=emulated) — NOT hardware | qemu-virt | aarch64-neon-dotprod-fp16 | 463.980589 | 144.624645 | 69.08 / 69.284 | 6.438504 / 9.370992 | 20580096 | 2486080 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 56: quant `f32,q4_0`, prompt `1df7c799c839` (32 tokens), gen 32, workers 1, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `1df7c799c8395f9fd3604a51adea5483ec700b5d5e757289259f788fa0699851`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g32-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 66.715557 | 33.644023 | 479.663084 / 528.595417 | 29.292583 / 32.682542 | 713108480 | 94270848 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 57: quant `f32,q4_0`, prompt `1df7c799c839` (32 tokens), gen 32, workers 2, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `1df7c799c8395f9fd3604a51adea5483ec700b5d5e757289259f788fa0699851`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g32-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 99.293773 | 48.576868 | 322.295375 / 327.063125 | 20.4835 / 21.1275 | 713108480 | 94271060 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 58: quant `f32,q4_0`, prompt `1df7c799c839` (32 tokens), gen 32, workers 4, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `1df7c799c8395f9fd3604a51adea5483ec700b5d5e757289259f788fa0699851`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g32-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 140.947871 | 59.672686 | 227.059875 / 239.883833 | 16.376167 / 17.957166 | 713108480 | 94271060 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 59: quant `f32,q4_0`, prompt `1df7c799c839` (32 tokens), gen 32, workers 8, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `1df7c799c8395f9fd3604a51adea5483ec700b5d5e757289259f788fa0699851`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g32-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 166.658023 | 53.036825 | 192.043083 / 207.498291 | 18.327208 / 22.6345 | 713108480 | 94270948 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 60: quant `f32,q4_0`, prompt `1df7c799c839` (32 tokens), gen 128, workers 1, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `1df7c799c8395f9fd3604a51adea5483ec700b5d5e757289259f788fa0699851`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g128-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 64.00942 | 32.06997 | 499.941833 / 507.045417 | 31.147292 / 32.827208 | 713108480 | 94272000 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 61: quant `f32,q4_0`, prompt `1df7c799c839` (32 tokens), gen 128, workers 2, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `1df7c799c8395f9fd3604a51adea5483ec700b5d5e757289259f788fa0699851`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g128-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 97.944904 | 47.721951 | 326.7325 / 347.867667 | 20.930042 / 22.969958 | 713108480 | 94272212 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 62: quant `f32,q4_0`, prompt `1df7c799c839` (32 tokens), gen 128, workers 4, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `1df7c799c8395f9fd3604a51adea5483ec700b5d5e757289259f788fa0699851`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g128-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 139.815455 | 57.746768 | 228.898708 / 232.658542 | 17.143958 / 22.329875 | 713108480 | 94272200 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 63: quant `f32,q4_0`, prompt `1df7c799c839` (32 tokens), gen 128, workers 8, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `1df7c799c8395f9fd3604a51adea5483ec700b5d5e757289259f788fa0699851`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p32-g128-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 165.711917 | 50.153449 | 193.139375 / 203.043 | 19.020583 / 23.1875 | 713108480 | 94272100 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 64: quant `f32,q4_0`, prompt `23b736595292` (1024 tokens), gen 32, workers 4, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `23b73659529284a52f20607c090ddb9c80db9075a9cc7ef41af2b3094d9ae755`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p1024-g32-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 82.78021 | 36.749444 | 12370.125916 / 14975.560875 | 27.148125 / 42.057625 | 713108480 | 94271060 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 65: quant `f32,q4_0`, prompt `69e4c9ac6566` (512 tokens), gen 32, workers 4, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `69e4c9ac656666b5550346afa2b07f3e94a851e050d2b594a5262ac8006231f1`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p512-g32-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 91.833846 | 43.109685 | 5575.305916 / 6168.605375 | 23.515291 / 34.178917 | 713108480 | 94271036 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 66: quant `f32,q4_0`, prompt `f0eee7003023` (128 tokens), gen 32, workers 1, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `f0eee700302362e3f69ac2733674208d02f815185e6e66d604118803abe48395`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g32-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 65.106148 | 32.576539 | 1966.035542 / 2009.573125 | 30.394666 / 32.040041 | 713108480 | 94270848 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 67: quant `f32,q4_0`, prompt `f0eee7003023` (128 tokens), gen 32, workers 2, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `f0eee700302362e3f69ac2733674208d02f815185e6e66d604118803abe48395`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g32-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 99.286485 | 47.577755 | 1289.216792 / 1322.020458 | 21.015208 / 22.312125 | 713108480 | 94271060 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 68: quant `f32,q4_0`, prompt `f0eee7003023` (128 tokens), gen 32, workers 4, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `f0eee700302362e3f69ac2733674208d02f815185e6e66d604118803abe48395`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g32-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 135.640763 | 58.244761 | 943.691875 / 1018.513916 | 17.186375 / 21.645667 | 713108480 | 94270948 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 69: quant `f32,q4_0`, prompt `f0eee7003023` (128 tokens), gen 32, workers 8, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `f0eee700302362e3f69ac2733674208d02f815185e6e66d604118803abe48395`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g32-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 151.327642 | 51.231205 | 845.875916 / 862.686917 | 19.190625 / 21.051208 | 713108480 | 94270948 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 70: quant `f32,q4_0`, prompt `f0eee7003023` (128 tokens), gen 128, workers 1, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `f0eee700302362e3f69ac2733674208d02f815185e6e66d604118803abe48395`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g128-w1-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 63.817132 | 32.160684 | 2005.746625 / 2038.653 | 31.309417 / 32.429 | 713108480 | 94272000 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 71: quant `f32,q4_0`, prompt `f0eee7003023` (128 tokens), gen 128, workers 2, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `f0eee700302362e3f69ac2733674208d02f815185e6e66d604118803abe48395`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g128-w2-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 99.194202 | 46.278076 | 1290.416375 / 1301.840958 | 21.470583 / 22.435667 | 713108480 | 94272212 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 72: quant `f32,q4_0`, prompt `f0eee7003023` (128 tokens), gen 128, workers 4, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `f0eee700302362e3f69ac2733674208d02f815185e6e66d604118803abe48395`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g128-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 133.517337 | 55.83081 | 958.702666 / 1004.936125 | 17.671792 / 22.069209 | 713108480 | 94272212 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 73: quant `f32,q4_0`, prompt `f0eee7003023` (128 tokens), gen 128, workers 8, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `f0eee700302362e3f69ac2733674208d02f815185e6e66d604118803abe48395`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g128-w8-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 129.527212 | 47.5185 | 988.242708 / 1097.605625 | 20.3255 / 28.424459 | 713108480 | 94272100 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

## Group 74: quant `f32,q4_0`, prompt `f0eee7003023` (128 tokens), gen 256, workers 4, ctx 2048

Model SHA-256 `c835c7830779bcfdfeaecd7eb9e8bc19dbd1ab1dfa603e536131ad19a29c9b01`, prompt SHA-256 `f0eee700302362e3f69ac2733674208d02f815185e6e66d604118803abe48395`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| other | benchmarks/results/host/2026-12-15/host-tinyllama-1.1b-q4_0-p128-g256-w4-c2048-aarch64.json | host-development (boot_env=macos-hosted, evidence=host-development) — NOT hardware | hosted-macos | aarch64-neon-dotprod-fp16 | 135.186158 | 55.59095 | 946.865375 / 1007.516 | 17.539917 / 34.510667 | 713108480 | 94273624 |

**Comparison status:** `N/A (missing android-hosted record)`
- decode speedup (bare metal / android): N/A
- prefill speedup (bare metal / android): N/A
- TTFT latency reduction `(android - bare metal) / android`: N/A
- decode latency reduction `(android - bare metal) / android`: N/A
- parity: `N/A` (N/A)

See `parity.md` for the parity detail and `prefill.svg`, `decode.svg`, `ttft.svg`, `memory.svg`, `sustained.svg` for charts.
