# OpenUnifiedNPU audit (Agent G)

Audit date: 2026-12-15. Repository: <https://github.com/quanliew28/OpenUnifiedNPU>.
Pinned commit: `5c1e160fecbb0694623e5a2787947f30dd24790b`
(`Merge P17 HMX Stage 1: opt-in unified HMX experiment, negative result`,
authored 2026-12-15 08:07:07 +0800), obtained with a shallow clone
(`git clone --depth 1`, then `git rev-parse HEAD`).

This is a read-only source/architecture audit. Nothing was pushed upstream and
no OpenUnifiedNPU code was copied into this repository; see
[`provenance.md`](provenance.md).

## 1. Licence and attribution

* Top-level `LICENSE`: Apache License 2.0; `NOTICE` states
  `OpenUnifiedNPU Copyright 2026 The OpenUnifiedNPU contributors` and
  `licensed under the Apache License, Version 2.0`.
* `NOTICE` also lists interoperability references with no third-party code
  included: `qualcomm/fastrpc` headers (BSD-3-Clause), Android NDK r28c
  interfaces (Apache-2.0), LLVM/clang Hexagon headers (Apache-2.0 WITH
  LLVM-exception), device-provided vendor libraries not distributed, and
  Mesa/glslang built locally by `tools/turnip` (not vendored).
* Workspace dependencies (not vendored): `ash` (MIT OR Apache-2.0),
  `libloading` (ISC), `cfg-if` and `windows-link` (MIT OR Apache-2.0).
* `crates/ounpu-ops/src/quant.rs` documents that its GGML `Q4_0`/`Q8_0`
  layouts follow llama.cpp commit
  `305f2a129372a0cdaccfb932b28c28e0b84d3376` (MIT); no llama.cpp source is
  included there, only independent implementations of the block layouts.
* Because both projects are Apache-2.0, code could be reused with notice
  preservation, but this implementation did **not** copy any upstream code.
  No licence notice needs to be carried here beyond this attribution of the
  audited tree.

## 2. Repository shape

Workspace crates relevant to inference kernels (all under the pin above):

| Area | Path | Role |
|---|---|---|
| Core types | `crates/ounpu-core` | `Operation` descriptors, error types, backend traits, f16/float validation helpers, JSON/report types |
| Reference operators | `crates/ounpu-ops` | Dependency-free (`ounpu-core` only) CPU reference ops for transformer math |
| CPU backend | `backends/cpu` | Optimized CPU kernels (NEON/SDOT/FP16 widening), worker pool, affinity, prepared Q8_0 and float GEMM weights |
| KV cache | `crates/openunifiednpu/src/kv_cache.rs` | Caller-owned host KV cache (`KvCache`) |
| Qualcomm backend | `backends/qualcomm` | FastRPC host + Hexagon DSP (HVX/HMX) code, Android-specific |
| Vulkan backend | `backends/vulkan` | `ash`-based compute shaders and SPIR-V blobs, host/GPU |
| Runtime / CLI / apps | `crates/openunifiednpu`, `crates/ounpu-cli`, `crates/ounpu-whisper`, `apps/*` | Scheduler, graph executor, benchmarks, monitoring, Android probes |

## 3. Kernel inventory

### 3.1 `backends/cpu/src/fast.rs` — INT8 GEMM/GEMV

* `matmul_i8_i32_fast` / `matmul_i8_i32_prepacked` (public) and the internal
  pool variants: row-major `C[m×n] = A[m×k]·B[k×n]` for `i8` inputs with
  wrapping `i32` accumulation, bit-exact with `kernels::matmul_i8_i32`.
* `pack_b_for_sdot` packs B into 4×4 column tiles (`PACK_BLOCK_COLS = 64`,
  `GROUP_COLS = 4`, `PANEL_GROUPS = 4`), zero-padding tails. Packing uses NEON
  register transposes (`tile_words` + `vqtbl1q_u8`) on AArch64.
* AArch64 + `FEAT_DotProd`: `gemm_tile4`, `gemm_row1` (packed B) and
  `gemv_sdot` (row-major B, 4×4 register transpose) use **SDOT**. The
  instruction is emitted with `core::arch::asm!` because the `vdotq_s32`
  intrinsic is still unstable on their pinned Rust 1.94 toolchain
  (`stdarch_neon_dotprod`, rust-lang/rust#117224). A helper `sdot` is marked
  `#[target_feature(enable = "neon,dotprod")]`.
* AArch64 without DotProd: plain NEON widening path (`vmull_s8` →
  `vmovl_s16` → `i32`), `gemv_neon` and `gemm_tile4_neon`.
* Other targets: scalar reference. Runtime feature detection uses
  `std::arch::is_aarch64_feature_detected!("dotprod")`; there is **no I8MM
  or SVE code** in this tree.
* Parallelism/affinity: `backends/cpu/src/pool.rs` (bounded worker bank,
  scoped leases, `std::thread`) and `backends/cpu/src/affinity.rs`
  (`/sys/devices/system/cpu/cpu*/cpufreq/cpuinfo_max_freq` parsing and
  `sched_setaffinity` syscalls, Linux/Android only).

### 3.2 `backends/cpu/src/q8.rs` — GGML Q8_0 weight GEMV/GEMM

* `MatMulQ8_0F32`: `C[m×n] = A[m×k](f32) · B[n×k/32](Q8_0)` with f32
  activations (not int8-quantized), matching `kernels::matmul_q8_0_f32`
  within `ounpu_core::float::check_matmul_q8_0`.
* `prepare(k, n, b_q8)` splits raw GGML `Q8_0` blocks (34 bytes: f16 scale +
  `i8[32]`) into pre-widened `f32` scales plus 16-byte-aligned 32-byte quant
  blocks (`PreparedQ8Weights`).
* AArch64 NEON paths (`mod neon`): `gemv_prepared_strip` and
  `gemv_unprepared_strip` process 4 weight rows at a time, widen `i8` blocks
  to `f32` with `vmovl_s8`/`vmovl_s16`/`vcvtq_f32_s32`, and accumulate block
  products with `vfmaq_n_f32`; `gemm_prepared_rows` handles `m > 1` with 4-row
  A blocking. It deliberately does **not** use SDOT or quantize the
  activation to Q8_0; it widens raw quant integers to f32 and scales per
  block, then has a non-finite output recovery path (`recover_non_finite_columns`).
* Non-AArch64 fallback is scalar. Threaded via `fast::run_cols_bytes_above` /
  `run_rows_bytes`. Uses `std::time::Instant` only in tests.

### 3.3 `backends/cpu/src/gemm.rs` — F32 / F16 weight GEMM/GEMV

* `MatMulF32`, `MatMulF16F32`, `MatMulF16F32F16` (F16 inputs widened to f32,
  f32 accumulation, optional single f16 output rounding), with cache blocking
  (`MR=12`, `NR=8`, `MC=48`, `NC=128`, `KC=256`), packed B panels
  (`pack_b`), packed A panels (`pack_a_panels`), and row-block/column-block
  parallelism through the pool.
* AArch64 NEON microkernels use `vfmaq_laneq_f32` (12×8 register tile);
  `m == 1` uses row-major GEMV (`gemv`) with 32-column strips.
* F16 widening uses `fcvtl`/`fcvtl2` via inline `asm!`; f16 output rounding
  uses `fcvtn` via inline `asm!` (again because half-precision intrinsics were
  unstable on their toolchain). These are base AArch64 conversion
  instructions; **no `#[target_feature(enable = "fp16")]` / FEAT_FP16
  arithmetic path** is used upstream.
* `MatMulF16F16F16` (native f16 accumulation) remains on the scalar reference
  (`kernels::matmul_f16`), with an exact/integer reference in
  `f16_reference.rs` and a split-K composition helper in `split_k.rs`.
* Non-AArch64 hosts use the same packing/blocking with a scalar microkernel.

### 3.4 `crates/ounpu-ops` — pure-math reference operators

All take caller-owned slices, validate shapes with checked arithmetic, and
mostly compute in `f64` with one rounding to `f32` (not optimized SIMD):

* `norm.rs`: `layer_norm`, `rms_norm` (over last axis).
* `activation.rs`: `erf` (series/continued fraction), `gelu_erf`,
  `gelu_tanh`, `silu`, `silu_mul` (SwiGLU).
* `softmax.rs`: `softmax_rows` (optional additive mask, f64 exp/sum,
  documented NaN/±∞ edge cases), `causal_mask`.
* `attention.rs`: `split_heads`, `merge_heads`, `attention_head` (Q·Kᵀ,
  scale, causal mask, softmax, P·V via caller-supplied matmul closure),
  `attention_row_f64` (row-at-a-time f64 attention).
* `rope.rs`: `rope_rotary`, `rope`, `rope_interleaved` (half-split and
  interleaved RoPE with position offset and `rotary_dim <= head_dim`).
* `quant.rs`: `dequantize_q8_0`, `dequantize_q8_0_f16`, `dequantize_q4_0`,
  `dequantize_q4_0_f16`, `quantize_q8_0`, `quantize_q4_0` (GGML block
  layouts; scalar loops; scale stored through `f32_to_f16`).
* `conv.rs`, `elementwise.rs`, `embedding.rs`, `shape.rs`, `util.rs`:
  1-D convolution/im2col, elementwise ops, embedding gather, concat/slice.
* These modules rely on `std` (`f64::exp`, `f64::sqrt`, `fabs` etc. and
  language/std support) and are **not** `#![no_std]`; `ounpu-core` is also
  std-only. There is no SIMD or NEON in `ounpu-ops`.

### 3.5 `backends/cpu/src/kernels.rs` — scalar operation reference

Plain Rust reference implementations over byte buffers for
`add_i8_sat`, `matmul_i8_i32`, `matmul_f16` (three f16 contracts),
`matmul_f32`, `layer_norm_f32`, `bias_add_f32`, `bias_gelu_f32`, `add_f32`,
`im2col_f32`, `attention_f32`, `attention_gqa_f32`, `rms_norm_f32`,
`rope_f32`, `silu_mul_f32`, `matmul_q8_0_f32`. They are auto-vectorizable
but intentionally untuned; f16 scalar helpers (`float.rs`) are software
conversions.

### 3.6 KV cache

* `crates/openunifiednpu/src/kv_cache.rs`: `KvCache` is a caller-owned host
  buffer `[layers][kv_heads][max_seq][head_dim]` of f32 K/V for each layer,
  stored as byte vectors; `append`, `append_bytes`, `k_bytes`, `v_bytes`,
  `clear`, `reset`; designed to be read directly by
  `Operation::AttentionF32` with `kv_stride = max_seq`,
  `kv_head_major = true`. It allocates with `Vec` (`alloc_zeroed`), reports
  checked-size/resource errors, and has no device residency or SIMD.
* The file documents a future device-resident variant; it does not exist yet.

### 3.7 Feature summary relevant to our target

| Feature | OpenUnifiedNPU at pin | Our `backends/aarch64` |
|---|---|---|
| NEON | yes (`fast.rs`, `q8.rs`, `gemm.rs`; Q8/F32/F16 widening/FMA) | yes (own implementation, zero-copy GGML blocks) |
| FEAT_DotProd (SDOT) | yes for `MatMulI8I32` only (inline asm `sdot`); **not** used for Q8_0×Q8_0/Q4_0×Q8_0 GEMV | yes for Q8_0×Q8_0 and Q4_0×Q8_0 GEMV via inline asm `sdot`, plus plain-NEON widening path |
| FEAT_FP16 (`fp16` arithmetic/conversions) | no `target_feature(enable="fp16")`; uses base `fcvtl`/`fcvtn` asm for F16↔F32 widening/rounding; `MatMulF16F16F16` stays scalar | `#[target_feature(enable="neon,fp16")]` F16 GEMV path selected only when runtime `CpuFeatures.fp16` is set; plain NEON fallback |
| FEAT_I8MM | none | none; `CpuFeatures.i8mm` never enables a path or changes `name()` |
| SVE | none | none |
| GGML Q4_0 | quant/dequant reference only (`ounpu-ops`); **no Q4_0 GEMV/GEMM kernel** in `backends/cpu` | Q4_0×Q8_0 GEMV (SDOT + NEON widening), integer block sums exact |
| GGML Q8_0 | `MatMulQ8_0F32` weight-only NEON GEMV/GEMM with f32 activations; prepared f32 scales/aligned q8 slab | Q8_0×Q8_0 GEMV with quantized activation (engine contract) |
| Quantize Q8_0 | scalar exact reference in `ounpu-ops` with validation; `q8.rs` does not quantize activations | NEON bit-identical to scalar, special-value fallback |
| RMSNorm / RoPE / attention / softmax | scalar f64 `ounpu-ops`; CPU op wrappers in `kernels.rs` | `rmsnorm`/`softmax` vectors; attention/RoPE not in our frozen `Backend` trait |
| KV cache | host `KvCache` (Vec, no SIMD) | not in our trait; no reuse proposed |
| Threads / OS | `std::thread` pool, Linux/Android affinity via sysfs + `sched_setaffinity`, `std::arch` detection | none: `#![no_std]`, no alloc, caller supplies runtime features and worker pool |

## 4. Pure math vs OS-dependent code

* **Pure math (no OS calls):**
  * `crates/ounpu-ops/src/*` — arithmetic/validation only (but built against
    `std` and uses `f64` math from `std`; not `no_std` today).
  * `backends/cpu/src/kernels.rs`, `f16_reference.rs`, `split_k.rs` — plain
    arithmetic/reference logic (some use `Vec`/`std` helpers).
  * `backends/cpu/src/fast.rs`, `q8.rs`, `gemm.rs` — kernel math plus
    `std::arch` feature detection and `Vec`/`OnceLock` plumbing; the
    microkernels themselves do no syscalls.
  * `backends/cpu/src/lib.rs` operation dispatch (host byte slices) is pure
    compute, but uses `std` types, `Vec`, `Arc`, `Mutex`, `OnceLock`.
* **OS/Android/device dependent:**
  * `backends/cpu/src/pool.rs` (threads), `affinity.rs`
    (`/sys/.../cpuinfo_max_freq`, `sched_setaffinity`), `lib.rs`
    `std::thread::available_parallelism` and `std::env::consts::ARCH`.
  * `backends/qualcomm/host` — `dlopen`/FastRPC (`libcdsprpc.so`), Android
    property reads, remote handle open; `apps/android-*` and
    `backends/qualcomm/dsp` target the Hexagon cDSP with a pinned nightly
    toolchain (`build-std`), excluded from the host workspace.
  * `backends/vulkan` — `ash` loader/driver, `vkCmd*` submission, shader
    compilation, host GPU/device buffers, optional `spv` binaries.
  * `crates/ounpu-monitor` and Android probes — sysfs/procfs/`/sys/kernel`
    reads, FFI to NNAPI/Android runtime, JNI/JVM glue, `libloading`.
  * `crates/ounpu-cli`, `ounpu-whisper` — file I/O/WAV/model loading,
    threads, CLI; not bare-metal math.
  * `crates/ounpu-ops` depends on `ounpu-core` (std), so it does not build
    `#![no_std]` as-is even though its algorithms are OS-free.

## 5. What can be reused freestanding

**Conclusion: no upstream code was taken into a new `backends/ounpu` crate.**
At this pin, no module is a self-contained `no_std` kernel library:

* `backends/cpu` optimized kernels are tied to `std` (`Vec`, `OnceLock`,
  `std::arch::is_aarch64_feature_detected!`, `std::thread`/pool, sysfs
  affinity) and to `ounpu-core`/`ounpu-ops` types. Their NEON/SDOT inner
  loops are conceptually reusable, but extracting them would mean rewriting
  them for our `compute::WeightMatrix`/GGML block layouts (Q8_0×Q8_0 with
  quantized activations, Q4_0) and `no_std`; that is what
  `backends/aarch64` now does independently.
* `crates/ounpu-ops` is the cleanest math: scalar, safe Rust, mostly
  `no_std`-compatible algorithms (RMSNorm, RoPE, attention, softmax, exact
  Q8_0/Q4_0 quant/dequant). However it imports `ounpu-core` and uses `f64`
  `exp`/`sqrt` through `std`; making it freestanding would require an
  `#![no_std]` conversion plus a libm/soft-float dependency, and it is not
  faster than our existing scalar/NEON kernels. We therefore reference it for
  algorithmic expectations and propose upstream changes below rather than
  vendoring it. Its quantizer uses `.round().clamp(-127, 127)` after checking
  finiteness and finite f16 scale, whereas our frozen scalar contract uses
  `roundf` with unclamped casts; reusing it directly would change edge
  semantics, so our bit-identical scalar/NEON implementation follows our
  contract.
* Qualcomm DSP/HMX, Vulkan, threads/affinity, and Android probes are
  OS/vendor/device dependent and not reusable on bare-metal AArch64.

## 6. Proposed upstream contributions (not pushed)

1. **Expose a `no_std`-compatible kernel module split** in
   `ounpu-backend-cpu`: separate pure block math (`q8`, `gemm` microkernels,
   feature-gated `core::arch` modules) from `std` plumbing (`pool`,
   `affinity`, `Vec` preparation) so freestanding/embedded consumers can reuse
   the kernels. Add `#![no_std]` builds for such a module and document the
   runtime-feature contract (`CpuFeatures` passed in rather than detected via
   `std`).
2. **Add Q4_0 weight-only matmul and Q8_0×Q8_0 GEMV with quantized
   activations**: `crates/ounpu-ops/src/quant.rs` has Q4_0 quant/dequant and
   Q8_0, but `backends/cpu/src/q8.rs` only implements Q8_0 with f32
   activations and there is no Q4_0 GEMV/GEMM kernel. A generic GGML block
   kernel using SDOT (exact i32 block sums + per-block f32 scales) would
   extend OpenUnifiedNPU toward GGUF/LLM workloads and match what
   `backends/aarch64` validated here.
3. **Clarify the `q8.rs` numeric contract / docs**: `q8.rs` says
   "no SDOT int8 activation quantization"; that is accurate for Q8_0 weight
   GEMV, but the repo also has SDOT in `fast.rs` for `MatMulI8I32`. A single
   architecture doc table comparing `MatMulI8I32` (SDOT), `MatMulQ8_0F32`
   (NEON widening, f32 scales) and `MatMulF16F16F16` (scalar reference)
   would avoid confusion.
4. **Native `FEAT_FP16` path**: add a runtime-checked
   `#[target_feature(enable = "fp16")]` F16 widening/GEMV path (and/or
   native f16 arithmetic for `MatMulF16F16F16` with an explicit accuracy
   contract) instead of keeping `MatMulF16F16F16` scalar while using
   unconditional `fcvtl` asm. On SM8250, `fphp/asimdhp` is present; on cores
   without it, feature-gate fallback would be safer.
5. **Replace inline `sdot` asm when `vdotq_s32` stabilizes**: keep the asm
   fallback behind a compiler-version/feature check; the current comment
   already tracks rust-lang/rust#117224.
6. **Activation quantizer SIMD and edge-case semantics**: vectorize
   `quantize_q8_0` (currently scalar) and document/decide finite-only versus
   saturating round/clamp semantics for non-finite inputs (current code
   rejects non-finite inputs with `InvalidArgument`; our contract differs and
   our NEON quantizer is bit-identical to our scalar reference).
7. **KV cache SIMD/device residency**: implement the documented
   `DeviceKvCache` follow-up or at least a strided append helper; current
   `KvCache` is host-only and copies rows via `Vec`.
8. **Affinity/pool portability**: make the pool/affinity feature-gated
   (`cfg(target_os = "linux")`) so the CPU backend can compile for
   `aarch64-unknown-none` or other non-Linux hosts without dead OS code.
9. **Benchmark evidence hygiene**: the repo's `backend/cpu/results` mixes
   host and device labels; publishing the exact host CPU/OS, compiler
   version, iteration protocol, and thread/affinity configuration alongside
   every result (as we do in `docs/kernels.md`) would make comparisons
   reproducible.

## 7. Bottom line

OpenUnifiedNPU is a well-documented Apache-2.0 Android/host NPU/CPU runtime
with useful NEON/SDOT/FP16-widening GEMM kernels and clean scalar reference
operators, but its kernels are `std`-coupled, its Q4_0 work is reference-only,
and it has no freestanding `no_std` kernel crate. For baremetal.llm we
implemented our own `backends/aarch64` against the frozen `compute::Backend`
contract (zero-copy GGML blocks, runtime-gated NEON/SDOT/FP16, scalar
fallback) and did not create `backends/ounpu`.
