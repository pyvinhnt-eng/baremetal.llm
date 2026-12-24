# GPU session 13 (2026-12-23, Android, owner approved): Qwen3.5 0.8B by prompt length

ANDROID HARDWARE VERIFIED. `bmllm` built at `9cf84d11`. Phone on battery, screen on, CPU on its fast cores, GPU clock
request held. 32 tokens written after each prompt. The script ran on the phone by itself
(`evidence-gpu13/matrix.sh`), 76 runs in 8 minutes, order reversed every other round. All runs of a model and length
gave the same tokens; none fell back to the CPU; the phone was awake before and after each.
An earlier `--gpu-check` run compared 18,990,400 words: all equal (its output was not kept as a file).

## Prompt speed, tok/s: median (smallest to largest)
| Prompt | CPU | 20 % on the GPU | 33 % | 100 % (2 runs) | `Q4_K_M`, CPU (2 runs) |
|---|---|---|---|---|---|
| 126 | **155** (138 to 176) | 134 (129 to 167) | 141 (139 to 153) | 49 | 125 |
| 252 | 137 (118 to 176) | 132 (131 to 165) | **140** (137 to 142) | 50 | 148 |
| 504 | **131** (113 to 167) | 125 (123 to 155) | 127 (111 to 145) | 50 | 144 |
| 1008 | **116** (107 to 147) | 112 (95 to 139) | 115 (99 to 126) | 47 | 122 |

Five rounds for the first three columns. The two `Q4_K_M` rounds were the coolest, so do not compare that column
with the `Q4_0` medians.

## Writing speed, tok/s, medians
| Prompt | CPU | 20 % at prefill, CPU after | 33 % in both phases | 100 % at prefill, CPU after | `Q4_K_M`, CPU |
|---|---|---|---|---|---|
| 126 | **41.3** | 30.4 | 24.6 | 35.0 | 36.8 |
| 252 | **40.6** | 30.1 | 24.6 | 35.1 | 36.4 |
| 504 | **39.1** | 29.1 | 21.7 | 34.0 | 35.9 |
| 1008 | **35.9** | 27.0 | 19.5 | 29.8 | 32.7 |

## Reading it
- **There is no prompt length from which the GPU pays.** Cool (round 1) the CPU wins at every length by 5 to 25 %.
- **Heat narrows it.** The battery went from 31.5 to 39.7 C. The CPU lost up to a third of its prompt speed, the
  33 % share less. In the same round, 33 % beat the CPU in 6 of 20 pairs and 20 % in 2 of 20, by at most 16 %.
- **Writing always loses** (0 of 40 pairs), even when the GPU is only used for the prompt. Likely cause (INFERRED):
  with `--gpu` the CPU's faster `Q4_0x4` form is not made, so its own part runs slower too.
- `Q4_K_M`: the GPU takes nothing, as there are no `Q4_K` or `Q6_K` kernels. The program says so.

Not measured: clocks during the runs, other shares, a run at constant heat.
