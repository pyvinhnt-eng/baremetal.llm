# Qwen3.5 decode on the phone: sequential K-quant rows

POCO F3, Android, USB power, screen off, `taskset f0`, 4 threads, 64 generated
tokens, CPU only. No restart, nothing flashed. Order rotates each round
(`tri.sh`, `tri512.sh`). "Old" is the Phase 22 binary used in
`2026-12-20-android` (`147a2761…`), "new" is `36bd8d4` (`d8e5afbd…`),
llama.cpp is `5f5aa6d`. No warm-up run. Median of per-token times.

| Prompt | Rounds | Old | New | llama.cpp | New/old | New/llama.cpp |
|---|---|---:|---:|---:|---|---|
| 32 | 3 | 25.5 | 37.4 | 36.1 | 1.468 (1.462-1.470) | 1.037 (1.015-1.044) |
| 512 | 4 | 24.4 | 35.7 | 33.5 | 1.460 (1.440-1.462) | 1.061 (1.058-1.065) |

Decode in tok/s, Qwen3.5 0.8B Q4_K_M. Old and new generated the same tokens in
every round. Prefill at 512 tokens: old 128.6, new 132.4, llama.cpp 156.6 tok/s.

Profile (`simpleperf`, user cycles, 160 generated tokens, one run each; load
time is included in the totals, raw profiles not kept). Cycles per token:

| Kernel | Old | New | llama.cpp |
|---|---:|---:|---:|
| Q6_K matvec (output head) | 197 M | 101 M | 108 M |
| Q4_K matvec | 98 M | 70 M | 82 M |

SmolLM2 Q8_0 control (its kernels did not change; 2 x 3 runs each, raw output
not kept): decode old 130.0 and 128.7, new 126.6 and 128.0 tok/s.

## Bare metal (`bare-metal/`, PHYSICAL VERIFIED)

Owner-approved RAM-only boots, Q4_K_M, prompt 512, 64 generated, 1 warm-up and
3 measured runs per boot. Old is `90c054b`, new is `cdda4bb`; the only engine
difference is `neon.rs`. All completed boots generated the same tokens.

| Setting | Boot | Prefill tok/s | Decode tok/s | Peak C |
|---|---|---:|---:|---:|
| `cpufreq=5` (fixed) | old 1, old 2 | 71.0, 71.0 | 13.5, 13.5 | 49.6, 50.4 |
| `cpufreq=5` (fixed) | new 1, new 3 | 73.5, 73.5 | 22.6, 22.6 | 49.2, 51.9 |
| `cpufreq=5` (fixed) | new 2 | stopped | stopped | 50.4 |
| `cpufreq=10`, ramp | old 1 | 82.8 | 16.9 | 56.6 |
| `cpufreq=10`, ramp | new 1, new 2 | 80.5, 78.0 | 24.8, 22.5 | 57.4, 55.8 |

Decode is 1.67x at the fixed clock and 1.33x to 1.46x with the ramp. With the
ramp the clock still rises during the measured runs (old prefill 71.3, 82.8,
87.1 per run) and a faster build gets through them at lower clocks, so those
rows are not a fair kernel comparison; use the fixed clock for that.

New boot 2 ended with `RapidRise` (42.2 to 50.4 C, limit 8 C in 10 s) during
the warm-up run. Limits were not changed. Old boots came close (42.6 to 50.4 C
over a whole run). One stop in three new fixed-clock boots and none in the old
ones is too few to say whether the new kernels raise the risk.

### 10 minutes (`bare-metal/ten-minutes/`)

Same arguments as the old version's run in `../2026-12-20-sustained`
(`cpufreq=10`, ramp, soak 600 s); one full run each. New image built from `9ff8dfc`.

| | Old | New |
|---|---:|---:|
| Result | PASS | PASS |
| Mean decode tok/s (over iterations) | 16.4 | 26.5 |
| Last minute, tok/s | 16.1 | 24.7 |
| Peak C | 65.1 | 65.5 |
| Throttle steps | 8 | 16 |
| Output mismatches | 0 | 0 |

The new version stepped the clock down once more, in minute 9, and lost about
9 % of its settled speed. A first attempt (`s600n-km-cut180s.log`) was
cut at 164 s because the capture limit was left at its 180 s default
(`ALIOTH_RUN_CAPTURE_S`); it had no thermal stop or mismatch and is not a result.

NOT TESTED: 30 minutes with the new kernels, Q5_K (its matvec still uses four-row groups).
