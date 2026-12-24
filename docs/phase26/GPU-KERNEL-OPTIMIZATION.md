# Phase 26J-9: how the kernels load the weights

Labels as in [ACCEPTANCE.md](ACCEPTANCE.md). The first set of variants ran on
the phone (ANDROID HARDWARE VERIFIED, [session 9](GPU-SESSION-9.md)). The
texel buffer kernels of (b) then ran too ([session 10](GPU-SESSION-10.md):
exact, no fault; `gemm_t2r4_tex` 170 and 176 at 64 tokens against 136 and 146
with global loads). The kernels of (d) are HOST TESTED and CROSS-COMPILED only,
**not run on a GPU**.

## What session 9 showed

- 2-bit ternary: one token 56.8 and 64.4 G weight-tokens/s on Loyal's two
  shapes against 37.7 and 41.0 with `TQ1_0`; 64 tokens 136 and 157 against 70
  and 76.
- `gemv_tq1_load` is as slow as its kernel and `gemv_q4_load` nearly so:
  loading limits those two.
- Four-row `Q8_0` gains nothing; four-row `Q4_0` loses on the 576-row matrix.

## The question

Measured (ANDROID HARDWARE VERIFIED, [session 5](GPU-SESSION-5.md), halved to
count each weight once): `gemv_q4_0_dp2` about 6 G weight-tokens/s against an
issue ceiling of 72, `gemm_q4_0_dp2` 24 of 76, `gemv_q8_0_dp2` 7 of 69,
`gemv_tq1_0_dp2` 40 of 54, `gemm_tq1_0_dp2` 70 of 86.

Words loaded per second are 2.8 G for `gemv_q4_0` and 13.6 G for `gemv_tq1_0`
(rate x words per weight-token). That is not all memory traffic: most words of
the ternary kernel are activations, which every row reads again and which
cache. Weight words alone are 0.9 G and 2.2 G a second. Whether loading is the
limit is **not settled by these figures**. The load-only kernels settled it for
two kernels (above).

Global loads are slow in another measurement too: `bench` reads about 4.6 GB/s
in `dot_f32` and 2.9 GB/s in `gemv_f32` ([session 5](GPU-SESSION-5.md) raw
output).

## Loads per block, from the committed listings

`python3 tools/adreno-compiler/loads.py` (SOURCE VERIFIED). One iteration of the
innermost block loop; `ldg.4` is a global load of four words, `ldl` a shared
memory load, `isam` a texel fetch. The ceiling assumes 384 scalar issues a cycle at 670 MHz, which
is not known to be right ([GPU-KERNELS.md](GPU-KERNELS.md)), and ignores all
waiting.

| Kernel | Loads per block iteration (instruction x words) | Words per weight-token | (sy) | (ss) | Issue slots per weight-token | Issue ceiling, G weight-tokens/s |
|---|---|---|---|---|---|---|
| `gemv_q4_0_dp2` | 1 x ldg.1 1 x ldg.2 3 x ldg.4 | 0.469 | 2 | 6 | 3.56 | 72 |
| `gemm_q4_0_dp2` | 1 x ldg.1 4 x ldg.2 9 x ldg.4 | 0.352 | 8 | 13 | 3.17 | 81 |
| `gemv_q8_0_dp2` | 1 x ldg.1 1 x ldg.2 4 x ldg.4 | 0.594 | 1 | 7 | 3.78 | 68 |
| `gemm_q8_0_dp2` | 1 x ldg.1 4 x ldg.2 10 x ldg.4 | 0.383 | 7 | 16 | 3.05 | 84 |
| `gemv_tq1_0_dp2` | 3 x ldg.1 21 x ldg.4 | 0.340 | 8 | 8 | 4.77 | 54 |
| `gemm_tq1_0_dp2` | 4 x ldg.1 39 x ldg.4 | 0.312 | 9 | 11 | 2.95 | 87 |
| `gemv_q4r4_dp2` | 1 x ldg.2 7 x ldg.4 | 0.234 | 5 | 8 | 2.88 | 89 |
| `gemm_q4r4_dp2` | 2 x ldg.2 9 x ldg.4 | 0.156 | 3 | 6 | 2.04 | 126 |
| `gemv_q4r4s_dp2` | 5 x ldg.4 1 x ldl.2 2 x ldl.4 | 0.234 | 4 | 4 | 2.81 | 91 |
| `gemv_q8r4_dp2` | 1 x ldg.2 11 x ldg.4 | 0.359 | 4 | 10 | 2.65 | 97 |
| `gemm_q8r4_dp2` | 2 x ldg.2 13 x ldg.4 | 0.219 | 3 | 7 | 1.42 | 181 |
| `gemv_t2r1_dp2` | 2 x ldg.1 22 x ldg.4 | 0.352 | 13 | 8 | 2.58 | 100 |
| `gemv_t2r2_dp2` | 1 x ldg.1 1 x ldg.2 26 x ldg.4 | 0.209 | 13 | 6 | 1.49 | 173 |
| `gemv_t2r4_dp2` | 1 x ldg.1 35 x ldg.4 | 0.138 | 8 | 4 | 1.00 | 258 |
| `gemv_t2r4s_dp2` | 17 x ldg.4 1 x ldl.1 18 x ldl.4 | 0.138 | 4 | 18 | 0.98 | 262 |
| `gemm_t2r1_dp2` | 5 x ldg.1 76 x ldg.4 | 0.302 | 15 | 18 | 1.19 | 216 |
| `gemm_t2r2_dp2` | 4 x ldg.1 1 x ldg.2 80 x ldg.4 | 0.159 | 33 | 18 | 1.05 | 245 |
| `gemm_t2r4_dp2` | 2 x ldg.1 53 x ldg.4 | 0.104 | 20 | 6 | 0.88 | 292 |
| `gemv_q4_load` | 1 x ldg.1 1 x ldg.2 3 x ldg.4 | 0.469 | 1 | 6 | 2.25 | 114 |
| `gemv_q4r4_load` | 1 x ldg.2 7 x ldg.4 | 0.234 | 3 | 8 | 0.74 | 347 |
| `gemv_tq1_load` | 3 x ldg.1 21 x ldg.4 | 0.340 | 8 | 16 | 1.08 | 239 |
| `gemv_t2r4_load` | 1 x ldg.1 35 x ldg.4 | 0.138 | 11 | 12 | 0.37 | 688 |
| `gemv_q4r1_tex_dp2` | 1 x isam.4 1 x ldg.1 1 x ldg.2 2 x ldg.4 | 0.469 | 2 | 6 | 3.69 | 70 |
| `gemv_q4r4s_tex_dp2` | 4 x isam.4 1 x ldg.4 1 x ldl.2 2 x ldl.4 | 0.234 | 1 | 3 | 1.30 | 198 |
| `gemv_t2r4_tex_dp2` | 16 x isam.4 1 x ldg.1 19 x ldg.4 | 0.138 | 9 | 11 | 1.12 | 229 |
| `gemv_t2r4s_tex_dp2` | 16 x isam.4 1 x ldg.4 1 x ldl.1 18 x ldl.4 | 0.138 | 4 | 23 | 1.06 | 243 |
| `gemm_t2r2_tex_dp2` | 8 x isam.4 4 x ldg.1 1 x ldg.2 72 x ldg.4 | 0.159 | 26 | 36 | 1.07 | 241 |
| `gemm_t2r4_tex_dp2` | 16 x isam.4 2 x ldg.1 37 x ldg.4 | 0.104 | 14 | 9 | 0.94 | 274 |
| `gemv_t2r4_tex_load` | 16 x isam.4 1 x ldg.1 19 x ldg.4 | 0.138 | 3 | 14 | 0.33 | 770 |
| `gemm_t2r4t4_dp2` | 20 x ldg.4 | 0.020 | 8 | 4 | 0.18 | 1409 |
| `gemm_t2r4t4s_dp2` | 4 x ldg.4 16 x ldl.4 | 0.020 | 1 | 4 | 0.18 | 1440 |
| `gemm_t2r4t4_tex_dp2` | 16 x isam.4 4 x ldg.1 73 x ldg.4 | 0.088 | 38 | 24 | 0.86 | 298 |
| `gemm_t2r4t4s_tex_dp2` | 16 x isam.4 1 x ldg.4 4 x ldl.1 72 x ldl.4 | 0.088 | 4 | 23 | 0.77 | 336 |
| `gemm_t2r4t4sw_tex_dp2` | 16 x isam.4 1 x ldg.4 4 x ldl.1 72 x ldl.4 | 0.088 | 4 | 23 | 0.77 | 336 |
| `gemv_t2r4sw_tex_dp2` | 16 x isam.4 1 x ldg.4 1 x ldl.1 18 x ldl.4 | 0.138 | 4 | 23 | 1.06 | 243 |

Reading it:

- `gemv_q4_0` issues five loads (15 words) for 32 weights and waits for them
  in every block. Each fiber loads 16 weight bytes of its own row and the same
  activations as every other fiber.
- With four rows an invocation (`q4r4`) the same five-word-per-row weights
  arrive as neighbouring `vec4`s, and the activations are loaded once for four
  rows: words per weight-token halve.

## How other code loads weights

SOURCE VERIFIED.

- llama.cpp's Adreno OpenCL kernels (MIT; `ggml/src/ggml-opencl/kernels/gemv_noshuffle_q4_0_f32.cl`,
  `master`, read 2026-12-23) read weights with `read_imageui` from an
  `image1d_buffer_t`, activations with `read_imagef`, take rows interleaved, and
  broadcast an activation from one fiber to its subgroup.
- Mesa 26.3.3 ir3 (MIT) for this GPU (`a6xx_gen3`, which lacks `has_isam_v`):
  a read-only reorderable storage buffer load becomes `isam` (the texture path),
  split into **one word per instruction** (`ir3_nir.c`,
  `ir3_nir_should_scalarize_mem`: "the tex cache benefit outweighs the benefit
  of vectorizing"). Other storage buffer loads become `ldib`. A texel buffer
  fetch becomes `isam` with up to four components, which is what llama.cpp does.
  Uniform buffers become `ldc`. Our `buffer_reference` loads become `ldg`. The
  sources read here do not say which cache `ldg` goes through.

## (b) Weights through a texel buffer

Built for the weight data; scales and activations stay `ldg` or shared memory.
The shader reads `uniform usamplerBuffer` with `texelFetch`, which ir3 compiles
to `isam`, four words a fetch.

| Part | What was added |
|---|---|
| Harness | `texelFetch` from a buffer at set 0 becomes a texture slot; nothing else with descriptors is allowed |
| Package | a parameter marked as a texel buffer (16-byte aligned, read only). Only then may the code hold `isam`, and only the plain form naming declared slots |
| `drivers/adreno` | descriptor (`fdl6_buffer_view_init`, `R32G32B32A32_UINT`), samplers left zero, `SP_CS_SAMPLER_BASE`, `SP_CS_TEXMEMOBJ_BASE`, `SP_CS_TSIZE`, `CP_LOAD_STATE6` for `SB6_CS_TEX`, counts in `SP_CS_CONFIG`; order as Mesa `fd6_texture.cc` |
| `crates/kgsl` | binds it; a texel buffer's length must be a multiple of 4 words |

SOURCE VERIFIED, HOST TESTED and, since session 10, ANDROID HARDWARE VERIFIED:
the stream and the descriptor table are word
for word what Mesa's headers give at the pinned commit (`tests/mesa`), and the
GPU runs them.

Size: a texel buffer takes 2^27 texels in Turnip, 2 GB. Loyal's largest matrix
is 26 MB in the 2-bit layout, so nothing is split.

**One chunk at a time.** Written like the `ldg` kernels, the four-row ternary
`isam` kernels spill to private memory (ir3 starts all 16 fetches of a block at
once), which the runner refuses. The four chunks of a block are therefore a
loop the compiler keeps (`[[dont_unroll]]`): 16 to 32 registers, no spill, and
about a third of the instructions.

`ldib` was not taken: Mesa compiles a readonly storage buffer load to `isam`
anyway (one word each), and no source read here says `ldib` uses another cache
than `ldg`.

**Why `gemv_t2r4_load` was slower than its kernel** (SOURCE VERIFIED, from the
listing; not measured): it uses 12 registers, so nearly every load lands in the
same register and is xor-ed at once, and the next waits for it. The kernel
keeps many loads in flight. It says nothing about load speed and is dropped
from the timed run. `gemv_t2r4_tex_load` issues its fetches before the first
wait.

## (c) Activations

Constant memory cannot hold them: a compute shader has at most 256 `vec4`
(4 KiB), one Loyal token of `ffn_down` is 20 KB. Shared memory can, a tile at a
time (16 ternary or 32 `Q4_0` blocks): the `*s` variants, one token only. A
batch of 64 tokens does not fit, so batches have no shared variant. A subgroup
broadcast as in llama.cpp is another way, not built.

## Variants

Written by `gen_kernels.py` (`VARIANTS`). Same integer block sums and the same
`f32` order per row (ascending blocks), so **every word equals the existing
kernels' and the scalar backend's**. All `_dp2` ones pass the `dp2acc` source
parity check (`side/pack_side.py`, [DP2ACC-STUDY.md](DP2ACC-STUDY.md)).

| Kernels | What changes |
|---|---|
| `gemv_q4r4`, `gemm_q4r4`, `gemv_q8r4`, `gemm_q8r4` | four rows an invocation from a row-interleaved layout; batches take 2 tokens |
| `gemv_q4r4s`, `gemv_t2r4s` | the same with activations in shared memory |
| `gemv_t2r{1,2,4}`, `gemm_t2r1`, `gemm_t2r2`, `gemm_t2r4` | 2-bit ternary weights (trit + 1), unpacked by a shift and a mask; 1, 2 or 4 rows; batches take 4, 4 and 2 tokens |
| `gemv_q4_load`, `gemv_q4r4_load`, `gemv_tq1_load`, `gemv_t2r4_load`, `gemv_t2r4_tex_load` | the loads of the kernel and no maths: an xor of every word read |
| `gemv_q4r1_tex`, `gemv_q4r4s_tex`, `gemv_t2r4_tex`, `gemv_t2r4s_tex`, `gemm_t2r2_tex`, `gemm_t2r4_tex` | the weights from a texel buffer; same layouts and words as without `_tex` |
| `gemm_t2r4t4`, `gemm_t2r4t4_tex` | four rows and four tokens an invocation |
| `gemm_t2r4t4s`, `gemm_t2r4t4s_tex` | the same with the four tokens' activations of a tile in shared memory (19.5 KB of 32) |
| `gemm_t2r4t4sw_tex`, `gemv_t2r4sw_tex` | 128 fibers a workgroup |

Layouts are in `crates/adreno-repack` (`t2`, `interleave_rows`).

**Memory of the 2-bit layout.** 64 data bytes and a 4-byte scale for 256
weights, 68 bytes: +21% over our `TQ1_0` GPU layout (56) and +26% over the file
(54). For Loyal's 26.9 billion weights that is about 7.1 GB against 5.9 GB and
5.7 GB (ESTIMATE, all weights taken as ternary). **A second full copy does not
fit an 8 GB phone**, and a full 2-bit copy instead of the file is doubtful. It
is for part of the model, or a machine with more memory.

`gemm_t2r2` and `gemm_t2r4` are about 2000 instructions, just inside the A650
instruction cache (127 x 16).

## Tests

HOST TESTED:

- `cargo test -p adreno-repack`: the layouts, and vector files whose expected
  words come from the scalar backend (the load kernels' from the layout).
- `tests/host_exec.py`: every shader's GLSL run as C++ over its vectors, with
  ASan and UBSan; the shared variants on 64 threads a workgroup.
- `tests/check_artifacts.py`: hashes, listings, `dp2acc` counts and parity.
- `VARIANTS_DUMP=dir cargo test small_cases` in `tools/kgsl-run`, then
  `host_exec.py dir`: the inputs and references `kgsl-run variants` builds,
  through the shader source.

None of this runs ir3 code. Float behaviour and `dp2acc` on the GPU are NOT
TESTED for the variants until the suite runs on the phone.

## The phone run

```sh
NDK=$HOME/Library/Android/sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/darwin-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$NDK/aarch64-linux-android30-clang
(cd tools/kgsl-run && RUSTFLAGS="--remap-path-prefix=$(cd ../.. && pwd)=. --remap-path-prefix=$HOME=~" \
    cargo build -j4 --release --target aarch64-linux-android)
tools/phase26/gpu-variants.sh gpu-variants-out
```

It runs the suite, then `kgsl-run variants --max-clock`: Loyal `ffn_down` and
`ffn_gate` at 1, 4, 16 and 64 tokens, ternary only and only weights four rows
side by side (with the `TQ1_0` kernels as reference), texel kernels first.
`Q4_0` and `Q8_0` are finished for now: the CPU is faster there
([session 10](GPU-SESSION-10.md)).
Each line has three repeats: the slowest
and the median in **G weight-tokens/s** from the GPU's counter, the median by
the wall clock, and the number of wrong words among eight checked.
`gemv_tq1_0_dp2` runs again last to show a change of clock or heat.

| Result | Meaning |
|---|---|
| `_tex` much faster than its twin | global loads were the limit; use the texel path |
| `_tex` about the same | the limit is elsewhere in the memory system, or both use the same path |
| `gemv_t2r4_tex_load` against `gemv_t2r4_tex_dp2` | what the maths costs on top of the fetches |
| a suite failure in a `_tex` or `_dp2` kernel | it is wrong on the GPU: do not use it |

## What an offload would need (for the owners of `crates/gpu-offload` and `crates/kgsl`)

Nothing until a variant wins. Then, for an `R`-row variant:

- Upload through `interleave_rows`: scales with unit 1, data with unit 4;
  buffer lengths use the row count rounded up to `R`. 2-bit weights through
  `adreno_repack::t2`.
- `first_row` a multiple of `R`; split rows at multiples of `64 R`; groups
  `ceil(ceil(rows / R) / 64)` and `ceil(tokens / per)`.
- A CPU share of the rows must also start at a multiple of `R`.
- Shared memory needs nothing new in `kgsl`.
- A `_tex` kernel needs nothing more: `kgsl` binds the data buffer as the
  texel buffer. Its length must be a multiple of 4 words. A test simulator that
  reads buffer addresses from the push block must read this one from the
  descriptor table (`tools/kgsl-run/src/sim.rs`).

## (d) More work per invocation

All on one weight layout (2-bit, rows interleaved by four), so one copy would
serve prefill and decode. Their speed is NOT TESTED.

- With the chunk loop kept, four rows and four tokens fit: 32 registers, or 48
  with shared activations, no spill, about 1500 instructions (3601 unrolled).
- Shared activations hold one tile of 16 blocks for each of the four tokens.
- A 128-wide workgroup still runs as 64-fiber waves here (the compiler's
  choice).
- Subgroup broadcast of activations was not built: it needs subgroup support in
  the harness and the package, and shared memory already loads them once.

`loads.py` counts for the looped kernels are one pass of the block loop with
the chunk loop taken four times; its issue ceilings are estimates.
## What bounds one token (`kgsl-run limit`)

Session 10: one ternary token stayed at 60 to 65 G weight-tokens/s however the
kernel was written. The 2-bit layout reads 68 bytes of weights and scales for
256 weights, so 62 G weight-tokens/s is 16.5 GB/s.

First run (ANDROID HARDWARE, session 11, `evidence-gpu11/limit`; all sampled
words right):

| Measurement | ffn_down | ffn_gate |
|---|---:|---:|
| one token, weights inside 18 KB (down) or 5 KB (gate) | 250 | 321 |
| weights inside 300 KB / 87 KB | 229 | 301 |
| whole matrix | 55.7 (14.8 GB/s) | 65.2 (17.3 GB/s) |

Pure streaming over 64 MB: 34 to 37 GB/s with 1 K fibers, 31 with 4 K, 20 to 21
with 16 K. So **memory limits one token, not arithmetic**, and the kernel gets
about half of the best pattern.

**How many streams are open** (ESTIMATE: it assumes a shader core holds as many
workgroups as its 32 KB of shared memory allows, on 3 cores). In
`gemv_t2r4s_tex` each fiber walks one row group (4 rows, 256 bytes a block,
17 KB a row group for ffn_down, 5 KB for ffn_gate), plus its scales. Its
4.9 KB of shared memory allows 6 workgroups a core: 1152 streams. The stream
kernel's "front" pattern is not that: all its fibers sweep one front. Its new
"runs" pattern (each fiber reads its own run) is the fair comparison.

**Variants** (same layout, same words; built, HOST TESTED, not yet run):

| Kernel | Change | Streams (ESTIMATE) |
|---|---|---:|
| `gemv_t2r4s_tex_dp2` | reference, run first and last | 1152 |
| `gemv_t2r4p16_tex_dp2`, `p32` | 16 or 32 KB of shared memory declared, so fewer workgroups run at once | 384, 192 |
| `gemv_t2r4g_tex_dp2` | a workgroup reads runs of 16 consecutive blocks of 4 row groups; each term goes through shared memory and the row's fiber adds them in block order | 36 |
| `gemv_t2r4gp_tex_dp2` | both | 12 |

The integer block sums and the float order are those of the reference: a row's
terms are added block by block by one fiber.

`limit` also repeats the window and size probes (`gemv_t2r4m_tex_dp2` with its
weights confined to 1, 16, 256 row groups or all; the reference over fewer rows
and in 4 and 16 dispatches). It reports the slowest and the median of three
repeats, and checks every row of the pattern kernels.

```sh
tools/phase26/gpu-limit.sh gpu-limit-out   # after the same Android build
```

**A smaller layout, if memory is the limit** (ESTIMATE): 1.6 bits a weight is
what the file already is (`TQ1_0`, five trits a byte). Our 13-word `TQ1_0`
blocks are 56 bytes against 68, so at most **+21%**, and only if unpacking were
free; today `TQ1_0` unpacking makes its kernel the slower one (38 to 41).
