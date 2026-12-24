# Optional ternary path to OpenUnifiedNPU

Evidence: HOST TESTED on an Apple M5, macOS, synthetic models. Nothing here ran
on a phone, and the real Loyal file was not run through this path.

## Do not use it for speed

OUNPU's CPU backend runs kernels adapted from our own CPU path, so it cannot be
faster than the engine without it, and it holds a second copy of every offloaded
weight (up to about the 6.15 GB of packed weights for Loyal). **Nothing places
it automatically and no frontend turns it on.** It exists so a later OUNPU
backend with a faster kernel has a tested way in.

## What is offloaded

Only when all of these hold:

* the caller sets `AcceleratorConfig::allow_tq1_q8_k` (default `false`);
* the backend returns true from `AcceleratorBackend::tq1_q8_k`;
* the model is resident Qwen3.5 (paged models stay on the CPU).

Then `TQ1_0` projections take the `Q8_K` rows the engine already quantized,
after its one rotation. The backend does not rotate. In a rotated model every
other weight type stays on the CPU. Split `attn_qkv`/`attn_gate` pairs, which
Loyal uses, also stay on the CPU, as does any node whose matrices are not
eligible in every layer of that layer kind.

A submission failure, failed fence, timeout or bad report falls back to the CPU
with identical bits and is counted in `Session::fallback_counts`, if
`AcceleratorConfig::fallback` allows it (`FallbackPolicy::PER_OP_EXACT` is
enough). Under the default `FallbackPolicy::DISABLED` the turn fails with a
typed accelerator error instead. A timeout poisons the backend as before.

Prepared bytes are charged to the `BackendMemory` ledger. When ternary weights
are involved, the whole planned total is checked before the first backend
allocation and attach fails with `OutOfMemoryBudget` if it does not fit.

## What must happen before it is a normal dependency

`matmul_tq1_0_q8_k_f32_v1` exists only on the local OUNPU branch
`quanliew28/p24-ternary` (tested here at `5d7aaab`), which is not on GitHub.
The committed pin stays at `361cc5230198d683d03e3084a714cbc7526858f2`, so the
`ternary` feature of `integrations/ounpu-android` **does not compile against the
pin**; the default build does. To make it normal:

1. push the OUNPU branch to GitHub;
2. update `rev` in `integrations/ounpu-android/Cargo.toml` and
   `integrations/ounpu-kernel/Cargo.toml` to the same full SHA (the isolation
   gate requires them to agree) and refresh both lockfiles;
3. re-run the checks below without the overrides.

The kernel adapter (`integrations/ounpu-kernel`) does not implement this op.

## Build and test it locally

`OUNPU` is a checkout of that branch. The overrides rewrite the lockfile, so
save and restore it; do not commit the result.

```sh
OUNPU=/path/to/OpenUnifiedNPU
cd integrations/ounpu-android
cp Cargo.lock /tmp/ounpu-android.lock
P='patch."https://github.com/quanliew28/OpenUnifiedNPU"'
set -- \
  --config "$P.openunifiednpu.path=\"$OUNPU/crates/openunifiednpu\"" \
  --config "$P.ounpu-core.path=\"$OUNPU/crates/ounpu-core\"" \
  --config "$P.ounpu-backend-cpu.path=\"$OUNPU/backends/cpu\""
cargo update "$@" -p openunifiednpu -p ounpu-core -p ounpu-backend-cpu
cargo test   --release --features ternary "$@"
cargo clippy --release --all-targets --features ternary "$@" -- -D warnings
cp /tmp/ounpu-android.lock Cargo.lock
```

## Enabling it in code

```rust
let config = AcceleratorConfig {
    allow_tq1_q8_k: true,
    fallback: FallbackPolicy::PER_OP_EXACT,
    ..AcceleratorConfig::default()
};
session.attach_accelerator(Box::new(OunpuAndroidAdapter::new()?), config, memory)?;
```

## Tests

| Test | What it shows |
|---|---|
| `inference-core` `rotated_tq1_0_models_match_f32` | rotated `TQ1_0` on resident and paged CPU runs matches F32 (relative RMS 0.015 to 0.017; unrotated by mistake, 1.19 or more) |
| `inference-core` `qwen35_tq1_accelerator` | a mock backend: identical bits, double rotation detected, failures counted, budget refusal, default submits nothing, paged stays on the CPU |
| `ounpu-android` `ternary_tests` | the real OUNPU CPU backend is bit-identical to the engine's CPU path |
