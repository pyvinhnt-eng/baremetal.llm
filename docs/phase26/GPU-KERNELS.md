# Phase 26H: quantized GPU kernels

When written, nothing here had run on a GPU: HOST TESTED, and the speed figures
are estimates. Measured results are in [`GPU-SESSION-1.md`](GPU-SESSION-1.md);
the `dp2acc` fault and its probes in [`DP2ACC-STUDY.md`](DP2ACC-STUDY.md).

## Kernels

`tools/adreno-compiler/gen_kernels.py` writes them; 16, each in the package and
`kgsl-run` table. `_i32` uses plain 32-bit integer operations, `_dp2` uses
`dp2acc` and is **experimental until the phone agrees with `_i32`**.

| Kernels | Work |
|---|---|
| `dot_ss_*`, `dot_us_*` | known answers: `acc + dot(a, b)` over four bytes, signed x signed and unsigned x signed |
| `gemv_{q4_0,q8_0,tq1_0}_*` | one token: `y = W x` |
| `gemm_{q4_0,q8_0,tq1_0}_*` | a batch of tokens; `y` is `tokens x rows` |

Local size 64, one invocation per row (and per group of tokens: 4, except TQ1:
2 for `_dp2`, 1 for `_i32`). Loads are 32-bit words only.

## DP2ACC

Mesa gives the A650 (`a6xx_gen3`) `has_dp2acc` and not `has_dp4acc`. Its packed
dot is unsigned x unsigned or signed x unsigned. Confirmed in the listings:
`dotPacked4x8EXT` of a signed and an unsigned word becomes
`dp2acc.mixed.low` and `.high` with the accumulator as third operand. **Signed x
signed is not native**: the compiler lowers it to scalar instructions. The
`_dp2` kernels therefore add 128 to one operand and take `128 * sum(x)` off.
That this stays within 32 bits is shown in `crates/adreno-repack` (crate
documentation, and the test `biased_sums_match_plain_and_cannot_overflow`).

Whether the hardware sign-extends the first operand as Mesa says, and whether
its accumulate wraps or saturates, is unknown. The wrap cases are separate rows,
run last: the matrix kernels never reach the limits of `i32`.

## Buffer layouts

`crates/adreno-repack` (`no_std`, checked lengths) documents and fills them.
GGUF blocks are 18, 34 and 54 bytes, not word aligned. Weight bytes are kept;
the `f16` scale becomes an `f32` in its own array.

| Format | Repacked bytes per block | Against the file |
|---|---:|---|
| `Q4_0` (32 weights) | 20 | 18, +11.1% |
| `Q8_0` (32 weights, stored value + 128) | 36 | 34, +5.9% |
| `TQ1_0` (256 weights) | 56 | 54, +3.7% |

Keeping the file copy for the CPU as well holds the weights twice.

Activations: `Q8_K` blocks (292 bytes) are used as they are. `Q8_0` blocks are
repacked per token to 40 bytes per 32 values (scale, sum, values): a CPU cost on
every token that the estimates below leave out.

## Bit equality with the scalar backend

The order is the scalar one: exact integer sum per block, then
`acc += float(isum) * (d_w * d_x)` over ascending blocks from `+0`. A batch is
compared with the scalar matvec per token, which defines `matmul`.

| Part | Expectation |
|---|---|
| Integer block sums, `_i32` | equal |
| Integer block sums, `_dp2` | equal only if `dp2acc` behaves as above |
| `int` to `float` | equal (`|isum| < 2^24`) |
| `d_w * d_x`, the product with `isum`, the sum | equal only if the A650 rounds to nearest even and keeps signed zero. `mad.f32` is unfused according to Mesa. NOT TESTED |
| Denormals, `Q4_0` and `Q8_0` | none can arise: scales come from `f16`, so every non-zero value is at least `2^-48` |
| Denormals, `TQ1_0` | **not expected equal** if a tiny `Q8_K` `d` or product is denormal and the GPU flushes it. Not in the vectors |
| Infinite or NaN scales | not tested |

There is no tolerance. A difference is a `wrong` word.

## Test vectors

`cargo test -p adreno-repack` builds them from `backend-scalar` and compares
them with `tools/kgsl-run/vectors/` (`BMTV_WRITE=1` rewrites). Sizes include 67,
130 and 5 rows, 6, 5 and 3 tokens, a row range inside a matrix (outputs outside
it must stay untouched), and sign and scale extremes. The first case of each
file is ordinary finite data. Bench cases repeat every 16 rows so the files stay
small.

`tools/adreno-compiler/tests/host_exec.py` compiles each shader's GLSL as C++
and runs it over its vectors, under ASan and UBSan: all 16 give the expected
bits. This checks the source (layouts, indexing, signs, order), not the ir3
code, not the Adreno, not its float behaviour. The `kgsl-run` simulator only
replays expected words for these rows; it proves plumbing, never the maths.

## Splitting a dispatch

Every matrix kernel takes `first_row` and `row_count`; dispatch
`ceil(row_count / 64)` groups (second dimension `ceil(tokens / per)`). `y` is
indexed by the full row, so ranges need no copying. To split tokens, advance the
`x` pointers by `blocks` blocks per token and `y` by `rows` words per token.
One row's work is not split.

The GPU also draws the screen. Choose `row_count` from the measured bench rate
`R` (weight-tokens per second): `row_count <= R * t / (cols * tokens)` for a
dispatch of `t` seconds; a few milliseconds is a reasonable `t`. Buffers must
each be below 2 GiB.

## Per weight, from the listings

`python3 tools/adreno-compiler/metrics.py`. "Weight-token" is one weight times
one token. An issue slot is an instruction, plus its `(rptN)` and `(nopM)`.
Words loaded include activations. Wave size 64 is what the compiler chose.

| Kernel | Tokens/invocation | Instr. | Issue slots per weight-token | Words loaded per weight-token | Weight words per weight | Full regs | Wave | Issue ceiling, G weight-tokens/s |
|---|---|---|---|---|---|---|---|---|
| gemv_q4_0_i32 | 1 | 320 | 9.75 | 0.438 | 0.156 | 10 | 64 | 26 |
| gemm_q4_0_i32 | 4 | 976 | 8.07 | 0.320 | 0.156 | 21 | 64 | 32 |
| gemv_q8_0_i32 | 1 | 304 | 9.84 | 0.562 | 0.281 | 12 | 64 | 26 |
| gemm_q8_0_i32 | 4 | 1008 | 7.96 | 0.352 | 0.281 | 21 | 64 | 32 |
| gemv_tq1_0_i32 | 1 | 2736 | 11.43 | 0.309 | 0.055 | 21 | 64 | 23 |
| gemm_tq1_0_i32 | 1 | 2752 | 11.47 | 0.309 | 0.055 | 21 | 64 | 22 |
| gemv_q4_0_dp2 | 1 | 81 | 3.56 | 0.469 | 0.156 | 8 | 64 | 72 |
| gemm_q4_0_dp2 | 4 | 304 | 3.38 | 0.352 | 0.156 | 8 | 64 | 76 |
| gemv_q8_0_dp2 | 1 | 80 | 3.72 | 0.594 | 0.281 | 8 | 64 | 69 |
| gemm_q8_0_dp2 | 4 | 304 | 3.25 | 0.383 | 0.281 | 8 | 64 | 79 |
| gemv_tq1_0_dp2 | 1 | 864 | 4.75 | 0.340 | 0.055 | 21 | 64 | 54 |
| gemm_tq1_0_dp2 | 2 | 1008 | 2.98 | 0.312 | 0.055 | 32 | 64 | 86 |

## ESTIMATE: ceilings, not results

The permitted sources give the GPU clock (up to 670 MHz, speed-bin dependent)
but not how many scalar operations the A650 issues per cycle, nor this phone's
DRAM bandwidth. So two assumptions:

- **Issue:** 384 per cycle (3 SP cores, counted as Mesa counts them, each one
  operation for 128 fibers). The last column above is `384 * 670e6 / slots`. It
  scales with that number. Stalls and memory are not counted. **Too low:** in
  session 1 `gemm_q4_0_i32` measured 46, above its ceiling of 32.
- **Memory:** each weight is read from DRAM once per dispatch and token group.
  Per 1 GB/s: `Q4_0` 1.6, `Q8_0` 0.89, `TQ1_0` 4.6 G weights/s for one token;
  4 times that for a 4-token `Q4_0`/`Q8_0` batch. `bench` reports GB/s on
  `dot_f32` in the same session.

The real rate is below the smaller of the two.

CPU for comparison: SmolLM2-135M `Q4_0`, Android, 4 workers, decode 131.5 tok/s
(`docs/STATUS.md`, measured 2026-12-15). With about 135 million weights that is
about **18 G weights/s** for the whole forward pass. It implies at least 10 GB/s
of weight traffic, so a GPU decode that only reads memory as fast as that cannot
beat it. No comparable per-weight CPU figure exists here for `Q8_0` or `TQ1_0`.

| `Q4_0`, one token | G weights/s |
|---|---|
| CPU, measured (whole model) | about 18 |
| GPU `_i32`, issue ceiling (estimate) | 26 |
| GPU `_dp2`, issue ceiling (estimate) | 72 |
| GPU, memory ceiling per 10 GB/s (estimate) | 16 |

So the plain kernel has little room to beat the CPU even at its ceiling, and
`dp2acc` matters. Only the phone can say more.

## Open

- Everything on the GPU: correctness, `dp2acc`, float behaviour, speed.
- The kernels are simple: no subgroup sharing of activations, one row per
  invocation.
- `TQ1_0` `_dp2` uses 21 to 32 full registers, which limits waves in flight.
- `bench` stops submitting after 55 s; with a slow GPU later rows report "no
  time left".
- `docs/phase26/REFERENCE-EXECUTION.md` still lists only the first seven rows.
