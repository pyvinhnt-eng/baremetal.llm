# Qwen3.5 0.8B Q4_K_M after F3, against llama.cpp at the phone's instruction set (HOST TESTED)

Settings as in `../2026-12-20-a77-isa`; no worker agent was running (load 2.5 to
3.6). Prefill 0.99x (32 tokens) and 0.92x (512); before F3 it was 0.74x and
0.64x. Decode 0.94x to 0.95x; decode code did not change, the earlier 0.80x to
0.83x came from a busier machine. An earlier run of this comparison, made while
a worker was busy, was discarded for noise (prefill 512 ranged 322 to 516).
Not a phone result.
