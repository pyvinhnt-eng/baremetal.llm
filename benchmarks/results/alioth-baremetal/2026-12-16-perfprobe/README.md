# Where SmolLM2 decode time goes on the phone — 2026-12-16

`bmllm.mode=perfprobe`, SmolLM2-135M q4_0, 8 workers, max clocks
(`probe.log`). Decode: 20.47 ms/token (48.9 tok/s), 30 layers.

| item | measured | per token |
|--|--|--|
| weight streaming | pool read 19.5 GB/s (core 0 alone 3.9 GB/s), 77.6 MB | 4.0 ms floor |
| pool dispatch | 2.79 us empty run, 211 runs/token | 0.6 ms |
| core 0 outside pool runs | 1310 - 685 busy - 146 wait - 1 dispatch ms over 64 tokens | ~7.5 ms (serial, on an A55) |
| parallel sections (core 0 busy+wait) | 831 ms / 64 | ~13 ms |

Inside parallel sections: A55 cores 0-3 ran ~15k tasks each in ~685 ms
(~46 us/task); A77 cores 4-7 ran 71-81k tasks in ~575 ms (~8 us/task), so
a Silver core is ~5.7x slower per matmul task and the tasks it claims last
form a tail the A77s wait on (secondary wait time ~= busy time).

Attention kernel on core 0 (A55), one head_dim-64 head: 11 us at 32 KV
positions, 133 us at 365, 372 us at 1024 (35.8 ms per 30x9-head step at
365 if serial).

Conclusion: not memory bandwidth (5x headroom) and not dispatch cost. The
time is in (1) serial per-token work on core 0, an in-order Cortex-A55, and
(2) slow Silver cores in the matmul pool. Android's 4-thread runs are
scheduled on the A77 cores.
