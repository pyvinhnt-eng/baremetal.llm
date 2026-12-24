# GPU session 5 (2026-12-23, Android, owner approved)

Tool commit `f5a2fd45`, sha256 `4e81c3f7...`; phone plugged in, screen on. Raw output in
`evidence-gpu5/`. Every sampled output right. GPU at most 40.3 C.

`bench --max-clock` holds 670 MHz (132 of 132 samples; without it 122 of 147 were 305 MHz).
The context needs `KGSL_CONTEXT_PWR_CONSTRAINT`. Median of 20 runs, G operations/s (HARDWARE):

> **Corrected in session 8.** `bench` counts a multiply and an add per weight, so these GPU figures
> are **twice** the weight-tokens/s; the CPU column is in weight-tokens/s. This page first compared
> them directly. Halve the GPU columns to compare.

| Kernel | Normal clock | `--max-clock` | CPU, whole model (approximate) |
|---|---|---|---|
| `gemv_tq1_0_dp2` | 27.4 | **55.9** | 26 (Loyal decode) |
| `gemm_tq1_0_dp2`, 16 tokens | 57.6 | **136.6** | 74 (Loyal prefill) |
| `gemv_tq1_0_i32` | 13.3 | 28.8 | |
| `gemm_tq1_0_i32` | 16.4 | 37.5 | |
| `gemv_q4_0_dp2` / `_i32` | 3.8 / 3.9 | 11.7 / 12.6 | 18 (SmolLM2 decode) |
| `gemm_q4_0_dp2` / `_i32` | 15.8 / 15.5 | 47.8 / 44.5 | |
| `gemv_q8_0_dp2` / `_i32` | 4.7 / 4.5 | 13.9 / 13.4 | |
| `gemm_q8_0_dp2` / `_i32` | 15.6 / 14.9 | 46.4 / 43.4 | |

An empty submission takes 310 us (median, max clock). The CPU column includes everything a model
does, the GPU columns only the matrix kernel, in bursts of seconds. In the same unit the ternary
kernels do 28 against the CPU's 26 for one token and 68 against 74 or more for a batch: about equal,
not twice as fast as first written here. Sustained heat is not measured.
