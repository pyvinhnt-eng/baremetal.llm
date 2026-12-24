# Command batching

| Stage of the brief | State |
|---|---|
| B0 one matrix, one submission | replaced |
| B1 Q, K and V together | built, used when the GPU takes whole matrices |
| B2 gate and up together | same |
| B3 to B6 dependent operations, whole layers | not built: needs [residency](GPU-RESIDENCY.md) |

A submission holds up to 8 dispatches (32 when sharing), has one fence and is waited for once.

## Measured reduction
Loyal, 12 layers, submissions per decoded token (`evidence-gpu12-high/`, ANDROID HARDWARE VERIFIED):

| Whole matrices on the GPU, 75 dispatches | Shared with the CPU, 75 dispatches |
|---|---|
| 48 (-36 %) | 75 (none) |

Sharing gives up B1 and B2, because the CPU computes its rows of each matrix before the next one starts, and is
still 16 % faster (2690 against 3203 ms). The brief's targets of 50 % and 80 % fewer submissions are **not reached**.

## Why no more was built
- A submission costs about 0.11 ms beyond the GPU's work ([GPU-PROFILING.md](GPU-PROFILING.md)): 4 % of a run with
  whole matrices, and part of it overlaps the CPU's rows when sharing. The audit of session 7 had 1 % for Loyal.
- Command templates would save at most the building time: 8 to 60 ms of about 3 s.
- Each remaining submission needs what the CPU computed from the one before.

Hazard planning between dependent dispatches is designed in [GPU-RESIDENCY.md](GPU-RESIDENCY.md), not written.
Command streams are checked on the host against a decoder and against Mesa's words ([NATIVE-GPU.md](NATIVE-GPU.md)).
