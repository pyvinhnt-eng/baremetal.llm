# bmllm against llama.cpp limited to the POCO F3's instruction set (HOST TESTED)

Same llama.cpp commit (`5f5aa6d`) built with
`-march=armv8.2-a+dotprod+fp16`: no I8MM, SVE or SME (see `system_info`).
Apple M5, 4 workers, context 1024, 64 generated tokens, 5 alternating repeats;
one worker agent was active (load 4 to 5), so spreads are wide. Not a phone
result: the Mac's cores, caches and memory differ. Table: `ratios.txt`.

Result: prefill is still 0.54x to 0.74x of llama.cpp, so instructions the phone
lacks do NOT explain the gap. Decode is 1.09x to 1.15x on SmolLM2 and about
0.8x on Qwen3.5 Q4_K_M.

`profiles/` (top of stack, 4 threads, SmolLM2 Q4_0, 512-token prefill):
llama.cpp spends about 55 % in its Q4_0 4x4 GEMM, 23 % in attention and about
8 % in the graph thread loop and barriers. bmllm spends 41 % in matmul, 17 % in
attention and 30 % waiting. `bmllm bench`, Android and the kernel use 16-token
chunks; only the hosted command line uses 64.
