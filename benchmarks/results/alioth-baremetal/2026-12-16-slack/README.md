# Trimming decode slack + chat overhead — 2026-12-16

Phone, SmolLM2-135M(-Instruct) q4_0, main on Prime core, pool cores 4-7.

**Fused single-token matvecs** (`inference-core::matvec_fused`): Q/K/V and
gate/up each run as one pool dispatch; tasks write their rows directly via
`run_chunked` (no staging copy). Dispatches per token 241 -> 151.

| | before (`probe-before.log`) | after (`probe-fused.log`) |
|--|--|--|
| perfprobe decode | 5.54 ms/token, 180.5 tok/s | 5.22 ms/token, 191.7 tok/s |
| fox infer (`smollm2-infer.log`) | 181.9 tok/s | **192.9 tok/s**, 64/64 = llama.cpp |

**Chat** (temperature 0.2, top-k 40, top-p 0.9): the sampler fully sorted
all 49,152 logits per token; now top-k is partitioned out and only k are
sorted (same total order, identical samples: same token hash for a fixed
seed). The screen console draws only appended characters of the current
row instead of redrawing the full 1080-px row per token.

| chat first turn decode | tok/s |
|--|--|
| before (`chat-before.log`) | 135.9 |
| + top-k partition (`chat-sampler.log`) | 176.7 |
| + incremental screen row (`chat-sampler-screen.log`) | **184.6** |

Later turns: ~173 at ~94 tokens of context, ~157 at ~161; a 256-token
reply ending at 435 averaged 141.5 (attention grows with context).
