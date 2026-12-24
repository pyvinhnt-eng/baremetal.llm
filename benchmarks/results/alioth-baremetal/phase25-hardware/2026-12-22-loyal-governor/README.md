# Loyal 27B with the thermal governor and the tiled kernel (Phase 25B, 25C)

HARDWARE VERIFIED, **one run**, POCO F3, 2026-12-22, quanliew28/p25-combined at 33027dc.
`bmllm.cpufreq=10 bmllm.memclk=2092 bmllm.governor=on`, 10 prompt tokens, 16 output tokens.
The first 8 output tokens equal the earlier runs.

| | Ramp, old kernel | Ramp, tiled | Governor, tiled |
|---|---:|---:|---:|
| Prefill tok/s | 0.683 | 0.740 | **0.87** |
| Decode tok/s | 0.513 (7 steps) | 0.476 (7 steps) | **0.57** (15 steps) |
| Start / peak | 45.7 / 53.5 C | 49.2 / 55.0 C | 45.7 / 61 C |
| Model load | 80.1 s | 81.2 s | 98.9 s |

One brake, no stop. The temperature was still rising slowly at the end (60.1 C, Warning state), so a longer
answer will probably settle at a lower clock. The slower load is unexplained; the governor's idle row cap
during loading is the first thing to check. The output lengths differ, so decode is not a strict comparison.
