# Phase 22 on the phone, Android (PHYSICAL VERIFIED)

POCO F3, owner-approved session of 2026-12-20. Old is `becb7d4` with the
`--repack` benchmark option applied on top, new is `2bf5aed` (engine code as in
`90c054b`). 4 workers on the big cores (`taskset f0`), same token ids, order
alternates. `--repack` packs Q4_0 and Q8_0 at load; the record's `quantization`
field names the file's type, not the packed layout. Battery 40 to 43 C.

## App tests (`app-tests/`)

19/19 PASS on the standard APK and on the OpenUnifiedNPU APK (stories260K), and
on the OpenUnifiedNPU APK with SmolLM2 Q8_0. Both updated in place; the stored
model was kept. The first run had 6 failures in both APKs: a new test helper told
the app that the load was cancelled (fixed in `2bf5aed`, output not kept).
Stop took effect in 20 of 20 tries; memory after 20 cycles was 0.2 % above to
2.8 % below the value after the second. The OpenUnifiedNPU backend names its
device class `cpu` in every run. With stories260K (no Q8_0) it ran no operation
and reported the normal CPU engine. The APK contains no Vulkan, so a forced
Vulkan failure in the app is NOT TESTED.

## Old against new, 512 tokens, 5 pairs (`pairs-512/`)

| Model | Prefill tok/s old, new | Ratio (range) | Decode ratio (range) |
|---|---|---|---|
| SmolLM2 Q4_0 | 300, 407 | 1.358 (1.230-1.364) | 0.995 (0.926-1.053) |
| SmolLM2 Q8_0 | 308, 420 | 1.362 (1.326-1.367) | 1.015 (0.902-1.052) |
| Qwen3.5 Q4_K_M | 63, 82 | 1.303 (1.301-1.311) | 1.012 (1.004-1.013) |

Tokens equal in every pair. SmolLM2 decode differences are noise.

## Other prompt lengths, 3 pairs (`lengths/`)

| Model | 32 | 128 | 2048 |
|---|---|---|---|
| SmolLM2 Q4_0 | 1.188 | 1.203 | 1.919 |
| Qwen3.5 Q4_K_M | 1.320 | 1.334 | 1.229 |

Prefill ratios, tokens equal. The 2048 rows have one run per process and no
warm-up.

## Against llama.cpp on the phone, 4 pairs (`llamacpp/`)

Commit `5f5aa6d`, CPU only, `armv8.2-a+dotprod+fp16`, repack on, 512 tokens,
its own batch default (512; ours 64-token chunks).

| Model | Prefill ours/llama.cpp | Decode ours/llama.cpp | Equal leading tokens of 64 |
|---|---|---|---|
| SmolLM2 Q4_0 | 0.735 | 1.212 | 64 |
| SmolLM2 Q8_0 | 0.743 | 1.140 | 45 |
| Qwen3.5 Q4_K_M | 0.829 | **0.665** | 64 |

Qwen decode is much further behind here than on the Mac (0.94 to 0.95). The
output head stored as Q6_K is the suspected cause; not profiled on the phone.
Later the same day this was confirmed and fixed: see `../2026-12-20-qwen-decode`.

## OpenUnifiedNPU adapter (`adapter/`)

CPU and Vulkan: 14 of 15 tests passed; the last one needed a model file that had
not been copied, and passes with it (`paged-*.txt`). The Vulkan accuracy limit is
the one set in Phase 21 (`2.2e-4`); the largest difference was `1.79e-4`.
One worker, 133 prompt tokens: own CPU engine 202 prefill tok/s,
OpenUnifiedNPU CPU 33, Vulkan 5.8. No acceleration. The CPU adapter is as fast as
in Phase 21 when both run side by side (`adapter-ab.txt`, 33.1 and 33.0).
