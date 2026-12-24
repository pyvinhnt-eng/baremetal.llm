# Tiled TQ1_0 kernel on the phone (Phase 25C)

HARDWARE VERIFIED, one run each, POCO F3, 2026-12-22, branch quanliew28/p25-loyal-speed at 1414492.

Kernel probe (`bmllm.mode=tq1probe`, PASS, all outputs identical), pool of four cores, 8192 rows, GMAC/s:

| Tokens | Before | Tiled |
|---:|---:|---:|
| 1 | 18.92 | 11.79 (not used) |
| 4 | 30.23 | 26.49 (not used) |
| 8 | 30.26 | 31.72 |
| 16 | 30.31 | 34.55 |

Loyal 27B, same arguments, prompt (10 tokens) and 8 output tokens as `phase24-hardware/2026-12-22`; tokens identical:

| | Before | Tiled |
|---|---:|---:|
| Prefill tok/s | 0.683 | 0.740 |
| Decode tok/s | 0.513 | 0.476 |
| Start / peak | 45.7 / 53.5 C | 49.2 / 55.0 C |
| Clocks at the end (gold / prime) | 1478 / 1632 MHz | 1382 / 1516 MHz |

**Not a like-for-like clock comparison:** the second run started 3.5 C warmer and the ramp ended one row
lower (about 7% less clock), which is about the size of the decode loss. The decode code path did not change.
