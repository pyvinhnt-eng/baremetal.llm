# GPU session 1 (2026-12-23, Android, owner approved)

POCO F3, chip `0x06050002`, kernel 4.19.325, tool commit `41bccf58`, sha256
`a00813b8...`. Raw output in `evidence-gpu1/`. GPU 31 to 34 C. No GPU fault or
reset was seen in the kernel log.

## Correctness (HARDWARE)

- `memwrite`, `noop`, integer and float kernels: no wrong word. The A650 flushes
  denormals to zero and returns the default NaN; ordinary finite data is bit exact.
- `dot_*_i32` and all six plain (`_i32`) `Q4_0`, `Q8_0` and `TQ1_0` matrix kernels: bit
  exact with the scalar backend.
- `dot_ss_dp2`, `dot_us_dp2`: exact, 380 of 380 each.
- **`gemv_q4_0_dp2`: wrong, 67 of 67 words.** The suite and the bench stop there, so the
  other `_dp2` matrix kernels and the wrap-around rows did not run. Cause unknown.
  A step-by-step host model of the listing gives the reference, and none of these
  reproduce the wrong words: swapped halves, wrong signs, stale or dropped operands
  or accumulator, a 16-bit accumulator, unmasked nibbles, a wrong bias sum common
  to all rows.

## Speed (HARDWARE, short bursts)

Android moves the GPU clock between 305 and 670 MHz. The first run was not at a
known clock. In the second run the clock, read as root about every 100 ms, was
670 MHz for most of the bench, but was not matched to each kernel, and the reader
itself loads a CPU core. Best of 5, G weight-tokens/s:

| Kernel | Run 1 | Run 2 |
|---|---|---|
| `gemv_q4_0_i32` | 7.3 | 12.9 |
| `gemm_q4_0_i32` (16 tokens) | 19.0 | 46.0 |
| `gemv_q8_0_i32` | 9.5 | 13.7 |
| `gemm_q8_0_i32` | 23.3 | 41.6 |
| `gemv_tq1_0_i32` | 13.9 | 29.6 |
| `gemm_tq1_0_i32` | 16.4 | 33.9 |

CPU whole-model figures as weights times tok/s (approximate): SmolLM2 `Q4_0` decode
18; Loyal 27B `TQ1_0` decode 26 (0.97 tok/s), prefill 74 (2.73 tok/s). These include
everything else a model does, so the kernel-only GPU figures are flattered.

## Reading

The plain kernels do not justify bare-metal GPU work: slower than the CPU for
`Q4_0` decode, about equal for ternary decode, slower for ternary prefill. The
question stays open only because of `dp2acc`, which is wrong today, and because the
clock was not controlled.

The issue ceilings in GPU-KERNELS.md assumed 384 operations per cycle. Run 2 of
`gemm_q4_0_i32` (46) is above its ceiling (32), so that assumption is too low.

OpenUnifiedNPU measured the same phone through Vulkan (2026-12-18): `Q8_0` about 12.7
(one row of activations) and 46 (128) G weights/s, whole-layer decode slower than its
CPU path, and wrong `dp2acc` results under Mesa Turnip 26.3.1. The independent
`dp2acc` failure makes our packets an unlikely cause.
