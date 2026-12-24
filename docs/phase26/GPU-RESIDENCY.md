# Keeping a whole layer on the GPU (design note, for approval)

Nothing here is built. Numbers: GPU sessions 7 and 8 (ANDROID HARDWARE
VERIFIED), Loyal cut to 12 layers, about 380 M ternary weights a layer.

## What would have to run on the GPU

Only the matmuls run there now. A recurrent layer also needs: RMSNorm (x2),
Hadamard rotation and `Q8_K` quantization before each matmul, conv1d + SiLU,
the DeltaNet state update (sequential over tokens), its norm, SiLU-multiply and
residual adds. An attention layer also needs RoPE, the KV cache and attention.
We have kernels for add, multiply and the matmuls; **all the others are
missing**, about eight. The state update, conv history and KV would move to
device memory, with cancellation and fallback having to bring them back.

Exactness risk: RMSNorm, SiLU, attention and DeltaNet use square root,
division and exponentials. Whether Adreno gives the CPU's words for them is
NOT TESTED; where it does not, tokens can differ.

## Largest gain, by our numbers

| Per decoded token | ms |
|---|---:|
| one layer, CPU | 11.3 (matmuls alone at 34 G/s: 11.2) |
| one layer, GPU matmuls + CPU rest, now | 10.7 |
| one layer, GPU matmuls at 40 G/s, the rest free | 9.5 |
| outside the layers: CPU run / GPU run | 53 / 94 |

For 64 layers: CPU 776 ms, GPU now 779, **best possible residency 661** (15%
over the CPU). 41 ms of the 118 it could remove is only the output head running
slower beside the GPU, which needs no residency. Prefill cannot gain: the GPU
kernel does 64 to 79 G/s against the CPU's 138, so its matmuls alone take about
twice the CPU's whole prefill. `Q4_0` models are 3 to 6 times slower on the GPU.

**Recommendation: do not build residency now.** Revisit if the `TQ1_0` kernel
becomes about 2x faster; then the boundary costs start to matter.

**Gate (coordinator, agreed):** revisit when a `TQ1_0` gemv kernel measures at
least 70 G weight-tokens/s on the phone, or when sharing leaves boundary cost
above 15% of a token. Until then: no residency, no planner crate.

**Revisited after session 12** (the gate was met: 94 to 99 G). A shared layer takes 4.81 ms, a layer's matmuls
alone on the GPU 3.93. With everything else free, 64 layers would take 311 ms against 367 shared: **at most 18 %**
(ESTIMATE), before the cost of the eight missing kernels' own work and their exactness risk. Recommendation
unchanged: do not build it now. Sharing the `Q3_K` head (55 ms, one kernel) could save up to about 7 % if it halved.

## The planner crate, if approved

`crates/adreno-plan`, `no_std` + `alloc`, no KGSL and no engine types.

- Input: operations in program order, each a kernel id, group counts and the
  buffer ranges it reads and writes; buffers are host input, host output or
  temporary.
- Hazards: a barrier only between operations with overlapping ranges where one
  writes (read-after-write, write-after-read, write-after-write).
- Lifetimes: each temporary from first to last use; temporaries with disjoint
  lifetimes share scratch offsets; live ones never do; total bounded.
- Output: submissions of at most N operations and W work, in order, with the
  barriers and offsets. Buffers carry a generation; a plan made for an old one
  is refused.
- Users: `gpu-offload` (KGSL) and `drivers/adreno` (ring buffer), which both
  already build the same PM4 packets.

Today's only user would be the Q/K/V and gate/up batching, which has no
dependencies at all, so the crate is worth writing only with residency or a
second multi-step user.
