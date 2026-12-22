# Phase 22 against Phase 21 on the phone, bare metal (PHYSICAL VERIFIED)

POCO F3, owner-approved session of 2026-12-20, images booted from RAM. Old
(`A`) is `becb7d4`, new (`B`) is `90c054b`. Prompt 512 tokens, 64 generated,
context 1024, 1 warm-up and 3 measured runs per boot. Both use the same fixed
clock row (`bmllm.cpufreq=5`, no ramp), so a faster prefill cannot change the
clock at which decode is measured. Boot order alternates. Median per boot;
ratios over pairs of boots.

| Model | Prefill tok/s old, new | Ratio (range) | Decode tok/s old, new | Ratio (range) | Pairs | Same tokens |
|---|---|---|---|---|---:|---|
| Qwen3.5 0.8B Q4_K_M | 53.0, 71.0 | 1.340 (1.340-1.340) | 13.6, 13.5 | 0.996 (0.995-0.996) | 4 | yes |
| SmolLM2 135M Q8_0 (Q8_0x4) | 271.6, 377.2 | 1.388 (1.388-1.389) | 61.0, 61.6 | 1.010 (1.008-1.024) | 3 | yes |

Temperature peaks 50 to 55 C, no throttle step, no stop. Boots started with the
hottest sensor between 40.7 and 44.2 C (the wait for 40 C ended after its limit).

Limits: clock row 5 is below the speed used in normal runs, so absolute tok/s
are low on purpose. Six more boots for SmolLM2 Q4_0 measured nothing: that file
is not on the phone's model disk (`boots.out`). Qwen decode is 0.4 % slower in
every pair.

Earlier the same day: at clock row 10 without the ramp, the Phase 21 image
stopped with `RapidRise` (46.9 to 55.0 C) during its Qwen prompt; the limit was
not changed. `python3 read.py` recomputes `summary.txt` from the logs here.
