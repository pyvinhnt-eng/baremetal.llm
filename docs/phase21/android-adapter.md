# Phase 21 Workstream C, step 1: Android adapter audit

Status: **audit only; no code changes**. This document is the only file
changed by this step.

Repositories and revisions inspected:

* baremetal.llm: branch `p21/c`, commit
  `15eb5c0c10ac671da0628600090251cbbb85b28d` (`git rev-parse HEAD` in this
  worktree). The frozen Phase 21 contracts are C21-1..10.
* OpenUnifiedNPU (OUNPU), read-only local checkout at
  `$OUNPU_REPO`, commit
  `0f997716afb7326c9957466fb81f1fccc47fe6ab` (`git -C ... rev-parse HEAD`),
  remote `https://github.com/quanliew28/OpenUnifiedNPU.git`. It was read, never
  edited. References below use the prefix `OpenUnifiedNPU/` for that checkout.

Evidence tags follow C21-8: SOURCE VERIFIED /
HOST TESTED / EMULATED / PHYSICAL VERIFIED / PENDING, and PASS / FAIL /
SKIPPED / BLOCKED / NOT TESTED. No device, adb, fastboot, flash or hardware
window was used. No performance number in this document is a new measurement.

Host used for all HOST TESTED commands: macOS arm64, `cargo 1.94.1
(29ea6fb6a 2026-03-24)`, `rustc 1.94.1 (e408947bf 2026-03-25)`, `cargo-ndk
4.1.2`, Android SDK at `$HOME/Library/Android/sdk`, NDK
`28.2.13676358`.

## 1. Current state

### 1.1 `platform/android`: package, Cargo features and JNI surface

[SOURCE VERIFIED]

* `platform/android` is its own Cargo workspace (`platform/android/Cargo.toml:53`
  has an empty `[workspace]` table) and builds a single `cdylib` named
  `bmllm_android` (`platform/android/Cargo.toml:8-10`).
* Features (`platform/android/Cargo.toml:12-17`):
  * `default = []`;
  * `npu = []` — documented as the OpenUnifiedNPU runtime adapter feature
    (dlopen C ABI v1 + `libcdsprpc.so`), off by default, adds no Cargo
    dependency and never touches bare-metal targets.
  There is **no `ounpu` feature today**.
* Dependencies (`platform/android/Cargo.toml:19-31`) are path dependencies on
  the workspace crates (`platform-api`, `compute`, `backend-api`,
  `model-format`, `tokenizer`, `inference-core`, `benchmark`, `telemetry`,
  `backend-scalar`, `backend-aarch64`, `platform-hosted`) plus `jni = "0.21"`.
  `mock-accel` is a dev-dependency only (`platform/android/Cargo.toml:33-34`).
* Lints: `unsafe_op_in_unsafe_fn = "deny"`,
  `missing_debug_implementations = "warn"`,
  `undocumented_unsafe_blocks = "deny"` (`platform/android/Cargo.toml:36-41`).
  Release profile: `opt-level = 3`, `codegen-units = 1`, `lto = "fat"`,
  `debug = 1`, `panic = "unwind"` (`platform/android/Cargo.toml:46-51`).
* The crate always compiles `mod bench; mod engine; pub mod npu;`
  (`platform/android/src/lib.rs:9-11`). Only the FFI submodule `npu::ounpu_ffi`
  is feature-gated on `npu` (`platform/android/src/npu/mod.rs:22-23`).
* The release script builds with no features:
  `cargo ndk -t arm64-v8a build --release` (`apps/android/build-release.sh:34`),
  so the script's APK does **not** compile `ounpu_ffi` unless the command is
  changed to pass `--features npu`. The script sets `ANDROID_NDK_HOME` from the
  SDK only when `$SDK/ndk/28.2.13676358` exists
  (`apps/android/build-release.sh:10-16`).

JNI entry points exported by the shared library, all wrapped in the
`catch_unwind` + Java `RuntimeException` macro (`platform/android/src/lib.rs:49-68`):

| JNI function | line in `platform/android/src/lib.rs` |
|---|---|
| `nativeOpenModel` | 113-124 |
| `nativeFreeModel` | 126-143 |
| `nativeModelInfo` | 145-155 |
| `nativeTokenize` | 157-179 |
| `nativeCreateSession` | 181-201 |
| `nativeFreeSession` | 203-220 |
| `nativeGenerate` | 222-311 |
| `nativeCancel` | 313-325 |
| `nativeReset` | 327-334 |
| `nativeSetThinking` / `nativeGetThinking` | 336-360 |
| `nativeSetTemplateHistory` / `nativeGetTemplateHistory` | 362-386 |
| `nativeStats` | 388-398 |
| `nativeMetrics` | 400-414 |
| `nativeRunBenchmark` | 416-486 |
| `nativeCancelBenchmark` | 488-497 |

The Kotlin declarations are in
`apps/android/app/src/main/java/org/baremetal/llm/engine/NativeBridge.kt:44`
(`System.loadLibrary("bmllm_android")`) and `:48-142` (the same set of
`external fun` declarations). The app's backend setting validator currently
accepts only `"aarch64"` or `"scalar"`
(`apps/android/app/src/main/java/org/baremetal/llm/data/SettingsValidation.kt:26-27`),
and the app passes that string to `NativeBridge.nativeCreateSession`
(e.g. `apps/android/app/src/main/java/org/baremetal/llm/AppViewModel.kt:302-306`).
Preserving the existing JNI/Android app APIs therefore means keeping these
exports and signatures and keeping the default backend behaviour unchanged.

### 1.2 How inference runs on Android today

[SOURCE VERIFIED]

* Model open (`platform/android/src/engine.rs:131-226`): reads the GGUF file
  into `Box<[u8]>`, optionally repacks Q4_0 in place on DotProd hosts
  (`engine.rs:150-160`), turns the boxed bytes into a `&'static [u8]`
  (`engine.rs:165-168`), parses `Gguf` and the tokenizer, loads
  `inference_core::Model` (`engine.rs:170-173`), adopts the repack
  (`engine.rs:174-180`), fills the memory ledger categories for weights and
  tokenizer (`engine.rs:182-184`), and stores the model bytes in
  `ModelHandle` declared last so the zero-copy views drop first
  (`engine.rs:70-99`).
* Session creation (`platform/android/src/engine.rs:707-824`):
  * `BackendKind::parse` accepts only `"scalar"` and `"aarch64"`
    (`engine.rs:33-46`); `BackendImpl` has only `Scalar` and `Aarch64`
    variants (`engine.rs:49-68`). There is no accelerator backend variant.
  * `SessionOptions` fixes `kv_type = KvType::F32`, the requested
    `context_len` and `max_bytes = u64::MAX`
    (`engine.rs:740-744`). Android has no configured session memory budget and
    no measured contiguous heap extent in production; `Session::plan` still
    runs to size the session and `admit_session_plan` is called with `None`
    bounds (`engine.rs:713-757`).
  * It creates a `Session::new`, a hosted `ThreadPool`, and the
    `BackendImpl` (`engine.rs:758-762`), extends the boxed backend and pool
    references to `'static` (`engine.rs:764-772`), and wraps them in a
    `Conversation::with_template` (`engine.rs:773-783`). Handles are boxed
    pointers owned by Kotlin (`platform/android/src/lib.rs:77-104`).
* Generation (`platform/android/src/engine.rs:1157-1495`): the JNI
  `nativeGenerate` builds `GenerateParams`, locks the session mutex, and calls
  `generate` (`platform/android/src/lib.rs:223-311`). `generate_locked`
  tokenizes and frames the turn, prefill is done in chunks of
  `PREFILL_CHUNK = 16` via `Conversation::prefill_step`
  (`engine.rs:27-30`, `1252-1260`), cancellation is checked between chunks
  (`engine.rs:1253-1256`) and between sampled tokens
  (`engine.rs:1380-1383`), decode calls `Conversation::decode_step`
  (`engine.rs:1333`), and the token callback crosses JNI in a local reference
  frame (`platform/android/src/lib.rs:253-308`). Cancellation is an atomic
  flag (`engine.rs:929-930`) and finishes through `Conversation::cancel`
  (`engine.rs:1142-1150`). The benchmark path uses the same `BackendImpl`
  (`platform/android/src/bench.rs:41`, `:152`, `:205`, `:225`).
* `platform/android/src/npu/` is **not called** by `engine.rs`, `bench.rs`,
  `lib.rs` (other than `pub mod npu`) or the Kotlin app: a grep for
  `npu`/`ounpu` in those files found only `platform/android/src/lib.rs:11`
  (`pub mod npu;`) and the module's own files. The module comment states this
  explicitly: "Nothing here is wired into inference execution yet; the Android
  engine does not call this module" (`platform/android/src/npu/mod.rs:7-8`).

### 1.3 `src/npu/`: the current OUNPU C ABI binding

[SOURCE VERIFIED]

The module defines a narrow accelerator seam for one operation:

* `I8MatMulBackend` (`platform/android/src/npu/mod.rs:61-75`) with
  `capabilities`, `submit_matmul_i8_i32(m,k,n,a,b)`, `poll`, `wait`,
  `read_output`, `release`. Its semantics are OUNPU C ABI
  `MATMUL_I8_I32`: `C[m,n] (i32) = A[m,k] (i8) * B[k,n] (i8)`, row-major,
  wrapping i32 accumulation (`platform/android/src/npu/mod.rs:53-60`).
* Capability struct (`mod.rs:30-51`), explicit fallback reasons
  (`Unsupported`, `CapabilityGap`, `Timeout`, `BackendFailed`, `mod.rs:77-102`),
  per-logical-op counters including fallback breakdown and last reason
  (`AdapterCounters`, `mod.rs:115-154`), and `AdapterConfig` with bounded wait
  and `allow_cpu_fallback` (`mod.rs:156-176`).
* `q8_0_matvec` (`mod.rs:240-324`) converts each GGML `Q8_0` block (32 values,
  `d` binary16 + 32 i8 quants) into one `MatMulI8I32(1, 32, n)` submission per
  block (`mod.rs:326-412`), then applies the block sums with the same
  binary16 scales and summation order as `backend_scalar::Scalar::matvec`
  (`mod.rs:398-410`). On any accelerator error/timeout/unsupported answer it
  executes `backend_scalar::Scalar.matvec` on the CPU and records the fallback
  idea/count (`mod.rs:302-323`). If `allow_cpu_fallback` is false it returns
  `AdapterError::FallbackDisabled` (`mod.rs:207-214`, `308-310`).
* The only operation offloaded by this seam is `MatMulI8I32` used to build a
  bit-exact Q8_0 matvec; it is a host-testable design seam, not a dispatch site
  used by inference.

The feature-gated FFI module (`platform/android/src/npu/ounpu_ffi.rs`) is a
runtime `dlopen`/`dlsym` binding to OUNPU C ABI v1:

* Binds 12 symbols (`BOUND_SYMBOLS`, `ounpu_ffi.rs:36-49`; typedefs/load at
  `:160-303`), checks `ounpu_abi_version == 1` (`:31`, `:386-391`), and has
  compile-time size/offset assertions for the 32-byte
  `ounpu_runtime_options` and 96-byte `ounpu_operation` value structs
  (`:66-99`).
* Opens `libcdsprpc.so` and `libounpu_path` with `dlopen(RTLD_NOW)`
  (`:101`, `:113-158`, `:380-384`); `open_default` uses
  `OUNPU_LIBRARY_PATH` or `"libounpu.so"` (`:444-447`). It creates a runtime
  pinned to `ExplicitBackend("qualcomm-hexagon")` (`BACKEND_NAME` at `:34`,
  options at `:392-415`) with the default 1 GiB prepared budget
  (`:62`, `:64`) and declares a 256 MiB max tensor size (`:63`, `:433-440`).
* The audited commit string is `50e5e754f0ceba6d8f3681605f3ac994b91d8ee1`
  (`ounpu_ffi.rs:29`). That is an ancestor of the Phase 21 baseline
  `0f997716...` (the local OUNPU checkout has it as a commit and 11 commits
  between it and `0f99771`; `git merge-base --is-ancestor` succeeded).
* `OunpuDlopenBackend::submit_matmul_i8_i32` creates/populates two i8 tensors,
  executes `OUNPU_OP_MATMUL_I8_I32` (constant 1, `:61`), copies the output back
  and returns an already-complete fence (`:532-668`); `poll`/`wait` return
  `Complete`/`Ok` immediately (`:670-678`). It also rejects zero handles on
  success (`:421-425`, `:479-482`, `:629-636`) and caps error-message growth at
  16 KiB (`:314-327`).
* This binding does not expose OUNPU's Rust `Prepared`, graph, KV cache, or
  `DecoderLayer` APIs; C ABI cancellation is absent in OUNPU's v1 (recorded in
  internal record, and the bound symbol list at
  `ounpu_ffi.rs:36-49` has no cancel function).

### 1.4 How the mock is used in tests

[SOURCE VERIFIED / HOST TESTED]

* `backends/mock-accel` is a host-only crate (`backends/mock-accel/src/lib.rs:1-17`)
  implementing OUNPU-style deterministic `MatMulI8I32` behavior plus the
  `backend_api::AcceleratorBackend` surface (`:365`). It supports configurable
  capabilities, latency ticks, injected synchronous/completion failures and
  poison state (`:36-102`, `:129-330`).
* `platform/android/src/npu/mock_backend.rs` implements `I8MatMulBackend` for
  `MockAccel` (`:1-47`).
* `platform/android/src/npu/tests.rs` has six host tests
  (`:86-358`): bit-exact Q8_0-via-i8 blocks on random rows vs
  `backend_scalar::Scalar::matvec` (`:86-124`), explicit fallback on backend
  failure (`:126-167`), completion failure (`:169-208`), timeout
  (`:210-249`), unsupported/capability gap (`:251-315`), and disabled fallback
  with counters (`:317-358`). `mock_accel` is only a dev-dependency
  (`platform/android/Cargo.toml:33-34`).
* The dlopen binding is never executed by host tests: the test module header
  says so (`tests.rs:1-5`), and `mod ounpu_ffi` is only compiled with feature
  `npu` (`platform/android/src/npu/mod.rs:22-23`).
* Command result (`cd platform/android && cargo test --release`): **13 passed,
  0 failed** (6 `npu::tests::*` plus 7 `engine::*` tests). This is HOST TESTED,
  not hardware execution; mock execution is never hardware execution (C21-8).

### 1.5 backend-api and exec-graph wiring to real inference dispatch

[SOURCE VERIFIED]

| Seam | Where it lives | Wired to Android inference? |
|---|---|---|
| `backend_api::AcceleratorBackend` | trait at `crates/backend-api/src/backend.rs:12-77`; capabilities at `crates/backend-api/src/capabilities.rs:166-211`; CPU adapter at `crates/backend-api/src/scalar_adapter.rs:388-450` | **No.** `platform/android/src/engine.rs` imports only `backend_scalar::Scalar`, `backend_aarch64::Aarch64` and `compute::Backend` (`engine.rs:11-13`); no `AcceleratorBackend` implementation is constructed or called in `platform/android`. |
| `backend_api::CpuExecutor` / `OpCounters` | `crates/backend-api/src/cpu_exec.rs:192-410`, fallback counts `:136-186` | **Yes, CPU only.** `inference-core` calls `CpuExecutor::new(backend, &counters)` at every resident dispatch site (e.g. `crates/inference-core/src/lib.rs:2379`, `:2458`, `:2491`, `:2539`, `:3116`; Qwen3.5 `qwen35.rs:1926`, `:1971`, `:2123`, `:2751`) and records logical ops/fallback through it. It wraps `&dyn compute::Backend`, not `AcceleratorBackend`. |
| `exec_graph::ScheduledBackends` | trait `crates/exec-graph/src/scheduler.rs:707-721`; `execute_planned` `:807-960`; placement `Scheduler::plan` `:530` | **Only internally, single CPU profile.** Llama plans use `plan_cpu_graph` with `BackendProfile::cpu_reference("cpu")` and `FallbackPolicy::DISABLED` (`crates/inference-core/src/lib.rs:2162-2173`); Qwen3.5 does the same (`crates/inference-core/src/qwen35.rs:721-730`). `SingleBackend` (`lib.rs:2317-2350`) and `QwenSingleBackend` (`qwen35.rs:1849-1880`) implement `ScheduledBackends` by forwarding every node to one `NodeExecutor`, which calls `CpuExecutor`. |
| `exec_graph::NodeExecutor` | `crates/exec-graph/src/exec.rs`; Llama executors `lib.rs:2337-3140`; Qwen executors `qwen35.rs:1898-3280` | **Yes, through `&dyn compute::Backend` only.** There is no `ScheduledBackends` implementation in `platform/android` and no code path that maps a `NodeOp`/`GraphOp` to an OUNPU operation. |
| `compute::Backend` | trait in `crates/compute/src/lib.rs`; `Scalar` and `Aarch64` implementations | **Yes.** This is the actual injectable seam today: `Conversation` stores `&dyn Backend` (`crates/inference-core/src/conversation.rs:486-497`), and Android constructs `BackendImpl` (`platform/android/src/engine.rs:49-68`) which is passed to `Conversation::with_template` (`engine.rs:768-780`). |

Consequences for a direct OUNPU integration:

* `backend_api::AcceleratorBackend` is a separate contract (device buffers,
  whole-graph submission, fallback disposition) and is proven only through
  `CpuAdapter` and `MockAccel`; it is not a dispatch seam used by
  `inference-core` or Android today (`crates/backend-api/src/lib.rs:1-13`).
* `exec-graph` placement is built for the CPU reference only on Android; a new
  accelerator placement would require either (a) an adapter implementing the
  existing `compute::Backend` trait in `platform/android` (keeping
  `exec-graph` single CPU placement and doing per-op dispatch/fallback inside
  the backend wrapper), or (b) changes in `inference-core`/`exec-graph`
  outside this step to give `Scheduler`/`ScheduledBackends` more than one
  backend. Option (a) preserves all existing inference-core/Android JNI APIs
  and keeps C21-6 ownership in baremetal, but its per-op fallback accounting
  must be added by the adapter itself because `backend_api::OpCounters` only
  counts logical CPU ops and scheduler fallbacks, not backend-selection
  provenance (`crates/backend-api/src/cpu_exec.rs:135-186`,
  `crates/exec-graph/src/scheduler.rs:807-960`).
* `backend_api::AcceleratorBackend::submit_graph` and OUNPU
  `Runtime::compile_graph` are different graph IRs and ownership models; there
  is no adapter between them today.

## 2. The OUNPU Rust API a direct integration would use

All OUNPU references below are SOURCE VERIFIED against commit
`0f997716afb7326c9957466fb81f1fccc47fe6ab`.

### 2.1 Runtime, Session-like wrappers, `Prepared`, device buffers

* `openunifiednpu::Runtime` (`OpenUnifiedNPU/crates/openunifiednpu/src/runtime/mod.rs:87`)
  is built with `Runtime::builder()` (`builder.rs:239`) and
  `RuntimeBuilder` (`builder.rs:18`). Its Cargo features are `default =
  ["cpu"]`, `cpu`, `qualcomm`, `vulkan`, `monitor`
  (`OpenUnifiedNPU/crates/openunifiednpu/Cargo.toml:11-20`); `vulkan` is opt-in
  and needs no Vulkan SDK at build time because the loader is opened at run
  time (`OpenUnifiedNPU/crates/openunifiednpu/Cargo.toml:15-17`).
* `ExecutionPolicy` has `Auto`, `PreferAccelerator`, `RequireAccelerator`,
  `CpuOnly` and `ExplicitBackend(String)` (`runtime/mod.rs:57-85`).
  `ExplicitBackend` names one backend and does not fall back; `CpuOnly` never
  opens an accelerator (`runtime/mod.rs:79-84`). `Prepared`/graph execution
  reports a `fallback: Option<Fallback>` when a first-choice device did not
  execute (`OpenUnifiedNPU/crates/ounpu-core/src/report.rs:165-203`), and
  `ExecutionReport` carries `backend`, `device_kind`, `implementation`,
  `prepared`, `kernel`, `memory`, `transfer_bytes`, `device_ns`, `evidence`
  and `session_generation` (`report.rs:173-207`). This is the provenance data
  a C21-5 report should carry.
* Direct one-shot execution: `Runtime::execute(&self, op, inputs, outputs) ->
  Result<ExecutionReport>` (`runtime/dispatch.rs:731-733`). Inputs/outputs are
  borrowed host byte slices; `Operation::validate` checks lengths before a
  backend sees them (`dispatch.rs:788-790`; operation shapes in
  `ounpu-core/src/op.rs:144-214`).
* Prepared execution: `Runtime::prepare(&self, op, &[u8]) -> Result<Prepared>`
  (`runtime/prepared.rs:46`) copies logical weights into the runtime's
  prepared-memory budget and prepares a backend kernel; `Prepared` is defined
  at `runtime/prepared.rs:415`. `Prepared::operation`, `prepare_ns`,
  `target_backend`, `denorm_f32` are at `:552-604`;
  `Prepared::execute(inputs, outputs)` at `:1149`;
  `Prepared::allocate_buffer` at `:1169`; `Prepared::execute_with` at `:1221`;
  `Prepared::execute_with_args` at `:1230-1235`. Inputs/outputs can be
  `Input::Host`/`Output::Host` or `Input::Device(&DeviceBuffer)`/
  `Output::Device(&mut DeviceBuffer)` (`runtime/buffer.rs:197-215`).
  Foreign device buffers are staged through host memory and counted as
  transfers (`runtime/prepared.rs:1210-1219`).
* `Runtime` exposes `policy`, `objective`, `backend_names`, `backend_kinds`
  and `prepared_bytes` (`runtime/mod.rs:122-166`), device lifecycle/reset and
  capability queries (`runtime/device.rs:368`, `:478`, `:494`, `:512`), and
  `compile_graph` (`graph/plan.rs:692`). The default prepared-memory budget is
  1 GiB (`runtime/memory.rs:11`); the runtime reserves a declared bound before
  any allocation and shrinks it to committed bytes (`runtime/memory.rs:40-60`,
  `:75-118`).
* There is **no `Session` type in `crates/openunifiednpu`**. Session-like
  wrappers are:
  * `ounpu_sdk::Session` (`OpenUnifiedNPU/crates/ounpu-sdk/src/session.rs:36`),
    a shareable `Arc<Runtime>` facade with `auto`/`cpu`/`builder`/
    `from_runtime` (`:43-67`), `SessionBuilder` (`:188-256`), and honestly
    reported capability snapshots (`:80-174`). It adds no execution semantics
    beyond `Runtime`.
  * `ounpu_llm::Session` (`OpenUnifiedNPU/crates/ounpu-llm/src/session.rs:24`),
    a Qwen2 model-level session (see 2.6).

### 2.2 Device, DeviceMemory, PreparedKernel, `write_regions`

* `ounpu_core::backend::Device` (`OpenUnifiedNPU/crates/ounpu-core/src/backend.rs:103-372`)
  is the opened hardware session: `info`, `supports`, `check`, passive
  `planning_support`, `capabilities`, `prepare_bound`, `allocate_bound`,
  `allocate(kind, len) -> Box<dyn DeviceMemory>`, `copy_buffer_regions` with a
  default host-staged implementation (`:201-246`) and `execute` (`:281`),
  `prepare` (`:307`), `prepare_fp_columns` (`:320`),
  `retains_released_memory` (`:335-337`), and optional prepared-batch
  execution (`:342-468`). The default `copy_buffer_regions` validates owners,
  bounds and non-overlap, staging only the named regions (`:201-267`); Vulkan
  overrides it with `vkCmdCopyBuffer` (`OpenUnifiedNPU/backends/vulkan/src/device/mod.rs:1809-1819`).
* `PreparedKernel` (`backend.rs:474-568`) exposes `execute`,
  `prepared_bytes`, passive `pending_host_scratch` (`:483-512`),
  `execute_args` over `Arg::Host`/`Arg::Device` (`:519-539`),
  `rows_bound`/`with_rows` for sharing prepared weights across row counts
  (`:533-551`), and `accepts_device_args` (`:557-568`). Its concrete
  implementation owns the packed device representation.
* `DeviceMemory` (`backend.rs:661-691`) is opaque device-owned memory:
  `len`, `kind`, `committed_bytes`, `owner`, synchronous `write`/`read`,
  `write_regions(data, &[(src_off, dst_off, len)])` (default loops `write`,
  `:679-688`), and `as_any` downcast hooks. Vulkan overrides `write_regions`
  (`OpenUnifiedNPU/backends/vulkan/src/memory.rs:935+`); OUNPU's
  `DeviceKvCache` uses `write_regions` to upload only new KV rows
  (`OpenUnifiedNPU/crates/openunifiednpu/src/device_kv_cache.rs:452`) and
  `copy_buffer_regions` for device-to-device KV appends (`:529`, `:534`).
* `DeviceBuffer`/`TensorBuffer` are caller-facing handles over device memory
  charged to the OUNPU runtime budget, with `write`/`read`
  (`runtime/buffer.rs:114-177`). `Device::retains_released_memory` is sticky
  once a device may have unresolved work (`backend.rs:335-337`); Vulkan
  returns quarantine state there (`backends/vulkan/src/device/mod.rs:1803-1806`)
  after a 10 s fence timeout or failed wait (`backends/vulkan/src/context.rs:1359-1368`).

### 2.3 `DecoderLayer`: shapes, graphs, and supported architectures

[SOURCE VERIFIED]

* `DecoderLayerConfig` (`OpenUnifiedNPU/crates/openunifiednpu/src/decoder.rs:47-63`)
  has `d_model`, `ff`, `heads`, `kv_heads`, `head_dim`, `rotary_dim`,
  `rope_theta`, `rope_interleaved`, `eps`, `max_seq`.
  `DecoderLayerWeights` (`decoder.rs:67-82`) has RMSNorm weights (`attn_norm`,
  `ffn_norm`, binary32), seven `Q8_0` projection buffers (`q`, `k`, `v`, `o`,
  `gate`, `up`, `down`), and optional binary32 `qkv_bias` (`decoder.rs:84-89`;
  Qwen2 has biases, Llama does not, per the `decoder.rs` module documentation
  and `OpenUnifiedNPU/docs/decoder.md:26-45`). `DecoderLayer::new` validates that
  `d_model`, `ff` and `heads * head_dim` are nonzero multiples of 32,
  `heads % kv_heads == 0`, `rotary_dim` is even and `<= head_dim`,
  `rope_theta` finite positive, and `eps` finite nonnegative
  (`decoder.rs:183-230`, `OpenUnifiedNPU/docs/decoder.md:40-47`).
* `DecoderLayer` (`decoder.rs:169`) owns one layer with a LRU cache of
  compiled graphs (default `DEFAULT_MAX_CACHED_SHAPES = 8`,
  `decoder.rs:37`; `set_max_cached_shapes` `:272-283`). `forward` (`:316`) uses
  a host `KvCache`; `forward_device` (`:397`) uses a `DeviceKvCache`. Graph A
  is attention RMSNorm + `q`/`k`/`v` Q8_0 projections (+ optional bias); per
  call RoPE + host/device KV append + `AttentionF32` run outside the graph;
  graph B is `o` projection + residual + FFN RMSNorm + `gate`/`up` Q8_0 +
  `SiluMulF32` + `down` Q8_0 + residual (`decoder.rs:1-21`,
  `OpenUnifiedNPU/docs/decoder.md:69-94`). Each graph node routes through the runtime's
  `ExecutionPolicy` (`decoder.rs:6-18`).
* **Architecture support (verified): dense transformer layer with grouped
  query attention and SwiGLU MLP only.** `DecoderLayerConfig`/`Weights` have
  fields only for attention (q/k/v/o), FFN gate/up/down, RMSNorm and RoPE
  (`decoder.rs:47-89`); there is no DeltaNet, causal-conv, recurrent state,
  MoE or MTP field or operation. OUNPU's `OpKind::ALL` has 16 operations
  (`op.rs:64-86`: int8 add, int8 matmul, dense/f16 matmuls, layer norm, bias
  add/gelu, add, attention, im2col, rmsnorm, rope, silumul, Q8_0 matmul) and
  **no DeltaNet/conv/hybrid operation**. `ounpu-llm` explicitly accepts only
  `general.architecture == "qwen2"` (`OpenUnifiedNPU/crates/ounpu-llm/src/model.rs:14`,
  `:33-36`) and rejects rope scaling (`:37-40`).
* Therefore `DecoderLayer` does **not** support Qwen3.5 hybrid attention +
  DeltaNet. Qwen3.5 is rejected/out-of-scope in OUNPU (no delta-net op, no
  hybrid config, and `ounpu-llm` rejects non-qwen2 architecture): the expected
  "no" is confirmed SOURCE VERIFIED. C21-5 also requires Qwen3.5 recurrent
  state to stay on the baremetal.llm CPU path until parity and recovery tests
  justify another backend.
* Llama-shaped dense layers are structurally representable by `DecoderLayer`
  (same RMSNorm/GQA/SwiGLU; no qkv bias: `qkv_bias: None`; Llama/Whisper use
  half-split RoPE, i.e. `rope_interleaved = false`, per
  `OpenUnifiedNPU/crates/ounpu-ops/src/rope.rs:136-149`, and
  `Operation::RopeF32` `interleaved` semantics at `op.rs:158-180`), but
  OUNPU's own `ounpu-llm` loader does not accept `llama` GGUF metadata and
  only reads `qwen2.*` keys (`crates/ounpu-llm/src/model.rs:14`, `:33-60`). A
  direct integration using `DecoderLayer` for Q8_0 Llama must supply the
  layer configs/weights from baremetal.llm's GGUF loader and handle
  embedding/final norm/LM head itself, or use the lower-level `Operation`/
  `Prepared` APIs. Note that `DecoderLayer` copies/produces `Vec<f32>` outputs
  per layer (`decoder.rs:316`, `:397`) and its per-layer weights are owned
  `Vec<u8>` (`decoder.rs:67-82`).

### 2.4 KV caches

[SOURCE VERIFIED]

* Host `KvCache` (`OpenUnifiedNPU/crates/openunifiednpu/src/kv_cache.rs:24-...`):
  per layer, `[kv_heads][max_seq][head_dim]` binary32, K and V in separate
  host byte buffers (`kv_cache.rs:1-15`). API: `new` (`:41`), `append` (`:111`),
  `append_bytes` (`:154`), `k_bytes`/`v_bytes` (`:188`, `:194`), `clear`
  (`:200`), `reset` (`:205`); it is caller-owned and has no runtime binding.
  There is **no truncate/rewind** operation: only clearing all layers to
  length 0. Layout is F32 only (no F16/Q8 KV cache in OUNPU).
* `DeviceKvCache` (`device_kv_cache.rs:88`): caller-owned device-resident K/V
  cached per layer in [`DeviceBuffer`]s with the same head-major F32 layout;
  allocated through the runtime budget after checking `Device::allocate_bound`
  and charged until drop (`device_kv_cache.rs:130-180`), bound to one runtime,
  backend and session generation (`:115-135`), with `append`/`append_bytes`
  host-row path (`:369`, `:398`), `append_from_device` (`:477`),
  `attention` on resident buffers (`:582`), and `clear` (`:803`). There is no
  truncate/rewind here either. Failure semantics: an append advances layer
  length only after all K/V writes complete; an invalidated layer refuses
  until `clear`; runtime reset/generation change invalidates the cache
  (`device_kv_cache.rs:1-32`). `DecoderLayer` documentation adds that a
  failure after a successful append leaves those rows in the cache and callers
  that recover should clear it (`decoder.rs:348-355`, `:432-438`; `OpenUnifiedNPU/docs/decoder.md:192-197`, `:246-247`).
* For C21-6/C21-9-style cancellation recovery, baremetal.llm currently uses
  position-indexed Llama KV with `Session::truncate` (`crates/inference-core/src/lib.rs:3870-3884`)
  and `Conversation::rollback` (`crates/inference-core/src/conversation.rs:1226-1245`,
  `:1626-1676`). OUNPU's KV types lack that rewind operation; see section 2.7
  and the Wave 3 plan.

### 2.5 Vulkan `MatMulQ8_0F32`

[SOURCE VERIFIED]

* `OpKind::MatMulQ8_0F32` / `Operation::MatMulQ8_0F32 { m, k, n }` is one of
  OUNPU's 16 operations (`OpenUnifiedNPU/crates/ounpu-core/src/op.rs:64`,
  `:108-110`, `:508-513`). Semantics: `C[m,n] (f32) = A[m,k] (f32) · Bᵀ`,
  where `B` is GGML `Q8_0` `[n][k/32]` blocks of 34 bytes (binary16 scale `d` +
  `i8 qs[32]`); `k % 32 == 0`; reference is exact `f64` round-once (`op.rs:193-213`),
  checked by `check_matmul_q8_0` with the tolerance
  `γ_{k+1} * sum_p |a[r,p] * w_dequant[c,p]| + f32::MIN_POSITIVE`
  (`ounpu-core/src/float.rs:927-1000`). A backend must not substitute int8
  activation quantization (SDOT) for `MatMulQ8_0F32` (`op.rs:206-208`).
  This weight/activation contract differs from baremetal.llm's Q8_0 matvec,
  which quantizes the activation to Q8_0 and sums exact integer block products
  scaled by `d_w * d_x` (`crates/compute/src/lib.rs:1-22`, `:109-111`);
  numerical equivalence is therefore not assumed (C21-5 requires a documented
  bound and explicit opt-in for float differences).
* Vulkan implements `MatMulQ8_0F32` as a prepared-only capability
  (`OpenUnifiedNPU/backends/vulkan/src/device/mod.rs:1971-1978`;
  `pack.rs:83-89`) with shaders `matmul_q8_0.spv` and
  `matmul_q8_0_gemv.spv` (`backends/vulkan/src/cache.rs:66-67`,
  `device/mod.rs:774-775`). Kernel family names are
  `vk-glsl-q8_0-f32/1`, `vk-glsl-tiled-q8_0-f32/1`,
  `vk-glsl-gemv-q8_0-f32/1` (`device/mod.rs:231-233`); the per-call kernel
  variant reports `vk-glsl-gemv-q8_0-f32/1` for `m == 1` and
  `vk-glsl-tiled-q8_0-f32/1` for `m > 1` (`device/mod.rs:1092-1097`).
* Packing (`backends/vulkan/src/pack.rs:92-162`): output columns/rows per
  workgroup are `(128, 1)` for `m == 1` and `(256, 2)` otherwise
  (`q8_0_tile`, `:94-96`); packed B has 36 bytes per block with columns padded
  to the tile (`q8_0_bytes`, `:104-108`); `pack_q8_0` repacks raw 34-byte
  blocks and rejects non-finite scales (`:115-147`); dispatch size is
  `ceil(n/tile_cols) × ceil(m/tile_rows)` (`:151-158`). One dispatch is capped
  at `Q8_0_MAX_MACS = 1 << 35` products (~0.8 s on Adreno 650 per the source
  comment, `pack.rs:98-101`; `device/mod.rs:1267-1271` rejects larger shapes).
  Device checks dimensions against `u32::MAX` and each buffer against the
  device's `max_buffer_bytes` for DeviceLocal/HostVisibleShared
  (`device/mod.rs:1130-1175`, `:1935-1948`); a test injects a 128 MiB cap
  (`device/mod.rs:2704`). `Capabilities` reports `MatMulQ8_0F32` prepared with
  `max_dim` derived from that buffer limit and capability state from the
  self-test gate (`device/mod.rs:1971-1978`; self-test
  `device/selftest.rs:339-389`).
* Prepared implementation: `VulkanDevice::prepare_q8_0`
  (`backends/vulkan/src/device/prepared.rs:96-112`) packs weights, gets the
  Q8_0 pipeline for `m`, and creates scratch; `rows_bound`/`with_rows`
  (`prepared.rs:695-716`) share packed weights only when the tile layout
  matches (so `m == 1` and `m > 1` need distinct prepared layouts; see also
  `OpenUnifiedNPU/docs/decoder.md:96-113`). `VulkanDevice::retains_released_memory` is true
  once quarantined (`device/mod.rs:1800-1806`), and a 10 s fence timeout or
  failed wait quarantines the context and keeps resources until teardown
  (`backends/vulkan/src/context.rs:1359-1368`).

### 2.6 Prepared-weight sharing, shape cache, and separate prefill/decode runtimes

[SOURCE VERIFIED]

* Runtime weight sharing: `SharedWeights` (`OpenUnifiedNPU/crates/openunifiednpu/src/runtime/shared.rs:17-30`)
  stores the host bytes, a shared charge reservation and live prepared kernels;
  `Runtime::share_weights` is `pub(crate)` (`shared.rs:74`) and is used by
  `DecoderLayer` for its seven projections (`decoder.rs:129-140`, `:200-229`).
  Charge is held once while any graph uses the weights (`shared.rs:42-52`,
  tests `:203-222`); prepared kernels that differ only in row count share via
  `PreparedKernel::with_rows` (`shared.rs:54-72`; `backend.rs:533-551`).
  `DecoderLayer` compiles two graphs per distinct `m`, caches at most
  `max_cached_shapes` shapes and evicts LRU before compiling a new shape
  (`decoder.rs:272-283`, `OpenUnifiedNPU/docs/decoder.md:96-134`).
* `DecoderLayer::on_runtime(&self, rt: &Runtime)` (`decoder.rs:236-267`)
  creates a layer on another runtime with an empty graph cache, sharing the
  raw weight `Arc<[u8]>` (`decoder.rs:236-256`) but **each runtime charges and
  prepares its own copy** (`OpenUnifiedNPU/docs/decoder.md:200-216`, source lines in
  `decoder.rs:236-267`, and tests `decoder_device_vulkan.rs:213-215`). There is no cross-runtime prepared
  weight sharing in the public API.
* Separate prefill/decode runtimes are a caller pattern, not automatic in
  `openunifiednpu::DecoderLayer`: `ounpu_llm::Session::new(model, prompt_rt,
  decode_rt, options)` (`crates/ounpu-llm/src/session.rs:42-64`) builds layers
  on `prompt_rt`, creates a second `single: Option<Vec<DecoderLayer>>` via
  `on_runtime(decode_rt)` when the runtimes differ (`:30-31`, `:60-62`), runs
  multi-token chunks on `layers` and one-token steps on `single`
  (`:118-141`), and prepares the output head chunks on `decode_rt` (`:63-69`,
  `HEAD_ROWS = 32_768` at `:13`). The same runtime may be passed twice
  (`:42-43`). OUNPU's own decoder documentation notes that on the POCO F3 this
  split pays off for long prompts only, citing its hardware record (`SRC`/`HW`
  in OUNPU, not measured here); see `OpenUnifiedNPU/docs/decoder.md:200-216` and
  `OpenUnifiedNPU/docs/hardware/poco-f3.md` referenced there. The Phase 21
  Wave 0 audit summarizes the OUNPU hardware status (the POCO F3 CPU was faster than Vulkan and HVX at every measured shape
  except one f32 GEMV after the Phase 19 recalibration). No Android speed
  claim follows from these repository records.

### 2.7 Ownership comparison with baremetal.llm (C21-6)

C21-6 says baremetal.llm owns model state, KV cache, recurrent state, weight
residency and memory reservations (`telemetry::memory` ledger); an OUNPU
adapter owns only device/prepared buffers it allocated; every such allocation
is admitted in the ledger before it is made; in-flight buffers are never
released until completion is confirmed, and a timeout poisons the backend
rather than freeing the buffer.

[SOURCE VERIFIED]

| Resource | baremetal.llm (Android) | OUNPU Rust API | Match / gap for C21-6 |
|---|---|---|---|
| Model weights | `ModelHandle` owns one `Box<[u8]>` GGUF; `Model` holds borrowed `WeightMatrix` views (`platform/android/src/engine.rs:70-99`, `:131-226`); ledger categories filled from `fill_model_weights` (`engine.rs:182-184`; `crates/inference-core/src/memory.rs:73+`). | `DecoderLayerWeights` owns `Vec<u8>` buffers (`decoder.rs:67-82`); `Runtime::prepare` copies `&[u8]` weights into `Prepared`'s logical copy and charges its own budget (`runtime/prepared.rs:46`, `:400-450`); `share_weights` is `pub(crate)` and only reachable through OUNPU graph/layer types (`runtime/shared.rs:74`). | **Gap.** No public zero-copy/borrowed prepare from baremetal's `WeightMatrix`; an OUNPU layer/prepare makes an additional host copy and OUNPU device copies outside the baremetal ledger. Adapter must reserve a bounded cap in `telemetry::memory` before creating the OUNPU runtime/layers and report actual `prepared_bytes`, or OUNPU needs an additive admission/shared-weight API (C21-4 additions only). |
| KV cache | `Session` owns `KvStorage` (F32/F16/Q8) and scratch; `Session::plan` sizes every contiguous buffer and Android admits through `admit_session_plan` (`crates/inference-core/src/lib.rs:3737`, `:3754`, `:3870-3884`; `platform/android/src/engine.rs:740-757`). | Host `KvCache` is a caller-owned OUNPU type with internal `Vec` allocations (`kv_cache.rs:24-...`); `DeviceKvCache` owns `DeviceBuffer`s allocated/charged by the OUNPU runtime budget (`device_kv_cache.rs:88-180`). No truncate/rewind; only `clear`/`reset`. | **Host cache:** conceptually match if the adapter admits its byte size in `telemetry::memory` before `KvCache::new` and owns its lifetime, but the type is F32-only and lacks truncate. **Device cache:** `DeviceKvCache` directly allocates through OUNPU budget, not baremetal ledger, and `forward_device` mutates it in place; a rollback to a committed boundary is not supported without an additive OUNPU API or rebuilding. |
| Recurrent state | `Qwen35State` owns DeltaNet/conv state and rollback checkpoint (`crates/inference-core/src/qwen35.rs`, `crates/inference-core/src/checkpoint.rs`); Llama has none. | No recurrent/hybrid ops or state (`OpKind::ALL` at `op.rs:64-86`; `DecoderLayerConfig`/`Weights` at `decoder.rs:47-82`). | **Match by exclusion** under C21-5: Qwen3.5 recurrent/conv state stays on baremetal CPU; OUNPU can only cover dense layers/NPU-eligible ops. |
| Graph / scheduling | Prebuilt `exec_graph::Graph` + `PlacementPlan` + fixed `ExecutionState` per Session (`lib.rs:2147-2160`, `qwen35.rs:1446-1462`), executed through `SingleBackend`/`QwenSingleBackend` and `CpuExecutor` (`lib.rs:2317-2350`, `qwen35.rs:1849-1880`). | OUNPU `GraphBuilder`/`Graph`/`CompiledGraph` with its own tensor liveness, intermediate pooling and placement (`graph/mod.rs:1-37`, `graph/plan.rs:692`, `:1765`, `:1816`), plus per-op `Runtime::prepare`/`Prepared` (`runtime/prepared.rs:46`, `:1149`). | **Different IRs.** No adapter maps `exec_graph::NodeOp` to `Operation`; using OUNPU graphs would duplicate graph/memory ownership and bypass baremetal ledger admission. Lower-level `Prepared` per projection fits the existing `compute::Backend` seam better and keeps baremetal's graph/KV ownership. |
| Device/prepared buffers and `write_regions` | No Android accelerator allocations today; `telemetry::memory::MemCategory::BackendBuffers` and ledger admission exist (`crates/telemetry/src/memory.rs:29`, `:81-190`), but production Android passes no budget/largest-free-block and `MemoryBreakdown.ledger` is `None` (`platform/android/src/engine.rs:713-718`, `:413-431`). | `DeviceMemory::write_regions`/`read`/`write` and `Device::allocate_bound`/`committed_bytes` are the primitives for adapter-owned buffers (`ounpu-core/src/backend.rs:181-191`, `:661-691`); `DeviceKvCache` uses partial `write_regions` (`device_kv_cache.rs:452`) and `copy_buffer_regions` (`:529`). | **Primitives match, accounting does not.** Adapter must reserve the bound in `telemetry::memory` before calling OUNPU allocation/preparation, use committed bytes to settle, and keep `BackendBuffers`/`KvCache` categories current. OUNPU's internal budget (`runtime/memory.rs:11-118`) is an additional cap, not a replacement for the baremetal ledger. |
| In-flight work, timeout, cancel | Android cancel is cooperative between prefill chunks/tokens (`platform/android/src/engine.rs:1252-1256`, `:1380-1383`, `:929-930`); `Conversation` rolls back Llama KV via `Session::truncate` (`conversation.rs:1226-1245`). | `Prepared::execute*` is synchronous; no cancel token on `Prepared` or `DecoderLayer::forward`; `CancelToken` is only checked between nodes of `CompiledGraph` (`graph/plan.rs:1142`, `:1849`, `:4360-4380`). Vulkan waits up to 10 s and quarantines on timeout/unconfirmed completion (`context.rs:1359-1368`), sticky `retains_released_memory` (`device/mod.rs:1800-1806`), runtime sessions close only after in-flight users release them (`runtime/device.rs:330-366`, `:470-490`). | **Timeout/keep-alive semantics align in spirit, but no public cancel/pause inside OUNPU layers.** Adapter must keep an in-flight guard/ownership handle alive on cancel/timeout, mark its backend poisoned, keep ledger charge, and wait for completion or drop the whole runtime/device only after safe teardown. KV rollback needs baremetal-owned KV (or additive OUNPU truncate). |

## 3. Build feasibility

### 3.1 Can `platform/android` build today on this Mac?

[HOST TESTED — PASS]

Commands and observations:

```sh
echo "$ANDROID_NDK_HOME"        # unset
echo "$ANDROID_HOME"            # $HOME/Library/Android/sdk
ls $HOME/Library/Android/sdk/ndk/28.2.13676358
# build CHANGELOG.md meta ndk-build ndk-gdb ... prebuilt source.properties sources toolchains ...
ls $HOME/Library/Android/sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/darwin-x86_64/bin/aarch64-linux-android26-clang
# present
cargo ndk --version             # cargo-ndk 4.1.2
cargo --version                 # cargo 1.94.1 (29ea6fb6a 2026-03-24)
rustc --version                 # rustc 1.94.1 (e408947bf 2026-03-25)
rustup target list --installed  # includes aarch64-linux-android and aarch64-unknown-none
```

`platform/android` build:

```sh
cd platform/android
ANDROID_NDK_HOME=$HOME/Library/Android/sdk/ndk/28.2.13676358 \
  cargo ndk -t arm64-v8a build --release
# Finished `release` profile [optimized + debuginfo] target(s) in 11.99s
```

Host tests:

```sh
cd platform/android && cargo test --release
# running 13 tests
# test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured
```

Conclusion: **PASS** — NDK and `cargo-ndk` are present, the Android cdylib
builds for `arm64-v8a` today, and all 13 host tests pass. `ANDROID_NDK_HOME`
is unset in this shell, but `apps/android/build-release.sh:10-16` derives it
from `ANDROID_HOME`; the explicit variable above matched that path. No install
was performed. No device/APK install was done (NOT TESTED for hardware).

### 3.2 How a pinned git dependency would be declared

The requested declaration shape in `platform/android/Cargo.toml` would be:

```toml
[features]
default = []
npu = []
ounpu = ["dep:openunifiednpu"]

[dependencies]
# ... existing dependencies ...
openunifiednpu = { git = "https://github.com/quanliew28/OpenUnifiedNPU.git", rev = "0f997716afb7326c9957466fb81f1fccc47fe6ab", default-features = false, features = ["cpu", "vulkan"], optional = true }
```

Notes:

* `rev` is the full 40-hex Phase 21 baseline commit
  (`0f997716afb7326c9957466fb81f1fccc47fe6ab`, verified with `git -C
  $OUNPU_REPO rev-parse HEAD`), satisfying
  C21-2's full-SHA pin; no local path is committed.
* `default-features = false` avoids OUNPU's default `cpu` feature being
  implicit; `features = ["cpu", "vulkan"]` is the proposed direct-integration
  set (CPU fallback/reference plus Vulkan projections). `vulkan` needs no
  Vulkan SDK at build time (`OpenUnifiedNPU/crates/openunifiednpu/Cargo.toml:15-17`).
  OUNPU requires edition 2024 and `rust-version = "1.94.1"`
  (`OpenUnifiedNPU/Cargo.toml:28-32`), matching this repository's installed
  toolchain.
* `ounpu` is a separate feature from the existing `npu` (dlopen C ABI)
  feature; the existing feature and JNI/API surface stay unchanged. (Whether
  this literal declaration belongs in `platform/android/Cargo.toml` is the
  C21-2 issue measured below.)

### 3.3 Throwaway lockfile/network test

[HOST TESTED — observed with a throwaway copy; copy and temporary Cargo home
were removed and `git status --short` was clean afterwards]

Method: copied `platform/android` (excluding `target`) to a throwaway sibling
`platform/android-tmp-ounpu` so the `../../crates` path dependencies still
resolved. In the test copy only, added `ounpu = ["dep:openunifiednpu"]` and
the dependency above with `git = "file://$OUNPU_REPO"`
(the local checkout; the only difference from the committed proposal is the
URL scheme, because the private GitHub URL was not contacted). The pin was the
same full `rev = "0f997716afb7326c9957466fb81f1fccc47fe6ab"`. Used fresh
`CARGO_HOME` directories containing only a symlink to the existing crate
registry, so no cached git source existed.

1. Default features (feature `ounpu` **off**), offline, before any lockfile
   update:

   ```sh
   CARGO_HOME=$TMPHOME cargo check --offline
   # error: failed to get `openunifiednpu` as a dependency of package `bmllm-android ...`
   # Caused by: failed to load source for dependency `openunifiednpu`
   # Caused by: Unable to update file:///.../OpenUnifiedNPU?rev=0f997716...#0f997716
   # Caused by: can't checkout from 'file:///.../OpenUnifiedNPU': you are in the offline mode (--offline)
   ```

   **FAIL / observation:** even with the optional feature off, Cargo resolves
   the optional dependency and needs the git source before building; the
   default feature-off build cannot run offline without OUNPU source reachable.

2. Same copy, same fresh `CARGO_HOME`, online to the local `file://` checkout:

   ```sh
   CARGO_HOME=$TMPHOME cargo check
   # Adding ash v0.38.0+1.3.281
   # Adding libloading v0.8.9
   # Adding openunifiednpu v0.0.1 (file:///...OpenUnifiedNPU?rev=0f997716...#0f997716)
   # Adding ounpu-backend-cpu, ounpu-backend-vulkan, ounpu-core, ounpu-ops ...
   # Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.81s
   ```

   **PASS, with lockfile cost:** `Cargo.lock` gained `ash 0.38.0+1.3.281`,
   `libloading 0.8.9`, `openunifiednpu`, `ounpu-backend-cpu`,
   `ounpu-backend-vulkan`, `ounpu-core`, `ounpu-ops`, and an
   `openunifiednpu` edge under `bmllm-android`; the build log did **not**
   compile any OUNPU crate with the feature off. `cargo tree -e normal
   --no-default-features` contained no `openunifiednpu`/`ounpu-*`; `cargo tree
   -e normal --features ounpu` listed `openunifiednpu`, `ounpu-core`,
   `ounpu-ops`, `ounpu-backend-cpu`, `ounpu-backend-vulkan`, `ash` and
   `libloading`.

3. With the updated `Cargo.lock` present but a **fresh** `CARGO_HOME` (no git
   checkout cache), offline again:

   ```sh
   CARGO_HOME=$TMPHOME2 cargo check --offline
   # same failure: unable to update/checkout the git source in offline mode
   ```

   **FAIL / observation:** the lockfile alone does not avoid needing the git
   source; a clean developer/CI machine must fetch the OUNPU git repository
   even when `ounpu` is off.

4. Throwaway Android cross-build with the feature enabled:

   ```sh
   CARGO_HOME=$TMPHOME ANDROID_NDK_HOME=.../ndk/28.2.13676358 \
     cargo ndk -t arm64-v8a build --release --features ounpu
   # Compiling ounpu-core, ash, libloading, ounpu-ops, ounpu-backend-cpu,
   # ounpu-backend-vulkan, openunifiednpu ...
   # Finished `release` profile [optimized + debuginfo] target(s) in 20.53s
   ```

   **PASS (build only):** OUNPU's Rust crates compile for
   `aarch64-linux-android` with the proposed feature set on this Mac. This
   proves build feasibility only; nothing called the API and no runtime,
   Vulkan, or device test was executed (NOT TESTED on device/emulator).

**C21-2 finding (needs orchestrator decision/change outside this file):**
C21-2 requires that "the root workspace, its tests and the default
kernel/Android builds must build without OUNPU source being reachable; a
verify stage proves it". With a literal
optional git dependency in `platform/android/Cargo.toml`, this Cargo 1.94.1
observed the opposite: default feature-off resolution still requires the
OUNPU git source, and a clean offline build fails. Therefore the literal
placement conflicts with C21-2. The viable options to review in the Wave 3
implementation step are: (a) put direct OUNPU integration in a new excluded
adapter crate/workspace with its own `Cargo.toml`/`Cargo.lock` (e.g. an
Android JNI variant or staticlib/cdylib built separately) that
`platform/android`'s default manifest and build never reference, keeping its
`ounpu` feature there; or (b) change C21-2 and the verify stage to admit the
network/source requirement (not recommended given the frozen contract). This
step makes neither change; it only records the observation and the proposed
declaration.

## 4. Proposed Wave 3 plan (design only; no code in this step)

Wave 3 target is Android-accelerated inference, Q8_0 Llama first. The plan below keeps baremetal.llm's ownership
and default outputs intact (C21-5, C21-6), uses OUNPU only behind an opt-in
feature/setting, and reports every fallback.

### 4.0 Prerequisites to review before coding

1. **Dependency location (C21-2):** resolve the 3.3 finding. Preferred for
   contract compliance: a new excluded adapter crate/workspace (outside the
   root workspace and not referenced by default `platform/android` or
   `kernel`), pinned to OUNPU `rev = 0f997716...`, with its own lockfile and
   verify stage proving the default Android build builds with OUNPU source
   absent. If the Android JNI cdylib must contain the adapter, the release
   build needs a separately built adapter artifact or an explicit build-step
   variant; this is a change to `platform/android`/`apps/android` tooling
   outside this document.
2. **Optional additive OUNPU APIs (C21-4 additions only), only if the
   layer-level path is selected later:** a public way to prepare from
   baremetal-borrowed/shared weight bytes without an extra logical copy, a
   ledger/admission preflight (`prepare_bound`/allocation bound observable
   before allocation), and `KvCache::truncate` / `DeviceKvCache::truncate`
   (and possibly a cancel token in `DecoderLayer`). The first slice below
   avoids needing these by offloading only projections through
   `Runtime::prepare`/`Prepared` and keeping KV in baremetal.llm.
3. **API preservation:** keep every existing JNI function and Kotlin
   `NativeBridge` signature unchanged (`platform/android/src/lib.rs:113-497`,
   `NativeBridge.kt:48-142`). Default remains `scalar`/`aarch64`; OUNPU is
   opt-in through a new explicit setting/backend value or additive native
   function agreed with the app workstream. No existing Kotlin setting
   default changes.

### 4.1 First real model: Q8_0 Llama

* Use baremetal.llm's existing GGUF loader/tokenizer/`Model`/`Conversation`
  (`platform/android/src/engine.rs:131-226`, `:773-783`) so model identity,
  tokenizer, chat framing, history and stats stay unchanged. A Q8_0 Llama
  GGUF fixture/model must be supplied by the owner/environment; none is
  contained in this repository (`models/` contains no model files here), so
  real-model tests will be explicitly gated/skip when absent like the current
  Qwen3.5 Android tests (`engine.rs:1497-1500`).
* Eligibility gate: only dense Llama-family layers whose weights are raw
  GGUF `Q8_0` and whose `d_model`, `ff`, `heads * head_dim` are multiples of
  32, with `head_dim` even and `rotary_dim <= head_dim`, match OUNPU
  `DecoderLayer`/`MatMulQ8_0F32` predicates (`decoder.rs:38-58`, `:67-82`;
  `ounpu-core/src/op.rs:193-213`). Q4_0/Q4_0x4 is never reinterpreted as Q8_0
  (C21-5); Qwen3.5 and any hybrid/recurrent model
  are rejected for OUNPU offload and stay on the CPU path.
* For the first slice, map the seven Llama projections (`attn_q`, `attn_k`,
  `attn_v`, `attn_output`, `ffn_gate`, `ffn_up`, `ffn_down`) plus the output
  head to `Operation::MatMulQ8_0F32 { m, k, n }`; the weight matrix rows
  are already row-major `Q8_0` blocks in baremetal's GGUF bytes
  (`crates/compute/src/lib.rs:109-111`), matching OUNPU's `[n][k/32]`
  block layout (`ounpu-core/src/op.rs:193-213`). Embedding lookup, final norm,
  RoPE, KV cache, attention and sampling remain in baremetal.llm for this
  slice, so KV/recurrent state ownership and existing cancellation/rollback
  semantics are untouched (C21-6).

### 4.2 CPU reference and numerical policy

* Reference path: the existing baremetal `Scalar` (or `Aarch64` when
  explicitly selected) `Session`/`Conversation` path with Q8_0 weights is the
  authoritative CPU reference; OUNPU `CpuOnly` is a development cross-check,
  not the parity oracle.
* Default output must not change (C21-5). OUNPU-backed Q8_0 projection is
  opt-in via explicit setting and carries provenance (`backend = "vulkan"`,
  kernel variant `vk-glsl-gemv-q8_0-f32/1` or
  `vk-glsl-tiled-q8_0-f32/1`, `prepared`, fallback reason, session generation)
  in reports, sourced from `ExecutionReport` (`ounpu-core/src/report.rs:165-203`).
* Q8_0-`MatMulQ8_0F32` is a float-activation operation whose accumulation
  order/tolerance differs from baremetal's Q8_0 integer-block matvec
  (`compute/src/lib.rs:1-22`; `ounpu-core/src/float.rs:927-1000`). Therefore
  it is a documented float-difference opt-in under C21-5: before enabling a
  model/device, run a host-side check of OUNPU's `check_matmul_q8_0` bound
  and compare greedy token ids/logits against the CPU reference on the chosen
  fixture; record the measured bound and any token divergence. If tokens
  diverge or the bound is not met, keep the CPU path and report the
  numerical refusal (no silent tolerance loosening). Integer paths that use
  OUNPU `MatMulI8I32` remain eligible only when bit-identical to the
  corresponding baremetal kernel (C21-5).

### 4.3 Capability discovery and explicit fallbacks

* Build the OUNPU runtime lazily only when the opt-in is enabled; discover
  capabilities through public OUNPU surfaces (`Runtime::backend_names`/
  `backend_kinds` `runtime/mod.rs:153-166`, `device_capabilities`/
  `passive_device_capabilities`/`device_states` `runtime/device.rs:368-522`,
  `Capabilities`/`OpCapability` with evidence state
  `ounpu-core/src/backend.rs:706-742`, `ounpu-core/src/report.rs:1-130`) and
  report only `Verified` as verified; `Detected`/`Untested`/`Unknown` are
  reported as such.
* Use explicit runtimes for placement: a Vulkan runtime with
  `ExecutionPolicy::ExplicitBackend("vulkan")` for eligible Q8_0 projections
  and a CPU runtime (`CpuOnly`) or baremetal CPU path for reference/decode.
  `ExplicitBackend` has no fallback in OUNPU (`runtime/mod.rs:79-84`), so any
  unsupported/limit/error/timeout at the adapter boundary is an explicit
  adapter decision to run the same logical op on baremetal CPU, counted with a
  reason. Never use OUNPU's internal silent CPU fallback where it would hide
  provenance; if `PreferAccelerator`/`Auto` is ever used, parse
  `ExecutionReport.backend`/`fallback` (`report.rs:173-203`) and
  `DecoderForwardReport` backend lists (`decoder.rs:98-122`) to count every
  CPU execution as an explicit fallback (contract 12).
* Adapter counter set: `total_ops`, `backend_ops`, `fallback_ops`, reasons
  (unsupported op/dtype, capability/limit gap, admission refusal, alignment,
  timeout, poisoned/backend error, numerical refusal), last reason and kernel
  id, matching the existing `AdapterCounters`/`FallbackReason` vocabulary
  (`platform/android/src/npu/mod.rs:77-154`) and `backend_api::FallbackReason`
  (`crates/backend-api/src/fallback.rs:145-238`). Expose them additively in
  the native stats/metrics JSON without changing existing JNI signatures; UI
  remains free to ignore unknown JSON fields.
* Preflight limits before submitting: OUNPU Vulkan checks `m/k/n <=
  u32::MAX`, buffer limits and `Q8_0_MAX_MACS` (`backends/vulkan/src/device/mod.rs:1130-1175`,
  `:1267-1271`; `pack.rs:101`); the exact Q8_0 MACS limit is not a public
  `Capabilities` field today, so the adapter either treats a returned
  capability/limit error as `capability_gap` or requests an additive public
  limit (C21-4). A rejected/over-limit op falls back before allocation, with
  the reason reported.

### 4.4 Vulkan projections, GPU prefill + CPU decode

* Implementation seam: add the direct adapter inside the reviewed excluded
  adapter crate / `platform/android` extension such that it implements the
  existing `compute::Backend` dispatch seam (or a thin wrapper around the
  same `CpuExecutor` call site) rather than replacing inference-core's
  `exec_graph` ownership. Each `matmul` call with a Q8_0 `WeightMatrix`
  (`crates/compute/src/lib.rs` `Backend::matmul`, `WeightMatrix` API) is
  eligible to be executed by an OUNPU `Prepared` kernel for
  `MatMulQ8_0F32`; non-Q8_0 weights and all other ops stay on the selected
  baremetal CPU backend. `Prepared::execute_with` accepts host slices and
  returns an `ExecutionReport` (`runtime/prepared.rs:1149-1235`).
* Prefill vs decode:
  * **Prefill (multi-token chunks):** use the Vulkan prepared projection
    kernels (`Prepared` on the Vulkan runtime) for eligible Q8_0 matmuls.
    Respect the per-dispatch MAC limit and buffer limits by choosing chunk/op
    sizes or declining with `capability_gap`. Keep baremetal's prefill
    chunking and cancellation checks (`platform/android/src/engine.rs:27-30`,
    `1252-1260`); do not let one OUNPU call exceed the adapter's bounded wait.
  * **Decode (m = 1):** use the CPU reference path (baremetal Scalar/Aarch64)
    or an OUNPU CPU-prepared kernel, selected explicitly; OUNPU Vulkan has a
    distinct one-row packed layout (`pack.rs:94-96`,
    `prepared.rs:695-716`), so switching between prefill and decode must use
    separate prepared forms/shapes and never share a mismatched kernel.
    Multi-turn is unaffected because KV remains baremetal-owned.
  * Optional later step: use OUNPU `DecoderLayer` on a separate prefill
    runtime and a CPU decode layer via `on_runtime` only after the ownership
    and KV/rollback prerequisites (4.0) are approved. Its prepared weight
    sharing and shape LRU (`decoder.rs:236-283`, `shared.rs:17-74`,
    `OpenUnifiedNPU/docs/decoder.md:96-134`) are useful, but its layer-owned weights/graphs
    and F32 host `KvCache` do not yet satisfy C21-6 ledger admission and
    transactional rollback by themselves.
* Explicit fallback path: on `Unsupported` (including unsupported op/dtype,
  Qwen3.5 hybrid/DeltaNet, non-Q8_0 weights, shape not multiple of 32),
  `CapabilityGap`/`ExceedsLimit`, admission refusal, device/backend error,
  timeout or numerical refusal, execute the same logical op with the baremetal
  CPU backend and increment adapter fallback counters with the reason; if
  fallback is disabled by policy, return an error. No silent CPU fallback
  (contract 12).

### 4.5 Bounded prepared-weight cache, load/unload

* Own every OUNPU `Prepared`/runtime object in the adapter; keep the
  underlying GGUF model bytes and weights in baremetal.llm (C21-6). Because
  `Runtime::prepare` copies logical weights and charges its own budget
  (`runtime/prepared.rs:46`, `:400-450`), account for this explicitly:
  reserve a bounded cap in `telemetry::memory` (`BackendBuffers`, and
  `Weights`/`KvCache` categories as applicable; `crates/telemetry/src/memory.rs:29`,
  `:81-190`) before constructing the OUNPU runtime/layers, set
  `RuntimeBuilder::prepared_memory_budget(bytes)` (`runtime/builder.rs:125-128`)
  to that admitted cap, and report `Runtime::prepared_bytes()`
  (`runtime/mod.rs:164`). Start with the smallest cap that fits one prepared
  projection set for the active shape(s); treat admission refusal as
  `admission_refused` fallback to CPU, not an unbounded retry.
* Cache key includes model identity/weight range, op kind, shape `(m,k,n)`,
  backend and runtime session generation (prepared kernels go stale on
  session change; `runtime/prepared.rs:1370-1420`, `:1740+`). Bound entry
  count and bytes; LRU eviction drops `Prepared` and releases its ledger
  reservation only after no call is in flight. `Prepared` calls are
  synchronous (`runtime/prepared.rs:1149`), and OUNPU keeps charges alive
  through in-flight `Held` references and `Device::retains_released_memory`
  (`ounpu-core/src/backend.rs:335-337`, `runtime/device.rs:330-366`); the
  adapter's guard must mirror that so cancellation/timeout never frees an
  active buffer (C21-6).
* Load/unload: runtime and device open lazily on first opt-in inference;
  model unload/session reset drops cached `Prepared` objects and the runtime
  (and releases the ledger reservation only after teardown/confirmed
  quiescence). `Runtime::reset_device(backend)` drops the runtime reference
  and closes when no prepared operation/in-flight call remains
  (`runtime/device.rs:470-490`); use it for a clean recoverable reset and
  report whether a reset/reopen occurred. A quarantined Vulkan runtime is not
  reused; drop it after safe teardown and mark the adapter poisoned/CPU-only
  until a new runtime is approved.

### 4.6 Multi-turn, cancellation, transactional KV, in-flight buffers

* Multi-turn: keep baremetal `Conversation` as the owner of turn history,
  committed boundary, template replay and rollback
  (`crates/inference-core/src/conversation.rs:1150`, `:1558-1676`); the
  adapter has no turn state of its own. Because the first slice offloads only
  projections, baremetal `Session` KV/recurrent state and checkpointing remain
  authoritative and unchanged.
* Cancellation and transactional KV:
  * Android cancellation remains the cooperative `AtomicBool` checked between
    prefill chunks/tokens (`platform/android/src/engine.rs:1252-1256`,
    `1380-1383`, `929-930`). OUNPU `Prepared::execute` has no mid-call cancel
    (`runtime/prepared.rs:1221-1235`), so an in-flight submission is allowed
    to complete or hit its bounded wait; no new OUNPU submission is started
    after observing cancel. The whole chunk/token's KV commit follows
    baremetal's existing rule: interrupted prefill chunk is discarded and
    retried, committed chunks stay, decode cancellation follows
    `Conversation::cancel`/`rollback` (`crates/inference-core/src/conversation.rs:1226-1245`,
    `:1626-1676`; `docs/phase20/recurrent-checkpoints.md:13-31`).
  * If a later slice introduces OUNPU-owned KV (`KvCache`/`DeviceKvCache`),
    it must first have an additive rewind/truncate facility or the adapter
    must restore the committed boundary by rebuilding from baremetal's
    committed state; OUNPU currently exposes only `clear`/`reset`
    (`kv_cache.rs:200-207`, `device_kv_cache.rs:803`). `DecoderLayer`'s
    post-append failure semantics (`decoder.rs:348-355`) also require treating
    a partial layer as dirty and restoring the committed boundary rather than
    silently continuing.
  * In-flight buffers kept on cancel/timeout: the adapter holds an in-flight
    guard/runtime `Arc` and never drops `Prepared`/device buffers while a call
    may still be running; on a timeout or unconfirmed completion it marks the
    backend poisoned and keeps ledger bytes charged (C21-6). This aligns with
    Vulkan's quarantine and retained-memory behavior
    (`backends/vulkan/src/context.rs:1359-1368`,
    `backends/vulkan/src/device/mod.rs:1800-1806`) and runtime session close
    ordering (`runtime/device.rs:330-366`, `:470-490`). Subsequent steps use
    the CPU reference path (reported) until a confirmed reset/new runtime.

### 4.7 Evidence plan for Wave 3

* Host: synthetic/tiny Q8_0 Llama layer tests for shape/layout mapping,
  adapter fallback counters and reason reporting, prepared-cache bounds and
  eviction, cancellation at chunk/token boundaries, multi-turn commit/rollback
  equivalence against a fresh CPU reference, and no-device mocks (mock
  execution is never reported as hardware execution, C21-8).
* Emulator/device: NOT TESTED in this step. Any Vulkan/HVX execution on the
  POCO F3 or other hardware is PENDING an owner-approved window under C21-9; no speed claim without a measured A/B
  (contract 13). OUNPU's repo-recorded POCO F3
  numbers remain its own `HW` evidence, not this workstream's evidence.
* Verify stage: prove the default root/kernel/Android builds do not resolve
  or need OUNPU source with the feature off, once 4.0 item 1 is resolved
  (C21-2); compile the opt-in adapter path separately with the pinned full SHA.

## Open questions / changes needed outside this file

1. **C21-2 manifest conflict (needs decision):** a literal optional git
   dependency in `platform/android/Cargo.toml` requires the OUNPU git source
   for default feature-off resolution (3.3, HOST TESTED). Choose the excluded
   adapter workspace/artifact approach or an explicit contract/verify-stage
   amendment before Wave 3 code; this step edited only this document.
2. **OUNPU additive APIs if layer-level KV/graphs are used later:** public
   borrowed/shared weight preparation and allocation-bound admission, plus
   `KvCache`/`DeviceKvCache` truncate/restore and cancellation semantics
   (C21-4 additions only). First slice avoids them by using projections and
   baremetal KV; orchestrator should decide whether to request them from the
   OUNPU workstream.
3. **Android opt-in UX/API:** how to expose the opt-in accelerator without
   changing existing JNI/Kotlin signatures (for example a new backend value or
   additive native function) and whether a per-model/per-device setting is
   needed; app/UI work is outside this step.
4. **Q8_0 Llama fixture and physical window:** which Q8_0 Llama model/GGUF
   fixture will be used for numerical/token checks, and whether/when an
   owner-approved device window exists for Vulkan verification (otherwise
   PENDING).

## X8 result

Date: 2026-12-19. Scope: code, host-testable only; no device/adb/fastboot,
no Vulkan execution. Host: macOS arm64, `rustc 1.94.1 (e408947bf
2026-03-25)`, `cargo 1.94.1 (29ea6fb6a 2026-03-24)`, `cargo-ndk 4.1.2`,
Android NDK `28.2.13676358`. OUNPU was read through the pinned git rev
`361cc5230198d683d03e3084a714cbc7526858f2` (full URL
`https://github.com/quanliew28/OpenUnifiedNPU`; C21-2 pin declared in
`integrations/ounpu-android/Cargo.toml:23-26`, with the git-CLI fetch
workaround at `integrations/ounpu-android/.cargo/config.toml:1-5`); the
read-only local copy was not edited.

### Changes and source references

* **Excluded integration workspace and adapter.** `integrations/ounpu-android`
  is its own Cargo workspace with its own `Cargo.lock` (excluded from the root
  workspace by the existing `integrations` exclusion). The library
  `ounpu-android-adapter` implements `backend_api::AcceleratorBackend`
  (`integrations/ounpu-android/src/adapter.rs:713-865`).
  * Default backend is OUNPU's CPU backend under
    `ExecutionPolicy::CpuOnly`; the optional `vulkan` feature enables
    `openunifiednpu/vulkan` and `ounpu-backend-vulkan`
    (`integrations/ounpu-android/Cargo.toml:15-17,25-26`). Runtime
    construction and backend selection are at `src/adapter.rs:166-197`.
  * Capabilities advertise only prepared `MatMul` with `Q8_0` weights,
    `F32` activations and `q8_0_f32_activation = true`
    (`src/adapter.rs:256-282`). OUNPU `MatMulQ8_0F32` takes f32 activations
    and never SDOT (`OpenUnifiedNPU@361cc523:crates/ounpu-core/src/op.rs:508-513`).
  * `prepared_weight_bytes` validates the Q8_0/f32 request and returns
    OUNPU's `Device::prepare_bound` for
    `Operation::matmul_q8_0_f32(1, cols, rows)`
    (`src/adapter.rs:300-332,860-863`), with the bound device being OUNPU's
    `CpuDevice` (`OpenUnifiedNPU@361cc523:backends/cpu/src/lib.rs:580-587`,
    `crates/ounpu-core/src/backend.rs:174-180`; CPU Q8_0 bound is 36 bytes per
    block at `backends/cpu/src/q8.rs:42,65-75`).
  * `prepare_weight` calls `Runtime::prepare` on the logical weight bytes and
    checks the committed OUNPU prepared bytes do not exceed the reported bound
    (`src/adapter.rs:865-904`). The `Prepared<'static>` is held beside an
    `Arc<Runtime>` clone, with the prepared op declared before the runtime Arc
    so it drops first (`src/adapter.rs:105-130`).
  * `MatMulPrepared` executes the prepared kernel via `Prepared::execute`,
    looping over token rows because the prepared op is `m = 1`
    (`src/adapter.rs:489-557`); row ranges are sliced from the full row output.
    It rejects a report whose OUNPU backend/prepared/fallback fields do not
    match the configured explicit policy (`src/adapter.rs:519-537`).
  * Provenance stores OUNPU's `ExecutionReport` backend name, kernel id,
    device kind, implementation and prepared/fallback flags
    (`src/adapter.rs:65-74,531-539,247-250`).
  * Fences complete synchronously; `poll` returns `Complete` and `wait` honors
    the timeout contract (immediate Ok for a complete fence, typed
    `Timeout` for a pending one, sticky failure if failed)
    (`src/adapter.rs:553-576,845-858`). OUNPU `ErrorKind` values map one-to-one
    to typed `BackendError` variants (`src/adapter.rs:681-711`).
* **Additive platform/android hook (no OUNPU dependency).**
  * `platform/android/Cargo.toml:10` changes crate type to
    `["cdylib", "rlib"]`; no dependency or feature was added.
  * `platform/android/src/engine.rs:36-50` adds
    `AcceleratorFactory` and `register_accelerator_factory`; `lib.rs:13`
    re-exports them. `lib.rs:77-104` adds a `force_link_jni_symbols` helper
    so an integration `cdylib` linked against the rlib retains the 17
    existing JNI exports.
  * Explicit opt-in is the new backend string `"ounpu"`
    (`platform/android/src/engine.rs:74-95`). Default `"scalar"` and
    `"aarch64"` paths are unchanged. An `"ounpu"` session requires a
    registered factory, plans via `Session::plan_with_accelerator`, admits
    the base plan and accelerator bytes against injected bounds, attaches the
    factory backend with `allow_q8_0_f32_matmul = true`,
    `allow_numeric_change = true`, `FallbackPolicy::DISABLED`, a 60,000-tick
    wait and f32 alignment, and uses a production `EngineBackendMemory`
    bridge (`platform/android/src/engine.rs:58-69,797-874`). No existing JNI
    signature or Kotlin declaration changed.
* **OUNPU-enabled JNI cdylib variant.** `integrations/ounpu-android/jni`
  depends on `platform/android` as rlib and the adapter, registers the factory
  in `JNI_OnLoad` and keeps the JNI symbols linked
  (`integrations/ounpu-android/jni/src/lib.rs:5-31`). Its lib name is
  `bmllm_android_ounpu`.
* **MTP prepared-matrix skip.** `Qwen35Weights::for_each_projection_matrix`
  no longer visits MTP-owned matrices
  (`crates/inference-core/src/qwen35.rs:261-285`); `for_each_matrix` still
  includes them so weight accounting is unchanged. Test
  `accelerator_projection_visitor_skips_mtp_owned_matrices`
  (`crates/inference-core/src/mtp.rs:2202-2235`) asserts 14 trunk
  projections and that the all-matrix visitor includes the 8 or 10 MTP
  matrices.

### Evidence (HOST TESTED unless marked)

All integration host tests ran in `integrations/ounpu-android` with
`cargo test --release -- --nocapture --test-threads=1`:

* **PASS — 4 adapter tests + 1 JNI-wrapper test.**
  * `prepared_bound_matches_ounpu_device_prepare_bound_and_output_passes_check_matmul_q8_0`
    (`src/host_tests.rs:446-558`): for shape `2x64x6`, bound is `432` bytes
    and equals `CpuDevice::prepare_bound` for the OUNPU operation; output
    passes `ounpu_core::float::check_matmul_q8_0` with `checked=12`,
    `unspecified=0`, `max_abs_err=2.615153790e-6`,
    `max_tol_ratio=9.649627778e-3` (<= 1) and kernel
    `cpu-q8_0-f32-neon/2`. The checker tolerance is
    `gamma_{k+1} * sum_p |a[r,p]*w_dequant[c,p]| + f32::MIN_POSITIVE`
    (`OpenUnifiedNPU@361cc523:crates/ounpu-core/src/float.rs:1133-1186`,
    especially `:1179`); the assertion is against that tolerance, not a
    hand-picked constant.
  * `real_model_q8_weight_output_passes_ounpu_check_matmul_q8_0`
    (`src/host_tests.rs:709-793`): real `blk.0.attn_q.weight` (`576x576`)
    adapter output passes the same checker with checked=576,
    unspecified=0, `max_abs_err=4.609601092e-7`,
    `max_tol_ratio=3.454575559e-4`; bound `373248` equals OUNPU's
    `CpuDevice::prepare_bound`.
  * `ounpu_errors_and_contract_violations_map_to_typed_backend_errors`
    (`src/host_tests.rs:560-707`): all six OUNPU error kinds map to typed
    `BackendError`s; wrong dtype/shape/fence/handle/op paths reject; tight
    limits return `ExceedsLimit`/`OutOfMemory`.
  * `smollm2_q8_0_accelerated_vs_cpu_detach_and_failure_rollback`
    (superseded in X8c by `smollm2_q8_0_natural_prompts_teacher_forced_vs_cpu_and_oracle`
    and `smollm2_q8_0_detach_memory_and_failure_rollback`; recorded as an
    **INVALID METRIC** with the reason below): loads
    `models/smollm2-135m-q8_0.gguf` (HOST TESTED present; test skips with a
    printed message when absent unless `BMLLM_REQUIRE_MODELS=1`). Prompt raw
    token ids `[1, 2, 3, 5, 7]` (special token ids, not natural text), greedy
    32 tokens, plain CPU reference `backend_scalar::Scalar`, letting both sides
    free-run on their own tokens. **INVALID METRIC result: matched tokens
    0/32**; max
    `|logit diff|` per step (step: value): 0:`1.335530472e1`,
    1:`2.140918922e1`, 2:`2.481837463e1`, 3:`3.479030609e1`,
    4:`2.317897987e1`, 5:`2.809424591e1`, 6:`3.248070908e1`,
    7:`1.675268745e1`, 8:`3.809204483e1`, 9:`2.226675415e1`,
    10:`2.257270813e1`, 11:`1.914402199e1`, 12:`1.450431442e1`,
    13:`3.378305435e1`, 14:`1.618383026e1`, 15:`2.455359840e1`,
    16:`4.016051483e1`, 17:`3.209645462e1`, 18:`2.499887466e1`,
    19:`1.994288826e1`, 20:`1.821084595e1`, 21:`3.205115891e1`,
    22:`2.322619629e1`, 23:`2.814023209e1`, 24:`4.598250580e1`,
    25:`3.761692047e1`, 26:`2.608632660e1`, 27:`1.280978584e1`,
    28:`2.385448647e1`, 29:`3.773075867e1`, 30:`2.902747536e1`,
    31:`2.576953506e1`; overall max `4.598250580e1` at step 24 (all logits
    finite) — **INVALID METRIC**: after the first differing token the two
    free-running paths consume different contexts, so the per-step logit
    differences do not measure activation rounding; corrected natural-text
    teacher-forced results are in X8c. Recorded X8 observation for the OUNPU
    `Q8_0` f32-activation contract versus baremetal's quantized-activation
    `Q8_0` path; by C21-5 it stays opt-in and the default CPU path is not
    changed. The test does not assert token equality and does not claim a
    hand-picked logit bound; the tolerance assertion is the checker test above
    (the layer-to-layer logit difference is not bounded by a single
    `check_matmul_q8_0` tolerance because the CPU reference uses a different
    activation contract).
  * Per-backend counters in the same test: `fallback_counts().total() == 0`,
    `schedule_stats().fallback_nodes == 0`,
    `placed_nodes == executed_nodes`, `backend_id == Some(1)`,
    `matmul_ops_per_backend[0] == 0`,
    `matmul_ops_per_backend[1] == cpu.op_counters().matmul`, and both
    `node_ops_per_backend[0] > 0` and `[1] > 0`; all 211
    (`n_layers*7 + 1`) Q8_0 projection/head matrices were prepared; OUNPU
    provenance recorded backend `"cpu"` and a non-empty kernel id from its
    `ExecutionReport`.
  * Detach returns memory to baseline: outcome `Released`, freed handles
    `prepared_weights + 2`, released bytes equal to attached charged bytes,
    `accelerator_memory() == 0`, ledger `BackendBuffers == 0`, wrapper
    `live_bytes == 0` and `frees == allocations`.
  * Failure injection during `Conversation::decode_step` returns typed
    `InferenceError::Accelerator { backend_id: 1, reason: NumericalRefusal }`,
    rolls `conv.session().position()` back to the committed boundary `3`,
    reports `Recovery::Recovered`, keeps fallback counters at 0 and leaves
    ledger `BackendBuffers`/live bytes charged with zero frees (no free while
    the accelerator state is poisoned).
  * `tests::factory_registers_once` (`jni/src/lib.rs:33-42`): first factory
    registration succeeds, second returns an error.

### Build, lint and symbol evidence (HOST TESTED)

| Command / check | Result | Evidence |
|---|---|---|
| `cargo fmt --all -- --check` (root) | **PASS** | HOST TESTED |
| `cargo clippy --workspace --all-targets -- -D warnings` (root) | **PASS** | HOST TESTED |
| `cargo test -p inference-core --lib mtp::tests::accelerator_projection_visitor_skips_mtp_owned_matrices` (root) | **PASS** — 1 passed | HOST TESTED |
| `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` (`platform/android`) | **PASS** | HOST TESTED |
| `cargo test --release` (`platform/android`, default manifest, no OUNPU) | **PASS** — 13 passed, 0 failed | HOST TESTED |
| `ANDROID_NDK_HOME=.../ndk/28.2.13676358 cargo ndk -t arm64-v8a build --release` (`platform/android`) | **PASS** — default `libbmllm_android.so` built | HOST TESTED |
| `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` (`integrations/ounpu-android`) | **PASS** | HOST TESTED |
| `cargo test --release -- --nocapture --test-threads=1` (`integrations/ounpu-android`) | **PASS** — 4 adapter + 1 JNI test passed (real-model test ran, model present) | HOST TESTED |
| `ANDROID_NDK_HOME=.../ndk/28.2.13676358 cargo ndk -t arm64-v8a build --release` (`integrations/ounpu-android`) | **PASS** — built `libbmllm_android_ounpu.so` (23 MiB) | HOST TESTED (build only) |
| `cargo check --features vulkan` (`integrations/ounpu-android`) | **PASS** | HOST TESTED (compile only) |
| NDK `llvm-nm -D --defined-only` on `libbmllm_android_ounpu.so` | **PASS** — 17 `Java_org_baremetal_llm_engine_NativeBridge_*` exports plus `JNI_OnLoad` | HOST TESTED |
| NDK `llvm-nm -D --defined-only` on default `libbmllm_android.so` | **PASS** — 17 `Java_*` exports; `grep -ci 'ounpu\\|openunified'` returned 0 | HOST TESTED |

### Not tested / limitations

* **NOT TESTED — device/Vulkan execution.** No Android device/emulator,
  Vulkan runtime, JNI session on a device, or hardware performance was run
  (C21-9); the `vulkan` feature only compiled on host
  (`src/adapter.rs:171-197,256-282`). Device/Vulkan behavior remains PENDING.
* **NOT TESTED — APK/JNI session creation on Android.** The JNI wrapper
  `JNI_OnLoad` registration was compiled and its symbol export verified, and
  factory registration was unit-tested on host; no Java/Kotlin call was made.
* The Android production `EngineBackendMemory` bridge has no hard budget
  because production Android passes no admission bounds
  (`platform/android/src/engine.rs:58-69`); a configured budget for Android
  sessions remains open.
* The X8 free-running `0/32` / `4.598e1` figures used special token ids and
  let the paths diverge into separate contexts, so they are an **invalid
  metric** (see X8c); corrected teacher-forced natural-text results are in
  X8c. Enabling the OUNPU Q8_0 f32-activation path remains explicit opt-in
  per C21-5.

## X8b result

Date: 2026-12-19. Scope: debug step for X8; host-only, no device/Vulkan
execution. The same pinned OUNPU rev (`361cc5230198d683d03e3084a714cbc7526858f2`)
and host toolchain (`rustc 1.94.1`, `cargo 1.94.1`, macOS arm64) were used.
No production adapter or `inference-core` dispatch code was changed in this
step: only host tests, the integration workspace's `compute` dev-dependency,
and this document changed.

### Oracle and mapping checks added

* `layer0_projection_oracle_matches_adapter_and_explains_cpu_activation_rounding`
  (`integrations/ounpu-android/src/host_tests.rs:1425-1610`) runs SmolLM2 Q8_0
  with `prompt=[1]` (tokens=1) and `prompt=[1,2,3,5,7]` (tokens=5). It
  captures the CPU path's layer-0 `matvec` calls through `RecordingCpu`
  (`host_tests.rs:1248-1304`, forwarding to `Scalar`) and the adapter's first
  seven `MatMulPrepared` submissions plus their prepared weight bytes through
  the test wrapper (`host_tests.rs:177-246`). For every layer-0 projection
  node (`attn_q`, `attn_k`, `attn_v`, `attn_output`, `ffn_gate`, `ffn_up`,
  `ffn_down`) it computes the scalar f64 oracle
  `out[t][r] = sum_k dequant(W_q8[r][k]) * x[t][k]` from the GGUF bytes
  (`host_tests.rs:1368-1423`) and compares:
  * the adapter's output against that f64 oracle, plus OUNPU
    `check_matmul_q8_0` (`OpenUnifiedNPU@361cc523:crates/ounpu-core/src/float.rs:1133-1186`)
    with `max_tol_ratio <= 1` on the captured activation/output bytes;
  * the baremetal CPU path's output against that f64 oracle and against the
    f32-dequantized `Q8_0` activation oracle (`quantize_dequant_f64`), showing
    the CPU difference is activation quantization;
  * the prepared weight handle's raw bytes against the GGUF tensor for the
    node (`blk.0.<name>.weight`), plus `rows`/`cols` against GGUF dims and
    prepared handle length;
  * the CPU and adapter activation rows are bit-identical for the first routed
    node (`attn_q`), and each per-node oracle uses its own path's captured
    input (downstream layer-0 nodes already see slightly different inputs
    because the first projection's activation rounding differs).
* `ounpu_matches_f32_activation_cpu_oracle_32_tokens`
  (`host_tests.rs:1612-1680`) runs 32 greedy tokens with the adapter versus a
  CPU path that implements the OUNPU `MatMulQ8_0F32` f32-activation contract
  directly on the same `WeightMatrix` rows (`F32ActivationQ8Cpu`,
  `host_tests.rs:1306-1366`), proving the adapter/dispatch mapping matches an
  independent f32-activation CPU implementation over the full model.
* Mapping audit results:
  * OUNPU `MatMulQ8_0F32 { m, k, n }` has `m=tokens`, `k=weight.cols`,
    `n=weight.rows` (`integrations/ounpu-android/src/adapter.rs:300-332,489-557`;
    `OpenUnifiedNPU@361cc523:crates/ounpu-core/src/op.rs:508-513`); the
    oracle tests use the same `sum_k dequant(W[r][k]) * x[t][k]` formula.
  * `tokens > 1` vs `tokens == 1` row strides are covered by the
    `prompt_tokens=1` and `prompt_tokens=5` oracle runs; both pass.
  * The output staging buffer is the backend-owned output handle written by
    the adapter and read by `inference-core` (`crates/inference-core/src/lib.rs:2480-2508`);
    the first-node CPU/accelerator input rows are bit-identical, and the
    full-model f32-activation oracle matches 32/32 tokens.
  * Fused QKV and gate/up nodes are split per matrix in the executor
    (`crates/inference-core/src/lib.rs:4937-5068`); the layer-0 oracle test
    checks all seven matrices separately and their GGUF handle bindings.
  * Llama has no projection bias/scale; the head uses the normal output RMSNorm
    then Q8_0 head matmul (and the oracle test's f32-activation model includes
    the head through 32 tokens).

### Observed oracle results (HOST TESTED, PASS)

Command: `cd integrations/ounpu-android && cargo test --release -- --nocapture --test-threads=1`
result: **6 passed, 0 failed** (integration tests; real-model tests skipped only
if the model is absent, present in this run).

First routed projection of layer 0 (`blk.0.attn_q.weight`, `576x576`) on the
first real token:

* prompt tokens=1: adapter vs f64 oracle `7.848429959e-7`; baremetal CPU path
  vs f64 oracle `5.785313621e-2`; CPU path vs f64 Q8_0-activation oracle
  `6.733007467e-7`; OUNPU `check_matmul_q8_0` `max_tol_ratio=1.298249663e-3`
  (<= 1).
* prompt tokens=5: adapter `1.016258580e-6`; CPU `5.785313621e-2`; CPU vs
  Q8_0-activation oracle `1.025025995e-6`; `max_tol_ratio=1.496740397e-3`.

All seven layer-0 nodes (worst over tokens=1 and tokens=5):
* adapter vs f64 oracle max `4.580475434e-6` (ffn_down), CPU vs f64 oracle
  max `1.249006316e-1` (ffn_down tokens=5), CPU vs Q8_0-activation oracle max
  `9.989336831e-6`; every node's OUNPU checker ratio is <= `1.496740397e-3`.
* Per-node values (`tokens=1`, adapter_vs_f64 / cpu_vs_f64 / cpu_vs_q8_oracle):
  attn_q `7.848e-7/5.785e-2/6.733e-7`; attn_k `1.044e-6/5.861e-2/3.880e-7`;
  attn_v `4.462e-8/4.552e-3/2.332e-8`;
  attn_output `6.394e-8/9.680e-4/1.163e-7`;
  ffn_gate `6.354e-7/2.234e-2/4.162e-7`;
  ffn_up `6.218e-7/2.413e-2/2.473e-7`;
  ffn_down `4.580e-6/1.229e-1/7.356e-6`. `tokens=5` values are in the test log
  and follow the same pattern; max summary `adapter=4.580475434e-6`,
  `cpu=1.249006316e-1`, `cpu_q8=9.989336831e-6`.

End-to-end f32-activation CPU oracle check (`prompt=[1,2,3,5,7]`, 32 greedy
tokens): **matched 32/32**, per-step max `|logit diff|` at step 0
`3.890991211e-3`, steps 1..31 between `6.866455e-5` and `1.993179e-4`
(summary max `3.890991211e-3`), all logits finite. The X8 plain baremetal CPU
Q8_0-activation comparison's `0/32` / `4.598250580e1` figure is an **invalid
metric** (special token ids and free-running divergence into different
contexts; corrected teacher-forced natural-text results are in X8c).

### Conclusion and remaining work

* **No mapping bug found in `integrations/ounpu-android` or `inference-core`
  dispatch.** The adapter matches the f64 f32-activation oracle to ~1e-6 on
  every tested layer-0 node and matches an independent f32-activation CPU
  oracle 32/32 greedy tokens; the baremetal CPU Q8_0 path matches its own
  Q8_0-activation oracle to ~1e-5. The large plain-CPU logit gap is the
  documented C21-5 different Q8_0 activation contract amplifying over
  SmolLM2's 30 layers, not a matrix/shape/handle/buffer mapping error.
* Accordingly no adapter behavior was changed to emulate Q8_0 activation
  quantization: OUNPU `MatMulQ8_0F32` explicitly forbids substituting int8
  activation quantization/SDOT (`OpenUnifiedNPU@361cc523:crates/ounpu-core/src/op.rs:508-513`).
  Keeping the default CPU path unchanged and treating OUNPU Q8_0 f32 as an
  explicit numeric opt-in (`docs/phase21/android-adapter.md:788-798`) remains
  the contract-compliant behavior; if near-CPU token parity is required, a new
  contract-compatible integer/quantized-activation backend path would be a
  separate design change, not a mapping fix.
* Commands: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, and `cargo test --release -- --nocapture
  --test-threads=1` in `integrations/ounpu-android` all passed; `inference-core`
  was not modified in X8b so its test suite was not rerun in this step.
  Device/Vulkan execution remains **NOT TESTED**.

## X8c result

Date: 2026-12-19. Scope: host test correction for X8/X8b; no device/Vulkan
execution. The old X8 free-running metric (`0/32` matched, max logit
difference `4.598250580e1` at step 24) is retained in the history above but
marked **INVALID METRIC**: it used special token ids `[1,2,3,5,7]` (not
natural text) and let both free-running paths consume their own tokens, so
after the first differing token the two logits belong to different contexts
and their difference does not measure activation rounding. The vacuous
`assert!(matched_tokens <= 32)` was removed with that test.

### Changes (`host_tests.rs` only; plus tokenizer dev-dependency)

* `integrations/ounpu-android/Cargo.toml:36` and `Cargo.lock` add the
  workspace `tokenizer` crate as a dev-dependency so the tests tokenize
  natural text with the GGUF tokenizer (`Tokenizer::from_gguf`).
* `smollm2_q8_0_natural_prompts_teacher_forced_vs_cpu_and_oracle`
  (`integrations/ounpu-android/src/host_tests.rs:1028-1065`) runs three
  natural-text prompts tokenized from the GGUF tokenizer:
  * `"The capital of France is"` (6 prompt tokens),
  * `"Once upon a time"` (5 prompt tokens),
  * a 60-token paragraph:
    `"Large language models are trained on vast amounts of text collected
    from books, articles, and web pages. When a model generates a response,
    it reads the prompt one token at a time and predicts the next token from
    the context it has already seen. This process repeats until a stop token
    is produced."` (60 prompt tokens, `host_tests.rs:1038-1046`).
* `run_teacher_forced_prompt` (`host_tests.rs:843-1022`) precomputes the
  plain CPU (`backend_scalar::Scalar`) greedy continuation, then prefills
  both the OUNPU adapter and the independent f32-activation CPU oracle
  (`F32ActivationQ8Cpu`, `host_tests.rs:1306-1366`) and feeds BOTH the same
  32-token CPU sequence. At every step it prints and computes
  `max_abs_logit_diff` (`host_tests.rs:806-812`), top-1 agreement,
  `margin_cpu` and `margin_accel` (`top2_stats`, `host_tests.rs:794-817`),
  KL(CPU || adapter) and NLL difference for the CPU token (`log_softmax`,
  `host_tests.rs:819-831`), and both paths' differences from the
  f32-activation oracle. It also reports the free-running prefix up to the
  first divergence, explicitly labelled `(free-running vs teacher-forced)`
  in the summary (`host_tests.rs:983-1003`).
* Assertions that can fail (`host_tests.rs:926-981,1024-1065`):
  * every top-1 disagreement has `margin_cpu <= 2 * max_abs_logit_diff`
    (with a tiny f64 rounding guard of `1e-12*(1+margin)`), the necessary
    perturbation inequality for a bounded logit change; both observed
    disagreements satisfy it (`step=11` margin `2.637863159e-2 <=
    8.742809296e-1`; `step=18` margin `1.410102844e-1 <= 1.490834236e0`);
  * zero fallbacks (`fallback_counts().total() == 0`,
    `schedule_stats().fallback_nodes == 0`, `placed_nodes ==
    executed_nodes`, `matmul_ops_per_backend[0] == 0`,
    `backend_id == Some(1)`);
  * adapter vs f32-activation oracle per-step logit difference is at most
    `ADAPTER_F32_ORACLE_STEP_BOUND = 1.43e-4`
    (`host_tests.rs:1024`), a measured regression envelope rounded up from
    the observed max `1.420974731e-4` (below), **not** an accuracy threshold
    for plain-CPU teacher-forced top-1 agreement.
* `smollm2_q8_0_detach_memory_and_failure_rollback`
  (`host_tests.rs:1067-1215`) keeps the X8 plan/ledger, provenance, detach
  to baseline, zero-fallback and typed `NumericalRefusal` rollback checks
  separately from the natural-prompt comparison.

### Results (HOST TESTED, PASS)

Command: `cd integrations/ounpu-android && cargo test --release -- --nocapture --test-threads=1`
result: **7 passed, 0 failed** (natural-prompt test 18.43s); `cargo fmt --all
-- --check` and `cargo clippy --workspace --all-targets -- -D warnings` passed.
No `inference-core` source changed in X8c.

Teacher-forced natural-text summary (CPU teacher tokens, 32 steps each):

| Prompt (tokens) | Top-1 agreement | Disagreements | Max per-step `|logit diff|` | Max KL(CPU∥adapter) | Max `|NLL diff|` | Adapter vs f32 oracle max / mean | CPU vs f32 oracle max / mean | Nearer to f32 oracle | Free-running prefix matched |
|---|---|---|---|---|---|---|---|---|---|
| The capital of France is (6) | 31/32 | 1 (step 11) | `1.681619048` | `1.102073185e-2` | `1.586690408e-1` | `1.420974731e-4` / `5.336757749e-5` | `1.681666493` / `6.131322011e-1` | OUNPU adapter | 11/32; first divergence step 11 CPU token `1796` vs adapter `3575` |
| Once upon a time (5) | 31/32 | 1 (step 18) | `1.067119122` | `8.304638732e-3` | `1.822595965e-1` | `8.487701416e-5` / `5.263090134e-5` | `1.067114830` / `6.870679697e-1` | OUNPU adapter | 18/32; first divergence step 18 CPU token `6780` vs adapter `701` |
| 60-token paragraph (60) | 32/32 | 0 | `9.754133224e-1` | `7.428732073e-3` | `2.108057347e-1` | `6.866455078e-5` / `4.189833999e-5` | `9.754333496e-1` / `5.316468030e-1` | OUNPU adapter | 32/32; no divergence (`first_divergence=None`) |

Aggregate: **94/96 teacher-forced top-1 agreements** (2 disagreements out of
96), max adapter-vs-f32-oracle step difference `1.420974731e-4`. The two
disagreement margins and KL/NLL values are:
* `"The capital of France is"` step 11: CPU top-1 `1796`, adapter top-1
  `3575`, `margin_cpu=2.637863159e-2`, `margin_accel=1.702957153e-1`,
  `max_abs_logit_diff=4.371404648e-1`, `twice_diff=8.742809296e-1`,
  `kl_cpu_to_accel=3.844993707e-3`, `nll_diff_accel_minus_cpu=1.216250020e-1`.
* `"Once upon a time"` step 18: CPU top-1 `6780`, adapter top-1 `701`,
  `margin_cpu=1.410102844e-1`, `margin_accel=7.701492310e-2`,
  `max_abs_logit_diff=7.454171181e-1`, `twice_diff=1.490834236e0`,
  `kl_cpu_to_accel=5.674398300e-3`, `nll_diff_accel_minus_cpu=8.315541944e-2`.

The per-step metric lines (every step of all three prompts) are emitted by the
test at `host_tests.rs:961-978`; the test also prints the free-running prefix
token ids and first divergence tuple at `host_tests.rs:983-1003`.

### Interpretation / no accuracy threshold invented

* Teacher-forced agreement on natural text is **94/96 top-1**; the two
  disagreements occur on steps where the plain CPU top1-top2 margin is small
  (`2.637863159e-2` and `1.410102844e-1`), well within `2*max_abs_logit_diff`
  (`8.742809296e-1` and `1.490834236e0`). Free-running divergence happens
  earlier (step 11 and step 18) because free-running greedy decoding feeds each
  path its own token after the first mismatch; those prefixes are reported
  separately and are not used as the metric.
* The f32-activation CPU oracle is nearer to the OUNPU adapter on every prompt
  (mean step `max_abs_logit_diff` ~`4.2e-5`–`5.3e-5` vs CPU's
  ~`5.3e-1`–`6.9e-1`), as expected because both implement the f32-activation
  `MatMulQ8_0F32` contract. Per X8b, the plain CPU path matches its own
  Q8_0-activation oracle to ~`1e-5`; neither path is called wrong here — they
  implement different activation contracts. No accuracy threshold is asserted
  for plain-CPU agreement; the only asserted adapter bound is the documented
  `1.43e-4` f32-oracle regression envelope plus the mathematical
  disagreement-margin condition, zero fallbacks, and the existing per-node
  `check_matmul_q8_0` tolerance test.
* Device/Vulkan execution remains **NOT TESTED**.
