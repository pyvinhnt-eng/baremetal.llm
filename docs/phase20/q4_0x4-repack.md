# Q4_0x4 repack (20B B1/B2): first host measurement

Load-time, in-place repack of eligible Q4_0 matrices into the interleaved
4-row `Q4_0x4` layout (B1 kernels, `crates/inference-core/src/repack.rs`).
Hosted CLI: on by default, `--no-repack` disables it. Not yet wired into the
bare-metal kernel or Android.

Command (Apple Silicon host, 4 workers, greedy, alternating order
A B B A A B B A, host load average ~8 from other projects):

    bmllm run --model models/qwen3.5-0.8b-q4_0.gguf --prompt "<25-token prompt>" \
      -n 64 --workers 4 --print-token-ids [--no-repack]

| | decode tok/s | prefill tok/s (25 tokens) |
|---|---|---|
| Q4_0 (`--no-repack`) | 136.26, 137.41, 124.33, 119.93 | 305.77, 301.65, 305.19, 307.11 |
| Q4_0x4 (repack) | 143.77, 141.66, 140.38, 144.46 | 258.79, 242.07, 282.64, 291.97 |

- Token ids identical in all 8 runs.
- Repack: 159 tensors, 434442240 bytes, 97 ms, in place (scratch only, no
  second copy of the weights).
- Decode about +9% and steadier (median 142.7 vs 130.9).
- Prefill about -11% (median 270.7 vs 303.4). The Q4_0 matmul already shares
  each activation block across 4 rows; the Q4_0x4 matmul's lane-indexed SDOT
  path is slower when compute-bound. To fix in B3 (prefill optimisation)
  before the default is decided for the phone.
- Phone (Cortex-X1/A78) numbers: PENDING, needs a device window.

## Bare-metal kernel (Phase 20 B2, kernel wiring)

Disk-loaded models are repacked in place at load in every kernel mode that
runs inference (infer, chat, bench, soak, TUI model select) when the CPU has
DotProd; `bmllm.repack=off` opts out. Embedded models are read-only statics
and keep the plain Q4_0 layout. The bench record's model SHA-256 is taken
before the repack (file bytes); the TUI identity hash was already taken at
select. `kernel/src/perf_probe.rs` keeps the plain layout (raw-kernel probe).

QEMU evidence (EMULATED, cortex-a76 has DotProd):

| check | result |
|---|---|
| `tools/qemu-disk-model.sh` (SmolLM2-135M Q4_0 from FAT32) | `BMLLM: REPACK q4_0x4 tensors=211 bytes=75644928 ms=610`; 64 tokens exact vs `tests/vectors/smollm2-135m-q4_0.json`; corrupt-sidecar refusal PASS |
| `tools/qemu-disk-lifecycle.sh` (TUI model switch) | REPACK on every select; 4 load/drop cycles return heap live bytes exactly to baseline |
| `tools/ci/nostd.sh all` | 6/6 PASS |
