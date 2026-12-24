# GPU session 11 (2026-12-23, Android, owner approved)

Tools at `591e9292`. Raw output in `evidence-gpu11/`. HARDWARE.

## Shares (`gpu-t2.sh`), Loyal's first 12 of 64 layers

65 prompt and 24 decoded tokens, `t2` layout, `gemm_t2r4t4sw_tex` for batches. Medians of three rounds
(two for the last line: the sweep ended before its last run; the reason was not kept, and nothing points to
a wrong result). One `--gpu-check` run compared 28,949,184 words: all equal. Tokens equal in every run.

| Prefill / decode share, loads | Prefill, tok/s | Decode, tok/s |
|---|---|---|
| CPU, fast cores | 32.21 | 5.67 |
| 50 / 50, texel | 52.09 | 6.87 |
| 55 / 60, texel | 55.90 | 7.49 |
| 60 / 60, texel | **56.16** (+74 %) | 7.49 |
| 60 / 65, texel | 55.89 | 7.71 |
| 65 / 65, texel | 52.44 | 7.67 |
| 60 / 60, global loads (two runs) | 40.22, 40.57 | **7.99, 8.04** (+41 %) |

Texel loads win in batches; for one token beside the CPU global loads win, although alone the two are
equal: the CPU finishes later beside texel loads (idle 392 against 148 ms). The likely reason is
memory traffic; not measured. So the default is now `--gpu-loads texel-batches` with 60 % in both phases.
That combination itself has not run on the phone yet. Equal shares also let the CPU's copy be dropped.

## What limits one token (`gpu-limit.sh`)

| | G weight-tokens/s | GB/s of weights |
|---|---|---|
| `ffn_down` / `ffn_gate`, weights in 18 KB / 5 KB | 250 / 321 | 66 / 85 |
| whole matrix | 55.7 / 65.2 | 14.8 / 17.3 |

A streaming kernel over 64 MB reads 34 to 37 GB/s with 1024 fibers and 20 to 21 with 16384. So memory
access limits one token, not arithmetic, and the access pattern matters. Single runs.

## Heat (`gpu-soak.sh`, `gpu-heat-clock.sh`)

- 5 minutes each, decode tok/s: CPU 5.35, then 4.5 from the second window on; shared (texel loads, 50 / 60) 5.99,
  then 5.06. The gain falls to about 12 %. Hottest: GPU 56.2 C, CPU 84.1 C (CPU run); 55.4 and 68.6 C (shared).
- The new default (`texel-batches`, 60 / 60) right after, on a warm phone, three rounds, medians: prefill 48.86
  against 25.34, decode 6.73 against 4.54; the first CPU run, still cooler, gave 32.34 and 5.38. Same tokens.
- The phone lowers its own limits when warm: CPU 4 to 1478 MHz, CPU 7 to 1402 MHz, GPU to 587 MHz.
- The GPU was at 305 MHz in most soak samples, below that 587 MHz limit. **Cause (found afterwards, SOURCE
  VERIFIED): our own CLI.** `Gpu::report()` gave up the clock request, and `--soak` starts after that report.
  The samples agree: the clock falls when the first run ends, while the phone's limit is still 670 MHz.
  So the shared rows of the 5-minute soak (5.06 tok/s, about 12 %) are the GPU at the governor's clock,
  not a heat limit. Fixed in `ff033e59`; repeated in session 12: 39 %.

## Access patterns for one token (`gpu-limit.sh`, `evidence-gpu11/pattern/`)

Medians of three repeats, 670 MHz, every row checked, G weight-tokens/s:

| Kernel | `ffn_down` | `ffn_gate` |
|---|---|---|
| `gemv_t2r4s_tex_dp2`, first / last | 53.5 / 54.9 | 63.9 / 62.1 |
| `gemv_t2r4p16_tex_dp2`, `p32` (fewer workgroups at once) | 45.6, 38.3 | 62.0, 43.5 |
| **`gemv_t2r4g_tex_dp2`** (a workgroup reads runs of 16 blocks) | **99.2** | **94.0** |
| `gemv_t2r4gp_tex_dp2` (both) | 40.5 | 37.6 |

So the length of the consecutive reads was the limit; the number of workgroups alone was not. The kernel
uses the same layout and gives the same words, and is now the one-token kernel of `--gpu-loads texel`.
