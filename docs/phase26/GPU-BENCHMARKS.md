# GPU benchmarks: the reduced matrix

Best measured setting against the CPU on its fast cores. tok/s, medians; same tokens in every row.

| Model | Where | Prompt tokens | Prompt: CPU / with GPU | Writing: CPU / with GPU | Rounds |
|---|---|---|---|---|---|
| Loyal, 64 layers, `TQ1_0` | bare metal | 10 | 3.54 / **5.41** | 1.03 / **2.36** | 1 |
| Loyal, 12 layers | Android | 65 | 32.2 / **56.2** | 5.64 / **8.57** | 3 |
| Qwen3.5 0.8B `Q4_0`, 33 % | Android | 126 | **155** / 141 | **41.3** / 24.6 | 5 |
| | | 252 | 137 / 140 | **40.6** / 24.6 | 5 |
| | | 504 | 131 / 127 | **39.1** / 21.7 | 5 |
| | | 1008 | 116 / 115 | **35.9** / 19.5 | 5 |
| Qwen3.5 0.8B `Q4_K_M` | Android | 126 to 1008 | 122 to 148 / no kernel | 32.7 to 36.8 / no kernel | 2 |
| TinyLlama 1.1B `Q4_0`, 33 % | Android | short | **110** / 99 | **43.2** / 25.3 | 3 |
| SmolLM2 135M `Q4_0`, 33 % | Android | short | **717** / 581 | **242** / 85 | 3 |

Sources: [LOYAL-GPU](LOYAL-GPU.md), sessions [10](GPU-SESSION-10.md), [12](GPU-SESSION-12.md), [13](GPU-SESSION-13.md).
Android and bare-metal rows are not comparable with each other. Bold: the faster, where the gap is over 5 %.

**Warm**, after three minutes: Loyal, 12 layers, 4.56 on the CPU and 6.32 shared, still falling (one run each).

## Left out of the brief's matrix
- SmolLM2 `Q8_0` with the GPU: correct on bare metal, no timing against the CPU.
- 32 tokens and 256 written tokens as separate sizes; Loyal with longer prompts.
- One column per optimisation (B to F): the steps are in the session pages; residency and fusion were not built.
- OpenUnifiedNPU and llama.cpp beside this build: llama.cpp's GPU was at most equal to its CPU
  ([session 2](GPU-SESSION-2.md)); not repeated.
- Energy per token: never measured.
