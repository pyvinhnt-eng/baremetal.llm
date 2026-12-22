# Sustained runs on the phone, bare metal (PHYSICAL VERIFIED)

Qwen3.5 0.8B Q4_K_M, Phase 22 image `90c054b`, `bmllm.ramp=on`, temperature
limits unchanged, owner-approved session of 2026-12-20. One run per length.

| Length | Result | Decode tok/s: best, at the end | Peak C | Wrong outputs |
|---|---|---|---:|---:|
| 1 min | PASS | 17.8, 17.8 | 62 | 0 |
| 10 min | PASS | 17.8, 16.1 | 65 | 0 |
| 30 min | PASS | 16.1, 14.3 | 65 | 0 |

The existing guard lowered the clocks by 8 steps once in the 10- and 30-minute
runs (`throttle_events=1`). No run was stopped. The 30-minute run started warmer
(hottest sensor 47.3 C, against 43.4 and 43.8 C). One run each, so run-to-run
variation is NOT TESTED; energy is NOT TESTED.
