# Why is `gemv_q4_0_dp2` wrong?

Host study after [`GPU-SESSION-1.md`](GPU-SESSION-1.md). **The cause is not
known.** Nothing here ran on a GPU.

## SOURCE VERIFIED (committed listings; Mesa 26.3.3, MIT)

- Delay slots. Mesa uses 3 for ALU to ALU on a6xx (`ir3_compiler.c`,
  `alu_to_alu`), and lets only `mad` and `madsh` read their third source later
  (`ir3_delay.c`, `ir3_src_read_delay`); `dp2acc` gets no such discount. In the
  failing listing every ALU result read by a `dp2acc`, and every `dp2acc`
  result read by `dp2acc` or `sub.u`, has at least 3 slots in between
  (`(nopN)` follows its instruction). Loaded operands are covered by `(sy)`.
- A `dp2acc` without `(nopN)`, followed at once by another instruction, also
  occurs in the passing `dot_ss_dp2`.
- `dst == src1` in a `.high` also occurs in the passing `dot_us_dp2`
  (`dp2acc.mixed.high r3.x, r3.x, r1.y, r3.y`).
- `shrm`, a shared register written from a loaded value, `sub.u` with a shared
  source, and `ldg.a` of 4, 2 and 1 words also occur in passing kernels.
- Mesa does not repeat (`rpt`) `dp2acc` and allows it no constant operand
  (`ir3.c`). The listing has neither.

What the failing kernel does that the passing `dot_*_dp2` kernels do not:

| | `dot_*_dp2` | `gemv_q4_0_dp2` |
|---|---|---|
| `dp2acc` accumulator chain | 2 | 16 |
| second operand comes from | load, `xor.b` | `and.b`, `shrm` |
| `dp2acc` running while a load is outstanding | no | yes (a 4-word `ldg.a` below instruction 46, chain continues at 51 without `(sy)`) |
| inside a loop | no | yes |
| `(rpt1)` ALU writing two operands of later `dp2acc` | no | yes (instruction 34) |

## The same fault elsewhere

The owner's OpenUnifiedNPU project (Apache-2.0, read only;
`backends/vulkan/results/vk-turnip.md`, 2026-12-09) ran Mesa Turnip 26.3.1 on
this phone. Its `DP2ACC` matmul gave wrong values, signed x unsigned and
unsigned x unsigned, and passed with `FD_DEV_FEATURES=has_dp2acc=0`. So our
dispatch packets are unlikely to be the cause. Its kernel also chains
accumulators.

## Guesses

Not ruled out by the host models (which assume each instruction does what Mesa
says):

1. **Timing.** `dp2acc` needs more than Mesa's 3 slots before its result or an
   operand is safe, at least in some pairing.
2. **Outstanding load.** `dp2acc` chained while an `ldg.a` is in flight uses or
   loses the wrong value.
3. **Chain.** Something in the accumulator forwarding fails only past 2 steps.
4. **Operand source.** Operands produced by `and.b`/`shrm` reach `dp2acc`
   differently from loaded ones.
5. **Instruction semantics** differ from Mesa's description for some bit
   patterns (byte order, sign, `.low`/`.high`).
6. **Not `dp2acc` at all:** the bias `- 8 * sum(x)` through the shared register.
   Unlikely, a wrong sum would be common to all rows.

## Probes

All write integers, one word per row and block, with expected words from scalar
Rust (`crates/adreno-repack/tests/vectors.rs`). Same weights, activations and
loop over blocks as `gemv_q4_0`. A "pair" is one `dotPacked4x8EXT`: `.low` then
`.high`, the two-step chain that is exact in `dot_*_dp2`.

| Kernel | Output per (row, block) |
|---|---|
| `probe_chain{1,2,4,8}_dp2` | chain over 1, 2, 4, 8 pairs, weights not unpacked |
| `probe_nib{2,4,8}_dp2` | the same over unpacked nibbles; `nib8` is the body without the bias |
| `probe_split{2,8}_dp2` | as `nib`, but every pair accumulates from zero; `xor.b` with zero and `add.u` join them |
| `probe_via8_dp2` | the chain of `nib8` with the accumulator rewritten by `xor.b` before each pair |
| `probe_bias` | `w.x - 8 * sum(x)`, no `dp2acc` |
| `probe_blocks_dp2` | the whole integer block sum |
| `probe_splitblocks_dp2` | the same, pairs from zero |
| `probe_steps_dp2` | the accumulator after each of the 8 pairs (8 outputs) |
| `probe_chain8_dp2nop`, `probe_blocks_dp2nop`, `gemv_q4_0_dp2nop` | compiled with `IR3_SHADER_DEBUG=fullsync,fullnop` |
| `gemv_q4_0_dp2split`, `gemm_q4_0_dp2split` | **the workaround candidate**: the matrix kernels with every pair from zero |

The `xor` with zero is needed: NIR folds a plain `add` of two dots back into a
chain. The zero is `first_row >> 31`, computed in a shader preamble (as in
`gemm_q4_0_i32`, which is exact on the phone). `fullsync,fullnop` puts
`(sy)(ss)` after every load and `(rpt5)nop` before every instruction and keeps
the instructions.

The compiler schedules each probe itself. A probe that passes says that its own
instruction sequence works, not that the longer kernel's does; read its listing
before concluding.

## Reading the outcomes

| Outcome | Meaning |
|---|---|
| `split*` and `*_dp2split` right, chains wrong | accumulating across pairs is the fault; the split form is the workaround (still experimental until a second session agrees) |
| `*nop` right, normal ones wrong | timing or sync (1, 2): find the missing delay; `dp2acc` chains stay usable |
| `*nop` also wrong | not a missing delay: chain or operand rule (3, 4, 5) |
| `chain1` wrong | a single pair fails inside a loop: compare with `dot_us_dp2`; do not trust any `dp2acc` kernel |
| `chain2` right, `chain4` or `chain8` wrong | the fault starts past two pairs (3) or, if only `chain8`, with its loads (2) |
| `chain*` right, `nib*` wrong | operand source (4), or byte values 0..15 with these signs (5) |
| `via8` right, `nib8` wrong | the fault is direct forwarding from one `dp2acc` to the next |
| `split*` wrong | chaining is not the whole fault; no workaround from this set |
| `bias` wrong | the shared-register bias (6) |
| `nib8` and `bias` right, `blocks` wrong | the combination in the full body: compare listings |
| `steps` | the first wrong column is the first bad pair |
| every probe right, `gemv_q4_0_dp2` wrong | the float part or the longer schedule |
| `gemv_q4_0_dp2` right this time | not deterministic, or state from an earlier kernel: repeat before trusting `dp2acc` |

## Outcomes of session 2: the in-place rule does not hold

Checked offline on [`evidence-gpu2/probe.json`](evidence-gpu2/probe.json) (both
runs give the same words). The proposed rule was "a `.low` with `dst == src3` is
right". `python3 -I docs/phase26/dp2acc_inplace.py` refutes it.

**HARDWARE data, host analysis.** In `probe_chain8_dp2` (and `_dp2nop`) all 420
words equal `16384 + high(pair 5) + pairs 6..8`. Pair 5 is

```text
40  dp2acc.mixed.low  r5.z, r6.x, r3.z, r5.z   ; in place
41  dp2acc.mixed.high r6.x, r6.x, r3.z, r5.z
```

so what instruction 40 wrote (pairs 1..4 plus its own product) is not in the
result. The words cannot tell whether 40 lost it or 41 misread `r5.z`.

- The other in-place `.low` that can be decided are right: `chain2`, `chain4`,
  `nib2`, `nib4`, `nib8`, `via8`, `blocks`, `steps`, and `dot_*_dp2`.
- `split*` have no in-place `.low`. The float matrix outputs were not decided:
  none of their chains is in place throughout.
- **Every `.high` in the probe listings has `dst != src3`**, so an in-place
  `.high` has never been tried in them. "Every `dp2acc` in place, both halves"
  is not refuted by this data, and not supported by it either.
- Both failing steps named here and in the session report for `chain4` read
  `r5.z` as `src3`. `nib8` reads `r5.z` there too and is right, so the register
  alone does not explain it.

The compiler patch and the `_dp2ip` kernels were **not** made.

## Session 3 (built, not run)

**Offline first.** The coordinator's observation: the wrong accumulator a
`.high` saw matches the *half* register with the number of its `src3` (merged
file: `hrN` is half of `r(N/2)`; `r5.z` is 22, so the low half of `r2.w`). It was
not checked here against every wrong pair: some of those halves hold addresses
and counters of the run. Other pairs with the same `src3` are right, and no
feature of the listings (registers, banks, in place or not) separated all wrong
pairs from all right ones. **No rule is claimed.** The split, via, nop and
`_dp2split` variants are removed; their session 2 results stay above and in
`evidence-gpu2/`.

**`probe_regs_{mov,ld,acc,add}`** (`tools/adreno-compiler/side/`): hand-written
ir3, assembled as written by Mesa's assembler. `r0` to `r7` hold marker values
with distinct halves. Each case writes `src3` (by `mov`, a load, or another
`dp2acc`), waits 0, 3 or 6 slots beyond the required three, runs `.low`, `.low`
and `.high`, or `.high` alone, with `dst == src3` or not and `src1`/`src2` in the
same bank as `src3` or the next, and stores one word. `add` is the two halves
from zero, then `add.u`. HOST TESTED: an interpreter of the source agrees with
every expected word (`tests/check_probe_regs.py`); it models the intended
semantics, not the hardware.

| Result on the phone | Reading |
|---|---|
| wrong cases name a half `hrN` with N the `src3` number | the alias is real; the case columns show when it applies |
| they name another register's marker | another operand rule |
| all cases right | the fault needs something these lack: the loop, `predt`, loads in flight, `(sy)`, a higher register than `r7.w`, or a longer chain |
| `add` right, `.low`/`.high` wrong | `_dp2add` is the candidate |

**Candidates.** `gemv_tq1_0`, `gemm_tq1_0`, `gemv_q4_0` as `_dp2ip` (both halves
`dst == src3`, by tying them in an env-gated copy of the emitter,
`side/dp2-side.patch`) and `_dp2add` (each half from its own zero, in place,
then `add.u`). Each is compared with every reference word. **Neither is a fix**;
a right result would show those kernels on those inputs, not the rule.

**`tools/bench/ocl-dot8.c`** compiles our own kernel using
`int qcom_dot8_acc(uint, uint, int)` with the phone's OpenCL and saves the
binary. The name and signature are from Qualcomm's *Snapdragon Mobile Platform
OpenCL General Programming and Optimization*, 80-NB295-11 rev. C, table 9-5; the
Khronos registry has no page for the extension. HOST TESTED with `--emulate` on
macOS OpenCL, which tests the program and not DOT8.

## The fix (built, not run on a device)

Session 3 settled the rule ([`GPU-SESSION-3.md`](GPU-SESSION-3.md)): **`dp2acc`
misreads src3 as `hrN` when the register numbers of src1, src2 and src3 are all
even or all odd.** Mesa 26.3.3 has no such constraint.

**Pass** (`tools/adreno-compiler/side/dp2acc-parity.patch`, on the pinned Mesa,
MIT): after register allocation and before `ir3_postsched` and `ir3_legalize`,
which order the new instruction and give it its delays and `(sy)`/`(ss)`. For a
`dp2acc` of one parity it copies src1 into a full register of the other parity
that is free there (liveness over half-register units, as they are merged), or
into the first one above the footprint. The allocation itself is not changed.
src1 rather than the accumulator, which is often the previous `dp2acc`'s result.

| Kernel (`_dp2`) | copies | full registers, before and after |
|---|---:|---|
| `gemv_q4_0`, `gemv_q8_0` | 1 | 8, 8 |
| `gemm_q4_0`, `gemm_q8_0` | 2 | 8, 9 (none free: one reserved) |
| `gemv_tq1_0` | 8 | 21, 21 |
| `gemm_tq1_0` | 7 | 32, 32 |
| `dot_ss`, `dot_us` | 0 | unchanged |

**Checks, host only.** The parity check (`pack_side.same_parity`) fails the
build and `check_artifacts.py` on any packaged listing but the probe's, and
reports the misreading lines of session 2 listings. In the listings of this
build every copy's register is written again before it is read after the
`dp2acc`, on every branch (checked once with a script, not a committed test).
**Nothing executed the compiled code**: that the kernels are now exact is
untested until the suite runs.

**Probe.** `probe_regs_mov` now takes every parity of src1 and of src2 with
seven even and five odd src3 registers, two source components each, and stores
what the rule predicts. `probe_regs_{ld,acc,add}`, the other probes, `_dp2ip`,
`_dp2add` and `dp2acc_inplace.py` are removed (they are in git up to `958e6e5`).
The sections above describe those builds.

