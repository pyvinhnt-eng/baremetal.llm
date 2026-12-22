# Phase 20 C1: Qwen3.5 Q4_0 numerical differences vs llama.cpp

Question (from Phase 19): F16 matches llama.cpp to < 1e-4 (187/187 tokens of
the thinking vector), but Q4_0 top logits differ by up to 0.65 and two
near-ties flip under teacher forcing. Is there a genuine numerical error in
the Q4_0 path, and where does the divergence start?

## Method (HOST TESTED, macOS arm64, 2026-12-18)

* Reference: pinned llama.cpp 5f5aa6d, CPU only (`n_gpu_layers = 0`; the
  build has Metal off, Accelerate BLAS on, which is not used for these
  shapes), 1 thread, F32 KV, flash attention off.
  `tools/models/ref_layers.cpp` evaluates a prompt and dumps named graph
  tensors (`attn_norm-N`, `linear_attn_qkvz-N`, `beta_alpha-N`,
  `final_output-N`, `attn_residual-N`, `l_out-N`, `result_norm`) as raw f32.
* Ours: `#[cfg(test)]` trace points in `qwen35::forward_batch` with the same
  names (compiled out of every non-test build), written by the ignored test
  `qwen35::trace_dump::dump_layers` (`BMLLM_TRACE_MODEL`, `BMLLM_TRACE_IDS`,
  `BMLLM_TRACE_OUT`, optional `BMLLM_TRACE_NEON=1`).
* Prompt: the 17-token thinking header for "What is 2+3?" (ids
  `248045,846,198,3710,369,220,17,10,18,30,248046,198,248045,74455,198,248068,198`),
  model `qwen3.5-0.8b-q4_0.gguf` (sha256 c538dee0…). All matmul weights in
  this file are Q4_0 (norms, conv, `ssm_a`, `dt` are F32).
* Build/run:
  ```
  clang++ -std=c++17 -O2 -I $L/include -I $L/ggml/include tools/models/ref_layers.cpp \
    -L $L/build/bin -lllama -lggml -lggml-base -lggml-cpu -Wl,-rpath,$L/build/bin -o ref_layers
  ref_layers --model M --prompt P [--ubatch 1] --out ref.bin attn_norm linear_attn_qkvz ...
  BMLLM_TRACE_MODEL=M BMLLM_TRACE_IDS=... BMLLM_TRACE_OUT=ours.bin \
    cargo test --release -p inference-core --lib qwen35::trace_dump -- --ignored
  ```

## Findings

1. **llama.cpp is batch-invariant here**: the dumps with `--ubatch 1` and
   with one 17-token batch are bit-identical for every traced tensor.
2. **The first difference is `attn_norm-0`** (RMSNorm of the embeddings):
   max 8.1e-6 absolute (1.3e-6 relative). ggml sums the squares sequentially
   in double (`ggml_float`) and rounds the mean to float; our scalar backend
   sums in f32, our NEON backend with f32 FMAs in two lanes.
3. **Q8_0 activation quantization amplifies last-bit differences.** For the
   last token `attn_norm-0` is bit-identical and `linear_attn_qkvz-0` agrees
   to 1.9e-6; for other tokens a 1-ulp input difference flips one Q8 step
   (about amax/127 ≈ 0.05) and the projection differs by up to 5.7e-3
   (1.8e-4 relative). The difference then grows through the 24 layers (and
   recurrent state) to max 0.94 at `result_norm` (relative 4.6e-2).
4. **Matching ggml's RMSNorm exactly does not close the gap.** With an f64
   sequential sum (experiment, not committed) `attn_norm-0` matched to 1 ulp
   (exact for the last token), yet `result_norm` still differed by 0.88: the
   remaining 1-ulp differences elsewhere (expf, DeltaNet recurrence order,
   attention) are amplified the same way.
5. **Control: our own two backends diverge by the same amount.** Our scalar
   and NEON backends differ only in float summation order (their Q4_0×Q8_0
   dot products are bit-identical: `linear_attn_qkvz-0` difference 0). Their
   `result_norm` differs by **0.87**; ours vs llama.cpp is 0.88 (scalar) and
   1.17 (NEON).

## Conclusion

No genuine numerical error was found in the Q4_0 path: every operation
agrees to float rounding before quantization, and the end-to-end gap is the
intrinsic sensitivity of Q4_0-weight/Q8_0-activation inference to last-bit
differences (discontinuous activation rounding, amplified through 24 layers),
the same size as the gap between two of our own valid backends. F16 has no
activation quantization step, which is why it matches to < 1e-4.

Consequences:

* The Q4_0 parity gate stays as it is (teacher-forced argmax, at most 2
  near-tie exemptions per vector, top-logit bound as documented); no
  tolerance was loosened. Exact bitwise parity with llama.cpp would require
  replicating ggml's float order in every op (RMSNorm in f64, its expf, its
  DeltaNet chunking and its dot-product accumulation) and would still only
  hold for one llama.cpp build and CPU path.
* The RMSNorm accumulation was left unchanged: matching ggml there did not
  reduce the end-to-end gap and would change the frozen sampled-output hash
  148182f7f7f9d57432a06f48f07ecf87.
* The trace tooling stays in the tree for future regressions: a real error
  shows up as a single layer whose difference jumps far above this
  1e-6 → 1e-3-per-layer amplification pattern.

Not yet done: free-running divergence statistics over many prompts, and the
same comparison on the phone (llama.cpp Android build, NEON + i8mm path).
