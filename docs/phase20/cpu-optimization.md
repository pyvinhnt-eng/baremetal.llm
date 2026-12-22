# Phase 20B — Q4_0 CPU performance (B1–B4)

Evidence class for every number here: **HOST TESTED** (Apple M5, 4 performance
+ 6 efficiency cores, macOS, `bmllm` hosted CLI, 4 workers) unless marked
otherwise. POCO F3 (Kryo 585) numbers are **PENDING**: no device window was
approved in Phase 20 (checklist item H20-03).

## 1. What changed

| Step | Commit(s) | Change | Output |
|---|---|---|---|
| B1 | 3c0159a | Interleaved 4-row `Q4_0x4` layout and SDOT kernels (`crates/compute`, aarch64) | Bit-identical to Q4_0 per row (unit tests) |
| B2 | 6ee822c, kernel wiring | Load-time, in-place repack of eligible Q4_0 matrices (hosted on by default, `--no-repack`; kernel on with DotProd, `bmllm.repack=off`) | Token ids identical with/without repack |
| B3 | 2065cf1 | Pooled matmul/matvec row ranges aligned to 4-row groups (removed the per-row gather fallback that made repacked prefill ~11% slower) | Identical |
| B3 | f7f943c | Qwen3.5 prefill attention: (token, head) pairs on the worker pool | Identical (6/6 runs, 600/2400 tokens) |
| B3 | 4009bb1 | Qwen3.5 prefill DeltaNet: head groups on the pool, token order kept per head | Identical (7/7 runs, 600/2400 tokens) |
| E1 | X steps 2a–7 | All Llama/Granite/Qwen3.5 ops dispatched through prebuilt exec-graph plans | Byte-identical full-vocab logits (F32/F16/Q8 KV) |

Repack facts (Qwen3.5 0.8B Q4_0): 159 tensors, 434,442,240 bytes, 97 ms, in
place (`docs/phase20/q4_0x4-repack.md`). QEMU (EMULATED): SmolLM2 211 tensors,
75,644,928 bytes, 610 ms.

Causal ordering and prefill-vs-incremental semantics are unchanged: the
parallel splits are over independent heads or (token, head) pairs whose
inputs are already final, and every change was checked for identical token
ids before merging.

## 2. Wave-4 regression gate (graph dispatch vs pre-graph)

Pre-wave-4 `b0baf18` vs wave-4 `3e025e4`, same binary flags, 8 alternating
runs each, 120-token prompt, 128 generated, 4 workers, greedy
(`bmllm run ... --print-token-ids`; script, raw logs and llama-bench output in
`benchmarks/results/host/phase20-wave4-gate/`, host load ~4.2 from other
projects).

| Model | pre prefill | wave 4 prefill | pre decode | wave 4 decode |
|---|---|---|---|---|
| SmolLM2-135M Q4_0 (median tok/s) | 2225 | 2215 | 634 | 634 |
| Qwen3.5-0.8B Q4_0 (median tok/s) | 448 | 457 | 141.9 | 141.9 |

Token ids: 16/16 runs identical per model. No regression on the host CPU.

Under QEMU (EMULATED) the execution graph is **not** slower. An
instruction-counted run (`-icount shift=0`, guest clock = executed guest
instructions, independent of host load) of the Qwen3.5 infer stage executes
0.4% fewer guest instructions with 1 vCPU and 5.9% fewer in decode with
4 vCPUs on the final tree than on the pre-wave-4 tree
(`benchmarks/results/emulated/phase20-qemu/icount/`). An earlier wall-clock
A/B had suggested +6.5% / +19.5% per layer call; that was host-load noise
(all four of those runs, pre-wave-4 included, also missed the time budget).
The QEMU Qwen3.5 stage fails only when the host gives TCG too little CPU:
the run needs ~24.5 G guest instructions inside the 30 s wall-clock
no-sensor budget.

## 3. B4 — comparison with llama.cpp (apples to apples, host)

llama.cpp pinned at `5f5aa6d` (the same commit used for the parity
vectors), built CPU-only: `-DGGML_BLAS=OFF -DGGML_METAL=OFF
-DGGML_ACCELERATE=OFF -DGGML_NATIVE=ON`, Release. Command:
`llama-bench -m <model> -p 128 -n 128 -t 4 -r 5`. bmllm numbers are the
wave-4 medians above (120-token prompt, 128 generated, 4 workers), same
models, same Q4_0 files, same session.

| Model | bmllm prefill | llama.cpp pp128 | ratio | bmllm decode | llama.cpp tg128 | ratio |
|---|---|---|---|---|---|---|
| SmolLM2-135M Q4_0 | 2215 | 3695 ± 35 | 0.60 | 634 | 776 ± 7 | 0.82 |
| Qwen3.5-0.8B Q4_0 | 457 | 788 ± 5 | 0.58 | 141.9 | 148.4 ± 1.3 | 0.96 |

Differences that remain in the workload: llama-bench's pp128 uses 128 prompt
tokens vs our 120, and llama-bench measures prefill and decode in separate
runs while `bmllm run` measures both in one session. Neither explains a 40%
prefill gap.

Reading: decode is close to llama.cpp (96% on Qwen3.5, 82% on SmolLM2, where
per-token overhead weighs more on a 135M model). Prefill is the remaining
gap (~0.6x on both). The Phase-18 POCO F3 Android numbers in the mission
(69.0 vs 214.4 tok/s 4-worker prefill, 33.7 vs 46.2 decode) are history, not
re-measured; the phone A/B is PENDING.

Not done in Phase 20 (candidates for the prefill gap): a GEMM-style Q4_0x4
prefill kernel that keeps several token rows in registers (llama.cpp's
repacked `gemm` path); quantizing activations once per tile instead of per
row group; larger prefill tiles for small models.

## 4. Defaults

Repack stays **on** (hosted, kernel with DotProd): decode faster or equal,
prefill no longer slower after 2065cf1, ids identical. Nothing slower is
enabled by default. MTP (G1) stays **off**: it is slower on this host
(`docs/phase20/mtp.md`).
