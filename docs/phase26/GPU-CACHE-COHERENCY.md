# Caches between the CPU and the GPU

Details: [GPU-OFFLOAD.md](GPU-OFFLOAD.md) "Time outside the submissions", [DMA-MEMORY.md](DMA-MEMORY.md).

| | Android (KGSL) | Bare metal |
|---|---|---|
| activations, outputs, fence | write-back and I/O coherent (`KGSL_CACHEMODE_WRITEBACK`, `KGSL_MEMFLAGS_IOCOHERENT`) | CPU mapping non-cacheable |
| weights, code, commands | write-combined | CPU mapping non-cacheable |
| cache maintenance by us | none | none for this pool; `crates/device-memory` has it for cached memory |
| if refused | write-combined, as before; stderr says which | |

- **Granted and effective** on this phone (ANDROID HARDWARE VERIFIED, session 7): the driver returns both flags,
  `--gpu-check` found no wrong word, decode rose from 11.6 to 66.2 tok/s (SmolLM2) and 3.1 to 6.7 (TinyLlama).
  Bulk copies and marker polling came in the same change, see [GPU-PROFILING.md](GPU-PROFILING.md).
- **Order.** The GPU flushes its caches before it writes the completion marker; the CPU copies outputs only after
  seeing the marker with an `Acquire` load, or after the wait ioctl. No delay stands in for a missing flush.
- **Uncached input to a kernel** makes no difference: 70.1 against 70.1 G weight-tokens/s (session 8).
- **Bare metal** gives the same tokens as the CPU with full Loyal (BARE-METAL HARDWARE VERIFIED,
  [LOYAL-GPU.md](LOYAL-GPU.md)). What cached memory would gain there is NOT TESTED; under Android the moved
  data costs under 1 % of Loyal's time once cached.

Of the brief's alternatives, A (as it was), B (cached, coherent) and E (persistent mappings) are built. C (cached
with explicit synchronisation) and D (staging buffers) were not: B leaves them almost nothing to win. The brief's
separate read, write and copy benchmarks by buffer size were not made: NOT TESTED.
