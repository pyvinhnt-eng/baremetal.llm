# GPU session 6 (2026-12-23, Android, owner approved)

`bmllm run --gpu-all` at commit `f7fca58`; phone plugged in, screen on. Raw output in
`evidence-gpu6/`. First whole models on the A650 (HARDWARE).

- **Same tokens as the CPU** for SmolLM2 135M and TinyLlama 1.1B `Q4_0`. `--gpu-check` compared
  2,103,936 output words with the CPU: no difference. No fallback, no error.
- **Slow, as a whole** (tok/s, decode): SmolLM2 182 CPU, 11.6 GPU; TinyLlama 38.1 CPU, 3.1 GPU.
  `Q4_0` was expected to lose, but not by this much.

| Run | Prefill + decode | Inside submissions | Outside | Submissions | Outside, per submission |
|---|---|---|---|---|---|
| SmolLM2, max clock | 2863 ms | 961 ms | 1902 ms | 3872 | 0.49 ms |
| TinyLlama, max clock | 5693 ms | 2990 ms | 2703 ms | 1424 | 1.9 ms |

About half to two thirds of the time is outside the GPU. **Likely cause (INFERRED):** outputs are
read one word at a time from a write-combined, that is uncached, mapping. Next: cached,
I/O-coherent buffers for activations and outputs (`KGSL_MEMFLAGS_IOCOHERENT` with
`KGSL_CACHEMODE_WRITEBACK`, as Mesa's KGSL code uses).
