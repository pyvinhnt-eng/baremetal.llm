# Phase 21 G1: multi-row Q4_0x4 prefill GEMM (design + measurement)

Step G1 is a design/measurement step: no production code is changed. Target:
a multi-row Q4_0x4 GEMM prefill kernel in `backends/aarch64` whose output is
**bit-identical** to the current Q4_0x4 path (Phase 20 contract 13 / C21-5).

Evidence tags: SOURCE VERIFIED, HOST TESTED, EMULATED, PHYSICAL VERIFIED,
PENDING, BLOCKED, ESTIMATE. Results: PASS / FAIL / SKIPPED / BLOCKED /
NOT TESTED.

Host for all measurements below: Apple M5 (`sysctl -n machdep.cpu.brand_string`
= `Apple M5`, `uname -m` = `arm64`), macOS, release build
(`cargo build --release -p platform-hosted --bin bmllm`, `rustc 1.94.1
(e408947bf 2026-03-25)` per build id `0.1.0+g9d52d2dba1b7-release`), host
topology reported by `bmllm bench` as 10 logical CPUs; measurements used
`--workers 4`. The host was shared and load varied; each measurement block
records the load average printed by `uptime` when it was run. Numbers from
different blocks are not directly comparable across load changes.

## 0. Summary of findings

* Current prefill streams each eligible Q4_0 weight matrix once per 16-token
  chunk and reuses each unpacked 4-row weight block across all tokens in the
  tile, but processes activation rows **one token at a time** through an
  8-deep dependent SDOT chain (`backends/aarch64/src/neon.rs:1987-1997`,
  `:2112-2126`). The token accumulator array holds up to 16 NEON vectors
  (`MATMUL_BATCH = 16`, `:1125`, `:2098`) in addition to the unpacked weight
  block (`:1934-1938`) before temporaries. SOURCE VERIFIED.
* Single-worker `sample` of a 128-token Qwen3.5 prefill attributes about 72%
  of prefill CPU samples to `matmul_q4_0x4_sdot`, about 14% to
  `delta_net_step`, about 10% to graph-scheduler dispatch and about 1% to
  attention (HOST TESTED, 1 s sample, counts in §2.4). With 4 workers, about
  24% of all thread samples are pool wait/spin (`ThreadPool::run` /
  `wait_join` paths), so matmul improvement alone cannot close the whole gap.
* Activation quantization is **already** once per token row per activation
  tensor per chunk, shared across all weight rows/projections reading that
  tensor (SOURCE VERIFIED: `crates/inference-core/src/lib.rs:3478-3513`,
  `crates/inference-core/src/qwen35.rs:2840-2877`; HOST TESTED op-profile
  shows 0.45% of measured core-time on Qwen3.5 and 0.94% on SmolLM2). The
  gap is not re-quantization; it is the matmul kernel shape/dependency chain
  and pool overhead.
* **G2 correction:** a pinned CPU-only llama.cpp checkout **is** available
  outside this worktree at
  `$REPO/tools/models/.cache/llama.cpp`
  (commit `5f5aa6d`), with its CPU-only build at
  `build-cpu/bin/llama-bench` (`CMakeCache.txt`: `GGML_METAL=OFF`,
  `GGML_BLAS=OFF`, `GGML_ACCELERATE=OFF`, `GGML_NATIVE=ON`). The G1 `find
  / -maxdepth 4` did not descend into this path; G1's "not available"
  statement is superseded. The G2 measurement is in §6. The source text
  cited in §1.3 was also available in that checkout (same commit); the raw
  GitHub URLs and local paths point at the same file lines.
* Design: keep the existing q8 activation rows and pool row split; replace
  the per-token block loop with a register-blocked tile of `T` token rows ×
  4 packed weight rows × 32 columns per block, using independent integer
  SDOT chains and the exact same per-output f32 operations in block order
  (`ddx = fl(d*dx)`, `prod = fl(f32(isum)*ddx)`, `acc = fl(acc+prod)`, no
  FMA, ascending block order). Bit-identity is proved structurally and gated
  by bit-pattern unit tests plus full-model logits byte equality.

## 1. Current prefill path

### 1.1 Entry, chunking and row pool split

* `Session::prefill` processes prompt tokens in chunks of `PREFILL_BATCH =
  16` (`crates/inference-core/src/lib.rs:2368`, `:5020-5078`; Qwen3.5 uses
  `qwen35::BATCH = PREFILL_BATCH`, `crates/inference-core/src/qwen35.rs:672`,
  `crates/inference-core/src/lib.rs:5060-5077`). SOURCE VERIFIED.
* Llama-family prefill: `Session::prefill` -> `Session::forward`
  (`crates/inference-core/src/lib.rs:5306-5460`) runs prebuilt exec-graph
  layer plans (`:5364`, `:5448`) through `LlamaLayerExecutor`
  (`:3420-4100`). Matrix projections call `matmul_pooled`
  (`:4464-4543`) via the `NodeOp::MatMul` executor at `:3515-3800`.
  SOURCE VERIFIED.
* Qwen3.5 prefill: `Session::prefill` -> `Session::forward_qwen35`
  (`crates/inference-core/src/lib.rs:5264-5290`) -> `forward_batch` ->
  `forward_graph_output` (`crates/inference-core/src/qwen35.rs:3732-3754`),
  with `QwenAttentionExecutor` / `QwenRecurrentExecutor` executing
  `NodeOp::MatMul` through the same `matmul_pooled`
  (`crates/inference-core/src/qwen35.rs:2250-2420`, `:2875-3015`).
  SOURCE VERIFIED.
* Pool split (`matmul_pooled`, `crates/inference-core/src/lib.rs:4464-4543`):
  work is `tokens * rows * cols` (`:4482-4484`); if workers <= 1 or work is
  below the pool threshold it calls `exec.matmul` on one thread
  (`:4485-4488`). Otherwise rows are split into tasks whose boundaries are
  aligned to `ROW_GROUP = 4` rows (`:4459-4461`, `:4501-4505`,
  `:4520-4525`); tasks = `min(workers * 4, ...)` with at least
  `MIN_ROWS_PER_TASK = 16` rows (`:4456-4458`, `:4502-4505`). Each task loops
  in worker-local row chunks bounded by a 64-f32 stack buffer (`:4508-4515`,
  `:4527-4538`). For a 16-token chunk, `fit = 64 / 16 = 4`, so
  `local_rows = 4`: **every `kernel.matmul` call in a full prefill chunk
  processes one 4-row Q4_0x4 group × 16 tokens**. Results are written to a
  worker-local stack buffer, then `AtomicU32` bits in the session `staging`
  buffer, then copied to `out` on the dispatch thread (`:4527-4542`). No
  allocation per call; scratch is the preallocated session `staging`
  (`crates/inference-core/src/lib.rs:2368-2380`, `:4676-4700`). SOURCE
  VERIFIED.
* Backend dispatch: `backends/aarch64/src/lib.rs:334-410` routes
  `GgmlType::Q4_0x4` with `dotprod` to `neon::matmul_q4_0x4_sdot`
  (`:405-408`); `tokens == 1` goes to `matvec` (`:352-356`, decode path).
  Without `dotprod`, Q4_0x4 falls back to `backend_scalar::matmul` (`:410`).
  SOURCE VERIFIED. On this host `bmllm bench` reports target features
  `neon,fp16,dotprod` and cpu features including `i8mm:true` (HOST TESTED).

### 1.2 Q4_0x4 layout and current batched kernel

* Layout: `Q4_0x4` is groups of 4 original Q4_0 rows. For each 32-element
  block the group block is 72 bytes: 4 f16 scales then 4 chunks of 16 bytes;
  chunk `k` holds rows 0..3, bytes `4k..4k+4` of each row's packed nibbles
  XORed with `0x88` so nibbles are signed `(nibble - 8)` shifted left by 4
  (`crates/compute/src/lib.rs:222-280`; unpack in
  `backends/aarch64/src/neon.rs:1948-1977`). Rows after the last full group
  stay plain GGUF Q4_0 (`crates/compute/src/lib.rs:188-193`, `:279-281`).
  SOURCE VERIFIED.
* Activation quantization: the exec-graph has one `QuantizeRowQ8_0` node per
  activation tensor; its executor loops `for t in 0..tokens` and quantizes
  each row once with `exec.quantize_row_q8_0`
  (`crates/inference-core/src/lib.rs:3478-3513` for Llama-family;
  `crates/inference-core/src/qwen35.rs:2840-2877` for Qwen layers;
  `:2075-2099` for the Qwen head/LM projection). The node's `required_by`
  list carries every matmul slot that reads the same q8 buffer (e.g.
  `crates/inference-core/src/qwen35.rs:942-950`, `:1028-1036`,
  `:1064-1072`, `:1094-1102`), and `MatMul` executors read that shared
  `self.q8` (`crates/inference-core/src/qwen35.rs:2879-2910`,
  `crates/inference-core/src/lib.rs:3515-3550`). So quantization is once per
  token row per activation tensor, **not** per weight row or per row group.
  SOURCE VERIFIED. `quantize_row_q8_0` itself is documented bit-identical to
  the scalar reference for finite inputs (`backends/aarch64/src/neon.rs:795-805`,
  `backends/aarch64/src/lib.rs:44-46`). On this host the quantization op
  count was 12,289 calls for 128-token Qwen3.5 (128 tokens × 96 activation
  tensors + 1 head) and 15,368 for 128-token SmolLM2 (128 × 120 + 8 chunks ×
  1 head) (HOST TESTED, `--op-profile`, §2.2).
* Kernel (`matmul_q4_0x4_sdot`, `backends/aarch64/src/neon.rs:2084-2144`):
  * token tile loop: `MATMUL_BATCH = 16` (`:1125`), `tile = min(16,
    tokens - t0)` (`:2100-2102`).
  * row loop: advances in 4-row groups only when `r % 4 == 0`, `r + 4 <=
    full_rows`, and at least 4 rows remain (`:2105-2107`); otherwise each
    tail/unaligned row goes through `q4x4_row` (`:2006-2026`, `:2133-2139`).
  * aligned group path: `acc: [float32x4_t; 16]` (`:2098`); for each block
    `b in 0..nb` load/unpack one weight group block (`:2113`) and then loop
    over the tokens in the tile (`:2114-2126`): load two 16-byte q8 vectors
    and the f16 activation scale (`:2115-2117`), compute
    `group_sum_q4x4` (`:1987-1997`), convert ×16 sums by `/16` exactly
    (`scaled16_to_f32`, `:233-235`), multiply by `d * dx`
    (`:2121-2124`), add to `prev` (`:2119`), with `prev = 0` for `b == 0`
    (`:2118`). It stores the 4 weights' results for each token at `:2128-2130`.
  * `group_sum_q4x4` is eight lane-indexed SDOTs into the **same** `int32x4`
    register: `s = sdot_lane(s, ...)` eight times (`:1988-1996`), a serial
    dependency chain per token per block. Weight rows map to the 4 i32 lanes;
    each SDOT multiplies 16 weight bytes (4 rows × 4 cols) by a 4-byte lane
    slice of the activation vector (`sdot_lane!`, `:1912-1929`).
  * per-token work in a group for `cols` columns: `cols/32` blocks × 8
    SDOTs (16 int8 MACs each = 128 MACs, matching 4 rows × 32 cols × 32/32
    per token) plus per-block weight unpack (shared over all tile tokens) and
    per-token f32 convert/mul/add. For the whole model, a chunk of `c`
    tokens does `c × rows × cols` MACs per matrix (identical to the scalar
    definition; the row pool split makes rows independent, tokens are not
    split across tasks). SOURCE VERIFIED.

### 1.3 Why the current kernel is slower than llama.cpp

Local llama.cpp source checkout: **absent** — `find / -maxdepth 4 -type d
-name llama.cpp 2>/dev/null` printed only `/opt/homebrew/Cellar/llama.cpp`
(Homebrew `llama.cpp 1.1.0`, binaries only). The pinned commit `5f5aa6d`
source was read from
`https://raw.githubusercontent.com/ggml-org/llama.cpp/5f5aa6d/ggml/src/ggml-cpu/{repack.cpp,arch/arm/repack.cpp}`
(SOURCE VERIFIED for the external source text; not built or run here).

* llama.cpp selects a repacked Q4_0 trait `4x8` when NEON + `matmul_int8`,
  else `4x4` when NEON + `dotprod`, else scalar/generic
  (`ggml/src/ggml-cpu/repack.cpp:4984-4991`, fetched raw lines 4984-4991).
  SOURCE VERIFIED.
* On aarch64 `dotprod`, `ggml_quantize_mat_q8_0_4x4` quantizes **four
  activation rows together** into interleaved `block_q8_0x4` (4 bytes from
  each row per 16-byte group) using NEON
  (`ggml/src/ggml-cpu/arch/arm/repack.cpp:173-237`, fetched raw lines
  173-237); the CPU `forward_mul_mat` quantizes rows in multiples of 4 with
  `ggml_quantize_mat_t<4>` (`ggml/src/ggml-cpu/repack.cpp:4696-4704`) and
  processes `nrows - nrows % 4` with the GEMM while the `nrows % 4` tail rows
  use GEMV (`repack.cpp:4635-4641`). SOURCE VERIFIED.
* `ggml_gemm_q4_0_4x4_q8_0` (dotprod) is hand-written aarch64 assembly
  (`ggml/src/ggml-cpu/arch/arm/repack.cpp:2842-3320`): it blocks **4
  activation rows × 4 weight rows** per block, holding the 16 f32x4
  accumulators in NEON registers (v0..v25 etc. in the asm), unpacks 4 weight
  chunks with `sshl`/`and`, and issues lane-indexed `sdot` instructions into
  multiple independent accumulator registers (e.g. four accumulator chains
  interleaved over four activation rows/A groups), then `scvtf` by 4 bits and
  `fmla` scaling into the f32 accumulators (asm lines 2877-3320). The
  `4x8` variant (aarch64 `matmul_int8`) uses `smmla` and 8-row weight
  interleave (`repack.cpp:3323-3799`). SOURCE VERIFIED.
* Structural differences from our kernel:
  1. **Token-row blocking**: llama.cpp computes 4 token rows per tile and
     interleaves independent SDOT chains; our kernel computes one token at a
     time through an 8-deep SDOT chain `s = sdot(s, ...)`
     (`backends/aarch64/src/neon.rs:1988-1996`, `:2114-2126`), so the chain
     latency is exposed per token and the compiler has limited independent
     work to schedule.
  2. **Register pressure / spills**: our kernel keeps 16 token accumulators
     plus an unpacked 4-row block (8 i8x16 + one f32x4 = 9 vectors) live
     across the block loop (`:1934-1938`, `:2098`), leaving little headroom
     under the 32 AArch64 NEON vector registers once activation/scale
     temporaries are included; llama.cpp's asm keeps only the accumulators
     for the active tile plus a small rotating set of weight/activation
     vectors (SOURCE VERIFIED from the asm register usage; actual spill
     count in our binary was not measured here, so "spill" is the likely
     consequence, PENDING disassembly count).
  3. **Scale math**: llama.cpp uses FMA (`fmla`) for the f32 accumulate and
     its own quantization order (its outputs are not required to match ours
     bit-for-bit). Our contract requires exact separate mul+add order and
     `d*dx` association (see §3.2); we cannot simply copy llama.cpp's FMA
     arithmetic, so the new kernel must keep bit-identical rounding while
     changing only blocking/instruction scheduling.
  4. **Activation layout reuse**: llama.cpp's interleaved `block_q8_0x4`
     feeds four rows directly to lane-indexed SDOT with no per-token gather;
     our activation rows are contiguous per-token Q8_0 rows at stride
     `nb * 34` (`neon.rs:2091-2092`, `:2115`). Our existing quantization is
     already shared and cheap (§1.2); a layout repack would be a separate
     decision because it changes the q8 buffer contract/buffers.
  5. **Pool overhead**: our `matmul_pooled` dispatches one pool run per
     matrix projection per chunk (3,947 scheduler nodes executed for 128-token
     Qwen3.5, HOST TESTED op-profile) and stages outputs through atomics
     (`lib.rs:4519-4542`). The 4-worker sample shows about 24% of thread
     samples in pool wait/spin, which is not explained by llama.cpp's
     threadpool (llama.cpp uses a persistent threadpool with chunked rows;
     source: `repack.cpp:4721-4780`). SOURCE VERIFIED for our side, and
     llama.cpp source lines cited.

## 2. Profiles actually run

### 2.1 Build and prompt

Commands run (HOST TESTED):

```sh
cargo build --release -p platform-hosted --bin bmllm
P="$(python3 -c "print(' '.join(['The history of computing spans many decades of innovation in hardware and software design.']*8) + ' one two three four five six seven eight')")"
./target/release/bmllm tokenize --model models/qwen3.5-0.8b-q4_0.gguf --text "$P" --ids | tr ',' '\n' | wc -l       # 128
./target/release/bmllm tokenize --model models/smollm2-135m-q4_0.gguf --text "$P" --ids | tr ',' '\n' | wc -l  # 128
```

Both models are the `models/` symlinks named in the brief:
`models/qwen3.5-0.8b-q4_0.gguf` and `models/smollm2-135m-q4_0.gguf`.
Prompt token counts 128 each (HOST TESTED, PASS). `bmllm run` repacks Q4_0
weights in place by default when DotProd is present (`platform/hosted/src/main.rs:275-292`);
`--no-repack` keeps plain Q4_0. **`bmllm bench` does not repack weights**
(`platform/hosted/src/bench.rs:278-280` records `weight_layout: q4_0`), so it
measures the plain Q4_0 path only.

### 2.2 `bmllm bench` (plain Q4_0, benchmark crate)

Command (HOST TESTED; `uptime` load ~3.4-3.8):

```sh
./target/release/bmllm bench --model models/<m>.gguf \
  --prompt-tokens 128 --gen 0 --workers 4 --reps 5 --warmup 1 \
  --json /tmp/bench-<m>.json
```

| Model | prefill median | median tok/s | runs (ms) |
|---|---|---|---|
| Qwen3.5 0.8B Q4_0 | 312.887 ms | 409.09 | 319.083, 312.887, 309.153, 323.441, 311.323 |
| SmolLM2 135M Q4_0 | 61.559 ms | 2079.30 | 61.559, 62.067, 61.261, 61.296, 73.681 |

Result: HOST TESTED (PASS; numbers are noisy under load). Provenance field
`weight_layout` is `q4_0` (no repack) — this is not the default `bmllm run`
repacked path.

### 2.3 `bmllm run` default repacked vs `--no-repack` (128-token prefill, 5 alternating runs)

Command (HOST TESTED; `uptime` at end: `load averages: 4.74 3.86 3.86`):

```sh
for m in qwen3.5-0.8b-q4_0 smollm2-135m-q4_0; do
  for i in 1 2 3 4 5; do
    for mode in repack plain; do
      flag=""; [ $mode = plain ] && flag="--no-repack"
      ./target/release/bmllm run --model models/$m.gguf --prompt "$P" \
        -n 0 --workers 4 $flag
    done
  done
done
```

Medians over the 5 runs (all runs in parentheses, tok/s):

| Model / layout | prefill median | tok/s median | all tok/s |
|---|---|---|---|
| Qwen3.5 0.8B repacked | 345.063 ms | 370.95 | 362.75, 364.65, 370.95, 371.54, 372.84 |
| Qwen3.5 0.8B plain | 379.548 ms | 337.24 | 335.52, 337.22, 337.24, 338.31, 339.31 |
| SmolLM2 135M repacked | 70.441 ms | 1817.13 | 1747.50, 1775.97, 1817.13, 1879.37, 1916.42 |
| SmolLM2 135M plain | 73.375 ms | 1744.46 | 1656.39, 1742.07, 1744.46, 1754.96, 1759.82 |

Result: HOST TESTED (PASS for measurement). At this load, repacked prefill is
about +10% (Qwen3.5) and +4% (SmolLM2) over plain Q4_0 — consistent with
Phase 20's B3 statement that repack prefill is no longer slower after
`2065cf1` (`docs/phase20/cpu-optimization.md:14-16,31-41`). An earlier
same-day batch at lower load gave Qwen3.5 repacked median 275.448 ms
(464.70 tok/s) vs plain 304.333 ms (419.50 tok/s), and SmolLM2 repacked
56.919 ms (2251.25 tok/s) vs plain 62.040 ms (2063.18 tok/s) (HOST TESTED,
same command, 5 alternating runs) — host-load variance is large; the A/B
gate in §4 must run on a quiet host and report load.

### 2.4 Built-in `--op-profile` (core-time split)

Command (HOST TESTED, 5 runs each):

```sh
./target/release/bmllm run --model models/<m>.gguf --prompt "$P" \
  -n 0 --workers 4 --op-profile
```

Medians of the 5 printed `op-profile prefill` lines (ms; with workers > 1
these are **summed core-time across workers**, not wall time):

| op | Qwen3.5 0.8B (core-ms, calls) | SmolLM2 135M (core-ms, calls) |
|---|---|---|
| matmul | 552.480 (803,760) | 119.728 (311,168) |
| quantize | 2.626 (12,289) | 1.367 (15,368) |
| rmsnorm | 2.860 (50,689) | 0.941 (7,688) |
| attention | 13.170 (6,144) | 19.377 (34,560) |
| silu_mul | 7.169 (3,072) | 3.777 (3,840) |
| axpy | 0.529 (6,144) | 0.377 (480) |
| ops_sum | 578.925 | 145.512 |
| wall | 345.359 ms | 64.000 ms |
| scheduler nodes executed | 3,947 | 3,872 |

Result: HOST TESTED (PASS with caveat below). `quantize` is 0.45% of
`ops_sum` on Qwen3.5 and 0.94% on SmolLM2 — quantization is not the prefill
gap. matmul is 95.4% of `ops_sum` on Qwen3.5 and 82.3% on SmolLM2.

**Caveat (SOURCE VERIFIED, important):** `compute::timing::TimingBackend`
overrides only matvec/matmul/quantize/rmsnorm/softmax/dot/axpy/silu_mul/
attention (`crates/compute/src/timing.rs:126-176`). It does **not** override
`Backend::delta_net_step`, so `--op-profile` calls the trait default scalar
`delta_net_step_scalar` (`crates/compute/src/lib.rs:510-531`), not
`backend_aarch64`'s kernel. Therefore `--op-profile` on Qwen3.5 (a) changes
the DeltaNet kernel and may change numerics within the documented tolerance,
(b) does not time DeltaNet at all, and (c) inflates wall time compared with
the unprofiled run (345 ms with profile vs 275 ms unprofiled at low load).
The op counts above are still valid for the timed ops (matmul/quantize/
rmsnorm/attention), but **do not use `--op-profile` wall for Qwen3.5**.
Fixing `timing.rs` to forward `delta_net_step` is outside this step's file;
reported as a needed change elsewhere.

### 2.5 macOS `sample` (real kernels, no `TimingBackend`)

`sample` attaches to `bmllm`; one process per model with the 128-token prompt.
Because a single 128-token prefill is short, the run used `-n 0` and a 1 s
sample window; `sample` captures model load/repack plus prefill, and counts
are leaf sample counts per 1 ms (roughly CPU-ms per thread). Commands and
raw files (kept in the session temp dir, not committed):

```sh
/usr/bin/sample bmllm 5 1 -wait -mayDie -file sample-qwen-4w.txt &
./target/release/bmllm bench --model models/qwen3.5-0.8b-q4_0.gguf \
  --prompt-tokens 128 --gen 0 --workers 4 --reps 25 --warmup 0
# shorter 1 s capture for the actual default repacked path:
./target/release/bmllm run --model models/qwen3.5-0.8b-q4_0.gguf \
  --prompt "$P" -n 0 --workers 4 &
/usr/bin/sample $pid 1 1 -file sample-qwen-w4-short.txt
# same for smollm2-135m-q4_0
# single-worker control for Qwen3.5:
./target/release/bmllm run --model models/qwen3.5-0.8b-q4_0.gguf \
  --prompt "$P" -n 0 --workers 1 &
/usr/bin/sample $pid 1 1 -file sample-qwen-w1.txt
```

Earlier `sample bmllm ...` on `bmllm bench` (§2.2) saw
`matmul_q4_0_sdot` (plain Q4_0), not `matmul_q4_0x4_sdot` — confirming
`bmllm bench` does not exercise Q4_0x4. The `bmllm run` samples below do.

**Qwen3.5 0.8B, default repacked, 4 workers, `sample` Date/Time
08:58:01 (HOST TESTED):** thread sample totals 524 main + 3×382 worker =
1670; 382 main samples are inside `Session::prefill` (the rest is
load/parse/repack/exit). These are 1 ms interrupt samples per thread (CPU
samples, not wall time). Top leaf counts (`Sort by top of stack`):

| symbol / category | samples | share of all 1670 |
|---|---|---|
| `matmul_q4_0x4_sdot` | 697 | 41.7% |
| `backtrace` leaf (worker `worker_loop` spin/wait, inlined into the thread stub; includes spinning while other threads run serial sections) | 405 | 24.3% |
| `delta_net_step` | 130 | 7.8% |
| `exec_graph::scheduler::execute_planned` self | 79 | 4.7% |
| `__psynch_cvwait` (pool sleep) | 58 | 3.5% |
| `repack_q4_0x4` | 54 | 3.2% |
| `ThreadPool::run` leaf | 39 | 2.3% |
| `_platform_memcmp` (GGUF/tokenizer sort/compare) | 34 | 2.0% |
| `attention_head` | 24 | 1.4% |
| `silu_mul` | 12 | 0.7% |
| `quantize_row_q8_0` | < 5 | <0.3% |
| `rmsnorm` | < 5 | <0.3% |

**Qwen3.5 0.8B, default repacked, 1 worker, `sample` Date/Time
08:57:40 (HOST TESTED):** 668 main samples total; 531 inside `Session::prefill`; top leaf
counts: `matmul_q4_0x4_sdot` 380 (56.9% of all samples; 71.6% of prefill
samples), `delta_net_step` 73 (13.7% of prefill), `repack_q4_0x4` 55,
`execute_planned` 51 (9.6% of prefill), `_platform_memcmp` 31 (tokenizer
sort), UTF-8 13, `__bzero` 10, `memmove` 9, `matvec` 8, `attention_head` 5
(0.9% of prefill). This isolates real kernel work: on one core matmul is
~72% of prefill, DeltaNet ~14%, scheduler dispatch ~10%, attention ~1%,
norms/quantization/SwiGLU together are small (below the 5-sample print
threshold).

**SmolLM2 135M, default repacked, 4 workers, `sample` Date/Time
08:58:23 (HOST TESTED):** 55 main + 3×53 worker = 214 samples (process is only ~200 ms; a
short capture has large sampling noise); 52 main samples inside
`Session::prefill`. Top leaf counts: `backtrace` pool wait/spin 101,
`matmul_q4_0x4_sdot` 69 (32.2% of all), `attention_head` 12 (5.6%),
`matmul_pooled` closure 6, `matmul_pooled` 5. This agrees with op-profile
ordering on this small model: attention is a much larger relative share than
on Qwen3.5 (~14% of core-time there vs ~1-5% here), and matmul is smaller.

Reading: the prefill path is dominated by the Q4_0x4 matmul kernel in CPU
time, followed by pool wait/spin and Qwen3.5 DeltaNet. The kernel design
targets the largest item; DeltaNet and pool overhead are separate future
workstreams (noted as open items, not changed by G1).

## 3. Design: register-blocked Q4_0x4 GEMM

### 3.1 Kernel shape and data flow

Goal: keep the existing input contract
`pub(crate) unsafe fn matmul_q4_0x4_sdot(w, xq, tokens, rows, out)` (or add a
new function called by it), operating on the existing `Q4_0x4` weight layout
(4 packed weight rows per 72-byte block) and the existing row-major Q8_0
activation rows (`xq` stride `qrow = nb * 34`). No weight layout change, no
caller API change, no allocation. SOURCE VERIFIED input contract:
`backends/aarch64/src/neon.rs:2084-2094`, `crates/compute/src/lib.rs:109-114`.

Natural tile for the existing 4-row weight interleave: **4 token rows × 4
weight rows × 32 columns per block**.

* Outer loop over aligned 4-row weight groups exactly as today
  (`neon.rs:2105-2107`); for each group, keep the current order of
  ascending blocks `b = 0..nb` (needed for f32 accumulation order, §3.2).
* For each token tile of 4 tokens (`t0..t0+4`, with `T` configurable as a
  const; start with `T=4`), process the group:
  * Accumulators: `acc[0..T]` each `f32x4` (one f32x4 per token, lanes = 4
    weight rows). For `T=4` that is 4 NEON f32 vectors instead of today's
    16 (`neon.rs:2098`), leaving ample register room for the unpacked weight
    block and activation temps. (If `T=8` is tried later, 8 accumulators
    plus one unpacked weight block still fits; measure both.)
  * For each block `b`:
    1. Load/unpack weight block once for the group: `load_q4x4_block`
       (`neon.rs:1948-1977`) produces `lo[0..4]`, `hi[0..4]` (i8×16 vectors
       with weights ×16) and `d: f32x4` (four f16 scales widened to f32).
    2. Load the activation for each of the `T` tokens in the tile: two
       `int8x16` vectors (`xb+2`, `xb+18`) and the scalar `dx` via
       `load_scale(xb)` (`neon.rs:1422-1423` for the existing load pattern;
       each token's row base is `(t0+t)*qrow + b*34`).
    3. Compute the exact integer group sums for each token against the four
       weight rows. Use **independent integer chains** to break the 8-deep
       dependency: e.g. two or four partial `int32x4` vectors (`lo` chain and
       `hi` chain, or four pairs) per token, summed at the end with
       `vaddq_s32`. Integer addition is exact (bounds below), so the order of
       the integer partial sums does not affect the result.
    4. Convert and accumulate exactly as the current kernel: lane-wise
       `ddx_x16 = vmulq_n_f32(d, dx)` (i.e. `fl(d_i * dx)`), `sums =
       vcvtq_n_f32_s32::<4>(isum_x16)` (exact `/16` — see proof), then
       `prod = vmulq_f32(sums, ddx_x16)`, then `acc[t] = vaddq_f32(acc[t],
       prod)` for `b > 0`, with `b == 0` using `prev = +0.0` (or initialize
       `acc[t] = +0.0` and always use `vaddq_f32(acc, prod)`; `+0.0 + p` is
       bit-identical to `p` except the sign of a `-0.0` product, which the
       current code also turns into `+0.0` via `vaddq_f32(vdupq_n_f32(0.0),
       prod)` — keep the explicit add on `b == 0` or initialize to +0.0 and
       perform the same add to match).
  * Because `T=4` and a full prefill chunk has 16 tokens, each 4-row group's
    weight blocks are loaded/unpacked once per 4-token tile = 4 times per
    16-token chunk instead of once today. The group's data is small (for
    `cols` columns: `4 * (cols/32) * 18` bytes = 2,304 bytes at `cols=1024`,
    8,064 bytes at `cols=3584`) and re-reads hit L1/L2; whether the extra
    unpack instructions are paid back is measured in the A/B gate. If the
    measurement favors loading each weight block once for all 16 tokens, keep
    that loop order but tile the *token* loop into 4-token subgroups while
    reducing live accumulators via a 2-pass or `T=8` scheme; the arithmetic
    contract is unchanged. Declare `const GEMM_T: usize = 4` in `neon.rs` so
    `T=4/8` is a one-line experiment.

No scratch buffer, no allocation: all accumulators and temps are stack
values/NEON registers; the function signature and output layout are unchanged.

### 3.2 Bit-identical arithmetic contract (proof/definition)

Define for output `(token t, weight row r)` and block `b` (0-based,
`b = 0..cols/32-1`):

* `isum[b,t,r] = Σ_{j=0}^{31} q4(w[r, 32b+j]) * q8(x[t, 32b+j])`, an exact
  integer (q4 ∈ [-8, 7], q8 ∈ [-128, 127] and the quantizer clamps; even with
  full range |isum| ≤ 32·8·128 = 32,768; the kernel's ×16 weight form gives
  `isum16 = 16·isum`, |isum16| ≤ 524,288).
* `d_r` = exact f16-to-f32 widening of row `r`'s scale; `dx_t` = exact
  f16-to-f32 widening of token `t`'s activation block scale.
* `ddx = fl(d_r * dx_t)` (one IEEE-754 round-to-nearest-even multiply; no
  reassociation into `(isum*d)*dx`).
* `prod = fl(f32(isum) * ddx)` (one rounding; `f32(isum)` is exact because
  |isum| < 2^24, and `vcvtq_n_f32_s32::<4>(isum16)` is exact because dividing
  by 16 is an exponent adjustment on a value with < 24 significant bits and
  the integer is a multiple of 1/16 representable in f32).
* `acc_0 = fl(0.0 + prod_0)`; `acc_b = fl(acc_{b-1} + prod_b)` for `b ≥ 1`
  (separate multiply and add, **no FMA**), in ascending `b` order.
* Output bits = bits of `acc_{nb-1}`.

This is exactly what the current aligned kernel computes
(`backends/aarch64/src/neon.rs:2107-2130`): `group_sum_q4x4` is the exact
×16 integer sum (`:1987-1997`), `scaled16_to_f32` is `vcvtq_n_f32_s32::<4>`
(`:233-235`), `vmulq_n_f32(blk.d, dx)` is `ddx`, `vmulq_f32` is `prod`, and
`vaddq_f32(prev, ...)` is `acc_b` (`:2119-2125`); `q4x4_row` uses the same
expression with scalar f32 `acc` (`:2011-2023`). The current Q4_0x4 kernel
is itself tested bit-identical to the plain Q4_0 kernel and scalar
(`backends/aarch64/src/tests.rs:1028-1078`). SOURCE VERIFIED.

The new kernel preserves this per-output sequence **independent of token/
weight-row blocking** because:

1. Each lane `r` of token `t`'s accumulator is updated with the same
   `isum → ddx → prod → add` sequence at each block `b` in the same ascending
   order; blocking only changes which register holds it and which other
   independent outputs are computed between two updates. Operations on
   different `(t, r)` lanes are independent; IEEE-754 rounding is per
   operation, so interleaving them cannot change them.
2. Integer block sums may be grouped differently (`sdot` chains into
   partial vectors then `vaddq_s32`), but integer addition modulo 2^32 is
   associative and no overflow is possible under the bounds above;
   `isum` is exact regardless of grouping.
3. The f32 operations stay explicit: use `vaddq_f32(acc, vmulq_f32(...))`
   and `vmulq_n_f32(d, dx)` (never `vfmaq_f32`/`vmlaq_f32` for this product,
   never reorder `d*dx` into `(isum*d)*dx`, never merge block scale into a
   pre-scaled accumulator). Rust's default FP semantics do not contract
   mul+add into FMA; the implementation must not enable fast-math/FMA
   intrinsics for these lanes.
4. The existing alignment rule is kept: only full aligned groups take the
   vector path; tail/unaligned rows use the existing `q4x4_row` path with the
   same per-row arithmetic; weight/activation bytes are not reinterpreted as
   Q8_0 (C21-5).

Tests will prove this empirically by comparing **bit patterns**
(`to_bits()`) of every output element, not tolerances, across the replaced
kernel, the legacy kernel (kept test-only) and scalar/Q4_0 paths.

### 3.3 Activation quantization and tile sharing

No re-quantization is introduced. The existing `QuantizeRowQ8_0` node
quantizes each activation row once per chunk into the session `q8` scratch
and every matmul node reading that tensor consumes the same `q8` rows
(citations in §1.2). The new GEMM reads those rows. Because all 4 weight
rows in a group and all projections sharing that `q8` buffer see the same
quantized bytes and scales, no numerics change.

If profiling after implementation shows activation loads (not SDOT) dominate
the tile, a follow-up may build a 4-token interleaved Q8_0 view in existing
scratch once per token tile and share it across weight groups; that would
only permute bytes produced by the unchanged `quantize_row_q8_0` (same bytes,
same scales) and must be gated by the same bit-identical tests. It is
**not** part of the first implementation because it requires extra scratch
plumbing (`q8` size/layout) and the current activation quantization is
already shared.

### 3.4 Tails

* **Token tail** (`tokens % T != 0`): the kernel's `t0` loop handles a final
  partial tile (`t0 < tokens`, `tile = min(T, tokens - t0)`). The fast path
  can be specialized for `tile == 4` (fully unrolled 4-token block loop) and
  for `tile = 1..3` either process the remaining tokens with the existing
  per-token path (`q4x4_row` or a loop of `group_sum_q4x4` per token) or the
  same vector code with predicated token count. Both use the same per-output
  operations from §3.2. A 128-token prompt with 16-token chunks has no token
  tail; tests must cover `tokens = 1,2,3,4,5,7,8,15,16,17,33` (existing test
  already uses 1, 3, 17).
* **Row tail** (`rows % 4 != 0`, or a row range not aligned to a 4-row group,
  or rows past `w.rows()/4*4`): keep the current condition
  `r.is_multiple_of(4) && r + 4 <= full && idx + 4 <= row_count`
  (`neon.rs:2105-2107`) and route everything else to the existing
  `q4x4_row` per-row path (`:2006-2026`, `:2133-2139`). Pool tasks are
  already aligned to 4-row groups except the last task that may own the
  matrix tail (`lib.rs:4495-4505`, `:4519-4538`), so tails stay unchanged.

### 3.5 Pool split, scratch and allocation

* Keep `matmul_pooled` (`crates/inference-core/src/lib.rs:4464-4543`) row
  splitting unchanged: tasks remain groups of 4 rows aligned to `ROW_GROUP`,
  with the same `staging` buffer and `AtomicU32` output transfer. The new
  kernel's output layout is unchanged (`out[t * rows_len + i]`), so row
  independence and bit-identical results across any split follow from
  per-output arithmetic; tests must include unaligned ranges as the existing
  test does (`backends/aarch64/src/tests.rs:1055-1075`).
* Scratch: zero allocation per call; stack arrays (`acc`, `lo/hi`, temp
  vectors) only. The existing session `staging` buffer is unchanged and
  sized by `Session::plan`/`LlamaLayout` (`crates/inference-core/src/lib.rs:4660-4700`),
  so `Session::plan` byte counts do not change.
* Do not remove the staging copy or change task sizes in this kernel step;
  those would alter pool overhead and need their own A/B. Note as follow-up
  candidate: with `T=4`, tasks could process multiple row groups per
  `kernel.matmul` call if the 64-f32 stack buffer/sizing were revisited, but
  that is out of scope for G1 and not required for bit-identity.

### 3.6 Implementation notes for `neon.rs`

* Keep `group_sum_q4x4` semantics but add a helper that lets the caller pick
  independent partial accumulators, e.g. `group_sum_q4x4_2chains` returning
  two `int32x4` partial sums from `lo[0..2]`/`lo[2..4]` and `hi[0..2]`/
  `hi[2..4]` then `vaddq_s32`; or compute all four pairs independently per
  token and `vaddq_s32` them. Each `sdot_lane!` already emits
  `sdot acc.4s, w.16b, x.4b[lane]` with `options(pure, nomem, nostack)`
  (`neon.rs:1912-1929`); keep those options and `target_feature` gates
  (`neon,dotprod`).
* Unroll the 4-token inner loop manually (`for t in 0..4` with a const tile
  and separate variables or a fixed `[float32x4_t; 4]` array) so LLVM can
  interleave the four tokens' independent SDOT chains and scale math; do not
  rely on a dynamic `tile` loop unrolling. Keep a separate fallback for
  `tile < 4`.
* Preserve `prev = if b == 0 { vdupq_n_f32(0.0) } else { acc[t] }` (or
  initialize to +0.0 and still perform `vaddq_f32(0.0, prod)` at `b == 0`)
  exactly as `neon.rs:2118-2125` to match signed-zero behavior.
* Keep `#[target_feature(enable = "neon,dotprod")]` and `unsafe` safety
  comments; no new `unsafe` outside existing NEON intrinsics/asm macro.

## 4. Expected gain (ESTIMATE) and A/B gate

### 4.1 Estimate (ESTIMATE, not measured)

From the single-worker sample, matmul is ~72% of Qwen3.5 prefill CPU time
(§2.5). If register blocking + independent SDOT chains gives a 1.5-2.0×
kernel speedup (typical for removing an 8-deep SDOT chain and register
pressure with 4-token blocking; not measured), Amdahl gives
`1 / ((1-0.72) + 0.72/gate)`:
* kernel 1.5× -> `1 / (0.28 + 0.48) = 1.32×` prefill;
* kernel 2.0× -> `1 / (0.28 + 0.36) = 1.56×` prefill.
With 4 workers the 24% pool wait/spin fraction cannot be removed by this
kernel, so the realistic wall-clock estimate is **1.15-1.35× on Qwen3.5**
and **1.1-1.3× on SmolLM2** (SmolLM2 has relatively more attention and pool
overhead). If Phase 20's 0.58× Qwen3.5 ratio held, that would move it to
roughly 0.67-0.78×; closing the rest needs pool-overhead and/or DeltaNet
work (ESTIMATE). No number in this paragraph is a measurement; the gate is
§4.2.

### 4.2 Exact A/B gate

All gates run on the same host, release build, quiet host (record
`uptime` before/after), `--workers 4`, `$P` = 128-token prompt from §2.1;
both models (`qwen3.5-0.8b-q4_0`, `smollm2-135m-q4_0`). A = pre-change commit
binary, B = post-change commit binary (same flags).

1. **Kernel bits (unit, PASS required):** extend
   `backends/aarch64/tests` with a test asserting `to_bits()` equality of
   every output for the new kernel vs legacy Q4_0x4 kernel vs plain Q4_0
   kernel vs scalar, over rows/cols/token/range matrix including aligned and
   unaligned ranges, row tails, token counts `1..=17,33`, and a 4-worker
   row-split shape. FAIL on any bit difference.
2. **Tokens identical (end-to-end, PASS required):**
   ```sh
   ./target/release/bmllm-{A,B} run --model models/<m>.gguf --prompt "$P" \
     -n 128 --workers 4 --print-token-ids
   ```
   Compare the printed token-id arrays byte-for-byte (and on the Phase 20
   prompts: 25-token and 120-token prompts). FAIL on any difference.
3. **Logits bytes identical (end-to-end, PASS required):** compare the
   complete `session.logits()` bit patterns after prefilling the 128-token
   prompt with 4 workers (and after each of 4 greedy decode steps) in a
   hosted test (`platform/hosted/tests/`, using `ThreadPool::new(4)` like
   `platform/hosted/tests/attention_pooled_parity.rs:50-90`) between the new
   repacked path and the unchanged plain Q4_0 (`--no-repack`) path, plus a
   temporary old-vs-new logits byte dump at 128 tokens; the unit test in (1)
   and the existing `crates/inference-core/tests/q4_0x4_repack.rs` establish
   that plain Q4_0 equals the legacy Q4_0x4 path. FAIL on any byte mismatch.
4. **Prefill throughput (PASS required):** run `bmllm run --prompt "$P" -n 0
   --workers 4` alternating A/B/A/B... at least 5 measured runs each (10
   total per model; discard nothing; record all runs). PASS requires the
   median prefill tok/s of B > A on both models and **>= 1.20× on Qwen3.5**
   (the primary target; 1.10× floor on SmolLM2); if below, inspect kernel
   timing and try `T=8`/loop-order variant before accepting. Also run
   `bmllm bench --prompt-tokens 128 --gen 0 --workers 4 --reps 5 --warmup 1`
   A vs B as a plain-Q4_0 regression guard (median must not drop beyond
   noise; report numbers).
5. **llama.cpp ratio:** re-measure with the pinned CPU-only build mentioned
   in the G2 correction to §0
   (`$REPO/tools/models/.cache/llama.cpp/build-cpu/bin/llama-bench`,
   `5f5aa6d`, `-DGGML_BLAS=OFF -DGGML_METAL=OFF -DGGML_ACCELERATE=OFF
   -DGGML_NATIVE=ON`) using
   `llama-bench -m <model> -p 128 -n 128 -t 4 -r 5` against the same B
   binary; record host load with the ratio.
6. Record commands, host load, all raw runs, medians, token/logits hashes in
   the updated `docs/phase21/prefill-gemm.md` (PASS/FAIL per gate).

## 5. Implementation step list (next code step(s))

1. **Kernel** — `backends/aarch64/src/neon.rs`
   * Add the register-blocked `T`-token × 4-weight-row kernel helper
     (const `Q4X4_TILE_T: usize = 4`), independent SDOT chains, exact §3.2
     f32 sequence, token tile/tail and row/group alignment fallback to
     `q4x4_row`; route `matmul_q4_0x4_sdot` (or a new function called from
     it) through it. Keep the old body as `#[cfg(test)]
     matmul_q4_0x4_sdot_legacy` for differential tests.
2. **Kernel unit tests** — `backends/aarch64/src/tests.rs`
   * Add `q4_0x4_gemm_bit_identical_to_legacy_q4_0_and_scalar` (see gate 1),
     including `tokens` in `[1,2,3,4,5,7,8,15,16,17,33]`, row counts with
     tails (e.g. 4,7,13,37,64), cols multiples of 32 (32..1024), ranges
     `0..rows`, `1..rows`, `rows/2..rows`, and both `neon,dotprod` and
     missing-dotprod paths (Q4_0x4 fallback). Assert `to_bits()` equality.
3. **End-to-end parity tests** — new
   `platform/hosted/tests/prefill_gemm_parity.rs` (and/or extend
   `platform/hosted/tests/attention_pooled_parity.rs`)
   * Use `ThreadPool::new(4)`; load `models/qwen3.5-0.8b-q4_0.gguf` and
     `models/smollm2-135m-q4_0.gguf` (skip when absent unless
     `BMLLM_REQUIRE_MODELS=1`, matching existing test convention); prefill the
     128-token prompt; compare `logits()` `to_bits()` and greedy tokens
     between repacked (default) and `--no-repack`/plain Q4_0 model with the
     same backend/pool; include 4 decode steps. Keep the existing
     `crates/inference-core/tests/q4_0x4_repack.rs` tests green.
4. **Benchmark/profile recording** — `docs/phase21/prefill-gemm.md`
   * Run §4.2 gates (old/new binary A/B, `bmllm bench` regression guard,
     `--op-profile` and `sample` before/after), record commands, host load,
     medians, all runs, token/logits hashes, PASS/FAIL per gate; update §4.1
     with measured speedup and re-state llama.cpp ratio as PENDING if the
     pinned CPU-only build is still absent.
5. **Needed change elsewhere (not edited in G1, report to coordinator)**
   * `crates/compute/src/timing.rs`: override `delta_net_step` (and any
     other Backend methods omitted by `TimingBackend`) to forward to
     `self.inner` so `--op-profile` does not substitute the scalar default;
     otherwise Qwen3.5 profile timing/behavior is misleading.
   * Optional later step: investigate `matmul_pooled` staging/pool wait
     overhead (24% of 4-worker samples) and SmolLM2 attention share; not
     part of this kernel.

## 6. G2 implementation and gate results (HOST TESTED)

G2 implemented §5 steps 1–3. Base before the change: `phase21` at `f69be5d`
(`p21/g` branch); G1 line numbers in §1 that point below the Q4_0x4 section of
`backends/aarch64/src/neon.rs` refer to that pre-G2 tree — the legacy kernel
now lives at `backends/aarch64/src/neon.rs:2421` and the new kernel at
`:2077-2400`.

### 6.1 What changed

* `backends/aarch64/src/neon.rs`:
  * `Q4X4_TILE_T = 8` (`:2081`). The register-blocked kernel uses named
    accumulator variables (`gemm_q4x4_tile8` `:2210`, `gemm_q4x4_tile4`
    `:2180`, tiny tail tiles `:2108`/`:2129`/`:2153`) so LLVM keeps all
    accumulators in NEON registers across the block loop instead of the old
    `[float32x4_t; 16]` array (which the pre-G2 disassembly loaded/stored in
    memory per token per block). The per-token macro `q4x4_acc_token!`
    (`:2087`) issues the same `group_sum_q4x4` integer sum, `scaled16_to_f32`
    (`/16` exact), `vmulq_n_f32(d, dx)`, `vmulq_f32`, `vaddq_f32` sequence as
    the legacy path (no FMA). `gemm_q4x4_group` (`:2258`) tiles tokens in
    `Q4X4_TILE_T` chunks with `4/3/2/1`-token tails; `matmul_q4_0x4_sdot`
    (`:2361`) keeps the old 16-token `MATMUL_BATCH` outer tile, aligned
    4-row-group condition and `q4x4_row` tail/unaligned fallback. The old
    body is retained as `#[cfg(test)] matmul_q4_0x4_sdot_legacy` (`:2421`)
    for differential tests. SOURCE VERIFIED.
  * `Q4X4_TILE_T` experiments: `T=4` (`0.917x` / `0.928x` prefill median vs
    A on Qwen3.5/SmolLM2 in a 5-pair alternating run at load ~2.3–2.6) and
    `T=8` (below) both missed the 1.20x target; `T=16` was also built and
    measured (`kbench` hot 165.5 vs A 162.9 GMAC/s, sweep 155.5 vs 150.3 at
    load ~4.5; prefill paired median 1.02x Qwen / 1.086x Smol at load
    ~4.8–5.0) and was not materially better; the committed kernel keeps
    `T=8` for lower register pressure and code size. HOST TESTED.
* `backends/aarch64/src/tests.rs`: new
  `q4_0x4_gemm_bit_identical_to_legacy_q4_0_and_scalar` (`:1087`) covering
  tokens `[1,2,3,4,5,7,8,15,16,17,33]`, shapes
  `[(4,32),(7,64),(13,96),(64,256),(37,1024)]`, ranges `0..rows`, `1..rows`,
  `2..min(6,rows)`, `rows/2..rows`, comparing `to_bits()` against the
  legacy kernel, plain Q4_0, scalar Q4_0x4 and the no-DotProd fallback.
* `platform/hosted/tests/prefill_gemm_parity.rs`: new end-to-end test with
  `ThreadPool::new(4)` over the 128-token prompt and 4 greedy decode steps,
  comparing repacked Q4_0x4 vs plain Q4_0 logits bit patterns and tokens on
  both models (`smollm2_q4_0x4_prefill_gemm_bit_identical`,
  `qwen35_q4_0x4_prefill_gemm_bit_identical`).
* No other files changed. `backends/aarch64/src/lib.rs` still does not
  dispatch on `i8mm` (header `lib.rs:22` says I8MM is ignored); see §6.4.

### 6.2 Gate 1–3: bit identity (PASS)

* Gate 1 — `cargo test -p backend-aarch64`: **19 passed, 0 failed**
  (`q4_0x4_gemm_bit_identical_to_legacy_q4_0_and_scalar` passed along with
  all 18 existing tests). PASS.
* Gate 2 — token ids identical on 128-token prompt with 128 generated tokens,
  `--workers 4 --print-token-ids`; A (`f69be5d` binary) vs B (this change):
  * Qwen3.5 0.8B: `cmp` identical, md5 `15b5e2032abc99fc8b3a47ec1cbfdb70`
    both.
  * SmolLM2 135M: `cmp` identical, md5 `d92c4c4f80a67ec39ae91dbb28e529ff`
    both.
  PASS.
* Gate 3 — `cargo test --release -p platform-hosted --test prefill_gemm_parity -- --nocapture`:
  **2 passed**. Logits FNV-1a bit-hashes (prefill + 4 greedy steps):
  * SmolLM2: `[26003900f865e022, 4ed02d40092a6d26, 279d158965d0aed9, a54780ec52e6e564]`,
    tokens `[7462, 3772, 20654, 20654]`.
  * Qwen3.5: `[5566a8fc7ac6fae1, 4640f0d6ad77c7b9, f5d7e98f46a80d66, d0f607483ca070aa]`,
    tokens `[11292, 5600, 799, 1330]`.
  Repacked and plain paths matched bit-for-bit. The direct "old-binary vs
  new-binary logits dump" mentioned in §4.2 was not produced separately (the
  hosted CLI prints token ids, not logits); equality to the old binary
  follows exactly from the transitive chain: gate 1 proves the new kernel's
  every output is bit-identical to the legacy Q4_0x4 kernel, the plain Q4_0
  path and all other code are unchanged between A and B, and the pre-existing
  `q4_0x4_repack` test establishes plain Q4_0 == legacy Q4_0x4 logits. PASS
  by that proof and the bit-for-bit tests above.
* Additional release visibility tests:
  * `cargo test --release -p inference-core --test q4_0x4_repack`:
    4 passed.
  * `cargo test --release -p platform-hosted --test parity --test engine_parity`:
    parity 1 passed (24 vectors, max |logit diff| 0.412776), engine_parity
    3 passed.
  * `cargo test --release -p inference-core --test qwen35_parity`:
    4 passed with the f16 fixture absent and skipped (2 q4_0 vectors checked,
    q4_0-think 128/128); under `BMLLM_REQUIRE_MODELS=1` the two f16-requiring
    tests fail only with "missing qwen35 f16 model" (no
    `models/qwen3.5-0.8b-f16.gguf` fixture present in this worktree), not a
    numerical failure. PASS for available fixtures; f16 coverage BLOCKED
    (missing fixture).
  * `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`:
    PASS.
  * `tools/ci/nostd.sh all`: **6/6 PASS** (`no-std-core`, `kernel-clippy`,
    `qemu-virt-clippy`, `alioth-clippy-build`, `alioth-kernel-clippy`,
    `kernel-build`).

### 6.3 Gate 4: throughput (FAIL — target not met)

Host load was high from other projects during the final gate (the box was
also running a qemu-system-aarch64 and rustc from other work); numbers below
are noisy and are reported in full rather than cherry-picked.

Command: `bmllm-{A,B} run --model models/<m>.gguf --prompt "$P" -n 0
--workers 4`, 7 alternating pairs (order AB then BA alternating), A =
`f69be5d` binary, B = G2 binary with `Q4X4_TILE_T=8`.

`start: 9:34 load averages: 8.13 6.46 4.93`, `end: 9:35 load averages: 8.05
6.53 4.98`.

| model | A runs (tok/s) | A median | B runs (tok/s) | B median | B/A median |
|---|---|---|---|---|---|
| Qwen3.5 0.8B | 284.92, 203.10, 209.16, 231.69, 236.15, 349.78, 402.27 | 236.15 | 287.68, 238.65, 231.11, 225.39, 276.23, 357.20, 451.07 | 276.23 | 1.170 (paired median 1.105) |
| SmolLM2 135M | 1807.33, 1661.75, 1593.18, 1471.45, 1575.20, 1738.63, 1822.48 | 1661.75 | 1859.97, 1924.05, 1493.64, 1557.82, 1748.26, 1779.79, 1820.04 | 1779.79 | 1.071 (paired median 1.029) |

Gate 4 requirement was `>= 1.20x` Qwen3.5 and `>= 1.10x` SmolLM2; the
paired medians are 1.105x and 1.029x (medians-of-medians 1.170x and 1.071x
on this loaded host), so **FAIL**. Earlier paired runs at lower load gave
Qwen ~1.02x / Smol ~1.086x for a T=16 build and T=4 was slower (~0.92x), so
the honest expected gain of the SDOT register-blocking change is ~0–5%
prefill, far below the 1.20x target.

Plain-Q4_0 regression guard (`bmllm bench --prompt-tokens 128 --gen 0
--workers 4 --reps 5 --warmup 1`, 3 alternating A/B runs at load 5.6–6.0):
A medians `94.699, 94.919, 124.220 ms` (1351.65, 1348.52, 1030.43 tok/s);
B medians `91.948, 113.023, 122.254 ms` (1392.09, 1132.52, 1047.00 tok/s) —
no regression message derivable under this load noise; no plain-path code
changed and `bmllm bench` does not execute Q4_0x4 (§2.1).

**Kernel-level evidence (why gate 4 cannot reach 1.20x with SDOT):**
* `bmllm kbench --model models/smollm2-135m-q4_0.gguf` (3 alternating A/B
  runs, load ~3.7): A hot `155.34/155.34/158.24 GMAC/s`, sweep
  `147.00/148.07/150.44 GMAC/s`; B hot `152.42/154.43/152.28 GMAC/s`, sweep
  `150.72/152.07/148.90 GMAC/s`. The old and new kernels are within noise;
  both are at the SDOT ceiling.
* Raw instruction microbenchmark (temporary `clang -O2 -march=armv8.6-a+dotprod+i8mm`
  C program, not committed): 8 independent SDOT chains = **166.74 GMAC/s**,
  1 serial chain = 23.71 GMAC/s (≈3-cycle SDOT latency), 8 SMMLA chains =
  189.38 GMAC/s. The pre-G2 kernel already measured 162.5 GMAC/s hot, i.e.
  ~97% of the SDOT throughput ceiling; the new kernel removes the stack
  accumulator traffic but the SDOT instruction count per MAC is fixed at
  8 SDOTs per 4 weight rows × 32 cols × 1 token. llama.cpp's prefill speed
  comes from its NEON+i8mm `4x8` `smmla` path (`ggml_gemm_q4_0_4x8_q8_0`,
  local checkout `$REPO/tools/models/.cache/llama.cpp/ggml/src/ggml-cpu/arch/arm/repack.cpp:3323`,
  selected when `ggml_cpu_has_neon() && ggml_cpu_has_matmul_int8()` in
  `repack.cpp:4984-4989`). Using `smmla` with the existing Q4_0x4 layout is
  possible only with additional in-register permutation and **requires a
  runtime `i8mm` dispatch in `backends/aarch64/src/lib.rs`** (outside this
  step's files; `lib.rs:22` currently says no I8MM path exists). That is the
  recommended next step for the 1.20x target.

### 6.4 Gate 5: llama.cpp ratio (measured; high-load caveat)

Pinned source and build:
`$REPO/tools/models/.cache/llama.cpp/build-cpu/bin/llama-bench`
(`version: 1.1.1-dev (build 1, commit 5f5aa6d)`, CPU-only flags in
`CMakeCache.txt`). Command: `llama-bench -m models/<m>.gguf -p 128 -n 128
-t 4 -r 5 -o md`, run at load `8.49 6.59 4.99` (just after the gate-4 batch):

| model | llama.cpp pp128 |
|---|---|
| Qwen3.5 0.8B Q4_0 | 560.94 ± 8.74 tok/s |
| SmolLM2 135M Q4_0 | 2069.57 ± 35.29 tok/s |

Earlier same-day run at load ~4.5–4.8 gave `610.78 ± 16.13` (Qwen3.5) and
`3800.03 ± 10.09` (SmolLM2); Phase 20's low-load pinned CPU-only measurement
was `787.77 ± 5.23` and `3695.39 ± 34.87` (`docs/phase20/cpu-optimization.md:64-67`).
The measured ratio against the same-session high-load B medians (Qwen 276.23
/ 560.94 = 0.49; Smol 1779.79 / 2069.57 = 0.86) is dominated by shared-host
load and is not a stable equivalence claim; it is recorded as HOST TESTED
with load caveat. A second run while another process held qemu/duet loads
(`load 3.17 -> 5.11`) gave `327.68 ± 42.44` (Qwen3.5 pp128) and
`1507.18 ± 171.52` (SmolLM2 pp128), and the 5-pair gate-4 rerun at that load
gave A/B medians 727.7/712.4 ms (Qwen3.5, 1.021x) and noisy SmolLM2 runs
(A 1324.6 / B 1501.2 tok/s median, paired median 0.983x); all confirm the
host was not quiet. The Phase 20 low-load ratio (~0.58–0.60) remains the
reference until a quiet-host A/B is run.

### 6.5 Open items after G2

1. Gate 4 target (1.20x Qwen3.5 prefill) is **not met** by the SDOT kernel;
   root cause is SDOT throughput saturation (raw ceiling 166.7 GMAC/s, old
   kernel 162.5 GMAC/s). Recommended follow-up: add `i8mm` feature dispatch
   in `backends/aarch64/src/lib.rs` and an SMMLA Q4_0x4 kernel in `neon.rs`
   (with in-register `zip` permutation of the existing 4-row/8-col blocks;
   integer sums stay exact and f32 block order unchanged so bit-identity
   tests apply), then re-run this gate on a quiet host. Requires approving
   `lib.rs` edit outside G2 file scope.
2. `crates/compute/src/timing.rs` still omits `delta_net_step` forwarding
   (§2.4) — separate needed change.
3. qwen35 f16 parity fixture is missing in the worktree; strict
   `BMLLM_REQUIRE_MODELS=1` run fails on missing file only. Provide the
   fixture or run with default skip.
4. Host load was high during final throughput/llama.cpp gates; re-run on a
   quiet host before treating ratios as final.

## 7. G3 software prefetch in decode matvec kernels (HOST TESTED, REVERTED — negative result)

G3 tried software prefetch (`prfm pldl1keep` / `prfm pldl2keep`) in the
decode matvec kernels of `backends/aarch64/src/neon.rs`:
`matvec_q4_0x4_sdot` (aligned 4-row group), `matvec_q8_0_sdot` (4-row loop)
and `matvec_q4_0_sdot` (4-row loop). A `prefetch_weight` helper issued a
prefetch of the weight block `MATVEC_PREFETCH_DISTANCE` blocks ahead (the
distance const was swept at `1`, `2` and `4`; `matvec_q4_0x4_sdot` issues
one 72-byte-group prefetch per block, the plain Q8_0/Q4_0 4-row loops issue
one per row per block). Prefetch is architecturally a hint, so output bits
cannot change; `cargo test -p backend-aarch64` ran **19 passed, 0 failed**
with the prefetch code present, and **19 passed, 0 failed** after reverting.
No `backends/aarch64/src/tests.rs` change was needed.

Measurement command (decode only; fixed prompt, greedy, 128 decode steps):
`bmllm-{A,B} run --model models/<m>.gguf --prompt "The history of computing."
-n 128 --workers 4`, parsing the `decode: ... tok/s` line; alternating pairs
(AB then BA alternating), 7 pairs per model, host load recorded per run with
`sysctl -n vm.loadavg`. A = binary built from the current tree before G3
(`a4d0ec3`, md5 `43e56e47585c0ea4c46192cbccee41b1`), B = G3 binary.

### 7.1 Quick distance sweep (3 alternating pairs per model, workers 4)

Host load was ~2.2–2.4 during the sweep. Paired median ratios (B/A):

| variant | Qwen3.5 Q4_0 | SmolLM2 Q4_0 | SmolLM2 Q8_0 |
|---|---|---|---|
| L1, distance 1 | 0.999 | 1.001 | 0.993 |
| L1, distance 2 | 0.996 | 1.008 | 0.998 |
| L1, distance 4 | 1.001 | 0.985 | 0.992 |
| L2, distance 4 | 0.996 | 0.995 | 0.988 |

None reached the 1.02 paired-ratio threshold. Distance 4 with L1 was chosen
as the candidate B for the full 7-pair gate (it was neutral/least harmful
in the single-thread quick check; see §7.3).

### 7.2 Full gate: workers 4, 7 alternating pairs

Load per run was 2.89–3.40 (median 3.17) across the workers-4 gate; every run
below is shown as `A / B tok/s @ load`:

* **Qwen3.5 0.8B Q4_0**: median A 144.40, median B 143.88 tok/s; ratio of
  medians 0.996, paired median 0.995.
  Pairs: `144.98/144.36 @2.89,3.22`; `144.40/144.62 @3.22,3.22`;
  `145.08/144.25 @3.22,3.28`; `144.66/143.75 @3.28,3.28`;
  `144.26/142.40 @3.28,3.28`; `144.20/143.88 @3.10,3.10`;
  `144.33/143.55 @3.10,3.10`.
* **SmolLM2 135M Q4_0**: median A 809.11, median B 812.38 tok/s; ratio of
  medians 1.004, paired median 1.003.
  Pairs: `802.63/815.66 @3.17,3.17`; `812.72/813.51 @3.17,3.17`;
  `805.56/826.78 @3.17,3.17`; `804.75/806.94 @3.17,3.17`;
  `813.92/806.77 @3.17,3.17`; `810.29/812.38 @3.17,3.17`;
  `809.11/798.38 @3.17,3.17`.
* **SmolLM2 135M Q8_0**: median A 482.06, median B 479.27 tok/s; ratio of
  medians 0.994, paired median 0.993.
  Pairs: `484.87/481.06 @3.17,3.17`; `482.06/476.34 @3.17,3.17`;
  `485.10/475.38 @3.17,3.40`; `481.15/478.87 @3.40,3.40`;
  `479.95/483.01 @3.40,3.40`; `478.91/483.18 @3.40,3.40`;
  `482.41/479.27 @3.40,3.40`.

### 7.3 Single-thread decode A/B (`--workers 1`, 7 alternating pairs)

Load per run was 2.67–3.40 (median 2.73).

* **Qwen3.5 0.8B Q4_0**: median A 106.53, median B 105.42 tok/s; ratio of
  medians 0.990, paired median 0.990. Pairs `A/B @ load`:
  `105.89/104.87 @3.40,3.40`; `106.63/105.42 @3.20,3.20`;
  `106.53/105.97 @3.20,3.03`; `107.17/105.83 @3.03,3.03`;
  `106.29/105.81 @3.03,2.86`; `106.70/105.17 @2.86,2.86`;
  `104.59/105.41 @2.88,2.88`.
* **SmolLM2 135M Q4_0**: median A 598.77, median B 603.61 tok/s; ratio of
  medians 1.008, paired median 0.972. Pairs:
  `621.35/597.32 @2.88,2.88`; `594.78/617.20 @2.88,2.88`;
  `625.26/607.51 @2.88,2.88`; `596.68/603.61 @2.73,2.73`;
  `585.80/567.88 @2.73,2.73`; `609.05/585.75 @2.73,2.73`;
  `598.77/605.86 @2.73,2.73`.
* **SmolLM2 135M Q8_0**: median A 395.43, median B 387.65 tok/s; ratio of
  medians 0.980, paired median 0.980. Pairs:
  `400.53/388.77 @2.73,2.73`; `399.91/390.13 @2.73,2.73`;
  `395.43/387.65 @2.73,2.73`; `395.34/392.77 @2.73,2.73`;
  `398.41/385.68 @2.67,2.67`; `369.20/373.83 @2.67,2.67`;
  `373.24/375.67 @2.67,2.67`.

### 7.4 Verdict and action

The keep criterion was: B wins the median on at least two of the three
models with paired ratio > 1.02. **FAIL**: with 4 workers the paired medians
are 0.995 (Qwen3.5), 1.003 (SmolLM2 Q4_0) and 0.993 (SmolLM2 Q8_0); with 1
worker they are 0.990, 0.972, 0.980 (medians-of-medians 0.996/1.004/0.994
and 0.990/1.008/0.980 respectively). Per the gate, the prefetch code was
reverted (`backends/aarch64/src/neon.rs` is back to `a4d0ec3`, no code or
test changes remain from G3); this section is the only committed change.

Reading: the decode kernels are large sequential weight streams already
served by the hardware prefetcher and/or are bandwidth/SDOT-bound; issuing
four PRFM hints per block adds instruction overhead without hiding
additional memory latency, and both 4-worker and single-thread measurements
are neutral-to-slightly-negative. G3 is therefore a negative result; no
prefetch code is kept. `cargo fmt --all --check`, `cargo clippy --workspace
--all-targets -- -D warnings` and `tools/ci/nostd.sh all` (6/6 PASS) were
re-run on the reverted tree before committing this section.

## 8. G5 runtime-detected FEAT_I8MM SMMLA prefill path (HOST TESTED, REVERTED — negative result)

G5 prototyped a runtime-detected FEAT_I8MM (`SMMLA`) Q4_0x4 prefill path in
`backends/aarch64`, verified bit identity, and measured A/B. The change was
**not kept**: on this Apple M5 host SMMLA has the same integer MAC throughput
as SDOT per issue slot while requiring extra token-pair permutation work, so
the SMMLA path is ~10% slower end-to-end and the gate `B >= 1.15x median on
Qwen3.5` fails. All prototype code and test edits were reverted
(`backends/aarch64/src/{lib.rs,neon.rs,tests.rs}` are back to `0d49d92`); only
this section is committed. No weight repack variant, `GgmlType`, ledger or
memory-accounting change was made or kept.

### 8.1 Runtime feature detection observation

* The hosted platform already reports `i8mm` from
  `std::arch::is_aarch64_feature_detected!("i8mm")`
  (`platform/hosted/src/lib.rs:129-138`, line 136) and fills
  `CpuFeatures::i8mm` (`crates/platform-api/src/lib.rs:53`). SOURCE VERIFIED.
* `CpuFeatures::default()` has `i8mm: false` (`platform-api`, derived field
  default), so no_std platforms that do not explicitly supply the capability
  report it absent. `platform/qemu-virt/src/cpu.rs:98-114` decodes
  `i8mm` from `ID_AA64ISAR1_EL1[55:52]` (explicit hardware ID register);
  `kernel/src/selftests.rs:254-263` asserts the QEMU Cortex-A76 sample has
  `i8mm=false` and that the bit comes from ISAR1, not ISAR0. Alioth's
  Cortex-A77 has no i8mm (POCO F3 keeps the SDOT kernel), and the SoCs named in the plan (OnePlus 13 / S23 FE) are the intended i8mm targets; no physical
  i8mm device was available or touched here (PENDING). SOURCE VERIFIED /
  PENDING.
* Prototype dispatch (reverted): `Aarch64::i8mm()` required `dotprod &&
  features.i8mm`; `matmul` routed `GgmlType::Q4_0x4` to the new
  `neon::matmul_q4_0x4_i8mm` before the SDOT arm, and the `lib.rs` header was
  updated. The no_std/kernel build compiled the i8mm function but never
  selected it without the capability flag; `tools/ci/nostd.sh all` was
  **6/6 PASS** with the prototype, including `kernel-clippy` and
  `kernel-build` (the kernel's Cortex-A76/QEMU decode reports `i8mm=false`).
  The prototype kept the SDOT path untouched.

### 8.2 Prototype kernel and bit identity (PASS)

* Kernel (reverted): `smmla_i32` inline asm (`smmla {r}.4s,{a}.16b,{b}.16b`)
  under `#[target_feature(enable = "neon,dotprod,i8mm")]`; an 8-token ×
  4-weight-row tile built the 2-token × 2-row SMMLA tiles with in-register
  `zip`/`mov.d` from the **existing** `Q4_0x4` layout (no weight repack):
  weight 4-byte row chunks zipped into 2-row × 8-column operands, activation
  rows of a token pair zipped into `Vn = [tokenA 8 elems, tokenB 8 elems]`,
  `Vm = [weightRow0 8 elems, weightRow1 8 elems]` (verified against ARM SMMLA
  semantics with a standalone C probe: result lanes are
  `[r0·c0, r0·c1, r1·c0, r1·c1]`). Each 32-element block uses 32 SMMLA
  instructions (four 8-element chunks × two row pairs × four token pairs);
  the exact int32 sums are converted by `scaled16_to_f32` (`/16`), scaled by
  `vmulq_n_f32(d, dx)`, multiplied and added with the same separate
  mul+add/no-FMA ascending-block f32 order as the SDOT kernel. Token tails
  (<8) used the existing SDOT helpers; aligned/tail row rules were unchanged.
  SOURCE VERIFIED for the prototype (now reverted).
* `cargo test -p backend-aarch64` with the prototype: **19 passed, 0
  failed**. The G2 differential test
  `q4_0x4_gemm_bit_identical_to_legacy_q4_0_and_scalar` was extended with a
  host-detected `i8mm` backend path and asserted `to_bits()` equality of
  every output against the SDOT/legacy/plain/scalar paths over the same
  matrix (tokens `1,2,3,4,5,7,8,15,16,17,33`; shapes
  `(4,32),(7,64),(13,96),(64,256),(37,1024)`; aligned/unaligned ranges). PASS.
* `cargo test --release -p platform-hosted --test prefill_gemm_parity --
  --nocapture` with the prototype (host `detect_cpu_features()` has
  `i8mm=true`, so the SMMLA path ran): **2 passed**, logits bit-hashes and
  greedy tokens identical to the SDOT path on the 128-token prompt + 4 decode
  steps:
  * SmolLM2: hashes `[26003900f865e022, 4ed02d40092a6d26, 279d158965d0aed9, a54780ec52e6e564]`,
    tokens `[7462, 3772, 20654, 20654]`.
  * Qwen3.5: hashes `[5566a8fc7ac6fae1, 4640f0d6ad77c7b9, f5d7e98f46a80d66, d0f607483ca070aa]`,
    tokens `[11292, 5600, 799, 1330]`.
  PASS.

### 8.3 Performance measurements (FAIL gate)

**Microbenchmark of the kernels** (`bmllm kbench --model
models/smollm2-135m-q4_0.gguf`, 3 alternating A/B runs; A = `0d49d92`
binary, B = SMMLA prototype binary, same host):

| run | A hot GMAC/s | A sweep GMAC/s | B hot GMAC/s | B sweep GMAC/s |
|---|---|---|---|---|
| 1 | 154.36 | 152.44 | 120.30 | 118.91 |
| 2 | 154.50 | 151.98 | 117.88 | 115.39 |
| 3 | 154.43 | 152.47 | 120.26 | 119.05 |

B is ~0.78x of A on the kernel hot/sweep cases.

**Raw instruction throughput** (temporary C programs, clang
`-march=armv8.6-a+dotprod+i8mm`, not committed):
* 28 independent SMMLA destinations: `4.164 ns/iter`, **215.19 GMAC/s**;
  30 independent SDOT destinations: `2.163 ns/iter`, **221.87 GMAC/s**.
  SMMLA executes half the instructions at half the issue rate, so its MAC
  throughput equals SDOT's on this M5 (SMMLA ≈ 0.97x SDOT), not 2x.
* SMMLA dependency latency: 8 serial SMMLA `12.140 ns/iter` (21.09 GMAC/s);
  two 4-deep chains `5.406 ns` (47.35 GMAC/s); four 2-deep chains
  `2.701 ns` (94.78 GMAC/s); eight 2-deep chains `2.844 ns` for 16
  instructions (180.03 GMAC/s). The kernel's block loop is ~183 instructions
  per 8-token block vs 182 for the SDOT kernel, but replaces 64 SDOTs with
  32 SMMLAs plus 24 token-pair/output `zip`/`mov.d` instructions (and 8
  weight-unzip instructions); the extra permutation and equal MAC/pipe
  throughput make it slower. A weight repack would remove only the 8 weight
  unzip instructions (~4% of block instructions) and would still leave the
  24 activation/output zips, so it was not pursued; no ledger/layout change
  was made.

**End-to-end prefill A/B** (both Q4_0 models; A = `0d49d92` binary, B = G5
prototype with i8mm on; `bmllm run --model models/<m>.gguf --prompt "$P" -n 0
--workers 4`, where `$P` is the 128-token prompt; 7 alternating AB/BA pairs;
load recorded per run from `sysctl -n vm.loadavg`):

Loads per run: 3.86–4.34 (median 4.11); start `load averages: 3.86 3.11
2.58`, end `4.34 3.24 2.63`.

* **Qwen3.5 0.8B Q4_0**: A median **377.24 tok/s**, B median **339.22 tok/s**,
  ratio of medians **0.899**, paired median **0.914**; paired ratios
  `[0.949, 0.894, 0.914, 0.881, 0.893, 0.916, 0.934]`.
  Pairs (`A / B tok/s @ load`): `353.25/335.41 @3.86`; `382.56/341.88 @4.11`;
  `377.24/344.78 @4.11`; `384.91/339.22 @4.11`; `382.59/341.77 @4.11`;
  `361.44/331.20 @4.34`; `360.04/336.28 @4.34`.
* **SmolLM2 135M Q4_0**: A median **1906.49 tok/s**, B median **1750.14
  tok/s**, ratio of medians **0.918**, paired median **0.903**; paired ratios
  `[0.928, 0.943, 0.903, 0.895, 0.869, 0.928, 0.882]`.
  Pairs: `1906.49/1769.82 @4.34`; `1855.02/1750.14 @4.34`;
  `1926.94/1740.28 @4.34`; `1891.43/1693.40 @4.34`; `2036.59/1769.05 @4.34`;
  `1906.02/1769.59 @4.34`; `1923.68/1697.03 @4.34`.

An earlier 7-pair A/B batch (load 2.75–3.39) agreed: Qwen3.5 ratio 0.891
(paired 0.899), SmolLM2 ratio 0.932 (paired 0.926). Gate result: **FAIL**
(B < 1.15x on Qwen3.5; actually ~0.90x).

**Pinned CPU-only llama-bench pp128 in the same session** (after the A/B
batch, load 4.34–4.67):
`$REPO/tools/models/.cache/llama.cpp/build-cpu/bin/llama-bench -m models/<m>.gguf -p 128 -n 128 -t 4 -r 5 -o md`:
Qwen3.5 pp128 **616.86 ± 6.86 tok/s**, tg128 142.42 ± 0.93; SmolLM2 pp128
**2712.99 ± 151.62 tok/s**, tg128 632.34 ± 10.67 (build `5f5aa6d (1)`).
(These are host-load-limited absolute numbers; the A/B is the internal
comparison.)

### 8.4 Verdict and action

Gate criterion: keep only if B >= 1.15x median on Qwen3.5. Measured 0.899x
(Qwen3.5) and 0.918x (SmolLM2) with bit-identical output; **FAIL**. The
prototype code and test changes were reverted (`git checkout` of
`backends/aarch64/src/{lib.rs,neon.rs,tests.rs}`), so the tree is unchanged
from `0d49d92` for code/tests and only this G5 section is committed.

Interpretation (HOST TESTED on Apple M5): SMMLA and SDOT have equal
MAC/issue-slot throughput on this core (215 vs 222 GMAC/s raw peak), and
pairing token rows for SMMLA adds `zip`/`mov.d` instructions that SDOT's
4-row layout avoids; without a pre-interleaved activation layout produced
by inference-core quantization, the SMMLA path cannot beat the existing
SDOT kernel here. llama.cpp's Mac prefill lead therefore does not come from
raw SMMLA pipe throughput alone on this M5; hand-scheduled asm/instruction
mix and/or pre-interleaved activation storage would be the places to look
(ESTIMATE, not proven). On i8mm SoCs with different relative throughput
(the untested physical targets) the experiment can be revisited; the
runtime-detected design and bit-identity proof above are recorded for that
follow-up. No open code question remains for G5 on this host; physical
measurements on i8mm phones are PENDING (not covered by the 2026-12-19
window).

## 9. G6 serial-section parallelism in Qwen3.5 prefill (HOST TESTED, KEPT)

G6 targeted the non-matmul serial portions of the 128-token Qwen3.5 prefill
that limit scaling from 1 to 4 workers. Temporary profiling (not committed;
`platform-api`, hosted `ThreadPool`, Qwen node executors and hosted `main`
were instrumented, then reverted) measured main-thread wall time, pool
dispatch/join wait and dispatch counts per `NodeOp` class on the clean
`a831f03` tree (A binary md5 `15c318b8eea756100869b88504f61cab`). Only the
largest serial consumer loops that measurably improved 4-worker prefill were
parallelised; the implementation is confined to
`crates/inference-core/src/qwen35.rs` plus parity-test updates and this section.

### 9.1 Measure-first profile (before changes)

Host Apple M5, 10 logical CPUs, release build, 128-token prompt, `-n 0`;
loads ~1.9-3.3. `wall` is per-node executor wall time on the main thread,
`pool` is wall time inside `WorkerPool` calls, `wait` is pool join wait.

| op class | 1 worker wall ms | 4 workers wall ms | 4w pool ms | 4w calls | 4w nodes |
|---|---:|---:|---:|---:|---:|
| matmul | 414.025 | 150.475 | 136.308 | 1201 | 1201 |
| delta_net | 79.179 | 32.007 | 30.613 | 144 | 144 |
| attention | 9.983 | 4.047 | 3.593 | 48 | 48 |
| embedding | 0.055 | 0.063 | 0.000 | 0 | 8 |
| rmsnorm | 1.285 | 1.445 | 0.000 | 0 | 385 |
| quantize | 2.392 | 2.688 | 0.000 | 0 | 769 |
| rope | 0.188 | 0.194 | 0.000 | 0 | 48 |
| kvstore | 0.099 | 0.111 | 0.000 | 0 | 48 |
| axpy | 0.493 | 0.586 | 0.000 | 0 | 384 |
| silu_mul | 6.327 | 7.232 | 0.000 | 0 | 192 |
| conv_silu | 47.236 | 54.079 | 0.000 | 0 | 144 |
| l2norm | 3.568 | 4.074 | 0.000 | 0 | 144 |
| head_rmsnorm | 2.079 | 2.331 | 0.000 | 0 | 240 |
| gated_silu | 3.899 | 4.467 | 0.000 | 0 | 144 |
| sigmoid_mul | 1.259 | 1.448 | 0.000 | 0 | 48 |
| **node sum** | **572.067** | **265.247** | **170.514** | **1393** | |

Total prefill was 572.290 ms at 1 worker (223.66 tok/s) and 265.514 ms at 4
workers (482.08 tok/s); global `pool_wall=170.514 ms`, `wait_join=1.883 ms`.
At 4 workers the pooled classes (`matmul`, `delta_net`, `attention`) consumed
186.529 ms wall; the serial remainder was 78.718 ms (~30% of prefill), led by
`conv_silu` at **54.079 ms**, then `silu_mul` 7.232, `gated_silu` 4.467,
`l2norm` 4.074, `quantize` 2.688, `head_rmsnorm` 2.331, `sigmoid_mul` 1.448,
`rmsnorm` 1.445, `axpy` 0.586 and the tiny remaining classes.

### 9.2 Changes kept (`crates/inference-core/src/qwen35.rs`)

All parallel work splits only across disjoint token rows, heads or conv
channels (never across recurrent-state tokens), calls the same kernels on the
same elements in the same order, and records logical op counts at the dispatch
site matching the serial path (`n`, `n*heads`, `n*2*groups`). No allocations in
the hot path: the existing `WorkerPool::run_chunked` splits preallocated
buffers, conv outputs use the existing preallocated `staging` `AtomicU32`
array, and head RMSNorm uses a 2 KiB stack scratch per task (`head_size <= 512`
guard). The serial branch is used for `workers <= 1` or single-token decode.

* `exec_conv_silu`: parallel over disjoint conv channels (channel history chunk
  per task), keeping each channel's recurrence strictly serial over the n
  tokens in the chunk; tail channels run serially and results stage back into
  `proj`. This removed the largest serial block (54 ms at 4 workers).
* `exec_l2_norm`: parallel over token rows (per-row group/head norms unchanged).
* `exec_gated_silu`: parallel over token rows (`n*heads` records).
* `exec_silu_mul` (recurrent and attention executors): parallel over token rows.
* `exec_head_rmsnorm` (recurrent and attention executors): parallel over token
  rows with per-task stack scratch, preserving exact `rmsnorm` + copy order.
* `exec_sigmoid_mul` (attention executor): parallel over token rows.

Candidates considered and **not kept** (no measurable gain at 4 workers):
* Pooling per-token `exec_rmsnorm`, `exec_quantize` and `exec_axpy` (their
  combined serial wall was only ~9.4 ms at 4 workers). An exploratory variant
  keeping them pooled measured median 578.93 tok/s vs 576.37 tok/s when left
  serial (5 alternating pairs, within noise), so they remain serial. This also
  avoids adding any `WorkerPool` API surface or `run_chunked_u8`.
* Removing head-RMSNorm pooling was consistently slightly slower (5-pair
  medians 575.85 vs 572.56 tok/s; 4/5 pairs faster with pooling), so it is
  kept.

Staged exploratory runs at 4 workers showed the conv-channel split alone moved
Qwen3.5 from ~482 to ~543 tok/s, and adding the remaining kept consumer loops
moved it to ~577 tok/s in that load window; each kept change therefore pays
for its dispatch cost.

### 9.3 Bit-identity gates (PASS)

* `platform/hosted/tests/prefill_gemm_parity.rs` now runs both plain Q4_0 and
  repacked Q4_0x4 on worker counts **1, 2, 3 and 4** and asserts equality
  against the 1-worker plain-Q4_0 reference for greedy tokens, exact logits
  `to_bits()` vectors at prefill and each decode stage, and exact recurrent
  DeltaNet + causal-conv state `to_bits()` bytes (all stages) for Qwen3.5.
  `cargo test --release -p platform-hosted --test prefill_gemm_parity --
  --nocapture`: **2 passed** in 4.55 s. Reference hashes/tokens unchanged from
  G2/G5: SmolLM2 hashes `[26003900f865e022, 4ed02d40092a6d26,
  279d158965d0aed9, a54780ec52e6e564]`, tokens `[7462, 3772, 20654, 20654]`;
  Qwen3.5 hashes `[5566a8fc7ac6fae1, 4640f0d6ad77c7b9, f5d7e98f46a80d66,
  d0f607483ca070aa]`, tokens `[11292, 5600, 799, 1330]`.
* `crates/inference-core/src/qwen35.rs` unit test
  `workers_1_2_3_4_bit_identical` exercises `SeqPool<2/3/4>` and real
  `ThreadedPool` 2/3/4 against `InlinePool`, comparing greedy tokens, exact
  logits bits and recurrent+conv state bits after prefill and every decode
  (PASS).
* `platform/hosted/tests/attention_pooled_parity.rs`: extended to compare
  2/3/4-worker pools bit-for-bit with the 1-worker serial attention run over a
  700-token prompt + decode (**1 passed**).
* Required gates: `cargo test --release -p inference-core --test
  qwen35_parity --test qwen35_zero_alloc --test op_counters` — `qwen35_parity`
  **4 passed**, `qwen35_zero_alloc` **1 passed**, `op_counters` **4 passed**.
  `bash tools/ci/nostd.sh all`: **6/6 PASS** (`no-std-core`, `kernel-clippy`,
  `qemu-virt-clippy`, `alioth-clippy-build`, `alioth-kernel-clippy`,
  `kernel-build`). `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets -- -D warnings`: PASS.
  No pool spin/park, thermal, device, or dependency changes.

### 9.4 Performance measurements (HOST TESTED)

Commands: `bmllm-{A,B} run --model models/<m>.gguf --prompt "$P" -n 0
--workers W` for 128-token prefill ($P is the 128-token prompt from §8.3);
decode A/B used `--prompt "The history of computing." -n 128 --workers 4` and
parsed the `decode:` line. A = clean `a831f03` binary (md5
`15c318b8eea756100869b88504f61cab`); B = final G6 binary (md5
`4b080e09c308b0d21c91e6ac049da684`). Alternating A/B order, closing pair order
AB then BA alternating; load recorded per run with `sysctl -n vm.loadavg`.

**Scaling table (medians; 5 alternating pairs at W=1,2, 7 at W=4):**

| Model | Workers | A median tok/s | B median tok/s | B/A ratio | paired median |
|---|---:|---:|---:|---:|---:|
| Qwen3.5 0.8B Q4_0 | 1 | 218.34 | 216.42 | 0.991 | 0.990 |
| Qwen3.5 0.8B Q4_0 | 2 | 330.54 | 349.79 | 1.058 | 1.065 |
| Qwen3.5 0.8B Q4_0 | 4 | 473.21 | 564.39 | **1.193** | **1.193** |
| SmolLM2 135M Q4_0 | 1 | 1118.03 | 1127.46 | 1.008 | 1.000 |
| SmolLM2 135M Q4_0 | 2 | 1687.43 | 1708.81 | 1.013 | 1.014 |
| SmolLM2 135M Q4_0 | 4 | 2363.12 | 2383.07 | 1.008 | 1.010 |

1-to-4 speedup from medians: Qwen3.5 A **2.17x** -> B **2.61x** (vs prior
plan baseline 1.79x A; llama.cpp 2.64x, internal record); SmolLM2 A 2.11x ->
B 2.11x. The single-worker B ratio on Qwen3.5 is ~0.9% lower (paired range
0.982-1.010), attributed to added branch/code-layout and noise; 4-worker
prefill is +19.3% paired. Prefill loads: Qwen3.5 3.02-3.18, SmolLM2
3.15-3.17; session start/end `3.12 -> 3.15`.

**7-pair 4-worker prefill pairs (`A / B tok/s @ load`):**
* Qwen3.5: `379.34/469.72@3.18`; `472.58/528.73@3.18`;
  `471.36/566.10@3.18`; `473.34/564.23@3.17`; `473.21/564.39@3.17`;
  `474.33/565.24@3.17`; `473.71/566.25@3.17`. Paired ratios
  `[1.2383, 1.1188, 1.2010, 1.1920, 1.1927, 1.1917, 1.1954]` (paired median
  **1.1927**).
* SmolLM2: `2254.85/2389.60@3.15`; `2358.00/2381.46@3.15`;
  `2370.94/2381.37@3.15`; `2363.12/2385.78@3.15`; `2366.24/2383.07@3.15`;
  `2366.42/2382.41@3.15`; `2360.33/2389.58@3.15`. Paired ratios `[1.0598,
  1.0099, 1.0044, 1.0096, 1.0071, 1.0068, 1.0124]` (paired median **1.0096**).

**Decode A/B (7 alternating pairs, workers 4):**
* Qwen3.5: A median **144.97 tok/s**, B median **144.46 tok/s**, ratio
  **0.9965**, paired median **0.9965**; paired ratios `[0.9702, 0.9923,
  1.0363, 0.9942, 0.9965, 0.9987, 1.0203]`; loads 3.15-5.07 (external load
  rose during this block, start/end `3.15 -> 4.91`).
* SmolLM2: A median **800.48 tok/s**, B median **805.07 tok/s**, ratio
  **1.0057**, paired median **1.0007**; paired ratios `[0.9915, 0.9930,
  0.9205, 1.0007, 1.0049, 1.0222, 1.0762]`; loads 4.91-4.98.
Both are within noise; the decode path uses the unchanged serial branches
(`workers <= 1 || tokens == 1`).

### 9.5 Verdict and action

Keep: 4-worker Qwen3.5 prefill improved **+19.3% paired / +19.3% median**
(B 564.39 vs A 473.21 tok/s), raising 1->4 scaling from 2.17x to **2.61x**,
with bit-identical tokens, logits bytes and recurrent+conv state bytes at
1/2/3/4 workers and no decode regression beyond noise. Changes are limited to
`crates/inference-core/src/qwen35.rs`, parity tests and this G6 section;
instrumentation was fully reverted. No open code question remains for G6;
G6-specific physical-device/thermal work is untouched and PENDING (not
covered by the 2026-12-19 window).

## 10. G7 NEON causal conv across channels + prefill chunk-size setting (HOST TESTED, KEPT)

G7 had two independent changes, each committed separately and kept only after
an A/B win: (a) vectorise the Qwen3.5 causal conv across channels with NEON
(`fc8f163`), and (b) sweep and set the prefill chunk size (this commit).
Temporary profiling/benchmark harnesses lived only under the session temp
directory and are not committed; no product instrumentation remains.

### 10.1 (a) Conv vectorisation and TimingBackend forwarding (`fc8f163`)

* `crates/compute/src/lib.rs`: new defaulted `Backend::conv_silu(data, state,
  weights, channels)` implementing the previous per-channel scalar loop:
  `sum = 0; for j in 0..prev { sum += hist[j] * w[j]; } sum += x * w[prev]`
  with separate f32 multiply/add (no FMA), history shift, and
  `sum / (1 + expf(-sum))`. `weights` is `[channel][kernel]`, `state` is
  `[channel][kernel-1]`, `data[..channels]` is overwritten in place.
* `backends/aarch64/src/neon.rs` + `lib.rs`: for `neon && kernel == 4`, four
  independent channels occupy the four NEON lanes. Weights are loaded with
  LD4 (`vld4q_f32`) as tap-major vectors, history is loaded/stored with
  LD3/ST3 (`vld3q_f32` / `vst3q_f32`) in the existing channel-major layout,
  and each channel accumulates `0 + h0*w0 + h1*w1 + h2*w2 + x*w3` with
  `vmulq_f32` followed by `vaddq_f32` in the scalar order (no FMA). SiLU is
  left as the scalar `expf` loop so data and state are bit-identical to the
  default; channels not a multiple of 4 and kernel != 4 fall back to scalar.
* `crates/inference-core/src/qwen35.rs`: the resident serial path, the
  resident parallel channel-chunk path (stack tile per task, existing
  `staging` atomics), `delta_net_chunk` Phase A and `delta_net_core` all route
  through `Backend::conv_silu`; op counts remain one `ConvSilu` per token.
* `crates/compute/src/timing.rs`: extended `OPS`/`OpTotals` to 11 entries and
  forwarded both `conv_silu` and the previously missing `delta_net_step`.
* `backends/aarch64/src/tests.rs`: `conv_silu_bit_identical_to_scalar`
  compares every data/state f32 bit against `Scalar` through `feature_paths()`
  over 5 tokens, channels `1,3,4,5,17,64,512,6144` (kernel 4) and kernels
  `1,2,3`; **20 backend-aarch64 tests passed** (including that test).
* Exploratory A/B (128-token Qwen3.5 Q4_0, `fc8f163` conv-only binary vs
  clean `8b9c883` A binary, 4 workers, 5 alternating pairs, loads 2.46-2.74):
  A median **569.46 tok/s**, conv median **600.24 tok/s**, ratio **1.0541**,
  paired median **1.0495** (paired ratios `[1.0595, 1.0474, 1.0336, 1.0495,
  1.0541]`). Kept.

### 10.2 (b) Chunk-size sweep 16 / 32 / 64 / 128

Temporary compile-time variants of `PREFILL_BATCH` were built from `fc8f163`
and a temporary probe hashed full prefill logits bits, 4 greedy decode logits
steps, generated tokens, and recurrent+conv state bits. Initial chunk > 16
runs exposed a real four-worker bug in `matmul_pooled`: `fit = 64 / tokens`
becomes `< ROW_GROUP` for tokens > 16, and the old `local_rows = fit` split
4-row Q4_0x4 groups into unaligned 1-2 row ranges that fell back to the slow
per-row gather path. Fixed by keeping `local_rows >= ROW_GROUP` (4) and
raising the worker stack tile to `MAX_PREFILL_BATCH * ROW_GROUP` (512 f32);
this fix is part of the chunk commit and preserves exact results.

**Bit identity across chunks (PASS).** Probe output was identical for chunks
16/32/64/128 on both models at 4 workers: Qwen3.5 prefill logits hash
`5566a8fc7ac6fae1`, greedy tokens `[11292, 5600, 799, 1330]`, pre/post
recurrent+conv hashes identical; SmolLM2 logits hash `26003900f865e022`,
tokens `[7462, 3772, 20654, 20654]`, state empty. No layer was
chunk-variant; no early stop was needed.

**Sweep medians** (5 runs per setting, loads 2.1-2.7, `bmllm run --prompt
"$P" -n 0 --workers W`, 128 tokens; scratch from the CLI `memory:` line):

| chunk | Qwen w1 tok/s | Qwen w4 tok/s | Smol w1 tok/s | Smol w4 tok/s | Qwen scratch (extra) | Smol scratch (extra) |
|---:|---:|---:|---:|---:|---:|---:|
| 16 | 236.01 | 599.83 | 1132.95 | 2377.44 | 3,558,828 B (0) | 907,312 B (0) |
| 32 | 236.92 | 602.58 | 1148.28 | 2517.89 | 4,987,820 B (+1,428,992 B ≈ +1.36 MiB) | 1,265,200 B (+357,888 B ≈ +349.5 KiB) |
| 64 | 236.89 | 598.50 | 1157.14 | 2613.77 | 8,783,788 B (+5,224,960 B ≈ +4.98 MiB) | 2,177,584 B (+1,270,272 B ≈ +1.21 MiB) |
| 128 | 236.82 | 587.79 | 1163.32 | 2637.43 | 16,375,724 B (+12,816,896 B ≈ +12.22 MiB) | 4,002,352 B (+3,095,040 B ≈ +2.95 MiB) |

Interpretation: SmolLM2 improves strongly with larger chunks at 4 workers
(+5.9% at 32, **+9.9% at 64**, +10.9% at 128) and slightly at 1 worker (+2.1%
at 64); Qwen3.5 is compute-bound and essentially flat (+0.5% at 32, -0.2%
noise at 64) but regresses ~2% at 128 while its scratch jumps to 16.4 MB.
**Chosen hosted setting: 64** — captures the SmolLM2 64-token win without the
Qwen3.5 128-token regression or doubled scratch. The kernel/non-hosted default
stays **16**.

### 10.3 (b) Runtime setting, ledger and estimator exactness

* `crates/inference-core/src/lib.rs`: `Session::new_with_prefill_batch` and
  `Session::plan_with_prefill_batch` accept `16..=128`
  (`MAX_PREFILL_BATCH = 128`); `Session::new` / `Session::plan` remain the
  kernel default 16. `Session` stores `prefill_batch`, `prefill` chunks by it,
  Llama scratch/LlamaLayout scale every batch row, and `matmul_pooled` uses
  the aligned tile fix above. Attaching an accelerator refuses a non-default
  batch (accelerator buffers are sized for the kernel default).
* `crates/inference-core/src/qwen35.rs`: `Qwen35State`/`Layout::compute`/
  `plan` take the batch, scale all per-token scratch and the plan/ledger
  exactly, and bound resident prefill by `self.batch`; MTP/verify remains
  bounded by the kernel default 16.
* `platform/hosted`: `HOSTED_PREFILL_BATCH: usize = 64` in
  `platform/hosted/src/lib.rs`; `bmllm run` uses it for both `Session::plan`
  admission and `Session::new`, so the hosted memory line/ledger reports the
  64-token scratch exactly.
* `crates/model-store/src/inspect.rs` + `estimate.rs`: `ModelInfo` now exposes
  `rope_dims` (`*.rope.dimension_count`, 64 for the real Qwen3.5), and
  `RuntimeConfig` has `prefill_batch` (default 16) with
  `with_prefill_batch`. The Qwen3.5 estimator formula was corrected to the
  exact batch-scaled `Layout::compute` fields (including `q_len`, `staging_len`
  growth above vocab, `q8_len*batch`, `rope_dims`); Llama uses the configured
  batch too. `estimate_alloc` now asserts `Session::memory().scratch_bytes ==
  estimator.runtime_buffers` byte-exactly for synthetic Llama and Qwen3.5 at
  16/32/64/128 and real SmolLM2/Qwen3.5 at 16/64/128; `plan_alloc` checks
  `Session::plan_with_prefill_batch` / counting-allocator total and ledger
  exactness at 16 and 64. All model-store tests passed.
* `platform/hosted/tests/prefill_gemm_parity.rs` now checks chunks
  `[16,32,64,128]` x workers 1/2/3/4 for both plain Q4_0 and packed Q4_0x4
  against the chunk=16 worker=1 reference: greedy tokens, exact logits bits,
  and exact recurrent+conv state bits; hosted chunk 64 is asserted in that
  set. **2 passed** in 14.62 s (hashes/tokens unchanged from G2/G5/G6).

### 10.4 Final A/B (G7 combined vs `8b9c883`) and gates

A = clean `8b9c883` binary (md5 `a3ca1cfba79e45bfbc326a2d11a9ce86`); B =
final G7 binary (md5 `c68f32b1abb9300397f7da449b30d2d8`). Commands:
`bmllm-{A,B} run --model models/<m>.gguf --prompt "$P" -n 0 --workers W`
(128-token prefill; 7 alternating pairs at W=4, 3 at W=1, extra 3 at W=2) and
`--prompt "The history of computing." -n 128 --workers 4` for decode A/B (7
alternating pairs, parsing the `decode:` line). Loads recorded per run via
`sysctl -n vm.loadavg`; prefill block start/end `2.60 -> 2.92`, decode block
`2.78 -> 3.50`.

**Prefill medians / paired ratios:**

| Model | W | pairs | A med tok/s | B med tok/s | B/A med | paired med | loads |
|---|---:|---:|---:|---:|---:|---:|---|
| Qwen3.5 0.8B Q4_0 | 4 | 7 | 574.07 | **599.69** | **1.0446** | **1.0463** | 2.60-3.20 |
| Qwen3.5 0.8B Q4_0 | 1 | 3 | 217.43 | **236.30** | **1.0868** | **1.0868** | 3.18 |
| Qwen3.5 0.8B Q4_0 | 2 | 3 | 372.99 | 388.20 | 1.0408 | 1.0419 | 3.00 |
| SmolLM2 135M Q4_0 | 4 | 7 | 1988.64 | **2200.49** | **1.1065** | **1.1129** | 2.92-3.00 |
| SmolLM2 135M Q4_0 | 1 | 3 | 1116.87 | **1140.46** | **1.0211** | **1.0221** | 2.92 |
| SmolLM2 135M Q4_0 | 2 | 3 | 1697.70 | 1781.93 | 1.0496 | 1.0497 | 2.92 |

4-worker paired ratios: Qwen3.5 `[1.0483, 1.0439, 1.0330, 1.0463, 1.0542,
1.0428, 1.0517]`; SmolLM2 `[1.1352, 1.1525, 1.0943, 1.1495, 1.1129, 1.0852,
1.1076]`. 1-worker paired ratios: Qwen3.5 `[1.1262, 1.0683, 1.0868]`;
SmolLM2 `[1.0801, 1.0221, 1.0203]`. Hosted scratch rose exactly as predicted:
Qwen3.5 3,558,828 -> 8,783,788 B (+5,224,960 B); SmolLM2 907,312 -> 2,177,584 B
(+1,270,272 B).

**Decode A/B (workers 4, `-n 128 --workers 4`):**
* Qwen3.5: A median **145.00 tok/s**, B **151.51 tok/s**, ratio **1.0449**,
  paired median **1.0462**; paired ratios `[1.0467, 1.0407, 1.0268, 1.0674,
  1.0519, 1.0462, 1.0431]`; loads 2.78-3.28. The improvement is real and
  positive: single-token decode also calls `conv_silu`, so NEON channel
  vectorisation speeds decode too.
* SmolLM2: A median **814.41 tok/s**, B **820.40 tok/s**, ratio **1.0074**,
  paired median **1.0074**; paired ratios `[1.0046, 0.9895, 1.0278, 1.0074,
  1.0211, 1.0369, 0.9794]`; loads 3.28-3.50. Within noise, no regression.

**Other gates (final tree):** `cargo test --release -p platform-hosted --test
prefill_gemm_parity` 2 passed (chunks 16/32/64/128 x workers 1/2/3/4,
tokens/logits/recurrent+conv state bytes); `attention_pooled_parity` 1 passed;
`qwen35_parity` **4 passed** (46.18 s); `qwen35_zero_alloc` **1 passed**;
`op_counters` **4 passed**; `qwen35::tests::workers_1_2_3_4_bit_identical`
passed; `backend-aarch64` **20 passed** including the conv bit-identity test;
model-store lib (17) + integration tests incl. `estimate_alloc` and
`plan_alloc` passed; `bash tools/ci/nostd.sh all` **6/6 PASS**; `cargo fmt
--all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`
PASS. No pool spin/park, thermal, device or dependency change was made.

### 10.5 Verdict

Both G7 changes are kept (separate commits): conv channel vectorisation wins
+5.4% paired at 4 workers alone and also improves Qwen decode; the hosted
chunk setting 64 wins +10.6% overall on SmolLM2 4-worker prefill (+2.1% at 1
worker) with Qwen3.5 not regressed at 4 workers (+4.5% combined from conv)
and bit-identical across chunks 16/32/64/128 and workers 1/2/3/4. The kernel
default remains 16; no G7-specific physical-device or thermal measurement was
attempted (PENDING; not covered by the 2026-12-19 window).

## 11. G8 pooled-matmul / DeltaNet scaling measurement and fixes (HOST TESTED, KEPT)

G8 started from the accepted G7 tree (`6fe924f`, `HOST TESTED`: Qwen3.5
232 tok/s at 1 worker vs llama.cpp 230, but 451 vs ~755 at 4 workers) and
asked where the 4-worker scaling is lost. Measurement was done first with
temporary instrumentation (not committed; reverted with `git checkout`, no
product instrumentation remains): per-worker counters in the hosted
`ThreadPool` plus region markers around `matmul_pooled` and the resident
Qwen3.5 DeltaNet pool path, reported from a temporary `BMLLM_G8_PROF` hook in
the hosted CLI. The two fixes below changed only
`crates/inference-core/src/lib.rs` and `crates/inference-core/src/qwen35.rs`.

### 11.1 Measure-first: per-worker busy, start latency, join idle, tiles

For each region: `busy` sums each worker's task wall time (kernel + task-local
output work); `start` is the first task start after job publication;
`join_idle` is the worker's task-loop finish to the all-tasks-done/join
timestamp; `tiles` is claimed task indices. The 1-worker reference times the
same inline matmul/DeltaNet work (no pool dispatch at 1 worker).

**Baseline `6fe924f` Qwen3.5 128-token prefill, 4 workers, representative
uncontended run at load 2.33 (492.15 tok/s, 260.082 ms), and 1-worker
reference (load 2.52):**

| region | 1w busy ms | 4w sum busy ms | 4w busy growth | 4w run wall ms | 4w per-worker tasks | 4w per-worker busy ms | 4w start avg / max | 4w join idle avg / max |
|---|---:|---:|---:|---:|---|---:|---|---|
| pooled matmul (301 dispatches) | 423.4 | 699.8 | **1.65x** | 176.4 | 1101/1092/1096/1095 (3.63-3.66/run) | 174.98/175.45/174.66/174.71 | 0.14-0.30 / 0.58 us | 0.002-0.005 / 0.369 ms |
| DeltaNet (36 dispatches) | 81.9 | 175.5 | **2.14x** | 44.1 | 36/36/36/36 (1.00/run) | 43.82/44.04/43.80/43.82 | 0.14-0.31 / 0.50 us | 0.001-0.008 / 0.226 ms |

Summed join idle across all workers/dispatches was 4.9 ms for matmul and 0.8
ms for DeltaNet (<1% of 4x wall); `sum_busy / (workers * wall)` is 3.97-3.98x
on both regions. Dynamic row tiles already balance workers almost perfectly in
this run; on a contended host an earlier baseline run showed the expected
preemption tail (one worker claimed 985-1269 vs others 1039-1091, join idle
~100 ms). Start latency is sub-microsecond: workers are spinning/hot, not
waiting on wake, and the pool spin/park budget was not touched.

**Per-core slowdown diagnosis.** The sum of busy time grows 1.65x (matmul) and
2.14x (DeltaNet) at 4 workers even though all four workers have identical
per-worker timings, so the cause is per-core slowdown, not imbalance or wake.
Additional temporary diagnostics on the same Apple M5:
* all worker and caller threads report `pthread_get_qos_class_np` =
  `QOS_CLASS_DEFAULT` (`0x15`, rel 0);
* pure fixed-work scalar/NEON-SDOT loops take 27.0 ms on 1 thread and 28.3 ms
  per thread on 4 threads (only ~4.8% all-core frequency loss), and an 8-thread
  SDOT loop peaks ~6.2x aggregate throughput; these four workers are on
  same-speed cores (the 4 P-cluster cores; `hw.perflevel0` shows 4 Super cores
  and `hw.perflevel1` 6 Efficiency cores, and background-QoS 8-thread runs
  were the ones that spread heterogeneously 27-134 ms);
* a 512 MiB streaming read saturates ~78-80 GB/s from 1 thread already, and
  4 threads splitting it reach ~82 GB/s aggregate — so DRAM bandwidth is not
  the matmul limiter at our ~15-20 GB/s;
* the actual `Aarch64::matmul` Q4_0x4 kernel standalone on a 3584x1024 matrix x
  64 tokens: 1 thread full rows 1.488 ms; 4 threads each quarter rows 0.550 ms
  wall but 87.7 ms sum vs 59.3 ms single (**1.48x per-core growth**), with the
  same result when each thread owns a private matrix copy. Thus the per-core
  growth is in the kernel's shared memory/cache traffic, not false sharing on
  our output lines or core type; llama-bench's 1->4 scaling (~2.6-3.2x in this
  session) sees the same hardware behavior.
* Pinned CPU-only llama.cpp commit `5f5aa6d05823365c1a1334eec8da508204b94742`
  (`tools/models/.cache/llama.cpp`): `ggml_threadpool_params_init` defaults
  `prio = 0` (`ggml/src/ggml.c:8450`), `llama-bench` defaults to
  `GGML_SCHED_PRIO_NORMAL` (`tools/llama-bench/llama-bench.cpp:418`), and on
  Apple `ggml_thread_apply_priority` returns early for `NORMAL` keeping
  inherited policy/QoS (`ggml/src/ggml-cpu/ggml-cpu.c:2812-2826`); affinity is
  a no-op on Apple (`:2806-2810`). Only MEDIUM/HIGH/REALTIME attempt
  `SCHED_FIFO`; llama-bench's default does not set QoS or affinity. A
  temporary QOS-class `USER_INITIATED` (`0x19`) hint on all worker+caller
  threads was therefore tested and gave no win: same-code D vs Q builds at 4
  workers, 7 alternating pairs, loads 2.44-2.56: medians 488.19 vs 489.18
  tok/s, paired median Q/D **0.9943** (ratios `[0.9801, 1.0393, 0.9943,
  1.0001, 0.9961, 0.9642, 0.9929]`). Not kept.

### 11.2 Fixes kept (measured, bit-identical)

1. **Token-tile direct output in `matmul_pooled`**
   (`crates/inference-core/src/lib.rs`). For hosted-sized chunks where
   `tokens >= 16 * workers`, `tokens % 16 == 0`, and `(tokens / 16) %
   workers == 0` (chunk 64 on 2/4 workers, chunk 128 on 4), the pool is
   invoked with `run_chunked(&mut out[..tokens * rows], 16 * rows, ...)`: each
   task owns a contiguous 16-token output slab and calls `kernel.matmul(...,
   16, 0..rows, slot)` straight into `out`. This removes the per-element
   `AtomicU32` staging stores, the post-pool staging->out copy, and the tiny
   per-4-row kernel call shape; each token still executes the same Q4_0x4
   kernel arithmetic in the same order. Small kernel-default chunks (phones use
   chunk 16) and uneven worker counts fall through to the existing dynamically
   claimed row split, preserving dynamic tiles for mixed-core phones.
   Standalone incremental A/B at 4 workers: H (token-16 direct) vs G2
   (row-split path with the fit/dynamic-Delta fixes): 7 pairs Qwen3.5
   medians 512.55 vs 478.79 tok/s, paired median **1.0633**; SmolLM2
   2417.82 vs 2124.05 tok/s, paired median **1.1379**. A tile-8 variant (8
   dynamic tasks) was also measured and was slower: 7 pairs H16/H8 paired
   median **0.9764** Qwen3.5 and **0.9886** SmolLM2, so 16-token slabs are
   kept.
2. **Full stack tile for row-split prefill tasks**
   (`matmul_pooled`, fallback/dynamic path). `fit` now uses the existing
   `MAX_PREFILL_BATCH * ROW_GROUP` (512 f32) stack buffer budget instead of a
   fixed 64 f32 cap (`fit = (512 / tokens).max(1)` rounded to `ROW_GROUP`);
   single-token decode keeps the original 64-f32 tile (`fit = 64`), so decode
   code paths are unchanged. Fewer kernel calls per task, same aligned 4-row
   groups. A/B on `6fe924f` A: 7 alternating pairs at 4 workers, medians Qwen
   **487.05 vs 478.06 tok/s** (+1.9%), SmolLM2 **2167.61 vs 2142.93**
   (+1.15%); kept.
3. **Dynamically claimed DeltaNet head tiles**
   (`exec_delta_net_step`, `crates/inference-core/src/qwen35.rs`). The pooled
   recurrence changes `run_chunked` chunk length from `heads_per_slot *
   state * state` (fixed `slots` tasks, one per worker at 4 workers) to
   `state * state`: each of the `v_heads` (16) independent heads is a claimed
   task, each still traverses tokens in order on its own recurrent-state slice
   and writes the same staging outputs. The A/B on top of fix 2 showed equal
   single-host performance (7 pairs: paired median **1.001**; the fixed-slot
   baseline and dynamic-head build agree within noise) while avoiding a fixed
   slow-core slot on mixed-core phones; kept per the dynamic-tile preference.
4. **Rejected:** finer row-split tiles beyond the existing `workers*4` tasks
   were unnecessary in clean runs (join idle already <1%, start sub-us);
   fusing adjacent matmuls would only save ~sub-us dispatch counts (301
   dispatches, ~0.3 us start latency, <1% join idle), so not pursued; QoS hint
   measured no gain above; no change to kernel internals, pool spin/park, phone
   core selection, thermal code, or dependencies.

### 11.3 Final A/B (G8 vs `6fe924f`) and llama-bench in the same session

A = clean `6fe924f` binary (md5 `877584858790fbc19680ad6f56e15866`); B = final
G8 binary (md5 `8e24382c2ddcf69fea08d5bac196ef16`). Commands as G7:
`bmllm-{A,B} run --model models/<m>.gguf --prompt "$P" -n 0 --workers W`
(128-token prompt; 7 alternating pairs at W=4, 3 at W=1, 3 at W=2) and
`--prompt "The history of computing." -n 128 --workers 4` for decode (7
alternating pairs). Loads recorded per run via `sysctl -n vm.loadavg`.

| Model | W | pairs | A med tok/s | B med tok/s | B/A med | paired med | loads | paired ratios |
|---|---:|---:|---:|---:|---:|---:|---|---|
| Qwen3.5 0.8B Q4_0 | 4 | 7 | 463.30 | **503.00** | **1.0857** | **1.0867** | 3.57-3.72 | 1.0729, 0.9127*, 1.0867, 1.0858, 1.0882, 1.0917, 1.1230 |
| Qwen3.5 0.8B Q4_0 | 1 | 3 | 235.64 | 236.84 | 1.0051 | 1.0051 | 3.50-3.72 | 0.9958, 1.0051, 1.0076 |
| Qwen3.5 0.8B Q4_0 | 2 | 3 | 388.74 | 439.74 | 1.1312 | 1.1323 | 3.50 | 1.1403, 1.1274, 1.1323 |
| SmolLM2 135M Q4_0 | 4 | 7 | 2108.23 | **2431.65** | **1.1534** | **1.1508** | 3.50-3.78 | 1.1508, 1.1550, 1.1517, 1.1536, 1.1505, 1.1500, 1.1441 |
| SmolLM2 135M Q4_0 | 1 | 3 | 1157.53 | 1157.64 | 1.0001 | 0.9993 | 3.78 | 0.9856, 0.9993, 1.0011 |
| SmolLM2 135M Q4_0 | 2 | 3 | 1767.01 | 2048.69 | 1.1594 | 1.1588 | 3.78 | 1.1587, 1.1613, 1.1588 |

*One Qwen3.5 pair at W=4 had a shared-host contention outlier (`0.9127`);
the other six paired ratios are 1.073-1.123, and a separate companion 7-pair
batch measured B/A 1.0872 (paired 1.0883). Prefill block load start/end
`3.57 -> 3.78`; decode block `3.78 -> 4.50`.

**Decode A/B (7 alternating pairs, W=4, `-n 128`):** Qwen3.5 A median
**151.06**, B **150.93** tok/s, ratio **0.9991**, paired median **1.0011**
(`[0.9954, 1.0174, 1.0018, 0.9991, 1.0011, 0.9975, 1.0066]`, loads
3.78-4.28); SmolLM2 A **807.93**, B **812.03**, ratio **1.0051**, paired
median **0.9926** (`[0.9822, 1.0130, 0.9877, 0.9926, 1.0093, 0.9901,
1.0193]`, loads 4.28-4.50). Both within noise; no decode regression.

**Pinned llama.cpp `5f5aa6d` CPU-only llama-bench immediately after the A/B
(same session, `-p 128 -n 0 -t 1,2,4 -r 5 -o md`, load start/end
`4.50 -> 4.46`):** Qwen3.5 pp128 **243.72 ± 0.46 / 462.90 ± 6.37 / 779.56 ±
22.23 tok/s** at 1/2/4 threads; SmolLM2 pp128 **1256.30 ± 23.06 / 2336.31 ±
15.63 / 3374.11 ± 272.54 tok/s**. Final B against llama.cpp ratios:
Qwen3.5 0.97 / 0.95 / 0.65 at 1/2/4; SmolLM2 0.92 / 0.88 / 0.72. G8
substantially improves our scaling (+8.6% Qwen3.5, +15.1% SmolLM2 at 4
workers, +13.2% / +15.9% at 2 workers, 1-worker unchanged) but does not close
the remaining 4-worker kernel/shared-memory scaling gap.

### 11.4 Gates and verdict

Final tree gates: `cargo fmt --all -- --check` and `cargo clippy --workspace
--all-targets -- -D warnings` PASS; `cargo test --release -p platform-hosted
--test prefill_gemm_parity --test attention_pooled_parity -- --nocapture`:
**2 + 1 passed** (128-token prefill + decode across chunks 16/32/64/128 and
workers 1/2/3/4, plain Q4_0 vs packed Q4_0x4, greedy tokens, exact logits
bits, exact recurrent+conv state bytes; attention pooled parity 1/2/3/4);
`cargo test --release -p inference-core --test qwen35_parity` **4 passed**
(46.10 s), `--test qwen35_zero_alloc` **1 passed**, `--test op_counters`
**4 passed**, `--lib qwen35::tests::workers_1_2_3_4_bit_identical` passed;
`cargo test -p backend-aarch64` **20 passed** (including conv bit identity);
`cargo test -p model-store` all **17 lib + integration/estimate/plan tests
passed**; `bash tools/ci/nostd.sh all` **6/6 PASS**. Kept changes are limited
to `crates/inference-core/src/lib.rs` and `crates/inference-core/src/qwen35.rs`
plus this section; temporary instrumentation and diagnostic variants were
reverted/outside the tree. G8-specific physical-device/thermal work remains untouched and
PENDING (not covered by the 2026-12-19 window).

## 12. G4 Q8_0x4 load-time repack, decode matvec and tiled prefill GEMM (HOST TESTED, KEPT)

### 12.1 Measure-first kbench prototype (PASS)

Before production integration, a prototype `GgmlType::Q8_0x4` layout and
AArch64 kernels were added to the existing `kbench` example. Layout: groups
of four Q8_0 rows; each 32-element block becomes a 136-byte group block with
four f16 scales (8 bytes) followed by eight 16-byte chunks, where chunk `k`
holds bytes `4k..4k+4` of rows 0..4. This preserves the same bytes per row and
total model size as plain Q8_0. The prototype's `kbench` run on the host Apple
M5 (load `6.14 -> 5.09`, release build) measured, for 1024x4096 matvec and
8x512x2048 matmul:

| kernel | path | ns/iter | GB/s | GFLOP/s | Q8_0 / Q8_0x4 |
|---|---|---:|---:|---:|---:|
| matvec Q8_0 1024x4096 | aarch64-neon-dotprod | 65722.3 | 67.87 | 127.64 | 1.00x |
| matvec Q8_0x4 1024x4096 | aarch64-neon-dotprod | **42185.5** | **105.74** | **198.85** | **1.558x** |
| matmul Q8_0 8x512x2048 | aarch64-neon-dotprod | 65924.7 | 17.16 | 254.49 | 1.00x |
| matmul Q8_0x4 8x512x2048 | aarch64-neon-dotprod | **50294.8** | **22.50** | **333.58** | **1.311x** |

The scalar and plain-NEON Q8_0x4 rows are gather/fallback references (scalar
matvec 2169544.0 ns; plain-NEON falls back to scalar without DotProd). The
prototype beat plain Q8_0 by 1.558x in matvec and 1.311x in matmul, both
above the G4 1.05x gate, so it was kept and completed with production repack,
dispatch, tests and end-to-end measurement.

### 12.2 Implementation kept

* **Layout and repack** (`crates/compute/src/lib.rs`,
  `crates/inference-core/src/repack.rs`). New internal `GgmlType::Q8_0x4`
  (same `row_bytes`/block size and GGUF id mapping as Q8_0), `q8_0_block`
  gather, `dequantize_row` support, `Q8_0X4_GROUP_BLOCK_BYTES = 136`,
  `q8_0x4_scratch_bytes`, `repack_q8_0x4` (four-row groups, tail rows left
  plain GGUF, four-row scratch only, in place), `Q8x4Repacked` range proof,
  `repack_q8_0x4` / `Model::adopt_q8_0x4`. Eligibility mirrors Q4_0x4: 2-D
  Q8_0 tensors with whole 4-row groups and cols multiple of 32; 3-D expert
  stacks are skipped and keep plain Q8_0; `Q4x4Repacked`/`Q8x4Repacked` make
  tag adoption refuse uncovered matrices. No dual layout copy or extra model
  buffer is created.
* **Kernels** (`backends/aarch64/src/neon.rs`, `lib.rs`). All arithmetic is
  bit-identical to plain Q8_0 (`isum` exact i32, then
  `f32(isum) * (d * dx)` and add in block order, no FMA):
  * `load_q8x4_block` reads four f16 scales with one 8-byte LDR + `FCVTL` and
    eight direct signed i8x16 chunk loads (no nibble unpacking).
  * `group_sum_q8x4` computes all four row sums with eight lane-indexed
    `SDOT`s (`sdot_lane!`) into a single `int32x4_t`; its decode variant
    `group_sum_q8x4_split` uses two independent four-SDOT chains added as
    integers for the single live matvec accumulator chain.
  * `matvec_q8_0x4_sdot` handles aligned 4-row groups with vector scale
    multiply/add and gathers tail/unaligned rows through `q8x4_row`.
  * `matmul_q8_0x4_sdot` is the register-blocked tiled GEMM: eight named
    token accumulators for tile-8 (tile 4/3/2/1 tails), each token giving an
    independent SDOT chain while the loaded 4-row block is reused across the
    tile; `Q8_0x4` without DotProd falls back to the scalar gather path.
  * `Backend` dispatch routes Q8_0x4 to the SDOT kernels only on
    `neon + dotprod`; scalar backend implements the same per-block Q8_0
    arithmetic on gathered blocks.
* **Memory/ledger and paths**. `fill_model_weights` classifies both `Q4_0x4`
  and `Q8_0x4` as `RepackedWeights`; hosted `run`/`kbench` repack Q4_0 then
  Q8_0 in place on AArch64+DotProd and `--no-repack` keeps both plain GGUF
  layouts. Paged-weight span validation and `paged_matrix` reject Q8_0x4 with
  `UnsupportedTensorType`; accelerator eligibility skips it and
  `weight_contract_reason` returns `UnsupportedDType`, so it is never
  reinterpreted as plain Q8_0. `backend-api` gains `DType::Q8_0x4` (structural
  Q8_0-quantized contract; backend capability masks still decide support);
  mock-accel treats it as unsupported; scalar-adapter/graph checks include
  its activation length. At G4 the bare-metal kernel image repacked Q4_0
  only (`kernel/src/model_store.rs`), and the Android bridge was likewise
  Q4-only to keep plain Q8_0 for its accelerator path; section 12.5 (G4b)
  enables Q8_0x4 in both now that a phone measurement exists. Hosted CLI memory
  output on `smollm2-135m-q8_0.gguf`: `repack: q4_0x4 0 tensors, 0 bytes, 1
  ms; q8_0x4 211 tensors, 142884864 bytes, 28 ms`; ledger
  `weights=140544 B repacked-weights=142884864 B` sums to the same
  `143025408 B` total weight bytes as `--no-repack`, with identical live/peak
  session bytes (repack is in place, no second copy). Model-store estimation
  is unchanged (`plain_est == repacked_est`; Q8_0x4 batch-64 estimate
  `weights=144961183 B`, resident estimate `167427256 B` vs measured live
  `161811330 B`, within the 10% tolerance; `estimate_alloc` PASS).

### 12.3 Final A/B and same-session llama-bench

A = clean baseline at parent `4c0e814` binary md5
`e8b980438221f6aa90988af069a19c04`; B = final G4 binary md5
`31e83200b4a289b146f9be6c629bca7a`. Prompt for prefill: the standard 128-token
prompt (`'The history of computing spans many decades of innovation in
hardware and software design.'` x 8 plus
`one two three four five six seven eight`); commands
`bmllm run --model models/smollm2-135m-q8_0.gguf --prompt P -n 0 --workers W`.
Decode: `--prompt 'The history of computing.' -n 128 --workers W`. Seven
alternating AB/BA pairs per mode/worker count; load recorded per pair via
`sysctl -n vm.loadavg` (shared host, load fluctuated as noted). All values are
tok/s.

| Mode | W | pairs | A med | B med | ratio med | paired med | loads | paired ratios |
|---|---:|---:|---:|---:|---:|---:|---|---|
| prefill | 4 | 7 | 1765.47 | **2411.26** | **1.3658** | **1.3552** | 4.63 | 1.3250, 1.3552, 1.3478, 1.4304, 1.3540, 1.3594, 1.3562 |
| decode | 4 | 7 | 317.11 | **360.44** | **1.1366** | **1.1897** | 5.06-6.41 | 1.3153, 1.1406, 1.4898, 1.3115, 1.1141, 1.1230, 1.1897 |
| prefill | 1 | 7 | 554.42 | **652.11** | **1.1762** | **1.2889** | 6.41-6.94 | 1.0506, 1.1234, 1.3460, 1.3429, 1.3133, 0.9206*, 1.2889 |
| decode | 1 | 7 | 181.35 | **271.12** | **1.4950** | **1.5361** | 6.94-8.63 | 1.5397, 1.4846, 1.4806, 1.5794, 1.6642, 1.5361, 1.3959 |

*One prefill W1 pair was a shared-host contention outlier (`0.9206`); the
other six are 1.05-1.35 and the paired median is 1.29. The gate is met at both
worker counts for both prefill and decode (lowest paired median is decode W4
1.1897, well above 1.05x); the kernel-level 1.56x matvec / 1.31x matmul gains
also show directly in single-worker prefill/decode.

**Pinned CPU-only llama.cpp `5f5aa6d` `llama-bench` immediately after the A/B
(same session, `-m models/smollm2-135m-q8_0.gguf -p 128 -n 0 -t 1,2,4 -r 5
-o md`, load `9.13` at start and end):** pp128 **742.82 ± 18.38 / 1273.69 ±
37.86 / 1250.87 ± 434.83 tok/s** at 1/2/4 threads (the 4-thread spread is
large under this shared-host load). B prefill medians against llama.cpp are
0.878 at W1 and 1.927 at W4; the W4 comparison is against the noisy
llama-bench sample and is recorded only as same-session context.

### 12.4 Gates and verdict

Final tree gates: `cargo fmt --all -- --check` and `cargo clippy --workspace
--all-targets -- -D warnings` PASS; `cargo test --release -p backend-aarch64`
**23 lib + 2 integration passed** (including
`q8_0x4_bit_identical_to_q8_0` across token counts/ranges/tails and
no-DotProd fallback, plus existing Q4_0x4 bit-identity tests);
`cargo test --release -p platform-hosted --test prefill_gemm_parity`: **3
passed** (SmolLM2 Q4_0, SmolLM2 Q8_0 and Qwen3.5 Q4_0; 128-token prefill + 4
greedy steps tokens/logits exact bits/state bytes across chunks
16/32/64/128 and workers 1/2/3/4, packed vs plain); `cargo test --release -p
inference-core --test q4_0x4_repack`: **7 passed** (Q4_0x4 and Q8_0x4
bit-identical logits, adopt-without-repack refusal, cancellation);
`cargo test --release -p inference-core --test accelerator_dispatch`: **8
passed** including `repacked_q8_0x4_is_not_treated_as_plain_q8_0_by_accelerator`;
`cargo test --release -p inference-core --lib memory::tests::llama_q8_ledger_categories_and_totals`
PASS; zero-allocation tests `platform-hosted` (`zero_alloc`,
`pool_zero_alloc`) and inference-core (`qwen35_zero_alloc`,
`accelerator_zero_alloc`) **4 passed**; `cargo test --release -p model-store`
all lib + integration tests passed including `estimate_alloc` with repacked
Q8 model; `cargo test --release -p paged-weights` all passed;
`cargo test --release -p backend-api --lib` **17 passed**;
`bash tools/ci/nostd.sh all` **6/6 PASS**. No device/thermal work was touched;
Q8_0x4 on the bare-metal kernel image remains PENDING device measurement.

### 12.5 G4b kernel and Android enablement (QEMU/HOST TESTED)

After the physical POCO F3 measurement in
`benchmarks/results/alioth-baremetal/phase21-hardware/2026-12-19/README.md`
(Q8_0x4 prefill 1.17-1.27x, decode 1.02-2.10x, identical tokens), the
bare-metal kernel and Android bridge repack Q8_0 models in place the same way
they already repacked Q4_0 models.

* **Kernel.** `kernel/src/model_store.rs` returns `RepackProofs` from one
  load-time pass (Q4_0 then Q8_0) on DotProd CPUs and prints a separate
  `BMLLM: REPACK q8_0x4 tensors=... bytes=... ms=...` line in the same format.
  `bmllm.repack=off` still disables both. `infer`, `chat`, `bench` and `tui`
  adopt both proofs; benchmark provenance rewrites `q8_0` to `q8_0x4` when Q8
  tensors were repacked. Repacking stays in place with no model copy: the QEMU
  Q8_0 log shows `weights=140544 B repacked-weights=142884864 B` (sum
  `143025408 B`, equal to the plain model weight bytes), identical live/peak
  `170413947 B`, and the same header estimate `est_weights=144961183 B` as
  `bmllm.repack=off`; `estimate_alloc` and the ledger tests still pass.
* **Accelerator hand-off.** In `kernel/src/infer.rs` any explicit
  `bmllm.accel=ounpu-f32` request calls `BootModel::repack_with_q8(platform,
  false)`, keeping Q8_0 weights plain before an accelerator can attach (Q4_0
  handling is unchanged). In `inference-core`, accelerator planning still
  rejects Q8_0x4 with `UnsupportedDType`
  (`repacked_q8_0x4_is_not_treated_as_plain_q8_0_by_accelerator`). On Android,
  `open_model_for_backend(path, "ounpu")` (JNI `nativeOpenModelWithBackend`)
  skips the Q8_0 repack; the app and benchmark instrumentation pass the
  selected backend on open, and `create_session` refuses an `ounpu` session if
  a model was already repacked to Q8_0x4. New tests cover Q8_0 repack, plain
  Q8_0 for `ounpu`, and that refusal.
* **Android.** `platform/android/src/engine.rs` repacks Q4_0 and Q8_0 with
  separate timings, keeps `repacked`/`repack_ns` and adds
  `q4_repacked`/`q8_repacked` and per-layout times to model info;
  `bench.rs` reports `q8_0x4` weight layout when repacked. No new
  dependencies; Q4_0 behaviour, thermal policy and token limits are unchanged.

Checks run: `cargo fmt --all -- --check` and `cargo clippy --workspace
--all-targets -- -D warnings` PASS; `bash tools/ci/nostd.sh all` **6/6 PASS**;
`cargo test --release -p inference-core --test q4_0x4_repack --test
accelerator_dispatch` **7 + 8 passed**; `cargo test --release -p model-store
--test estimate_alloc` **1 passed**; `cargo test --release -p platform-hosted
--test prefill_gemm_parity` **4 passed**; `cd platform/android && cargo test`
**14 passed, 2 ignored (real-model debug tests)** and `cargo test --release`
**16 passed** (new Q8 repack/accelerator tests included); `bash
tools/qemu-smoke.sh` PASS; `bash tools/qemu-infer.sh` PASS; `bash
tools/qemu-disk-model.sh` PASS (Q4_0: `q4_0x4 tensors=211`, `q8_0x4
tensors=0`, 64 tokens match). QEMU disk run of `smollm2-135m-q8_0.gguf`:
repack on printed `q4_0x4 tensors=0 bytes=0 ms=8` and `q8_0x4 tensors=211
bytes=142884864 ms=306`, repack off printed no `REPACK` lines, both runs
INFER PASS with 64 tokens equal to `tests/vectors/smollm2-135m-q8_0.json`.
These QEMU runs are emulated; no phone, adb or fastboot was used.
