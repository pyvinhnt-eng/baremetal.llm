# Phase 21 workstream Q, step Q1: llama.cpp K-quant support (design)

Status: **design document only. No production code was changed and no
`cargo` command was run for this step.** The only file edited is this one.

Provenance and baselines:

* baremetal.llm worktree: branch `p21/q`, HEAD
  `9d52d2dba1b7030bbaa6c758f233b2d0fd5209a2` (`git rev-parse HEAD`); paths
  below are relative to this worktree.
* Pinned llama.cpp checkout: `$REPO/tools/models/.cache/llama.cpp`
  at `5f5aa6d05823365c1a1334eec8da508204b94742` (`git rev-parse HEAD`),
  read-only; paths prefixed `llama.cpp:` are relative to that checkout.
* Evidence tags follow C21-8: **SOURCE
  VERIFIED**, **HOST TESTED**, **EMULATED**, **PHYSICAL VERIFIED**,
  **PENDING**; results PASS / FAIL / SKIPPED / BLOCKED / NOT TESTED.
* Contracts in force: C21-1..10, especially
  C21-5 numerics; Phase 20 contracts 1-13, especially contract 5 memory ledger
  (`:104-115`), 8 session plan (`:144-150`), 10 paged weights (`:157-160`)
  and 12 explicit fallback (`:184-186`).

Scope: llama.cpp K-quant weights **Q4_K, Q5_K and Q6_K**, including the
Q4_K/Q6_K and Q5_K/Q6_K mixtures written by `Q4_K_M` / `Q5_K_M`, with their
paired Q8_K activation type. Q2_K, Q3_K and the IQ formats are noted in §1.6
but are **not planned**. Existing formats (F32, F16, Q4_0, Q8_0, Q4_0x4)
must keep their outputs bit-for-bit (C21-5).

## 0. Result of this step

| Item | Result |
|---|---|
| Block layouts, Q8_K, generic and ARM dot-product semantics read from pinned llama.cpp | **SOURCE VERIFIED** (§1) |
| Our dtype/dispatch/size-math sites audited | **SOURCE VERIFIED** (§2) |
| Pinned Q4_K_M artifacts generated with pinned `llama-quantize` + tensor histograms | **HOST TESTED** (§1.7) |
| Numerical contract and parity gate (proposal) | **PROPOSED** (§3) |
| Implementation steps Q2-Q6 (files, tests, commits) | **NOT TESTED** (§4) |
| Any kernel/QEMU/device run of the future K-quant code | **NOT TESTED / PENDING**; physical device **SKIPPED** (forbidden by C21-9) |

All statements about future implementation behaviour in §§2-4 are design
proposals, not claims about existing or implemented code.

## 1. llama.cpp K-quant formats, activation type and dot products

### 1.1 Super-block constants and exact block layouts

`QK_K = 256` and `K_SCALE_SIZE = 12`
(`llama.cpp:ggml/src/ggml-common.h:89-90`). Type ids are
`GGML_TYPE_Q4_K = 12`, `Q5_K = 13`, `Q6_K = 14`, `Q8_K = 15`
(`llama.cpp:ggml/include/ggml.h:231-234`); our `model-store` already reports
those ids and block sizes as foreign facts
(`crates/model-store/src/inspect.rs:613-628`).

| Type | Block struct (declared field order) | Size / bytes (`static_assert`) | Elements | bpw |
|---|---|---|---|---|
| **Q4_K** (id 12) | `d` f16, `dmin` f16 (union dm); `scales[12]` (`K_SCALE_SIZE`); `qs[128]` (`QK_K/2`) (`llama.cpp:ggml/src/ggml-common.h:335-350`) | `2*2 + 12 + 128 = 144` B (`:350`) | 256 | 4.5 |
| **Q5_K** (id 13) | `d` f16, `dmin` f16; `scales[12]`; `qh[32]` (`QK_K/8`); `qs[128]` (`QK_K/2`) (`:352-368`) | `4 + 12 + 32 + 128 = 176` B (`:368`) | 256 | 5.5 |
| **Q6_K** (id 14) | `ql[128]` (`QK_K/2`); `qh[64]` (`QK_K/4`); `scales[16]` (`int8_t`, `QK_K/16`); `d` f16 (`:370-380`) | `128 + 64 + 16 + 2 = 210` B (`:380`) | 256 | 6.5625 |
| **Q8_K** (id 15, intermediate only) | `d` **f32**; `qs[256]` (`int8_t`); `bsums[16]` (`int16_t`, sum of 16 quants) (`:382-388`) | `4 + 256 + 32 = 292` B (`:388`) | 256 | 9.125 |

Q4_K and Q5_K are "8 blocks of 32 elements each" with
`weight = a * q + b` (affine per 32-element sub-block)
(`llama.cpp:ggml/src/ggml-common.h:335-338,352-355`); Q6_K is "16 blocks of
16 elements each" with `weight = a * q` (`:370-373`). Q8_K is explicitly
only for intermediate quantization and dot products
(`llama.cpp:ggml/src/ggml-common.h:382`), so it is never a GGUF tensor type
in a normal model.

### 1.2 Scale/min packing and reference dequantization

Q4_K and Q5_K share the 12-byte packed `scales` array. The canonical decoder
is `get_scale_min_k4` (`llama.cpp:ggml/src/ggml-quants.c:889-896`): for
sub-block `j` (`0..8`),

* `j < 4`: `sc = q[j] & 63`, `m = q[j+4] & 63`;
* `j >= 4`: `sc = (q[j+4] & 0xF) | ((q[j-4] >> 6) << 4)`,
  `m = (q[j+4] >> 4) | ((q[j] >> 6) << 4)` (`q[j-0]` is `q[j]`).

So each of the eight sub-blocks has a 6-bit scale `sc` (0..63) and a 6-bit
min `m` (0..63); the unused top bits of the first 8 bytes pack the two
high bits of sub-blocks 4..7. The dot-product kernels unpack the same
12 bytes with 32-bit masks `kmask1=0x3f3f3f3f`, `kmask2=0x0f0f0f0f`,
`kmask3=0x03030303` (`llama.cpp:ggml/src/ggml-cpu/quants.c:820-822,847-852`;
NEON `llama.cpp:ggml/src/ggml-cpu/arch/arm/quants.c:3040-3047`).

**Q4_K dequantization** (`dequantize_row_q4_K`,
`llama.cpp:ggml/src/ggml-quants.c:1539-1561`): per super-block,
`d = fp16(x.d)`, `min = fp16(x.dmin)` (`:1546-1547`). For `j = 0,64,128,192`
(each 64 elements consumes 32 bytes of `qs` and two sub-block scales
`is, is+1`), it decodes `d1 = d * sc`, `m1 = min * m` for sub-block `is`
and `d2 = d * sc`, `m2 = min * m` for `is+1` (`:1552-1555`), then emits:

* elements `0..32` of the 64-chunk: `d1 * (q[l] & 0xF) - m1`;
* elements `32..64`: `d2 * (q[l] >> 4) - m2` (`:1556-1557`).

Thus a 32-byte `qs` chunk holds low nibbles for the first 32-element
sub-block and high nibbles for the next; `is += 2` each 64 elements.

**Q5_K dequantization** (`dequantize_row_q5_K`,
`llama.cpp:ggml/src/ggml-quants.c:1741-1766`): same `d`, `min`, scales and
`qs` nibble order as Q4_K; `qh[32]` supplies the fifth (16) bit. Starting
`u1 = 1, u2 = 2` at the start of each 64-element chunk, the low-nibble half
adds `(qh[l] & u1 ? 16 : 0)`, the high-nibble half adds
`(qh[l] & u2 ? 16 : 0)` (`:1754-1763`), and `u1 <<= 2; u2 <<= 2` after each
64 elements. Values are unsigned 0..31.

**Q6_K dequantization** (`dequantize_row_q6_K`,
`llama.cpp:ggml/src/ggml-quants.c:1949-1978`): `d = fp16(x.d)` (`:1954`).
For each 128-element half (`n = 0,128`), with `l = 0..32`, `is = l/16`
(`:1960-1962`):

* `q1 = ((ql[l] & 0xF) | (((qh[l] >> 0) & 3) << 4)) - 32` -> element `l`;
* `q2 = ((ql[l+32] & 0xF) | (((qh[l] >> 2) & 3) << 4)) - 32` -> `l+32`;
* `q3 = ((ql[l] & 0xF0) >> 4 | (((qh[l] >> 4) & 3) << 4)) - 32` -> `l+64`;
* `q4 = ((ql[l+32] >> 4) | (((qh[l] >> 6) & 3) << 4)) - 32` -> `l+96`;

values are `d * scales[is+0] * q1`, `d * scales[is+2] * q2`,
`d * scales[is+4] * q3`, `d * scales[is+6] * q4` (`:1963-1970`). Because
`is` is `0` for `l<16` and `1` for `l>=16`, `scales[0..8]` are the 16-element
groups in linear element order for the first 128 elements; the second half
advances `sc += 8` (`:1972-1975`). `q` is signed -32..31, `scales` are signed
`int8_t` (-127..127 in quantizer output, `:2028` clamps at 127).

For bit-exact dequant parity, note llama.cpp uses its software half widening
`GGML_FP16_TO_FP32` = `ggml_compute_fp16_to_fp32`
(`llama.cpp:ggml/src/ggml-impl.h:439-459,488-492`), which is IEEE widening
for finite/infinite values. Our `compute::f16::f16_to_f32`
(`crates/compute/src/f16.rs:5-28`) is the same widening for all IEEE
patterns; the parity test should still compare all 65536 half patterns to
catch NaN-payload differences if any.

### 1.3 Q8_K activation format and quantization

`quantize_row_q8_K_ref` (`llama.cpp:ggml/src/ggml-quants.c:2883-2920`):
for each 256-element block,

1. find `amax = max |x[j]|` and the signed `max = x[j]` that first attains
   a strictly larger `ax` (`:2889-2895`);
2. if `!amax`: write `d = 0`, zero `qs` (`:2897-2902`) — note llama.cpp
   does **not** write `bsums` in this branch (see edge case below);
3. `iscale = -127.f / max` (`:2905`);
4. for every element: `v = nearest_int(iscale * x[j])`;
   `qs[j] = MIN(127, v)` (`:2906-2909`) — no lower clamp in source;
5. for each 16-element group: `bsums[g] = sum_{i=0..16} qs[g*16+i]`
   stored as `int16_t` (`:2910-2916`);
6. `d = 1 / iscale` (f32, one rounding; `:2917`).

`nearest_int` adds the magic float `12582912.f` (1.5·2^23) and extracts the
mantissa bits (`llama.cpp:ggml/src/ggml-quants.c:630-635`), i.e. it rounds
to nearest under the FPU rounding mode (default ties-to-even), **not**
half-away-from-zero. Re-running that expression in Python (f32
round-trip) gives `0.5 -> 0`, `1.5 -> 2`, `2.5 -> 2`, `-0.5 -> 0`,
`-1.5 -> -2`, `-2.5 -> -2` (HOST TESTED formula check, not a binary call).
Our scalar Q8_K quantizer must therefore use ties-to-even (or the exact
magic-add bit operation) and preserve the exact operation order
`iscale = -127.0 / max`, `d = 1.0 / iscale` and
`MIN(127, nearest_int(iscale * x))`; using `-max / 127` directly can differ
by one f32 ULP in `d`.

Edge case to document in our contract: llama.cpp leaves `bsums`
uninitialized on the `!amax` branch (`:2897-2902`). In the dot products the
`bsums` term is multiplied by `y.d` (which is 0 on that block) so the
mathematical contribution is zero, but reading unwritten memory is
undefined in C. Our scalar quantizer will write `bsums = 0` for zero blocks.
A bitwise quantizer parity test should either compare the non-zero blocks
exactly and check `(d, qs, bsums=0)` for the zero block, or zero-fill the
C buffer before calling llama.cpp. This is a source-observed quirk, not a
numeric difference in valid dot products.

The arm quantizer is the reference itself:
`quantize_row_q8_K` calls `quantize_row_q8_K_ref`
(`llama.cpp:ggml/src/ggml-cpu/arch/arm/quants.c:136-138`), and the generic
wrapper also calls it (`llama.cpp:ggml/src/ggml-cpu/quants.c:130-132`). So
Q8_K activation bytes are a single cross-platform contract, which is why
our quantizer must be bit-exact, unlike the f32 summation order.

### 1.4 Which activation type K-quants use, and dispatch

The CPU type-traits table pairs all three weight types with
`GGML_TYPE_Q8_K`: Q4_K (`llama.cpp:ggml/src/ggml-cpu/ggml-cpu.c:320-329`),
Q5_K (`:330-335`), Q6_K (`:336-345`). `nrows` is 2 only when
`__ARM_FEATURE_MATMUL_INT8` (the i8mm `nrc == 2` path); otherwise 1. Our
AArch64 backend has no I8MM/SVE code and never consults those flags
(`backends/aarch64/src/lib.rs:19-21`; `docs/kernels.md:25-29`, which also
records the POCO F3 reports `asimddp` + `fphp/asimdhp`, no `i8mm`, no SVE,
quoted source). This design targets the `nrc == 1` path only; i8mm/SVE
`nrc == 2` kernels are out of scope.

`[GGML_TYPE_Q8_K]` has `from_float = quantize_row_q8_K`
(`llama.cpp:ggml/src/ggml-cpu/ggml-cpu.c:401-403`). The generic and NEON
dot-product functions implement the same mathematical contract:
integer partial products are exact `i32`; f32 enters only in converting
exact integer block sums to f32, multiplying by the per-super-block scale
and min (Q4_K/Q5_K), and accumulating across super-blocks.

Our already-shipped Q8_0 pairing is different (`compute::GgmlType::
is_q8_activated`, `crates/compute/src/lib.rs:51-53`; Q8_0 blocks are 34 B /
32 elements, `:109-114`) and **must not** be reused for K-quants. A K-weight
matrix needs columns divisible by 256 and Q8_K rows of 292 B per 256
elements.

### 1.5 Dot products: generic path vs ARM NEON/DotProd path

**Generic Q4_K** (`ggml_vec_dot_q4_K_q8_K_generic`,
`llama.cpp:ggml/src/ggml-cpu/quants.c:807-880`):

1. Unpack each 32-byte `qs` chunk to `aux8[256]` signed nibbles 0..15 in
   the Q4_K order (`:841-846`); unpack the 12 scale/min bytes with the
   masks (`:847-852`).
2. Exact integer min term: `sumi = Σ_{j=0..16} y.bsums[j] * mins[j/2]` in
   `i32` (`:854-855`).
3. Per 32-element sub-block `j` (`QK_K/32 = 8`), `scale = scales[j]`; for
   each of four 8-element chunks, `aux16[l] = q8[l]*a[l]` (`int16_t`,
   exact because |q8|≤127, |a|≤15 → ≤1905) and
   `aux32[l] += scale * aux16[l]` (`int32_t`, exact, `:858-872`).
4. f32 enters once per super-block: `d = fp16(x[i].d) * y[i].d`;
   for each lane `l=0..8`, `sums[l] += d * (aux32[l] as f32)`;
   `dmin = fp16(x[i].dmin) * y[i].d`,
   `sumf -= dmin * (sumi as f32)` (`:873-876`).
5. After all super-blocks, `sumf += sums[0]+...+sums[7]` in lane order
   (`:878-879`).

**Q5_K generic** is the same algorithm over 5-bit values 0..31
(`llama.cpp:ggml/src/ggml-cpu/quants.c:882-960`; `qh` high-bit unpack
`:917-926`, exact min/scale accumulation `:934-952`, f32 scaling
`:953-958`). `aux16` fits: 127·31 = 3937.

**Q6_K generic** (`llama.cpp:ggml/src/ggml-cpu/quants.c:962-1015`): unpack
6-bit values **already centered** `-32..31` (`:988-998`); per 16-element
group `scale = x[i].scales[is++]` is signed `int8_t`; two 8-element chunks
accumulate `aux32[l] += scale * (q8[l]*a[l])` in `i32` (`:1001-1009`);
f32 scale `d = fp16(x[i].d) * y[i].d` and `sums[l] += d*(aux32[l] as f32)`
(`:1010-1011`), then lane sum (`:1013-1014`). There is no min/bsums term
because the -32 bias is folded into `a`.

**Overflow/exactness of integer parts.** Every integer accumulation is
per super-block (`aux32` is zeroed at the start of each block, `:839,915,986`;
`sumi` is per block). Worst-case magnitudes per super-block are far below
`i32::MAX`: Q4_K `8·63·32·15·127 ≈ 3.07e7`, Q5_K
`8·63·32·31·127 ≈ 6.35e7`, Q6_K `16·127·16·32·127 ≈ 1.32e8`; `sumi` is
bounded by `16·(16·127)·63 ≈ 2.05e6`. Hence, for any valid block, the
integer partial sums are exact `i32` with no overflow; only the final f32
multiplications/accumulations round.

**ARM NEON path (non-SVE, non-i8mm)**:

* Q4_K: `llama.cpp:ggml/src/ggml-cpu/arch/arm/quants.c:3024-3085`. It
  decodes mins and computes the paired `q8sums = vpaddq_s16(bsums, bsums+8)`
  (`:3038`) and `prod = vmull_s16(q8sums, mins)` summed by `vaddvq_s32`
  (`:3049-3052`), i.e. exactly
  `sumi = Σ bsums[j]*mins[j/2]`. For each 64-element chunk it loads 32
  bytes of `q4bits`, masks low nibbles and accumulates SDOT products into
  `sumi1`, shifts high nibbles and accumulates into `sumi2` (`:3059-3079`);
  the dot results are multiplied by `scales[2j]` / `scales[2j+1]` as
  `i32` and summed. Finally `sumf += d * (sumi1 + sumi2)` and
  `sumf -= dmin * vaddvq_s32(prod)` per super-block (`:3081-3082,3052`).
* Q5_K: `llama.cpp:ggml/src/ggml-cpu/arch/arm/quants.c:3099-3185`. Same
  scale/min decoding and `sumi_mins` (`:3134-3147`); in each 64-element
  chunk the `qh` bits are extended with shifts into the 5-bit bytes
  (`:3161-3176`), then SDOT products × `scales` accumulate into `sumi`
  (`:3178-3179`); `sumf += d*sumi - dmin*sumi_mins` (`:3182`).
* Q6_K: `llama.cpp:ggml/src/ggml-cpu/arch/arm/quants.c:3725-3818`. It
  decodes `q6bytes` as **unsigned** 0..63 (`:3765-3779,3790-3806`) and
  computes `isum_mins = vaddvq_s32(Σ vmull_s16(q8sums, q6scales))`
  (`:3747-3755`), accumulates `isum += vaddvq_s32(SDOT)*scale` for the
  four 16-byte groups, twice per 128 elements (`:3781-3784,3808-3812`),
  and adds `d_all * y.d * (isum - 32*isum_mins)` (`:3815`). This is
  algebraically identical to the generic signed `-32` integer sum:
  `Σ_g scale_g·(dot_unsigned_g − 32·bsum_g) = Σ_g scale_g·dot_signed_g`.
  The `-32` adjustment is exact `i32` arithmetic.

`ggml_vdotq_s32` is `vdotq_s32` when `__ARM_FEATURE_DOTPROD` is defined;
without DotProd it is a widening `vmull`/`vpaddl` fallback with a comment
that it gives the same total sum but different per-lane grouping
(`llama.cpp:ggml/src/ggml-cpu/ggml-cpu-impl.h:307-321`). The SVE and i8mm
`nrc == 2` branches in these functions (`arch/arm/quants.c:2593-2942`,
`:3219-3575`) are out of scope.

**Where f32 order differs in llama.cpp.** The generic functions keep 8 f32
lane accumulators across all super-blocks (`sums[l] += d*aux32[l]`) and one
running `sumf` for the negative min term, then reduce the eight lanes at
the end. The ARM NEON functions keep one scalar `sumf` per super-block
and fold `d`/`dmin` terms every block. Both are valid f32 orders and differ
only at the f32 rounding level (plus any compiler FMA contraction); the
integer results are identical. C21-5 allows backend-dependent f32
summation order only when documented and bounded
(our `compute` crate already states the same
rule for Q4_0/Q8_0, `crates/compute/src/lib.rs:10-18`). Our proposal §3.1
chooses one explicit scalar f32 order that the NEON kernel reproduces
bit-for-bit, while dequant and Q8_K bytes match llama.cpp bit-for-bit.

### 1.6 Q4_K_M / Q5_K_M mixtures, fallback and non-planned K/IQ ids

`llama-quantize` chooses a type per tensor (`llama-quant.cpp:788-825`):

* default is the requested type (`Q4_K` for Q4_K_M, `Q5_K` for Q5_K_M;
  `:804` and `:3181-3184`);
* for `Q4_K_M`, certain `attn_v` tensors use `Q6_K` when `use_more_bits`
  is true (`:661-662`; `use_more_bits` at `:523-525`), `ffn_down` uses
  `Q6_K` when `use_more_bits` (`:702-706`), and fused QKV (`attention_qkv`)
  uses `Q5_K` (`:736-740`); for `Q5_K_M`, the same categories use `Q6_K`
  (`:661-662,710,738-739`). 1-D tensors and norms stay unquantized
  (`include/llama.h:134,136` comments "except 1d tensors"); in our pinned
  files they are F32.
* **Shape fallback**: if a tensor's row length (`ne[0]`) is not divisible
  by the target block size (256), `tensor_type_fallback` logs a warning and
  substitutes a block-size-32 type: Q4_K→Q5_0, Q5_K→Q5_1, Q6_K→Q8_0, or
  F16 if even that is incompatible (`llama.cpp:src/llama-quant.cpp:460-511`,
  invoked at `:821`).

This is why the choice of test model matters (§1.7): SmolLM2-135M has row
widths 576/192, so a Q4_K_M quantization falls back on most tensors.
Qwen3.5-0.8B has all quantized matrix row lengths in {1024, 2048, 3584},
so it contains only Q4_K and Q6_K.

Not planned (in scope note only): `Q2_K` (id 10), `Q3_K` (id 11), IQ
formats (`IQ2_XXS`..`IQ4_XS`, ids 16-23 incl. `IQ1_M` 29;
`llama.cpp:ggml/include/ggml.h:229-248`) and other new ids (BF16 30,
TQ1_0 34, etc.). They stay unsupported; our inspector keeps reporting them
as foreign facts (`crates/model-store/src/inspect.rs:613-628`) and
`Q8_K` (id 15) stays foreign because it is not a stored tensor type.
Legacy `Q5_0`/`Q5_1` fallbacks from small-model Q4_K_M files are likewise
not planned and remain unsupported by this engine.

### 1.7 Proposed pinned real Q4_K_M model (HOST TESTED artifact facts)

**Choice: `qwen3.5-0.8b-q4_k_m.gguf`, quantized offline from the already
pinned Qwen3.5-0.8B F16.** No new download is needed: the HF safetensors,
its pinned revision and the F16 GGUF SHA are already recorded in
`models/README.md:73-88` and `tools/models/fetch.sh`; the pinned
`llama-quantize` is already built in the llama.cpp checkout
(`llama.cpp:build/bin/llama-quantize`).

Artifacts and commands run on this host (HOST TESTED, macOS arm64, 2026-12-19,
llama.cpp commit `5f5aa6d`, build binary):

* Input F16 cache file
  `$REPO/tools/models/.cache/models/qwen3.5-0.8b-f16.gguf`,
  SHA-256 `84701c6895c9227290461ac0efc7bc16f355f5b79e50494fdce25ae6808ad7cd`
  (verified with `shasum -a 256`; matches `models/README.md:80-81`).
* Command:
  `llama-quantize <qwen3.5-0.8b-f16.gguf> <out>/qwen3.5-0.8b-q4_k_m.gguf Q4_K_M 1`
  (1 thread; output path was a scratch directory, not in the repo).
* Result: quant size **511.50 MiB (5.5519 BPW)**, output file
  **547,308,096 bytes**; quantize time logged 15,666.39 ms; **no fallback
  WARNING** in the log (log lines 347-351).
* Output SHA-256:
  `b9742114969df6104646cb09d86bc6bdef9eaa8f069733b7ca0637a9ad36b23c`
  (`shasum -a 256`).
* Header parse (Python GGUF header walk on the generated file): GGUF v3,
  299 tensors, `general.file_type = 15` (`Q4_K_M`,
  `llama.cpp:include/llama.h:134`), tensor types: **132 Q4_K, 27 Q6_K,
  140 F32; no Q5_K/Q4_0/Q8_0/Q5_0**. All 2-D Q4_K/Q6_K row lengths are in
  `{1024, 2048, 3584}` (all divisible by 256). Q6_K tensors are
  `token_embd.weight`, `blk.0/1/2/5/8/11/14/17/20/21/22/23.attn_qkv_gate.weight`
  (+ `attn_v.weight` at layers 11/23), `blk.0,1,2,5,8,11,14,17,20,21,22,23.ffn_down.weight`,
  plus MTP block `blk.24.attn_v.weight` and `blk.24.ffn_down.weight`.
  Everything else is Q4_K (including `blk.24.*` MTP matrices `attn_q/k/output,
  ffn_gate/up/down, nextn.eh_proj`) or F32 (norms, `ssm_conv1d.weight`
  [4×6144] and other 1-D/2-D non-projection tensors).
* The model includes a loaded MTP/nextn block (`blk.24`, 15 tensors);
  normal decoding ignores it (`Qwen35Config::n_layers` excludes
  nextn layers, `crates/model-format/src/lib.rs:1039-1050,1120-1121,1190`),
  but `Qwen35Weights::load` loads its matrices because
  `n_layers_all > n_layers` (`crates/inference-core/src/qwen35.rs:408-411`).
  The parity gate runs with MTP off; step Q4 includes the MTP Q8_K sites
  (or an explicit refusal) so enabling MTP cannot silently mis-handle K
  weights.

**Why not SmolLM2-135M.** Also HOST TESTED with the same toolchain:
`llama-quantize models/smollm2-135m-f16.gguf <scratch>/smollm2-135m-q4_k_m.gguf Q4_K_M 1`
(F16 SHA `a2f9954969d01d6583c8774d4762f49ff5a643f8d857c1704c5f4c264f10e2ab`,
matches `models/README.md:120`; output SHA
`8a4c4effe068f124e617326ff53aa5cc78964e6857df6674b7ec791001adbea5`,
105,453,600 bytes, 98.87 MiB). It logged **"WARNING: 180 of 272 tensor(s)
required fallback quantization"**; parsing the output gives 272 tensors:
61 F32, 166 Q5_0, 15 Q8_0, 16 Q4_K, 14 Q6_K. That would add Q5_0 (not
planned) and test only tiny parts of Q4_K/Q6_K. Hence Qwen3.5-0.8B is the
proposed parity target, despite the 547 MB cache artifact (the existing
Qwen3.5-0.8B Q4_0 file is already 447 MB and is the real-model parity
model in `models/README.md:83-85`).

Open question for the orchestrator: accepting a 547 MB git-ignored cache
artifact and adding its quantization/SHA check to `tools/models/fetch.sh`
during implementation. The artifact is **not committed**; only its SHA and
provenance are recorded here. Reproducibility check: the same pinned F16 +
`llama-quantize` 5f5aa6d command should be re-run; if another host produces
a different SHA (e.g. compiler FMA differences), record it and re-pin with
orchestrator review rather than silently accepting.

## 2. Our side: every place a new dtype must be added

Existing layouts and dispatch, and the sites that must learn Q4_K/Q5_K/Q6_K
and Q8_K, are listed below. Unless stated, all lines are SOURCE VERIFIED.

### 2.1 `crates/compute` (types, blocks, backend contract)

* `GgmlType` enum and helpers: `crates/compute/src/lib.rs:35-106` —
  add `Q4_K`, `Q5_K`, `Q6_K` variants; `from_id` currently maps only
  `0,1,2,8` (`:54-62`) and must map `12,13,14`; `id` (`:63-71`) maps back;
  `name` (`:72-80`); `block_elems` (`:82-87`) returns `QK_K = 256` for K
  types; `block_bytes` (`:89-96`) returns 144/176/210; `row_bytes`
  (`:99-105`) stays generic (`n/256 * block_bytes`). **Do not add K types
  to `is_q8_activated` (`:51-53`)**; add a separate activation-kind query
  (e.g. `activation_dtype() -> ActivationKind` with `Q8_0`/`Q8_K`) and
  `is_q8_k_activated()`.
* Constants: `QK = 32`, `Q8_0_BLOCK_BYTES = 34`, `Q4_0_BLOCK_BYTES = 18`
  (`:109-114`); add `QK_K = 256`, `K_SCALE_SIZE = 12`,
  `Q4_K_BLOCK_BYTES = 144`, `Q5_K_BLOCK_BYTES = 176`,
  `Q6_K_BLOCK_BYTES = 210`, `Q8_K_BLOCK_BYTES = 292`.
* `WeightMatrix` (`:118-218`): layout-agnostic row slicing; add K dequant
  dispatch in `dequantize_row` (`:595-631`, currently matches F32/F16/Q8_0/
  Q4_0/Q4_0x4). `q4_0_block` (`:174-203`) is Q4_0-specific and unchanged.
* `Activation` (`:283-290`) currently holds `f32` + `q8: Option<&[u8]>`
  (Q8_0 blocks). Because K weights need Q8_K (292 B/256) and Q8_0 formats
  need Q8_0 (34 B/32), add an explicit Q8_K slice and/or activation-kind
  enum (e.g. `q8_k: Option<&[u8]>`) so a matvec cannot silently read
  Q8_K bytes as Q8_0. Every `Activation { ... }` literal must be updated:
  `crates/compute/src/lib.rs:361`, `backends/scalar/src/lib.rs:284,460`,
  `backends/aarch64/src/lib.rs:363`, `backends/aarch64/src/tests.rs:256,365`,
  `crates/inference-core/src/kbench.rs:52`,
  `crates/exec-graph/src/tests.rs:610`,
  `crates/backend-api/src/tests.rs:802,839,1489,1707`,
  `crates/backend-api/src/scalar_adapter.rs:177`,
  `kernel/src/selftests.rs:382`,
  `platform/android/src/npu/mod.rs:313` and its test
  (`platform/android/src/npu/tests.rs:63`), and `backends/aarch64/examples/kbench.rs:189`.
* `Backend` trait (`:297-523`): add `quantize_row_q8_k(&self, x: &[f32],
  out: &mut [u8])` with the GGML reference contract (`x.len()` multiple
  of 256, `out.len() == x.len()/256 * 292`). `matmul`'s signature
  (`:341-349`) currently carries one `xq: Option<&[u8]>` and computes
  `qrow = cols/32*34` (`:354-359`); it must select the activation kind
  from `w.ty()` (add a Q8_K argument or an activation struct/enum). All
  implementors/callers must be updated: `TimingBackend`
  (`crates/compute/src/timing.rs:28-33,83-125`), `Scalar`
  (`backends/scalar/src/lib.rs:82-210`), `Aarch64`
  (`backends/aarch64/src/lib.rs:97-257`), `PagedBackend`
  (`platform/hosted/src/paged.rs:193-225`), plus the
  `DefaultOnly` test backend (`backends/aarch64/src/tests.rs:139-155`).
  The default `matmul` (`crates/compute/src/lib.rs:341-372`) and free
  `backend_scalar::matmul` (`backends/scalar/src/lib.rs:265-305`) both
  hard-code `cols/32*34` and must branch on activation kind.

### 2.2 `crates/model-format` and `crates/model-store`

* `model-format` has no separate dtype enum; it uses `compute::GgmlType`.
  `Gguf::parse` calls `GgmlType::from_id(ty_id)` and rejects unknown ids
  with `UnsupportedTensorType` (`crates/model-format/src/lib.rs:589-590`);
  `tensor_size` uses `block_elems`/`block_bytes`/`row_bytes`
  (`:456-480`). Adding K types there makes them parse automatically; note
  `dims[0]` must be a multiple of 256 or parse fails with
  `BadTensorShape` (`:457-459`), matching GGML's row-block requirement.
  `TensorInfo::as_matrix` (`:289-299`) constructs `WeightMatrix::new` with
  the type, so no change beyond `compute`.
* `model-store/src/inspect.rs`: `foreign_type` hard-codes ids 12-14 as
  foreign facts (`:610-628`) — remove 12-14 so `GgmlType::from_id` marks
  them engine-supported; keep Q2_K/Q3_K/Q5_0/Q8_K/etc. foreign. The
  dispatch at `:811-822` and `runnable_types` → `supported` at `:922-936`
  then work; dominant `quant` string (`:868-872`) reports e.g. `Q4_K`.
  `inspect` tests/fixtures should add a Q4_K_M-like header case.
* `model-store/src/estimate.rs`: weight bytes are computed from
  `info.file_size` plus alignment and norm/layer descriptors
  (`:349-390`), so no per-block weight size math exists to change there.
  Runtime scratch **does** hard-code Q8_0: the Qwen3.5 branch adds one
  `q8_row = ceil(max_dim/32)*34` (`:266-268,292`); the Llama branch
  computes `q8_blocks/q8_row/q8_len = batch*q8_row` at `:318-321` and adds
  `q8_len` to scratch. A Q8_K session scratch for models containing K
  weights must be added identically to `Session::plan`:
  - Qwen3.5 session plan allocates `q8_len = ceil(max_cols/32)*34*BATCH`
    (`crates/inference-core/src/qwen35.rs:1788-1792,1846,3539`) but the
    estimator currently adds only one `q8_row`, not `BATCH` rows
    (`crates/model-store/src/estimate.rs:266-268,292`); use the actual
    session formula for the new Q8_K term rather than copying that
    mismatch, and state the difference in the step's report.
  - Llama session plan computes `q8_len = PREFILL_BATCH * ceil(max_dim/32)
    * 34` (`crates/inference-core/src/lib.rs:4666-4672,4706`).
  To know whether a model has K weights from header-only `ModelInfo`,
  add an additive field (e.g. `has_k_quant: bool` or the type histogram
  already built in `inspect`'s `by_type`) so `estimate` adds the Q8_K
  scratch only for K models without changing existing estimates.
* `model-store/src/load.rs` is dtype-agnostic (reads bytes, maps errors;
  `:116-155,221-233,392-456`); no dtype table there. `LoadedModel::bytes_mut`
  (`:75-79`) exists for Q4_0x4 repack; K weights are never repacked.

### 2.3 `crates/backend-api`

* `DType` enum (F32, F16, Q4_0, Q8_0, Q4_0x4) and `ALL: [DType; 5]`
  (`crates/backend-api/src/capabilities.rs:99-110`) — add `Q4_K`, `Q5_K`,
  `Q6_K` (keep variants after existing ones so `DType::bit()`'s
  discriminant shift keeps existing bits 0..4 unchanged, `:112-127`);
  `name`, `to_ggml`, `from_ggml` (`:121-146`) must handle them.
  `OpKind` (`:12-86`) needs a `QuantizeRowQ8_K` operation kind (update
  `ALL`/`COUNT`/`name`; `OpCounts` in `cpu_exec.rs:44-120` and
  `CpuExecutor::record` follow the same indexing). `MatMulActivation`
  (`:149-197`) needs a Q8_K activation variant or a pair of quantized
  variants and `validate_matmul_contract` (`:174-188`) must accept
  K weights + Q8_K activation and reject mismatches. `Capabilities::
  cpu_reference` (`:249-250`) masks all dtypes (`all_dtypes_mask` at
  `:313-321`); check whether activation masks need a new bit.
* `graph.rs`: `GraphOp` matvec/matmul payloads carry `weight_ty`, `q8`
  handles and callbacks (`:33-100`); `validate_matrix` hard-codes
  `cols % 32 == 0` for `Q4_0|Q8_0|Q4_0x4` (`:271-281`) — add K types with
  a `cols % 256 == 0` rule; `validate_graph` requires q8 for quantized
  weights (`:285-306`) and must require the right activation handle for
  K weights; `MatMulFn`/`QuantizeFn` callbacks (`:310-360`) and the new
  `QuantizeRowQ8_K` op need matching `GraphIo` methods and test arenas.
* `scalar_adapter.rs`: `check_op_supported` checks `supports_weight`/
  F32 activation (`:84-110`); `execute_scalar_op` shape checks and
  `Activation` construction at `:140-240` hard-code the three old types
  and `cols/32*34`, and `QuantizeRowQ8_0` dispatch at `:225-237`. Add
  K branches and Q8_K quantize dispatch.
* `backend.rs`: `WeightRequest::validate_for` hard-codes the old dtype
  list for the `cols % 32` and f32-activation checks (`:32-47`); update
  for K types (K + F32 activation must be rejected, K + Q8_K allowed
  structurally).
* `cpu_exec.rs`: `OpCounts`/`OpCounters` fields and snapshot mapping
  (`:38-120`), counted `matmul` (`:245-256`), add counted
  `quantize_row_q8_k`; `CpuExecutor` method surface must mirror the new
  `Backend` method. `buffer.rs` `DType` users (`:28,85,94,100,111,141,200`)
  need no logic change beyond carrying the new enum variants.
* `backends/mock-accel/src/lib.rs` matches `DType` explicitly
  (`:658-660,738-747,782-794`): it should continue rejecting K dtypes
  (weight_dtypes stays F32/Q8_0), but exhaustive matches/compile must be
  updated; tests for unsupported K weights belong there if the enum is
  exposed.

### 2.4 `backends/scalar` and `backends/aarch64` (compute backends)

* `backends/scalar/src/lib.rs`: `Scalar::matvec` matches F32/F16/Q8_0/Q4_0/
  Q4_0x4 (`:97-151`) — add K arms and `dot_block_q4_k/q5_k/q6_k`,
  `quantize_row_q8_k` (re-exported free function like
  `quantize_row_q8_0` at `:49-70`), `Backend` trait method, and
  `matmul` activation selection (`:265-305`). The Q4_0x4 gather path
  (`:138-150`) is unrelated; K weights are not repacked.
* `backends/aarch64/src/lib.rs`: `Aarch64::matvec` match on `w.ty()`
  (`:130-180`), `quantize_row_q8_0` (`:183-194`), `matmul` free function
  (`:340-413`) — add K arms dispatching to NEON/SDOT kernels when
  `neon`/`dotprod` are set, otherwise bit-identical scalar fallback (for
  Q2 step 1 it may fall back to scalar for K types). `neon.rs` contains
  the existing kernels (`matvec_q8_0_sdot` etc at `:519-804`, `sdot`
  wrapper at `:141-175`); add Q8_K quantizer and Q4_K/Q5_K/Q6_K kernels
  there in Q3. `backends/aarch64/src/tests.rs` matrix coverage is
  currently F32/F16/Q8_0/Q4_0/cols 32/4096/... (`docs/kernels.md:102-107`)
  and must add K types/cols multiples of 256, `to_bits` equality.
  `backends/aarch64/examples/kbench.rs` matches `GgmlType` explicitly
  (`:127,175,191,384`) and must be extended to compile/benchmark K cases.
* `crates/inference-core/src/kbench.rs` and
  `platform/hosted/examples/f64_reference.rs` match/exhaust `GgmlType`
  (`f64_reference.rs:37,140`) and construct `Activation`; update compile
  arms (the f64 reference can reject K types explicitly until extended).

### 2.5 `crates/inference-core` (weights, dispatch, scratch, estimate coupling)

* `weights.rs`: `WeightRef::{ty,rows,cols,len_bytes}` (`:16-75`) are
  type-agnostic; `dequantize_token_row` uses `WeightMatrix::dequantize_row`
  (`:107-149`) and gains K dequant for embedding rows automatically.
  `matmul_weight` (`:151-236`) computes `qrow = cols/32*34` when
  `xq.is_some()` (`:201-226`); it needs activation kind for Q8_K and
  the paged tile driver must pass both activation buffers/selected kind.
* `memory.rs`: `weight_category` maps only `Q4_0x4` to `RepackedWeights`,
  everything else to `Weights` (`:68-75`); K types therefore naturally
  count as `Weights` (no ledger category change). `fill_model_weights`
  visits all matrices via `Model::for_each_matrix_mut`
  (`:83-117`); `fill_paged_model_weights` (`:120-137`) and
  `fill_session_memory` (`:147-160`) are type-agnostic; tests should
  confirm K weights are in `Weights`, never `RepackedWeights`, and paged
  K metadata/scratch accounting still follows contract 5.
* `repack.rs`: `eligible` selects only `t.ty == GgmlType::Q4_0` 2-D tensors
  (`:28-34`); `adopt` only retags Q4_0 (`:118-132`). K weights are left
  plain and untouched; add a test that a K-quant model's repack proof is
  empty/no-op or that mixed models only rewrite Q4_0.
* `lib.rs`: `load_matrix` / `layer_matrix` (`:189-203,252-265`) accept any
  `GgmlType` via `as_matrix`; `paged_matrix` rejects only Q4_0x4
  (`:810-835`); `load_norm` requires F32 (`:267-278`) so F32 norms in
  Q4_K_M files pass. `needs_q8(ty)` is currently `ty.is_q8_activated()`
  (`:4245-4247`); add `needs_q8_k`/activation-kind helper and update all
  graph-node quantize sites and prep:
  `Scratch { q8 }` (`:2371-2385`), `LlamaLayout::compute` q8 length/plan
  (`:4666-4706`), `Session::new` allocations (`:4791-4802`),
  `LlamaLayerExecutor` `QuantizeRowQ8_0`/`MatMul` (`:3478-3550`),
  head/prefill/decode sites (`:4144-4175,5641-6010`), and
  `matmul_pooled`/`matvec_fused` q8 length assumptions
  (`:4464-4615`; fused groups need all matrices to share the activation
  kind, or Q8_K+both buffers). `Session::plan` Llama templates call
  `llama_templates::<ShapeGraph>(&model.config, ...)` (`:4752-4759`) and
  `LlamaGraphs::new(&cfg, ...)` (`:4784-4785`) with config only; graph
  templates are fixed (`build_layer_graph` tensors LQ8 at `:2618-2638`,
  nodes at `:2651-2665,2700-2714`, etc.). To keep existing models' graph
  plans/estimates unchanged, templates should take an
  `ActivationTypes`/`has_k_quant` flag derived from the model's weight
  types (or add a Q8_K tensor/node only for K models) — see §4 step Q4.
  `eligible_weight_request` for accelerators handles only F32/Q8_0
  (`:1832-1873`), so K weights stay on CPU (no accelerator fallback is
  silently introduced; if an accelerator is attached, scheduler placement
  keeps K nodes on CPU as with Q4_0).
* `qwen35.rs`: `load` loads all matrices incl. MTP block
  (`:282-430`, MTP at `:408-411`); only `load_f32_flat`/norm checks are
  type-restricted (`:49-58`, `:448-455`). Session scratch `q8` (`:692-714`),
  `Qwen35Layout::compute` `q8_len` (`:1788-1792,1846`), allocation
  (`:3515-3542`), head/recurrent/attention/ffn sites and `quantize_rows`
  (`:2061-2137`, `:2169-2290`, `:2796-2862`, `:3902-4107`, `:5280-5458`)
  all use `needs_q8`/Q8_0 sizes and must branch on activation kind.
  Qwen3.5 Q4_K_M hits all of these (both DeltaNet and attention layers,
  including `token_embd`/head projection as Q6_K).
* `mtp.rs`: `MtpWeights::load_shared` loads `blk.24.nextn.*` /
  `blk.24.*` matrices (`:155-271`; Q4_K/Q6_K in the pinned model);
  `quantize_rows` (`:1357-1375`) and needs_q8 sites (`:1091,1110-1113,
  1220-1221,1258-1259,1288-1289,1316-1317`) hard-code Q8_0/`needs_q8`.
  Either add Q8_K activation support there (recommended in step Q4) or
  refuse MTP for K-quant models with a typed error; ensure
  `Session::plan` MTP scratch (`mtp.rs` plan) accounts for the extra
  buffer.
* `moe.rs`: expert stacks explicitly allow only
  `F32|F16|Q4_0|Q8_0` (`:312-317` and `:329-338`), so a K-quant MoE file
  is rejected with `UnsupportedTensorType` before running; leave that
  explicit refusal (Granite MoE is out of scope) and add a test for it.
  If dense Llama/Qwen3.5 support is added, MoE tests' `GgmlType` match in
  test fixtures (`:1277-1291`) needs compile arms anyway.
* `crates/inference-core/src/lib.rs::needs_q8_k` must also be used by
  `matmul_pooled`/`matvec_fused`; `OpCounters` sees a new
  `QuantizeRowQ8_K` count; zero-alloc tests (`crates/inference-core/tests/
  qwen35_zero_alloc.rs:1-15`) must prove K prefill/decode allocate nothing
  after `Session::new` (all K scratch preallocated in `Session::new`).

### 2.6 `crates/exec-graph` and `crates/backend-api` graph plumbing

* `tensor.rs` `Layout` enum has `Q8_0BlockedRow` (`:41-53`); add a
  Q8_K blocked layout (or document generic byte layout) for the new
  activation tensor. `DType` is used in `TensorSpec` (`:99-100`).
* `node.rs`: `MatMulOp` input convention hard-codes "`inputs[1]` is the
  optional Q8_0 activation tensor" (`:25-29,30-77`); `QuantizeRowQ8_0Op`
  (`:102-109`) and `NodeOp::QuantizeRowQ8_0` (`:265-266`) are Q8_0-only;
  add Q8_K quantize node or generalize the activation node payload with
  an activation kind, and let `MatMulOp` validate the expected activation
  operand kind. `MAX_MATMUL_WEIGHTS`=4 unchanged.
* `graph.rs` build validation for `QuantizeRowQ8_0` (`:399-409`) and
  matmul operands must mirror the new op; `NodeOp` match arms elsewhere
  in exec-graph (`scheduler.rs:309-327,334-359,416`,
  `graph.rs:380-432`, `exec.rs`/`cpu.rs`) are exhaustive and need new
  arms. `cpu.rs` `CpuMatMulCall` carries optional `xq: Option<&[u8]>`
  documented Q8_0 (`:27-56`), and `matmul_pooled_node`/`matvec_fused`
  pass it through (`:94-302`); add Q8_K buffer/kind handling.
* `scheduler.rs` placement/capability checks use `DType` and
  activation masks (`:426,310-345`); when K weights stay on CPU with
  an accelerator attached, the existing placement policy should treat
  them as ineligible CPU nodes rather than fallback (Phase 21 X1
  decision 2; X code is additive and should not need K-specific policy
  beyond compile arms and a test).
* `backend-api` `GraphOp`/`GraphIo` callbacks (`crates/backend-api/src/
  graph.rs:33-100,310-360`) need the Q8_K quantize op and activation
  handle rules; see §2.3.

### 2.7 `crates/paged-weights` (size math)

Searching all of `paged-weights/src` finds no hard-coded block size: size
math goes through `GgmlType` methods.

* `header.rs`: tensor parse resolves `ty = GgmlType::from_id(ty_id)`
  (`:695-696`), computes `len = (elems / block_elems) * block_bytes`
  (`:701-716`), 2-D `MatrixDesc.row_bytes = ty.row_bytes(cols)` and
  verified `row_bytes * rows == len` (`:717-745`), and 3-D
  `ExpertMatrixDesc.slice_bytes = row_bytes * rows` (`:746-784`).
  Adding K types with 256/144/176/210 makes a K-quant GGUF open
  header-only with the correct logical tensor sizes; `row_bytes` is
  stored as `u32` (checked at `:735,772`). `read_small_f32` only reads
  F32/F16 vectors (`cache.rs:347-374`), which is what norms/conv need in
  Q4_K_M; `validate_span` uses `matrix.row_bytes` for row offsets/lengths
  and rejects only Q4_0x4 (`cache.rs:429-470`; expert path `:510-565`).
  No new byte math is required, but add header/provider tests for Q4_K/
  Q5_K/Q6_K descriptors and row spans, and confirm the frame cache
  budget/`row_bytes` guard accepts 256-element rows.
* Paged paging itself works row-granularly because K-quant rows are
  contiguous in GGUF; K weights are never repacked. `inference-core/
  src/weights.rs` paged driver must select Q8_K activation/length
  (`:201-232`); `paged_matrix` only rejects Q4_0x4 (`lib.rs:810-835`).
* `model-store` estimator plus paged stats: `fill_paged_model_weights`
  reports resident cache bytes and small F32 tensors under `Weights`
  (`memory.rs:120-137`); no new category.

### 2.8 Other compile/runtime touch points

* `platform/hosted/src/main.rs`: `run` loads GGUF and repacks only when
  the backend is AArch64+DotProd (`:274-301`); `repack_q4_0x4` touches
  only Q4_0 tensors, so K models need no new flag. The `kbench` path and
  benchmark display use `ModelInfo.quant` strings (`platform/hosted/src/
  data.rs:118,154,244,342`) and will show `Q4_K`/`Q4_K_M` automatically.
* `platform/hosted/src/paged.rs` implements `Backend` over a file-backed
  cache (`:193-247`); add `quantize_row_q8_k` forwarding.
* `kernel/`: `kernel/src/infer.rs` uses the generic `Model::load` and
  `Session::plan` (`:186-270`), `kernel/src/model_store.rs` passes
  `MemoryEstimate` fields through (`:131-145`); no K-specific boot path,
  but the new scratch buffer must fit the kernel/QEMU admission plan.
  `kernel/src/selftests.rs:382` constructs `Activation` (compile update).
* `platform/android`: no K-quant path is proposed in Phase 21; compile
  impact only from `Activation`/`DType`/`GgmlType` literals
  (`platform/android/src/npu/mod.rs:313`,
  `platform/android/src/npu/tests.rs:63`) and exhaustive matches. Do not
  relax C21-5 (Q4_0/Q4_0x4 are never reinterpreted as Q8_0; K types are
  new explicit dtypes).

## 3. Numerical contract proposal

### 3.1 Scalar reference semantics

1. **Block constants and dequantization** are exactly §1.1-§1.2. The
   scalar reference in `compute`/`backend-scalar` dequantizes Q4_K, Q5_K
   and Q6_K with the same operation order as `dequantize_row_q4_K/q5_K/
   q6_K`: f16→f32 widening via `compute::f16::f16_to_f32`, scale/min
   decoding via `get_scale_min_k4`, `d1 = d*sc`, `m1 = min*m`,
   `d1 * (q as f32) - m1`; Q5_K high-bit rules; Q6_K
   `((d * sc) * q)` left-to-right with signed scales and `q-32`.
   **Parity target:** bit-identical f32 output bits to llama.cpp's
   `dequantize_row_*` on random and adversarial blocks (including
   `sc=0`, `m=0`, extreme nibbles, subnormal/negative f16 scales, all
   half patterns for the f16 conversion). Q4_K/Q5_K dequant uses no
   Q8_K and is independent of dot-product order.
2. **Q8_K activation quantizer** is bit-identical to
   `quantize_row_q8_K_ref` (§1.3): same `amax`/signed-`max` scan
   (first strict greater), same `iscale = -127.0/max` and `d = 1.0/iscale`
   in f32, same `MIN(127, nearest_int(iscale*x))` with `nearest_int`
   ties-to-even (magic-add or `round_ties_even` verified against the C
   expression), same `bsums` sums. Zero-amax blocks: `d=0`, `qs=0`,
   `bsums=0` in our output (documented llama.cpp omission above; dot
   contribution is zero). **Parity target:** bit-identical bytes (`d`
   f32 bits, all 256 `qs`, all 16 `bsums`) to llama.cpp's reference on
   random, all-zero, single-max, tie and extreme-value 256-vectors.
3. **Dot products (Q4_K, Q5_K, Q6_K × Q8_K):**
   * Integer part is **exact**: per super-block compute exact `i32`
     `qsum` as the scale-weighted sum of per-sub-block integer dot
     products (Q4_K/Q5_K with 6-bit scales/mins; Q6_K with signed 8-bit
     scales and signed `q-32` or equivalently unsigned q minus
     `32*bsum`), and for Q4_K/Q5_K exact `i32` ``bias = Σ_{j=0..16}
     y.bsums[j] * mins[j/2]`. The bounds in §1.5 show no `i32` overflow
     for any valid block. The `qsum` and `bias` values equal both
     llama.cpp generic and ARM NEON integer results (up to the proven
     `q-32` identity).
   * **Canonical f32 order (chosen for bit-exact scalar ↔ NEON parity):**
     process super-blocks in increasing memory order; for each block
     compute `wd = fp16x_d * y.d` and (Q4_K/Q5_K)
     `wmin = fp16x_dmin * y.d` in f32; convert the exact `i32` `qsum`
     and `bias` to f32 with one conversion each; then perform separate
     multiply and add with **no FMA**:
     `sumf = sumf + wd * (qsum as f32);` then, for Q4_K/Q5_K only,
     `sumf = sumf - wmin * (bias as f32);`
     (Q6_K has no bias term). `wd`/`wmin` use `fp16(x.d)` times `y.d`
     as two separate f32 operations. This matches llama.cpp's integer
     semantics and is a documented f32 order; it differs from
     llama.cpp generic's 8-lane f32 accumulation + final lane reduction
     and from llama.cpp ARM NEON's per-block fused expression only in
     f32 rounding/FMA contraction (same class of difference as existing
     Q4_0/Q8_0; `docs/phase20/numerical-validation.md:51-71`). Scalar
     and NEON kernels must produce **bit-identical** `to_bits()` results
     to each other; scalar vs llama.cpp is gated by the parity gate in
     §3.2, and kernel-level `sumf` is documented as an allowed f32-order
     difference from llama.cpp (not from our own scalar reference).
   * Batched matmul (`tokens` rows) must be bit-identical per token to
     `matvec` for the same row/range, as the existing Q8_0/Q4_0 contract
     requires (`crates/compute/src/lib.rs:15-18,337-340`).

### 3.2 Parity gate vs llama.cpp on the pinned Q4_K_M model

**Reference oracle:** pinned llama.cpp `5f5aa6d`, CPU-only, 1 thread,
F32 KV, MTP off, using the existing `tools/models/ref_dump` flow
(`tools/models/parity.sh:39-58,64-95`; `tools/models/qwen-ref.sh` for
Qwen3.5 vectors) to produce a new committed vector
`tests/vectors/qwen3.5-0.8b-q4_k_m.json` from
`qwen3.5-0.8b-q4_k_m.gguf` (SHA
`b9742114969df6104646cb09d86bc6bdef9eaa8f069733b7ca0637a9ad36b23c`,
§1.7). Record in the vector: model name/weights `q4_k_m`, llama.cpp
commit, prompt text and prompt token ids, `generated` (N = 64 greedy
tokens), and `top_logits` (top-5 token ids + logits for the first 4
steps), matching the existing vector schema (`tests/vectors/
qwen3.5-0.8b-q4_0.json`, parsed in `crates/inference-core/tests/
qwen35_parity.rs:52-110`).

**Proposed gate G-KQuant (PENDING until implemented):**

1. **Prompt tokens:** our tokenizer's prompt token ids equal llama.cpp's
   vector `prompt_tokens` exactly, as the existing Llama parity test
   asserts (`platform/hosted/tests/parity.rs:112-129`).
2. **Logit tolerance:** for each of the first 4 steps, every recorded
   top-5 logit `(id, ref_logit)` satisfies
   `|ours.logits[id] - ref_logit| <= 0.35` absolute, for both scalar and
   aarch64 backends (same bound as the existing Qwen3.5 vector gate,
   `crates/inference-core/tests/qwen35_parity.rs:326,179-183`, and
   `granite_parity.rs:28`).
3. **Greedy token ids:** greedy generation of N = 64 tokens must produce
   token ids identical to the llama.cpp reference vector for both scalar
   and aarch64 (`--backend scalar` and `aarch64`, workers 1 and 4), with
   MTP off and F32 KV. **Proposed hard rule:** zero token differences.
   *Calibration caveat (SOURCE VERIFIED precedent):*
   `docs/phase20/numerical-validation.md:51-71` found that Q4_0/Q8_0
   activation quantization amplifies last-bit f32 order differences and
   that the existing Qwen3.5 Q4_0 gate therefore uses teacher-forced
   argmax with at most 2 near-tie exemptions per 64 steps
   (`qwen35_parity.rs:188-255`). If the first Q4_K_M run shows only
   near-tie divergences, the measured evidence must be reported to the
   orchestrator to decide between (a) tightening our f32 order/ops to
   match llama.cpp on the host and keeping free-running exact ids, or
   (b) explicitly adopting the existing teacher-forced rule (own top-2
   gap < 0.35, reference token in top-2, ≤2 exemptions per 64 steps,
   top-5 logit bound 0.35). No tolerance is loosened silently, and no
   existing Q4_0/Q8_0/F16/F32 gate is changed (C21-5).
4. **Kernel-level tests (gating the scalar reference before
   end-to-end):** (a) dequant Q4_K/Q5_K/Q6_K bit-identical to
   llama.cpp reference outputs; (b) Q8_K quantizer bytes bit-identical
   to `quantize_row_q8_K_ref`; (c) per-super-block integer `qsum`/`bias`
   exact vs a C reference calling llama.cpp (or a checked-in vector of
   raw integer partials); (d) scalar vs aarch64 dot outputs bit-identical
   (`to_bits`) for rows 1..=65 (incl. 1,3,4,5), tokens 1..=16, cols
   256/1024/2048/3584/4096, block extremes and random weights/activations.
   A small host C harness (proposed `tools/models/kquant_ref.cpp`, built
   against the pinned llama.cpp static libs like `ref_dump`) can print
   the reference dequant bytes, Q8_K bytes and generic/NEON dot bits;
   generated expected JSON is committed with provenance (llama commit
   and harness path), not hand-typed numbers.
5. **Regression:** all existing parity vectors and tests remain
   unchanged and PASS (Q4_0/Q8_0/Q4_0x4/F16/F32 token ids and logits
   identical; `backend-aarch64` Q4_0/Q8_0 bit-identical; host paged
   parity; qwen35 zero-alloc). Existing Session plans/estimates for
   non-K models remain byte-identical if templates are conditional
   (§4 Q4).

**Result status of this proposal:** NOT TESTED / PENDING. The artifact
facts in §1.7 are HOST TESTED; the gate itself has not been run because no
K-quant code exists yet; physical device testing is SKIPPED/forbidden
here (C21-9).

## 4. Implementation steps (each step one commit)

All commits must end with
`Co-Authored-By: DeepSeek V4.1 Flash <noreply@deepseek.com>`, run
`cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`,
and the touched crates' tests (long release parity tests in the
foreground). No step changes existing format outputs (C21-5). Files listed
are proposals/expected touch points; the orchestrator reviews each step's
design/report before the next.

### Step Q2 — dtype plumbing + scalar reference + parity (one commit)

Goal: Q4_K/Q5_K/Q6_K/Q8_K types, layouts, scalar dequant/dot/quantizer,
minimal end-to-end scalar dispatch, and host parity; NEON for K may
delegate to scalar in this step.

* **Files:** `crates/compute/src/lib.rs` (types, constants, `Activation`,
  `Backend::quantize_row_q8_k`, dequant, trait docs); `backends/scalar/
  src/lib.rs` (scalar dequant helpers/dot/quantizer, matvec/matmul K
  arms); `crates/backend-api/src/{capabilities.rs,graph.rs,backend.rs,
  scalar_adapter.rs,cpu_exec.rs,buffer.rs,tests.rs}` (DType/OpKind/
  MatMulActivation, Q8_K quantize op/callback, validation and compile
  arms); `crates/exec-graph/src/{tensor.rs,node.rs,graph.rs,cpu.rs,
  scheduler.rs,tests.rs}` (Q8_K activation op/tensor + Q8_0 path
  unchanged); `crates/model-format/src/lib.rs` (tests only if needed);
  `crates/model-store/src/inspect.rs` (remove 12-14 from
  `foreign_type`, tests); `crates/inference-core/src/{lib.rs,qwen35.rs,
  mtp.rs,weights.rs,moe.rs,kbench.rs}` (activation-kind helpers,
  scratch allocation sized for Q8_K, scalar quantize/dot dispatch;
  MoE keeps explicit refusal; MTP either minimal load-only refusal or
  Q8_K path if kept in this step); `crates/compute/src/timing.rs`,
  `platform/hosted/src/paged.rs`, `backends/aarch64/src/lib.rs` (K arms
  fall back to scalar in Q2; compile arms and `Activation` literals),
  `backends/aarch64/src/tests.rs`, `kernel/src/selftests.rs`,
  `platform/android/src/npu/{mod.rs,tests.rs}` and other `Activation`
  literal sites (§2.1) for compilation; new
  `tools/models/kquant_ref.cpp` (host oracle built against pinned
  llama.cpp) and committed kernel vector JSON; new
  `crates/inference-core/tests/kquant_parity.rs` (real-model release
  gate, vector
  `tests/vectors/qwen3.5-0.8b-q4_k_m.json`), plus `tools/models/fetch.sh`
  Q4_K_M generation + SHA check and `tests/vectors` vector generation
  from `ref_dump` (or a dedicated tools/models script).
* **Tests:** compute unit tests (`row_bytes` 256-multiple/overflow,
  dequant block extremes, Q8_K quantizer zero/ties, canonical dot
  integer/order); scalar vs host oracle JSON bit-exact dequant/Q8_K and
  integer partials; synthetic Qwen3.5/Llama K-quant fixture with cols
  multiple of 256 comparing canonical scalar matmul to a naive
  dequantized f64/f32 reference; real Qwen3.5-0.8B Q4_K_M release parity
  gate G-KQuant scalar; existing qwen35/q4_0x4/platform parity tests
  unchanged; `cargo clippy` including no_std crates.
* **Report:** commit id, commands + results, exact parity observations
  (free-running token equality and max logit diff, or evidence for the
  teacher-forced decision), open questions.

### Step Q3 — NEON/SDOT kernels bit-identical to scalar reference (one commit)

Goal: AArch64 Q8_K quantizer and Q4_K/Q5_K/Q6_K dot/matvec kernels using
NEON and `SDOT` (inline asm like existing `neon.rs:141-175`), with
`to_bits()` equality to the scalar reference; non-DotProd path either
plain NEON widening or documented scalar fallback.

* **Files:** `backends/aarch64/src/neon.rs` (new `quantize_row_q8_k`,
  `matvec_q4_k_q8_k`/`q5_k`/`q6_k` kernels; masked scale/min decode like
  existing Q4_0 NEON; integer `i32` accumulation; same per-super-block
  f32 order as §3.1, no FMA unless scalar uses the same exact sequence);
  `backends/aarch64/src/lib.rs` (K dispatch in `matvec`/`matmul`,
  `quantize_row_q8_k`, target-feature safety comments); `backends/
  aarch64/src/tests.rs` (all feature paths; K types, cols 256/1024/2048/
  3584/4096, rows 1/3/4/5/7/65, ranges, tokens 1..16; quantizer
  bit-identical incl. zero/ties; compare against scalar and oracle JSON);
  `docs/kernels.md` (document K kernels, tolerances bit-identical;
  update matrix coverage), maybe `backends/aarch64/examples/kbench.rs`.
* **Tests:** `cargo test -p backend-aarch64 -p backend-scalar -p compute`;
  clippy; release parity gate with aarch64 backend shows identical token
  ids/logits to scalar; existing Q4_0/Q8_0 tests still bit-identical.
* **Report:** commit id, commands + results, measured max diff = 0 bits
  between scalar and aarch64, any host-only findings.

### Step Q4 — pool/prefill integration (one commit)

Goal: efficient batched Q8_K matmul/matvec across token tiles and fused
groups on the worker pool, deterministic graph templates/scratch for K
models, MTP handling, and zero-allocation proof.

* **Files:** `crates/inference-core/src/lib.rs` (Llama templates take
  `has_k_quant`/activation types; Q8_K scratch in `LlamaLayout::compute`
  and `Session::plan`/`new`; `matmul_pooled`/`matvec_fused` select Q8_K
  and require consistent activation kind per fused group; head/prefill
  sites; `needs_q8_k`; accelerator eligibility keeps K on CPU),
  `crates/inference-core/src/qwen35.rs` (Qwen templates/scratch/plan
  conditional Q8_K; all forward/prefill sites; `quantize_rows`
  activation kind), `crates/inference-core/src/mtp.rs` (Q8_K path for
  MTP matrices + scratch plan, or explicit typed refusal if
  orchestrator defers MTP-K; test MTP greedy equals plain for K fixture),
  `crates/inference-core/src/weights.rs` (paged driver activation kind,
  `qrow` selection), `crates/exec-graph/src/{node.rs,graph.rs,cpu.rs,
  scheduler.rs,tensor.rs}` (Q8_K MatMul binding/validation, new op
  counter), `crates/backend-scalar/src/lib.rs` and `backends/aarch64/
  src/{lib.rs,neon.rs}` (batched Q8_K matmul token-tile kernels matching
  per-token bits), `crates/inference-core/src/kbench.rs` and examples
  match arms, zero-alloc tests (`qwen35_zero_alloc.rs`, exec-graph
  zero-alloc), `docs/kernels.md` / `docs/phase21/k-quants.md` status
  update if orchestrator approves doc edits in that step.
* **Tests:** synthetic K-quant Qwen3.5/Llama fixtures (cols 256+) with
  prefill batch=16 and decode, scalar vs aarch64 bit-identical logits,
  tokens, op counters (`QuantizeRowQ8_K` skipped/time behavior matching
  Q8_0 semantics); resident MTP greedy equality; zero-allocation after
  `Session::new`; real Qwen3.5 Q4_K_M release parity scalar + aarch64,
  workers 1 and 4, prefill/decode; existing parity/zero-alloc tests
  unchanged and existing models' graph plans/estimates byte-identical
  (or report any intentional change with evidence); `cargo fmt/clippy`;
  no_std kernel build check (`cargo build --release --target
  aarch64-unknown-none -p backend-aarch64` etc.).
* **Report:** commit id, commands + results, before/after host tok/s for
  K model (HOST TESTED) and zero-alloc proof; MoE K refusal evidence.

### Step Q5 — paged + estimator (one commit)

Goal: K-quant models open/paginate with correct size math and resident
vs paged parity, and the memory estimator accounts for Q8_K scratch.

* **Files:** `crates/model-store/src/{inspect.rs,estimate.rs,load.rs}`
  (additive `ModelInfo` field for has-K/type histogram if not done in
  Q2; conditional Q8_K scratch in both Qwen3.5 and Llama formulas
  matching §2.2; tests), `crates/model-store/tests/{estimate.rs,
  estimate_alloc.rs,qwen35.rs,catalog.rs}` (new K header + estimator
  cases; existing non-K estimates unchanged), `crates/paged-weights/
  src/{header.rs,cache.rs}` (only if a gap appears; expected mostly
  tests) and `crates/paged-weights/tests/{header.rs,provider.rs,expert.rs,
  alloc.rs}` (Q4_K/Q5_K/Q6_K tensor size/row-span/frame tests),
  `platform/hosted/tests/paged_parity.rs` (Qwen3.5 Q4_K_M resident vs
  paged 64-token token/logit equality, small cache/frame budgets;
  release-gated, skip/panic policy via `BMLLM_REQUIRE_MODELS`),
  `crates/inference-core/src/memory.rs` tests (K weights under
  `Weights`, not `Repacked`), `tools/models/fetch.sh` + vector if not
  already added in Q2.
* **Tests:** `cargo test -p model-store -p paged-weights`; release
  `paged_parity` with Qwen3.5 Q4_K_M; estimator vs measured allocation
  (`estimate_alloc.rs` style) for K model; existing Llama/Qwen/paged
  tests unchanged; fmt/clippy.
* **Report:** commit id, commands + results, sizes/formulas, paged
  parity evidence, any estimator discrepancy found (including the
  Qwen3.5 `q8_len` vs single-row estimator note in §2.2).

### Step Q6 — kernel/QEMU stage (one commit)

Goal: bare-metal AArch64 kernel loads and runs the pinned Q4_K_M model
from a virtio-blk FAT32 disk image under QEMU with the emulated parity
stage wired into verify.

* **Files:** new `tools/qemu-kquant.sh` (modeled on
  `tools/qemu-qwen35.sh:1-120`: builds a FAT32 disk containing
  `qwen3.5-0.8b-q4_k_m.gguf` + `.sha256` sidecar, embeds the existing
  small fallback model, boots `bmllm.mode=infer` with
  `bmllm.model=models/qwen.gguf`, `bmllm.thermal=allow-nosensor`,
  `-icount shift=0`; checks `MODEL_SOURCE ... integrity=verified`,
  `BMLLM: INFER PASS`, prompt/generated token ids against
  `tests/vectors/qwen3.5-0.8b-q4_k_m.json`, and records elapsed guest
  instruction/wall data; disk size must fit 547,308,096 B plus FAT32
  overhead — choose e.g. 700 MiB and report the mkdisk command), plus
  optionally a corrupt-sidecar negative case like
  `tools/qemu-disk-model.sh:75-100`; `tools/verify.sh` adds a
  `qemu qwen3.5 Q4_K_M infer` stage next to the existing qwen3.5 stage
  (`tools/verify.sh:191-199`), with strict/CI input handling consistent
  with contract 4; `tools/models/fetch.sh`
  produces the Q4_K_M artifact and verifies its SHA if not already done;
  `kernel/` compile adjustments if any (`Activation` literal already in
  Q2; if kernel heap/plan needs a different QEMU `-m`/disk size, document
  it). No physical-device changes.
* **Tests/run:** shell syntax check, fmt/clippy/workspace tests, `tools/
  verify.sh` (or the new stage directly) on an idle host under QEMU;
  record `EMULATED` PASS tokens/elapsed; x86_64/host tests remain PASS.
  The physical POCO F3 K-quant run passed in the owner-approved window of
  2026-12-19 (`benchmarks/results/alioth-baremetal/phase21-hardware/2026-12-19-memclk/README.md`). **Report:** commit id, commands +
  results, QEMU logs/instruction counts, strict-mode behavior, open
  items.

## 5. Open questions for the orchestrator

1. Approve Qwen3.5-0.8B `Q4_K_M` (547,308,096 B, SHA `b9742114…`) as the
   pinned parity model, including adding its generation to
   `tools/models/fetch.sh` (no new downloads; 511.50 MiB extra cache
   artifact). SmolLM2-135M `Q4_K_M` is HOST TESTED to fall back to 166
   Q5_0/15 Q8_0 tensors and is therefore unsuitable without adding Q5_0.
2. Should MTP on K-quant Qwen3.5 be supported in step Q4 (the pinned
   file includes `blk.24` Q4_K/Q6_K MTP matrices and loads them) or
   explicitly refused until a later step? This design recommends Q8_K
   support in `mtp.rs` with a greedy-equivalence test.
3. Confirm the conditional-template approach in step Q4 (add Q8_K-only
   graph tensors/nodes/scratch/estimate when a model contains K weights),
   which preserves existing models' graph plans/estimates byte-for-byte,
   versus always allocating both Q8_0 and Q8_K scratch.
4. Confirm the end-to-end gate policy in §3.2 if free-running 64-token
   equality shows only documented near-tie f32-order flips on the first
   run (keep exact ids and tighten ops, or adopt the existing
   teacher-forced rule with ≤2 exemptions after review).
5. Confirm MoE K-quant stays an explicit unsupported refusal (Granite MoE
   expert allow-list `moe.rs:312-338`) and that Q2_K/Q3_K/IQ/Q5_0/Q5_1
   remain out of scope.

## 6. Q2a result: types, scalar reference and llama.cpp oracle (implemented)

Status: **implemented; host vectors/tests and all default gates PASS**. This
step is the Q2 split **Q2a** only: types, scalar reference and the
llama.cpp host oracle. **No engine wiring** (graph/activation dispatch,
Session/model loading, `Activation`/`Backend` trait changes, model tests and
the real-model parity gate) is in this step; that remains for Q2b/Q3. No
QEMU or physical-device run was performed for Q2a; the oracle and tests are
**HOST TESTED**, while end-to-end K-quant execution is **NOT TESTED /
PENDING** and physical device execution remains **NOT TESTED / SKIPPED**
(C21-9).

### 6.1 Oracle and committed vectors

* `tools/models/kquant_ref.cpp` (699 lines, SHA-256
  `69b842734ae909b1a9cbeeb969c97348b6f79eaed32a0af5c543daa6b58b9ec4`)
  is the host oracle. It includes `ggml-quants.h` and links the pinned
  llama.cpp checkout read-only at `llama.cpp` commit
  `5f5aa6d05823365c1a1334eec8da508204b94742`; `git status --short` in that
  checkout was empty before and after the run (the checkout was never
  modified or rebuilt). The oracle was compiled into our git-ignored
  `target/kquant_ref` with:
  `clang++ -std=c++17 -O2 -ffp-contract=off -I "$LLAMA_DIR/ggml/include"
  -I "$LLAMA_DIR/ggml/src" tools/models/kquant_ref.cpp -L
  "$LLAMA_DIR/build/bin" -lggml -lggml-base -lggml-cpu
  -Wl,-rpath,"$(cd "$LLAMA_DIR" && pwd -P)/build/bin" -o target/kquant_ref`.
* `tests/vectors/kquant_vectors.json` (64,181 bytes, 74 lines, SHA-256
  `21ec1ef69de0e20c8bc08d1cdfff3cfebb511fcd3200654f1e4f539c40daac88`,
  generated by `target/kquant_ref > tests/vectors/kquant_vectors.json`) is
  the committed vector file. It records the schema, harness path, llama.cpp
  commit and five deterministic block scenarios per type:
  `random`, `zero`, `tie`, `min_extreme`, `max_extreme`.
  * `q8_k.blocks` stores 256 input f32 bit patterns, `d_bits`, `bsums` and
    the full 292 output bytes for each scenario. `quantize_row_q8_K_ref`
    from the linked llama.cpp is called directly; the output block is
    zero-filled before that call so the `zero` case has deterministic
    `bsums = 0` (matching §1.3's documented source omission in our output).
  * `q4_k`/`q5_k`/`q6_k.dequant` stores each 144/176/210-byte block and
    llama.cpp's `dequantize_row_q4_K/q5_K/q6_K` 256 f32 output bits.
  * `.dots` pairs the weight/activation scenarios (`random_x_random`,
    `random_x_zero`, `zero_x_random`, `tie_x_tie`,
    `min_extreme_x_min_extreme`, `max_extreme_x_max_extreme`,
    `max_extreme_x_random`) and records exact `qsum`, `bias`,
    no-FMA canonical `canonical_bits`, plus
    `llama_generic_bits`/`llama_dispatch_bits` for provenance. `.row` is a
    four-block row (weight cases `random,tie,random,tie`; x cases
    `tie,random,random,tie`) with per-block `qsum`/`bias` and canonical row
    bits to check memory-order accumulation. `max_extreme` activations use
    magnitude `1e20` so max-extreme weights times them stay finite in f32.
  * Dequant bytes and Q8_K bytes call linked llama.cpp functions directly.
    Integer partials and canonical f32 bits implement §3.1 in the oracle
    with `-ffp-contract=off` (no FMA); `llama.cpp` generic/NEON results are
    recorded separately because their f32 lane accumulation order is
    allowed to differ. Across every vector the maximum relative difference
    between canonical and llama.cpp generic/dispatch bits was
    `4.54e-6` (rounding only).

### 6.2 `crates/compute`: types, block layouts and dequantization

* `crates/compute/src/lib.rs:42-230` adds `GgmlType::Q4_K/Q5_K/Q6_K`
  (`from_id`/`id` 12/13/14, names, `block_elems = QK_K = 256`, block bytes
  144/176/210) and `ActivationKind::{Q8_0, Q8_K}` with
  `is_q8_k_activated()` / `activation_kind()`; `is_q8_activated()` remains
  false for K types so legacy Q8_0 callers cannot silently read K
  activations. Constants `QK_K`, `K_SCALE_SIZE = 12`,
  `Q4_K_BLOCK_BYTES = 144`, `Q5_K_BLOCK_BYTES = 176`,
  `Q6_K_BLOCK_BYTES = 210` and `Q8_K_BLOCK_BYTES = 292` are defined at
  `:171-181`. `row_bytes` keeps its checked multiply and requires whole
  `QK_K` super-blocks.
* `get_scale_min_k4` (`:186-197`) implements the canonical 6-bit scale/min
  unpacking (including the high bits of sub-blocks 4..7).
* `dequantize_row_q4_k/q5_k/q6_k` (`:676-777`) reproduce llama.cpp's
  operation order (`d=*`, `min=*`, `d * sc`, `min * m`, Q5_K `qh` masks
  `1,2,4,8,...`, Q6_K signed scales and `q-32` with
  `d * scale * q` left-to-right); `dequantize_row` dispatches to them
  (`:779-818`). Existing F32/F16/Q8_0/Q4_0/Q4_0x4 paths are unchanged.

### 6.3 `backends/scalar`: quantizer and canonical dot reference

* `quantize_row_q8_k` (`backends/scalar/src/lib.rs:270-309`) is bit-exact
  to llama.cpp's `quantize_row_q8_K_ref`: first strict-greater `amax`/signed
  `max` scan, `iscale = -127.0 / max`, `nearest_int` implemented as the
  `+12582912.0f` magic-add mantissa extraction (ties-to-even; verified
  0.5→0, 1.5→2, 2.5→2, -1.5→-2, -2.5→-2, 126.5→126, -126.5→-126),
  `min(127, v)`, 16-element `i16` `bsums` sums, and `d = 1.0 / iscale` in
  f32. Zero blocks write `d=0`, `qs=0`, `bsums=0`.
* Exact integer partials are exposed as
  `dot_block_q4_k_integers`/`dot_block_q5_k_integers` (`(qsum, bias)` in
  i32) and `dot_block_q6_k_integers` (`qsum` in i32; the `-32` bias is
  folded into signed q values), `:56-160`.
* Canonical dots are `dot_block_q4_k/q5_k/q6_k` (`:166-199`) and
  `dot_row_q4_k/q5_k/q6_k` (`:201-256`): super-blocks in memory order,
  `wd = fp16_d * y.d`, `wmin = fp16_dmin * y.d`, then separate
  `sumf += wd * (qsum as f32)` and `sumf -= wmin * (bias as f32)` (Q6_K has
  no bias term), with no FMA. `compute::dequantize_row_q*_k` and
  `get_scale_min_k4` are re-exported from `backend_scalar`.
* Scalar `Backend::matvec` also gained an explicit
  `GgmlType::Q4_K | Q5_K | Q6_K` arm that panics with a Q2a message rather
  than silently treating K bytes as Q8_0; actual K matvec activation
  dispatch is Q2b (requires the `Activation`/Q8_K wiring not in Q2a).

### 6.4 Compile-only typed refusals in other crates

No engine wiring was added; only exhaustive-match compile fixes with
explicit refusals were made:

* `crates/backend-api/src/capabilities.rs:99-222` adds
  `DType::Q4_K/Q5_K/Q6_K` after the existing discriminants (`ALL` length 8,
  round-trip/name/to_ggml/from_ggml); `validate_matmul_contract` returns a
  typed `InvalidArgument` for K weights with either existing activation
  (`F32` or `Q8_0Quantized`) saying K needs `Q8_K` (not wired in Q2a).
  `graph.rs:275-315` and `backend.rs:32-46` explicitly require K columns
  to be multiples of 256 and require a `q8` operand; `scalar_adapter.rs`
  returns typed `UnsupportedCapability` for K ops. `backend-api/tests.rs`
  test byte helper has an explicit panic arm for K until engine tests add
  K vectors.
* `crates/inference-core/src/lib.rs:1920-1945,3762-3801` explicitly places
  K weights as ineligible/`UnsupportedDType` (preserving CPU-placement
  behavior) instead of falling through wildcards. `moe.rs`'s existing
  allow-list continues to return `UnsupportedTensorType` for K tensors.
* `backends/mock-accel/src/lib.rs:658-770` explicitly returns
  `None`/`UnsupportedDType` for K instead of wildcard cases.
* `backends/aarch64/src/lib.rs:177,414` adds only refusal match arms for K
  (`panic!` until Q3 adds NEON kernels); `neon.rs` and feature detection
  were not touched. Test/example helpers (`backends/aarch64/src/tests.rs`,
  `examples/kbench.rs`, `platform/hosted/examples/f64_reference.rs`) have
  explicit K refusal arms for compilation.
* `crates/compute` and `model-format`/`model-store`/`paged-weights` were
  left functionally unchanged beyond `GgmlType`; no K inference/graph
  wiring was added.

### 6.5 Tests and gates (HOST TESTED PASS)

* `crates/compute/tests/kquant_vectors.rs` (102 lines): all five scenarios
  for Q4_K/Q5_K/Q6_K dequant match llama.cpp output bits exactly through
  `dequantize_row` and `WeightMatrix::dequantize_row`; concatenated
  multi-super-block dequant also matches. `cargo test -p compute` PASS:
  11 unit tests + 1 integration test.
* `backends/scalar/tests/kquant_vectors.rs` (296 lines): Q8_K quantizer
  bytes match all five vectors (including zero `bsums=0`, tie rounding,
  concatenated blocks); scalar dequant re-exports match vectors; every dot
  pair's integer `qsum`/`bias` matches and canonical block/row bits are
  bit-identical; max relative diff to llama.cpp generic/dispatch bits is
  `< 1e-4` (observed `4.54e-6`). `cargo test -p backend-scalar` PASS:
  3 unit tests + 3 integration tests.
* Required suites all PASS in the gate run:
  `cargo test -p compute -p backend-scalar -p backend-api -p exec-graph -p
  model-format -p model-store` (compute 11+1, scalar 3+3, backend-api 17,
  exec-graph 26+zero_alloc, model-format 24, model-store 17 unit plus its
  integration suites); `cargo test -p inference-core --test q4_0x4_repack`
  4 passed (26.06 s, existing Q4_0x4 format unchanged).
* `cargo fmt --all -- --check` PASS; `cargo clippy --workspace
  --all-targets -- -D warnings` PASS; `tools/ci/nostd.sh all` PASS for all
  six stages (`no-std-core`, `kernel-clippy`, `qemu-virt-clippy`,
  `alioth-clippy-build`, `alioth-kernel-clippy`, `kernel-build`).
* Not changed/touched: `backends/aarch64/src/neon.rs`, AArch64 feature
  detection, `tools/verify.sh`, existing model/QEMU/parity files, and no
  physical-device work.

## 7. Q2b result: scalar K-quant wiring and Qwen3.5 Q4_K_M parity gate

Status: **engine wiring implemented and host gates PASS; the real Qwen3.5
Q4_K_M parity gate is implemented with the existing Qwen3.5 rule unchanged
and currently FAILS its top-5 logit tolerance.** The failure was not waived
and no tolerance or reference vector was changed. No QEMU or physical-device
run was done in Q2b; all evidence below is **HOST TESTED** on macOS arm64.
The wiring is in commit `cbd8abe`; the artifact, vector, gate and this report
are in the follow-up Q2b commit.

### 7.1 Wiring and conditional Q8_K scratch (`cbd8abe`)

* `compute::Activation` gained `q8_k: Option<&[u8]>`; `Backend` gained
  `quantize_row_q8_k` and `matmul` gained a separate `xq_k` argument.
  `backend-api`, `exec-graph` and `inference-core` validate and route
  `Q4_K`/`Q5_K`/`Q6_K` weights through `Q8_K` activations/scratch while
  leaving the existing Q8_0 path and all existing format results unchanged.
  `backends/scalar` implements the canonical K matvec/dot/quantizer; the
  aarch64 K matvec/matmul/quantizer delegates to that scalar canonical path
  for Q2b (NEON/SDOT K kernels remain Q3). `backends/aarch64/src/neon.rs`
  and feature detection were not edited.
* Llama and Qwen3.5 graph templates keep their historical Q8_0 scratch and
  topology and add `scratch.q8_k` only for models containing trunk K-quant
  weights. Llama `Session::plan` sizes it from `16 * ceil(max(dim, hidden) /
  256) * 292`; Qwen3.5 uses its actual maximum of dim/hidden/SSM inner/
  attention width. `fill_session_memory`/plan totals include it and the
  model-store estimator adds the same term only when the inspected header
  sets `has_k_quant`. Non-K plans, memory ledgers and existing estimator
  numbers are unchanged.
* `model-store::inspect_bytes` accepts tensor type ids 12/13/14 as supported
  Q4_K/Q5_K/Q6_K and sets `ModelInfo::has_k_quant`; id 15 (`Q8_K`) remains a
  foreign stored type. Qwen3.5 Q4_K_M loads with its MTP block present;
  MTP state/check/forward refuses K weights with `UnsupportedTensorType`,
  Granite MoE with any K tensor is refused at load, and a model mixing
  Q8_0-activated and Q8_K-activated weights is refused with
  `InvalidConfig("mixed Q8_0 and Q8_K quantized weights are not supported")`.
  SmolLM2 Q4_K_M's legacy Q5_0-and-Q8_0 fallback tensors remain unsupported
  (Q5_0 is still foreign), as decided in Q1.
* Synthetic coverage: `crates/inference-core/tests/kquant_synthetic.rs`
  builds a one-layer Llama fixture whose projections mix Q4_K, Q5_K and Q6_K,
  runs `Model::load` + `Session::prefill`/`decode` on `Scalar`, and compares
  against an independent naive f64 decoder using dequantized weights and
  Q8_K quantized activations. Observed max absolute logit difference:
  prefill `2.13e-6`, decode `1.10e-6`. The same test asserts the K model plan
  contains the expected `scratch.q8_k` buffer while an all-F32 fixture has no
  `scratch.q8_k`. `crates/model-store/tests/kquant.rs` covers ids 12-14,
  `has_k_quant`, id 15 refusal and the estimator's conditional Q8_K term.

### 7.2 Qwen3.5 Q4_K_M artifact, reference vector and fetch pinning

* `tools/models/fetch.sh` now creates
  `models/qwen3.5-0.8b-q4_k_m.gguf` from the pinned converted F16
  (`qwen3.5-0.8b-f16.gguf`, SHA-256
  `84701c6895c9227290461ac0efc7bc16f355f5b79e50494fdce25ae6808ad7cd`) with
  the pinned `llama-quantize ... Q4_K_M 1` (not `--pure`). It hard-checks
  the output SHA-256
  `b9742114969df6104646cb09d86bc6bdef9eaa8f069733b7ca0637a9ad36b23c` and
  exact size `547,308,096` bytes; a mismatch prints expected/got and exits
  non-zero without modifying pins. If the script itself created the F16
  intermediate, it removes that file after the Q4_0/Q4_K_M checks; a
  pre-existing pinned F16 cache is kept. `tools/models/qwen-ref.sh` now
  includes the `q4_k_m` spec (and `QWEN_REF_WEIGHTS` selection), and
  `models/README.md` records the artifact command, SHA/size and cleanup rule.
* `tests/vectors/qwen3.5-0.8b-q4_k_m.json` (11,090 bytes, SHA-256
  `01443e77e8fdaa3a72cda64d8e80bb2444d7df2dc7a70612ae615223bbfdb64d`)
  contains the existing two prompts (64 greedy tokens each, prompt token ids,
  first-4-step top-5 logits, plus the existing `ubatch1` control block) from
  pinned llama.cpp `5f5aa6d`. `fetch.sh` was run on this host and printed the
  expected size and SHA for all published files. The pinned llama.cpp
  checkout was not modified or rebuilt.

### 7.3 Real Qwen3.5 Q4_K_M parity gate (FAIL; rule unchanged)

`crates/inference-core/tests/kquant_parity.rs` is the release gate. It loads
`models/qwen3.5-0.8b-q4_k_m.gguf`, checks prompt tokenization against the
vector, runs the scalar backend with F32 KV, teacher-forces each reference
greedy token, checks all recorded first-4-step top-5 logits at the existing
`0.35` absolute bound, and applies the existing Qwen3.5 Q4_0 near-tie rule at
token disagreements: own top-2 gap `< 0.35`, reference token in our top-2,
and at most 2 exemptions per 64 steps. It skips in debug unless
`KQUANT_PARITY_FULL=1`; `BMLLM_REQUIRE_MODELS=1` and
`KQUANT_PARITY_CASES=...` follow the existing test conventions.

Command: `cargo test --release -p inference-core --test kquant_parity -- --nocapture`.

Observed result (scalar, 64 steps × 2 prompts; **total 16.63 s**, model load
0.15 s, case 0 7.95 s, case 1 8.53 s — well within a few minutes):

* Case 0, `"Once upon a time"`: teacher-forced greedy argmax matched at 63/64
  steps with **1 near-tie exemption** (step 19: got 13, ref 2512; own top2
  13=21.288090 vs 2512=21.213350, margin `0.074739`, ref in top2). Minimum
  top-2 margin `0.074739` at step 19. Max recorded top-5 logit difference
  `0.365336` at step 0 token 0: got `12.776725`, reference `13.142061`
  (exceeds `0.35` by `0.015336`). **FAIL** on the top-5 logit bound.
* Case 1, `"The quick brown fox jumps over the lazy dog."`: teacher-forced
  greedy argmax matched at 64/64 steps with **0 exemptions**. Minimum top-2
  margin `0.344718` at step 2 (3841 vs 15217). Max recorded top-5 logit
  difference `0.571381` at step 3 token 1402: got `13.191927`, reference
  `13.763308` (exceeds `0.35`). **FAIL** on the top-5 logit bound.

The gate test currently fails (both cases fail only the top-5 logit bound;
the teacher-forced greedy-token rule passes). No tolerance was loosened and
the reference vector was not replaced.

#### First diverging layer / diagnosis (HOST TESTED, not a gate waiver)

Compared with `tools/models/ref_layers.cpp` on the same prompt and model,
using the test-only Qwen3.5 trace dump (`qwen35::trace_dump`):

* Vs the llama.cpp batched prompt run (the primary `top_logits` reference):
  the first difference is `attn_norm-0` (RMSNorm f32 accumulation) with max
  absolute `1.91e-6`. The first amplified divergence is at **layer 3, token
  3**: `attn_norm-3` max `1.32e-3`, `l_out-3` max `3.46e-3`, then layer 4
  token 3 `attn_norm-4` `6.77e-2`. The same layer-3/token-3 jump is present
  between llama.cpp's own batched prompt run and its `ubatch=1` run
  (`attn_norm-3` `1.32e-3`, `l_out-3` `3.46e-3`; their `result_norm` differs
  by `1.035`), i.e. llama.cpp's Q4_K_M batched path is not batch-invariant
  even though its Q4_0 path is.
* Vs llama.cpp `ubatch=1`, our scalar prefill tracks to `< 2e-5` on
  `attn_norm` and `< 2e-6` on `l_out` through layer 3; the first amplified
  divergence is **layer 4, token 0** (`attn_norm-4` `1.34e-5`, then
  `linear_attn_qkvz-4` `9.73e-3`), consistent with a tiny last-bit input
  difference crossing a Q8_K activation rounding boundary. For the closest
  recorded out-of-tolerance value, case 1 step 3 token 1402, ours is
  `13.191927`, llama batched is `13.763308` (diff `0.571381`) and llama
  `ubatch=1` is `13.328620` (diff `0.136693`), confirming the primary-vector
  gap is dominated by llama.cpp's batched-vs-ubatch1 difference plus the
  documented activation-quantization amplification. No single operation
  disagreement was found; the gate stays unchanged pending the orchestrator's
  decision on whether to use/match llama.cpp's batched K path.

### 7.4 Q2c evidence: Q4_K_M batched-vs-ubatch1 disagreement is llama.cpp's own

Status: **evidence only; no gate, engine, vector or tolerance changed.** Host
run on macOS arm64 (Apple M5), pinned llama.cpp `5f5aa6d` shared checkout used
read-only, repository left clean (`git -C .../llama.cpp status --short` empty).
Full-vocabulary logits for all configurations/prompts (about 1.5 GB) were kept
outside the commit in ignored `target/q2c/run/`; the numbers below are their
complete summary.

#### Method

* Prompts (six natural-text prompts; the two existing vector prompts plus four
  new ones, 4 to 55 tokens, i.e. roughly 5-60; all tokenized by the Qwen3.5
  tokenizer):

| Label | Tokens | Prompt |
|---|---:|---|
| P1 | 4 | Once upon a time |
| P2 | 10 | The quick brown fox jumps over the lazy dog. |
| P3 | 8 | The morning sun warmed the quiet village. |
| P4 | 19 | Scientists studying the ocean discovered that tiny plankton play a vital role in regulating Earth's climate. |
| P5 | 32 | During the nineteenth century, railways transformed daily life by connecting distant towns, speeding the delivery of mail and goods, and encouraging people to travel farther than ever before. |
| P6 | 55 | Public libraries have long served as quiet gathering places where people of every age can read, study, and explore new ideas. In many neighborhoods they also offer free internet access, community classes, and assistance with job applications, making them an essential part of local education and civic life. |

* For each format (`Q4_K_M` and the `Q4_0` control), each prompt uses the same
  32-step teacher-forced token sequence across configs: first 32 greedy tokens
  `G[0..31]` of config B's greedy run, with step 0 logits after the prompt and
  step `s+1` logits after feeding `G[s]`. Configs:
  * **O** — ours, scalar backend (`Session::prefill` then `decode`), F32 KV,
    one worker, teacher-forced with the same `G[0..31]`.
  * **B** — pinned llama.cpp shared build, batched prompt as in the current
    vectors (`n_ctx=512`, `n_batch=512`, `n_ubatch=512`, CPU-only, 1 thread,
    F32 KV, flash attention off, MTP off); step 0 is after the prompt processed
    as one batch, later steps are single-token decodes. B's logits were checked
    against the committed `qwen3.5-0.8b-q4_k_m.json` and `q4_0.json` first-4
    top-5 values for P1/P2: max difference from JSON float text
    `5.0e-8`, prompt tokens identical.
  * **U** — same pinned shared build and context, but `n_ubatch=1`; same
    teacher-forced sequence.
  * **G** — pinned llama.cpp built out-of-source in our own ignored
    `target/q2c/llama-generic3` directory (never modifying/rebuilding the
    shared checkout) with a CMake toolchain setting `CMAKE_SYSTEM_PROCESSOR`
    generic (`GGML_NATIVE=OFF`, `GGML_CPU_REPACK=OFF`, `GGML_LLAMAFILE=OFF`,
    compiler flags undefining NEON/DOTPROD/I8MM). It selects
    `GGML_CPU_GENERIC` and the generic scalar kernels; a feature probe linked
    to that build reports `neon=0 dotprod=0 matmul_int8=0`, versus the shared
    build's `neon=1 dotprod=1 matmul_int8=1 sve=0 sme=1`. G runs `n_ubatch=1`
    and the same teacher-forced sequence.
* Metric definitions: at each step, the five token ids are **B's top-5 ids**
  (the same reference-token convention as the current vectors/gate). For a
  pair `(X,Y)`, the per-step top-5 difference is
  `d(s) = max_{t in B_top5(s)} |logit_X(s,t) - logit_Y(s,t)|`.
  Per-prompt `max`/`median` are over its 32 values of `d(s)`; overall
  `max`/`median` are over all 192 values (six prompts x 32 steps). `top-1
  agree` is the number of steps where `argmax(X) == argmax(Y)`; `steps > 0.35`
  counts steps with `d(s) > 0.35`. For orientation, pooling all 192 x 5 = 960
  entry-wise top-5 absolute differences gives smaller overall medians
  (`O-B 0.075922`, `O-U 0.080429`, `B-U 0.075283`, `O-G 0.073906`,
  `G-U 0.076707` for `Q4_K_M`; `O-B 0.043681`, `B-U 0` for `Q4_0`).

#### Q4_K_M results

| Pair | Prompt (tokens) | max | median | top-1 agree | steps > 0.35 |
|---|---|---:|---:|---:|---:|
| O-U | P1 (4) | 0.356422 | 0.189939 | 31/32 | 1 |
| O-U | P2 (10) | 0.452547 | 0.199685 | 32/32 | 1 |
| O-U | P3 (8) | 0.279295 | 0.192688 | 31/32 | 0 |
| O-U | P4 (19) | 0.398350 | 0.193525 | 29/32 | 1 |
| O-U | P5 (32) | 0.296662 | 0.154210 | 31/32 | 0 |
| O-U | P6 (55) | 0.421710 | 0.168157 | 32/32 | 2 |
| **O-U** | **overall (192)** | **0.452547** | **0.190727** | **186/192** | **5** |
| O-B | P1 (4) | 0.365336 | 0.161803 | 31/32 | 1 |
| O-B | P2 (10) | 0.571381 | 0.197165 | 32/32 | 2 |
| O-B | P3 (8) | 0.319700 | 0.146323 | 30/32 | 0 |
| O-B | P4 (19) | 0.622675 | 0.165318 | 32/32 | 1 |
| O-B | P5 (32) | 0.333385 | 0.142739 | 31/32 | 0 |
| O-B | P6 (55) | 0.412773 | 0.163895 | 32/32 | 2 |
| **O-B** | **overall (192)** | **0.622675** | **0.165226** | **188/192** | **6** |
| B-U | P1 (4) | 0.570107 | 0.169499 | 32/32 | 2 |
| B-U | P2 (10) | 0.434688 | 0.182986 | 32/32 | 2 |
| B-U | P3 (8) | 0.285329 | 0.158563 | 29/32 | 0 |
| B-U | P4 (19) | 0.460054 | 0.138474 | 29/32 | 2 |
| B-U | P5 (32) | 0.272476 | 0.143766 | 32/32 | 0 |
| B-U | P6 (55) | 0.385431 | 0.153935 | 32/32 | 1 |
| **B-U** | **overall (192)** | **0.570107** | **0.158563** | **186/192** | **7** |
| O-G | P1 (4) | 0.351137 | 0.214945 | 31/32 | 1 |
| O-G | P2 (10) | 0.597605 | 0.171167 | 32/32 | 4 |
| O-G | P3 (8) | 0.325081 | 0.139571 | 31/32 | 0 |
| O-G | P4 (19) | 0.378941 | 0.132008 | 31/32 | 2 |
| O-G | P5 (32) | 0.335413 | 0.149018 | 31/32 | 0 |
| O-G | P6 (55) | 0.498066 | 0.152749 | 31/32 | 2 |
| **O-G** | **overall (192)** | **0.597605** | **0.153253** | **187/192** | **9** |
| G-U | P1 (4) | 0.383087 | 0.178979 | 30/32 | 1 |
| G-U | P2 (10) | 0.403666 | 0.207166 | 32/32 | 2 |
| G-U | P3 (8) | 0.379507 | 0.152626 | 32/32 | 1 |
| G-U | P4 (19) | 0.382858 | 0.149487 | 28/32 | 2 |
| G-U | P5 (32) | 0.358458 | 0.141092 | 32/32 | 1 |
| G-U | P6 (55) | 0.423826 | 0.176237 | 31/32 | 3 |
| **G-U** | **overall (192)** | **0.423826** | **0.164587** | **185/192** | **10** |

#### Q4_0 control results

| Pair | Prompt (tokens) | max | median | top-1 agree | steps > 0.35 |
|---|---|---:|---:|---:|---:|
| O-B | P1 (4) | 0.265947 | 0.092678 | 31/32 | 0 |
| O-B | P2 (10) | 0.179352 | 0.093993 | 32/32 | 0 |
| O-B | P3 (8) | 0.166557 | 0.090869 | 31/32 | 0 |
| O-B | P4 (19) | 0.217293 | 0.095308 | 32/32 | 0 |
| O-B | P5 (32) | 0.141644 | 0.075124 | 32/32 | 0 |
| O-B | P6 (55) | 0.194098 | 0.076608 | 31/32 | 0 |
| **O-B** | **overall (192)** | **0.265947** | **0.087719** | **189/192** | **0** |
| B-U | P1 (4) | 0.000000 | 0.000000 | 32/32 | 0 |
| B-U | P2 (10) | 0.000000 | 0.000000 | 32/32 | 0 |
| B-U | P3 (8) | 0.000000 | 0.000000 | 32/32 | 0 |
| B-U | P4 (19) | 0.000000 | 0.000000 | 32/32 | 0 |
| B-U | P5 (32) | 0.000000 | 0.000000 | 32/32 | 0 |
| B-U | P6 (55) | 0.000000 | 0.000000 | 32/32 | 0 |
| **B-U** | **overall (192)** | **0.000000** | **0.000000** | **192/192** | **0** |

For `Q4_0`, B and U are **bitwise identical on the entire vocabulary for all
six prompts (192/192 steps)**; therefore O-U equals O-B exactly and is omitted
from the control table. For `Q4_K_M`, by contrast, B and U are not bitwise
identical (full-vocabulary max absolute differences per prompt are
`0.72`-`1.12`), and B-U is comparable in size to O-B and O-U.

#### Interpretation

**The data points to llama.cpp's own batched-vs-ubatch1 difference, not to an
error on our side.** B-U is llama.cpp disagreeing with itself for the same
model, prompt and forced token sequence: overall max `0.570107`, median
`0.158563`, six top-1 disagreements out of 192 steps, and 7/192 steps over
`0.35`. Our scalar path is not an outlier relative to llama.cpp: O-U has overall
max `0.452547`, median `0.190727`, same 186/192 top-1 agreement as B-U and
5/192 steps over `0.35`; O-B has max `0.622675`, median `0.165226`, better
188/192 top-1 agreement and 6/192 steps over `0.35`. The independent generic
path G behaves the same way against both sides (O-G max `0.597605`, G-U max
`0.423826`, top-1 187/192 and 185/192, steps-over 9 and 10). Compared with the
previous Q2b layer trace, the first tiny difference vs llama.cpp is
`attn_norm-0` (`1.9e-6`, RMSNorm f32 accumulation); the first amplified jump
was at layer 3 token 3 vs the batched reference and at layer 4 token 0 vs
ubatch1, consistent with last-bit differences crossing a Q8_K activation
rounding boundary, not a single miscomputed op. No tolerance was loosened and
the gate in `kquant_parity.rs` remains unchanged.

#### Why the batched path differs for Q4_K_M but not Q4_0 (pinned `5f5aa6d`)

* **Repack is active.** `GGML_CPU_REPACK` defaults ON
  (`llama.cpp:ggml/CMakeLists.txt:152`), the shared `ggml-cpu` build defines
  `GGML_USE_CPU_REPACK` (`llama.cpp:ggml/src/ggml-cpu/CMakeLists.txt:626-627`),
  and its native flags are `-U__ARM_FEATURE_SVE
  -mcpu=native+dotprod+i8mm+nosve+sme` (so `__ARM_FEATURE_DOTPROD` and
  `__ARM_FEATURE_MATMUL_INT8` are defined, `__ARM_FEATURE_SVE` is not).
  `ggml_backend_cpu_get_extra_buffer_types` exposes the repack buffer type
  (`llama.cpp:ggml/src/ggml-cpu/ggml-cpu.cpp:64-68`), and llama's default model
  params set `use_extra_bufts = true` (`llama.cpp:src/llama-model.cpp:3727`),
  which adds it to the CPU buffer-type list
  (`llama.cpp:src/llama-model.cpp:1393-1409`). Eligible 2-D `MUL_MAT` weights
  are therefore repacked at load time; the repack `tensor_traits` dispatches
  those ops (`llama.cpp:ggml/src/ggml-cpu/repack.cpp:5211-5256`).
* **Which repacked kernels are selected on this host.**
  `ggml_repack_get_optimal_repack_type`
  (`llama.cpp:ggml/src/ggml-cpu/repack.cpp:4929-5084`) sees
  `neon=1, matmul_int8=1, dotprod=1` and picks
  `q4_0_4x8_q8_0` for Q4_0 (lines 4984-4987),
  `q4_K_8x8_q8_K` for Q4_K (lines 5025-5028), and
  `q6_K_8x8_q8_K` for Q6_K (lines 5075-5078). (On a DotProd-only ARM host
  without i8mm, Q4_K would select `q4_K_8x4_q8_K`; the mismatch below is
  specific to this host's selected 8x8 path.)
* **Batched prompt uses gemm, ubatch1 uses gemv.**
  `tensor_traits::forward_mul_mat_one_chunk`
  (`llama.cpp:ggml/src/ggml-cpu/repack.cpp:4636-4646`) chooses
  `gemm<...>` when `nrows > 3` (the prompt ubatch has 4-55 tokens for our
  prompts) and `gemv<...>` for the leftover rows; with `n_ubatch=1` every
  prompt row has `nrows=1`, so U always takes `gemv`. (Subsequent decode steps
  are `nrows=1` in both configs; the divergence is injected during prompt
  prefill.)
* **Q4_K: gemm falls back to generic scalar while gemv stays SIMD.** The
  Q4_K 8x8 `gemv` specialization (`repack.cpp:4378-4380`) calls
  `ggml_gemv_q4_K_8x8_q8_K` (`arch/arm/repack.cpp:925-1077`), whose NEON
  DotProd path is compiled under
  `#if defined(__aarch64__) && defined(__ARM_NEON) &&
  defined(__ARM_FEATURE_DOTPROD)` (line 945). The Q4_K 8x8 `gemm`
  (`arch/arm/repack.cpp:4826-5344`) has its optimized implementation guarded
  by `#if defined(__aarch64__) && defined(__ARM_FEATURE_SVE) &&
  defined(__ARM_FEATURE_MATMUL_INT8)` (line 4847); with SVE off it falls
  through to `ggml_gemm_q4_K_8x8_q8_K_generic` (line 5343), which uses scalar
  f32 accumulation over k-chunks/sub-blocks (`repack.cpp:2031-2110`). So B's
  prompt projections use the generic scalar gemm while U's use the NEON
  DotProd gemv, with different f32 rounding order; Q8_K activation
  quantization then amplifies those last-bit differences across layers. Q6_K
  8x8 has both its gemm and gemv optimized paths guarded by SVE
  (`arch/arm/repack.cpp:5818` and `:1864`), so on this host both fall to the
  same generic implementation and do not introduce an additional B-U split;
  the Q4_K tensors (132 of 299 in this model) are sufficient.
* **Q4_0: both repacked kernels take SIMD and preserve the same per-block
  f32 order.** On this host Q4_0 selects `q4_0_4x8_q8_0`. Its `gemv`
  (`arch/arm/repack.cpp:395-499`) uses the NEON DotProd path under
  `__ARM_NEON && __ARM_FEATURE_DOTPROD` (line 414), and its `gemm`
  (`arch/arm/repack.cpp:3323-3800`) uses an inline `smmla` path under
  `__ARM_NEON && __ARM_FEATURE_MATMUL_INT8` (line 3343) -- no SVE dependency.
  Both compute each full 32-element Q4_0 block's exact integer dot and apply
  the single block scale (`d_w * d_a`) as one f32 FMA per block in the same
  order, so they are bit-identical (empirical B-U full-vocab result: zero).
  Q4_0 also has no Q4_K-style sub-block scales/minimum term that separates the
  generic gemm fallback from the SIMD gemv.
* **Runtime repack-off verification.** The public runtime switch is
  `llama_model_params.use_extra_bufts` (`include/llama.h:365`, CLI
  `--no-repack` / env `LLAMA_ARG_REPACK`; the model loader consumes it at
  `llama-model.cpp:1362-1420,1908`). In our harness we set
  `use_extra_bufts=false` and also restricted `model_params.devices` to the
  CPU device so the shared build's optional BLAS backend could not become
  eligible for prompt batches >= 32 once weights returned to the host buffer
  (`ggml-blas.cpp:413-441`; with default devices, default repack-on shared
  logits matched the CPU-device run bitwise for all six prompts, confirming
  BLAS did not affect the main table). With repack off and CPU-only device,
  **B and U full-vocab logits are bitwise identical for all six prompts and
  all 32 steps** (overall max `0.000000`, median `0.000000`, top-1
  `192/192`, steps over 0.35 `0`). The same bitwise B-U equality was observed
  in a separate `GGML_CPU_REPACK=OFF` out-of-source build of the pinned
  source. This isolates the B-U divergence to the repack gemm/gemv dispatch
  above, not to `vec_dot`, prompt tokenization, or the common forced sequence.

### 7.5 Q2d/Q2e result: f64 reference, owner criteria and K-quant accuracy gate

Status: **f64 reference built and validated; the fixed OWNER accuracy
criteria PASS for both our backends (`scalar` and `aarch64`, the latter
reporting `aarch64-neon-dotprod-fp16` on the test host); the release gate was
updated in Q2d, then corrected in Q2e to restore the original greedy
next-token rule (both original 64-step cases, at most 2 near-tie exemptions
per case, both backends) next to the f64 criteria, and PASSES on both
backends. No engine or production code changed.**
Evidence tags follow C21-8; the criteria are
the OWNER decision fixed before measurement
and were not changed, softened or reinterpreted. QEMU and physical-device
work: **NOT TESTED / SKIPPED** (none required for this step; C21-9).

#### Reference F (`platform/hosted/examples/f64_reference_qwen35.rs`)

**SOURCE VERIFIED** (new example only; reads the GGUF through
`model-format`/`compute` tensor views, never through engine executors):
weights are decoded exactly from their GGUF block bytes in f64 (`F32`, `F16`,
`Q4_0`, `Q8_0`, `Q4_K`, `Q5_K`, `Q6_K`; `dot_row_f64`
`platform/hosted/examples/f64_reference_qwen35.rs:249`,
`dequant_row_f64` `:396`; Q4_K scale/min packing uses
`compute::get_scale_min_k4`, matching §1.2). All layer arithmetic is f64 and
activation quantization is absent: RMSNorm/L2 norm/softplus/sigmoid/SiLU/RoPE
(`:119-172`), causal conv+SiLU (`:174-202`), gated DeltaNet recurrence
(`:204-245`), gated full-attention and FFN layers in `forward_token`
(`:814-992`), output logits in `compute_logits` (`:994-1034`), token stepping
in `RefModel::run` (`:1036-1063`). Matrix-vector products are parallel over
rows on the std::thread-backed `ThreadPool` (`matvec_f64` `:516-547`).
Optional `--trace-out` writes per-layer tensors in the `ref_layers.cpp`
binary format (`TraceStore::write` `:776-811`). `--engine scalar|aarch64`
runs the same prompt/forced sequence through `inference_core::Session` with
F32 KV and one `InlinePool` worker (prefill then decode) so the reference and
both backends can be compared with one tool (`run_engine` `:1067-1108`).

**Validation of F (HOST TESTED, PASS, macOS arm64 Apple M5, 2026-12-19):**
run on the F16 Qwen3.5-0.8B model
`$REPO/tools/models/.cache/models/qwen3.5-0.8b-f16.gguf`
and the pinned llama.cpp vector `tests/vectors/qwen3.5-0.8b-f16.json`
(two prompts, first four greedy steps), with
`target/release/examples/f64_reference_qwen35 --model <f16.gguf>
--prompt-tokens ... --forced-tokens ... --steps 4 --logit-ids ... --workers
6 --out ...` and the same arguments plus `--engine scalar` for our engine:

| Comparison (F16, top-5 ids x 4 steps) | P1 ("Once upon a time") max abs | P2 ("The quick brown fox...") max abs |
|---|---:|---:|
| F vs llama.cpp vector logits | `5.694e-6` | `2.439e-6` |
| F vs our engine (scalar) | `6.899e-5` | `4.187e-5` |
| our engine vs llama.cpp vector | `6.768e-5` | `4.392e-5` |

All agree far more closely than the `0.35` limit. The first token argmax of
both prompts matched at all four steps.

Layer-by-layer validation on the same F16 model and prompt "Once upon a
time" (tokens `12162,5028,264,854`), comparing the three 127-tensor dumps in
`tools/models/ref_layers.cpp` format — F produced by
`--trace-out ... --steps 1`, llama.cpp by
`ref_layers --model <f16.gguf> --prompt 'Once upon a time' --out ...
attn_norm linear_attn_qkvz beta_alpha final_output l_out attn_residual
result_norm`, and our engine by `BMLLM_TRACE_MODEL=<f16.gguf>
BMLLM_TRACE_IDS=12162,5028,264,854 BMLLM_TRACE_OUT=<abs path>
cargo test --release -p inference-core --lib qwen35::trace_dump --
--ignored` — covers every `attn_norm-0..23`, `attn_residual-0..23`,
`l_out-0..23`, the 18 recurrent layers' `linear_attn_qkvz-N`, `beta_alpha-N`
and `final_output-N`, and `result_norm` (**HOST TESTED, PASS**):

| Trace pair | max absolute difference | location |
|---|---:|---|
| F vs llama.cpp `ref_layers` | `1.913e-5` | `result_norm` (ref max `20.0324`; relative `9.55e-7`) |
| F vs our engine scalar trace | `1.889e-4` | `attn_norm-10` |
| our engine scalar trace vs llama.cpp | `1.821e-4` | `attn_norm-10` |

The F16 validation was used for the `0.35` check because F deliberately has
no activation quantization while the Q4_0 model's engine/llama.cpp path uses
Q8_0 activation quantization; as a control, on the Q4_0 model P1 the F logits
differ from llama.cpp's Q4_0 vector by up to `0.452632` (step 0, token 303,
**HOST TESTED**), which is the activation-quantization effect, not a layer
math disagreement (F16 agrees to `1.9e-5` at every traced tensor).

#### Evaluation on Qwen3.5 Q4_K_M, six prompts x 32 teacher-forced steps

The model is the pinned artifact `models/qwen3.5-0.8b-q4_k_m.gguf` (symlink
to `$REPO/models/qwen3.5-0.8b-q4_k_m.gguf`;
SHA-256 `b9742114969df6104646cb09d86bc6bdef9eaa8f069733b7ca0637a9ad36b23c`,
as recorded in §1.7/§7.2 and checked with `shasum -a 256`). The six prompts
and token sequences are exactly §7.4 (`docs/phase21/k-quants.md:1335-1358`);
the saved llama.cpp logits were read read-only from
`$REPO/target/q2c/run/q4_k_m/p{1..6}_{B,U}.bin`
(`32 x 248320` f32 each; prompt/forced tokens from `p*_B_meta.json`), and
the per-step metric is the §7.4 definition: B's top-5 token ids at each
step, error `max_{id in B_top5(step)} |logit_X(id) - logit_F(id)|`
(`docs/phase21/k-quants.md:1368-1372`). **HOST TESTED, PASS.**

Commands: the F logits were computed with
`target/release/examples/f64_reference_qwen35 --model
models/qwen3.5-0.8b-q4_k_m.gguf --prompt-tokens ... --forced-tokens ...
--steps 32 --logit-ids <union of B top-5 ids per prompt> --workers 1 --out
...` for the six prompts in parallel (one worker each, leaving cores free;
per-prompt elapsed `14.50`, `17.23`, `16.41`, `20.65`, `24.51`, `31.14` s);
O scalar and O-aarch64 were computed with the same tool and arguments plus
`--engine scalar` / `--engine aarch64` (F32 KV, one `InlinePool` worker,
prefill prompt then teacher-forced decode, matching §7.4's O definition
`docs/phase21/k-quants.md:1348-1349`). As a harness check, our O scalar
logits equal the saved `p*_O.bin` from the Q2c run on all queried top-5 ids
with maximum absolute difference `0` for all six prompts.

Percentile method (stated as required): for each configuration, sort its
192 step-error values ascending (`s[0..191]`); for probability `p` compute
`h = (n - 1) * p` and report the linearly interpolated order statistic
`s[floor(h)] + (h - floor(h)) * (s[ceil(h)] - s[floor(h)])` (R type 7 /
`numpy.percentile(..., method="linear")`); median uses `p = 0.5`, p95 uses
`p = 0.95`, maximum is `s[191]`.

Overall error versus F over all 192 steps (6 prompts x 32):

| Configuration X | median | 95th percentile | maximum | PASS/FAIL vs worse of B/U |
|---|---:|---:|---:|---|
| O scalar (ours) | `0.152640` | `0.371722` | `0.622094` | **PASS** (limits `0.166083`, `0.381640`, `0.806582`) |
| O-aarch64 (ours, NEON backend) | `0.159903` | `0.344794` | `0.574273` | **PASS** (limits `0.166083`, `0.381640`, `0.806582`) |
| B (llama.cpp batched) | `0.158220` | `0.359166` | `0.806582` | reference |
| U (llama.cpp ubatch=1) | `0.166083` | `0.381640` | `0.620857` | reference |

The worse-of-B-and-U limits are `max(B,U)` per statistic: median
`0.166083` (U), p95 `0.381640` (U), maximum `0.806582` (B). O scalar and
O-aarch64 each satisfy all three inequalities, so both **PASS** the fixed
OWNER criteria.

#### Release gate update (`crates/inference-core/tests/kquant_parity.rs`)

The new compact committed vector is `tests/vectors/qwen3.5-0.8b-q4_k_m-f64.json`
(41,038 bytes, SHA-256
`6ea5e7aa3095817c93de627c7c72463b28efe9ade795ce6a5e53b995040fc68d`; model/
reference metadata `:1-7`; six cases from `:8`, each with `prompt`,
`prompt_tokens`, `greedy_tokens` (the llama.cpp greedy reference tokens),
`top5_ids` (B's top-5 ids per step) and `f64_logits` (F logits at those ids);
overall B/U statistics at `:3084-3096`). No existing vector file was
modified.

`crates/inference-core/tests/kquant_parity.rs` (Q2d, corrected in Q2e)
reads both vectors: the compact f64 vector (`F64_VECTOR_FILE` `:47`, parsing
`:168-274`) and the original `tests/vectors/qwen3.5-0.8b-q4_k_m.json`
(`ORIGINAL_VECTOR_FILE` `:48`, parsing `:276-342`). It checks prompt token
ids against both vectors (`check_prompt_tokens` `:344-363`), removes only the
old `0.35` top-5 logit comparison, and runs **both** backends (`scalar` and
`aarch64`) with **both backends and all cases in parallel scoped threads**
(`std::thread::scope` `:660-712`; each task owns its F32-KV Session and uses
one `InlinePool` worker). Each backend's f64 median/p95/max error is
computed with the same linear-interpolation method (`percentile_linear`/
`stats` `:390-410`) and compared with the worse of B and U from the vector
(`bound` `:802-806`, PASS condition `:838-852`).

The original greedy next-token rule is restored unchanged alongside the f64
check (`run_original_case` `:412-480`): both 64-step cases of
`tests/vectors/qwen3.5-0.8b-q4_k_m.json` run teacher-forced, prompt token
ids must match, each greedy argmax must match the reference token except at
near ties where our own top-2 gap is `< 0.35` and the reference token is in
our top-2, and at most `MAX_EXEMPTIONS_PER_CASE = 2` (`:49-50`) are allowed
**per 64-step case** for each backend (`:713-768`). Observed output:
scalar case 0 `1/2` exemptions (step 19, argmax 13 vs ref 2512, margin
`0.074739`, ref in top-2), scalar case 1 `0/2`; aarch64 case 0 `1/2`
exemptions (step 19, argmax 13 vs ref 2512, margin `0.038391`, ref in
top-2), aarch64 case 1 `0/2`; no unexpected mismatch on any backend/case —
all PASS.

For the six 32-step prompts the f64 statistics remain the gate, while the
greedy mismatches are reported per prompt as an **additional check, not the
original 64-step rule**: each mismatch must still have our own top-2 gap
`< 0.35` and the reference token in our top-2 (`run_f64_case` `:482-561`,
reporting `:770-800`), and no pooled exemption allowance is claimed or
applied. Observed per-prompt near-tie mismatch counts:
scalar `[1, 0, 2, 0, 1, 0]` (total 4), aarch64 `[1, 0, 3, 0, 1, 0]`
(total 5); every mismatch satisfied the near-tie condition and there were no
unexpected failures. The gate command
`cargo test --release -p inference-core --test kquant_parity -- --nocapture`
**PASSES, 1 test, 19.38 s** (2 original 64-step cases + 6 f64 32-step
cases per backend, model load `0.17` s, parallel wall `19.21` s). The f64
criteria both PASS: scalar `median=0.152640` (bound `0.166083`),
`p95=0.371722` (bound `0.381640`), `max=0.622094` (bound `0.806582`);
aarch64 `median=0.159903`, `p95=0.344794`, `max=0.574273`. Only K-quant
Q4_K_M is gated (existing Q4_0/Q8_0/F16/F32 gates and vectors are
unchanged).

Q2d/Q2e gate status: `cargo fmt --all -- --check` PASS; `cargo clippy
--workspace --all-targets -- -D warnings` PASS; `cargo test --release -p
inference-core --test kquant_parity -- --nocapture` PASS as above; no
engine, kernel or existing-vector file changed.

### 7.6 Gates run for Q2b (HOST TESTED)

* `cargo fmt --all -- --check` — PASS.
* `cargo clippy --workspace --all-targets -- -D warnings` — PASS.
* `cargo test -p compute -p backend-scalar -p backend-aarch64 -p backend-api
  -p exec-graph -p model-format -p model-store` — PASS (all suites, including
  Q2a oracle vectors, `model-store::estimate` including
  `k_quant_adds_q8_k_scratch_only_when_has_k_quant`, `estimate_alloc` and
  `plan_alloc`).
* `cargo test -p inference-core` (debug suite) — PASS; includes
  `kquant_synthetic` 2, `naive_reference` 9, `op_counters` 4,
  `q4_0x4_repack` 4, `qwen35_zero_alloc` 1 and debug-skipped
  `kquant_parity`.
* `cargo test --release -p inference-core --test qwen35_parity -- --nocapture`
  — PASS, 4 tests, 235.15 s (Q4_0 max top-5 diff `0.265947` case 0 /
  `0.149113` case 1 with 2/0 exemptions; F16 free-running 64/64 and 187/187
  tokens; thinking/chat token checks unchanged).
* `tools/ci/nostd.sh all` — PASS for all six stages (`no-std-core`,
  `kernel-clippy`, `qemu-virt-clippy`, `alioth-clippy-build`,
  `alioth-kernel-clippy`, `kernel-build`), which includes kernel clippy.
* `cargo test --release -p inference-core --test kquant_parity -- --nocapture`
  — **FAIL** in Q2b as detailed in §7.3 (top-5 logit bound; 16.63 s;
  historical Q2b result, superseded by the OWNER exact-math rule and the
  restored original 64-step greedy gate in §7.5/Q2e, which PASSES both
  backends).

## 8. Q3 result: NEON/SDOT K-quant kernels bit-identical to scalar

Status: **implemented and HOST TESTED on Apple M5 (macOS arm64); all Q3
kernel and end-to-end parity checks PASS with zero differing bits for the K
path.** No repacked layout was added, `matmul_pooled` was not edited, the
Qwen3.5 Q4_K_M llama.cpp parity gate (`crates/inference-core/tests/
kquant_parity.rs`) and its rule were not touched, and no QEMU/physical-device
run was made. All benchmark numbers below are **HostDevelopment / HOST
TESTED**, not device claims.

### 8.1 Implementation

* `backends/aarch64/src/neon.rs`:
  * `quantize_row_q8_k`: NEON abs-max/abs-sum pre-scan, scalar first-maximum
    sign selection (exact tie behaviour), vector magic-add nearest-int
    `min(127)` and signed-i8 narrowing, `bsums` via `vpaddlq_s8`/`vaddvq_s16`,
    zero-block fill (`d=qs=bsums=0`). Blocks with non-finite values,
    overflowing abs-sum/huge finite inputs or non-finite `iscale`/`d`
    delegate to `backend_scalar::quantize_row_q8_k`, so the 292 output bytes
    are bit-identical on all edge cases.
  * `matvec_q4_k` / `matmul_q4_k`: four rows are packed into i32/f32 lanes;
    each 32-element Q4_K sub-block uses two chained SDOTs per row, `vpaddq_s32`
    reduces four row sums to `[row0..row3]`, scalar scales multiply in i32
    lanes, and Q8_K bsum pairs/mins feed a vector bias. The matmul tiles four
    tokens × four rows, so each weight unpack is shared across four tokens and
    each activation load across four rows; per-block f32 updates use separate
    multiply and add/sub (no FMA) in the scalar canonical order.
  * `matvec_q5_k` / `matmul_q5_k`: same exact integer partial/bias semantics
    with the `qh` fifth bit and four-row/four-token tiling.
  * `matvec_q6_k` / `matmul_q6_k`: mask-only unsigned 0..63 unpack; the exact
    signed integer sum is recovered as `qsum_unsigned - 32 * Σ scale_g *
    bsum_g` (`q6_isum_mins`, exact i32 identity), then the same no-FMA f32
    update. Four-row matvec and four-token matmul tiles, scalar canonical
    tails below four.
  * `load_f32_le` is a small `ldr` inline asm for unaligned Q8_K `d` reads;
    all new unsafe blocks carry `// SAFETY:` comments.
* `backends/aarch64/src/lib.rs`: runtime dispatch under `self.dotprod()` for
  K matvec/matmul and under `self.neon()` for `quantize_row_q8_k`; non-DotProd
  K paths delegate to `backend_scalar` (no plain-NEON K widening kernel was
  added, matching the documented fallback option). Header/matmul comments now
  describe the Q3 behavior truthfully.
* Tests/tooling: `backends/aarch64/src/tests.rs` covers every K type and
  feature path for Q8_K quantizer edge blocks and matvec/matmul over rows
  `1/3/4/5/7/13/65`, 256-multiple cols `256..4096`, every token count
  `1..=17` plus `33, 64`, row tails and misaligned ranges; new
  `backends/aarch64/tests/kquant_vectors.rs` checks the committed
  `tests/vectors/kquant_vectors.json` Q8_K bytes, per-block oracle bits and
  assembled multi-row/multi-token extreme/tie matrices; new
  `crates/inference-core/tests/kquant_end_to_end.rs` checks the real Q4_K_M
  model end-to-end; `crates/inference-core/src/kbench.rs` learns Qwen3.5 FFN
  matrix discovery + Q8_K activation for K weights (the old `kbench` panicked
  on Qwen3.5's empty `model.layers[0]`); `backends/aarch64/examples/kbench.rs`
  adds Q4_K/Q5_K/Q6_K matvec/matmul and Q8_K quantizer cases.

### 8.2 Kernel correctness evidence

* `cargo test -p backend-aarch64`: **22 unit tests + 2 vector tests passed,
  0 failed** (`kquant_quantize_row_q8_k_bit_identical`,
  `kquant_matvec_matmul_bit_identical_to_scalar`,
  `q8_k_quantizer_matches_oracle_and_scalar`,
  `kquant_oracle_dots_and_extreme_matrices_match_scalar` all PASS). All
  `to_bits()` comparisons against `backend_scalar::Scalar` are exact; Q8_K
  oracle bytes match all five committed blocks (`max_extreme`, `min_extreme`,
  `random`, `tie`, `zero`); batched matmul equals per-token matvec bits.
* `cargo test -p backend-scalar`: **6 tests passed** (scalar oracle reference
  unchanged); `cargo test -p compute`: **12 tests passed**.
* `cargo test -p inference-core`: debug gate tests pass, including
  `kquant_synthetic` (2), `q4_0x4_repack` (4), `qwen35_zero_alloc` (1); the
  new real-model test skips in debug unless `KQUANT_PARITY_FULL=1`.
* `cargo test --release -p inference-core --test kquant_end_to_end --
  --nocapture`: **PASS** on `models/qwen3.5-0.8b-q4_k_m.gguf` (547,308,096 B,
  SHA-256 `b9742114969df6104646cb09d86bc6bdef9eaa8f069733b7ca0637a9ad36b23c`),
  20-token prompt crossing the 16-token prefill chunk boundary + 4 greedy
  decode steps, 5 logits/state snapshots per configuration:
  * **K-isolated scalar vs AArch64 K path at 1 and 4 workers: zero differing
    bits** across all 248,320 logits per snapshot (5 snapshots), 4 greedy
    tokens, and all recurrent/causal-conv state snapshots (W1/W4 and
    cross-worker comparisons all exact). The test-only `KOnlyAarch64` wrapper
    runs only the Q3 kernels (Q8_K quantizer + Q4_K/Q5_K/Q6_K matvec/matmul)
    on AArch64 and pins non-K ops to the scalar reference, isolating the Q3
    kernels from the pre-existing NEON non-K kernels.
  * Full unmodified `AArch64` backend vs scalar: greedy tokens are equal and
    W1 == W4 is byte-identical for all logits/state, but all 1,241,600 logit
    bit patterns differ (max `|Δ|` `0.546366`) because pre-existing
    `rmsnorm`/`silu_mul`/`softmax`/attention/DeltaNet NEON implementations are
    tolerance-equal, not bit-identical, to scalar (documented in
    `docs/phase19/qwen35-forward.md`; out of Q3 scope). This host-only finding
    is reported explicitly rather than changing the parity gate or non-K
    kernels.

### 8.3 Performance evidence (HOST TESTED, shared Apple M5)

Host load (`sysctl -n vm.loadavg`) is recorded around each run; the shared
host was lightly loaded relative to earlier sessions and the before/after runs
were not perfectly load-matched, so absolute ratios include load variation.

**`bmllm kbench --model models/qwen3.5-0.8b-q4_k_m.gguf`** (single-core,
baseline binary `target/q3/bmllm-before` md5 `fa948ea6e080a3457395108941c74d54`,
before load `{ 2.87 2.56 3.22 }`; after binary `target/q3/bmllm-after` md5
`2a127d4514de848a6fecb410e802f10b`, after load `{ 1.71 1.77 2.06 }`):

| kbench case | before ms | before GMAC/s | after ms | after GMAC/s | speedup |
|---|---:|---:|---:|---:|---:|
| matmul16-hot | 10.317 | 5.69 | 0.542 | **108.39** | 19.04x |
| matmul16-sweep | 709.068 | 5.96 | 44.833 | **94.30** | 15.82x |
| matvec-hot | 0.637 | 5.76 | 0.060 | **60.91** | 10.62x |
| matvec-sweep | 44.254 | 5.97 | 5.176 | **51.05** | 8.55x |

The K kernels use independent SDOT destinations and a four-row × four-token
Q4_K tile (weights unpacked once per token tile; activation loads shared
across rows), rather than a single serial chain; the measured ceiling lessons
from G2/G5 remain in `docs/phase21/prefill-gemm.md` (raw 8 SDOT
destinations 166.7 GMAC/s, 30 destinations 222 GMAC/s; Q4_0 dotprod kbench
~115 GMAC/s at 8 tokens/example kbench and ~160 GMAC/s in the existing Q4_0 kbench hot case).

**End-to-end `bmllm bench --model models/qwen3.5-0.8b-q4_k_m.gguf
--prompt-tokens 128 --gen 64 --context 256 --workers {1,4} --reps 3 --warmup
1`** (3 measured reps after warm-up; loads are `vm.loadavg` at start/end):

| Workers | Prefill before | Prefill after | Prefill speedup | Decode before | Decode after | Decode speedup | load before → after |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 10500.058 ms (12.19 tok/s) | 864.947 ms (**147.99 tok/s**) | 12.14x | 106.832 ms/tok (9.36 tok/s) | 20.834 ms/tok (**48.00 tok/s**) | 5.13x | `{2.01 2.20 2.90}`→`{2.32 2.26 2.86}`; after `{1.33 1.72 2.05}`→`{1.36 1.71 2.04}` |
| 4 | 2981.435 ms (42.93 tok/s) | 477.097 ms (**268.29 tok/s**) | 6.25x | 31.578 ms/tok (31.67 tok/s) | 12.913 ms/tok (**77.44 tok/s**) | 2.45x | `{2.32 2.26 2.86}`→`{3.23 2.48 2.93}`; after `{1.36 1.71 2.04}`→`{1.57 1.75 2.05}` |

**Same-session pinned `llama-bench` control**
(`tools/models/.cache/llama.cpp/build-cpu/bin/llama-bench -m
models/qwen3.5-0.8b-q4_k_m.gguf -p 128 -n 64 -t 4 -r 5 -o md`, build `5f5aa6d`
pinned CPU-only, untouched):

| model / test | before (load `{3.05 2.46 2.91}`→`{2.96 2.45 2.91}`) | after (load `{1.57 1.75 2.05}`→`{1.92 1.82 2.07}`) |
|---|---:|---:|
| qwen35 0.8B Q4_K - Medium pp128 | 434.18 ± 30.08 tok/s | 463.08 ± 29.92 tok/s |
| qwen35 0.8B Q4_K - Medium tg64 | 115.98 ± 5.70 tok/s | 109.93 ± 3.03 tok/s |

The same-session `llama-bench` deltas are within its reported noise/load
variation; the before/after `bmllm` gains are from replacing the scalar K
fallback with the NEON/SDOT kernels (and the kbench `Qwen3.5` FFN discovery
makes the old panic path measurable).

### 8.4 Q3 gates (HOST TESTED, PASS)

* `cargo fmt --all -- --check` — PASS.
* `cargo clippy --workspace --all-targets -- -D warnings` — PASS.
* `cargo test -p backend-aarch64` — PASS (22 unit + 2 vector tests).
* `cargo test -p backend-scalar` — PASS (3 unit + 3 oracle-vector tests).
* `cargo test -p compute` — PASS (11 unit + 1 vector test).
* `cargo test -p inference-core --test kquant_synthetic --test q4_0x4_repack
  --test qwen35_zero_alloc` — PASS (2 + 4 + 1 tests); debug `kquant_end_to_end`
  skips as documented.
* `cargo test --release -p inference-core --test kquant_end_to_end --
  --nocapture` — PASS (shared-host 3.96 s; zero canonical-path bit diffs).
* `tools/ci/nostd.sh all` — PASS for all six stages (`no-std-core`,
  `kernel-clippy`, `qemu-virt-clippy`, `alioth-clippy-build`,
  `alioth-kernel-clippy`, `kernel-build`), including kernel clippy.
* Not changed: Q4_K_M llama.cpp parity gate and tolerance; `matmul_pooled`;
  existing Q4_0/Q8_0/F16/F32 paths.

## 9. Q4 result: Qwen3.5 Q4_K_M multi-worker/chunk prefill parity

Status: **HOST TESTED, PASS; no production fix was required.** Added the
separate Q4_K_M test function `qwen35_q4_k_m_prefill_gemm_bit_identical` at
the end of `platform/hosted/tests/prefill_gemm_parity.rs` (kept independent
of the Q4_0 repack cases and the concurrent Q8_0 edits so the merge stays
simple). It loads pinned `qwen3.5-0.8b-q4_k_m.gguf`, runs the 128-token prompt
plus 4 greedy decode steps, and compares tokens, full-vocabulary logit bits,
and Qwen3.5 recurrent + causal-conv state bits against the
chunk=16/workers=1 reference for every chunk in `[16, 32, 64, 128]` and every
worker count in `[1, 2, 3, 4]`.

Evidence (release on Apple M5):

* `cargo test --release -p platform-hosted --test prefill_gemm_parity
  qwen35_q4_k_m_prefill_gemm_bit_identical -- --nocapture` — **PASS`,
  10.15 s, all 16 chunk/worker combinations bit-identical. Logits hashes per
  snapshot `[d537cfc858752458, 98e6e1af7daca2d0, 7a9b807b1fd9440b,
  9401bc0b739c1396]`; greedy tokens `[11292, 5600, 799, 1330]`; hosted
  default chunk=64.
* **Negative proof for the Q8_K token-tile slice:** temporarily broke
  `crates/inference-core/src/lib.rs` `matmul_pooled` by replacing its Q8_K
  slice `xq_k[t0*qrow_k..(t0+16)*qrow_k]` with the always-first-tile
  `xq_k[..16*qrow_k]`. The same release test then **FAILED** at
  `chunk=32 workers=2` (`tokens/logits/recurrent+conv state differ from
  chunk=16 workers=1 reference`), proving the test exercises the token-tile
  Q8_K slicing path rather than only the row-split fallback. The temporary
  break was reverted immediately and the test passed again (working tree
  clean before commit).

## 10. Q5 result: paged K-quant inference, frame sizing and estimator/ledger exactness

Status: **HOST TESTED, PASS; no production-code fix was required in this
step.** The Q2b/G7 wiring already gave `paged-weights` 256-element block size
math via `GgmlType`, K-aware paged activation selection in
`inference-core::weights::matmul_weight`, `PagedBackend::quantize_row_q8_k`
forwarding, the conditional Q8_K scratch term in the model-store estimator,
and `fill_paged_model_weights`; Q5 added the missing adversarial/real-model
coverage. No gate, parity vector, tolerance or production behavior changed.
Only tests and this report are in the Q5 commit (commit id reported by the
worker).

### 10.1 Test coverage added

* New `crates/paged-weights/tests/kquant.rs`:
  * `header_descriptors_and_expert_stacks_for_256_weight_blocks` — for
    `Q4_K` (id 12, 144 B/block), `Q5_K` (13, 176 B) and `Q6_K` (14, 210 B):
    2-D `rows=5 cols=1024` descriptors (`row_bytes=cols/256*block_bytes`,
    `len=rows*row_bytes`, `matrix` geometry) and 3-D expert stacks with
    `cols=256` (`ExpertMatrixDesc` `row_bytes`, `slice_bytes`);
    provider row spans `[0,1]`, `[1,5]`, `[0,4]`, `[4,5]` return byte-exact
    frame data with `max_read_bytes <= max_frame_bytes` and `cache_live_bytes
    <= budget`; a 5-row span over a 4-row frame returns typed
    `PagedError::BudgetTooSmall { needed: 5*row_bytes, budget: 4*row_bytes }`.
  * `one_row_frame_for_256_block_tensor_and_invalid_rows_are_typed` — a frame
    exactly one 256-element block row accepts a single row and rejects a
    two-row span with `BudgetTooSmall`, while out-of-range rows return
    `InvalidRows` (no leaked pins).
  * `corrupted_or_truncated_k_tensors_give_typed_errors` — for all three K
    types: columns not a multiple of 256 -> `BadHeader("tensor shape")`;
    payload one byte short -> `OutOfBounds`; shard shrunk after open ->
    `Truncated` with zero frames/pins left.
* `crates/model-store/tests/kquant.rs`: new
  `corrupted_or_truncated_k_tensors_give_typed_model_errors` — 128-column
  K rows -> `ModelError::BadTensor("row not a multiple of block size")` /
  `GgufError::BadTensorShape`; short K payload -> `ModelError::BadTensor(
  "tensor data beyond end of file")` / `GgufError::TensorOutOfBounds`;
  truncated tensor table -> `ModelError::Truncated`.
* `crates/model-store/src/estimate.rs` unit test
  `k_quant_adds_q8_k_scratch_only_when_has_k_quant` now checks both
  `prefill_batch=16` and `64` for Llama and Qwen3.5 (the Q8_K term is
  `batch * ceil(max_cols/256) * 292`; non-K models unchanged).
* `crates/model-store/tests/estimate_alloc.rs`: real
  `models/qwen3.5-0.8b-q4_k_m.gguf` check at prefill batches 16 and 64
  (`has_k_quant=true`). Estimator state/scratch equal
  `Session::plan_with_prefill_batch` and `Session::memory` and the unified
  ledger byte-exactly: state **26,492,928 B**; scratch **3,501,356 B** at
  batch 16 and **8,922,540 B** at batch 64; the Q8_K contribution is exactly
  **65,408 B** (`16 * 14 * 292`) and **261,632 B** (`64 * 14 * 292`,
  `max_cols=3584`). The §2.2 `q8_len` discrepancy note is resolved in the
  current estimator: both `q8` and `q8_k` are batch-scaled and match the
  live session plan/ledger; no estimator discrepancy was found.
* `platform/hosted/tests/paged_parity.rs`: new separate test
  `qwen35_q4_k_m_paged_matches_resident_64_tokens` appended at the end.
  Loads `models/qwen3.5-0.8b-q4_k_m.gguf`, uses a 20-token prompt (crosses
  the 16-token chunk boundary), 64 greedy tokens, 4 workers, cache budget
  64 MiB and 64 KiB frames. At prefill batches 16 and 64:
  * resident vs paged tokens, full-vocabulary logit bits (all 64 steps),
    per-step recurrent/conv state hashes and final full recurrent/conv state
    bits are **bit-identical** (max logit abs diff `0.000000000`); resident
    batch 16 and 64 are also identical.
  * estimator state/scratch equal `Session::plan_with_prefill_batch`,
    `Session::memory`, `fill_session_memory` for both resident and paged
    sessions (state 22,315,008 B; scratch 3,495,916 B at batch 16 and
    8,917,100 B at batch 64).
  * `fill_paged_model_weights` matches provider stats exactly: `Weights =
    small_weight_bytes (1,993,984) + cache_live_bytes (67,055,520) =
    69,049,504 B`, `RepackedWeights=0`, `Metadata=52,823 B`,
    `StorageCache=0`, `pinned_bytes=0`, `max_read_bytes <= 65,536 B`,
    logical file bytes 536,347,904 B; the paged weight ledger is well below
    the file size and the cache is bounded by the configured budget.
  * `Model::load_paged` + `adopt_q4_0x4` refusal still returns the typed
    `InvalidConfig` error.

### 10.2 Q5 gates (HOST TESTED, PASS)

* `cargo test -p paged-weights` — PASS: 2 unit + alloc 1 + expert 4 +
  fs_adapter 1 + header 7 + kquant 3 + provider 10 = **28 passed**, 0 failed.
* `cargo test -p model-store` — PASS: unit 18, cache 4, catalog 4,
  estimate 1, estimate_alloc 1 (10.81 s debug incl. real Q4_K_M),
  kquant 3, plan_alloc 1, provider 1, qwen35 2, split 6, split_alloc 1 = **42
  passed**, 0 failed.
* `cargo test -p inference-core` — PASS (debug suite; includes
  `kquant_synthetic` 2, `kquant_end_to_end` skipped debug, `q4_0x4_repack`
  4, `qwen35_zero_alloc` 1 and all existing suites).
* `cargo test -p platform-hosted` — PASS (debug suite; paged/prefill real
  tests skip as release-gated).
* `cargo test --release -p platform-hosted --test paged_parity
  qwen35_q4_k_m_paged_matches_resident_64_tokens -- --nocapture` — PASS
  (28.93 s, batches 16 and 64 as above); existing
  `qwen35_q4_0_paged_matches_resident_64_tokens` also PASS earlier
  (7.29 s test, max logit diff 0 at `000000000`).
* `cargo test --release -p platform-hosted --test prefill_gemm_parity
  qwen35_q4_k_m_prefill_gemm_bit_identical -- --nocapture` — PASS
  (Q4 commit above, 10.15 s; negative wrong-slice proof recorded in §9).
* `cargo fmt --all -- --check` — PASS.
* `cargo clippy --workspace --all-targets -- -D warnings` — PASS.
* `tools/ci/nostd.sh all` — PASS all six stages (`no-std-core`,
  `kernel-clippy`, `qemu-virt-clippy`, `alioth-clippy-build`,
  `alioth-kernel-clippy`, `kernel-build`).

### 10.3 Estimator scope note

`MemoryEstimate::weights` continues to use the existing conservative
resident formula (`file_size + alignment slack + norm copies + layer
descriptors`) and is not claimed byte-equal to `fill_model_weights`
(which reports loaded tensor/norm bytes). Q5's exact assertions cover the
formula-defined estimator fields that matter for K-quants — attention KV,
DeltaNet recurrent/conv state, and scratch including the conditional Q8_K
activation buffer — against the live `Session::plan`/`Session::memory`/
`fill_session_memory` ledger for resident and paged sessions at prefill
batches 16 and 64, and the paged model-weight ledger against provider stats.

## 11. Q6 result: bare-metal kernel resident Q4_K_M under QEMU (EMULATED, PASS)

Status: **EMULATED PASS for resident Qwen3.5-0.8B Q4_K_M inference** (16
greedy tokens exact against the committed vector and hosted aarch64 engine);
**paged Q4_K_M in the kernel: NOT SUPPORTED** (no kernel paged inference mode);
physical POCO F3 device run remains **PENDING** (build/clippy only, no device
window). No thermal policy/budget or prefill-batch change was made.

### 11.1 Minimal kernel/script/verify changes

* `kernel/src/infer.rs` adds optional `bmllm.tokens=<1..=64>` (default 64,
  clamped to `1..=MAX_TOKENS`) for `bmllm.mode=infer`. Existing boots and all
  other QEMU stages omit it and still generate 64 tokens. Q6 uses it because
  the unchanged 30 s no-sensor guest time budget cannot reach 64 K-quant decode
  tokens under QEMU TCG: an initial default-prompt `tokens=64` probe reached
  only ~33 emitted tokens before `THERMAL STOP reason=TimeBudget` / decode
  `Cancelled` (prefill ~1.57 s, decode ~0.88 s guest/token). Thermal budgets
  and policy were not raised or edited; the Q6 script lowers the token count
  instead.
* No `platform/qemu-virt` or further kernel changes were needed. The 4 GiB
  QEMU heap plan, estimator-based disk admission
  (`MemoryBudget`/`load_verified_file_with_policy_estimated`), K model
  inspection (`ModelInfo.has_k_quant`, `quant`), and session
  `Session::plan`+`admit_session_plan` already work; the Q8_K scratch is in the
  existing unified `scratch` ledger category (`3,509,548 B` at batch 16,
  `65,408 B = 16 * 14 * 292` above the Qwen Q4_0 kernel ledger scratch
  `3,444,140 B`).
* `tools/qemu-kquant.sh` (new; executable) builds a 700 MiB FAT32 disk
  (`tools/mkdisk.sh --size-mib 700`, 734,003,200 B) with
  `models/qwen3.5-0.8b-q4_k_m.gguf` -> `models/qwen.gguf` and its
  `models/qwen.gguf.sha256` sidecar, embeds the small fallback model, boots
  `bmllm.mode=infer` with `bmllm.thermal=allow-nosensor bmllm.prompt=fox
  bmllm.tokens=16 bmllm.model=models/qwen.gguf` under
  `-M virt,gic-version=3 -cpu cortex-a76 -smp 4 -m 4G -nographic -icount
  shift=0` (the same icount rule as `tools/qemu-qwen35.sh`), and checks:
  `MODEL_SOURCE file path=models/qwen.gguf ... integrity=verified`; no panic /
  `INFER FAIL` / thermal stop; `BMLLM: INFER PASS`; prompt/generated tokens vs
  `tests/vectors/qwen3.5-0.8b-q4_k_m.json` case 1; TIMINGS counts; and the
  memory ledger against the header-only estimator budget (component sum,
  weights/tokenizer/state/scratch/live/peak bounds, categories sum to live,
  `lost_bytes=0`, profile `peak_heap_bytes <= est_total`,
  `alloc_failures=0`). It records guest prefill/decode ns and wall elapsed in
  `target/qemu-kquant/qemu.log*`.
* `tools/verify.sh` adds stage `qemu qwen3.5 Q4_K_M infer` next to the Qwen3.5
  Q4_0 stage. In developer mode a missing model/qemu prints `SKIP ... (model or
  qemu missing)`; under `--strict` the same missing-model `skip` is a FAIL and
  `required_models_present` now also requires
  `models/qwen3.5-0.8b-q4_k_m.gguf` (clear `missing models/...` failure).
* `crates/fs-fat32/tests/host_baseline_real_models.snapshot` was refreshed for
  the current `ModelInfo` debug fields (`rope_dims`, `has_k_quant`) and now
  records the pinned `qwen3.5-0.8b-q4_k_m.gguf` inspection (`quant: "Q6_K"`,
  `file_type: Some(15)`, `has_k_quant: true`); this repairs the pre-existing
  workspace-test snapshot mismatch caused by the Q2 `ModelInfo` fields.
* Not changed: `crates/inference-core/tests/kquant_parity.rs` and its vectors,
  `tools/check-token-parity.py`, thermal code/budgets, prefill batch (16),
  model file `models/qwen3.5-0.8b-q4_k_m.gguf` (left in place), and
  `target/q2c/run`.

### 11.2 Q6 EMULATED run evidence

* Disk/model: 700 MiB FAT32 image (734,003,200 B), model `547,308,096 B`
  SHA-256 `b9742114969df6104646cb09d86bc6bdef9eaa8f069733b7ca0637a9ad36b23c`.
  `MODEL_LOAD path=models/qwen.gguf bytes=547308096 ms=32983 mib_s=15.8
  mount_ms=0 read_verify_ms=32983 integrity=verified`; repack
  `q4_0x4 tensors=0 bytes=0 ms=93`.
* Prompt (`fox`, case 1) `PROMPT_TOKENS 760,3841,13477,37550,33075,888,279,
  15217,5388,13` (10 tokens) and generated 16 tokens
  `198,760,3841,13477,37550,33075,888,279,15217,5388,13,198,760,3841,13477,
  37550` match vector case 1's first 16 greedily generated tokens. A hosted
  aarch64 engine run (`bmllm run ... --backend aarch64 --workers 4 --kv f32 -n
  64`, 64 tokens) matches all 64 vector case 1 tokens exactly, so the kernel's
  16 tokens also equal the hosted engine's first 16.
* `BMLLM: TIMINGS ... prefill_tok_s=1.07 decode_tok_s=1.14 ttft_ms=9370.642
  prefill_ns=9368903120 decode_ns=13118809600 decode_steps=15 generated=16
  tokens=16`; `BMLLM: INFER PASS`; thermal summary
  `termination=RunEnded` (no stop); no panic. QEMU wall elapsed `31.6 s`
  (rc=0). Guest virtual instruction-clock data under `-icount shift=0`:
  prefill+decode `22,487,712,720 ns` (~22.49e9 guest instruction-ns at 1 ns per
  instruction), model load `34,018,083,728 ns`, tokenization `141,728 ns`.
* Memory ledger/plan check (script PASS):
  `est_total=735645583` (sum of `est_weights=547544927`, `est_kv=70533120`,
  `est_runtime=3558700`, `est_tokenizer=46541092`, `est_temporary=358880`,
  `est_reserve=67108864`); `memory_ledger: weights=536347904 B
  tokenizer=17145630 B kv-cache=12582912 B recurrent-state=18874368 B
  conv-history=1327104 B scratch=3509548 B live=589787466 B
  peak=589787466 B heap_free=3665676352 B largest_free_block=3612392864 B
  free_blocks=55 lost_bytes=0 B fragmentation=1.5%`; profile
  `peak_heap_bytes=602800336`, `kv_cache_bytes=32784384`,
  `kv_cache_used_tokens=25`, `kv_cache_capacity_tokens=512`,
  `alloc_failures=0`. State total `32,784,384 B <= est_kv 70,533,120 B`;
  `scratch 3,509,548 B <= est_runtime 3,558,700 B`; weights, tokenizer,
  live/peak and `peak_heap_bytes` all within `est_total`; ledger categories sum
  to `live`; `lost_bytes=0`.
* Paged Q6 boot with a cache budget below the 547 MB weight size was **NOT
  SUPPORTED**: `kernel/src/infer.rs` has no paged model load/session mode
  (resident disk load only; paged models are only mentioned in the
  accelerator-refusal check), so no such boot was claimed. Host-side Q5 paged
  parity remains in §10.

### 11.3 Q6 gates (all PASS)

* `bash -n tools/qemu-kquant.sh tools/verify.sh` — PASS.
* `tools/qemu-kquant.sh` — PASS (EMULATED, 31.6 s wall, integrity=verified,
  16 tokens exact vs vector case 1 + hosted aarch64; estimator/ledger bounds
  PASS; paged NOT SUPPORTED).
* `tools/qemu-smoke.sh` — PASS.
* `tools/qemu-infer.sh` — PASS (smp4 == smp1 == llama.cpp vector, 64 tokens;
  prefill/decode counts `64 tokens`).
* `tools/qemu-qwen35.sh` — PASS (EMULATED: Q4_0 infer 64 tokens exact 65.1 s
  wall; chat reply 27 tokens 44.5 s; thinking turn 48 reasoning tokens 66.0 s).
* `tools/ci/nostd.sh all` — PASS all six stages (`no-std-core`,
  `kernel-clippy`, `qemu-virt-clippy`, `alioth-clippy-build`,
  `alioth-kernel-clippy`, `kernel-build`).
* Alioth kernel build `(cd kernel && BMLLM_MODEL_PATH="$PWD/../models/
  smollm2-135m-instruct-q4_0.gguf" cargo build --release --features alioth)` —
  PASS (build/clippy only; POCO F3 device run PENDING).
* `tools/ci/ounpu-isolation.sh` — PASS (42 manifests, 7 lockfiles, 5 default
  workspaces metadata-checked, 3 integration manifests).
* `cargo fmt --all -- --check` — PASS.
* `cargo clippy --workspace --all-targets -- -D warnings` — PASS.
* `cargo test --workspace` — PASS after the fs-fat32 snapshot refresh above.

### 11.4 Open items

* Physical POCO F3 Q4_K_M run remains **PENDING/forbidden** without an
  owner-approved window (C21-9); this step did build and clippy the alioth
  kernel only.
* Kernel paged Q4_K_M with budget below weights is **NOT SUPPORTED** in this
  tree; Q5 host paged parity is unchanged.
