# Qwen3.5-0.8B Q4_0 on Android: baremetal.llm vs llama.cpp (POCO F3, 2026-12-17)

Physical device, Android userspace (`adb shell`), not bare metal. The
`bmllm` JSON records say `evidence=host-development` because the hosted CLI
labels every run that way; the runs themselves are on the phone
(`boot_env` hosted-android, device Xiaomi M2012K11AG).

## Setup

* Model: `qwen3.5-0.8b-q4_0.gguf`, SHA-256
  `c538dee0f2f34c2beaa765001d9a385ab20d47f9ac0841c6740312c72270e1e3`
  (same file on host and phone, checked with `sha256sum`).
* llama.cpp: pinned tree `tools/models/.cache/llama.cpp` at `5f5aa6d`, NDK
  28.2 cross-build, `GGML_CPU_ARM_ARCH=armv8.2-a+dotprod+fp16`, OpenMP off,
  `llama-bench -p 32 -n 64 -r 3` (binary sha256 `19ce956a…`). llama-bench
  uses its default CPU repack of Q4_0.
* baremetal.llm: `bmllm bench --prompt-tokens 32 --gen 64 --ctx 2048
  --reps 3 --warmup 1 --backend aarch64` (phase19 at 8f04acb, binary sha256
  `a14d7c67…`).
* Both pinned to the big cores (`taskset f0`), threads/workers 1 and 4, 45 s
  cool-down between runs, alternating order; on AC power, 100 % battery,
  `thermal_zone0` 33.7–34.5 °C at each start. Default Android governor.
* Workloads differ in prompt content (llama-bench uses random tokens, bmllm
  the benchmark corpus); both are 32-token prefill + 64 decoded tokens, so the
  throughput comparison is fair, token parity is not part of this record
  (Qwen token parity vs llama.cpp is in `tests/vectors/qwen3.5-0.8b-q4_0.json`
  ).

## Results (`console.txt`, JSON records in this directory)

| engine | threads | prefill tok/s | decode tok/s |
|---|---|---|---|
| llama.cpp | 1 | 69.5 | 24.7 |
| baremetal.llm | 1 | 42.8 | 12.8 |
| llama.cpp | 4 | 214.4 | 46.2 |
| baremetal.llm | 4 | 69.0 | 33.7 |

Before this session's changes (same phone, same day, first run):
baremetal.llm prefill 12.0 / 33.1 tok/s and decode 11.9 / 31.5 tok/s (1 / 4
workers); llama.cpp 63.6 / 212.0 prefill, 20.9 / 44.7 decode.

## What changed and what is left

* 5183307 batched Qwen prefill (projections batched over 16-token chunks,
  logits only for the last prompt token): prefill 3.6x (1 worker), 2.1x (4).
  Bit-identical to token-by-token decoding.
* 8f04acb cheaper Q4_0 unpack + scale load in the SDOT matvec: decode ~5 %,
  bit-identical.
* simpleperf on the phone: 93 % of decode time is `matvec_q4_0_sdot`, IPC
  ~2.6, so decode is instruction-bound. llama.cpp's lead (1.9x at 1 thread,
  1.4x at 4) comes from repacking Q4_0 into a 4-row interleaved layout
  (lane-indexed SDOT, no horizontal adds, one vector scale load). The
  equivalent change here is a load-time repack of owned Q4_0 weights; not
  done yet.
* Prefill still trails, most at 4 workers (69 vs 214 tok/s). Our batched
  path uses the tiled Q4_0 matmul (weights reused across the 16-token tile,
  same per-row numerics as decode) but runs the conv/DeltaNet/attention
  steps sequentially on one core, and 1 -> 4 workers only gives 1.6x; the
  serial share has not been profiled yet.
