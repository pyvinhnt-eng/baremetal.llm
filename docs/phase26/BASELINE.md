# CPU baseline before Phase 26

HARDWARE VERIFIED at Phase 25 commits on the owner's POCO F3; sources in `benchmarks/results/alioth-baremetal/phase25-hardware/` and `docs/phase25/`.

| Case | Prefill tok/s | Decode tok/s |
|---|---:|---:|
| Loyal 27B, bare metal, one shot | 2.73 | 0.97 |
| Loyal 27B, bare metal, chat | | 1.07 to 1.09 |
| Qwen3.5 0.8B Q4_K_M, bare metal, 10 min (first minute, after 5 min) | | 27.9, 23.9 |
| Same, 30 min, last 5 min | | 13.8 |
| Same, our Android build, 10 min (first tenth, second half) | | 33.5, 27.0 |
| Same, llama.cpp on Android, 10 min (same split) | | 33.4, 27.5 |

Loyal loads in 81.6 s. Known CPU-side losses that must not be counted as a GPU win: the L3 clock follows the CPU row, and brake recovery does not climb at 60 C or above (`docs/phase25/THERMAL.md`).
