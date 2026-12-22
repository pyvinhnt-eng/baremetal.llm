# F3: K-quant prefill kernels, coordinator runs (HOST TESTED)

Qwen3.5 0.8B Q4_K_M, 4 workers, context 1024, 8 alternating pairs. `A` before,
`B` after both kernels; files version-prompt-workers-round. Not a phone result.

| Prompt | Prefill tok/s before | after | paired ratio (range) | faster |
|---|---:|---:|---|---|
| 512 | 396.1 | 488.6 | 1.258 (1.099-1.323) | 8/8 |
| 32 | 414.7 | 535.3 | 1.287 (1.091-1.415) | 8/8 |

Decode 0.996 at both lengths (range 0.878-1.046): unchanged within noise.
