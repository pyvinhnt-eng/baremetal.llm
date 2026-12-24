# Profiling on Android and bare metal

Off unless asked for: without the option or boot argument nothing is wrapped, timed or recorded, and `gpu-offload`'s
calls are unchanged. **HARDWARE VERIFIED** on bare metal: `SESSION-14.md` says what bounds a Loyal token, `SESSION-15.md` what
the later changes were worth.

## What is measured

One line format on both systems, `bmprof <kind> key=value ...`; on bare metal each line starts with `BMLLM: `.

| Lines | From | Content |
|---|---|---|
| `phase` | a profiled run | tokens, wall time, time covered by the parts |
| `op` | a profiled run | per phase, layer and tensor: wall time, CPU weight bytes, submit, CPU rows beside the GPU, finish, whole GPU calls, and the GPU's counters |
| `mem` | `profile-mem`, `membench` | read, write, copy: CPU cores alone, GPU alone (`read`, `add`), both at once |
| `sync` | `profile-mem`, `membench` | pool round (workers polling, and asleep), empty submission: submit, wait (polling the fence, or sleeping), GPU busy |

- Layers and names come from the tensor a matrix lies in (`crates/gpu-offload/src/profile.rs`). An operation without a
  matrix (norm, attention, conv, delta net) counts in the layer of the matrix before it, so a layer's first norm counts
  in the layer before.
- Times are the calling thread's wall time. A round of the worker pool is timed as a whole. Gate and up (or Q, K, V)
  computed in one round share its time by their sizes.
- The GPU's counters are busy (its own 19.2 MHz counter), wait (CPU finished first), idle (GPU finished first),
  command building, submit to completion, activation repack and write, output read, sibling copies, sensor reads.
  Queue wait inside the ioctl is still not separate: submit less busy holds both.
- `bytes` is the weight bytes of the CPU's rows, once a call. A batch kernel reads them once for several tokens, so in
  prefill it is what was asked for, not what was read.

## Memory and synchronisation: what each number is

- CPU: 64 MiB over all pool workers; `read` reads it all, `write` fills it, `copy` copies half onto the other half
  (the figure counts bytes copied; the traffic is twice that). Median of 9 passes.
- GPU: 32 dispatches in one submission over 16 MiB buffers; rates use the GPU's busy time. `read` is `stream_ldg`
  (one front, 4096 fibers). `add` is `c = a + b`: two reads and a write, counted as one buffer's bytes.
  **There is no GPU write-only or copy kernel**; making one needs the shader compiler (stream E's files).
- Both: the CPU repeats its pass for 90 % of the GPU's time alone while the submission runs. The GPU's last part may
  run alone, so its contended rate is a little high.
- These read kernels use global loads. Loyal's `t2` kernels read through a texel buffer, whose rate is not measured
  here (`kgsl-run limit` has `stream_tex`).

Mac, 4 workers, only to show the tool works (HOST MEASURED, a loaded machine): CPU read 57 and 114 GB/s in two runs,
write 93 to 99, copy 42 to 72; pool round 2 to 3 us warm, 5 us idle.

## Cost of a profile

Mac, Qwen3.5 `Q4_0`, 32 tokens, 4 workers, alternating, 4 runs each: 90 to 101 tok/s without, 74 to 92 with; the other
agents' builds were running, and two of the four pairs were within 1 %. Profiled tokens per second on the phone are
**not** to be quoted as speed. A first version timed each worker's small piece and took decode from 52 to 36 tok/s in the one pair tried
on the loaded Mac; it was replaced.

## The summary

```sh
python3 -I tools/phase27/profile-summary.py RUN_PROFILE MEMBENCH_OUTPUT [--layers]
```

It takes plain files or whole serial logs. For each phase it prints ms a token by part of the calling thread's time
(these do not overlap), the GPU's counters, each operation with what bound it (`GPU` if the CPU waited longer than the
GPU) and the rate the CPU asked memory for, and, with a membench, an ESTIMATE of the CPU time lost to the GPU's use of
memory. For Loyal the parts answer the question directly: GPU kernel time shows as "waiting for the GPU", CPU ternary
rows as "CPU rows beside the GPU", the `Q3_K` head as `output head Q3_K`, the rest by name.

## Phone commands

### Android

Build as in [Q4X4.md](Q4X4.md), push `bmllm`, then, screen on, phone cool:

```sh
./bmllm profile-mem --affinity fast --gpu-max-clock > mem.txt
./bmllm run --model $LOYAL_12L --prompt "$P" -n 32 --affinity fast --print-token-ids --gpu-max-clock \
    --gpu-share 80 --profile prof80.txt
```

`$LOYAL_12L` is the truncated file of `tools/phase26/truncate_gguf.py` (all of Loyal does not fit under Android).
Add runs with `--gpu-share 60`, and without any `--gpu` flag (`prof-cpu.txt`), with the same prompt. Check that the
profiled runs print the tokens of the unprofiled ones, and run one without `--profile` beside each to see its cost.
`profile-mem` allocates about 112 MiB and takes a few seconds; the GPU part stops at 65 C like every submission.

### Bare metal

The image needs the `alioth-gpu-infer` feature as for `gpuinfer` (`docs/phase26/LOYAL-GPU.md`). Boot arguments, added
to the ones in use for a GPU run (`bmllm.failsafe=reset` is required, with its deadline and watchdog arguments):

```
bmllm.mode=membench bmllm.gpu=infer bmllm.gpu_level=7 bmllm.gpu_arena_mb=128 bmllm.failsafe=reset
bmllm.mode=gpuinfer bmllm.profile=1 bmllm.gpu=infer bmllm.gpu_level=7 bmllm.gpu_arena_mb=5100 bmllm.model=<path> bmllm.gpu_share=80 bmllm.tokens=32 bmllm.failsafe=reset
```

Without `bmllm.gpu_arena_mb` no memory is set aside and the GPU is refused. `membench` ends with `BMLLM: MEMBENCH PASS`. A profiled `gpuinfer` prints its `bmprof` lines after `GPU_STATS`; full
Loyal prints a few hundred lines, so allow for the serial time. The chat modes are not profiled.

For the summary give it both boots' serial logs.

## What the phone session should check

1. `membench` / `profile-mem` finish, and the GPU read rate is near session 9 to 12's figures.
2. Profiled and unprofiled runs give the same tokens, and what profiling costs in tok/s.
3. `covered_ns` against `wall_ns`: the part "outside the backend" should be small.
4. For Loyal at 80 %: the summary of decode. That is the answer to brief item 6.

## Not covered

- MTP runs (`--profile` refuses `--mtp`), `bmllm bench`, `--soak` repeats and the kernel's chat modes.
- Prefill in shared mode splits a chunk's time the same way, but per-token figures there are per prompt token.
- Power, clocks and temperatures are not in the lines.
- An output head computed by the GPU alone (`bmllm.gpu_head_share=100`) prints no `op` line: its time shows only in
  `GPU_STATS` and in the part of `wall_ns` that is not covered (session 15).
