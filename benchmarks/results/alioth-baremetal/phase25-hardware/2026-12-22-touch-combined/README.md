# Touch improvements with the thermal governor (Phase 25)

HARDWARE VERIFIED on a POCO F3, 2026-12-22, owner tapping, Qwen3.5 0.8B Q4_K_M, one session per version.

| | run0: old touch, governor | run1: new touch (5e27a95) | run2: fixes (5f99c22) |
|---|---:|---:|---:|
| Time to first token, ms | 338 to 1226 | 2299 to 2879 | **379 and 489** |
| Slowest tap to redraw, ms | 1854 | 9681 | **496** |
| Touches lost / read errors | not counted | 0 / 0 | 0 / 0 |
| Longest touch read, us | not counted | 217 | 181 |
| Stop delay, ms | not tested | not tested | **114** (one press) |

Owner: two-thumb typing works (run1); System page, Config taps, start of answers, Stop and page changes all
work (run2). No heat stop in any run. The cause of run1's slow start was not found; the prompt step size went
back to 32 tokens. Not done yet: Stop with Loyal 27B, and speed with touch on against off.
The run2 log ends during the third answer.
