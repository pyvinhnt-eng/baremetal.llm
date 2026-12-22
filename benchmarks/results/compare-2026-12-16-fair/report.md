# baremetal.llm benchmark report — SmolLM2-135M q4_0, p32 g128 ctx8192: Android vs bare metal (POCO F3, 2026-12-16)

> **Evidence levels are mandatory context.** `host-development` and `emulated` (QEMU/Android emulator) results are **NOT hardware measurements** and are never used to claim hardware speedups. Speedups and latency reductions are only computed for pairs of `physical-device` records: android-hosted vs physical bare-metal. Missing values are printed as `N/A`; nothing is inferred.

## Primary comparison: Android physical device vs physical bare metal

| group | android files | bare-metal files | prefill tok/s (A / B) | decode tok/s (A / B) | TTFT ms (A / B) | decode ms/tok (A / B) | speedup decode | speedup prefill | latency reduction TTFT / decode | parity |
|---|---|---|---|---|---|---|---|---|---|---|
| #0 f32,q4_0/p32g128w1c8192 | benchmarks/results/android/2026-12-16-fair/android-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json | benchmarks/results/alioth-baremetal/2026-12-16-fair/baremetal-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json | 229.182326 / 151.489337 | 75.211231 / 78.808525 | 139.701146 / 211.307916 | 13.222032 / 12.579063 | 1.0478x | 0.6610x | -51.26% / 4.86% | match |
| #1 f32,q4_0/p32g128w4c8192 | benchmarks/results/android/2026-12-16-fair/android-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json | benchmarks/results/alioth-baremetal/2026-12-16-fair/baremetal-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json | 566.98529 / 431.249893 | 183.942925 / 196.459648 | 56.513334 / 74.274323 | 5.335625 / 5.097344 | 1.0680x | 0.7606x | -31.43% / 4.47% | match |

## Cross-platform token parity (functional only; not a hardware comparison)

Greedy token ids from the first measured run are compared across records sharing model/prompt/gen/sampler. Matching tokens across host, QEMU and Android emulator are functional determinism evidence only and never hardware performance claims. Details: `parity.md`.

| group | model | quant | prompt tokens | gen | records (evidence/platform) | first divergence index | status |
|---|---|---|---|---|---|---|---|
| #0 | 49c84fe2890d | f32,q4_0 | 32 | 128 | physical-device/android-hosted (Xiaomi M2012K11AG); physical-device/physical-bare-metal (xiaomi-alioth) | none | match |

## Inputs

- `benchmarks/results/android/2026-12-16-fair/android-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json` — device `Xiaomi M2012K11AG`, boot_env `android-hosted`, evidence: **physical-device (android-hosted)**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/android/2026-12-16-fair/android-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json` — device `Xiaomi M2012K11AG`, boot_env `android-hosted`, evidence: **physical-device (android-hosted)**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/alioth-baremetal/2026-12-16-fair/baremetal-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json` — device `xiaomi-alioth`, boot_env `physical-bare-metal`, evidence: **physical-device (physical-bare-metal)**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/alioth-baremetal/2026-12-16-fair/baremetal-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json` — device `xiaomi-alioth`, boot_env `physical-bare-metal`, evidence: **physical-device (physical-bare-metal)**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`

## Refused comparisons

None.

## Group 0: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 128, workers 1, ctx 8192

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| android | benchmarks/results/android/2026-12-16-fair/android-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json | physical-device (android-hosted) | Xiaomi M2012K11AG | aarch64-neon-dotprod-fp16 | 229.182326 | 75.211231 | 139.701146 / 139.981875 | 13.222032 / 14.330938 | 454288640 | 378902120 |
| bare metal | benchmarks/results/alioth-baremetal/2026-12-16-fair/baremetal-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json | physical-device (physical-bare-metal) | xiaomi-alioth | aarch64-neon-dotprod-fp16 | 151.489337 | 78.808525 | 211.307916 / 211.393125 | 12.579063 / 13.52073 | 454288640 | 378897920 |

**Comparison status:** `ok`
- decode speedup (bare metal / android): 1.0478x
- prefill speedup (bare metal / android): 0.6610x
- TTFT latency reduction `(android - bare metal) / android`: -51.26%
- decode latency reduction `(android - bare metal) / android`: 4.86%
- parity: `match` (identical token sequences)

## Group 1: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 128, workers 4, ctx 8192

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| android | benchmarks/results/android/2026-12-16-fair/android-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json | physical-device (android-hosted) | Xiaomi M2012K11AG | aarch64-neon-dotprod-fp16 | 566.98529 | 183.942925 | 56.513334 / 66.871875 | 5.335625 / 6.369948 | 454288640 | 378902120 |
| bare metal | benchmarks/results/alioth-baremetal/2026-12-16-fair/baremetal-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json | physical-device (physical-bare-metal) | xiaomi-alioth | aarch64-neon-dotprod-fp16 | 431.249893 | 196.459648 | 74.274323 / 74.309531 | 5.097344 / 5.404427 | 454288640 | 378897920 |

**Comparison status:** `ok`
- decode speedup (bare metal / android): 1.0680x
- prefill speedup (bare metal / android): 0.7606x
- TTFT latency reduction `(android - bare metal) / android`: -31.43%
- decode latency reduction `(android - bare metal) / android`: 4.47%
- parity: `match` (identical token sequences)

See `parity.md` for the parity detail and `prefill.svg`, `decode.svg`, `ttft.svg`, `memory.svg`, `sustained.svg` for charts.
