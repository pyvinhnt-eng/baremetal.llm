# bmllm with interleaved weights against llama.cpp at the phone's instruction set (HOST TESTED)

`BMLLM_BENCH_REPACK=1` (new `bmllm bench --repack`) loads Q4_0/Q8_0 weights the
way the Android app and the bare-metal kernel do by default. Earlier Phase 22
tables used plain weights and so understated SmolLM2 prefill. Includes F2c.
Other settings as in `../2026-12-20-a77-isa`. Generated tokens equal those of
plain weights. Not a phone result. Q4_K_M has no interleaved layout.

Prefill against llama.cpp: Q4_0 0.75x (32 tokens), 0.65x (512); Q8_0 0.79x,
0.72x. Decode 1.07x to 1.14x. Part of the earlier gap was the benchmark's
layout; a gap of 21 % to 35 % remains.
