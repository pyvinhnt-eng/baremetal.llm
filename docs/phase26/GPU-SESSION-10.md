# GPU session 10 (2026-12-23, Android, owner approved)

`bmllm` at `1f112774`; kernel run at `2c1e932f`. Phone plugged in; GPU at 670 MHz, 52.7 C at most in the
kernel run. Raw output in `evidence-gpu10/`. HARDWARE. Medians, tok/s; every run gave the CPU's tokens.

## Loyal, first 12 of 64 layers (`gpu-t2.sh`, 3 rounds, 65 prompt and 24 decoded tokens)

| | Prefill | Decode |
|---|---|---|
| CPU, fast cores | 32.37 | 5.64 |
| auto, `tq1` | 32.30 (CPU) | 7.09 |
| `t2`, GPU takes 50 % | **47.45** (+47 %) | 7.35 (+30 %) |
| `t2`, GPU takes 60 % | 40.58 (+25 %) | **8.00** (+42 %) |

First prefill gain. The best share differs by phase. Resident memory falls from 2036 MB (CPU) to 1753 MB
at 50 % (GPU weights, 606 MB, may not be counted in it).

## Small `Q4_0` models (`gpu-q4.sh`, 3 rounds, CPU on fast cores)

| | CPU prefill / decode | GPU 33 % | GPU 60 % prefill, 33 % decode |
|---|---|---|---|
| SmolLM2 135M | 717 / 242 | 581 / 85 | 540 / 83 |
| TinyLlama 1.1B | 110 / 43.2 | 99 / 25.3 | 55 / 25.2 |

The CPU stays the choice for both.

## CPU cores (`cpu-affinity.sh`, 5 rounds, 48 decoded tokens)

| | Default prefill / decode | `--affinity fast` |
|---|---|---|
| SmolLM2 | 571 / 194 | 716 / 232 (+25 % / +20 %) |
| TinyLlama | 115 / 34.5 | 110 / 42.9 (-4 % / +24 %) |

Short runs: a long run with heat is not measured.

## Weights through a texel buffer (`isam`)

Suite passed, all sampled words right, no GPU fault. G weight-tokens/s, GPU busy, median of three,
`ffn_down` / `ffn_gate`:

| Loyal | Global loads | Texel buffer |
|---|---|---|
| `gemm_t2r4`, 64 tokens | 136 / 146 | **170 / 176** |
| `gemm_t2r2`, 64 tokens | 125 / 158 | 125 / 174 |
| `gemv_t2r4s`, 1 token | 58.4 / 64.5 | 61.9 / 64.8 (min 58.9) |

`Q4_0`, TinyLlama shape, one token: 21.9 to 25.6; still below the CPU's 40.

## Four rows by four tokens (`82588fba`, `evidence-gpu10/variants-t4/`)

Suite passed, all sampled words right, 46.1 C at most. `gemm_t2r4t4sw_tex` (four rows and four tokens an
invocation, activations through shared memory, 128-wide groups, texel weights) is the best batch kernel.
G weight-tokens/s, GPU busy, medians, `ffn_down` / `ffn_gate`:

| Tokens | `gemm_tq1_0` | `gemm_t2r4_tex` | `gemm_t2r4t4sw_tex` |
|---|---|---|---|
| 4 | 64.8 / 67.6 | 109.8 / 97.6 | 99.8 / 199.9 |
| 16 | 65.3 / 66.6 | 99.6 / 134.3 | 163.4 / 232.8 |
| 64 | 70.2 / 76.0 | 170.9 / 176.9 | **221.0 / 227.6** |

One token: 128-wide groups (`gemv_t2r4sw_tex`, 60.0 / 65.7) are within noise of `gemv_t2r4s_tex`
(62.8 / 63.3). Decode is still limited there.
