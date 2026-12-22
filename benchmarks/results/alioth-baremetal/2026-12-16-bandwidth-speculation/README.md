# Memory bandwidth vs Android; is speculative decoding worth it? — 2026-12-16

## Bandwidth

`tools/android-membw.c` (NDK, NEON 128-byte streaming reads over 256 MB,
threads pinned with `sched_setaffinity`, best of 20 runs) on Android vs
the bare-metal `perfprobe` read loop (u64 sums over the 77.6 MB model):

| | 1 Prime core | 4 A77 cores | 8 cores |
|--|--|--|--|
| Android (bw_hwmon governor) | 21.2 GB/s | 23.6-25.2 GB/s | 22.0 GB/s |
| bare metal | 15.6 GB/s | 20.4 GB/s | 19.6 GB/s |

Android's `soc:qcom,cpu-llcc-ddr-bw` vote is capped at 6881 (max_freq,
~1804 MHz DDR) on this firmware; writing a higher min_freq had no effect
(restored). Different read loops, so the ~15-25% gap is approximate.
Decode is near its memory floor (3.8 of ~5.2 ms/token), so an RPMh
DDR/LLCC vote driver could gain at most ~10-15%: parked.

## Batched forward cost (`probe-batch.log`)

One pass over c tokens at position ~64 (last-token logits only):

| c | pass ms | x single-token decode |
|--|--|--|
| 1 | 5.19 | 1.00 |
| 2 | 7.70 | 1.48 |
| 3 | 10.30 | 1.98 |
| 4 | 12.06 | 2.32 |
| 5 | 14.27 | 2.75 |
| 8 | 21.46 | 4.13 |

The q4_0 kernels are compute-bound, so a batch saves little: speculating
3 tokens needs ~80% acceptance for ~1.25x, before the extra per-position
output-head cost verification needs. Not built; faster batched matmul
kernels would have to come first.
