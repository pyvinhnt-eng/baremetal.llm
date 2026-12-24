# GPU session 9 (2026-12-23, Android, owner approved)

Tools at `cbc744da`; phone plugged in, awake; GPU at 670 MHz, 44.9 C at most in the kernel run. Raw
output in `evidence-gpu9/`. HARDWARE.

## Kernel variants (`gpu-variants.sh`)

The suite passed: every word right in the passed rows, apart from the NaN bits and denormals already
allowed. All sampled words of the timed runs right. G weight-tokens/s, GPU busy time, one weight
counted once; single runs.

| Loyal shapes (`ffn_down` / `ffn_gate`) | Before (`tq1_0`) | 2-bit, best | Kernel |
|---|---|---|---|
| 1 token | 37.7 / 41.0 | **56.8 / 64.4** | `gemv_t2r4s` |
| 4 tokens | 62.5 / 67.5 | **91.4 / 115** | `gemm_t2r2` |
| 16 tokens | 64.9 / 66.0 | **102 / 127** | `gemm_t2r2` |
| 64 tokens | 70.4 / 76.1 | **136 / 157** | `gemm_t2r4` / `gemm_t2r2` |

- `Q4_0`, TinyLlama shape: one token 10.3 to 20.4 (`q4r4s`), 64 tokens 40.0 to 64.6 (`q4r4`). The small
  SmolLM2 matrix gets slower for one token (16.1 to 8.1). CPU, whole model: about 40 for one token.
- `Q8_0`: four rows an invocation gain nothing or lose.
- `gemv_tq1_load`, which only loads, is as slow as the full kernel (38.6 / 37.8), and `gemv_q4_load` is
  close to its kernel (12.3 against 10.3): **loading limits these two, not the maths**. (`gemv_t2r4_load` is
  slower than the kernel it copies, so it says nothing; not explained.)

## Automatic sharing (`gpu-balance.sh`), Loyal's first 12 layers, `tq1_0` kernels

One run each, 23 decoded tokens, same tokens everywhere. Decode tok/s: CPU default 4.95, CPU fast cores
5.70, `--decode-backend auto` 7.26, share 45 7.25, share 55 6.95, balancing 7.28, balancing with a longer
worker spin 7.43. Session 8's gain repeats; balancing adds no more than the noise of single runs.
