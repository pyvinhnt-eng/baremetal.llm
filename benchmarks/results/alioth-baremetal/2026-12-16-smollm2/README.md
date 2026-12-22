# SmolLM2-135M q4_0 bare-metal on the POCO F3 — 2026-12-16

Prompt "The quick brown fox jumps over the lazy dog." (`bmllm.prompt=fox`),
64 tokens greedy; image built with `BMLLM_MODEL_PATH=models/smollm2-135m-q4_0.gguf`
(72.7 MB boot image), 8 workers, `bmllm.cpufreq=max`.

**Parity:** prompt + all 64 generated tokens identical to the llama.cpp
vector `tests/vectors/smollm2-135m-q4_0.json`
(`tools/check-token-parity.py`), on the phone (`smol.log`, `smol-l3.log`)
and in QEMU (`qemu-smollm2.log`).

| run | prefill | decode | note |
|--|--|--|--|
| bare metal, 8 workers, CPU max | 95.1 tok/s (10 tok, 105 ms) | 45.65 tok/s | `smol.log` |
| + L3 1324 -> 1612 MHz | 93.7 tok/s | 45.32 tok/s | `smol-l3.log`, no gain |
| Android, 4 workers (phase15-ab after-r1, p32 g128) | ~382 tok/s (32 tok, 83.8 ms) | ~125 tok/s (~8 ms/token) | different prompt length/context |

Bare metal is ~3x slower than Android here. Not explained by L3 clock
(raised, no change) nor by bandwidth alone (prefill is also ~4x slower).
Working hypothesis, not yet tested: the coordinator (core 0, which also does
all serial work and a share of each matmul) is a Silver Cortex-A55, while
Android's scheduler runs the main thread on an A77. DDR is still at its
ABL/default vote (no RPMh bandwidth votes bare-metal).
