# Choosing between the CPU and the GPU

What runs today is a fixed rule from measurements, **not** the adaptive cost model of the brief.

| `auto` (`platform/hosted/src/gpu.rs`) | Prefill | Decode |
|---|---|---|
| model with `TQ1_0` matrices, `t2` layout | 60 % on the GPU | 80 % |
| same, `tq1` layout (when `t2` does not fit) | CPU | 50 % |
| any other model | CPU | CPU |

`auto` is asked for with `--prefill-backend auto --decode-backend auto`; without options everything runs on the CPU.

## Around the rule
- Checked first: free memory for the planned GPU bytes, and that the GPU is cool (60 C to start).
- A GPU error, timeout or 65 C moves the rest of the run to the CPU; there is no switching back, so no flapping.
- A phase that asked for the GPU prints one `gpu-fallback:` line per type and reason for work the CPU did.
- `--gpu-balance` moves the share during a run. It gained no more than the noise (session 9) and is off.
- KV cache, recurrent and conv state stay in CPU memory, so a change of phase moves nothing.

## Why there is no cost model
The measured choice is the same at every point tried: ternary matrices gain from sharing, all others lose. A
model would need profiles per device, driver, kernel and shape to return the same answers. It becomes useful with a
second kind of matrix or device for which the answer depends on the prompt length or the heat.

Android figures are not used for bare metal: there the share is a boot argument (`bmllm.gpu_share`, 80 used).

NOT TESTED: other shares for full Loyal, a rule that reacts to heat, `auto` on another phone. HVX is refused as
unavailable; what it would need is in [HEXAGON-HARDWARE.md](HEXAGON-HARDWARE.md) and the
[audit](OUNPU-OPTIMIZATION-AUDIT.md).
