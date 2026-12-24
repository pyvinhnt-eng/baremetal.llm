# LD1 loads in the TQ1_0 kernels: Loyal 27B (Phase 25C)

HARDWARE VERIFIED, **one run each**, POCO F3, 2026-12-22 evening.

Loyal 27B, quanliew28/p25-combined at d9d059e, `bmllm.cpufreq=10 bmllm.memclk=2092 bmllm.governor=on`,
10 prompt tokens, 16 output tokens. All 16 tokens equal the previous governor run.

| | Phase 24 (ramp) | Governor, byte loads | Governor, LD1 |
|---|---:|---:|---:|
| Prefill tok/s | 0.683 | 0.87 | **3.16** |
| Decode tok/s | 0.513 (7 steps) | 0.57 (15 steps) | **0.92** (15 steps) |
| Model load s | 80.1 | 98.9 | **80.4** (governor Loading phase) |
| Start / peak C | 45.7 / 53.5 | 45.7 / 61 | 50.8 / 61 |

One brake, no stop. This prompt is short; long prompts and long replies are not measured.

Kernel probe at db4a2c3 (TQ1_0 kernels as in d9d059e), pool of four cores, 8192 rows, GMAC/s:

| Tokens | byte loads | `inter4` | `inter2` | `tiled4x4` |
|---:|---:|---:|---:|---:|
| 1 | 18.93 | 34.95 | 36.64 | 26.61 |
| 4 | 30.83 | 66.44 | 82.85 | 79.35 |
| 8 | 30.51 | 65.19 | 81.74 | 105.62 |
| 16 | 30.69 | 66.38 | 83.28 | 134.49 |

**The probe ended with FAIL: "stopped by time or thermal guard"** before the last 32-token pool cases: it ran
out of its own time or heat allowance. Every core case that ran reported `same=true`; the pool cases do not print
a comparison. `inter2` beats the `inter4` in use at 1 to 4 tokens.
