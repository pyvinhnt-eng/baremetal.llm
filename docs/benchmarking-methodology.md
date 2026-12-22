# Benchmarking methodology

Owner: Agent F. Applies to the shared `benchmark` crate, hosted `bmllm bench`,
Android and bare-metal editions, and `tools/benchcmp`.

## 1. Goals and honesty rules

- Android and bare metal link the same `inference-core`/`backends/*` code with
  the same release profile and run the same pre-tokenized prompt and sampler
  settings, so differences are attributable to platform/backend/thermal
  effects rather than different work.
- Every record carries `EvidenceLevel`: `host-development` < `emulated`
  (QEMU) < `physical-device`. QEMU and host results are functional/development
  evidence only. They are never reported as hardware performance, and
  `benchcmp` labels them `NOT hardware` and refuses to use them for speedup or
  latency-reduction claims.
- Unknown values are `null` in JSON and `N/A` in reports. Nothing is
  estimated, back-filled or rounded into existence.
- Synthetic test fixtures (`tools/benchcmp/tests/fixtures/synthetic_*.json`)
  are named and labelled synthetic and are never stored under
  `benchmarks/results/`.

## 2. Work definition

Standard matrix: `benchmarks/matrix.toml` — workers `{1,2,4,8}`, prompt
tokens `{32,128,512,1024}`, output tokens `{32,128,256}`, `measured_runs >= 5`,
`warmup_runs >= 1`, greedy sampler (`temperature=0`, `top_k=0`, `top_p=1`,
`seed=0`), fixed work (`stop_at_eos=false`, `ui_enabled=false`).

Prompt construction: tokenize the fixed corpus
`benchmarks/prompts/benchmark_corpus.txt` **without** BOS, then repeat the
resulting token cycle and truncate to the requested prompt-token count; if the
tokenizer adds BOS, place the BOS id first and fill the remaining slots from
the cycle (`benchmark::prompt::build_prompt`). The complete token id list is
stored in `config.prompt_tokens`; `prompt_sha256` is SHA-256 over the
little-endian `u32` encoding of that list. This makes the prompt identical
across Android and bare metal even if a platform receives only token ids.

Model identity: `model_sha256` is SHA-256 over the complete GGUF bytes.
Hosted uses a streaming `Sha256::update` pass over the file; bare metal/host
can hash the embedded bytes with the same function. `quantization` is derived
from the GGUF tensor element types (sorted lower-case names, comma-joined for
mixed quantization).

## 3. Repetition and timing

Runner (`crates/benchmark/src/runner.rs`):

1. For each repetition: reset allocator peak if provided, create a fresh
   `Session` with `context_len`, measure `Session::new` for the first
   repetition (`engine_init_ns`), then run.
2. `t0 = clock.now_ns()`, `prefill(&prompt_tokens, backend, pool, hook)`.
   `prefill_ns = now - t0`.
3. Sample the first token; `ttft_ns = now - t0` (prefill + first sample).
   If `output_tokens == 0`, `ttft_ns = prefill_ns`.
4. Emit generated tokens. For each subsequent token:
   `d0 = now`, `decode(prev_token, ...)`, `sample`, latency
   `= now - d0`. These per-token decode latencies are stored in
   `token_latencies_ns` (normally `generated.len() - 1` entries). Sampling
   uses a fresh deterministic `Sampler` per repetition.
5. Thermal sensor (`ThermalSensor::read_millicelsius`) and the frequency
   source's `current_khz(0)` are sampled before prefill and after the run when
   available; otherwise `null`. The runner queries core 0; alioth currently
   passes no frequency source (records `null`) and `EpssFreq` reports a
   requested LUT rate, not a measured clock (F16-11).
6. Warm-up repetitions run first and are discarded; only measured runs enter
   `runs`. With `stop_at_eos=false`, EOS is ignored and exactly
   `output_tokens` tokens are generated (fixed work). With `stop_at_eos=true`
   and an EOS id supplied via `run_with_eos`, generation stops before pushing
   the EOS token, as `bmllm run` does.
7. If the `StepHook` returns `false`, `Session` returns
   `InferenceError::Cancelled`; the runner discards that incomplete repetition
   and returns `Ok` with `cancelled = true` plus completed measured runs.
   `build_record` sets `failure = "cancelled"`. Other errors propagate as
   `Err`.
8. `peak_engine_alloc_bytes` is the maximum of `RunEnv::alloc_peak()` sampled
   after each repetition (and after cancellation). Hosted wires
   `benchmark::alloc_counter::CountingAlloc<System>` and reports peak live
   bytes above the baseline captured after `reset_peak()` immediately before
   each repetition; model/tokenizer memory resident at that point is
   excluded. Cold/absent values are `null`.

## 4. Summary statistics (`crates/benchmark/src/stats.rs`)

`no_std`, no libm: `sqrt_f64` uses exponent halving plus Newton iteration and
is unit-tested against `f64::sqrt` over several magnitude ranges.

For a sample vector of `n` values:
- **median** — middle value, or mean of the two middle values when `n` is
  even.
- **p95** — nearest-rank: element at 1-based rank `ceil(0.95 * n)`, clamped
  to `[1, n]`.
- **MAD** — median of `|x_i - median|` (unscaled).
- **mean** — arithmetic mean.
- **stddev** — sample standard deviation with Bessel's correction (`n - 1`);
  `0` for `n < 2`.
- **95% CI** — `mean ± t(0.975, df = n - 1) * s / sqrt(n)`. The two-sided
  95% Student-t critical values are tabulated for `df = 1..=120` (standard
  values rounded to 4 decimal places, e.g. `df = 31 → 2.0395`,
  `df = 60 → 2.0003`, `df = 120 → 1.9799`); `df > 120` uses the normal
  approximation `1.96`. No CI for `n < 2`.

These are descriptive statistics for small repeated measurements; they do
not correct for thermal drift, scheduler noise or frequency changes. Report
raw runs alongside summaries.

## 5. Recorded measurements and provenance (schema v2)

`bmllm bench` (`platform/hosted/src/bench.rs`) records `boot_env` from
`platform_info()` (`macos-hosted`/`linux-hosted`), `EvidenceLevel::
HostDevelopment`, build metadata from `crates/benchmark/build.rs`, compile-time
target features from `cfg!(target_feature=...)`, runtime CPU features,
streaming model hash, and prompt token list + hash. It sets `thermal`/`freq`
to `None` (hosted has no validated sensors) and `energy_method =
not-measured`; those fields are `null`/`N/A`.

Phase 16 B adds schema v2 (`docs/benchmark-schema.md`,
`crates/benchmark/src/provenance.rs`):
a `provenance` block marks each required fact `Measured(value)` or
`Unavailable(reason)` — git revision, source-tree hash and dirty flag, build
profile/features/target, rustc version, model/prompt hashes, binary or
boot-image hash, campaign ID, CPU topology, worker affinity, frequency/thermal
observations and evidence class. Hosted, Android, kernel bench and the QEMU
extractor fill what they can measure; missing facts stay explicitly
unavailable. Existing schema-v1 files under `benchmarks/results/` still load
with every provenance field unavailable. Hosted measurements verify the
instrumentation and exercise the runner but are **not** hardware results.

The 2026-12-20 JSON records under `benchmarks/results/phase22-device/` were
produced on the physical phone but carry `host-development` because of a
classification bug in the hosted `bmllm bench` path and `phase22.py` that is
now fixed. The raw files are intentionally unchanged; see
[`benchmarks/results/phase22-device/EVIDENCE-ERRATA.md`](../benchmarks/results/phase22-device/EVIDENCE-ERRATA.md)
for the correction of record and its effect on `benchcmp`.

## 6. Comparison (`tools/benchcmp`)

Inputs: schema-v1 or schema-v2 JSON files (files or directories of `*.json`).
Records with `failure != null` are skipped or explicitly withheld. Behaviour
is defined in `tools/benchcmp/src/{record,metrics,render}.rs` and tested in
`tools/benchcmp/tests/`.

**Strict mode (default):** benchcmp refuses (printing reasons) any group or
pair whose revision/build identity, device, campaign, backend/settings,
model/prompt hashes, quantization or evidence differ, and refuses to pool
records that lack measured identity facts. Within a compatible group it still
compares only pairs of `physical-device` records: `android-hosted` versus
`physical-bare-metal`. Token divergence across measured runs is detected and
shown at the top of the report; any divergence withholds every speedup and
latency-reduction ratio (`refused: generated-token divergence`). Incomplete
or cancelled runs are also withheld.

**`--historical`:** explicitly permits cross-revision optimisation
comparisons within otherwise compatible records and labels every output as
`HISTORICAL`; it still refuses device, model, prompt and model-settings
mismatches. It exists for the dated pre-schema-v2 record sets and is not a
substitute for matched campaign comparisons.

Per platform (android / bare metal / other):
- `prefill_tok_s` per run = `prompt_tokens.len() * 1e9 / prefill_ns`;
  aggregate = median across runs.
- `decode_tok_s` per run = `decode_steps * 1e9 / sum(token_latencies_ns)`
  (runs with no decode steps contribute `n/a (not measured)`); aggregate
  median.
- TTFT and per-token decode latency report median, IQR, population standard
  deviation, CV and nearest-rank p90/p95/p99; sustained decode and sustained
  end-to-end throughput are reported too. Absent metrics render as
  `n/a (not measured)`, never inferred.
- `engine_memory_bytes` = per-record checked sum `weight_bytes +
  kv_cache_bytes + scratch_bytes`, median across records; peak allocator
  bytes are reported separately (median when present).

Comparison (only when both sides are `physical-device`, the group is not
refused, and tokens do not diverge):
- `speedup_decode = bare_metal_decode_tok_s / android_decode_tok_s`
  (and similarly for prefill).
- `latency_reduction = (android - bare_metal) / android` for median TTFT and
  median per-token decode latency. Negative values mean bare metal was slower.
- Primary hardware parity compares `generated` token ids across measured
  runs of the paired Android and bare-metal records; reports `match`, or
  `diverge` with the 0-based first divergence index. When no physical-device
  pair exists, the report states **`not yet measured — physical device
  required`** with `N/A` in every field; nothing is estimated.
- Cross-platform functional parity (separate from performance) compares
  generated token ids across non-failed records sharing model/quant/prompt/
  generation/sampler/`stop_at_eos`, regardless of evidence level/device/
  workers/context/backend. Matching greedy tokens is determinism evidence
  only and never a hardware performance claim.

Outputs: `results.csv`, `primary-comparison.csv`, `report.md`, `parity.md`,
and five SVG charts: `prefill.svg`, `decode.svg`, `ttft.svg`, `memory.svg`
(weights + KV + scratch, MiB) and `sustained.svg` (per-token decode latency
over decode-step index). Host/QEMU records are excluded from hardware charts
and labelled `NOT hardware` in the report; their metrics remain in the group
tables/CSV columns. The committed `benchmarks/results/compare-2026-12-16-fair*/`
reports predate strict mode and are historical.

## 7. Provenance and limits

- SHA-256 is an independent `no_std` implementation of FIPS 180-4 (public
  standard; test vectors in `crates/benchmark/src/sha256.rs`). No third-party
  source was copied.
- Square root policy (audit H-N3/H-A5): `crates/benchmark` keeps exactly one
  `f64` sqrt (`benchmark::stats::sqrt_f64`). `backend_scalar::sqrtf` is an
  `f32` inference kernel helper, so it is not shared: statistics need `f64`
  precision and exponent range for squared nanosecond samples and confidence
  intervals, and the platform-independent benchmark crate must not depend on a
  specific compute backend.
- `tools/benchcmp` uses `serde_json` (MIT/Apache-2.0) for parsing; its SVG
  writer is our own.
- Unverified on physical hardware by Agent F: Android edition execution,
  bare-metal execution and real thermal/frequency/energy capture are owned by
  other agents/platforms. Hosted instrumentation is verified on
  `HostDevelopment` only.
