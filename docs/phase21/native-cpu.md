# Native CPU execution audit and host A/B (Phase 21 workstream D/E-native, step D1)

Status: audit + host measurement only. No production code changed and no
`no_std` build of an OUNPU kernel was attempted.

Provenance (SOURCE VERIFIED): OUNPU checkout
`$OUNPU_REPO` at commit `0f99771`
(`git rev-parse --short HEAD`); it is read-only here. baremetal.llm paths are
relative to this worktree at `15eb5c0`. Host measurements below were run on
this Mac (`uname -m` = `arm64`, `sysctl -n machdep.cpu.brand_string` =
`Apple M5`, `rustc -V` = `rustc 1.94.1 (e408947bf 2026-03-25)`), not in QEMU
and not on the POCO F3. `QEMU`/`PHYSICAL` status for every row here is
**NOT TESTED**.

## 1. OUNPU CPU kernel inventory

OUNPU files are named as `OUNPU:backends/cpu/src/<file>:<line>`. The CPU
backend crate (`ounpu-backend-cpu`, `OUNPU:backends/cpu/Cargo.toml:9-11`)
depends only on `ounpu-core` and `ounpu-ops`, but the crate itself is `std`:
`lib.rs` imports `std::any`, `Arc`, `Mutex`, `OnceLock`
(`OUNPU:backends/cpu/src/lib.rs:35-36`) and exposes the kernel modules at
`lib.rs:38-44`.

| File / entry | Op and dtype contract | SIMD path | Blocks `no_std` use (source) |
|---|---|---|---|
| `q8.rs` `matmul_q8_0_f32` (`:98`), `matmul_q8_0_prepared` (`:127`), `prepare` (`:78`) | `MatMulQ8_0F32`: `C[m×n] (f32) = A[m×k] (f32) · B[n][k/32]` GGML `Q8_0` blocks (34 bytes: `f16 d` + `i8[32]`), `k % 32 == 0`; activations are **f32 and never quantized**, and `OpKind::MatMulQ8_0F32` explicitly forbids substituting int8 activation quantization/SDOT (`OUNPU:crates/ounpu-core/src/op.rs:491-510`). Prepared weights split scales to `f32` + 16-byte aligned `i8` blocks (`q8.rs:43-63,78-96`). Finite scales use f32 products/accumulation; non-finite output columns are recovered in f64 (`q8.rs:26-32,169-229`). | `#[cfg(target_arch = "aarch64")] mod neon` (`q8.rs:373-374`): unaligned `vld1q_u8`/`vreinterpretq_f32_u8` (`:383-385`), `vld1q_s8` (`:397`), widening `vmovl_s8`/`vmovl_high_s8`/`vmovl_s16`/`vmovl_high_s16`/`vcvtq_f32_s32` (`:398-410`), `vmulq_f32`/`vfmaq_f32` (`:412-420`), GEMV `vfmaq_n_f32`/`vaddvq_f32` (`:464-515`), 4×4 `gemm_prepared_rows` (`:657-733`). Portable scalar/copy fallback otherwise (`:230-370`). | Not `no_std`: `std::mem::size_of` at `:61` (mechanical to `core::mem`); `Vec` allocations in `PreparedQ8Weights`/`prepare`; depends on `fast::Par`/`pool` (`:33`) which is std-thread based; `ounpu-core` is std today. No `is_aarch64_feature_detected!` in this file. |
| `fast.rs` `matmul_i8_i32_fast` (`:212`), `matmul_i8_i32_prepacked` (`:220`), `pack_b_for_sdot` (`:110`) | `MatMulI8I32`: `C[m×n] (i32 LE) = A[m×k] (i8) · B[k×n] (i8)`, wrapping i32 accumulation; bit-exact with `kernels::matmul_i8_i32` for every split/target (`fast.rs:1-4,19-31`). Packed B is a deterministic 4×4 column-tile layout (`:110-160,593-636`). | aarch64 + `FEAT_DotProd`: inline `asm!` `sdot {r:v}.4s, {x:v}.16b, {y:v}.16b` (`:543-556`; `vdotq_s32` unstable, `:7-10`), `vld1q_u32`/`vtrn1q_u32`/`vtrn2q_u32`/`vzip1q_u64`/`vzip2q_u64` 4×4 transpose (`:567-585`), `vld1q_u8`/`vqtbl1q_u8`/`vst1q_u8` packing (`:593-614`), `vdupq_n_u32`/`vreinterpretq_s8_u32` (`:675`), `vdupq_n_s32` accumulators (`:722,787,841,873`). Plain-NEON fallback uses `vmull_s8`, `vmovl_s16`/`vmovl_high_s16`, `vaddq_s32`, `vld1_s8`, `vdup_n_s8` (`:966-1025,1111-1190`). Non-aarch64/scalar uses `kernels::matmul_i8_i32` (`:342-347`). | Not `no_std`: `use std::sync::OnceLock` (`:37`), `Par`/`DevicePool` carry `&OnceLock<Pool>` (`:261-275`), thread pool `crate::pool` (`:34-36`), `std::arch::is_aarch64_feature_detected!("dotprod")` at `:312`, `:329`, `:1091`, `std::slice::from_raw_parts_mut` (`:487,518`), `Vec` for packed/unpacked B (`:110-131,163-199`). `pool.rs` itself uses `std::thread`, `mpsc`, `Mutex`, `OnceLock`, `panic::catch_unwind` (`OUNPU:backends/cpu/src/pool.rs:34-41,260-265,360,870`); `affinity.rs` reads `/sys` and `/proc` and uses `OnceLock` (`OUNPU:backends/cpu/src/affinity.rs:24,139,157,428`). |
| `gemm.rs` `matmul_f32` (`:368`), `matmul_f32_prepared` (`:374`), `matmul_f16` (`:390`), `matmul_f16_prepared` (`:406`), `prepare_weights` (`:306`) | Four matmul families, all row-major `C[m×n] = A[m×k] · B[k×n]` (`gemm.rs:1-51`): `MatMulF32` f32×f32→f32, f32 accumulation; `MatMulF16F32` f16×f16→f32, widened to f32 with f32 FMA accumulation; `MatMulF16F32F16` same, f16 output rounded once; `MatMulF16F16F16` experimental binary16 accumulation stays on scalar `kernels::matmul_f16` (`gemm.rs:390-403`). `MatMulF32` tolerance is implementation-order-agnostic f32-checked (`OUNPU:crates/ounpu-core/src/op.rs:11-18,965-978`). | `#[cfg(target_arch = "aarch64")] mod neon` (`gemm.rs:796-797`): `vld1q_f32`/`vst1q_f32` (`:934,997,1006`), `vld1q_dup_f32` (`:962`), `vdupq_n_f32` (`:1242`), `vfmaq_f32` (`:1325,1342-1357`), `vfmaq_laneq_f32` lane-indexed microkernel (`:1278-1279`), `vtrn1q_f64`/`vtrn2q_f64`/`vreinterpretq_f32_f64`/`vreinterpretq_f64_f32` 4×4 transpose (`:1182-1185`). Base-AArch64 f16 conversions use inline `asm!`: `fcvtl`/`fcvtl2` (`:839,855-857`), `fcvtn` (`:916`), inside `asm!` loads/stores (`:811,825,917`). Portable module otherwise (`:1523-1650`). | Not `no_std`: `Par`/threads/`OnceLock` via `fast` (`gemm.rs:52,446-470,567`), `Vec` allocations for packed B panels (`pack_b`, `:93-127`) and per-call/per-worker packed A slab (`abuf`, `:553-557`) and f16 A widening (`widen_a`, `:519-524`), `std::ops::Range` in test only (`:2135`). `split_k`/`gemm` use `2f64.powi` only in tests/split_k. Feature selection is done by `CpuDevice` in `lib.rs`; the kernel module itself assumes aarch64 NEON is baseline. |
| `split_k.rs` `chunk_ranges` (`:66`), `matmul_f16_split_k` (`:99`), `matmul_f16_split_k_sequential` (`:120`), `error_bound` (`:196`), `f16_contract_tolerance` (`:244`) | Reference emulation / error analysis for a proposed `MatMulF16F16F16SplitKF64` contract, **not** a dispatched runtime op (`split_k.rs:1-54`): f16 inputs, chunks of at most `MAX_CHUNK_K = 1022` (`:61`) produce f16 partials, host widens partials to f64, sums, rounds once to f16. | None (scalar Rust; exact `i128`/f64 helpers in `f16_reference.rs`). | Not `no_std`: `Vec` gathering/sums (`split_k.rs:66-71,84-89,99-119`), `2f64.powi` (`:203,235,245`), depends on `ounpu-core::float` (`:55`). Also not on the device hot path. |
| `kernels.rs` (`:10-483`) | Scalar reference kernels over raw LE byte buffers covering `AddI8Saturating` (`:10`), `MatMulI8I32` (`:19`), `MatMulF16*` (`:49`), `MatMulF32` (`:91`), `LayerNormF32` (`:144`), `BiasAddF32` (`:158`), `BiasGeluF32` (`:177`), `AddF32` (`:207`), `Im2ColF32` (`:225`), `AttentionF32`/GQA (`:260,279`), `RmsNormF32` (`:423`), `RopeF32` (`:437`), `SiluMulF32` (`:470`), `MatMulQ8_0F32` (`:483`). | None; plain scalar/auto-vectorisable Rust. `MatMulF32` sums in f32 in increasing `p` without FMA (`:91-113`); attention uses f64 scratch (`:299-421`); Q8_0 reference accumulates per block in f64 and rounds once (`:483-510`). Non-matmul ops delegate to `ounpu_ops` (`:144-205,423-481`). | Not `no_std`: `std::ops::Range` (`:4`), `std::sync::OnceLock` for attention part results (`:5,351-352`), `Vec` everywhere (`f32_values` `:116-118`, scratch `:121-133`, attention parts `:351-352`), `std::f64::consts::SQRT_2` (`:196`), `ounpu_ops` + `ounpu_core` std dependencies. |
| `f16_reference.rs` (`:1-1721`) | Independent binary16 matmul reference and scoring/case set: f64-accumulated reference `matmul_f16` (`:207-210`), exact integer (`i128`, units 2⁻⁴⁸) correctly-rounded reference `matmul_f16_exact` (`:291-295`), `exact_units_to_f16` (`:317`), `score` (`:527`), and the deterministic characterization cases (`:630-1260`). Reference/characterization only, not a backend dispatch op (`:25-28`). | None (scalar Rust; `Vec`, f64, i128). | Not `no_std` as packaged: `Vec` allocations (`:178-198,247-289` etc.) and exposed from the std `ounpu-backend-cpu` crate (`OUNPU:backends/cpu/src/lib.rs:38`); file itself uses no `std::` path or non-core float method that I found. Depends on `ounpu-core::float` (std crate today). |

### `crates/ounpu-ops` and aarch64 kernel details

`crates/ounpu-ops` (2,810 lines by `wc -l crates/ounpu-ops/src/*.rs`) is a
pure-scalar operator library over row-major `f32` slices; it contains no
`unsafe` and no SIMD intrinsics (`grep -rn unsafe crates/ounpu-ops/src` = no
hits; `OUNPU:crates/ounpu-ops/src/lib.rs:1-53`). Its stated convention is f64
promotion, f64 accumulation, one rounding to f32, no allocation on success,
caller scratch for im2col/attention (`OUNPU:crates/ounpu-ops/src/lib.rs:9-38`).
Inventory (all `OUNPU:crates/ounpu-ops/src/<file>:<line>`):

- `norm.rs`: `layer_norm` `:24`, `rms_norm` `:79` (f64 accumulation, f64
  `.sqrt` at `:56,97`; rounded once to f32).
- `softmax.rs`: `softmax_rows` `:36`, `causal_mask` `:126` (f64 `exp` at
  `:101,108`; documented NaN/±∞ row rules `:20-34`).
- `activation.rs`: `erf` `:39` (f64 series/continued fraction), `gelu_erf`
  `:108`, `gelu_tanh` `:123` (f64 `.tanh` `:131`), `silu` `:140`,
  `silu_mul` `:153` (f64 `(-g).exp()` `:144,159`; `std::f64::consts::PI` at
  `:72,77` and `SQRT_2` at `:112`).
- `elementwise.rs`: `add` `:15`, `mul` `:30`, `add_bias_rows` `:44` (direct
  f32 arithmetic, documented at `:7-42`).
- `rope.rs`: `rope_rotary` `:42`, `rope` `:121`, `rope_interleaved` `:140`
  (f64 `base.powf` and `theta.sin_cos()` at `:79-80`).
- `quant.rs`: `dequantize_q8_0` `:104`, `dequantize_q8_0_f16` `:122`,
  `dequantize_q4_0` `:142`, `dequantize_q4_0_f16` `:163`, `quantize_q8_0`
  `:189` (uses `f32::round` at `:219`), `quantize_q4_0` `:237`; rejects
  non-finite inputs / unrepresentable f16 scales (`:22-39,189-217`).
- `attention.rs`: `split_heads` `:21`, `merge_heads` `:53`, `attention_head`
  `:109` (caller matmul closure; f64 softmax at `:274`), `attention_row_f64`
  `:217`.
- `conv.rs`: `conv1d` `:72`, `conv1d_im2col` `:130` (f64 accumulation,
  `:52-56`).
- `embedding.rs`: `embedding_gather` `:14`; `shape.rs`: `concat_last` `:13`,
  `slice_last` `:36`.

`no_std` blockers for `ounpu-ops` (SOURCE VERIFIED): (a) it depends on
`ounpu-core` (`OUNPU:crates/ounpu-ops/Cargo.toml:11-12`), which at `0f99771`
is not `no_std` (`OUNPU:crates/ounpu-core/src/error.rs:1,59,61` uses
`std::fmt`, `impl std::error::Error`, `std::result::Result`;
`platform.rs:11,54-55,180-203` uses `OnceLock`, `std::env::consts`,
`std::fs`; `json.rs:9` uses `std::collections::HashSet`; no `#![no_std]` in
`OUNPU:crates/ounpu-core/src/lib.rs`). C21-3 anticipates an `alloc` feature on
`ounpu-core`; that is workstream A's job, not present at this commit. (b)
`ounpu-ops` calls std/libm f64 intrinsics: `.sqrt()` (`norm.rs:56,97`),
`.exp()` (`softmax.rs:101,108`; `activation.rs:144,159`; `attention.rs:274`),
`.tanh()` (`activation.rs:131`), `.round()` (`quant.rs:219`), `powf`/`sin_cos`
(`rope.rs:79-80`), and `std::f64::consts::{PI,SQRT_2}`
(`activation.rs:72,77,112`). `no_std` + `alloc` would need a f64 libm or a
documented no_std math replacement; baremetal.llm's `compute::math`
(`crates/compute/src/math.rs:7,25`) only supplies f32 `sqrtf`/`expf` today.
(c) Error construction uses `format!`/`String` via `ounpu_core::Error`
(`OUNPU:crates/ounpu-ops/src/util.rs:5-22`), which is `alloc` (not `std`) once
`ounpu-core` becomes `no_std` + `alloc`. The crate has no threads, no
`OnceLock`, no feature detection, and no allocation on success
(`OUNPU:crates/ounpu-ops/src/lib.rs:14-18`).

## 2. Matching baremetal.llm kernels and numerical contracts

The baremetal.llm dispatch trait is `compute::Backend`
(`crates/compute/src/lib.rs:297-533`): `matvec` (`:305`), `quantize_row_q8_0`
(`:309`), `rmsnorm` (`:312`), `softmax` (`:315`), `dot` (`:317`), `axpy`
(`:320`), `silu_mul` (`:323`), `matmul` (`:341`), `attention_head` family
(`:380,422,478`), and `delta_net_step` (`:510`). The trait requires
implementations to be "numerically equivalent to `backend-scalar` within the
tolerances its tests document"; `matmul` says exact integer block sums for
Q8_0/Q4_0 and only f32 accumulation order may differ
(`crates/compute/src/lib.rs:292-296,334-339`). Weights are borrowed GGML-layout
`WeightMatrix` (`crates/compute/src/lib.rs:118-126,135-139`); `QK = 32`,
`Q8_0_BLOCK_BYTES = 34`, `Q4_0_BLOCK_BYTES = 18` (`:109-115`).

`backend-aarch64` (`Aarch64::new(CpuFeatures)`, `backends/aarch64/src/lib.rs:72-77`)
selects kernels from platform-supplied CPU flags (`:83-99`); each Backend
method dispatches to NEON when `neon` is set, otherwise to `backend-scalar`.
`backend-scalar` (`backends/scalar/src/lib.rs:1-14`) is the reference.

| Op | baremetal.llm kernel(s) | baremetal.llm contract | OUNPU counterpart and contract match |
|---|---|---|---|
| Q8_0 weights | `matvec_q8_0_sdot` (`backends/aarch64/src/neon.rs:527`) / `matvec_q8_0_neon` (`:668`) / Q8_0 matmul paths in `backends/aarch64/src/lib.rs:264-345`; `Scalar::matvec` + `dot_block_q8_0` (`backends/scalar/src/lib.rs:28-36,87-152`) | **Q8_0 weight × Q8_0 quantized activation**; block integer dot is exact `i32`; value `(sum as f32) * (d_w * d_x)`; only f32 order of adding block results may differ from scalar (`backends/aarch64/src/lib.rs:42-50`; `backends/aarch64/src/tests.rs:13-14`). Activation is quantized by `quantize_row_q8_0` (`backends/aarch64/src/neon.rs:805`, `backends/scalar/src/lib.rs:50`). | **NO matching contract.** OUNPU `MatMulQ8_0F32` takes f32 activations and explicitly forbids int8 activation quantization/SDOT (`OUNPU:crates/ounpu-core/src/op.rs:491-510`; `OUNPU:backends/cpu/src/q8.rs:26-32`). Different operand type, quantization stage, and arithmetic path; cannot be substituted under C21-5. |
| F32 matmul/matvec | `Aarch64::matmul` (`backends/aarch64/src/lib.rs:340-420`) → `neon::matmul_f32` (`backends/aarch64/src/neon.rs:1136-1204`) or `neon::matvec_f32` (`:353-405`) for one token; `backend_scalar::matmul` (`backends/scalar/src/lib.rs:265-305`) / `Scalar::matvec` F32 arm (`:98-106`) | f32 weights × f32 activation → f32 output, f32 accumulation; scalar is increasing-`c` mul+add; NEON uses four accumulators and FMA, so not bit-identical; documented tolerance `|a-b| <= 1e-4 * Σ|w_c x_c| + 1e-5` (`backends/aarch64/src/tests.rs:9-10,43-44`; `backends/aarch64/src/lib.rs:52-56`). Weight layout is `[rows=n][cols=k]` row-major, output `[tokens][rows]` (`crates/compute/src/lib.rs:118-128`, `backends/aarch64/src/lib.rs:340-346`). | **Matching mathematical contract (tolerance-based f32 matmul).** OUNPU `MatMulF32` (`OUNPU:crates/ounpu-core/src/op.rs:11-18`; `OUNPU:backends/cpu/src/gemm.rs:38,368`) takes `A[m×k] f32`, `B[k×n] f32`, outputs `C[m×n] f32`, allows implementation-defined accumulation order/FMA, and grades against `k·f32::EPSILON·Σ|a·b| + f32::MIN_POSITIVE` (`OUNPU:crates/ounpu-core/src/op.rs:965-978`). Neither side promises bit-exactness for f32. Layout differs only by B transpose (A/B stores B as `k×n`, baremetal as `n×k`). Used for the host A/B in §4. |
| F16 weights | `matvec_f16_neon`/`matvec_f16_fp16` (`backends/aarch64/src/neon.rs:407,470`), `matmul_f16_neon`/`matmul_f16_fp16` (`:1207,1286`); scalar F16 matvec (`backends/scalar/src/lib.rs:107-115`) | f16 **weights** × f32 activation → f32 output (`crates/compute/src/lib.rs:309-330`; `backend-scalar` widens f16 then f32 mul+add); ARM FP16 path converts hardware halfs (`neon.rs:470-525`). | **Different contract.** OUNPU `MatMulF16F32`/`MatMulF16F32F16` have **both A and B** as binary16 (`OUNPU:crates/ounpu-core/src/op.rs:20-29`; `OUNPU:backends/cpu/src/gemm.rs:390-420`). Not interchangeable without changing activation/semantics. |
| INT8 × INT8 → INT32 | None in `compute::Backend` (`crates/compute/src/lib.rs:297-533`); baremetal quantized matmul is block-scaled Q8_0/Q4_0 above. | — | OUNPU `MatMulI8I32` (`OUNPU:crates/ounpu-core/src/op.rs:8-10`; `OUNPU:backends/cpu/src/fast.rs:1-31`) has no baremetal.llm counterpart. Its bit-exact wrapping i32 result (`fast.rs:3-4`) could be a new opt-in op, not a replacement for Q8_0. |
| RMS norm / Layer norm | `Scalar::rmsnorm` (`backends/scalar/src/lib.rs:157-165`) and NEON `rmsnorm` (`backends/aarch64/src/neon.rs:874`) | f32 arithmetic, NEON sum/order differs; tolerance `|a-b| <= 1e-4*|scalar| + 1e-6` (`backends/aarch64/src/tests.rs:16-17`); no LayerNorm op in `compute::Backend`. | OUNPU `ounpu_ops::norm::{layer_norm,rms_norm}` (`OUNPU:crates/ounpu-ops/src/norm.rs:24,79`; also `kernels.rs:144,423`) accumulate in f64 and document an f64-derived tolerance (`OUNPU:crates/ounpu-core/src/op.rs:173-225`). Arithmetic/rounding differs; not bit-identical. |
| Softmax | `Scalar::softmax` (`backends/scalar/src/lib.rs:166-178`), NEON `softmax` (`backends/aarch64/src/neon.rs:982`) | f32 max/exp/sum; NEON tolerance `<= 2e-5` absolute (`backends/aarch64/src/tests.rs:17`); vectorised `expf` used in kernels (`crates/compute/src/math.rs:25-55`). | OUNPU `softmax_rows` (`OUNPU:crates/ounpu-ops/src/softmax.rs:36-115`) uses f64 `exp` and f64 sum, rounds once to f32; edge-case rules documented at `:20-34`. Different arithmetic/contract. |
| SiLU-mul | `silu_mul` (`backends/scalar/src/lib.rs:191-197`, NEON `:1082`) | `silu(g)*up` with f32 `expf`/vectorised Cody–Waite polynomial; tolerance `1e-4*max(1,|scalar|)` (`backends/aarch64/src/tests.rs:22-25`). | OUNPU `silu_mul`/`silu` (`OUNPU:crates/ounpu-ops/src/activation.rs:140-160`) computes in f64 and rounds once; documented tolerance `8·u·|out| + MIN_POSITIVE` (`OUNPU:crates/ounpu-core/src/op.rs:477-490`). Not bit-identical. |
| RoPE | baremetal applies RoPE inside inference (`crates/inference-core` graph `RopeOp` / exec-graph); no same-signature `compute::Backend::rope` method | — | OUNPU `rope_rotary` (`OUNPU:crates/ounpu-ops/src/rope.rs:42-110`) uses f64 `powf`/`sin_cos` and f64 rotation, rounding once to f32. Different arithmetic; no existing baremetal kernel method to swap 1:1. |
| Attention | `attention_head` (`backends/aarch64/src/lib.rs:423`, `backends/scalar/src/lib.rs:307`), f16/q8 KV variants (`backends/aarch64/src/lib.rs:458,493`) | scalar QK dot increasing order + scalar softmax + scalar V loop; NEON V FMA differs, tolerance `|a-b| <= 1e-5*max(1,|scalar|) + 1e-6` (`backends/aarch64/src/tests.rs:25-26`; `lib.rs:424-431`). | OUNPU `attention_head` (`OUNPU:crates/ounpu-ops/src/attention.rs:109-213`) routes QK· and probs·V through caller matmul closures, scales/scores/softmax in f64, and requires caller scratch (`:93-106,129-135`); `kernels.rs:260-421` implements AttentionF32/GQA in f64 with `Vec<f64>` scratch and `OnceLock` shards. Different rounding path and scratch/allocation model. |
| Quantize Q8_0 | `quantize_row_q8_0` (`backends/scalar/src/lib.rs:50-70`; `backends/aarch64/src/neon.rs:805`) | GGML reference: `amax`, `d=max/127`, `round` half-away-from-zero; bit-identical between scalar and aarch64 for finite/inf/NaN inputs (`backends/aarch64/src/lib.rs:37-41`; `tests.rs:15-16`). | OUNPU `quantize_q8_0` (`OUNPU:crates/ounpu-ops/src/quant.rs:189-235`) uses the same scale/round rule but validates and rejects non-finite inputs and non-finite f16 scales (`:189-217`), returning `Error` instead of writing; contract differs on error/edge cases. |
| DeltaNet step | `compute::Backend::delta_net_step` (`crates/compute/src/lib.rs:510`) + NEON `delta_net_step` (`backends/aarch64/src/neon.rs:1797`) | evolved Qwen3.5 recurrent state kernel. | No OUNPU kernel; C21-5 requires Qwen3.5 recurrent (DeltaNet/conv) state to stay on baremetal.llm CPU. |

## 3. What can run on bare metal, and through which seam

### 3.1 Portable candidates and required adaptations

SOURCE VERIFIED from the inventory above; the following are design facts, not
claims that a build has passed (a `aarch64-unknown-none` build of these
kernels is **NOT TESTED** because `ounpu-core` and `ounpu-backend-cpu` are not
`no_std` at `0f99771`, and C21-3 excludes `ounpu-backend-cpu` from the
bare-metal graph).

The pure compute kernels — `q8.rs`, `fast.rs`, `gemm.rs`, `kernels.rs`,
`f16_reference.rs`, `split_k.rs`, and `ounpu-ops` — use only `core` language
features, integer/float arithmetic, slices, and `Vec` (alloc), apart from the
specific blockers listed in §1/`ounpu-ops`: threads/`OnceLock` in `pool.rs`,
`fast.rs` parameter plumbing, and `lib.rs`; `is_aarch64_feature_detected!` in
`fast.rs`; `std::mem::size_of` (`q8.rs:61`); `std::ops::Range` (`kernels.rs:4`);
`OnceLock` in attention sharding (`kernels.rs:351`); `std::fs`/`std::env` in
`affinity.rs`/`lib.rs`; std/libm float methods and `std::f64::consts` in
`kernels.rs:196` and `ounpu-ops`; and the std `ounpu-core` (`error`/`platform`/
`json`/`String`). Under C21-3, the bare-metal graph may contain only
`ounpu-core` (`alloc`), `ounpu-ops`, `ounpu-hexagon-protocol`, and a new
portable CPU-kernel crate created under C21-4 (with old paths re-exported);
`ounpu-backend-cpu` itself is excluded by C21-3.
So OUNPU kernels can only be used on bare metal by extracting the portable
subset into that new `no_std` + `alloc` crate (C21-4) and having the
baremetal.llm adapter depend on it (C21-1/C21-2), not by depending on
`ounpu-backend-cpu`.

Kernels that can run with `core + alloc` and explicit buffers:

- `q8.rs` — `PreparedQ8Weights` split into caller-owned `scales`/`qs` slices
  (or alloc once at load); `Par` replaced by a split-range parameter. Needs
  `f16_to_f32` (`ounpu_core::float` is pure binary manipulation; C21-3 includes
  `ounpu-core`).
- `fast.rs` `MatMulI8I32` — packed B (~`packed_len(k,n)` bytes, caller-owned)
  and an explicit `par`/split; remove `OnceLock`/pool and feature detection by
  passing a `CpuFeatures`-style flag from the platform (`platform_api::CpuFeatures`
  is already `no_std`, `crates/platform-api/src/lib.rs:46-58`, and
  `Aarch64::new` already takes it, `backends/aarch64/src/lib.rs:72-77`).
- `gemm.rs` `MatMulF32` (and f16 variants) — packed B panels (`gemm.rs:80-127`)
  and per-worker packed-A `abuf` (`:553-557`) must be supplied as explicit
  scratch slices instead of `Vec`; replace `is_aarch64_feature_detected`/
  `Par`/`OnceLock`; `fcvtl`/`fcvtn` inline asm is already core `asm!`.
- `kernels.rs` scalar references — replace `Vec`/`OnceLock` sharding with
  caller scratch; f64 math via a no_std libm or replaced math; `ounpu-ops`
  another candidate for reference/fallback only.
- `f16_reference.rs`/`split_k.rs` — analysis/test helpers; `Vec` scratch and
  `2f64.powi` would need replacement; no production dispatch need.

Worker pool and scratch integration: baremetal.llm owns the platform worker
pool (`platform_api::WorkerPool`, `crates/platform-api/src/lib.rs:110-174`;
`Inference-core::matmul_pooled` takes `&dyn WorkerPool`,
`crates/inference-core/src/lib.rs:3453-3455`), while OUNPU's `fast::Par` and
`pool.rs` own `std::thread`/`mpsc`/`OnceLock` (`OUNPU:backends/cpu/src/pool.rs:34-41`).
Replacing `Par` with the baremetal pool means splitting rows/columns exactly
as `fast.rs:358-460` does, but executing parts through `dyn WorkerPool`
instead of OUNPU's `Pool`; per-call packed-B/A buffers become planned Scratch
admitted through the `telemetry::memory` ledger (C21-6), not unledgered
`Vec`s. For the current Q8_0/Q4_0 quantized inference path, OUNPU's f32
activation contract is not compatible (`op.rs:491-510`), so there is no
existing Q8_0 dispatch site to substitute; only F32 (`GgmlType::F32`) weights
overlap.

### 3.2 Seams to a real dispatch site

SOURCE VERIFIED from current code:

- `backend_api::AcceleratorBackend` (`crates/backend-api/src/backend.rs:12-67`):
  `submit_op` (`:45-52`) defaults to a one-op `submit_graph`; `CpuAdapter<B: compute::Backend>`
  implements it (`crates/backend-api/src/scalar_adapter.rs:388-445`) by
  translating `GraphOp` to `compute::Backend` calls through
  `execute_scalar_op` (`scalar_adapter.rs:129`). `GraphOp` is a flat slice of
  symbolic tensor ops (`crates/backend-api/src/graph.rs:29-...`); `GraphIo`
  closures resolve tensors. This seam is currently host/contract-tested and
  not the per-node inference hot path (`docs/phase20/execution-graph.md:823-831`:
  `submit_graph`/`GraphIo` allocates `ExecutionReport`, and `backend-api`
  pending an allocation-free `submit_op_into` after API review; `ExecutionReport`
  has a `Vec` field at `crates/backend-api/src/fallback.rs:86-87`). Every
  unsupported op must be an explicit counted fallback, never silent (contract
  12; `crates/backend-api/src/fallback.rs:1-14`).
- `exec_graph::ScheduledBackends` (`crates/exec-graph/src/scheduler.rs:707-720`)
  + `execute_planned` (`:807`): the real per-node execution seam for Llama
  graphs today. `CpuMatMulExecutor` (`crates/exec-graph/src/cpu.rs:61-87`)
  implements `NodeExecutor` over `backend_api::CpuExecutor`/`compute::Backend`
  kernels with borrowed weights and zero copies, and `Session` wires
  `SingleBackend` (`crates/inference-core/src/lib.rs:2313-2348`) plus
  `execute_planned`. The actual CPU dispatch path in inference is
  `CpuExecutor::new(self.backend, ...)` (`crates/inference-core/src/lib.rs:2379,2458,2491,2539,...`)
  calling `&dyn compute::Backend` kernels, and `exec-graph` node execution
  calls the same `CpuExecutor`.
- `compute::Backend` (`crates/compute/src/lib.rs:297-533`) is the other direct
  seam: `backend-aarch64` and `backend-scalar` implement it and
  `inference-core`/`exec-graph` consume `&dyn compute::Backend` directly.
  Because the OUNPU overlap is narrower than the full trait and layouts differ
  (B `[k×n]` vs baremetal `[n×k]`; f32 activations vs Q8_0 activations), an
  OUNPU-backed CPU implementation cannot simply replace `CpuAdapter<Aarch64>`
  without conversion/copies and numeric-policy decisions.

Reaching a real dispatch site: an adapter crate outside the root workspace's
default graph behind the `ounpu` feature (C21-2) can implement either
`compute::Backend` (then existing `CpuExecutor`/`CpuMatMulExecutor` and the
`ScheduledBackends` path reach it for ops the adapter supports, with a
`WeightMatrix`/layout bridge and explicit fallback for unsupported dtypes) or
`AcceleratorBackend`/a node executor for `submit_op`/exec-graph graph dispatch.
`CpuAdapter::submit_graph` already proves the graph-to-compute mapping pattern
(`scalar_adapter.rs:388-445`). A separate `GraphOp`/`OpKind` addition would be
needed for ops with no `compute::Backend` counterpart (e.g. `MatMulI8I32`,
OUNPU `MatMulQ8_0F32`, f16×f16 contracts); that is not in Wave 1 and would
need orchestrator API review.

## 4. Host A/B: overlapping op `MatMulF32`

Which op: **F32 × F32 → F32 matmul** (`A[m×k] · B[k×n]`), the only matmul in
the inventory with matching operand/result semantics on both sides (§2).
Q8_0 is not a shared contract because baremetal.llm's Q8_0 matmul consumes
Q8_0-quantized activations with integer block dots while OUNPU's
`MatMulQ8_0F32` consumes f32 activations and forbids int8 activation
quantization (`OUNPU:crates/ounpu-core/src/op.rs:491-510`). No bit-exactness
is promised by either F32 side; agreement was checked both by max absolute
difference and against OUNPU's `check_matmul` contract (f32 tolerance
`k·f32::EPSILON·Σ|a·b| + f32::MIN_POSITIVE`,
`OUNPU:crates/ounpu-core/src/op.rs:965-978`).

Setup (HOST TESTED): throwaway crate `_scratch_native_cpu/` under this
worktree (not committed) depending by path on `backend-aarch64`, `compute`,
`platform-api` here and on `ounpu-backend-cpu`, `ounpu-core` in the OUNPU
checkout. It constructs deterministic pseudo-random f32 data (LCG in
`[-1,1]`, same seed stream), size `k = 2048`, `n = 2048`, `m ∈ {1, 64}`;
B is generated row-major `[k×n]` for OUNPU and transposed to `[n×k]` for
baremetal's `WeightMatrix<F32>` so both compute the same dot products. Both
run single-threaded: baremetal `Aarch64::new(CpuFeatures { neon: true,
dotprod: true, fp16: true, i8mm: false, sve: false })` calling the public
`backend_aarch64::matmul` (`backends/aarch64/src/lib.rs:340`), and OUNPU
`CpuDevice::with_threads(1)` calling `Device::execute(Operation::MatMulF32)`
(`OUNPU:backends/cpu/src/lib.rs:195,431,440`; unprepared, which packs B on
every call for m>1 at `OUNPU:backends/cpu/src/gemm.rs:446-495`). One warmup
then 9 timed iterations per side; `Instant::now()` around each call; median
reported. Exact command run (release):

```sh
cd _scratch_native_cpu && cargo run --release
```

Result (HOST TESTED, **PASS** for agreement/semantic check; **FAIL** for
bit-exactness, which neither contract promises; numbers verbatim from the
command above):

| Shape `m×k×n` | baremetal `Aarch64::matmul` median | OUNPU `CpuDevice(1)` `MatMulF32` median | bare/OUNPU | max abs diff | non-bit-equal outputs | `check_matmul` OUNPU tol ratio (OUNPU out / bare out) |
|---|---|---|---|---|---|---|
| `1×2048×2048` | 0.271 ms, 30.91 GFLOP/s | 0.574 ms, 14.63 GFLOP/s | 0.473 | `6.294e-5` (max abs value `5.354e1`) | 1986 of 2048 | `5.325e-4` / `8.700e-5` |
| `64×2048×2048` | 7.568 ms, 70.94 GFLOP/s | 6.793 ms, 79.03 GFLOP/s | 1.114 | `1.106e-4` (max abs value `6.872e1`) | 126,500 of 131,072 | `8.813e-4` / `1.468e-4` |

Raw per-iteration samples printed by the run (ns):
`m=1` bare `[217917, 219542, 222666, 225791, 271417, 274334, 315583,
321708, 360125]`, OUNPU `[394083, 409292, 450750, 566041, 573542, 607542,
644834, 730209, 783917]`; `m=64` bare `[7450417, 7520167, 7526208, 7550500,
7567917, 7571250, 7575375, 7583375, 7621917]`, OUNPU `[6518833, 6540416,
6686292, 6786042, 6793417, 6838333, 6857458, 6911417, 7198542]`. The
`m=1` baremetal samples are visibly noisy on the shared host; the `m=64`
samples are tight. Both outputs passed `ounpu_core::float::check_matmul`
(`max_abs_err` OUNPU / bare: `m=1` `6.393e-5` / `1.073e-5`, `m=64`
`1.126e-4` / `1.812e-5`).

Interpretation (HOST TESTED, scope-limited): on this Mac M5, single-threaded,
unprepared, OUNPU `MatMulF32` is slower for decode-shaped `m=1` (0.574 vs
0.271 ms) and slightly faster for prefill-shaped `m=64` (6.793 vs 7.568 ms)
even though OUNPU allocates and packs B per call; outputs differ from the
baremetal NEON kernel within OUNPU's documented f32 tolerance (not
bit-exact). This is one host, one shape pair, no pool, no prepared path, not
QEMU and not POCO F3; it is not a claim about device performance.

## 5. Wave 2 recommendation

RECOMMENDATION (design, not a verified measurement):

1. **Integrate first (opt-in, low semantic risk):** the portable core work
   (C21-3 `ounpu-core` with `alloc`, `ounpu-ops` no_std, new portable CPU-kernel
   crate under C21-4) plus an excluded baremetal.llm adapter crate behind
   feature `ounpu` (C21-2) exposing OUNPU `MatMulF32` through the
   `compute::Backend` seam (and `AcceleratorBackend`/`ScheduledBackends` graph
   seams where those are wired) with explicit provenance and count fallback
   for non-overlapping ops (contract 12). Start with `MatMulF32` batched
   (`m > 1`) only: it is the sole overlap with matching contract, and its only
   host win was `m=64` (7.568 → 6.793 ms, 1.114×, HOST TESTED, single-thread
   M5). Keep it off by default; C21-5 requires an explicit setting for any
   float difference and bit-identical integer paths. Re-measure on QEMU and
   POCO F3 before any default change; the `m=1` result argues against using it
   for decode.
2. **Code size and allocation impact:** source-line counts from `wc -l`:
   the six kernel files total 8,025 lines (`q8.rs` 1299, `fast.rs` 1532,
   `gemm.rs` 2350, `split_k.rs` 450, `kernels.rs` 673, `f16_reference.rs`
   1721), and the whole OUNPU `backends/cpu/src` is 11,991 lines across nine
   files; `ounpu-ops` is 2,810 lines. Only the selected kernels should be
   extracted, not `pool.rs`/`affinity.rs`/`lib.rs` runtime scaffolding.
   Allocation formulas from source: unprepared `MatMulF32` for `m>1` allocates
   `packed_len(k,n,false) = ceil(n/8)·k·8·4` bytes per call (`gemm.rs:80-91`;
   for `k=n=2048` that is 16,777,216 bytes), plus one packed-A scratch slab
   per worker of `abuf = ceil(rows/4)·kc·4` f32 elements (`MC=48`, `KC=256` →
   `12·256·4 = 12,288` bytes for a full block; `gemm.rs:59-67,190-192,553-557`);
   `CpuDevice::prepare` amortizes packed B but still allocates per-call `abuf`.
   `MatMulQ8_0F32` prepared weights are 36 bytes per 32-weight block (4-byte
   f32 scale + 32 i8, `q8.rs:43-45,78-96`; for `k=n=2048`,
   `2048·64·36 = 4,718,592` bytes). For bare metal these must be explicit
   Scratch buffers admitted in the memory ledger, not hidden `Vec`s (C21-6).
   Mapping OUNPU kernels' `Par`/`Vec` scratch to `platform_api::WorkerPool` and
   caller-provided buffers is the main porting work; `q8::prepare` and
   `gemm::pack_b` fit naturally as load-time or per-session phases.
3. **Do not replace** (until an owner-approved device A/B proves both parity
   and speed): baremetal `Aarch64` Q8_0/Q4_0/Q4_0x4 SDOT integer kernels
   (bit-exact `i32` block sums + Q8_0 activation contract; OUNPU has no
   matching Q8_0 contract and C21-5 forbids reinterpretation), native FP16
   weight kernels, f32/f16 `matvec` decode (`m=1` here was 2.1× slower on
   OUNPU), `rmsnorm`/`softmax`/`dot`/`silu_mul`/`attention_head` (different
   f32 vs f64 arithmetic and documented contracts), and the Qwen3.5
   `delta_net_step`/conv recurrent state (C21-5 requires it stay on the
   baremetal CPU path). Also do not adopt OUNPU's thread pool/affinity code on
   bare metal; baremetal.llm owns the worker pool.
4. **Open questions / blockers:** `ounpu-core` is still std at `0f99771`
   (`OUNPU:crates/ounpu-core/src/{error,platform,json}.rs`), so no `no_std`
   build/test of `ounpu-ops` or extracted kernels is possible yet; workstream
   A must land first. `ounpu-ops` needs a no_std f64 math strategy (libm vs
   compute math replacement) for `.sqrt/.exp/.tanh/.powf/.sin_cos/.round` and
   `std::f64::consts`. OUNPU `MatMulF32`'s contract tolerance is wider than
   baremetal's documented test tolerance (`k·eps·sum_abs` vs
   `1e-4·sum_abs + 1e-5`), so any adapter must run the common check and report
   bound/provenance. No QEMU, aarch64-unknown-none build, or POCO F3
   measurement was run in this step; those remain PENDING.

## 6. K1 adapter: excluded `integrations/ounpu-kernel` workspace

Status: host tests and cross-build only; QEMU/emulation and hardware are
**NOT TESTED / PENDING**. Files touched: new `integrations/ounpu-kernel/**`,
root `Cargo.toml:39` (adds `"integrations"` to the workspace `exclude` list),
and this section. `kernel/` is untouched. (SOURCE VERIFIED from the working
tree.)

### 6.1 What the adapter provides

* **Separate workspace and pin.** `integrations/ounpu-kernel/Cargo.toml:1-15`
  is its own `[workspace]` with package `ounpu-kernel-adapter` and its own
  `Cargo.lock`; it depends on `backend-api` and `platform-api` by path, and on
  OUNPU only by `git = "https://github.com/quanliew28/OpenUnifiedNPU"` at
  `rev = "361cc5230198d683d03e3084a714cbc7526858f2"` with
  `default-features = false` (`ounpu-core` has feature `alloc`;
  `ounpu-cpu-kernels` has default features off). No local path to OUNPU is
  committed. `.cargo/config.toml:1-5` sets `[net] git-fetch-with-cli = true`
  because a fresh libgit2 fetch of the pinned rev failed on this host
  (`revision ... not found` then authentication error), while the git CLI
  fetch of the same rev succeeded (HOST TESTED); the dependency source is
  unchanged.
* **TaskPool bridge.** `WorkerPoolTaskPool<'a>` (`adapter.rs:53-71`) implements
  OUNPU's `TaskPool` (`OUNPU@361cc523: crates/ounpu-core/src/platform_services.rs:13-21`)
  directly over baremetal.llm's `platform_api::WorkerPool`
  (`crates/platform-api/src/lib.rs:110-128`), and `SerialTaskPool`
  (`OUNPU@361cc523: crates/ounpu-core/src/platform_services.rs:26`) is
  re-exported (`adapter.rs:22`). Correction to the K1 brief: the worker pool
  trait is in `crates/platform-api`, not `crates/compute`; `crates/compute`
  has no pool trait (SOURCE VERIFIED: `grep -rn WorkerPool crates/compute/src`
  has no hits).
* **`OunpuCpuBackend`.** `adapter.rs:528-739` implements
  `backend_api::AcceleratorBackend` for `MatMul` with `F32` weights and `F32`
  activations only (`capabilities()` at `adapter.rs:529-547`: ops
  `OpKind::MatMul`, weight/activation dtypes `F32`, `q8_0_f32_activation:
  false`, `asynchronous: false`). Provenance is exposed as constants and
  `Provenance { backend: "ounpu-cpu-adapter", kernel_id:
  "ounpu-cpu-kernels::gemm::matmul_f32_prepared" }`, with a separate
  `prepare_weights` id (`adapter.rs:15-47`).
* **Prepared weights.** `prepared_weight_bytes` (`adapter.rs:673-676`) returns
  OUNPU's exact `gemm::fp_prepare_bound` bound
  (`OUNPU@361cc523: crates/ounpu-cpu-kernels/src/gemm.rs:423-434`, which is
  `packed_len` at `gemm.rs:210-217`). `prepare_weight` (`adapter.rs:678-729`)
  validates shape/contract/source length, transposes GGML row-major
  `[rows][cols]` f32 bytes to OUNPU's `B = [cols][rows]` layout
  (`adapter.rs:690-714`; OUNPU `MatMulF32` is `A[m×k]·B[k×n]`), calls OUNPU's
  `gemm::prepare_weights` (`gemm.rs:436-447`, `pack_b` at `gemm.rs:223`) and
  commits a handle of exactly the bound. `MatMulPrepared` preflights handles,
  limits, row range, q8 absence and contract (`adapter.rs:315-419`), executes
  OUNPU's `gemm::matmul_f32_prepared` (`adapter.rs:421-526`;
  `OUNPU@361cc523: crates/ounpu-cpu-kernels/src/gemm.rs:504-516`) on the
  configured pool, and returns a synchronous fence that polls `Complete` and
  waits `Ok` (`adapter.rs:731-739`). Non-full row ranges compute the full rows
  and copy the requested slice, because OUNPU's prepared entry point has no
  row-range parameter. Buffers are `alloc::Vec` slots with generation checks,
  bounds checks, accounting and typed `BackendError` returns
  (`adapter.rs:549-647`).
* **Known limits / follow-ups.** The persistent prepared handle bytes equal
  OUNPU's bound, but `prepare_weight` allocates a transient transposed copy
  (`adapter.rs:696-703`), `MatMulPrepared` allocates transient full/sliced
  output buffers (`adapter.rs:451-516`), and slots are `alloc::Vec` storage
  (`adapter.rs:3-4`). Those transient allocations are not yet admitted in
  `telemetry::memory` (C21-6); moving scratch to caller-owned ledger-admitted
  buffers is still open for the kernel-integration step. The f32 path is
  tolerance-based, not bit-identical (see 6.2), so C21-5 requires an explicit
  opt-in setting before any inference path uses it; `kernel/` is not wired.

### 6.2 Commands and results (HOST TESTED)

All commands below ran on this host with `rustc 1.94.1 (e408947bf
2026-03-25)` / `cargo 1.94.1 (29ea6fb6b 2026-03-24)`. No QEMU run, no
Android build, and no device operation was performed.

| Command (working directory) | Result | Evidence |
|---|---|---|
| `cargo fmt --all -- --check` (repo root and `integrations/ounpu-kernel`) | **PASS** | HOST TESTED |
| `cargo test -- --nocapture` (`integrations/ounpu-kernel`) | **PASS** — 4 passed, 0 failed | HOST TESTED |
| `cargo clippy --workspace --all-targets -- -D warnings` (`integrations/ounpu-kernel`) | **PASS** | HOST TESTED |
| `cargo build --target aarch64-unknown-none` (`integrations/ounpu-kernel`) | **PASS** | HOST TESTED (build only) |
| `cargo tree --target aarch64-unknown-none -e normal` (`integrations/ounpu-kernel`) | **PASS** — graph is `ounpu-kernel-adapter`, `backend-api`, `backend-scalar`, `compute`, `ounpu-core`, `ounpu-cpu-kernels`, `platform-api`; grep finds no `std`, `libc`, `openunifiednpu`, `ounpu-backend-cpu`, `ash` or `jni` crate. `cargo tree --target aarch64-unknown-none -e features` shows only `ounpu-core` feature `alloc`, no `std`. | HOST TESTED |
| `cargo build --workspace` (repo root) | **PASS** — root workspace and default graph still build; root `Cargo.lock` unchanged | HOST TESTED |
| `cargo clippy --workspace --all-targets -- -D warnings` (repo root) | **PASS** | HOST TESTED |
| `tools/ci/nostd.sh kernel-clippy` (repo root) | **PASS** | HOST TESTED |
| `CARGO_HOME=<fresh temp dir> cargo fetch` (`integrations/ounpu-kernel`) | **PASS** after adding `.cargo/config.toml` (`git-fetch-with-cli`); without it libgit2 failed with `revision ... not found` / authentication error | HOST TESTED |

Host test assertions and measured output (`cargo test -- --nocapture`, shapes
and seeds in `src/host_tests.rs:401-1174`):

* **Prepared bound == bytes allocated** (`prepared_bound_matches_bytes_allocated`):
  for `(rows, cols) = (13, 64)` and `(16, 64)`,
  `prepared_weight_bytes` equals `gemm::fp_prepare_bound` and `gemm::packed_len`,
  the query allocates zero bytes, and `prepare_weight` returns
  `handle.len_bytes == allocated_bytes == total_allocated_bytes == bound`
  (PASS, HOST TESTED).
* **Tolerance vs baremetal f32** (`matmul_prepared_matches_baremetal_f32_within_ounpu_tolerance`,
  `tokens=16, cols=512, rows=512`, full-mantissa pseudo-random inputs):
  both the OUNPU result and the baremetal result pass OUNPU
  `check_matmul` (`OUNPU@361cc523: crates/ounpu-core/src/float.rs:408`,
  `max_tol_ratio <= 1`, `unspecified == 0`; PASS, HOST TESTED). Outputs are
  **not bit-identical**, as expected for f32:
  * vs `backend-scalar`: `max_abs_diff=7.6293945e-6`, `non_bit_equal=7001/8192`,
    OUNPU `max_abs_err=2.9470501115014258e-5`, baremetal
    `max_abs_err=2.3748455216576758e-5`.
  * vs `backend-aarch64` (`aarch64-neon`): `max_abs_diff=3.0517578e-5`,
    `non_bit_equal=7625/8192`, OUNPU `max_abs_err=2.9470501115014258e-5`,
    aarch64 `max_abs_err=3.707350050063951e-6`.
  * Row-range path `100..356` matches the full result's rows bit-identically
    and vs `backend-scalar` reports `max_abs_diff=7.6293945e-6`,
    `non_bit_equal=3521/4096`.
* **Serial vs worker pool bit-identical**
  (`serial_and_worker_pool_are_bit_identical`, `shape=64x1536x384`, above
  OUNPU's `PACK_MIN_BYTES` and `PARALLEL_MIN_MACS` thresholds so packing and
  GEMM both split): `SerialTaskPool` (`workers=1`) and a 4-thread
  `platform_api::WorkerPool` test double wrapped by `WorkerPoolTaskPool`
  produce identical packed bytes (`2359296`) and identical output bytes
  (`98304`) (PASS, HOST TESTED).
* **Invalid shapes/contracts** (`invalid_shapes_and_contracts_are_rejected`):
  zero dimensions, wrong source length/data length, F16/Q4_0/Q8_0 weights,
  quantized activation contracts, padded bound exceeding `max_tensor_bytes`,
  `max_dim`/`max_batch_tokens` limits, memory budget `OutOfMemory`, zero
  tokens, invalid row ranges, q8 handle with f32 activation, raw/forged/wrong
  shape weight handles, short activation/output buffers, unsupported op,
  out-of-bounds `write`/`read`, double-free/freed handles and invalid fences
  all return typed `BackendError`s (PASS, HOST TESTED).

Not tested in K1: QEMU/EMULATED execution, any physical-device execution
(PENDING, and none attempted), kernel/ image wiring (not done; `kernel/`
untouched), and ledger admission of transient scratch (PENDING).

## 7. K2 kernel variant design

Status: **design only, no production code changed in this step**. Only this
section was appended. Everything described as future work is **PENDING / NOT
TESTED**; existing-code claims are **SOURCE VERIFIED** from the cited lines,
and the two model checks in 7.4 are **HOST TESTED**. Citations to
`crates/inference-core/src/lib.rs` lines >= 1481 use the `phase21` tree with
X6/X7 merged (X6 commit `099fd51`); this K1 branch only carries through X5, so
the same APIs exist there with shifted line numbers.

### 7.1 Constraints and current kernel shape (SOURCE VERIFIED)

* **C21-2 / C21-3.** `kernel/Cargo.toml` and `kernel/Cargo.lock` must never
  name OUNPU or the adapter; the OUNPU variant is built from
  `integrations/ounpu-kernel/`, whose adapter graph is already verified to
  contain only `ounpu-core` (`alloc`) and `ounpu-cpu-kernels` for the
  portable subset (`integrations/ounpu-kernel/Cargo.toml:11-15`, §6.2).
* **The default kernel is one no_std/no_main binary crate.**
  `kernel/Cargo.toml:8-10` declares only `[[bin]] bmllm-kernel` at
  `src/main.rs`; `kernel/src/main.rs:7-8` is `#![no_std] #![no_main]`, lists
  every module (`:12-26`), selects the board (`:33-37`), installs the
  `#[global_allocator]` `ALLOC` (`:39-41`), owns the `global_asm!` image
  header/entry/vectors/secondary entry (`:48-398`), mode dispatch
  (`:408-514`), `bmllm_main` (`:518-520`, `:597-644`) and the `#[no_mangle]
  extern "C" fn kernel_main` entries (`:646-676`). `exceptions.rs` owns the
  `#[panic_handler]` (`kernel/src/exceptions.rs:56-72`). `kernel/build.rs:1-7`
  passes `-T kernel/linker.ld` and `--gc-sections`; `kernel/.cargo/config.toml`
  selects `aarch64-unknown-none` and the PIE/relocation flags;
  `kernel/mkimage.sh:10-29` runs `cargo build --release "$@"` and objcopies
  `target/aarch64-unknown-none/release/bmllm-kernel` to `.img`.
* **The inference seam exists.** `kernel/src/infer.rs:229-271` builds the
  unified ledger and the CPU session after `admit_session_plan`; the CPU path
  executes `Aarch64` on `platform.workers` (`:293-309`, `:350`), prints
  `PROFILE` from `telemetry::write_profile_json` (`:37-44`), and prints
  `MODEL`/`TIMINGS` (`:383-405`) followed by the memory ledger (`:407-408`).
  X5/X6 in `phase21` provide `AcceleratorConfig`
  (`crates/inference-core/src/lib.rs:1481-1510`), `plan_with_accelerator`
  (`:5862-5875`), `attach_accelerator` (`:5882-5930`),
  `detach_accelerator` (`:5936-5989`), `backend_execution_report`
  (`:5854-5860`), `op_counters`/`fallback_counts`/`schedule_stats`
  (`:6022-6037`) and the `BackendMemory` bridge
  (`crates/inference-core/src/memory.rs:40-50`). `attach_accelerator` calls
  `admit_and_charge` before every backend allocation, including each prepared
  weight bound before `prepare_weight` (`crates/inference-core/src/lib.rs:2156-2201`,
  `:2243-2330`), and charges/releases through `BackendMemory`
  (`:1788-1884`, `:5936-5989`).
* **The K1 adapter still has hidden scratch and borrow-lifetime gaps** (see
  7.6): it borrows its `TaskPool` (`integrations/ounpu-kernel/src/adapter.rs:115-143`),
  transposes weights into a transient `Vec` before OUNPU packing
  (`adapter.rs:696-715`), and allocates a transient full/sliced output `Vec`
  per `MatMulPrepared` (`adapter.rs:469-504`). Its `KernelBackendMemory` peer
  does not exist yet in `kernel/src/infer.rs`.

### 7.2 Kernel lib + tiny default bin and the link-time factory hook (design)

**Split.** Add `kernel/src/lib.rs` as the library target `bmllm_kernel`
(`kernel/Cargo.toml` gains `[lib] name = "bmllm_kernel" path =
"src/lib.rs"`). Move the current body of `src/main.rs` into it: module graph,
board alias, `#[global_allocator]`, `global_asm!`, mode dispatch, `bmllm_main`
and `kernel_main` (the same items cited in 7.1). Keep the existing
`[[bin]] name = "bmllm-kernel" path = "src/main.rs"` output name/path so
`kernel/mkimage.sh:26-28` is untouched; `src/main.rs` becomes a tiny
`#![no_std] #![no_main]` crate with `extern crate bmllm_kernel as _;` and
one `#[no_mangle]` factory definition. The kernel package gains only the
bare-metal path dependency `backend-api = { path = "../crates/backend-api" }`
for the hook return type; `backend-api` is already a transitive package in
`kernel/Cargo.lock:15-20`, and `grep -i ounpu kernel/Cargo.toml
kernel/Cargo.lock` must remain empty. Moving the crate root into the library
does not add OUNPU to the default graph and leaves `kernel/Cargo.toml`'s
profile (`:51-59`) and `kernel/build.rs` link arguments in force for the
default bin.

**Hook.** The library declares, and never defines, a link-time Rust-ABI
factory symbol:

```rust
pub struct AcceleratorHook {
    pub backend: alloc::boxed::Box<dyn backend_api::AcceleratorBackend>,
    /// Kernel id printed in provenance (the adapter already defines
    /// `KERNEL_MATMUL_F32_PREPARED` in `integrations/ounpu-kernel/src/adapter.rs:15-20`).
    pub kernel_id: &'static str,
}
pub type AcceleratorFactoryResult = Option<AcceleratorHook>;

extern "Rust" {
    fn bmllm_accelerator_factory(
        workers: &'static dyn platform_api::WorkerPool,
    ) -> AcceleratorFactoryResult;
}
```

The default `kernel/src/main.rs` defines this same symbol returning `None`;
the integrations variant bin defines it returning `Some(AcceleratorHook {
backend: Box::new(OunpuCpuBackend ...), kernel_id:
ounpu_kernel_adapter::KERNEL_MATMUL_F32_PREPARED })`. The call site in the
library is the only `unsafe` needed (`// SAFETY:` required by
`kernel/Cargo.toml:49`): the symbol is resolved at link time from the final
bin in the same image, with no dynamic loading. The hook takes a `'static`
worker-pool handle because `Session::attach_accelerator` takes
`Box<dyn AcceleratorBackend>` (`crates/inference-core/src/lib.rs:5882-5886`)
and K1's backend borrows its pool; kernel lib exposes a static
`board::worker::WorkerPool::new()` reference (the type is a ZST handle over
global worker state, `platform/qemu-virt/src/worker.rs:414-421`, re-exported
by alioth at `platform/alioth/src/lib.rs:43`), and the K2 adapter change
(7.6) makes `OunpuCpuBackend` own its boxed/static pool so the backend is
`'static`. The default bin therefore never links the adapter or OUNPU; the
variant bin links kernel lib + adapter and defines only the factory symbol;
the image entry stays the library's `global_asm!`/`kernel_main` (the bin only
pins the lib with `extern crate` so `linker.ld`'s `KEEP(*(.text.boot))` at
`kernel/linker.ld:11-14` retains the image entry). (Design; build and symbol
checks PENDING.)

**Default image identity.** Byte-identical output is **not claimed and is
expected to differ**: the split changes the crate/object layout under
`lto = "fat"`/`codegen-units = 1` (`kernel/Cargo.toml:51-56`), moves the
allocator/panic/assembly roots into an rlib, and adds the factory symbol and
the opt-in branch call site to the default bin even though its factory
returns `None`. The implementation step must record before/after ELF/Image
SHA-256 and sizes and report the delta rather than hide it. What can be proved
is behavioral equivalence and graph separation: with no accelerator bootarg
the kernel lib does not call the factory, `AcceleratorConfig::default()`
disables every upload/contract (`crates/inference-core/src/lib.rs:1499-1509`)
and the existing CPU `Session` path is unchanged; the default image ELF must
contain no `ounpu`/`OunpuCpuBackend` symbols or strings (`llvm-nm`/`strings`
check), and QEMU smoke/selftest and `tools/qemu-infer.sh` must still match
the reference vectors. Existing `tools/verify.sh` stages stay valid because
they build the same package/bin names (`tools/verify.sh:158-180`,
`tools/ci/nostd.sh:16-29`); `kernel-clippy` now lints lib+bin, `kernel-build`
still emits `target/aarch64-unknown-none/release/bmllm-kernel`, and
`kernel/mkimage.sh` and every QEMU script invoking it are unchanged.
`cargo fmt --all` at the root does not include `kernel/` or the excluded
`integrations/` workspace (`Cargo.toml:39`). The alternative—keeping the
default bin untouched and duplicating/path-including kernel modules into an
external bin—was rejected because it would duplicate the crate root, module
graph, allocator and entry definitions (drift risk and vendored-copy
maintenance) and cannot inherit crate-level `#![no_std]`/`global_asm!`
cleanly.

### 7.3 How the variant is built (design; PENDING)

* **Integration workspace additions.** In `integrations/ounpu-kernel/Cargo.toml`
  add an optional path dependency `bmllm-kernel = { path = "../../kernel",
  optional = true }`, features `kernel-image = ["dep:bmllm-kernel"]` and
  `embed-model = ["kernel-image", "bmllm-kernel/embed-model"]`, and
  `[[bin]] name = "bmllm-kernel-ounpu" path = "src/variant_bin.rs"
  required-features = ["kernel-image"]`. Host tests and `cargo clippy
  --workspace --all-targets` without features therefore never compile the
  bare-metal kernel or adapter image target, keeping the K1 host suite as-is
  (`integrations/ounpu-kernel/Cargo.toml:1-37`). The variant package's
  release/dev profiles already match `kernel/Cargo.toml:51-59` verbatim
  (`integrations/ounpu-kernel/Cargo.toml:29-37`), which matters because Cargo
  ignores a path dependency's `[profile.*]` when it is built inside another
  workspace.
* **Variant bin.** `integrations/ounpu-kernel/src/variant_bin.rs` is
  `#![no_std] #![no_main]`, links `bmllm_kernel` and defines the
  `#[no_mangle] pub extern "Rust" fn bmllm_accelerator_factory(...)`
  returning `Some(AcceleratorHook { backend, kernel_id })` where backend
  owns `WorkerPoolTaskPool` over the kernel's static pool, `OunpuCpuBackend`
  with the K2 scratch/pool constructors (7.6), and the OUNPU task pool is
  `WorkerPoolTaskPool` (`integrations/ounpu-kernel/src/adapter.rs:49-71`).
  The kernel lib still supplies the allocator/panic handler/entry.
* **Target flags and linker script.** Add `[target.aarch64-unknown-none]
  rustflags` to `integrations/ounpu-kernel/.cargo/config.toml` mirroring
  `kernel/.cargo/config.toml:4-10` (relocation-model=pic, `-pie`,
  `-Bsymbolic`, max page size 4096), keeping the existing `[net]
  git-fetch-with-cli = true` block (`:1-5`) and not setting `[build] target`
  so host adapter tests keep the host target. Add
  `integrations/ounpu-kernel/build.rs` that, only when the target is
  `aarch64-unknown-none`, emits `-T{repo}/kernel/linker.ld` and
  `--gc-sections` (the kernel package's `build.rs` emits these for its own
  targets, not reliably for another workspace's final bin). Runtime path is
  unchanged: `kernel/linker.ld:4-55` still supplies the `_image_start` entry
  and `__image_size`; `platform/qemu-virt/build.rs:1-49` resolves
  `BMLLM_MODEL_PATH` against the repo root regardless of the caller's cwd.
* **Image script.** Add `integrations/ounpu-kernel/mkimage-variant.sh` (do
  not change `kernel/mkimage.sh`, keeping the default builder OUNPU-free).
  It `cd`s to the integration workspace, runs
  `cargo build --release --target aarch64-unknown-none --features
  kernel-image "$@"` (callers pass `--features embed-model` with
  `BMLLM_MODEL_PATH=models/stories260K-f32.gguf` or
  `models/stories15M-f32.gguf`), discovers `llvm-objcopy` exactly as
  `kernel/mkimage.sh:12-24` does, converts
  `target/aarch64-unknown-none/release/bmllm-kernel-ounpu` to
  `target/aarch64-unknown-none/release/bmllm-kernel-ounpu.img`, and prints
  the path. The adapter's `cargo tree --target aarch64-unknown-none` remains
  the C21-3 subset for the library package; the variant image's tree adds the
  bare-metal kernel graph but must still show no `std`, `libc`, `ash`,
  `openunifiednpu`, or `ounpu-backend-cpu` (C21-3).

### 7.4 Real f32 models and opt-in boot arg (model check HOST TESTED; wiring design PENDING)

**Model check (HOST TESTED, PASS).** A GGUF v3 header/tensor-table parse of
the resolved `models/` symlinks (`stat -L` plus a Python parser, this step;
`models/README.md:21-34` documents both as F32 GGUF v3 copied byte-for-byte)
found:

| Model | Size (bytes) | GGUF arch | Layers | Embd | Tensors / types | Projection matrices | Packed prepared bytes (sum of `packed_len`) | Max cols / max rows |
|---|---:|---|---:|---:|---|---:|---:|---|
| `stories15M-f32.gguf` | 98,357,920 | llama | 6 | 288 | 57 / all F32 | 43 (6×7 + output) | 60,751,872 | 768 / 32000 |
| `stories260K-f32.gguf` | 1,185,376 | llama | 5 | 64 | 48 / all F32 | 36 (5×7 + output) | 1,047,552 | 172 / 512 |

Both are Llama-family and every projection matrix is F32, so they exercise
the f32 prepared contract. The packed sums use OUNPU's bound formula
`packed_len(k=cols, n=rows, false) = ceil(rows/8) * cols * 8 * 4` (`NR = 8` at
`OUNPU@361cc523: crates/ounpu-cpu-kernels/src/gemm.rs:62,210-215`); the
projection counts match X6's visitor pattern (7 per layer + output, cf.
synthetic 15 weights for 2 layers at
`crates/inference-core/tests/accelerator_dispatch.rs:530,567`). Using X5's
`max_tokens = min(PREFILL_BATCH=16, caps.max_batch_tokens)` sizing
(`crates/inference-core/src/lib.rs:2035-2051`; `PREFILL_BATCH = 16`),
expected staging sizes are 49,152 B input / 2,048,000 B output for stories15M
and 11,008 B / 32,768 B for stories260K, before the table and two device
buffers; both fit the QEMU 2 GiB configuration and the kernel's current
512 MiB session budget (`kernel/src/infer.rs:237-242`). Reference vectors
for both f32 models exist with 64-token greedy outputs
(`tests/vectors/stories15M-f32.json`, `tests/vectors/stories260K-f32.json`).
(These are model/header checks only; no kernel or QEMU inference was run in
K2.)

**Boot arg and config (design).** `run_mode` already prints all `bmllm.*`
tokens (`kernel/src/main.rs:438-447`) and has `bootarg_value`
(`:542-547`). Recognise `bmllm.accel=ounpu-f32` only in `infer::run`:

* absent, `off`, or `none`: do not call the factory and use the existing CPU
  path unchanged (the default `AcceleratorConfig` disables all uploads;
  `crates/inference-core/src/lib.rs:1499-1509`).
* `bmllm.accel=ounpu-f32`: this is the explicit C21-5 opt-in for the
  tolerance-based f32 path. Build
  `AcceleratorConfig { allow_f32_matmul: true, allow_q8_0_f32_matmul: false,
  allow_numeric_change: true, fallback: FallbackPolicy::DISABLED,
  max_wait_ticks: 0, device_buffer_alignment: Alignment::BYTE }`
  (`crates/inference-core/src/lib.rs:1481-1510`). `allow_f32_matmul &&
  allow_numeric_change` is exactly the gate X6 uses for F32 weights
  (`crates/inference-core/src/lib.rs:1912-1926`); `q8_0_f32_activation` is
  false in the adapter (`adapter.rs:529-547`). `FallbackPolicy::DISABLED`
  keeps failures loud (typed `InferenceError::Accelerator`; X6 also disables
  fallback in the Llama plan scheduler at
  `crates/inference-core/src/lib.rs:3888-3911`); non-projection nodes are
  placed on CPU, not counted as fallback (X1 decision 2).
* Any other `bmllm.accel=` value, a `None` factory (for example default CPU
  image given the boot arg), or a model whose planned
  `prepared_weight_count` is not the expected Llama projection count
  (`7*n_layers+1`; 43/36 for the two f32 models) must print a typed
  `BMLLM: INFER FAIL` and stop, not silently run CPU. K2 QEMU acceptance is
  scoped to these Llama f32 models; Qwen3.5 remains governed by C21-5's CPU
  recurrent-state rule.

**Attach sequence in `infer::run` (design).** (1) capture heap baseline after
`Session::new` (`kernel/src/infer.rs:265-271`); (2) obtain the factory hook
`Option<AcceleratorHook>`; (3) call `Session::plan_with_accelerator(&model,
&session_opts, &*backend, &config)` (allocation-free, calls only
`capabilities`/`prepared_weight_bytes`, `crates/inference-core/src/lib.rs:5862-5875`);
(4) admit base + accelerator buffers before `Session::new` with the same
sequential budget/largest-free-block rule as `admit_session_plan`
(`crates/inference-core/src/memory.rs:252-283`), using the plan's
`base()`/`accelerator()`/`backend_buffers_bytes()` accessors
(`crates/inference-core/src/lib.rs:1642-1669`); (5) create the session and
call `attach_accelerator(Box::new(backend), config,
Box::new(KernelBackendMemory::new(...)))`. `KernelBackendMemory` implements
`BackendMemory` (`crates/inference-core/src/memory.rs:47-50`) over a
`telemetry::memory::MemoryLedger`: `admit_and_charge(bytes)` refreshes
`largest_free_block` from `board::heap::stats()` (`platform/qemu-virt/src/heap.rs:356-373`),
calls `ledger.admit(bytes)` and on success `ledger.add(BackendBuffers,
bytes)`; `release(bytes)` calls `ledger.sub(BackendBuffers, bytes)`. Budget
is `session_opts.max_bytes - base_plan.total_bytes()`. This ordering also
protects OUNPU's infallible pack allocation (`vec![0; bound]` at
`OUNPU@361cc523: crates/ounpu-cpu-kernels/src/gemm.rs:449-459`): the bound is
admitted before `prepare_weight`, and X5 verifies
`handle.len_bytes == bound` (`crates/inference-core/src/lib.rs:2196-2218`).
On attach failure the error path releases/rolls back (`:2163-2171`,
`:2243-2335`).

**Provenance in PROFILE/TIMINGS (design).** Leave the default CPU lines
unchanged. When an accelerator is attached, append to the `TIMINGS` line
(after `tokens=...`, preserving the prefixes parsed by
`tools/bench-profile.sh:133`) `accel_backend="<capabilities().name>"
accel_kernel="<hook.kernel_id>" accel_fallbacks=<fallback total>
accel_timeouts=<schedule timeouts> accel_poisons=<poison events>`; the value
for the K1 adapter is backend `"ounpu-cpu-adapter"` and kernel
`"ounpu-cpu-kernels::gemm::matmul_f32_prepared"`
(`integrations/ounpu-kernel/src/adapter.rs:15-47`). For `PROFILE`, keep the
JSON object at end of line (regex at `tools/bench-profile.sh:136`) and insert
`"accel_backend":"...","accel_kernel":"..."` before the final `}` only when
attached; default `write_profile_json` output (`:517-589`) and all existing
consumers keep working. Also print a machine-readable `BMLLM: ACCEL ...`
line with attach sizes, counters and detach result (7.5) so a QEMU script can
assert every acceptance criterion. `emit_profile` has many failure call
sites (`kernel/src/infer.rs:183-409`); thread an optional provenance through
`infer::run` without changing the default formatting.

### 7.5 QEMU acceptance plan (design; NOT TESTED / PENDING)

Add `integrations/ounpu-kernel/qemu-accel-f32.sh` (new script under the
integration workspace; leave existing `tools/qemu-*.sh` and
`tools/verify.sh` stages unchanged, using the same QEMU template as
`tools/qemu-infer.sh:27-31`: `qemu-system-aarch64 -M virt,gic-version=3 -cpu
cortex-a76 -smp 4 -m 2G -nographic -kernel <img> -append "bmllm.mode=infer
bmllm.thermal=allow-nosensor ..."`). For each model (`stories260K-f32` first,
then `stories15M-f32`):

1. Build the default image with `BMLLM_MODEL_PATH=<model>
   kernel/mkimage.sh --features embed-model` (unchanged path), and the variant
   image with `BMLLM_MODEL_PATH=<model>
   integrations/ounpu-kernel/mkimage-variant.sh --features embed-model`.
2. Run CPU default image with plain infer args; run variant image with
   `bmllm.accel=ounpu-f32`; optionally run the variant image without the boot
   arg and require it to match CPU (proves the factory is opt-in). Compare
   `BMLLM: TOKENS` lists over the fixed 64-token greedy workload
   (`MAX_TOKENS = 64` at `kernel/src/infer.rs:151`, prompt `"Once upon a
   time"` at `:136-149`) and report `tokens_match=N/64` (and also compare
   against the `tests/vectors/<model>.json` reference). PASS requires all 64
   IDs equal; report the first mismatch index on failure.
3. **Logit difference (acceptance-only boot arg).** Add an additive
   `bmllm.accel.compare=1` mode (valid only with `bmllm.accel=ounpu-f32`,
   refusing unknown values) that runs a CPU `Session` and an accelerated
   `Session` on the same loaded model/prompt (or sequential comparison
   storage; model is shared by `&Model`), runs the same greedy steps, and
   compares `session.logits()` elementwise after prefill and each decode
   step (`Session::logits`, `crates/inference-core/src/lib.rs:6345`;
   X6 tests use the same logits comparison at
   `crates/inference-core/tests/accelerator_dispatch.rs:513-555`). Print
   `BMLLM: ACCEL_COMPARE tokens_match=<0|1> matched=<n> total=64
   logits_compared=<m> max_logit_abs_diff=<f32>
   non_bit_equal_logits=<k>/<m> bit_identical=<0|1>`. Not-bit-identical is
   expected (K1 host evidence: max abs diff 7.6293945e-6 vs `backend-scalar`
   and 3.0517578e-5 vs `backend-aarch64` on 16×512×512, §6.2); QEMU values
   are **NOT TESTED** until the run and must be reported verbatim, with
   greedy-token match as the PASS criterion and the measured max diff
   documented for C21-5.
4. **Per-backend counts and zero fallbacks.** Print in `BMLLM: ACCEL`:
   `prepared_weights=<n> prepared_weight_bytes=<n> device_bytes=<n>
   host_staging_bytes=<n> total_charged_bytes=<n>` from
   `AcceleratorAttachReport` (`crates/inference-core/src/lib.rs:1674-1682`),
   plus `backend_id=<0|1> cpu_nodes=<n> accel_nodes=<n> cpu_matmul=<n>
   accel_matmul=<n> logical_matmul=<n> fallback_total=<n>
   schedule_fallback_nodes=<n> timeouts=<n> poison_events=<n>
   executed_nodes=<n> placed_nodes=<n>` from
   `backend_execution_report()`/`op_counters()`/`fallback_counts()`/
   `schedule_stats()` (`crates/inference-core/src/lib.rs:5854-5860`,
   `:6022-6037`; `FallbackCounts::total` at
   `crates/backend-api/src/fallback.rs:233-238`). Acceptance assertions match
   X6's host test (`crates/inference-core/tests/accelerator_dispatch.rs:546-556`):
   `backend_id == Some(1)`, `accel_matmul == logical_matmul` (no CPU MatMul
   on all-F32 Llama), `cpu_matmul == 0`, `accel_nodes > 0`, `cpu_nodes > 0`
   (non-projection nodes stay on CPU), `prepared_weights == 36` / `43` and
   `prepared_weight_bytes == 1,047,552` / `60,751,872` for stories260K /
   stories15M (from 7.4; measured attach report must confirm), and
   `fallback_total == 0`, `schedule_fallback_nodes == 0`, `timeouts == 0`,
   `poison_events == 0`, `executed_nodes == placed_nodes`. Any fallback is a
   FAIL (contract 12).
5. **Heap returns to baseline after detach.** Capture `baseline_live =
   ALLOC.live_bytes()` (`kernel/src/main.rs:39-41`,
   `crates/benchmark/src/alloc_counter.rs:31-35`) and
   `baseline_heap = board::heap::stats()` (`free_bytes`, `largest_free_block`,
   `free_blocks`, `lost_bytes`; `platform/qemu-virt/src/heap.rs:308-323`)
   after `Session::new` and before calling the factory/plan/attach in the
   single-session accelerated run (not the compare mode, where a second
   session would perturb the baseline). After generation call
   `session.detach_accelerator()` (`crates/inference-core/src/lib.rs:5936-5989`),
   require `outcome == Released`, `freed_handles == prepared_weights + 2`
   (one handle per prepared weight plus activation input/output; see X6 test
   `crates/inference-core/tests/accelerator_dispatch.rs:565-570`),
   `released_bytes == attach.total_charged_bytes`,
   `!session.accelerator_attached()`, `session.accelerator_memory() == 0`,
   ledger `BackendBuffers == 0` after `fill_session_memory`
   (`crates/inference-core/src/memory.rs:161`),
   `ALLOC.live_bytes() == baseline_live`,
   `board::heap::stats().free_bytes == baseline_heap.free_bytes`, and
   `lost_bytes == 0`; print `BMLLM: ACCEL_DETACH outcome=released
   freed_handles=<n> released_bytes=<n> baseline_live=<n> live_after=<n>
   baseline_free=<n> free_after=<n> baseline_largest=<n> largest_after=<n>
   baseline_blocks=<n> blocks_after=<n> lost_bytes=<n> heap_baseline=ok|FAIL`.
   `largest_free_block`/`free_blocks` after detach are reported (not required
   to equal baseline if coalescing/arena state changes), while live/free
   bytes returning to baseline and zero lost bytes are PASS gates.
   Any non-`Released` outcome, retained handle/byte, or mismatch is FAIL.

### 7.6 K2 adapter fix: remove transient Vec allocations with ledger-admitted caller scratch (design; PENDING)

K1 §6.1 documented the hidden allocations. K2 changes
`integrations/ounpu-kernel/src/adapter.rs` as follows:

1. **No transpose transient.** Replace the `transposed` Vec plus
   `gemm::prepare_weights` (`adapter.rs:690-715`) with OUNPU's existing
   `gemm::pack_b_columns(k=cols, n=rows, false, &fill, pool)`
   (`OUNPU@361cc523: crates/ounpu-cpu-kernels/src/gemm.rs:448-460`,
   `FpWeightColumns` at `OUNPU@361cc523: crates/ounpu-core/src/backend.rs:89-90`) and
   a `Sync` closure that reads the caller's GGML row-major F32 bytes
   `[rows][cols]` directly and fills each packed `NR=8` panel column-wise:
   panel element `(kk, j)` comes from weight row `range.start + j`, column
   `kk`. `pack_b_columns`'s returned Vec is the persistent packed weight
   handle storage, exactly `prepared_weight_bytes == packed_len(k, n,
   false)` (the bound X5 admits before calling `prepare_weight`,
   `crates/inference-core/src/lib.rs:2196-2201`; verify length after
   packing as today). No full-weight transpose buffer is allocated.
2. **No per-op output Vec.** For full-row `MatMulPrepared` (the only form
   X6 emits: `row_start: 0, row_end: slot.rows` at
   `crates/inference-core/src/lib.rs:2443-2455`), call OUNPU's
   `matmul_f32_prepared` (`adapter.rs:476-484`; OUNPU `gemm.rs:504-516`)
   writing directly into the validated output handle's slot bytes, borrowing
   the weight/x slots immutably and the out slot mutably as disjoint slots
   (`split_at_mut`/slice disjoint borrows; keep `#![forbid(unsafe_code)]` at
   `integrations/ounpu-kernel/src/lib.rs:19` and reject aliasing handles in
   `check_op`). For a non-full row range (K1 host test path, not used by
   X6), require a caller-owned scratch slice `OunpuCpuScratch { output: ... }`
   configured at backend construction, sized `tokens_max * rows_max * 4`
   (the X5 output-staging size: 2,048,000 B for stories15M, 32,768 B for
   stories260K); if missing, return a typed `UnsupportedCapability` rather
   than allocating. The kernel admits these scratch bytes to the ledger
   before allocating them, through the factory/constructor and preferably an
   additive `AcceleratorBufferKind::AdapterScratch` plan entry in
   `crates/inference-core/src/lib.rs:1521-1559,2060-2140` so
   plan/attach/detach account it like the other buffers (no hidden allocator
   use; `plan.accelerator()` should include it before `attach`).
3. **Fixed metadata and owned pool.** Replace `slots: Vec<Slot>` growth
   (`adapter.rs:115-143`) with a fixed-capacity array bounded by
   `ACCELERATOR_MAX_WEIGHTS + 2` handles (`crates/inference-core/src/lib.rs:1514`;
   512 prepared weights plus activation input/output), so the adapter does no
   `Vec` metadata allocation and only the ledger-admitted handle payloads and
   caller scratch consume memory. Make the pool owning rather than borrowed
   (`slots`-sized backend `'static`; e.g. store `Box<dyn TaskPool>` or a
   `WorkerPoolTaskPool` over a static/owned handle), so the factory can
   return `Box<dyn AcceleratorBackend>` without a lifetime escape; the
   kernel's ZST `WorkerPool` (`platform/qemu-virt/src/worker.rs:414-421`)
   makes this free of extra state. Account the `Box`/fixed backend struct in
   the admission callback/plan too (C21-6; no untracked allocation before
   attach).
4. **Verification (design, NOT TESTED yet).** Update K1 host tests to pass
   the caller scratch for row ranges and add a dedicated counting-allocator
   host test (pattern: `crates/benchmark/src/alloc_counter.rs:11-55` and the
   platform zero-alloc tests) asserting zero transient heap allocations in
   `prepare_weight` beyond the ledger-bound packed handle and zero
   allocations in full-range `MatMulPrepared`; re-run `cargo test`,
   `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo build --target aarch64-unknown-none`, and `cargo tree` C21-3
   checks in `integrations/ounpu-kernel`. Note the OUNPU `pack_b_columns`
   `vec!` is still the persistent handle allocation; if allocator-level
   pre-allocation is required later, an additive OUNPU fill-into-slice API
   (`C21-4` additions only) would replace it, while the ledger-ordered
   admission here already prevents unbudgeted packing on the kernel heap.

### 7.7 K3 result: kernel lib split and `bmllm.accel` refusal (implemented)

Status: **implemented; host/cross-build and QEMU gates PASS**. Files changed
in this step: `kernel/Cargo.toml`, `kernel/Cargo.lock` (one dependency entry),
new `kernel/src/lib.rs`, `kernel/src/main.rs`, `kernel/src/infer.rs`, and this
section. No OUNPU adapter or integration-bin wiring was added (that remains
K4); `kernel/Cargo.toml` and `kernel/Cargo.lock` contain no OUNPU or adapter
name.

**What changed (SOURCE VERIFIED).**

* `kernel/Cargo.toml:8-14` declares the library `bmllm_kernel` at
  `src/lib.rs` plus the unchanged `bmllm-kernel` binary at `src/main.rs`;
  `kernel/Cargo.toml:36` adds only the bare-metal `backend-api` path
  dependency for the hook type. `kernel/Cargo.lock:44-68` lists
  `bmllm-kernel` with its existing dependencies plus `backend-api`; no new
  package and no OUNPU/adapter entry is present.
* The former body of `main.rs` now lives in `kernel/src/lib.rs`:
  `#![no_std]` at `:8`, modules at `:10-28`, board selection at `:35-36`,
  `#[global_allocator]` at `:38-40`, `global_asm!` at `:157`, and the entry
  functions/mode dispatch further down (same code moved intact). The
  library exposes `AcceleratorHook { backend, kernel_id }` and
  `AcceleratorFactoryResult` at `:44-59` and declares the `extern "Rust"`
  symbol `bmllm_accelerator_factory(workers: &'static dyn
  platform_api::WorkerPool) -> AcceleratorFactoryResult` at `:61-65`; the
  call is wrapped with a `// SAFETY:` comment at `:67-77` (link-time symbol
  from the final bin, no dynamic loading). A static ZST
  `board::worker::WorkerPool::new()` handle at `:79-83` supplies the
  `'static` worker-pool argument.
* `kernel/src/main.rs:1-19` is the tiny default binary:
  `#![no_std] #![no_main]` (`:9-10`), `extern crate bmllm_kernel as _;`
  (`:12`) to link the library and its allocator/panic/entry, and the
  `#[no_mangle] pub extern "Rust" fn bmllm_accelerator_factory(...)` at
  `:14-19` returning `None`.
* `bmllm.accel=` parsing is in `kernel/src/lib.rs:85-113`
  (`parse_accel_request`, first token wins): absent or `bmllm.accel=none`
  maps to `AccelRequest::None`, `bmllm.accel=ounpu-f32` maps to
  `AccelRequest::OunpuF32`, and any other value maps to
  `AccelRequest::Unknown(&str)`. `resolve_accel_request` at `:115-150` is
  called once from `infer::run` right after the mode line
  (`kernel/src/infer.rs:180-184`). It calls the hook only for
  `OunpuF32`; `None` leaves existing CPU behavior and output untouched.
  * Default bin + `bmllm.accel=ounpu-f32`: the factory returns `None`, so
    `kernel/src/lib.rs:134-139` prints
    `BMLLM: ACCEL requested=ounpu-f32 status=refused reason=no-factory
    fallback=cpu accel_fallbacks=1` and returns a refusal count of `1`; no
    accelerator is attached and inference runs CPU-only. The count is
    appended to the existing `TIMINGS` line as ` accel_status=refused
    accel_fallbacks=1` (`kernel/src/infer.rs:398-413`); default runs (no
    boot arg or `none`) produce no suffix and no `ACCEL` line.
  * A `Some(hook)` factory result in K3 prints
    `BMLLM: ACCEL requested=ounpu-f32 status=refused
    reason=attach-not-implemented kernel_id="<id>" fallback=cpu
    accel_fallbacks=1`, drops the backend and remains CPU-only
    (`kernel/src/lib.rs:121-133`; attachment is K4). An unknown value logs
    `status=refused reason=invalid-value fallback=cpu accel_fallbacks=1`
    (`:142-148`) and also counts one; it is never silently ignored.
  * `AccelRequest::None` is the absent/`none` branch (`:108-111`); absent is
    exercised by all QEMU gates, while explicit `none` shares the same branch
    (SOURCE VERIFIED, not separately booted).

**Commands and results (all foreground).**

| Command | Result | Evidence |
|---|---|---|
| `tools/verify.sh` (non-strict, repo root; full log kept in this step's temp log) | **PASS** — summary `23 PASS`, `0 FAIL`, `0 SKIP`; stages: fmt, clippy, host tests, platform host tests, no_std core, kernel clippy, platform qemu-virt/alioth clippy/build, alioth kernel clippy, tools safety guard, kernel build, qemu smoke, qemu inference parity, qemu disk selftest, qemu model switch lifecycle (+ smollm2, + qwen3.5), qemu qwen3.5 infer + chat, qemu model from disk (parity), qemu model from exFAT disk (parity), android lib | HOST TESTED + EMULATED (QEMU TCG, not hardware) |
| `tools/ci/nostd.sh kernel-clippy` | **PASS** | HOST TESTED |
| `tools/ci/nostd.sh alioth-kernel-clippy` (`BMLLM_MODEL_PATH=models/smollm2-135m-instruct-q4_0.gguf`) | **PASS** | HOST TESTED |
| `kernel/mkimage.sh` (default features) | **PASS** — produced `kernel/target/aarch64-unknown-none/release/bmllm-kernel.img` | HOST TESTED |
| `BMLLM_MODEL_PATH=models/stories15M-q4_0.gguf kernel/mkimage.sh --features embed-model` | **PASS** — produced the embedded-model image | HOST TESTED |
| `tools/qemu-smoke.sh` | **PASS** (`BMLLM: SELFTEST PASS`, `qemu-smoke: PASS`) | EMULATED |
| `tools/qemu-infer.sh` (inside verify.sh) | **PASS** — `qemu-infer: PASS (smp4 == smp1 == llama.cpp reference vectors, 64 tokens)`; `TOKENS`, `MODEL`, `TIMINGS` and `INFER PASS` show unchanged CPU format (no `accel_` suffix) | EMULATED |
| `tools/qemu-disk-lifecycle.sh`, smollm2 variant, qwen3.5 variant (inside verify.sh) | **PASS** — load/drop cycles returned live bytes to baseline (`heap_lost=0`) | EMULATED |
| `tools/qemu-qwen35.sh` (inside verify.sh) | **PASS** — 64-token exact match to vector case 1, chat and thinking turns PASS (EMULATED wall times 78.4 s / 50.3 s / 58.1 s reported by the script) | EMULATED |
| `tools/qemu-disk-model.sh` (inside verify.sh) | **PASS** — disk model verified, 64 tokens vs `smollm2-135m-q4_0.json`, corrupt-sidecar refusal PASS | EMULATED |
| Manual QEMU boot of the embedded `stories15M-q4_0` image with `-append "bmllm.mode=infer bmllm.thermal=allow-nosensor bmllm.accel=ounpu-f32"` (`-smp 4 -m 2G`) | **PASS** — log has `BMLLM: ACCEL requested=ounpu-f32 status=refused reason=no-factory fallback=cpu accel_fallbacks=1`, the same 64-token `BMLLM: TOKENS` as the CPU run, `BMLLM: TIMINGS ... tokens=64 accel_status=refused accel_fallbacks=1`, and `BMLLM: INFER PASS` | EMULATED |
| `grep -i 'ounpu\|adapter' kernel/Cargo.toml kernel/Cargo.lock` | **PASS** — no matches (C21-2) | SOURCE VERIFIED |
| `cargo fmt --all -- --check` (root, via verify.sh) | **PASS** | HOST TESTED |

Default image bytes were not compared to the pre-split image in this step and
are not claimed identical (K2 §7.2 explanation); behavioral gates above all
pass. Physical-device execution was not performed and remains **NOT TESTED /
PENDING**. Remaining K3/K4 work: wire the variant factory/attachment and K2
provenance/scratch fixes in a later step; explicit `none`/unknown parser
branches can be covered by future kernel tests if a host-testable helper is
split out.

### 7.8 K4 result: OUNPU variant bin, adapter fixes and QEMU acceptance (implemented)

Status: **implemented; host/cross-build and the new QEMU acceptance script
PASS**. All QEMU results are **EMULATED** (QEMU TCG, not hardware); host and
cross-build checks are **HOST TESTED**; physical execution remains **NOT
TESTED / PENDING**. Files changed: `integrations/ounpu-kernel/{Cargo.toml,
Cargo.lock,.cargo/config.toml,build.rs,src/{adapter,host_tests,variant_bin}.rs,
tests/zero_alloc.rs,mkimage-variant.sh}`, `kernel/src/{lib,infer}.rs`,
`tools/qemu-ounpu.sh` (new; not added to `tools/verify.sh`), and this section.
`kernel/Cargo.toml` and `kernel/Cargo.lock` are unchanged and still contain no
OUNPU/adapter name (`grep -i 'ounpu\|adapter'` no matches; C21-2).

**Variant binary and image build (SOURCE VERIFIED / HOST TESTED PASS).**

* `integrations/ounpu-kernel/Cargo.toml:11-28` adds optional
  `bmllm-kernel = { path = "../../kernel" }` (`kernel-image` feature),
  `embed-model` forwarding, and `[[bin]] bmllm-kernel-ounpu` gated by
  `required-features = ["kernel-image"]`, so host `cargo test`/`clippy`
  without features still builds only the adapter. The workspace's own
  release/dev profiles (`:42-50`) already match `kernel/Cargo.toml:51-59`.
  `.cargo/config.toml:7-13` adds the kernel's aarch64 PIE/relocation
  rustflags without overriding the host target; `build.rs:1-18` emits
  `-T ../../kernel/linker.ld` and `--gc-sections` only for
  `aarch64-unknown-none`.
* `integrations/ounpu-kernel/src/variant_bin.rs:1-27` is the `no_std`/
  `no_main` variant bin; it links `bmllm_kernel` and defines
  `#[no_mangle] pub extern "Rust" fn bmllm_accelerator_factory(workers)`
  returning `Some(AcceleratorHook { backend:
  Box::new(OunpuCpuBackend::new(WorkerPoolTaskPool::new(workers))),
  kernel_id: KERNEL_MATMUL_F32_PREPARED })`. `mkimage-variant.sh:1-29`
  builds the bin for `aarch64-unknown-none` and objcopies
  `target/aarch64-unknown-none/release/bmllm-kernel-ounpu` to `.img`.
  Build and variant-bin clippy (`cargo clippy --target
  aarch64-unknown-none --features kernel-image --bin bmllm-kernel-ounpu -- -D
  warnings`) are PASS (HOST TESTED); the adapter's full tree still contains
  only the C21-3 portable OUNPU crates for the default package.

**K2 adapter fixes (SOURCE VERIFIED / HOST TESTED PASS).**

* **Streaming pack, no transpose transient:** `prepare_weight`
  (`integrations/ounpu-kernel/src/adapter.rs:747-786`) calls
  `gemm::pack_b_columns(cols, rows, false, &fill, &self.pool)` with a `Sync`
  closure that reads the caller's GGML `[rows][cols]` bytes directly into
  `NR`-column panels; the returned Vec is the persistent packed handle
  storage of exactly `prepared_weight_bytes` (the bound X5 admitted before
  the call). The previous transposed Vec and `prepare_weights` call are gone.
* **Direct output writes and caller scratch:** `execute_op`
  (`adapter.rs:450-591`) borrows weight/x/output slots disjointly via
  `get_disjoint_mut` (`:501`) and calls `gemm::matmul_f32_prepared` straight
  into the output slot for full-row `MatMulPrepared` (the only form X6/X7
  emits); no transient full/sliced output Vec remains. Non-full row ranges
  require caller-owned scratch passed to `OunpuCpuBackend::with_scratch`
  (`:150-174`); missing/too-small scratch returns a typed
  `UnsupportedCapability`/`ExceedsLimit` rather than allocating. The caller
  owns allocation and ledger admission of that scratch; the kernel's full-row
  path needs none.
* **Fixed slot metadata and owned pool:** slot storage is a fixed
  `[Slot; MAX_BUFFER_HANDLES]` array with `MAX_BUFFER_HANDLES = 512 + 2`
  (`adapter.rs:90-96,120-173`) instead of growable `Vec<Slot>`, and
  `OunpuCpuBackend<P: TaskPool>` owns its pool by value, so the variant bin
  boxes a `'static` backend (`variant_bin.rs:22-26`).
* **Allocation-free submission report:** `submit_graph` returns
  `ExecutionReport { dispositions: Vec::new(), backend_ops: graph.len(),
  fallback_ops: 0, numerical_change: false }` (`adapter.rs:712-744`), which
  X6's `execute_prepared_matmul` explicitly accepts (`crates/inference-core/src/lib.rs:2464-2473`).
* **Host zero-allocation test:** `tests/zero_alloc.rs:1-392` uses a local
  `CountingAlloc` global allocator and asserts:
  `prepare_weight` performs exactly 1 allocation totaling exactly OUNPU's
  `prepared_weight_bytes` bound (no transpose allocation); 32 full-row
  `MatMulPrepared` submissions plus reads perform 0 allocation calls/bytes;
  partial-row execution with preallocated caller scratch performs 0
  allocation calls/bytes; and partial-row without scratch returns
  `UnsupportedCapability`. Result: `cargo test` in
  `integrations/ounpu-kernel` PASS — 4 unit tests + 1 zero-alloc integration
  test, 0 failed; `cargo clippy --all-targets -- -D warnings` PASS.
* **Known limitation (not hidden):** OUNPU's `gemm` path for `m > 1` allocates
  a per-worker packed-A `abuf` on every call
  (`OUNPU@361cc523: crates/ounpu-cpu-kernels/src/gemm.rs:675-676`), so prefill
  (batched tokens) is not zero-allocation inside OUNPU; steady-state decode
  uses `m = 1` GEMV and is proven zero-allocation below and in the host test.

**Kernel wiring, refusals and provenance (SOURCE VERIFIED / EMULATED PASS).**

* `kernel/src/lib.rs:115-159` adds typed `AccelRefusalReason` values
  (`no-factory`, `invalid-value`, `non-f32-model`,
  `unsupported-architecture`, `unsupported-model`, `plan-failed`,
  `prepared-set-mismatch`, `admission-refused`, `attach-failed`) and
  `log_accel_refusal` printing
  `BMLLM: ACCEL requested=<v> status=refused reason=<reason> fallback=cpu
  accel_fallbacks=1`; the count is appended to `TIMINGS` as
  `accel_status=refused accel_fallbacks=1`.
* `kernel/src/infer.rs:391-...` calls the hook only for
  `bmllm.accel=ounpu-f32` after the base session exists. `accel_model_refusal`
  (`:143-154`) rejects Qwen3.5, paged models and any GGUF model containing a
  non-F32 tensor with `reason=non-f32-model`; the plan's prepared weight
  count must equal `7 * n_layers + 1` or it refuses with
  `prepared-set-mismatch`. On success it builds
  `AcceleratorConfig { allow_f32_matmul: true, allow_q8_0_f32_matmul: false,
  allow_numeric_change: true, fallback: DISABLED, max_wait_ticks: 0,
  device_buffer_alignment: BYTE }`, calls `Session::plan_with_accelerator`
  (`:572-...`), checks `accel_total <= max_bytes - base_total`, and attaches
  with `KernelBackendMemory` (`:106-140`), whose `admit_and_charge` refreshes
  `largest_free_block` from `board::heap::stats()` and charges
  `BackendBuffers` before each X5 allocation. The attach line
  (`:623`) prints backend/kernel provenance, prepared counts/bytes, device
  and host staging bytes, total charged bytes and plan totals.
* `emit_profile_with_accel` (`infer.rs:49-78`) inserts
  `"accel_backend":"ounpu-cpu-adapter","accel_kernel":"ounpu-cpu-kernels::gemm::matmul_f32_prepared"`
  inside the existing PROFILE JSON object when attached (leaving the object
  at end-of-line for existing regexes; default CPU output unchanged).
  `TIMINGS` appends `accel_backend=... accel_kernel=... accel_fallbacks=...
  accel_timeouts=... accel_poisons=...` only when attached (`:892-901`).
  After generation the kernel prints `ACCEL_REPORT` counters (`:777-...`),
  `ACCEL_ALLOC` decode-allocation deltas measured around `session.decode`
  (`:704-...`, `:793-...`), detaches and prints `ACCEL_DETACH` with baseline
  live/free/largest/blocks/lost and `heap_baseline=ok|FAIL`
  (`:803-886`), comparing against the baseline captured right after
  `Session::new` before accelerator/resolution allocations and after dropping
  the prompt/generated/sampler buffers. `ACCEL_COMPARE` mode
  (`:178-270`, enabled by `bmllm.accel.compare=1` only with an attached
  accelerator) runs a CPU reference session and the accelerated session side
  by side and reports token matches, logits compared, `max_logit_abs_diff`,
  non-bit-equal logits and `bit_identical`.

**QEMU acceptance (`tools/qemu-ounpu.sh`; EMULATED PASS).** The script
builds the default CPU image and the variant image with embedded
`stories15M-f32` (`BMLLM_OU_UNPU_MODEL` overrides the model), boots CPU,
variant+`bmllm.accel=ounpu-f32`, and variant+`bmllm.accel=ounpu-f32
bmllm.accel.compare=1` under `-M virt,gic-version=3 -cpu cortex-a76 -smp 4
-m 2G -nographic`, and asserts every criterion in Python. Command run
foreground (repo root): `tools/qemu-ounpu.sh`; result **PASS**:

| Evidence item | Measured result (EMULATED, QEMU TCG) |
|---|---|
| Tokens vs default CPU image | `64/64` IDs identical (`29892,727,...,701,297`) |
| Attach/provenance | `backend="ounpu-cpu-adapter"`, `kernel="ounpu-cpu-kernels::gemm::matmul_f32_prepared"`, `prepared_weights=43`, `prepared_weight_bytes=60751872`, `activation_device_bytes=2097152`, `host_staging_bytes=2097152`, `prepared_table_bytes=3096`, `device_bytes=62849024`, `total_charged_bytes=64949272`, `plan_total_bytes=64949272` |
| Per-backend counters | `backend_id=1`, `accel_nodes=1600`, `cpu_nodes=4800`, `accel_matmul=2752`, `logical_matmul=2752`, `cpu_matmul=0`, `fallback_total=0`, `schedule_fallback_nodes=0`, `timeouts=0`, `poison_events=0`, `executed_nodes=6400`, `placed_nodes=6400`, `bounded_waits=6400` |
| Steady-state decode allocation | `decode_alloc_calls=0`, `decode_allocated_bytes=0` over `decode_steps=63` |
| Heap after detach | `outcome=released`, `freed_handles=45` (43 weights + 2 activation), `released_bytes=64949272`, `retained_handles=0`, `backend_buffers_after=0`, `baseline_live=3551155 == live_after=3551155`, `baseline_free=2039881904 == free_after=2039881904`, `baseline_largest=2012217344 == largest_after=2012217344`, `blocks 36 -> 50`, `lost_bytes=0`, `heap_baseline=ok` |
| Logit compare (`bmllm.accel.compare=1`) | `tokens_match=1`, `matched=64/64`, `steps_compared=64`, `logits_compared=2048000` (64×32000), `max_logit_abs_diff=3.290176392e-05`, `non_bit_equal_logits=1953361/2048000`, `bit_identical=0` (not bit-identical expected for f32 tolerance contract) |
| PROFILE/TIMINGS provenance | Accel log has `accel_backend`/`accel_kernel` (plus `accel_fallbacks=0 accel_timeouts=0 accel_poisons=0` in TIMINGS) and parseable PROFILE JSON with both fields; default CPU log has neither |
| Non-F32 refusal (manual variant image embedded with `models/stories15M-q4_0.gguf`, same `bmllm.accel=ounpu-f32` boot) | **EMULATED PASS**: `BMLLM: ACCEL requested=ounpu-f32 status=refused reason=non-f32-model fallback=cpu accel_fallbacks=1`, `TIMINGS ... tokens=64 accel_status=refused accel_fallbacks=1`, same 64 CPU tokens, `BMLLM: INFER PASS` |

**Default gates (HOST TESTED / EMULATED PASS).** `tools/ci/nostd.sh
kernel-clippy` PASS; `tools/ci/nostd.sh alioth-kernel-clippy` PASS;
`tools/ci/nostd.sh kernel-build` PASS; `tools/qemu-smoke.sh` PASS;
`cargo fmt --all -- --check` (root) PASS; `cargo clippy --workspace
--all-targets -- -D warnings` (root) PASS; `rustfmt --edition 2021 --check`
on the changed integration and kernel files PASS; `grep -i 'ounpu\|adapter'
kernel/Cargo.toml kernel/Cargo.lock` no matches; `tools/verify.sh` has no
`qemu-ounpu` reference. Note: running `cargo fmt --all --check` inside
`integrations/ounpu-kernel` also walks path dependencies and still reports
pre-existing formatting differences in unchanged `kernel/src/{bench_mode,
chat_mode,model_store,tui_mode}.rs` and `platform/*` files; the changed files
themselves are rustfmt-clean.

Open items not in K4: OUNPU `m>1` prefill `abuf` allocation remains inside
OUNPU (decode is zero-allocation as required); the acceleration boot arg is
wired in `bmllm.mode=infer` only (`chat`/`bench`/`tui`/`soak` unchanged);
`tools/qemu-ounpu.sh` is intentionally not in `tools/verify.sh` so the
default verification never resolves OUNPU; hardware execution remains
**NOT TESTED / PENDING**.
