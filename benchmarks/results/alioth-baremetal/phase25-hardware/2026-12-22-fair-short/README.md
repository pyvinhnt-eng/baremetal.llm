# Qwen3.5-0.8B Q4_K_M: bare metal, our Android build, llama.cpp (2026-12-22)

HARDWARE VERIFIED on the owner's POCO F3. Same model file, four fast cores (`f0`), CPU held at 614/1056/1190 MHz on all three, 3 measured runs per row (Android: two rounds, order swapped). Bare metal and our Android build: 028cf85; llama.cpp: 5f5aa6d. No heat brake or throttle on bare metal.

Prefill, tok/s:

| Prompt | Bare metal | Our Android build | llama.cpp |
|---:|---:|---:|---:|
| 32 | 68.8 | 70.3, 70.0 | 75.6, 75.6 |
| 128 | 67.6 | 74.2, 74.1 | 78.7, 78.4 |
| 512 | 62.1 | 69.9, 69.8 | 77.3, 77.4 |
| 2048 | 45.0 | 53.8, 54.9 | 72.4, 72.8 |

Decode after that prompt, tok/s (median token):

| Prompt | Bare metal | Our Android build |
|---:|---:|---:|
| 32 | 20.5 | 21.3, 21.6 |
| 128 | 20.2 | 21.5, 21.5 |
| 512 | 19.0 | 20.6, 20.5 |
| 2048 | 15.3 | 17.2, 17.4 |

llama.cpp decode: 24.3 to 25.0 tok/s. `llama-bench` measures it from an empty context, so it compares only with the 32-token row, not with the longer ones.

Prompt tokens, generated tokens and model hash are identical between bare metal and our Android build at every length.

**Not equal in this test: the memory system.** Bare metal ran the shared L3 cache at 614 MHz (it follows the CPU row). Android chooses its own L3 and DDR clocks, which were not recorded. Its device tree asks for up to 1017 MHz of L3 at these CPU clocks. Whether that explains the gap is tested separately with `bmllm.l3`.
