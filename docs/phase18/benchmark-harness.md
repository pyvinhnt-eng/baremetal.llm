# Phase 18G — Android vs bare-metal benchmark harness

Status by evidence class:

| Runner | Script | Evidence available now | Status |
|---|---|---|---|
| host development baseline | `tools/bench-host.sh` | `host-development` | **HOST TESTED** |
| 4. baremetal.llm CPU (`--target qemu`) | `tools/bench-baremetal.sh` | `emulated` | **EMULATED** |
| 4. baremetal.llm CPU (`--target alioth`) | `tools/bench-baremetal.sh` | `physical-device` | **PENDING device window** (dry-run/plan ready) |
| 5. optimized bare-metal variants | `tools/bench-baremetal.sh --variant optimized\|scalar` | `physical-device` | **PENDING device window**; host/QEMU paths dry-run/emulated-equivalent |
| 1. Android llama.cpp CPU | `tools/bench-android-llamacpp.sh` | `physical-device` | **PENDING device window** (dry-run/validation ready) |
| 2. Android OpenUnifiedNPU CPU | `tools/bench-android-ounpu-cpu.sh` | `physical-device` | **PENDING device window** (dry-run ready) |
| 3. Android OpenUnifiedNPU accelerated | `tools/bench-android-ounpu-accelerated.sh` | `physical-device` | **PENDING device window** (dry-run ready; records `unavailable` + reason when no FastRPC node exists) |

No physical phone, adb, or fastboot command was run by this workstream. The
Android runners only issue **read-only** `adb shell` commands against files
the owner already provisioned under `/data/local/tmp`; they never push,
install, mount, format, or write device storage.

## 1. One comparable workload config

`benchmarks/workloads/smollm2-135m-q4_0.toml` describes everything a runner
needs so different engines do the same work:

* `model.file`, `model.sha256` (SmolLM2-135M Q4_0, `49c84fe2…`),
  `model.quantization = "f32,q4_0"`, `architecture = "llama"` — the runner
  verifies the model file hash (and on Android the on-device SHA-256);
* `workload.prompt_tokens` — the complete 128-token id list (frozen benchmark
  corpus, tokenized with this model's tokenizer, BOS first, repeated/truncated
  with `benchmark::prompt::build_prompt`); `prompt_sha256` is derived from the
  little-endian `u32` list;
* `context_len = 2048`, `output_tokens = 32`, `workers = 4`;
* `affinity = "platform-default"` (Android threads are OS-scheduled and
  provenance records affinity unavailable; bare-metal kernel records its
  actual main-core/pool mask);
* `load_mode = "warm"` (cold is an allowed value; compare refuses warm/cold
  mismatch);
* `warmup_runs = 1`, `measured_runs = 2` — two measured repetitions keep the
  whole run inside the fail-closed 30 s no-sensor thermal envelope on 4-core
  QEMU TCG so host and QEMU run the same config; a device window can add a
  new config with more repetitions;
* greedy sampler (`temperature=0`, `top_k=0`, `top_p=1`, `seed=0`),
  `stop_at_eos = false`, `ui_enabled = false`;
* `[preconditions]` thermal and battery preconditions (cool to touch, record
  start temperature, >= 50 % not charging or stable USB power, 10 s cooldown).

Every runner checks the produced record against the workload (model sha,
quantization, prompt token list/hash, context, generated tokens, workers,
warmup/measured runs, sampler, stop_at_eos, ui_enabled) and refuses to write
a mismatching record. Results are never overwritten unless `--force` is given.

## 2. Running each runner

All runners delegate to `tools/bench-harness.sh` and print exact commands
with `--dry-run` without touching the device.

### Hosted development baseline

```sh
tools/bench-host.sh --workload benchmarks/workloads/smollm2-135m-q4_0.toml \
  --variant cpu --out benchmarks/results/phase18-host/<file>.json
```

Builds `target/release/bmllm` if missing and runs `bmllm bench` with the
workload parameters; adds the workload block; HostDevelopment only.

### 4. baremetal.llm CPU — QEMU (EMULATED)

```sh
tools/bench-baremetal.sh --target qemu --variant cpu \
  --workload benchmarks/workloads/smollm2-135m-q4_0.toml \
  --out benchmarks/results/phase18-qemu/<file>.json
```

Wraps `tools/qemu-bench.sh` with `BMLLM_BENCH_PROMPT/GEN/CTX/WARMUP/RUNS` and
`BMLLM_QEMU_SMP=4`; the kernel `bmllm.mode=bench` runs the shared runner and
emits schema-v2 JSON. Evidence `emulated`, `boot_env=qemu-virt`; never a
hardware claim.

### 4. baremetal.llm CPU / 5. optimized variants — physical alioth (PENDING)

```sh
tools/bench-baremetal.sh --target alioth --variant cpu --dry-run
tools/bench-baremetal.sh --target alioth --variant optimized --dry-run
tools/bench-baremetal.sh --target alioth --variant scalar --dry-run
```

Dry-run prints the exact RAM-only sequence (build embedded model image with
`kernel/mkimage.sh`, package with `tools/alioth-bootimg.sh`, boot/capture with
`tools/alioth-run.sh`, extract with `tools/qemu-extract-results.py`). It does
not touch the phone. Variants:

* `cpu` — default kernel Aarch64 CPU backend; on alioth adds `bmllm.smp=on`
  (default Prime+Gold pool, 4 workers);
* `optimized` — alioth `bmllm.main=7 bmllm.pool=f0 bmllm.cpufreq=max`
  (Prime+Gold affinity + opt-in clock row; host uses the AArch64 backend;
  QEMU TCG cannot exhibit the alioth affinity difference and is labelled as
  such);
* `scalar` — scalar reference backend (`bmllm.backend=scalar` on the kernel,
  `--backend scalar` on host).

After the owner captures a serial log, the same script processes it with
`--serial-log LOG --boot-image IMG --out FILE`; extraction validates the
CRC32 frame and enriches the record with the workload block.

### 1. Android llama.cpp CPU (PENDING)

```sh
tools/bench-android-llamacpp.sh --workload benchmarks/workloads/smollm2-135m-q4_0.toml \
  --serial <PHONE_SERIAL> --device-bin /data/local/tmp/llama-bench --dry-run
```

Real run: same without `--dry-run` and with `--out FILE`; requires the model
and an adapter binary already on the device at `/data/local/tmp` (owner
provisioning, not done by this script).

### 2. Android OpenUnifiedNPU CPU (PENDING)

```sh
tools/bench-android-ounpu-cpu.sh --serial <PHONE_SERIAL> \
  --device-bin /data/local/tmp/ounpu-bench --dry-run
```

### 3. Android OpenUnifiedNPU accelerated (PENDING)

```sh
tools/bench-android-ounpu-accelerated.sh --serial <PHONE_SERIAL> \
  --device-bin /data/local/tmp/ounpu-bench --dry-run
```

Real runs probe `ls /dev/fastrpc*` (read-only). If no FastRPC node exists the
hub writes a schema-valid record with `failure = "unavailable: <reason>"`,
`runs = []`, `workload.runner = "android-ounpu-accelerated"`, and exits 0.
The harness never estimates accelerated timings.

### Device adapter protocol (`bmllm-ext-v1`)

External Android engines run through a small device-side adapter binary
linked against that engine (llama.cpp or OpenUnifiedNPU at their pinned
revisions; neither is vendored here). The harness invokes:

```
<device-bin> --model <device-path> --prompt-tokens <comma ids> --gen N --ctx N \
  --threads N --reps N --warmup N --load-mode warm --format bmllm-ext-v1 \
  [--accelerated]
```

The adapter parses the exact token-id list, runs the fixed greedy workload,
and prints to stdout:

* one `BMLLM-EXT-INFO {json}` line with required `backend`, `weight_bytes`,
  `kv_cache_bytes`, `scratch_bytes`, `cpu_features` (`neon/fp16/dotprod/i8mm/sve`
  booleans), optional `model_load_ns`, `engine_init_ns`,
  `peak_engine_alloc_bytes`, `system_available_bytes`, `device`,
  `hardware_variant`, `firmware`, `build_id`, `compiler`, `target_features`;
* exactly `measured_runs` `BMLLM-EXT-RUN {json}` lines with `prefill_ns`,
  `ttft_ns`, `token_latencies_ns` (length `generated.len() - 1`),
  `generated` (the generated token ids, for parity), optional temperature/CPU
  fields;
* one `BMLLM-EXT-END {json}` line (`{"ok":true}` or `{"ok":false,"error":...}`).

The harness verifies the on-device model SHA-256, the adapter binary SHA-256,
the prompt-token/goal counts and token-latency length, reads read-only device
facts (`getprop`, `/proc/loadavg`, `dumpsys battery`, cpufreq topology),
builds the schema-v2 record with full provenance, and validates it.

## 3. Schema extension and validation

The schema remains **v2** (additive change; old records without the block
still load). `BenchRecord` gains an optional top-level `workload` object:

```
"workload":{"name":...,"runner":...,"variant":...,"affinity":...,
            "load_mode":"warm","thermal_precondition":...,"battery_precondition":...}
```

`crates/benchmark/src/validate.rs` implements a `no_std` JSON parser plus
schema validation (`benchmark::validate::validate_json`), checking required
fields/types, hashes, config ranges (`context_len >= prompt_tokens +
output_tokens`), run shapes, provenance presence for v2, and workload values.
`crates/benchmark/tests/schema_validation.rs` covers every runner record
variant (host, bare-metal, Android llama.cpp/OpenUnifiedNPU, optimized
variants, unavailable accelerated record) and rejects malformed records.

`tools/benchcmp --validate FILE...` parses records via the compare-tool
parser and exits non-zero on invalid input; runner scripts can be validated
offline. Both committed real results validate:

```
valid: benchmarks/results/phase18-host/host-bmllm-smollm2-135m-q4_0-w4.json
valid: benchmarks/results/phase18-qemu/baremetal-llm-cpu-smollm2-135m-q4_0-w4.json
```

## 4. Compare tool refusals

`tools/benchcmp` groups by `(model_sha256, quantization, prompt_sha256,
output_tokens, workers, context_len)` and refuses comparison (strict and
historical modes) when any of these differ, including explicit reasons:
`model_sha256 differs`, `quantization differs`, `prompt token IDs differ`,
`prompt token count differs`, `context length differs`, `generation length
differs`. It additionally now refuses `workload` mismatches when both records
carry a workload block (`workload name differs`, `workload affinity differs`,
`cold/warm load mode differs`, `thermal precondition differs`, `battery
precondition differs`). `tools/benchcmp/tests/workload.rs` proves each refusal
in both modes; `schema-v1` records without the block remain comparable where
their frozen fields match.

## 5. Energy / power policy

`energy_method` is `not-measured`, `energy_joules` is `null`, and no power
number is fabricated. Battery temperature/level from `dumpsys battery` and
per-run adapter samples are supplementary telemetry only; a reliable external
meter or validated battery counter source is **PENDING** a device window.
Battery/thermal preconditions are recorded in `workload` for reproducibility.

## 6. Real results produced in this workstream

* **HOST TESTED** — `benchmarks/results/phase18-host/host-bmllm-smollm2-135m-q4_0-w4.json`
  from `tools/bench-host.sh` (smollm2-135m-q4_0, 128 prompt tokens, 32
  generated, ctx 2048, 4 workers, 1 warm-up + 2 measured, host-development).
* **EMULATED** — `benchmarks/results/phase18-qemu/baremetal-llm-cpu-smollm2-135m-q4_0-w4.json`
  from `tools/bench-baremetal.sh --target qemu` (same workload, qemu-virt
  TCG, `-smp 4`, evidence emulated; token-for-token parity is checked across
  measured runs, and the numbers are never reported as hardware speed).

## 7. PENDING device window

* Android llama.cpp CPU real runs (device adapter binary + model on phone).
* Android OpenUnifiedNPU CPU and accelerated real runs; availability probe on
  the actual phone; accelerated `unavailable` record if no FastRPC node.
* Physical alioth baremetal.llm CPU and optimized variant runs (RAM-only boot
  with captured serial log), including real thermal/frequency observations.
* Reliable energy/power measurement (external meter or validated source).
* Re-collect a higher-repetition workload config on device (e.g. 5 measured
  reps) if the owner wants tighter statistics beyond the shared 2-rep
  QEMU-compatible config.
