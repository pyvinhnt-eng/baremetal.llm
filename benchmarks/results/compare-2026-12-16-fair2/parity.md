# Parity report — SmolLM2-135M q4_0, p32 g128 ctx8192: Android vs bare metal after the scale-vector fix (POCO F3, 2026-12-16)

## Primary hardware parity (android-hosted physical vs physical-bare-metal)

First divergence index is 0-based; `none` means identical sequences; `N/A` means the sequence could not be compared (missing platform, missing run, or refused comparison).

| group | android file | bare metal file | android tokens | bare metal tokens | first divergence index | status | android token | bare metal token |
|---|---|---|---|---|---|---|---|---|
| #0 f32,q4_0/g128w1c8192 | benchmarks/results/android/2026-12-16-fair2/android-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json | benchmarks/results/alioth-baremetal/2026-12-16-fair2/baremetal-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json | 128 | 128 | none | match | N/A | N/A |
| #1 f32,q4_0/g128w4c8192 | benchmarks/results/android/2026-12-16-fair2/android-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json | benchmarks/results/alioth-baremetal/2026-12-16-fair2/baremetal-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json | 128 | 128 | none | match | N/A | N/A |

## Cross-platform functional parity (host / QEMU / Android emulator)

Greedy `generated` token ids from the first measured run are compared across all non-failed records sharing `(model_sha256, quantization, prompt_sha256, output_tokens, sampler, stop_at_eos)`, regardless of evidence level, device, workers, context length or backend. This is a functional determinism/parity check only; it is **not** a hardware performance comparison and no timing value is derived from it.

| group | model | quant | prompt tokens | gen | records (evidence/platform/backend) | sequences | baseline | first divergence index | status | tokens at divergence |
|---|---|---|---|---|---|---|---|---|---|---|
| #0 | 49c84fe2890d | f32,q4_0 | 32 | 128 | android-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json [physical-device/android-hosted / android-hosted, backend=aarch64-neon-dotprod-fp16]; android-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json [physical-device/android-hosted / android-hosted, backend=aarch64-neon-dotprod-fp16]; baremetal-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json [physical-device/physical-bare-metal / physical-bare-metal, backend=aarch64-neon-dotprod-fp16]; baremetal-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json [physical-device/physical-bare-metal / physical-bare-metal, backend=aarch64-neon-dotprod-fp16] | android-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json:128 [baseline]; android-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json:128 [match]; baremetal-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json:128 [match]; baremetal-smollm2-135m-q4_0-p32-g128-w4-c8192-aarch64.json:128 [match] | android-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json | none | match | N/A |
