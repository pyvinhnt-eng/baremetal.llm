# GPU session 4 (2026-12-23, Android, owner approved)

Tool commit `9ea7aac4`, sha256 `5f39fa5c...`, over wireless adb. Raw output in `evidence-gpu4/`.

- **`dp2acc` kernels are right (HARDWARE).** `suite` passed: every `Q4_0`, `Q8_0` and `TQ1_0`
  row, plain and `dp2acc`, bit exact with the scalar reference, wrap rows included. Sampled
  bench outputs: 0 wrong.
- **The parity rule is confirmed (HARDWARE).** `probe_regs_mov`, whose expected words are what
  the rule predicts for all eight parity combinations, had no differing word.
- **The speeds are not usable.** The phone was unplugged with the screen off (dozing): single
  submissions stalled for up to 195 ms and most rows have one timed run.
- `bench --max-clock` was accepted and had no effect (39 of 39 samples 305 MHz). The context is
  now created with `KGSL_CONTEXT_PWR_CONSTRAINT`; untested.
