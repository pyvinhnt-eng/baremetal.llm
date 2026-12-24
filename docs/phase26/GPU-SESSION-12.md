# GPU session 12 (2026-12-23, Android, owner approved)

ANDROID HARDWARE VERIFIED. Phone on battery, wireless adb, screen on. Loyal's first 12 of 64 layers,
65 prompt and 24 decoded tokens, `t2` layout, held clock, 60 % of prefill on the GPU, CPU on its fast cores.
Tool: `tools/phase26/gpu-decode.sh`, binary built at `2535fae6`. "Global" is session 11's one-token kernel
(global loads), "runs" is `gemv_t2r4g_tex_dp2`.

## Decode share

Medians of three alternating rounds, tok/s (smallest to largest). Tokens equal in every run; two
`--gpu-check` runs compared 29,095,356 words (80 %, first attempt) and 29,241,696 (100 %): all equal.

| `evidence-gpu12-decode2` | Prefill | Decode |
|---|---|---|
| CPU | 29.63 | 5.43 (5.35 to 5.43) |
| global, 60 % (old default) | 53.76 | 7.36 (7.10 to 7.43) |
| runs, 60 % | 54.77 | 7.39 (7.30 to 7.61) |
| runs, 70 % | 52.74 | 7.94 (7.85 to 8.15) |
| **runs, 80 %** | 54.50 | **8.28** (7.92 to 8.28) |

| `evidence-gpu12-high`, minutes later | Prefill | Decode |
|---|---|---|
| CPU | 32.21 | 5.64 (5.64 to 5.68) |
| **runs, 80 %** | 56.20 | **8.57** (8.55 to 8.62) |
| runs, 90 % | 56.19 | 8.69 (8.50 to 8.70) |
| runs, 100 % | 55.89 | 7.17 (7.16 to 7.18) |

- At an equal share the new kernel shortens the GPU's work (busy 1.61 against 2.03 s a run) but not the
  token: the CPU's rows finish last. It pays once the GPU gets more rows.
- 80 and 90 % are equal within the spread; 80 needs less memory. `auto` now uses 60 / 80 and
  `--gpu-loads texel`: +12 % decode over the old default, +52 % over the CPU.
- The CPU keeps the rows between the two shares in memory (192 MB here). For all of Loyal on bare metal, where
  equal shares are needed to fit, this pair does not fit by `LOYAL-MEMORY.md`'s arithmetic.

## A disturbed first attempt (`evidence-gpu12-decode`)

The phone left wireless adb in round 2. Two of its runs (`runs-60-1`, `global-60-2`) took about twice as long in
both phases with normal GPU busy time. The phone was later found dozing, a likely cause, not proven. Those
numbers are not used; the script now repeats a run during which the phone slept.

## Heat (`gpu-soak.sh`, clock request kept)

`evidence-gpu12-soak/`, binary of `auto` 60 / 80, three minutes each, CPU first. Decode tok/s per window:

| | First window | Then | Last | Hottest GPU / CPU sensor |
|---|---|---|---|---|
| CPU | 5.69 | 5.16, 4.70, 4.57 | 4.56 | 56.2 / 84.9 C |
| shared | 7.43 | 7.42, 6.83, 6.58 | **6.32** | 60.1 / 79.9 C |

- Warm, sharing is 39 % faster (6.32 against 4.56), not the 12 % of session 11's faulty soak. One run each.
- The CPU had levelled off; the shared run was **still falling** at three minutes, so its steady rate is
  NOT KNOWN and may be lower. It started warmer (GPU 39.5 against 34.5 C).
- The clock now follows the phone's own limit: 670 MHz in 14 samples, 587 in 14, 305 in 2.
- The GPU came within 5 C of our 65 C stop. The stop was not reached.

## Cost of a layer, and what 64 layers would do

The same runs on the 4-layer file (`evidence-gpu12-4l/`, commit `f0a25402`), against the 12-layer ones in
`evidence-gpu12-high/`. The difference gives the cost of a layer; the rest is fixed (the `Q3_K` output head on the
CPU is 55 ms of it). Medians of three, ms a token:

| Decode | 4 layers | 12 layers | A layer | GPU busy a layer | Fixed | 64 layers, **ESTIMATE** |
|---|---|---|---|---|---|---|
| CPU | 98.3 | 177.3 | 9.87 | | 59 | 690 ms, 1.45 tok/s |
| shared, 80 % | 78.2 | 116.7 | 4.81 | 3.70 | 59 | 367 ms, 2.73 tok/s |
| GPU, 100 % | 87.6 | 139.4 | 6.48 | 3.93 | 62 | 476 ms, 2.10 tok/s |

Prefill by the same sum (**ESTIMATE**): CPU 6.2 tok/s, shared 11.1.

- The fixed part hides the gain in a short model: a layer is **2.05 times** as fast shared.
- The estimates are too high as speeds. The CPU's 1.45 compares with 0.97 to 1.09 measured for the full model
  on bare metal. They leave out heat, memory pressure and the bare-metal GPU's clocks. The ratio, about 1.9, is the
  better guide, and it too is NOT TESTED.
- 60 / 80 does not fit all of Loyal; equal shares near 80 / 80 should, with about 0.5 GB left at context 512
  (interpolated from `LOYAL-MEMORY.md`). Prefill at 80 % is not measured.
