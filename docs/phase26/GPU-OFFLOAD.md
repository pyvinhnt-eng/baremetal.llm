# 26J-1: matmuls on the A650, everything else on the CPU (Android)

`bmllm run|bench --gpu`, off by default. Built; **nothing here has run on a
GPU**. HOST TESTED against a simulated device, CROSS-COMPILED for Android.

## Where it sits

- **Hook:** the existing `compute::Backend`. `GpuBackend` wraps the CPU backend
  and takes `matvec`/`matmul` of uploaded matrices; all else is forwarded. One
  trait method, off by default: `takes_whole(w)` (the engine then calls
  `matmul` once from the dispatching thread instead of splitting rows over
  workers).
- **Code:** `crates/kgsl` holds the ioctl, heat and submission code moved from
  `tools/kgsl-run` (which now depends on it). `crates/gpu-offload` holds the
  backend, the weight upload and the policy.
- **Matrices:** `Model::for_each_projection_matrix` (layer matrices and output
  head), matched by data pointer, type and shape. `--gpu` takes `TQ1_0` only;
  `--gpu-all` also `Q4_0` and `Q8_0`, which the GPU runs slower than the CPU,
  for correctness tests. MTP matrices, `K` quants, `F32`/`F16` and the
  embedding lookup stay on the CPU. Kernels: the six `_dp2` packages, embedded;
  nothing from a model file chooses code.

## Buffers

The backend owns every GPU buffer; none is freed before exit, so an unfinished
submission can never write freed memory. Per matrix: scales and data, repacked
once at load by `adreno-repack` straight into the mapping. Shared scratch: the
activations and one output per group member, grown when needed. With `--gpu` the
GGUF file is mapped privately instead of read, and the pages of uploaded tensors
are dropped, so the CPU copy is the file itself. `Q4_0x4`/`Q8_0x4` repacking is
off (the GPU needs the file layout).

## A submission

Matrices of a layer that multiply the same input (Q/K/V, gate/up, Qwen3.5's
qkv-gate/beta-alpha; `Model::for_each_shared_input`) go in one: the first call
computes all, the others are served from the result, and only if their
activations are the same bytes. This needs no change in the engine's order and
works in its graph executors. Loyal: 256 submissions per token instead of 400.

One submission holds up to 8 dispatches and 2^29 weight-tokens, a dispatch up
to 2^27; larger calls are split by rows (`first_row`/`row_count`). Outputs are
copied out only after every submission of the call completed. One token uses
`gemv`, more use `gemm`.

## Time outside the submissions (26J-2)

GPU session 6: half to two thirds of the time was outside the submissions.
Likely cause (inferred, not measured): outputs were read a word at a time from
uncached memory. Changed:

- Activations, outputs and the fence: write-back, I/O-coherent memory, if the
  object KGSL returns keeps both flags, else write-combined as before. Stderr
  says which. Weights, code and command buffers stay write-combined. (Flags:
  Mesa `msm_kgsl.h` 147-158, `tu_knl_kgsl.cc` 310-318 and 1997, MIT, commit
  `fec8830e9c94`.)
- Outputs are copied with one bulk copy per token row, bounds asserted. Sound
  because the device refuses a read while a submission may run, the GPU has
  flushed its caches before the completion marker, the memory is uncached or
  coherent with the CPU's caches, and an opaque ioctl or an `Acquire` load
  precedes the copy.
- Host buffers are reused between calls.
- Completion: the last packet of a batch writes a number of its own to a second
  fence word (the first is completed by every dispatch). The CPU polls it for
  up to 10 ms, then uses the wait ioctl; together at most 1 s. A missing
  marker is an error even if the ioctl succeeds.
- Heat: read after a submission if 100 ms have passed since the last reading,
  the last was 55 C or more, or the submission failed. So under 55 C a reading
  is at most 100 ms plus one submission old. `kgsl-run` still reads every time,
  and its command streams are unchanged.
- Stderr `gpu-time:`: activation repack and write, submit to completion, output
  read, serving siblings, sensor reads, other time in the offloaded calls, time
  between calls, and the GPU's busy time from its 19.2 MHz counter.

Unproven on the phone: whether the flags are granted, whether snooped reads
slow the GPU, the counter packet, and what any of this gains.

## Sharing rows with the CPU (26J-3)

`--gpu-share PERCENT` (default 100, all on the GPU as before): the GPU takes the
first PERCENT of each offloaded matrix's rows, rounded down to 4, and the CPU
workers the rest, at the same time. The dispatching thread submits one command
buffer (at most 32 dispatches) without waiting, the pool computes the other
rows, the workers included, then that thread alone waits (poll, then ioctl, at
most 1 s from then). Only the GPU's rows are repacked and uploaded, so GPU
memory falls with the share, and only their pages of the mapped file are
dropped. Shared-input batching is off (each call is its own submission), and
direct calls that bypass the engine's pooled path stay on the CPU. On a GPU
failure the CPU computes the GPU's rows too; nothing is retried. `gpu-time:`
`submit_ms` is then the time waited after the CPU's part was done.

Simulator: shares 0, 25, 50, 75 and 100 give the CPU's tokens and logits, every
GPU word also compared, on the Llama and the Qwen3.5 (rotated, split
projections, `TQ1_0`) executors and, at 50, 4 layers of real Loyal. A timeout,
missing fence or marker, 65 C or failed allocation in a shared call finishes
with the same tokens. On the phone: not run.

## CPU steps beside the GPU (26J-3)

Session 7, prefill: every CPU operation took 2 to 3 times as long beside the
GPU (`delta_net_step` 1001 against 332 ms, `silu_mul` 145 against 63,
`conv_silu` 131 against 52, summed over threads). Outside the layers, a decoded
token took 94 against 53 ms. Not explained yet. Likely (inferred): while the
GPU runs, the workers sleep after 500 us of polling (`WORKER_SPIN`), the cores
clock down, and each short CPU step starts on a slow core. The other candidate
is the dispatching thread's poll (up to 10 ms) or memory traffic. To separate
them, `gpu-loyal.sh` samples CPU and GPU clocks during every run, and runs
`--gpu-spin 0` (sleep in the ioctl at once). Proposed fix, after those numbers:
sharing keeps the cores busy and may be enough on its own; if the clocks still
fall, keep the workers polling for as long as a submission runs (a pool option,
at the cost of heat). Nothing is changed for it yet.

## Phase policy (26J)

`--prefill-backend` and `--decode-backend cpu|gpu|share|auto` choose per phase;
`hvx` is refused as unavailable. `--prefill-gpu-share` and `--decode-gpu-share
PERCENT` set the GPU's part of a `share` phase (else `--gpu-share`, else 50). A
phase with no `--*-backend` uses the whole GPU or `--gpu-share` when a `--gpu...`
flag is given, the CPU otherwise. A speculative verification batch counts as
prefill.

`auto`: for a model with `TQ1_0` matrices, shares the matmuls of the phases
that ask for it (shares under J-EXEC-4 below), holds the GPU clock and, unless
`--affinity none`, runs on the fast cores. Every other model and phase: the
CPU (session 10: sharing loses on both small `Q4_0` models). Session 8 measured
the first version, decode shared half and half: 7.35 against 4.95 tok/s for the
default CPU run of 12-layer Loyal (ANDROID HARDWARE VERIFIED). The whole 64
layers, heat over long runs and `auto` as it is now: NOT TESTED.

## Cores, balance, spin, memory (26J)

- `--affinity auto|fast|none` (Linux, Android; `auto` below): the main thread is restricted to the
  cores within 25% of the highest `cpuinfo_max_freq` before the pool starts, one
  worker each unless `--workers`. The rule is that of OpenUnifiedNPU
  `backends/cpu/src/affinity.rs` (Apache-2.0, commit `61597cda`).
- `--gpu-balance`: each shared matrix starts at its phase's share and moves 2
  points after every call towards whoever waited less (the finish wait against
  GPU idle time). The GPU holds up to 20 points more rows. Not measured.
- `--worker-spin US`: how long an idle worker polls before sleeping (500).
  For testing why CPU steps run slower beside the GPU; no cause is shown yet.
- The `Q3_K` head stays on the CPU and is split over the pool, so it uses all
  chosen workers.
- Before any upload the planned GPU bytes are compared with `MemAvailable`
  less 1 GiB; if they do not fit, the run says both numbers and uses the CPU.
- After the GPU is turned off its weight buffers are freed, unless a submission
  may still be running (a timeout). Not run on the phone.
- `--gpu-check` now ends with an error if the GPU was not used or was turned
  off, or no word was compared.

No state moves at a switch: only matmuls are offloaded, and KV cache,
recurrent and conv state stay in host memory. Memory holds the rows of the
larger share; pages of the file are dropped only for rows the GPU computes in
both phases. A phase that wants the GPU prints one `gpu-fallback:` line per
phase, type and reason for matmuls that ran on the CPU. Other operations never
run on the GPU and are not listed.

Simulator: all nine pairs of CPU, share 50 and GPU give the CPU's tokens and
logits on the Llama and ternary Qwen3.5 executors, also with prefill and a
decode step each cancelled once and repeated.

## The 2-bit ternary layout (J-EXEC-3)

`--gpu-ternary tq1|t2|auto` (default `tq1` until the phone has compared them).

- `tq1`: 13 words a block of 256 weights, one row an invocation.
- `t2`: 16 words a block (2 bits a weight), four rows interleaved
  (`adreno_repack::t2`, `interleave_rows`). One token uses `gemv_t2r4s`, a
  batch `gemm_t2r4`; both read the one copy. Rows, shares and dispatch splits
  are whole groups of four, so a dispatch takes a multiple of 256 rows.
- `auto`: `t2` when its weights pass admission, else `tq1`.

The same rule applies to `Q4_0` under `--gpu-all`: a matrix of 2^23 weights or
more takes `gemv_q4r4s`/`gemm_q4r4` (measured slower on a SmolLM2 matrix of
0.9 M weights, faster on a TinyLlama one of 11.5 M; the limit between them is
a choice, not a measurement).

Sharing: the GPU's measured `t2` rate at 64 tokens (136 to 157 G
weight-tokens/s, session 9) is close to the CPU's (about 138), so one share for
both phases (50 or 60) is the first thing to try. Then the CPU never needs the
GPU's rows: their pages of the mapped file are dropped after the upload and
stay out. HOST TESTED (simulated device): no CPU matmul starts inside a dropped
range, in either layout, at share 50 in both phases
(`the_cpu_never_reads_the_rows_whose_pages_are_dropped`). This does not hold
with `--gpu-balance` (it moves the share, so nothing is dropped) or with
`--gpu-check` (it recomputes the GPU's rows on the CPU, so the pages come back).
After a GPU fault the CPU reads those rows again, from the file. A bare-metal
build that freed them for good would have no such way back: it would have to
read them again from storage, or stop.

`--gpu-stats` reports each phase's resident memory (`VmRSS`, anonymous and
file parts, at the end of the phase), the layout, and the file bytes left to
the GPU. Whether the driver counts GPU buffers in `VmRSS` is NOT TESTED.

### Weight memory for the whole of Loyal (26.9B)

Computed from the real file's tensor table; the same method gives the
997,785,600 GPU bytes the phone reported for 12 layers in session 7. ESTIMATE
of what is resident: file, plus GPU weights, less the ternary rows the GPU
takes. Not counted: KV cache, activations, scratch, page rounding, or the
temporary heap of the upload.

| GB | share 0 | 40 | 50 | 60 | 100 |
|---|---|---|---|---|---|
| `tq1` | 6.16 | 6.24 | 6.26 | 6.28 | 6.35 |
| `t2` | 6.16 | 6.70 | 6.83 | 6.96 | 7.49 |

Of the 6.16 GB file 5.13 GB are ternary matrices and 1.03 GB the rest. `t2` at
50 needs 0.57 GB more than `tq1` at 50. Keeping both copies of the GPU's rows
(nothing dropped) would add 2.6 GB (`tq1`) or 3.2 GB (`t2`) at share 50. Full
Loyal with the GPU is NOT TESTED.

## Texel loads, shares of both phases, affinity (J-EXEC-4)

**Kernels.** The `t2` weights are read through a texel buffer
(`--gpu-loads texel`, the default): `gemm_t2r4t4sw_tex` for batches (four rows
and four tokens an invocation, 128-wide groups, activations in shared memory;
221 to 228 G weight-tokens/s at 64 tokens in session 10, against 171 to 177 for
`gemm_t2r4_tex` and 136 to 146 with global loads) and `gemv_t2r4g_tex` for one
token (runs of 16 blocks; 94 to 99 G against 55 to 64, sessions 11 and 12). `global` uses `gemv_t2r4s` and
`gemm_t2r4`; `texel-batches` mixes them. `crates/kgsl` takes at most 256 texel
jobs a submission; ours have at most 32. HOST TESTED: words at 1 to 9 and 61 to
65 tokens, more than one workgroup of rows, every `--gpu-loads`, with faults.

**Layout.** `--gpu-ternary auto` is now the default: `t2` when admitted.

**`auto` shares both phases** of a `TQ1_0` model
(`--prefill-backend auto --decode-backend auto`): 60 % at prefill (session 11) and 80 % at
decode with `t2` (session 12), and nothing at prefill with
`tq1`. `--gpu-share N` (or a phase's own flag) with `auto` gives that share
instead, one equal share for both phases. One upload serves both: the GPU holds
the rows up to the larger share. The pages of the file dropped are those up to
the **smaller** share; the rows between stay resident, since the CPU computes
them in one phase (0.51 GB of full Loyal for each 10 points, about 96 MB of the
12-layer file). The `gpu:` line reports both figures.

**`--affinity auto`**, the default on Android: the fast cores, one worker each,
when cpufreq shows slower cores too, the process may run on every fast one
(`taskset` and cpusets are respected) and `--workers` does not ask for more.
Else as before. `--affinity none` is the old behaviour. Other systems are
unchanged. Session 10: SmolLM2 +25 % prefill and +20 % decode, TinyLlama -4 %
and +24 %.

**`--soak SECONDS`** repeats the run, comparing every token, and prints decode
tok/s every 30 s.

Full Loyal on bare metal: [LOYAL-MEMORY.md](LOYAL-MEMORY.md).

## `--gpu-stats FILE` (26J, `bmllm run`)

One JSON object: per phase the wall time, tokens, time per operation (summed
over threads; a matmul includes its GPU wait), `gpu` records and
`cpu_matmuls`. A record is one phase, type, shape and kernel; the backend does
not know operation names or layers. `gpu` records: calls, tokens, submissions,
fences and CPU waits (one each per submission), dispatches, bytes written and
read, GPU busy, submit-to-completion, command build, repack, write, read,
sibling copy and heat times; for shared calls also the time blocked at the
finish, the GPU idle time and the rows it was given. In shared calls
submit-to-completion overlaps the CPU rows. Matrices that share an input are computed by the
first one's call, so its record has the submissions. `cpu_matmuls`: kernel
calls and thread time, with `fallback` giving why the GPU did not take them
(empty: the CPU was asked for). Weight bytes are in `gpu.weight_bytes`. Without
the option nothing is recorded or timed; with it, a CPU run on the Mac was no
slower beyond noise. Phone cost: not measured.

## Failure

Any KGSL error, timeout, bad fence or heat (60 C to start, 65 C after a
submission) turns the GPU off for the rest of the process. The whole call is
then computed on the CPU from the file; nothing is retried. `--gpu-check` also
computes every call on the CPU, compares all words and exits at the first
difference.

## Same tokens

The reference is the same command without `--gpu`. The offloaded types give the
same bits on `backends/scalar` and `backends/aarch64` (integer block sums, same
block order), and the other operations run the same CPU code either way. The
`TQ1_0` kernel may differ on denormals (`GPU-KERNELS.md`); only `--gpu-check`
on the phone shows whether that happens.

## Expected cost

GPU session 5 (`evidence-gpu5`, clock held at 670 MHz with `--gpu-max-clock`):
an empty submission takes 310 us; `gemv_tq1_0_dp2` 28 and `gemm_tq1_0_dp2` 68
G weight-tokens/s, `Q4_0` 6 and 24 (corrected in session 8: these were twice as high). Without the option the clock is mostly
305 MHz and the rates about half. Estimates, kernel plus submissions only:

| One decode token | submissions | overhead | compute | CPU measured |
|---|---:|---:|---:|---|
| Loyal `TQ1_0` | 256 | 80 ms | 600 to 870 ms (at 40 and 28) | 0.97 tok/s, about 1000 ms (bare metal) |
| SmolLM2-135M `Q4_0` | 121 | 38 ms | 22 ms | 131 tok/s (Android) |
| TinyLlama `Q4_0` | 89 | 28 ms | 184 ms | not measured on this phone |

So the GPU alone is about as fast as the CPU for Loyal's decode and slower for
its prefill; a gain needs both at once (`--gpu-share`). `Q4_0` loses, which is why it is off by default. Sustained
heat at 670 MHz is not measured; 65 C ends the GPU part of a run.

Measured afterwards (session 6, `--gpu-all`): same tokens as the CPU, and
SmolLM2 11.6 against 182 tok/s, TinyLlama 3.1 against 38.1: worse than the
table, with most time outside the submissions (next section).

**Memory:** GPU `TQ1_0` buffers are 3.7% larger than the file tensors. For all
of Loyal that is about 6.3 GB that cannot be paged out: it does not fit under
Android (MemAvailable about 3.3 GB), hence the truncated files below.

## Later

Rows of one matrix split between GPU and CPU workers: `GpuBackend::offload`
already takes a row range; the engine would hand it part of the rows. Not built.

## Built and checked

`cargo test -p gpu-offload` (and `--release ... -- --ignored` for the large
models, about 3 minutes). The simulated device (`tests/support/sim.rs`) decodes
the real command stream and computes each dispatch from the repacked buffers
with its own code, as the GLSL does.

- Every type, 1 to 5 tokens, row ranges and a call split in two: the words of
  `backends/scalar`.
- The same tokens and logit bits as the CPU, every call also compared, for a
  mixed `Q4_0`/`Q8_0`/`F32` Llama, synthetic `TQ1_0` Qwen3.5 (rotated and not),
  stories260K, SmolLM2 `Q4_0` and `Q8_0`, TinyLlama `Q4_0` and Qwen3.5-0.8B
  `Q4_0`, and 4 layers of real Loyal (rotation included), 9 prompt tokens and 6
  greedy steps (all types offloaded).
- Shared inputs: one submission, and a sibling computed ahead is not used for
  other activations.
- A timeout, a missing fence or end marker, or 65 C at each submission of the mixed model, and
  a failure of each allocation: same tokens, no further submission, clock
  request given up. A warm GPU or refused clock request: CPU run.

**Not proven:** on the phone, the cached buffers, the marker polling, the
counter packet, `TQ1_0` results and speed, memory use of the truncated Loyal and
the heat handling; `TQ1_0` denormals. `Q4_0` ran there before this change
(session 6). After a fallback the CPU reads uploaded
matrices from the mapped file again.

`integrations/ounpu-android/Cargo.lock` does not list the new path crates yet:
it has uncommitted edits in another checkout and needs a refresh there later.

## On the phone

```sh
NDK=$HOME/Library/Android/sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/darwin-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$NDK/aarch64-linux-android30-clang
RUSTFLAGS="--remap-path-prefix=$PWD=. --remap-path-prefix=$HOME=~" \
    cargo build -j4 --release --target aarch64-linux-android -p platform-hosted --bin bmllm
tools/phase26/gpu-offload.sh models/smollm2-135m-q4_0.gguf models/tinyllama-1.1b-q4_0.gguf gpu-offload-out
python3 -I tools/phase26/truncate_gguf.py /path/to/loyal-6gb.gguf target/loyal-trunc --layers 4 12
tools/phase26/gpu-loyal.sh target/loyal-trunc/loyal-6gb-12l.gguf \
    target/loyal-trunc/loyal-6gb-4l.gguf gpu-loyal-out
```

Screen on and unlocked, plugged in, phone cool. Both scripts refuse a phone that
is not awake and remove the files they pushed, on success and on failure. The
first: `--gpu-check` on SmolLM2, then tokens and `decode:` speed of plain
against `--gpu-all --gpu-max-clock` for SmolLM2 and TinyLlama.

All of Loyal cannot be tested under Android: MemTotal is 7.6 GB and
MemAvailable about 3.3 GB. `truncate_gguf.py` keeps the first layers (whole
periods of three recurrent and one attention layer); **the text is
meaningless**, only tokens compared with the CPU and time per layer count. 12
layers: file 1.95 GB, about 1.0 GB of GPU weights. The second script stops
under file size + 1 GiB of free memory, runs `--gpu-check` for 2 tokens, then 8
tokens after a 65-token prompt on CPU, GPU, GPU shares 40, 50 and 60, GPU
without polling, `--op-profile` of four of those, and, if under 2 minutes have
passed, the 4-layer file for a per-layer time and an ESTIMATE for 64 layers.
Clock sampling adds a small `adb` command about twice a second.
On the Mac the 4-layer file gives the CPU's tokens and logits in the simulator,
rotation included (`cargo test --release -p gpu-offload -- --ignored
truncated_loyal`, under 1 minute); 12 layers were only run on the CPU.

## Phone commands (26J)

```
tools/phase26/gpu-balance.sh target/loyal-trunc/loyal-6gb-12l.gguf OUT1
tools/phase26/gpu-prefill.sh target/loyal-trunc/loyal-6gb-12l.gguf OUT2
```

Each prints a summary by phase (`gpu-stats-summary.py`) and removes what it
pushed. Times are estimates, not measured.

### Shares and heat (J-EXEC-4, NOT TESTED on the phone)

```
tools/phase26/gpu-t2.sh target/loyal-trunc/loyal-6gb-12l.gguf OUT_T2
tools/phase26/gpu-soak.sh target/loyal-trunc/loyal-6gb-12l.gguf OUT_SOAK
```

`gpu-t2.sh`: prefill/decode shares 50/50, 55/60, 60/60, 60/65, 65/65, global
loads at 60/60, CPU on the fast cores; 3 rounds after one `--gpu-check`.
`gpu-soak.sh`: 5 minutes of decode on the CPU, then shared, each from below
45 C, with clock and temperatures every 30 s, stopped at 65 C.

## Command-stream templates: not built (26J)

With equal inputs batched, a decoded token takes 4 submissions per layer (Q/K/V,
O, gate/up, down; 14 dispatches for 2 layers, counted on the simulator). Each
reads what the CPU computes from the one before, so fewer needs residency
(`GPU-RESIDENCY.md`). Reusing recorded streams would save only command building.
Session 7's `other_ms`, which holds it and all other bookkeeping, was 45 ms
beside 4655 ms of GPU time (Loyal, about 1%) and 15 ms beside 405 ms (SmolLM2,
4% at most). `--gpu-stats` now reports `command_ms` alone; build templates only
if the phone shows it to matter.
