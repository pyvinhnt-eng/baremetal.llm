# The 2.4x per-core gap: `+strict-align` — 2026-12-16

After `../2026-12-16-cores/`, one A77 still ran the engine ~2.4x slower
bare-metal than one Android thread: SmolLM2 decode 36.2 ms/token on Prime
core 7 (`probe-1core-before.log`) vs 15.3 ms (Android phase15-ab w1).
Not clocks: a dependent add-chain probe measured 1804/2419/2841 MHz on
the Silver/Gold/Prime cores (`probe-clocks-allcores.log`). Not memory:
one Prime core reads 16 GB/s.

Cause: the `aarch64-unknown-none` target has `+strict-align` (Android's
target does not). LLVM then expands NEON `vld1q_*`/`vst1q_*` it cannot prove
aligned into byte loads + ORs: the matvec had 910 `ldrb` vs 74. On the Mac,
the hosted build with `+strict-align` decoded 95 vs 265 tok/s (1 thread).
Fix: explicit LD1/ST1 in `backends/aarch64/src/neon.rs` (boot code keeps
strict alignment; the engine runs with the MMU on). Mac: 273 tok/s with
and without the flag.

| phone (max clocks, main on Prime, pool cores 4-7) | before | after |
|--|--|--|
| SmolLM2 1 core (Prime) | 36.2 ms/token | **14.45 ms/token** |
| SmolLM2 fox prompt, 4 workers | prefill 165 / decode 87.3 | prefill **335** / decode **181.9**, 64/64 = llama.cpp |
| same, all 8 cores (`pool=ff`) | — | decode 112.1 (A77-only remains best) |
| stories15M | prefill 1907 / decode 622 | prefill **3192** / decode **1190** |
| chat (temp 0.2, incl. sampling + screen) | ~86 | 121-136 |

Android (same engine, 4 threads, phase15-ab, 32-token prompt): ~124 tok/s
decode. Bare metal is now ~1.45x faster on SmolLM2 decode.
