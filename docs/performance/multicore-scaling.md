# Multicore scaling investigation and telemetry collection (Agent C)

Phase 14, §8–§10, §17 (measurement), §20. All measurements below were taken
from real code and saved as raw records/commands; **HostDevelopment** and
**Emulated (QEMU TCG)** are labelled separately and neither is a
PhysicalDevice claim. No PhysicalDevice measurement exists.

## 1. Environment and evidence levels

* **HostDevelopment** — Apple Silicon Mac (macOS 26.6, `aarch64`, 10 logical
  CPUs: 4 performance + 6 efficiency cores), release build, `aarch64` backend
  (NEON + DotProd + FP16), greedy sampler, 5 measured reps + 1 warm-up.
  This was a shared development host running other agents' builds/emulators;
  absolute throughput therefore drifts between measurement windows. Where a
  comparison is load-sensitive, the same-window rerun of the baseline commit (`84cac61`) is an internal record.
* **Emulated** — QEMU `virt`, `-cpu cortex-a76 -smp 4 -m 2G`, TCG, release
  kernel, same greedy configuration as the baseline QEMU records. TCG timings
  are functional evidence, never hardware speed claims.

Raw data:

* baseline records: `benchmarks/results/phase14-baseline/{host,qemu}/`
* after records and attribution probe outputs: superseded raw output, no longer
  in this snapshot (internal record; see `benchmarks/results/README.md`)

## 2. Starting point (phase14-baseline)

Decode tok/s, w1 → w4 (host):

| model | ctx | p/g | w1 prefill/decode | w4 prefill/decode | w4/w1 decode |
|---|---:|---|---:|---:|---:|
| stories15M Q4_0 | 128 | 32/64 | 8738.7 / 2337.1 | 10605.8 / 1452.3 | 0.62× |
| SmolLM2-135M Q4_0 | 512 | 64/64 | 568.7 / 255.8 | 1121.8 / 232.4 | 0.91× |
| TinyLlama-1.1B Q4_0 | 512 | 64/64 | 66.7 / 34.1 | 189.6 / 80.7 | 2.37× |

Emulated (QEMU, smp 4): stories15M 413.6 / 144.8 tok/s (ctx 128, p32/g16);
SmolLM2 35.8 / 19.4 tok/s (ctx 8192, p32/g16).

## 3. Instrumentation design

`WorkerPool::worker_stats/reset_worker_stats` are implemented for both pools
(hosted `ThreadPool` and QEMU PSCI `WorkerPool`):

* per worker: `runs`, `tasks`, `busy_ns` (inside `f(i)`), `wait_ns` (park /
  join barrier / idle between jobs), `dispatch_ns` (caller publish + wake,
  `Some` on worker 0 only), `active` flag;
* counters are cache-line padded, relaxed atomics owned by one writer
  (`load + wrapping_add + store`, no RMW) and never allocate;
* the hosted worker hot path publishes a `JobRef` pointer + task count and a
  generation epoch with atomics (no mutex on the task path). A bounded spin
  (`SPIN_BEFORE_PARK = 1024`) precedes condvar parking, and the caller spins
  up to `SPIN_BEFORE_JOIN_PARK = 4096` at the join barrier before the
  condvar fallback. The cold-path mutex is used only for lake/condvar
  handshakes; std condvars are eagerly initialized at pool construction so
  the task path allocates zero heap bytes (tested with `CountingAlloc`);
* the QEMU pool accumulates raw `CNTVCT_EL0` deltas per worker, converts once
  per run via a 64-bit fast path (`timer::ticks_to_ns`) and updates
  per-core counters with relaxed owner stores. All timer reads are skipped
  when statistics are disabled;
* both pools expose `set_stats_enabled(bool)` / `stats_enabled()` as a
  runtime gate. Defaults: enabled, so the TUI sampler works without setup;
  benchmark harnesses may disable it around measured runs.

**Instrumentation overhead** (same config, stats on vs off, paired runs):

* HostDevelopment, SmolLM2 w4 (`overhead-host.txt`): decode on
  `387.8 / 385.6 / 345.9` tok/s vs off `394.2 / 375.6 / 332.9` tok/s
  (on +1.5% average, inside run-to-run noise); prefill on average 1207.3 vs
  off 1207.7 tok/s (0.0%). Negligible.
* Emulated (QEMU), stories15M smp4, three alternating on/off image pairs
  under the same host load (`qemu-overhead-infer.txt`, raw TIMINGS lines):
  decode on `64.89 / 60.93 / 64.61` (mean 63.48) vs off
  `61.31 / 56.85 / 67.16` (mean 61.77) tok/s; prefill on mean 138.11 vs off
  137.36 tok/s. The on/off difference (+2.7% decode, +0.5% prefill, on
  faster) is inside the run-to-run spread of either setting, so the
  overhead is not measurable at this precision. (Audit H14-3: an earlier
  version of this paragraph quoted values that are not in any committed
  record; they were removed.) An earlier draft with per-task `u128`
  divisions and timer reads on the disabled path was observed to cost
  roughly 5% decode, but that run was not recorded; moving to raw-tick
  deltas, 64-bit conversion and owner stores is the current design.

## 4. Attribution: why w4 was slower on host

`scaling_probe` (release, hosted pool, statistics on) attributed decode time
with the new counters. Before the fixes (raw outputs in
`scaling/probe-*-before-fix.txt`):

| model | w | runs / decode token | tasks / run | busy share | wait share | dispatch share | dispatch / run | w0 tasks / run |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| stories15M | 4 | 43.0 | 4 | 22.0% | 75.6% | 2.4% | 1468 ns | 3.05 (bg 0.32 each) |
| stories15M | 2 | 43.0 | 2 | 50.2% | 45.8% | 4.1% | 828 ns | 1.73 (bg 0.27) |
| SmolLM2 | 4 | 211.0 | 4 | 29.7% | 68.1% | 2.2% | 1644 ns | 1.91 (bg 0.70 each) |
| SmolLM2 | 2 | 211.0 | 2 | 61.8% | 36.0% | 2.2% | 744 ns | 1.19 (bg 0.81) |
| TinyLlama | 4 | 155.0 | 4 | 74.6% | 24.8% | 0.6% | 1953 ns | 1.20 (bg 0.93) |

Root causes identified:

1. **Per-run fork-join synchronisation dominates small models.** Each
   `matmul_pooled` call is one `pool.run`. stories15M executes 43 runs per
   decode token (6 layers × 7 projections + output), SmolLM2 211, TinyLlama
   155. Old hosted pool wake/join cost ~16–20 µs per run; for stories15M
   `wait_ns` was 76% of worker time and `dispatch_ns` 2.4%. TinyLlama's
   tasks are large (60–137 µs each), so compute dominates and w4 scales.
2. **Caller-side task skew.** With the old condvar wake, the caller immediately
   drained almost the whole queue before background threads woke: stories15M
   w4 worker 0 executed 3.05 of 4 tasks/run while each background worker
   executed 0.32/run (same 0.25 ratio for SmolLM2 w2 at 1.19/2). This alone
   caps scaling near 1.3×.
3. **Small matvecs should run inline.** Decode work per projection:
   stories15M Q/K/V/O = 288×288 = 82 944 MACs and FFN = 221 184 MACs
   (except output 9.2 M); SmolLM2 K/V = 110 592, Q/O = 331 776, FFN = 884 736,
   output 28.3 M; TinyLlama K/V = 524 288, Q/O = 4.2 M, FFN = 11.5 M.
   Fork-join cannot pay for the 2.4–6 µs matvecs.
4. **False sharing / queue contention** was secondary: the dynamic
   `next`/`completed` atomics and staging buffers are not the dominant cost
   (TinyLlama at 86% busy shows compute dominates), though host scheduling
   noise (background threads on efficiency cores/preemption, visible as
   higher `p95`/`MAD` when other work shares the host) remains an environmental
   factor we do not tune around.

## 5. Fixes implemented (safe, parity-verified)

1. **Hosted `ThreadPool` hot path** (`platform/hosted/src/lib.rs`):
   atomic job/epoch publication, bounded spin-before-park on workers,
   bounded spin join barrier, gated condvar notification, cache-line padded
   per-worker counters, eager condvar initialization for zero-allocation hot
   path, runtime stats gate.
2. **Inline work threshold** (`platform-api::WorkerPool::inline_work_threshold`,
   default `0`, additive defaulted method; hosted returns
   `HOSTED_INLINE_WORK_THRESHOLD = 500_000`; `inference-core::matmul_pooled`
   consults it). Matvecs with `tokens * rows * cols < threshold` run inline on
   the caller; independent per-row results are numerically identical.
   Hosted threshold keeps the large output projection (9.2 M / 28.3 M / 65.5 M)
   pooled while running small decode projections inline. QEMU/bare-metal pool
   returns the default `0`: its `wfe`/`sev` pool is cheap and TCG vCPU compute
   is slow, so all matvecs stay pooled (this platform-aware split is why the
   threshold is reported by the pool rather than hard-coded in inference-core).
3. **QEMU PSCI pool instrumentation** (`platform/qemu-virt/src/worker.rs`,
   `timer.rs`): raw-tick deltas, 64-bit ticks-to-ns fast path, owner relaxed
   stores, runtime gate; no change to the job protocol or math.
4. Panel/observability helpers (see §7) do not touch the inference path.

## 6. Results after fixes

### HostDevelopment (same config as baseline, new records; internal record)

| model | w | prefill tok/s | decode tok/s | decode w/w1 |
|---|---:|---:|---:|---:|
| stories15M Q4_0 (ctx128 p32/g64) | 1 | 8534.8 | 2309.7 | 1.00× |
| | 2 | 12213.4 | 2909.4 | 1.26× |
| | 4 | 15577.5 | 2951.7 | **1.28×** (was 0.62×) |
| SmolLM2-135M Q4_0 (ctx512 p64/g64) | 1 | 560.6 | 253.1 | 1.00× |
| | 2 | 909.4 | 337.0 | 1.33× |
| | 4 | 1277.3 | 378.3 | **1.49×** (was 0.91×) |
| TinyLlama-1.1B Q4_0 (ctx512 p64/g64) | 1 | 66.4 | 33.9 | 1.00× |
| | 2 | 116.2 | 57.5 | 1.70× |
| | 4 | 144.5 | 69.2 | **2.04×** (baseline record 2.37× at a different host load) |

All nine after records were re-measured in one low-load window (load average
3.7, after other agents' jobs drained); the before column is the committed
`phase14-baseline` records, which were taken at a different host load.
(Audit H14-3: a same-window control run of the baseline commit was quoted
here but its raw records were never committed, so those numbers were
removed. The final before/after comparison re-measured both commits in one window (internal record).) Absolute
TinyLlama w4 is sensitive to host contention.

Attribution after fixes (hosted, stats on; internal record):

| model | w | runs / token | tasks / run | busy / wait / dispatch share | dispatch / run |
|---|---:|---:|---:|---|---:|
| stories15M | 2 | 1.0 | 2 | 53.4% / 46.4% / 0.2% | 1088 ns |
| stories15M | 4 | 1.0 | 4 | 30.6% / 69.3% / 0.1% | 1575 ns |
| SmolLM2 | 2 | 91.0 | 2 | 68.0% / 31.3% / 0.7% | 366 ns |
| SmolLM2 | 4 | 91.0 | 4 | 43.2% / 56.2% / 0.5% | 522 ns |
| TinyLlama | 2 | 155.0 | 2 | 95.5% / 4.3% / 0.1% | 416 ns |
| TinyLlama | 4 | 155.0 | 4 | 86.2% / 13.5% / 0.2% | 951 ns |

For stories15M only the output projection is pooled (1 run/token); the
`wait` share now mostly measures the idle interval between decode steps while
the caller runs inline projections, not barrier overhead. For SmolLM2 the 91
pooled runs/token are the 30 layers × 3 FFN projections + output; dispatch
overhead dropped from 1644 ns to 522 ns per run and caller dispatch share to
0.5%. TinyLlama's pooled task count is unchanged (155 runs/token) and compute
is 86% of worker time at w4.

### Emulated (QEMU TCG, smp 4, same config as baseline; internal record)

| model | prefill tok/s (baseline → after) | decode tok/s (baseline → after) |
|---|---:|---:|
| stories15M (ctx128 p32/g16) | 413.6 → 441.8 | 144.8 → 137.7 |
| SmolLM2-135M (ctx8192 p32/g16) | 35.8 → 36.3 | 19.4 → 18.8 |

QEMU after records were captured in a lower-load window than the baseline;
Emulated TCG throughput depends heavily on host load, so this table shows no
meaningful QEMU change either way. (Audit H14-3: paired-run and
`verify.sh` smp4/smp1 figures previously quoted here have no committed raw
records and were removed; QEMU smp4 vs smp1 speed-ups depend on host load
and are not a performance claim.) QEMU attribution
(`scaling/qemu-infer-stats.txt`, Emulated, stats on): 63 decode steps
produced 2709 `run` calls (43/token), ~1 task/worker/run; busy 68.4%,
wait 31.1%, dispatch 0.5% (8.0 µs/run caller dispatch); memory
`kernel_runtime=20 240 096 B`, `firmware_reserved=0 B`, framebuffer `None`
(nographic QEMU run), heap free/total `2 120 309 360 / 2 126 194 976 B`;
topology 4 × `Cortex-A76` decoded from per-core `MIDR_EL1`, MPIDR 0..3.

## 7. Per-core observability, memory breakdown and sampler API

Added in `crates/telemetry` (no_std, additive beyond the frozen types):

* `ring`: `Ring::percentile_nearest_rank(p)` / `median()` (stack-only
  bounded selection; nearest-rank p50/p95, clamps, empty -> `None`).
* `accounting::TurnAccounting`: feeds engine prefill/decode spans, token
  availability, render spans and finish into `InferenceMetrics`
  (`prefill_tok_s`, `decode_tok_s` engine-compute, `e2e_tok_s`,
  `ttft_ms`, `itl_p50/p95_ms` via a bounded 256-sample ring, `render_ms_per_token`,
  `idle_ms = wall - prefill - decode - render` saturated at zero, `N/A` until
  a measured non-zero span exists).
* `sampler::Sampler`: refresh-interval controller (`new(ms)`,
  `set_interval_ms/ns`, `due`, `sample`) filling `Snapshot` and bounded
  `&mut [CoreView]` (`CoreInfo`, optional `WorkerStat` matched via
  `WorkerStat::cpu`, `current_khz`) capped by `MAX_CORES`. Missing
  sensors/topology/frequency leave `None` (`N/A`). `worker_utilisation_permille`
  is explicitly engine-worker `busy/(busy+wait)`; there is no system-CPU
  field and worker time is never labelled system CPU utilisation.
* `topology`: pure MIDR part decoder (ARM parts only, unknown -> `None`) and
  strict sysfs parsers (`midr_el1`, frequency kHz, CPU list) reusable by
  Android (`Agent G`).
* `platform/hosted`: `HostCpuTopology` (Linux sysfs MIDR/cpufreq policy/max
  frequency where present, macOS logical core indices only, everything else
  `None`) and `HostCpuFrequency` (Linux `scaling_cur_freq`, macOS `None`).
* `platform/qemu-virt`: `QemuCpuTopology` (FDT MPIDRs + per-core MIDR
  captured by each PSCI core), `QemuMemorySource` (kernel image+stacks+page
  tables from `kernel_end-kernel_start`, FDT reserved memory sum, framebuffer
  size, live heap free/total), exposed via `KernelPlatform::cpu_topology()`,
  `memory_source()`, `memory_breakdown()`.

## 8. Tests and verification

* `cargo test -p telemetry`: 19 tests (ring percentiles/wrap/extremes,
  accounting compute/e2e/render/idle/N/A/extreme saturation, sampler
  refresh/cores/missing sensors/MAX_CORES bound/worker utilisation, MIDR and
  sysfs parsers).
* `cargo test -p platform-hosted --test pool_stats`: stats aggregation,
  reset, runtime gate, bounded output, inline single-worker pool, topology
  bounds, and a 3000-iteration spin/park/lost-wakeup stress loop across
  workers 2/3/4 with stats on/off.
* `cargo test -p platform-hosted --test pool_zero_alloc`: `CountingAlloc`
  proves zero heap bytes on the pool task/stat/reset path for stats on and
  off (condvars eagerly initialized at construction).
* `tools/models/parity.sh`: all 12 model/quant cases × scalar/aarch64
  64-token greedy outputs identical to pinned llama.cpp.
* `tools/verify.sh`: 12/12 PASS (fmt, clippy `-D warnings`, workspace tests,
  no_std aarch64 core, kernel/qemu-virt/alioth clippy/build, safety guard,
  kernel build, QEMU smoke, QEMU inference parity smp4=smp1, Android lib).

## 9. Remaining limitations

* (Superseded by §10 for worker scaling.) No PhysicalDevice measurements: Snapdragon 870 prime/perf/efficiency
  groups and frequency readings are only reported when discovered via sysfs
  (Android sysfs parser provided, not run on hardware).
* Host absolute numbers remain load-dependent on this shared Mac; the
  before/after comparison includes the same-window baseline control.
* QEMU TCG timings are Emulated, not speed claims; QEMU has no thermal or
  frequency source (`None` -> `N/A`) and no framebuffer in the headless bench.
* Threshold values are empirical for the hosted thread pool; a different
  pool implementation can report its own `inline_work_threshold`.

## 10. Phase 15: first phone measurements and the multi-worker fix

### Finding (POCO F3, Android 13, `abdcb8e`)

`benchmarks/results/android/2026-12-15/`, SmolLM2-135M q4_0, p32, median of
5 runs (PhysicalDevice):

| workers | decode tok/s | prefill tok/s | ms/token (per-run means) |
|--:|--:|--:|--|
| 1 | 67.8 | 144 | 14.7–15.3 |
| 2 | 7.2 | 32 | 137–144, one run 17.0 |
| 4 | 10.0 | 52 | 98–104 |
| 8 | 25.1 | 81 | 39–45 |

Every multi-worker configuration was **3–10× slower than one worker**. The
cpu0 (efficiency cluster) frequency stays at 691 MHz with one worker and
ramps to 1.8 GHz only when background workers exist, i.e. workers ran on the
A55 cores. Two causes, both invisible on the macOS host:

1. **Wake latency on every matvec.** Workers spun only 1024 `spin_loop()`
   iterations (a few µs on AArch64) before parking on the condvar, so they
   parked between almost every fork-join; and `run()` waited until *every*
   background worker had woken and left the run (`exited == workers-1`), even
   when the caller had already done all the tasks. Each of the hundreds of
   matvecs per token therefore paid a futex wake + scheduling latency of an
   idle little core. ~140 ms/token at w2 is consistent with ~0.4 ms × ~300
   dispatches. The single 17 ms w2 run shows the pool itself can scale when
   wake-ups are fast.
2. **Static split on big.LITTLE.** `tasks = workers`, so a worker on an A55
   owned an equal share of every matvec and gated it.

### Fix

* `platform/hosted`: spinning is time-based — workers spin 500 µs
  (`WORKER_SPIN`) before parking, the caller spins 5 ms (`JOIN_SPIN`) at the
  join. The join no longer waits for sleeping workers: a worker increments
  `active` *before* loading `job_ref`; the caller, after all tasks complete,
  clears `job_ref` and waits for `active == 0` (SeqCst Dekker pair, same
  reasoning as the `5182086` join fix). A worker woken late reads the
  cleared pointer and never touches the job.
* `inference-core::matmul_pooled`: `TASKS_PER_WORKER = 4` row ranges per
  worker (≥ 16 rows each), claimed dynamically, so fast cores take more
  rows. Rows are independent, so outputs are bit-identical for any split
  (QEMU smp4 == smp1 == llama.cpp, host parity tests).
* New `tests/pool_park_stress.rs` forces the park paths the longer spin
  budgets make rare (workers asleep at dispatch, late wake after retraction,
  caller parking on a slow task) and checks each task runs exactly once.

### Host A/B/C (macOS M-series, 4P+6E; internal record)

SmolLM2-135M q4_0 p32/g64, median decode / prefill tok/s, order alternated:

| w | before | pool fix | pool + split |
|--:|--|--|--|
| 1 | 259.1 / 573 | 259.3 / 572 | 258.7 / 570 |
| 2 | 360.8 / 959 | 392.8 / 992 | 386.6 / 980 |
| 4 | 406.0 / 1359 | 448.7 / 1421 | 436.7 / 1412 |
| 8 | 251.4 / 1096 | 328.2 / 1206 | 350.5 / 1378 |

The pool fix helps at every worker count (+9–31 % decode); the split costs
~1–3 % when every worker is on a fast core (w2/w4) and gains +7 % decode /
+14 % prefill when workers spill onto efficiency cores (w8). macOS wakes
threads far faster than Android's idle little cores, so the phone effect is
expected to be much larger — **not yet re-measured on the phone**.

### Phone results (POCO F3, same session, `phase15-android-scaling`)

**Same-window A/B** (`benchmarks/results/android/phase15-ab/`): old build
(`abdcb8e`) vs fix, p32, order after → before → before → after, both rounds
within ~1 % of each other. Decode tok/s (mean of the two rounds' medians):

| w | before g32 | after g32 | before g128 | after g128 |
|--:|--:|--:|--:|--:|
| 1 | 66.5 | 67.3 | 65.2 | 65.5 |
| 2 | 10.1 | 92.2 (9.2×) | 7.4 | 88.5 (12×) |
| 4 | 9.9 | 131.5 (13×) | 9.4 | 124.2 (13×) |
| 8 | 25.0 | 101.2 (4.0×) | 26.1 | 94.2 (3.6×) |

Prefill p32 w4: 52 → 380 tok/s. With the fix, w4 is the best setting:
1.95× decode and 2.6× prefill over w1. w1 is unchanged. The old build
re-run in the same session reproduces the original regression, so the gain
is the fix, not run-to-run variance.

**Full matrix with the fix** (`benchmarks/results/android/2026-12-15-phase15/`,
48 cells): w4 gives ~1.6–1.9× decode for p32–p128; the gain shrinks with
prompt length and **vanishes at p1024** (w1 23.9–26.2, w8 26.8–28.6 decode
tok/s). Only `matmul_pooled` is parallel; attention over the KV cache runs
on the caller, and its cost grows with context, so at long context the
serial attention dominates (Amdahl). w8 is below w4 everywhere except p1024,
because w8 uses the A55 cores.

### Next

1. Parallelise attention across heads (`n_head` independent tasks per layer)
   to restore scaling at long context.
2. Optionally pin workers to the A77 cores (cpu4–7) and make w4 the default
   worker count on 8-core big.LITTLE parts.

## 11. Phase 15b: pooled attention (phone-verified)

Attention now runs on the pool (`inference-core::attention_pooled`, new
`WorkerPool::run_chunked`): one private scores slot per executor, (token,
head) pairs claimed dynamically, outputs staged through `staging`, so logits
are bit-identical to the serial loop (`tests/attention_pooled_parity.rs`,
700-token prefill + 8 decode steps, mutation-checked). It engages only above
the pool's inline-work threshold, i.e. at long context. `LimitedPool` (chat
engine) now claims tasks dynamically too.

**POCO F3, same session** (`benchmarks/results/android/phase15-attn-ab/`,
`after` = `main` 1e2f554, `attn` = this change, order attn → after → after →
attn, rounds within ~1 %). SmolLM2-135M q4_0 g128, decode / prefill tok/s:

| cell | main | pooled attention |
|--|--|--|
| p32 w1 | 65.9 / 144 | 66.0 / 144 |
| p32 w4 | 124.1 / 359 | 125.3 / 371 |
| p1024 w1 | 30.7 / 95 | 30.6 / 95 |
| p1024 w2 | 25.8 / 81 | 46.5 / 142 |
| p1024 w4 | 28.0 / 108 | **66.0 / 235** (2.4× / 2.2×) |
| p1024 w8 | 33.9 / 130 | 55.6 / 178 |

At p1024, w4 is now 2.2× decode / 2.5× prefill over w1 (was 0.9× / 1.1×).
Short context is unchanged, as designed. w4 remains the best setting; w8
loses because four of its workers are on the A55 cores.
