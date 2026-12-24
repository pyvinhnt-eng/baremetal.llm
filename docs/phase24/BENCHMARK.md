# Loyal 6GB speed against the patched llama.cpp

Evidence: HOST TESTED, 2026-12-22, Apple M5 (4 + 6 cores, 24 GB), macOS, on
AC power. Both engines ran the same GGUF on the CPU only (llama.cpp built
without Metal and BLAS), one at a time, alternating which went first. Prompt 32 tokens,
16 generated, three rounds. Raw runs:
`benchmarks/results/phase24-host/loyal-m5-vs-llamacpp.csv`. Script:
`tools/loyal/bench.sh`.

Median tokens per second:

| Threads | Prefill, ours | Prefill, llama.cpp | Decode, ours | Decode, llama.cpp |
|---:|---:|---:|---:|---:|
| 4 | 11.57 | 6.49 | 5.20 | 5.48 |
| 8 | 15.70 | 9.64 | 6.84 | 7.50 |
| 10 | 16.89 | 10.21 | 7.35 | 6.71 |

* **Prefill: 1.6 to 1.8 times faster** at each thread count. One pass over the
  weights serves several prompt tokens.
* **Decode: about equal.** Best medians are 7.35 (ours, 10 threads) and 7.50
  (llama.cpp, 8 threads), closer than the spread between rounds.

Limits: runs are short, and other programs were open. The third round was
slower for both, most of all llama.cpp at 10 threads (3.50 decode). llama-bench
does a warm-up run before measuring and ours did not. This is one Mac; it says
nothing about phones.
