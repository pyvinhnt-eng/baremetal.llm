# Faster Q4_0/Q8_0 dot kernels — 2026-12-16

`backends/aarch64/src/neon.rs`: (1) block scales converted with the
hardware FCVT (half -> single, exact) instead of the software
`f16_to_f32`; (2) four rows' per-block SDOT sums combined with two ADDP into
one vector and accumulated as `acc + f32(sum) * (d * dx)` per lane (same
per-lane operations and rounding as before: no FMA), one horizontal store
per 4 rows instead of four ADDV per block. Applies to the q4_0 SDOT matvec
and all four batched matmul variants.

Outputs are bit-identical: the same token-id hash for 200 sampled tokens
(temperature 0.7, fixed seed) before and after; SmolLM2 64/64 tokens =
llama.cpp on Mac and phone.

| | before | after |
|--|--|--|
| Mac, 1 thread, SmolLM2 decode / prefill | 241 / 505 tok/s | 346 / 850 tok/s |
| phone SmolLM2 fox decode / prefill | 192.9 / 336 | **208.6 / 387** |
| phone 4-token pass | 12.06 ms (2.32x a step) | 11.45 ms (2.37x) |
