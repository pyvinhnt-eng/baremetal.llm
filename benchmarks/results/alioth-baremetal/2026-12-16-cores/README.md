# Closing the bare-metal vs Android gap — 2026-12-16

Follow-up to `../2026-12-16-perfprobe/`. Phone, max clocks, `perfprobe`
decode of SmolLM2-135M q4_0 (64 tokens).

| run | change | ms/token | decode tok/s |
|--|--|--|--|
| before | main on core 0 (A55), 8-core pool | 20.47 | 48.9 |
| a | bare-metal pool implements `run_chunked` (attention was serial on core 0) | 16.51 | 60.6 |
| b | + main program on Prime core 7 (`bmllm.main=prime`) | 14.26 | 70.1 |
| c | + pool = Gold/Prime only (`bmllm.pool=f0`, 4 workers) | **11.48** | **87.1** |
| d | b with 16 tasks/worker (finer split, all 8 cores) | 14.24 | 70.3 |
| e | c with 16 tasks/worker | 11.90 | 84.0 |

(d/e: finer tasks do not rescue the A55s; reverted to 4 tasks/worker.)
`c` is now the default when `bmllm.smp=on`.

With the new default (`smollm2-infer.log`, `stories15M-infer.log`,
`chat-greedy.log`):

| workload | before | now |
|--|--|--|
| SmolLM2 fox prompt | prefill 95 / decode 45.7 | prefill 164.9 / decode **87.3**, 64/64 tokens = llama.cpp |
| stories15M | prefill ~1206 / decode ~330 | prefill 1907 / decode **622** |
| chat decode at ~365 tokens context | 17.8 | **69.8** |

Android (same engine, 4 workers, phase15-ab, different prompt length):
~125 tok/s decode. Remaining gap ~1.4x; the four A77 workers are now busy
~92% of each step (probe-c), so the rest is matmul throughput on those
cores (and possibly DDR/L3 clock votes Android makes and we do not).
