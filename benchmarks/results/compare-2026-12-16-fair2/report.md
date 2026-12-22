# baremetal.llm benchmark report — SmolLM2-135M q4_0, p32 g128 ctx8192: Android vs bare metal after the scale-vector fix (POCO F3, 2026-12-16)

> **Evidence levels are mandatory context.** `host-development` and `emulated` (QEMU/Android emulator) results are **NOT hardware measurements** and are never used to claim hardware speedups. Speedups and latency reductions are only computed for pairs of `physical-device` records: android-hosted vs physical bare-metal. Missing values are printed as `N/A`; nothing is inferred.

## Primary comparison: Android physical device vs physical bare metal

| group | android files | bare-metal files | prefill tok/s (A / B) | decode tok/s (A / B) | TTFT ms (A / B) | decode ms/tok (A / B) | speedup decode | speedup prefill | latency reduction TTFT / decode | parity |
|---|---|---|---|---|---|---|---|---|---|---|
| #0 f32,q4_0/p32g128w1c8192 | benchmarks/results/android/2026-12-16-fair2/android-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json | benchmarks/results/alioth-baremetal/2026-12-16-fair2/baremetal-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json | 231.016612 / 266.97907 | 74.810197 / 85.121907 | 138.600937 / 119.930469 | 13.268438 / 11.641615 | 1.1378x | 1.1557x | 13.47% / 12.26% | match |
| #1 f32,q4_0/p32g128w4c8192 | benchmarks/results/android/2026-12-16-fair2/android-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json | benchmarks/results/alioth-baremetal/2026-12-16-fair2/baremetal-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json | 574.146046 / 664.581197 | 192.17485 / 200.193035 | 55.818646 / 48.224739 | 5.176354 / 4.980365 | 1.0417x | 1.1575x | 13.60% / 3.79% | match |

## Cross-platform token parity (functional only; not a hardware comparison)

Greedy token ids from the first measured run are compared across records sharing model/prompt/gen/sampler. Matching tokens across host, QEMU and Android emulator are functional determinism evidence only and never hardware performance claims. Details: `parity.md`.

| group | model | quant | prompt tokens | gen | records (evidence/platform) | first divergence index | status |
|---|---|---|---|---|---|---|---|
| #0 | 49c84fe2890d | f32,q4_0 | 32 | 128 | physical-device/android-hosted (Xiaomi M2012K11AG); physical-device/physical-bare-metal (xiaomi-alioth) | none | match |

## Inputs

- `benchmarks/results/android/2026-12-16-fair2/android-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json` — device `Xiaomi M2012K11AG`, boot_env `android-hosted`, evidence: **physical-device (android-hosted)**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/android/2026-12-16-fair2/android-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json` — device `Xiaomi M2012K11AG`, boot_env `android-hosted`, evidence: **physical-device (android-hosted)**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/alioth-baremetal/2026-12-16-fair2/baremetal-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json` — device `xiaomi-alioth`, boot_env `physical-bare-metal`, evidence: **physical-device (physical-bare-metal)**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`
- `benchmarks/results/alioth-baremetal/2026-12-16-fair2/baremetal-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json` — device `xiaomi-alioth`, boot_env `physical-bare-metal`, evidence: **physical-device (physical-bare-metal)**, backend `aarch64-neon-dotprod-fp16`, model `49c84fe2890d`, quant `f32,q4_0`, failure `none`

## Refused comparisons

None.

## Group 0: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 128, workers 1, ctx 8192

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| android | benchmarks/results/android/2026-12-16-fair2/android-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json | physical-device (android-hosted) | Xiaomi M2012K11AG | aarch64-neon-dotprod-fp16 | 231.016612 | 74.810197 | 138.600937 / 143.370625 | 13.268438 / 14.304739 | 454288640 | 378902120 |
| bare metal | benchmarks/results/alioth-baremetal/2026-12-16-fair2/baremetal-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json | physical-device (physical-bare-metal) | xiaomi-alioth | aarch64-neon-dotprod-fp16 | 266.97907 | 85.121907 | 119.930469 / 120.070521 | 11.641615 / 12.62875 | 454288640 | 378897920 |

**Comparison status:** `ok`
- decode speedup (bare metal / android): 1.1378x
- prefill speedup (bare metal / android): 1.1557x
- TTFT latency reduction `(android - bare metal) / android`: 13.47%
- decode latency reduction `(android - bare metal) / android`: 12.26%
- parity: `match` (identical token sequences)

## Group 1: quant `f32,q4_0`, prompt `8c5e287a6c30` (32 tokens), gen 128, workers 4, ctx 8192

Model SHA-256 `49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1`, prompt SHA-256 `8c5e287a6c30a612f95d5094b7702fda1745cca155f36ddec9bdcd7dc45cfcb3`.

| platform | files | evidence | device | backend | prefill tok/s | decode tok/s | TTFT ms (median / p95) | decode ms/tok (median / p95) | engine memory B (weights+KV+scratch) | peak engine alloc B |
|---|---|---|---|---|---|---|---|---|---|---|
| android | benchmarks/results/android/2026-12-16-fair2/android-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json | physical-device (android-hosted) | Xiaomi M2012K11AG | aarch64-neon-dotprod-fp16 | 574.146046 | 192.17485 | 55.818646 / 56.465312 | 5.176354 / 5.875834 | 454288640 | 378902120 |
| bare metal | benchmarks/results/alioth-baremetal/2026-12-16-fair2/baremetal-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json | physical-device (physical-bare-metal) | xiaomi-alioth | aarch64-neon-dotprod-fp16 | 664.581197 | 200.193035 | 48.224739 / 48.25849 | 4.980365 / 5.321562 | 454288640 | 378897920 |

**Comparison status:** `ok`
- decode speedup (bare metal / android): 1.0417x
- prefill speedup (bare metal / android): 1.1575x
- TTFT latency reduction `(android - bare metal) / android`: 13.60%
- decode latency reduction `(android - bare metal) / android`: 3.79%
- parity: `match` (identical token sequences)

See `parity.md` for the parity detail and `prefill.svg`, `decode.svg`, `ttft.svg`, `memory.svg`, `sustained.svg` for charts.
