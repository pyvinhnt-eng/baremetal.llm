# F2c: matmul results stored directly into the output (HOST TESTED)

SmolLM2 Q4_0, `bmllm bench`, 16-token chunks, 8 rounds in rotating order.
Files: version-prompt-workers-round. `A` is the code before, `U` the worker's
raw-pointer version (commit a75be34, replaced), `S` the atomic view that was
kept ("safe" in `ratios.out`). In `pooled-copy/`, `S` is a version without
unsafe code that only shared the copy-back. Not a phone result.
