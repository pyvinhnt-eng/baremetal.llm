# Phase 27: the `Q3_K` output head on the GPU

Loyal's `output.weight` is its only `Q3_K` tensor: 248,320 rows of 5,120. The CPU alone takes 86 ms of a
431 ms decoded token for it (`evidence-s14/2-80p.txt`). It can now be split with the GPU like the other matrices.

**Off by default.** Nothing changes unless a head share is given. **HARDWARE VERIFIED** in session 15 (`SESSION-15.md`): the
kernels give the exact words, full Loyal the same tokens. The head costs the GPU about 40 ms a token (INFERRED, runs 1 and 2),
twice the estimate below; 80 and 100 % decode fastest.

## What changed

- `adreno-repack`: `q3_k`, the GPU layout. 27 words a block: the low quant bits side by side for `dp2acc`, the high
  bits, and the file's 12 scale bytes unchanged.
- Kernels `gemv_q3kr4_tex_dp2`, `gemm_q3kr4_tex_dp2` (`gen_kernels.py`): 4 rows an invocation, weights from a texel
  buffer. Integer block sums, then the float steps in the order of the scalar `dot_row_q3_k`.
- `split-load`, `gpu-offload`: the layout, both loaders, and `head_percent`, apart from the other shares.
- Bare metal: `bmllm.gpu_head_share=0..100`, default 0, logged in `GPU_SPLIT`. Hosted: `--gpu-head-share`.
- **A bug this would have hit:** a rotated model (Loyal is one) offers only `TQ1_0` matrices to accelerators, so the
  head was never handed to the GPU. The GPU walk is now `Model::for_each_offload_matrix`. The accelerator walk is
  unchanged.
- `gpu-runner`: `MAX_WORDS` from 2^25 to 2^27, so the whole head is one buffer (134,092,800 words).

The head is computed only for the last token of a prompt, and once a decoded token. A test counts the calls.

## Bytes

HOST TESTED, from the 12-layer Loyal plan (its head is the full model's):

| head share 100 | bytes |
|---|---|
| CPU rows freed from the heap | 546,304,000 |
| GPU rows added to the arena | 556,236,800 (+1.8 %) |
| GPU output buffer | about 1 MB a token computed at once |

The rows move; they are not copied. The arena is set aside at boot, so **`bmllm.gpu_arena_mb` must grow** by about
5.3 MiB for each percent of head share. At share 80 the arena of 5100 holds about 4,930 MiB of weights, and the heap
had 719,627,472 bytes free. ESTIMATE for full Loyal:

| head share | `gpu_arena_mb` | heap free after load |
|---|---|---|
| 50 | 5380 | about 700 MB |
| 80 | 5540 | about 700 MB |
| 100 | 5650 | about 690 MB |

## Evidence

| what | result | label |
|---|---|---|
| Both GLSL shaders run as C++ against scalar vectors (finite, extreme, ranges, more than one tile) | same words | HOST TESTED |
| Repack against `q3_k_quants` over all byte values | same quants and scales | HOST TESTED |
| Simulator against the scalar backend: every share, every row range, extreme scales and activations | same words | SIMULATED |
| Split load, both loaders, head shares 1 to 100: buffers and tokens | equal to the CPU's | SIMULATED |
| Load failing at every read and allocation; a fault at every submission with head shares 60 and 100 | no token from missing rows | SIMULATED |
| 12-layer Loyal, head shares 0, 37, 100: buffers byte-equal, tokens equal | pass | SIMULATED |
| Compiled with the pinned Mesa: 864 and 914 instructions, 32 full registers, 128 `dp2acc`, no spills | builds | HOST TESTED |

All other kernel packages rebuild byte for byte. The simulator computes from the new layout itself; it says nothing
about the compiled code.

## Speed

ESTIMATE only. The GPU reads 556 MB for the head. At 23 to 29 GB/s that is 19 to 24 ms, against 86 ms on the CPU.
A token would go from 431 ms to about 370 ms. **That does not reach 333 ms (3 tok/s) by itself.** With a share below
100 the CPU computes the other rows at the same time, so the best share is for the phone to find.

## Not tested

- `--gpu-balance` with a head share.

## What the phone session was asked to run (done)

1. **Android first** (the kernel alone). Build and push `kgsl-run` as in `docs/phase26/REFERENCE-EXECUTION.md`, then
   `./kgsl-run suite --out suite.json` and `./kgsl-run bench --max-clock --out bench-max.json`. The rows
   `gemv_q3kr4_tex_dp2` and `gemm_q3kr4_tex_dp2` must be bit-exact. The bench rows of 512, 4096 and 16384 head rows
   give the rate. Stop here if a word differs.
2. **Bare metal**, the same 64 tokens as `evidence-s14/2-80p.txt`, with:
   ```
   bmllm.gpu_share=80 bmllm.gpu_head_share=80 bmllm.gpu_arena_mb=5540 bmllm.profile=1
   ```
   Then 50 (arena 5380) and 100 (arena 5650). Keep the other boot arguments.
3. Check in each log:
   - `GPU_SPLIT ... head_share=N`, and `gpu_matrices=401` (400 without the head);
   - `heap_free` after `MODEL_LOAD` against the table;
   - the same tokens as the CPU's;
   - the `name=output type=Q3_K` profile lines (`wall_ns / calls`, 86 ms today) and the time of a token;
   - temperatures.
