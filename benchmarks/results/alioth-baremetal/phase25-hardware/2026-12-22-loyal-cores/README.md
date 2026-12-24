# Loyal 27B with and without the Cortex-A55 cores (2026-12-22)

HARDWARE VERIFIED on the owner's POCO F3 at 028cf85, order f0, ff, ff, f0, `bmllm.cpufreq=3` (614/1056/1190 MHz, no heat brake in any run), 10 prompt tokens, 24 generated.

| `bmllm.pool` | Cores | Prefill tok/s | Decode tok/s | Decode time, 23 steps |
|---|---|---:|---:|---:|
| `f0` (default) | 3 Gold, 1 Prime | 2.35, 2.35 | 0.74, 0.74 | 31.01, 31.01 s |
| `ff` | all 8 | 1.99, 1.99 | 0.77, 0.77 | 29.85, 29.80 s |

The A55 cores make decode 4% faster and prefill 15% slower. Tokens are the same in all four runs. Not tested: the normal clock limit, where the extra heat may cost more, and Qwen3.5 (SmolLM2 was slower with them on 2026-12-16, `../../2026-12-16-cores`).
