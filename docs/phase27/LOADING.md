# Loading full Loyal (stream D)

Goal: under 45 s. **MET on the phone** (`SESSION-15.md`, BARE-METAL HARDWARE VERIFIED): 19.6 to 23.6 s in the finished boots of
session 15, against 50.9 s with `bmllm.load=serial` and the same reads. What follows was written before that; its estimates are kept.

Measured on the phone before this work (`LOYAL-GPU.md`): 63 to 64 s, of which reading is 35 to 37 s (176 MB/s).

## How reading works
- `load` asks the file for up to 1 MiB (`ReadAt`). exFAT looks the path up again at each call, then reads runs of at most
  256 KiB.
- The DSU disk finds the extent and passes whole 4 KiB blocks on.
- `Lun` cuts that into **64 KiB** READ(10) commands, each into a static bounce buffer, then copied out.
- `sm8250::ufs` uses **one slot, one command at a time**, and busy-waits for it, asking every 10 us. No interrupts.
- Full Loyal is about 94,000 commands, about 370 us each.
- The reads run on the calling core (the main one). The driver's state is static and single-threaded, so it stays there.

Why only 176 MB/s is **not known**. The copy out of the bounce buffer takes a few us of the 370, so it is not the cause.
Untested candidates: the cost of each small command at queue depth 1; the link gear or power mode ABL left; the link
sleeping between commands.

### A larger request: done, the default since session 15 (BARE-METAL HARDWARE VERIFIED)
Each READ(10) is 256 KiB; `bmllm.ufs_kib=64` or `128` makes it smaller. 15 boots, no timeout, the checksum right in each. 256 KiB is what one PRDT entry
holds and what the driver already accepted; exFAT already asks for that much. Still only READ(10), one slot, the same
quarantine after a timeout. The bounce buffer is now 256 KiB of static memory.

### A second outstanding request: not done
It needs: a second transfer-request slot of ABL's list with its own command descriptor and bounce buffer; a submit and a
wait in place of `read10`; on a timeout, both slots cleared and both buffers quarantined; and a read-ahead interface through
the DSU disk, exFAT and `ReadAt`, which are all one request at a time. That is a change to a driver that talks to the
phone's storage, through four layers. It should wait for the result of the larger request.

Reading straight into the caller's buffer (no bounce) would save the copy only, about 2 %.

## The pipeline
`split_load::pipeline::load` (no unsafe). The kernel calls it (`gpu_offload::load_split`); `bmllm.load=serial` takes the old
`load::load`.

The file after the header is cut into chunks of whole row groups, one read each. Each round:
1. the calling core stores the chunk converted in the round before into the GPU's buffers, then reads the next one;
2. meanwhile the other cores work on the chunk read in the round before: one task hashes it for the file's digest, one
   takes the digests of the GPU-only rows, and several convert rows and copy the CPU's;
3. all of it ends before the next round.

Two byte buffers and two word buffers go round. A round never leaves a buffer in use, so an error returns at once after the
round's tasks end. One worker does the same steps in turn and gives the same result.

For this `WorkerPool` has one new method, `run_beside`: the given closure runs on the calling thread while other workers take
tasks. The default runs it first. The bare-metal pool (`platform/qemu-virt/src/worker.rs`) publishes the tasks, runs it,
then helps.

### Differences from `load::load`
- All CPU buffers are asked for before the first read.
- A GPU buffer is made when its matrix's first converted chunk is stored, not before its rows are read. Same order.
- Tensors the CPU holds whole are read through the scratch buffer and copied, not read in place.
- Memory: 48 MiB of scratch, against 5 MiB.

### In the kernel
16 MiB of bytes and half as many words, from `crates/gpu-offload/src/load.rs`. Never from inside a pool task. `MODEL_LOAD` prints
`load_ms` for this call alone.

## Evidence
**HOST TESTED**, `cargo test -p split-load`:
- The same CPU bytes, GPU words, GPU-only digests and file digest as `load::load`, on two small models, five share
  settings, five scratch sizes and these schedules: reading first, reading last with tasks in reverse order, and both at
  once with random waits, 1 to 8 workers.
- A read error at every read, a GPU refusal at every matrix, a changed byte at the ends of every tensor, a file cut short,
  and each refusal before the first read (scratch, sidecar, buffers).
- Conversion cannot be made to fail through this interface (the sizes are computed here), so that path has no test.
  Storing cannot report an error (`Sink::scale` and `data` return nothing).

**HOST TESTED on real files** (`--ignored`, see `tests/pipeline.rs`): the same bytes as `load::load` for stories260K,
SmolLM2 Q4_0 and Q8_0, Qwen3.5 0.8B, TinyLlama and 12-layer Loyal.

`load::load` itself is compared with the GPU's whole upload by the existing `gpu-offload` tests.

**MEASURED on the Mac (Apple M5, not the phone)**, `tests/measure.rs`, other work running (load average 4 to 9):

One core: SHA-256 3.0 to 3.3 GB/s; `t2` conversion 1.24 GB/s of file.

12-layer Loyal (1.95 GB), reading slowed to the phone's 176 MB/s, the wait spinning as the driver's does:

| | time |
|---|---|
| reading alone | 11.07 s |
| `load::load` | 12.66 s |
| pipeline, 1 worker | 12.65 s |
| pipeline, 2 workers | 11.08 s |
| pipeline, 4 workers | 11.44 s |

One run each; the 4-worker figure includes starting threads every round on a busy Mac.

**Gate stages passed** (`tools/verify-public.sh`): formatting, clippy, workspace tests, platform host tests, device-write
guard, ounpu-free guard, no_std builds, both kernel builds; the unsafe inventory has no drift. The call above was also
compiled into an `alioth-gpu-infer` kernel, then removed again.

## Phone estimate (ESTIMATE)
What full Loyal costs, from its header (measured): 6.16 GB hashed for the file; 4.10 GB hashed again as GPU-only rows;
4.10 GB converted to 5.17 GB of GPU words.

Assumed: an A77 core does 0.35 to 0.6 of the M5's rate, so SHA-256 1.1 to 1.8 GB/s and `t2` 0.43 to 0.74 GB/s. Not
measured.

- Hashing and conversion on one core today: 11 to 19 s.
- The pipeline hides them behind the reads: an 8 MiB read takes 47 ms; its hashing and conversion take about 15 ms or less
  on three cores.
- **Total: 63 s less 11 to 19 s = 44 to 52 s.**

The same from the other side: 35 s reading, plus storing into the GPU on the reading core (0.5 to 2 s, assumed), plus what
is outside `load` (header, buffers, model setup, `adopt`: never measured on its own). Under 45 s needs the last two to stay
under 10 s.

So the pipeline alone may not be enough. The rest has to come from reading: if `bmllm.ufs_kib=256` reads faster, the total
falls by the same seconds. NEON conversion was not written: conversion is already hidden behind the reads.

## For the phone session
1. With stream A's call: `MODEL_LOAD` must show `verified=true` and sha256 `fd6c4ab8...d079`; the 64 tokens must be the
   reference ones. Note `ms`, `read_ms` and `load_ms`. `load_ms - read_ms` is what reading does not hide; `ms - load_ms` is
   outside `load`.
2. A second boot with `bmllm.ufs_kib=256`: the log must say `ufs: reads of 256 KiB`; compare `read_ms`. A UFS timeout
   quarantines the storage for that boot only.
3. Watch the temperature: four A77 cores now work during the load.
4. Check the console chat and a model chosen in the TUI, which use the same call.
