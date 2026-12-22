# Phase 21 POCO F3 window, 2026-12-19

Owner-approved window. RAM-only `fastboot boot`, UFS read-only, nothing flashed.
Device serial left out. Source: commit 6a38b40 (strict verify 25/25).
Evidence class: PHYSICAL VERIFIED for the items below and nothing else.

## Bare metal (`*.log`, image hashes in `images.sha256`)

One boot each, 8 cores up, 64 greedy tokens for "Once upon a time" (4 prompt
tokens, so prefill rates are short-prompt figures). Models come from the DSU
disk installed on 2026-12-16, SHA-256 verified on load. Every boot: INFER PASS,
0 throttle events, and the phone returned to Android by itself.

| Model | Repack | Prefill tok/s | Decode tok/s | Load | Hottest |
|---|---|---|---|---|---|
| SmolLM2-135M-Instruct Q4_0 | on | 603.59 | 219.86 | 1706 ms, 43.4 MiB/s | 52.7 C |
| SmolLM2-135M-Instruct Q4_0 | off | 471.41 | 205.48 | 1697 ms, 43.6 MiB/s | 57.0 C |
| Qwen3.5-0.8B Q4_0 | on | 129.09 | 37.23 | 10153 ms, 42.0 MiB/s | 63.6 C |
| Qwen3.5-0.8B Q4_0 | off | 91.72 | 33.96 | 10147 ms, 42.0 MiB/s | 64.7 C |

Tokens are identical with repack on and off. Qwen3.5 equals the hosted engine on
all 64 tokens; both first differ from llama.cpp at token 14, the near-tie
already recorded in `docs/phase19/qwen35-forward.md`.
Covers checklist item H20-03. H20-01 asks for 3 boots per model; there are 2.

## Android, native CPU (`android/cpu-ab.log`, `android/pab.py`)

Paired alternating runs, 4 workers on the big cores or 1 on core 6, 33 tokens.
Tokens identical in every comparison.

* Q8_0x4 repack (SmolLM2 Q8_0): prefill 1.265x and decode 2.099x at 1 worker;
  prefill 1.169x and decode 1.015x at 4 workers (first 4-worker run was printed
  on the console only: 642.3 -> 749.0 and 132.2 -> 133.3 tok/s).
* G2 GEMM: prefill 1.03-1.04x on SmolLM2 and Qwen3.5 Q4_0, decode unchanged.
* Chunk 16 instead of 64 at 4 workers, both against the no-G2 build: 0.894x
  (chunk 64: 1.033x) on SmolLM2 and 0.946x (chunk 64: 1.030x) on Qwen3.5.
* Qwen3.5 Q4_K_M, 4 workers: prefill 113.6, decode 25.3 tok/s (Q4_0: 179.1
  and 45.8).

## Android, OpenUnifiedNPU adapter (`android/ounpu-*.log`, rev 361cc52)

SmolLM2-135M Q8_0, zero fallbacks, projections executed by the named backend.

| Backend | Tests | Prefill tok/s | Decode tok/s |
|---|---|---|---|
| native (plain Q8_0, 1 worker) | - | 218.4 | 58.2 |
| OUNPU cpu | 7/7 PASS | 36.7 | 26.0 |
| OUNPU vulkan | 6/7, 1 FAIL | 5.8-5.9 | 5.1-5.2 |

The Vulkan FAIL: maximum logit difference from the f32 oracle is
1.449584961e-4, above the 1.43e-4 limit, which was measured on the OUNPU CPU
backend. The limit is unchanged. Top-1 agreement is 94/96, as on the CPU.
