# F2a grouped prefill attention (HOST TESTED, Apple M5, not a phone result)

SmolLM2 135M Q4_0, 4 workers, context 1024; `A` is `phase22` before the change,
`B` is with it. Outputs are bit-identical. Two worker agents were running on the
machine (load 4 to 7), so compare only A with B in the same series.

| Series | Code | Prefill B/A | Decode B/A |
|---|---|---|---|
| `A-32`, `B-32`, 5 runs | first version | 1.03 (ranges overlap) | 0.99 |
| `A-512`, `B-512`, 5 runs | first version | 1.16 (no overlap) | 0.99 |
| `dA`, `dB`, 512 prompt, 200 generated, 8 pairs | first version | 1.16 | 0.984, slower in 7 of 8 |
| `eA`, `eB`, same, 8 pairs | merged version | 1.16 | 0.992, pairs 0.85 to 1.11: not distinguishable |

The merged version sends one-token groups to the original kernel.
Phone: NOT TESTED. Scratch memory grows by 24 * (context + head_dim) * 4 bytes.
