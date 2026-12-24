# Loyal 27B, one-shot run at 309f3be (2026-12-22)

HARDWARE VERIFIED, one run: prefill 2.73 tok/s (10 tokens), decode 0.97 tok/s (15 steps), first token 3.7 s, load 81.6 s, `INFER PASS`, no heat stop.
Against `../2026-12-22-loyal-ld1` (3.16 / 0.92): decode is higher with the direct loads in the `Q3_K` head. Prefill is not comparable: that run started at row 10 (1977 MHz), this one at row 2 (1075 MHz).
