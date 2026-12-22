# Fair Android vs bare-metal run after the prefill fix — 2026-12-16

Same setup as `../2026-12-16-fair/` (same model, prompt ids, 128 greedy
tokens, ctx 8192, 1 warm-up + 5 runs; Android APK rebuilt from the same
commit). Tokens identical across all runs of both editions.

| median of 5 | Android | bare metal | |
|--|--|--|--|
| decode, 1 worker | 74.8 tok/s | 85.1 tok/s | bare metal +14% |
| decode, 4 workers | 192.0 tok/s | 200.1 tok/s | bare metal +4% |
| prefill, 1 worker | 231.0 tok/s | 267.0 tok/s | bare metal +16% |
| prefill, 4 workers | 574.1 tok/s | 664.6 tok/s | bare metal +16% |

Fox-prompt infer run (4 workers): prefill 387 -> 511 tok/s, decode 208.8,
64/64 tokens = llama.cpp.

## What was wrong

Per-operation profiling (`bmllm run --op-profile` on Android, perfprobe
section 6 on bare metal, same 78-token prompt, one Prime core) put the whole
prefill gap in `matmul` (486 ms vs 315 ms; everything else equal). A shared
single-core microbenchmark (`bmllm kbench`, perfprobe section 7) showed the
batched Q4_0 kernel at 17.9 GMAC/s on bare metal vs 29.7 on Android with the
weights L2-resident, while matvec, SDOT/FMLA/SCVTF throughput, L1 loads,
store->load forwarding and the clock (2841 vs <=2746 MHz) all matched.
PMU counters: 34% backend-stall cycles on bare metal vs ~10% on Android, no
TLB or cache-miss difference.

Ruled out on the way: strict-align code generation (Android built with
+strict-align runs at the same speed), FPCR, memory attributes, the
activations' address/alignment, a per-row-group `memset` call, PSTATE.SSBS
and the firmware Spectre-v4 (SSBD) mitigation (SMCCC ARCH_WORKAROUND_2 is
supported and was disabled: no change).

Cause: in the kernel's inner token loop the four weight scales were stored to
the stack as four 4-byte stores and reloaded as one 16-byte LD1 for every
token (the asm LD1 helper is opaque to the compiler, so the array had to be
materialised in memory each time). A wide load cannot be forwarded from
several narrower pending stores, so every iteration waited for the stores to
drain. The Android build happened to emit two STP pairs instead, which this
core handles better. Building the scale vector in registers once per block
(lane inserts) removes it: kernel 17.9 -> 33.5 GMAC/s, bit-identical output.
