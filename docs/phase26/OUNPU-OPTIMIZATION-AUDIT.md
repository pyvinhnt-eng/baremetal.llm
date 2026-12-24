# What OpenUnifiedNPU (OUNPU) has for us (26J-2)

SOURCE VERIFIED against OUNPU `61597cd` and this repo at `872c7320`. Nothing was run. `O:` is an OUNPU
path, `ev7` is `docs/phase26/evidence-gpu7`. Gains are **ESTIMATE ceilings** from our shares, not from
OUNPU's figures. Its evidence is from Vulkan or FastRPC, not from our PM4/KGSL path.

## Our measured shares (the base for every gain)

Android hardware, sessions 7 and 8. CPU against GPU decode: SmolLM2 `Q4_0` 186 / 66 tok/s (2.8x), TinyLlama
`Q4_0` 38.3 / 6.7 (5.7x), Loyal 12 layers `TQ1_0` 5.30 / 4.51 (1.18x). Loyal prefill 30.3 / 13.7 (2.2x).

| Share of prefill + decode wall time | SmolLM2 | TinyLlama | Loyal 12 |
|---|---:|---:|---:|
| total, ms | 502 | 2573 | 6299 |
| GPU busy | 81% | 97% | 74% |
| in submission but GPU idle (submit cost) | 11% | 1% | 1% |
| offload host work: repack, write, read, sibling, heat | 2% | under 1% | 2% |
| other time in offloaded calls (includes command building) | 3% | under 1% | 1% |
| between offloaded calls (CPU ops) | 4% | 1% | 21% |

Raw: `ev7/{smol,tiny}-gpu.txt`, `ev7/loyal/gpu.txt`. GPU busy over submission time is 88% / 99% / 99%.
Rates in G weight-tokens/s (weights = GPU bytes / 0.625 for `Q4_0`): SmolLM2 GPU 11.7, CPU 25; TinyLlama
GPU 8.2, CPU 40; `TQ1_0` GPU 40 (one token) and 70 (batch), CPU 34 and 138.

**So:** for `Q4_0` no host-side or residency change can close a 2.8x to 5.7x gap; only a kernel about 3x to
5x faster can. For Loyal, prefill on the GPU loses; decode is close enough for host work to matter.

## Matrix

Each item: source / does / evidence / ours / missing / class / gain.

**1. Device-resident weights.** `O:backends/vulkan/src/device/prepared.rs:35-126`; packs once into
device-local memory (i8, f32, f16, `Q8_0`). Evidence: `O:backends/vulkan/results/bench-prepared-poco-f3.txt`,
prepare 9 to 94 ms, i8. Ours: `crates/gpu-offload` `upload` (`TQ1_0`, `Q4_0`, `Q8_0`), file pages dropped.
Missing: nothing. Class: already implemented. Gain: 0.

**2. Persistent activation buffers.** `prepared.rs` keeps A/C scratch per kernel. Ours: `Scratch`, grown in
powers of two, never freed; host `Staging` reused. Missing: nothing. Already implemented. Gain: 0.

**3. Intermediate tensor residency.** `O:backends/vulkan/src/device/batch.rs` plus graph intermediates
(`0f99771`). Evidence: docs table only, `O:docs/hardware/poco-f3.md` (7B-shaped layer, prefill 128: 779
ms per node, 724 batched; no raw file found). Ours: every output returns to the CPU. Missing: GPU RMSNorm,
SiLU-mul, attention, RoPE. Requires PM4 kernels and hardware validation. Gain: at most the submit and
host rows above, 16% SmolLM2, 2% TinyLlama, 4% Loyal; CPU ops moved to the GPU could add part of the 21%.

**4. Device KV cache.** `O:crates/openunifiednpu/src/device_kv_cache.rs`, `backends/vulkan/src/device/kv.rs`
(f32). Evidence (docs table only): one 7B layer decode 51.6 ms, 31.3 with one submission per KV side, CPU
23.7. Ours: KV in CPU memory. Class: **measured and rejected** there for decode. Attention is 60 ms of
4713 ms Loyal GPU prefill (`ev7/loyal/gpu-profile.txt`, summed over threads). Gain here: none expected.

**5. Weight sharing across prompt lengths.** `prepared.rs:280,693` (`d306152`). Evidence: docs table, 228 MB
saved per further length. Ours: GPU weights do not depend on token count. Already implemented. Gain: 0.

**6. Descriptor caching.** `prepared.rs`, `batch.rs` `BatchCache`. Evidence: raw STAGES lines in
`O:backends/vulkan/results/vk_check-release-eng-poco-f3.txt`: descriptor 4 to 11 us, record 30 to 63 us
per call. Ours: no descriptor sets; push words and addresses written per dispatch. Not applicable (PM4).

**7. Command buffer caching.** `O:backends/vulkan/src/device/mod.rs:44` (`recording_cache`): key of buffer,
generation, constants; reuse only if all buffers are live. Ours: `Runner::build_and_begin` rebuilds the
stream each time. Missing: templates and address patching. Requires PM4 implementation. Gain: at most
the "other" row, 3% SmolLM2, 1% or less elsewhere. Validate: stale-generation test.

**8. Batched submission.** `batch.rs:141` `plan_step_barriers` (RAW, WAW, WAR), one command buffer, one fence.
Ours: `Runner::batch`, up to 8 dispatches, Q/K/V and gate/up already share one (`for_each_shared_input`),
so brief stages B1 and B2 exist. Missing: hazard planner for dependent dispatches. Planner is directly
reusable after `no_std` extraction; barriers need PM4 work. Gain: at most the submit row, 11% / 1% / 1%.
B3 and later need item 3 first.

**9. Fewer fence waits.** One fence per batch; no lock held across the wait (`batch.rs` header). Ours: marker
poll up to 10 ms, then ioctl. Already implemented. Gain: 0 beyond item 8.

**10. CPU/GPU overlap.** `O:crates/openunifiednpu/src/cooperative.rs` (row split). Ours: `begin_batch` /
`finish_batch`, `--gpu-share`. Missing: phone numbers (no share run in `ev7`: NOT TESTED). Already
implemented; requires hardware validation. Gain if nothing slows, decode per Loyal token: matmuls 4.56 G
weight-tokens at 34 + 40 G/s = 62 ms, plus 55 to 108 ms of other work (CPU run / GPU run), so 117 to 170
ms against 189 CPU. The shared memory bus and item 13 decide where in that range.

**11. Prompt on GPU, decode on CPU.** `O:crates/openunifiednpu/src/decoder.rs:236` `on_runtime`;
`ounpu generate --decode-policy`. See the next section. Class: directly reusable idea; **does not hold
here** in that direction. CPU prefill with GPU decode is the only split that could (item 10 first).

**12. Quantized layouts.** `O:backends/vulkan/shaders/matmul_q8_0.comp`, `pack.rs`; `Q8_0` with f32
activations, i8, f16. Ours: `crates/adreno-repack`, `TQ1_0`/`Q4_0`/`Q8_0` with int8 activations and
`dp2acc`. Lesson to check: adjacent invocations load adjacent words (their strided version was 2x
slower, shader comment). Their i8 GPU is slower than CPU on every shape measured (`bench-prepared`, p50:
1x768x3072 1.88 ms GPU against 0.135 CPU; 1500x768x3072 78 against 44). Nothing to port as code.

**13. CPU affinity.** `O:backends/cpu/src/affinity.rs`: big cores by `cpuinfo_max_freq`, pinning; a fix for
parked cores being lost from the mask. Evidence: docs tables only; pinned helped the 0.5B model (96 against
249 to 269 ms per token) and cost 20% after a 4-token prompt. Ours: none on the host (`bench.rs:598`).
Missing: all. Directly reusable (Linux only; not for bare metal). Gain: outside the layers a Loyal decode
token takes 94 ms with the GPU against 53 ms without (session 7, from 12 minus 4 layers), so up to 41 of
222 ms (18%). Cause INFERRED: log each thread's core and the clocks first.

**14. Thermal scheduling.** `O:docs/scheduling.md`: thermal state only keys profiles; benches stop at a
limit. Ours: Phase 25 governor, heat check in the GPU path. Ours is ahead. Nothing to port. Gain: 0.

**15. GPU memory accounting.** `O:crates/openunifiednpu/src/runtime/memory.rs` `Budget::reserve` before any
allocation; driver `prepare_bound`; quarantined memory stays charged. Ours: `Stats.weight_bytes` only; no
admission (`platform/hosted/src/admission.rs` does not count GPU). Requires `no_std` extraction of the
arithmetic. Gain: no speed. Loyal whole needs about 6.3 GB of GPU buffers, MemAvailable about 3.3 GB, so
it must be refused before allocating. Validate on host with a failing allocator.

**16. Cooperative CPU/HVX/GPU.** `cooperative.rs`, `docs/cooperative.md`. Raw:
`O:docs/hardware/data/poco-f3-cooperative-sweep-2026-12-08.{md,jsonl}`, i8 only. Best split against best
single: 1x768x3072 +406%, 1024x384x1536 +34%, 1500x384x1536 +44%, 1500x768x3072 +4% (noise),
2048x1024x4096 -30.5% (47.1 against 67.8 ms). Class: **mostly measured and rejected**; a split call costs
about 0.5 ms (1.4 with DSP). Our matmuls are 4 to 300 ms per call, so splitting overhead matters less,
contention is unknown.

**17. Measured and rejected (all of them that bear on us).**
- Exact i8 on FP32 units: correct, 1.01x to 2.24x slower (`vk-i8f32.md`, `vk_check-poco-f3-i8f32.txt`).
- 8x8 register blocks, 256+ invocation wide tiles: spill, 287 to 710 ms, device lost (`vk-gemm-optimization.md:66`).
- First portable kernels 2.6x to 5.8x slower than tuned ones (`vk-gemm-optimization.md:26-29`).
- Direct read of GPU output: 99 ms of a 140 ms call (1500x384x1536 STAGES); staged copy was the cure.
  We fixed the same problem with cached, I/O-coherent buffers (read now 4 to 53 ms per run).
- GPU KV and whole-layer GPU decode: slower (item 4). Turnip driver: not a runtime option for us.
- HVX source-level B-tile pipelining: no gain, reverted (`docs/blockers.md` 12). HVX+HMX chaining: no-go.
- 32-key against 24-key attention tiles: 24 slower, removed.

**18. Hardware limits they found.** A650 i8 GPU slower than CPU on INT8; two clock states about 2.2x apart,
so warm up before timing (we hold the clock with `--gpu-max-clock`); CPU, GPU and DSP share memory
bandwidth; Android moves short bursts to slow or down-clocked cores; DSP and FastRPC floor 118 to 165 us
per call. All are inputs to our cost model. None needs code.

## Why their GPU prompt, CPU decode won, and why not here

Their CPU never quantizes activations (`O:backends/cpu/src/q8.rs:31-34`: binary32 products, no `SDOT`), so
CPU prefill is slow. From `O:docs/hardware/poco-f3.md` (docs tables, no raw file):

| Their run | CPU prefill, G weight-tokens/s | GPU prompt |
|---|---:|---:|
| 7B-shaped layer, 128 tokens, 202 M weights, `Q8_0` | 23 to 25 | 38 |
| Qwen2.5-0.5B `Q8_0`, 403 tokens, about 358 M weights (ESTIMATE from its config) | 11 | 19 |

Their GPU beat their CPU by about 1.7x; decode stayed on CPU (GPU 6.5 against CPU 8.5 on the layer,
0.6 against 3.5 on the 0.5B model).

Ours: `Q4_0` CPU prefill about 59 (TinyLlama) against GPU bench batch 24 and end to end 8; `Q8_0` CPU about
33 (SmolLM2, 4 tokens, short) against bench 23; `TQ1_0` CPU 138 against GPU 64 to 79. **GPU prompt does not
win for `Q4_0`, `Q8_0` or `TQ1_0`.** Caveats: the `Q4_0`/`Q8_0` CPU prefills are 4 and 5 token runs, and the
`Q8_0` GPU figure is a microbenchmark, so measure a 128-token prompt once before closing the question.

## Worth porting, ranked (at most 8)

1. CPU thread placement beside the GPU: `O:backends/cpu/src/affinity.rs` to `platform/hosted/src` and
   `crates/worker-sync`. Ceiling 18% of Loyal decode. First log cores and clocks.
2. Measured path choice with a CPU default and 5% margin: `O:crates/openunifiednpu/src/scheduler.rs`
   (`PathSelector`, line 82) to a `no_std` policy used by `crates/gpu-offload`. Avoids 1.18x to 5.7x losses.
3. Backend per phase (prompt / decode): `O:.../decoder.rs` `on_runtime` to `platform/hosted/src/gpu.rs` and
   `gpu-offload` (choose by `tokens`). Keeps Loyal prefill at CPU speed instead of 2.2x slower.
4. Memory admission before upload: `O:.../runtime/memory.rs` to `gpu-offload` `upload`. No speed.
5. Hazard planner for dependent dispatches: `O:.../batch.rs:141` to the shared planner. Ceiling 11%
   SmolLM2, 1% others; needed before any residency.
6. Recording reuse keyed by buffer generation: `O:.../device/mod.rs:44` to `crates/kgsl` `Runner`. Ceiling 3%.

Outside this list, but first in value: **run `--gpu-share` on the phone** (ours already, item 10).

## Do not port

Vulkan shaders, pipelines, descriptors and staging copies; the device KV cache and GPU attention; GPU
prompt-plus-CPU-decode as a default; cooperative DSP+GPU splitting; the i8-on-FP32 kernels; Turnip.

## What the shared planner must keep free of KGSL

Today `gpu-offload` mixes policy, buffer ownership and `std` (`HashMap`, `Mutex`, `Instant`), and the
`Device` trait and `Runner` live in `crates/kgsl` (`gpu.rs`), so the planner depends on a crate named for
Android. `drivers/adreno`, `adreno-package`, `adreno-repack`, `device-memory` are already `no_std`.
For a native transport:
- Move the `Device` trait, `Runner` and the dispatch planning (`plan`, work limits) into a `no_std` crate
  with no allocation in the submit path: fixed tables sized at load, caller-provided storage.
- The trait speaks in buffer handles, device addresses, `u32` words, a completion value and a deadline.
  No file descriptors, ioctl numbers, KGSL flags or memory-type strings (`scratch_memory`).
- Time comes from an injected tick clock (`backend_api::TickClock` exists). Heat, clock requests and
  quarantine are trait calls; native code needs GMU, SMMU and cache maintenance behind them.
- Coherence is a property of the buffer ("needs clean", "needs invalidate"), never assumed.
- Measured costs carry the transport in their key: KGSL numbers must not steer bare metal.
- Kernel choice stays by package metadata; nothing in a model file picks code.

## What Hexagon v66 (HVX) needs from the same interfaces

OUNPU has a FastRPC host and DSP module (`O:backends/qualcomm`) with i8 HVX kernels: 38 ms against 44 ms CPU
at 1500x768x3072 in the raw `bench-prepared` file, 37 against 28 in the later docs table (faster CPU
kernels). Its batch design (`O:docs/research/batch-protocol.md`) is design only; the built batch path is
HMX (v73+), not for this phone. So:
- Operation and type capabilities per device, with "unavailable" as a normal answer. v66 HVX has **no
  floating point** (`HEXAGON-HARDWARE.md`): integer block sums only, the float step on HVX not at all.
  The planner must allow an accelerator to return `i32` block sums or the CPU to finish.
- Prepared weights in a device layout of its own (not the Adreno repack), sized by a bound asked first.
- Submit and wait with a deadline, a quarantine rule, and one submission carrying a list of operations.
- No PM4 words, dispatch sizes, descriptor limits or cache flags in the shared types.
- The same budget, per-phase timing and reference check (`--gpu-check` style) for every device.
- HVX, HMX, HTA and other NPUs as separate capabilities; only HVX exists here. Transport (FastRPC on
  Android, `qcom-ipc` on bare metal) and firmware authentication stay below the interface.
