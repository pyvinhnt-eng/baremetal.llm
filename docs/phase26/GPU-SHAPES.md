# Why real Loyal matrices run slower than `bench` (26J-3)

GPU session 7: 12 layers, 72 tokens, GPU busy 4655 ms.

> **Result (session 8): there was no slowdown to explain.** The 123.4 and 73.6 below are operations,
> two per weight; in weight-tokens they are 61.7 and 36.8, which predicts 5.7 s against 4.66 s
> measured. All hypotheses change the rate by less than about 15%. See
> [GPU-SESSION-8.md](GPU-SESSION-8.md).

## Arithmetic, checked

Weights of 12 layers: 9 recurrent x 383 M + 3 attention x 372 M = 4561 M.
675 calls = 75 matrices x 9, so one 64-token prefill batch (`gemm`), the 65th
token and 7 decode steps (`gemv`). At the rates of the same session (`gemm`
123.4, `gemv` 73.6 G weight-tokens/s) that is 2.37 + 0.50 = 2.86 s. **4655 /
2860 = 1.63**, not quite 1.7. The `gemv` for the 65th token is already in it.

## Hypotheses

`bench` runs `gemm` on 4096 x 2048, 16 tokens, one dispatch per submission, the
same 1.8 MB of weights each time, activations in write-combined memory.
`bmllm` differs in all of this. Source facts are from our code and shader
(`gemm_tq1_0_dp2.comp`: one invocation reads one row's weights and the
activations of two tokens).

| | Hypothesis | Source fact | `shapes` predicts, if true |
|---|---|---|---|
| H1 | Small dispatches: `DISPATCH_WORK` = 2^27 weight-tokens leaves few rows | At 64 tokens: 64 rows for 17408 columns (32 workgroups), 320 for 6144, 384 for 5120; `bench` has 512 workgroups. A650: 3 shader cores, 4096 fibers each | `real,no-split` and `real,split-x4` faster than `real`; `bench,split` slower than `bench` |
| H2 | Long rows: activations no longer stay cached | Every row reads `tokens x blocks x 292` bytes of activations: 37 KB in `bench`, 1.3 MB for 17408 columns and 64 tokens | rate falls with columns x tokens (`ffn_down`, `ssm_out` against `ffn_gate`) |
| H3 | Snooping: activations in cached coherent memory are slower for the GPU | `bmllm` since 26J-2; `bench` write-combined | `real,wc-activations` faster; `bench,cached-activations` slower |
| H4 | Cold weights | a real matrix is 19.5 MB, `bench`'s 1.8 MB | `real,same-buffer` faster, `bench,cycle` slower |
| H5 | GPU TLB misses with 4 KiB pages | KGSL takes an alignment hint (`KGSL_MEMALIGN`, Mesa `msm_kgsl.h` 194-195; `tu_knl_kgsl.cc` 256-270: 64 KiB and 1 MiB respected there) | `real,align-64k` / `align-1m` faster; the printed GPU address shows whether the hint was taken |
| H6 | Weight memory type | weights are write-combined | `real,cached-weights` differs |
| H7 | Cost per dispatch and per submission (state, constants and code re-sent, waits, cache invalidate) | each dispatch emits all of it | `real,1-per-ib` and `8-per-ib` change the wall rate; dispatch cost shows as H1 |

H1 is the one the sources make most likely. Nothing is measured yet, and
nothing in `bmllm` is changed for these until it is.

## The experiment

`kgsl-run shapes --max-clock`, run by `tools/phase26/gpu-shapes.sh OUT`:
synthetic `TQ1_0` weights in Loyal's shapes, tokens 1, 16, 32, 64, then one
factor at a time from the model's way of running (`real`) and from `bench`'s.
It prints per case the rate from the GPU's counter and from the wall clock, and
minimum, median and maximum dispatch time; four output words per case are
compared with a reference. The script samples `gpuclk` as root, reading only.
On the Mac small cases run on the simulated device, a wrong word included.

```sh
NDK=$HOME/Library/Android/sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/darwin-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$NDK/aarch64-linux-android30-clang
(cd tools/kgsl-run && RUSTFLAGS="--remap-path-prefix=$(cd ../.. && pwd)=. --remap-path-prefix=$HOME=~" \
    cargo build -j4 --release --target aarch64-linux-android)
tools/phase26/gpu-shapes.sh gpu-shapes-out
```
