# GPU session 3 (2026-12-23, Android, owner approved)

Tool commit `7b40e350`, sha256 `e9a8f9e1...`. Raw output in `evidence-gpu3/`. GPU at most
36 C in the bench; no GPU fault in the kernel log; test files removed.

## The `dp2acc` fault is explained (HARDWARE)

**Rule: `dp2acc` misreads its accumulator when the register numbers of src1, src2 and src3
are all even or all odd.** It then reads the half register with the same number (`hrN`, a half
of `r(N/2)`) in place of the full one. The destination does not matter.

- Marker probes: 210 of 360 cases wrong in each of three writers (mov, load, `dp2acc`), the same
  with 0, 3 or 6 extra delay slots; every misread value names that half register.
- Every `dp2acc` listing that ran: all kernels with at least one such instruction are wrong, the
  two with none (`dot_ss_dp2`, `dot_us_dp2`) are right. The one wrong token slot in
  `gemm_q4_0_dp2` is the one holding such an instruction.
- The vendor OpenCL compiler's code for our own test kernel (`ocl-dot8`) has 0 of 380 words
  wrong; both its `dp2acc` have mixed parity.
- The probes swept src1 and src2 only with equal components; the mixed cases come from the
  compiled kernels. Why the hardware does this is unknown. Mesa 26.3.3 has no such constraint.

`_dp2ip` and `_dp2add` are wrong because they contain more such instructions. The compiled
forms have few: 7 of 256 in `gemm_tq1_0_dp2`, 8 of 128 in `gemv_tq1_0_dp2`.

## Clock (HARDWARE)

One second of back-to-back work with one submission in flight does not raise the clock either:
171 of 202 samples were 305 MHz, 12 were 670 MHz. Median G weight-tokens/s of `gemv_tq1_0_dp2`
30 and `gemm_tq1_0_dp2` 58 (wrong output) are therefore mostly 305 MHz values.
