# GPU session 2 (2026-12-23, Android, owner approved)

POCO F3, chip `0x06050002`, tool commit `d26cdb65`, sha256 `2475f4ab...`. Raw output in
`evidence-gpu2/`. Highest GPU temperature: 46 C in our tool, 62 C in llama.cpp (limit 65).
No GPU fault was seen in the kernel log. Test files were removed from the phone.

## `dp2acc` (HARDWARE)

Two probe runs gave identical words: the fault is deterministic. Right: `probe_bias`,
`dot_ss_dp2`, `dot_us_dp2` (wrap rows included). Wrong: every other probe, including one
single pair (`probe_chain1_dp2`), the forced-nop, split and via variants, and both
`_dp2split` kernels. The batch kernels are partly right (`gemm_q4_0_dp2`: 2 of 6 token slots
wrong, always the same ones). So missing delay slots and chaining are not the cause.

In `probe_chain1_dp2` an exact fit gives `got = 16384 + high half`: the `.high` step is right
and the `.low` result is lost.

- **Rejected guess:** "a `.low` that writes its own accumulator register is right". It holds
  for most pairs, but pair 5 of `probe_chain8_dp2` is a counterexample
  ([DP2ACC-STUDY.md](DP2ACC-STUDY.md)). It is not a workaround.
- **INFERRED, unproven:** the value read instead looks like the half register with the same
  number (`r7.z` = 30 gives the low half of `r3.w`, which holds the loop index seen in
  `probe_steps_dp2`; `r5.z` = 22 gives the low half of `r2.w`, an address).
- **Next test:** store the `.low` result by itself with every register holding a known marker
  value, so a misread register names itself, and look at the code the phone's own OpenCL
  compiler emits for the same operation.

## Speed of our kernels (HARDWARE, short bursts)

The 300 ms warm-up does not raise the clock. In the second bench the clock, read as root
about every 100 ms, was 305 MHz in 111 of 130 samples and 670 MHz in 14, all in the first
seconds. Best of 20, G weight-tokens/s:

| Kernel | Bench 1 | Bench 2 | Session 1, run 2 (mostly 670 MHz) |
|---|---|---|---|
| `gemv_q4_0_i32` | 4.2 | 8.6 | 12.9 |
| `gemm_q4_0_i32` | 15.5 | 28.4 | 46.0 |
| `gemv_q8_0_i32` | 4.6 | 5.5 | 13.7 |
| `gemm_q8_0_i32` | 14.9 | 22.7 | 41.6 |
| `gemv_tq1_0_i32` | 13.9 | 15.1 | 29.6 |
| `gemm_tq1_0_i32` | 16.9 | 18.1 | 33.9 |
| `gemv_tq1_0_dp2` (WRONG output) | 30.4 | 41.3 | not run |
| `gemm_tq1_0_dp2` (WRONG output) | 59.0 | 60.3 | not run |

Loyal on the CPU is about 26 (decode) and 74 (prefill). The ternary `dp2acc` rows ran at the
end of the bench, where every clock sample was 305 MHz. **ESTIMATE:** if the output can be
made right and speed follows the clock, both could be above the CPU at 670 MHz. `dp2acc`
gives `Q4_0` no gain here.

## llama.cpp, same binary and models (HARDWARE)

Commit `5f5aa6d`, `llama-bench`, 4 threads on the fast cores, 3 repeats, tok/s. Stock code
does not start on this driver (OpenCL 2.0, no 8-bit dot product, no 3D image writes):
`llama-a650-guard.patch` skips those programs. So the GPU column has no 8-bit dot path.

| Model (`Q4_0`) | Test | CPU | GPU | GPU/CPU |
|---|---|---|---|---|
| SmolLM2 135M | prompt 32 | 1125 | 363 | 0.32 |
| | prompt 128 | 1072 | 643 | 0.60 |
| | prompt 512 | 920 | 681 | 0.74 |
| | write 32 | 248 | 42.1 | 0.17 |
| TinyLlama 1.1B | prompt 32 | 157.7 | 119.6 | 0.76 |
| | prompt 128 | 158.7 | 156.8 | 0.99 |
| | prompt 512 | 146.6 | 156.3 | 1.07 |
| | write 32 | 43.2 | 19.7 | 0.46 |
| Qwen3.5 0.8B | prompt 128 | 219 | failed | |

Qwen3.5: the GPU run stopped with OpenCL error -54 (work-group size); the CPU run was stopped
by our 80 C limit during the 512-token prompt. The clock was not recorded.

## Reading

- `Q4_0` / `Q8_0`: no reason to use the GPU. Writing is at least 2 times slower and long prompts
  about equal at best.
- Ternary (Loyal) is the one open case, and depends on finding a `dp2acc` workaround and a held clock.
- Bare-metal GPU work should wait until a correct ternary kernel beats the CPU under Android.
