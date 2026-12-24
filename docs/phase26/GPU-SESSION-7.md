# GPU session 7 (2026-12-23, Android, owner approved)

`bmllm --gpu` at `94b16a28` plus the `awake` script fix. Phone on battery (100%), awake, adb over
Wi-Fi. Raw output in `evidence-gpu7/`. HARDWARE unless marked.

## Host path fixed

KGSL grants cached, I/O-coherent buffers. Decode tok/s, same tokens as the CPU each time:

| `Q4_0`, `--gpu-all --gpu-max-clock` | Session 6 | Now | CPU |
|---|---|---|---|
| SmolLM2 135M | 11.6 | 66.2 | 186 |
| TinyLlama 1.1B | 3.1 | 6.7 | 38.3 |

Output reads take 3 to 4 ms per run. TinyLlama: 2505 of 2532 ms in submissions is GPU busy time.

## Loyal, first 12 of 64 layers, `TQ1_0`

`--gpu-check`: 48,254,976 words equal, no difference. Tokens equal at 12 and 4 layers.

| | CPU | GPU |
|---|---|---|
| Prefill, 65 tokens, 12 layers | 30.3 tok/s | 13.7 tok/s |
| Decode, 12 layers | 5.30 tok/s | 4.51 tok/s |
| Per layer and decoded token (from 12 minus 4 layers) | 11.3 ms | 10.7 ms |
| Outside the layers, per decoded token | 53 ms | 94 ms |
| ESTIMATE, 64 layers, prefill / decode | 5.9 / 1.29 tok/s | 2.8 / 1.29 tok/s |

So **no gain yet**. The script's "ms per layer" is for all tokens of the run, not one. The CPU
estimate is above the measured bare-metal Loyal (2.73 / 0.97 tok/s); why is not known (clocks,
heat, memory or the extrapolation), so the estimates are only for comparing the two columns.

## Where the time goes

- **Corrected in session 8: nothing is lost.** The comparison below used `bench` figures that
  count two operations per weight. In one unit the GPU did better than `bench`, not 1.7 times worse.
- The GPU was busy 4655 ms. At the rates `kgsl-run bench` reached right after, the same
  weight-tokens take about 2.8 s: 1.7 times slower than the micro-benchmark. Cause unknown.
- Not the clock: 670 MHz in 39 of 39 samples during that bench on battery (`clock-battery.txt`;
  the clock was not sampled during the model runs). `gemv_tq1_0_dp2` 73.6, `gemm_tq1_0_dp2` 123.4 G/s.
- CPU parts run slower beside the GPU (prefill `delta_net_step` 1001 against 332 ms summed over
  threads; output head). INFERRED: idle cores clock down, or the spinning thread or memory traffic.
