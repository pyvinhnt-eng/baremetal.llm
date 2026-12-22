# Host baseline, 2026-12-20 (HOST TESTED, not a phone result)

Apple M5, 4 workers, context 1024, 64 generated tokens, 5 alternating repeats,
code at `b10aff9`, llama.cpp `5f5aa6d`. The later runs say `dirty` only because
the first result files already lay in the tree. Local paths were shortened.
llama.cpp uses its defaults (F16 KV cache, automatic flash attention, I8MM and
SME2 available); bmllm uses an F32 KV cache and SDOT. SM8250 has no I8MM or
SME2, so these ratios do not carry over to the POCO F3.

Median tok/s, bmllm / llama.cpp:

| Model | Prefill 32 | Prefill 512 | Decode after 32 | Decode after 512 |
|---|---|---|---|---|
| SmolLM2 135M Q4_0 | 1554 / 3147 | 1226 / 3041 | 640 / 671 (within spread) | 468 / 454 (within spread) |
| SmolLM2 135M Q8_0 | 1522 / 2628 | 1413 / 2867 | 464 / 452 | 374 / 341 |
| Qwen3.5 0.8B Q4_K_M | 402 / 536 | 384 / 553 | 111 / 117 | 105 / 113 |

`profiles/`: 5 s of macOS `sample` during repeated 512-token prefills; counts are
the top of the stack over 4 threads. SmolLM2 Q4_0: matmul about 37 %, worker
threads waiting about 26 %, per-token attention about 24 %, softmax 3 %.
Qwen3.5 Q4_K_M: Q4_K and Q6_K matmul about 65 %, waiting 11 %, DeltaNet 8 %.
