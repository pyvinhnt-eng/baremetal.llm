# GPU session 8 (2026-12-23, Android, owner approved)

`kgsl-run shapes --max-clock`; phone on battery, awake. Raw output in `evidence-gpu8/`. HARDWARE.

**There was no lost GPU speed.** `kgsl-run bench` counts a multiply and an add per weight; session 5
compared its figures with CPU rates that count each weight once, so the GPU looked twice as fast as
it is. Real rates in G weight-tokens/s, from the GPU's counter at 670 MHz:

| | GPU | CPU, Android |
|---|---|---|
| `TQ1_0`, one token | 33 to 45 by shape (40 for the large ones) | 34 (12-layer Loyal, per layer) |
| `TQ1_0`, 16 to 64 tokens | 64 to 79 | 138 (12-layer Loyal, whole prefill) |

One factor at a time on `ffn_down`, 64 tokens (base 70.1): same buffer 70.2, uncached activations
70.1, no split 64.1, 1 or 8 dispatches per IB 69.8 / 70.3, 64 KiB or 1 MiB alignment 72.6 / 72.2,
cached weights 72.0, 32 tokens 78.6. None matters by more than about 12%; single repeats of 2 to 5
passes, so differences of a few percent are not established. 1 against 8 dispatches per submission
changes the wall rate from 56 to 67.

The first run (`shapes-bad-inputs.txt`) had random block sums in its inputs, which the kernels
subtract; its outputs were rightly reported wrong. Fixed in the tool, all outputs right since.

## CPU and GPU sharing each matrix: the first gain from the GPU

`bmllm run --gpu-share` at `8c5eaedd`, Loyal's first 12 layers, phone plugged in, awake. Decode of 24
tokens, three alternating rounds (`tools/phase26/gpu-ab.sh`, `evidence-gpu8/ab/`), same tokens in
all 18 runs. "Fast cores": `taskset f0` with 4 workers.

| Decode, tok/s | Median | Min to max | Against CPU default |
|---|---|---|---|
| CPU, default | 4.95 | 4.94 to 5.07 | |
| CPU, fast cores | 5.77 | 5.76 to 5.78 | +17% |
| GPU 50%, default | 6.70 | 6.61 to 6.96 | +35% |
| **GPU 50%, fast cores** | **7.35** | 7.26 to 7.41 | **+48%** (+27% against CPU on fast cores) |
| GPU 60%, fast cores | 6.86 | 6.81 to 6.96 | +39% |
| GPU 60%, 3 workers | 6.09 | 5.95 to 6.10 | +23% |

Not measured: all 64 layers (does not fit beside Android), long runs and their heat, energy. The
output head runs once per token whatever the depth, so the full model's gain will differ.

Single runs of 65 prompt and 7 written tokens (`evidence-gpu8/loyal/`, noisy for decode): prefill
CPU 27.9, GPU 40% 27.6, 50% 21.6 and 25.5, 60% 20.7, all GPU 13.6 tok/s, so **prefill gains nothing**
at these shares. Never spinning (`--gpu-spin 0`) is worse for both.
