# Phase 18F — inference profiling

Status: **HOST TESTED** (telemetry model + host overhead harness), **EMULATED**
(QEMU console profile line and QEMU overhead), **PENDING** (physical alioth
profiling and overhead). Nothing in this document is a hardware performance
claim.

## 1. Profiling model (`crates/telemetry/src/profiler.rs`)

`Profiler` is a `no_std`, allocation-free, compile-time **and** runtime
toggleable profiler. Its output is a plain `Copy` data struct,
`telemetry::ProfileSnapshot`, plus a deterministic JSON writer
(`telemetry::write_profile_json`). The TUI can display the snapshot directly;
this workstream did not touch `crates/tui` or `kernel/src/tui_mode.rs`.

* **Compile-time flag:** crate feature `profiling` (default on). Built with
  `--no-default-features`, `Profiler::compiled_in()` is `false` and every
  method is an empty inline no-op returning an empty snapshot.
* **Runtime switch:** `Profiler::new(enabled)` / `set_enabled(false)`.
  Disabled hot-path calls only test a bool; callers that consult
  `Profiler::is_enabled()` before reading the clock do no timing work.
* **No allocation on the hot path:** per-layer aggregates live in fixed arrays
  `layer_ns: [u64; 64]` and `layer_calls: [u32; 64]`
  (`MAX_PROFILED_LAYERS = 64`). Layer indices `>= 64` are ignored safely
  (no panic, no allocation). All counters are saturating.
* **Honest values:** every field is `None`/`null` unless measured; throughputs
  derived from a zero-nanosecond span or zero count are `None`, never
  infinite or invented.

Recorded fields:

| Field | Meaning |
|---|---|
| `enabled`, `compiled_in` | runtime switch state and compile-time feature state |
| `boot_ns` | platform timer value at mode entry (time since reset/boot epoch) |
| `fs_mount_ns` | model source acquisition/mount duration when a filesystem-backed model is used |
| `model_discovery_ns` | model source selection duration |
| `model_load_ns`, `model_load_bytes`, `storage_bytes_per_s` | model load duration, bytes, and storage read throughput (only when storage was read; `null` for embedded models) |
| `tokenization_ns`, `tokenization_tokens` | prompt/corpus tokenization |
| `prefill_ns`, `prefill_tokens`, `prompt_tok_s` | prompt processing |
| `ttft_ns`, `ttft_ms` | time to first token (last recorded repetition) |
| `decode_ns`, `decode_tokens`, `decode_tok_s` | decode throughput |
| `layer_ns[]`, `layer_calls[]` | aggregated execution time and call count per transformer layer index |
| `peak_heap_bytes` | `CountingAlloc::peak_bytes()` |
| `kv_cache_bytes`, `kv_cache_used_tokens`, `kv_cache_capacity_tokens`, `kv_cache_used_permille` | KV-cache footprint and usage |
| `alloc_failures` | failed allocator calls counted by `CountingAlloc` (new additive counter) |

### Per-layer timing without changing inference-core

`inference-core` was **not modified**; its existing `StepHook::between_layers`
callback is reused. `telemetry::LayerTimer` records the interval between
consecutive `between_layers` calls and attributes it to the previously entered
layer; the kernel calls `finish()` at the end of each prefill/decode call so
the last layer bucket is closed (it includes the final norm/output projection
tail). In `bench` mode the shared runner owns the hook loop, so the last layer
bucket includes the token sampling/loop tail before the next hook call. Token
output and parity are unchanged (`tools/qemu-infer.sh` PASS).

## 2. Kernel / console output

`kernel/src/{infer,bench_mode,chat_mode}.rs` create a `Profiler` from
`bmllm.profile=` (`0|off|false` disables; default enabled when the feature is
compiled in), wrap the existing thermal guard in a `ProfileGuard` that
implements `StepHook` and forwards to the guard, and time model selection,
load, tokenization, prefill, decode, KV usage, peak heap and allocator
failures. `kernel/src/main.rs` was left unchanged (no hook was needed: the
platform timer is read at mode entry).

At the end of a completed run the kernel prints one machine-readable line in
the existing `BMLLM:` style:

```
BMLLM: PROFILE mode=infer label="Emulated (QEMU TCG) — not a hardware measurement" {"enabled":true,"compiled_in":true,"boot_ns":...}
```

Emission on error/stop paths is partial, not universal: `infer::run` emits on
no-model, model-load failure, prefill/decode error, thermal stop and success;
`chat_mode::run` emits on no-model and at the end of every chat turn (loop
errors continue to the turn end); `bench_mode::run` emits on no-model, corpus
tokenize failure and at the end of the benchmark record (including runner
failure). Early setup failures after the profiler is created return without
`emit_profile` - for example GGUF/config/tokenizer/model/session creation
errors, prompt encode/empty prompt, generated-buffer reserve failure, thermal
admission refusal, zero-token corpus, architecture metadata errors and an
unknown `bmllm.backend` in `bench_mode` (in `chat_mode` early GGUF/config/
tokenizer/model/session failures also return without emitting).

Fields are emitted in fixed order with `null` for unmeasured values. Labels
come from `bench_mode::timing_label` (`Emulated (QEMU TCG) — not a hardware
measurement`, `Physical bare metal ...`, `Host development ...`).

Notes on timestamps:

* `boot_ns` is the platform timer value at mode entry (QEMU/alioth generic
  counter since reset; includes boot-loader/platform bring-up before the mode).
* For disk-backed models (`bmllm.model=...`), `model_store::select` owns the
  FAT32 mount, read and integrity verification. The kernel times the entire
  selection and records it as both `fs_mount_ns` (acquisition/mount window)
  and `model_discovery_ns`, plus `storage_bytes_per_s = model_bytes /
  select_ns`; `model_load_ns` covers selection through `Model::load`.
* For embedded models `fs_mount_ns` and `storage_bytes_per_s` are `null`;
  `model_discovery_ns` is the embedded lookup and `model_load_ns` covers
  parse/load.

### QEMU verification (EMULATED)

* `tools/qemu-infer.sh` — PASS: smp4 == smp1 == llama.cpp reference vectors
  (64 tokens) with the profile line emitted; e.g. the `stories15M-q4_0` run
  reports `prefill_tok_s=293.31`, `decode_tok_s=236.12`, `ttft_ms=17.386`,
  6 layer buckets, `kv_cache_used_permille=531`, `alloc_failures=0`.
* `tools/qemu-bench.sh` (after workload/repetition changes) — PASS with
  `BMLLM: PROFILE mode=bench ...` in the serial log.
* `tools/qemu-disk-model.sh` (disk-backed SmolLM2 Q4_0, EMULATED) — the
  profile line records `fs_mount_ns` and `model_discovery_ns` for the
  mount/read/verify selection window and derives `storage_bytes_per_s` from
  the model bytes (example: 77,570,592 bytes over ~7.08 s of TCG-emulated
  storage work -> ~10.96 MB/s; EMULATED, not a hardware throughput number).

These numbers are **EMULATED**, not hardware measurements.

## 3. Overhead: disabled vs enabled

Reproduce with:

```sh
tools/bench-profile.sh --rounds 4
```

The script alternates run order every round (`compiled-out,off,on` then
`on,off,compiled-out`, ...) to cancel ordering drift and writes
`benchmarks/results/phase18-profiling/overhead.json` (raw per-repetition
timings included). Host uses `crates/telemetry/examples/profile_overhead.rs`
with the same fixed greedy workload for all three configurations: SmolLM2-135M
Q4_0, 128 prompt tokens, 32 generated tokens, context 2048, single-threaded
inline pool (the example stays dependency-free so `--no-default-features`
really compiles the profiler out), 5 measured reps + 1 warm-up per invocation,
4 rounds (20 measured samples per configuration). QEMU uses
`bmllm.mode=infer` (stories15M Q4_0, `-smp 4`, 64 generated tokens), 4 rounds,
profile off vs on via `bmllm.profile=0/1`.

### Host (HOST TESTED; development host only, never a hardware claim)

Medians over 20 measured repetitions (all rounds):

| Configuration | prefill median (ms) | decode median (ms) | overhead vs runtime off (prefill / decode) |
|---|---:|---:|---:|
| compiled-out (`--no-default-features`) | 140.521 | 88.188 | +0.930% / +0.006% |
| compiled-in, runtime off | 139.226 | 88.182 | — |
| compiled-in, runtime on | 140.457 | 88.523 | +0.884% / +0.387% |

Runtime recording adds well under 1% in this sample (sub-millisecond absolute
on a ~140 ms prefill / ~88 ms 31-token decode); the compiled-out vs off
difference is measurement noise. The runtime-disabled hook only tests a bool
per layer; compiled-out removes the branch entirely.

### QEMU (EMULATED; never a hardware claim)

Medians over 4 runs (alternating order):

| Configuration | prefill median (ms) | decode median (ms) | overhead vs off |
|---|---:|---:|---:|
| `bmllm.profile=0` | 16.730 | 280.557 | — |
| `bmllm.profile=1` | 16.414 | 272.975 | -1.889% / -2.702% |

QEMU TCG timing variance is larger than the profiler's hook cost; the
negative sign means the enabled median was slightly faster in this sample and
is not a speedup claim. The overhead is within emulator noise.

## 4. Tests and limits

* `cargo test -p telemetry` — profiler unit tests: disabled no-ops, all field
  recordings and derived rates, zero-span/zero-capacity no-invent rules,
  saturating fixed-size layer aggregation, runtime toggle/reset, layer timer
  attribution, deterministic JSON.
* `cargo test -p telemetry --no-default-features` — compile-time disabled
  path compiles and records nothing.
* `cargo test -p benchmark` — allocator failure counter.
* Physical alioth profiling/overhead is **PENDING** a device window; QEMU
  results are EMULATED and must not be reported as hardware performance.
