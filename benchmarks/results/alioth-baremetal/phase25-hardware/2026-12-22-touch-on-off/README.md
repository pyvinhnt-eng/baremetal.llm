# Qwen3.5 0.8B touch chat with touch on and off (2026-12-22)

HARDWARE VERIFIED at 309f3be, three 64-token replies per image, 75 s apart, driven over serial.

| Reply | Off | On |
|---|---:|---:|
| 1 | 22.6 | 20.1 |
| 2 | 19.2 | 19.3 |
| 3 | 18.8 | 19.1 |

Decode tok/s. Replies 2 and 3 have the same start temperature, brake time and rows; reply 1 does not (the brake engaged 1 s earlier with touch on). The brake engaged in all six, so this run alone cannot resolve 2%.

## The same with `bmllm.cpufreq=5`

| Reply | Off | On | On against off |
|---|---:|---:|---:|
| 1 | 19.86 | 19.96 | +0.5% |
| 2 | 18.96 | 19.03 | +0.3% |
| 3 | 18.89 | 18.91 | +0.1% |

Start temperatures within 0.4 C and the same rows in every reply. **Touch costs no measurable decode speed (limit 2%): pass.** The brake engaged in all six replies here too, at row 5 and 50 to 51 C, because a cool chip rises 8 C within 2 s.
