# Split load (J-EXEC-5)

**HOST TESTED** on the simulated GPU. Nothing here ran on a phone or on bare metal.

## What it is
`crates/split-load` (no_std, no unsafe):
- `layout`: which rows the GPU takes and their layout; `gpu-offload` uses the same functions.
- `load::read_header`, `load::load`: one pass through a `model_store::ReadAt`, a few row groups
  at a time, into caller-given CPU buffers and a GPU `Sink`.
- `plan::place`: largest piece first, smallest extent that holds it; a refusal names the piece.
- `load::reread`: the rows only the GPU had, checked against the digest of the first load.

The CPU's part of a split matrix is a `WeightMatrix::held`; `GpuBackend::adopt` runs it.
`nextn` layers stay whole on the CPU. `--gpu-check` and balancing are refused.

## Integrity
The sidecar SHA-256 is still over every file byte, computed as the bytes arrive. What changes:
rows converted for the GPU are never held whole in file form, and the RAM copies are not hashed
again. A mismatch is reported after the buffers are filled; the caller drops them.

## GPU fault
The GPU buffers are freed, then `restore` reads the lost rows (on bare metal into each matrix's
own GPU piece, which is large enough). A read failure or changed bytes calls `stop` with the
reason; if `stop` returns, the backend panics.

## Proof
`cargo test -p gpu-offload --test split` (buffers byte-equal to `upload`, same tokens, faults,
failed and changed rereads, refusals). `cargo test --release -p gpu-offload --test split_files
-- --ignored --nocapture --test-threads=1` (stories260K, SmolLM2, Qwen3.5 0.8B, TinyLlama,
12-layer Loyal; 60/60 `t2`): buffers byte-equal, same tokens; 12-layer Loyal plan 2000.1 MiB,
peak heap of the load 2005.2 MiB (the difference is the 5 MiB of scratch).

## Bare metal
Wired in `kernel/src/gpu_mode.rs` and run with full Loyal: [`LOYAL-GPU.md`](LOYAL-GPU.md). The boot sets
one region aside for the GPU instead of placing pieces, so `plan::place` is not used there.
