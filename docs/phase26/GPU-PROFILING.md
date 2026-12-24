# Where the time goes with the GPU

Collected from the sessions; labels as in [ACCEPTANCE.md](ACCEPTANCE.md). All figures here are ANDROID HARDWARE
VERIFIED (KGSL). No breakdown of this kind was made on bare metal.

## Tools
| Tool | Gives |
|---|---|
| stderr `gpu-time:` | totals of a run: repack, write, submit to completion, read, siblings, heat, other, GPU busy |
| `bmllm run --gpu-stats FILE` | JSON per phase, type, shape and kernel; fields in [GPU-OFFLOAD.md](GPU-OFFLOAD.md) |
| `tools/phase26/gpu-stats-summary.py` | a short summary of those files |
| `--op-profile` | CPU time per operation |
| `kgsl-run bench`, `shapes` | one kernel alone |

GPU busy time is the GPU's own 19.2 MHz counter. Submit-to-completion is wall time and is never called GPU time.

## Loyal, first 12 of 64 layers, 23 decoded tokens (`evidence-gpu12-high/`, second round)
| ms | CPU | shared, 80 % | GPU, 100 % |
|---|---|---|---|
| wall | 4077 | 2690 | 3203 |
| GPU busy | | 1021 | 1083 |
| submit to completion | | 1103 (overlaps the CPU's rows) | 1201 |
| building commands | | 60 | 8 |
| activation repack and write, output read, heat | | 11 | 11 |
| CPU done, waiting for the GPU | | 378 | |
| GPU done, waiting for the CPU | | 99 | |
| submissions | | 1725 | 1104 |

- At 100 %, submission costs 118 ms over 1104 submissions: about 0.11 ms each, 4 % of the run.
- Moving data between CPU and GPU is under 1 %. The rest of the wall time is CPU work.
- Why building commands takes longer beside the busy CPU was not examined (60 ms is 2 % of the run).

## The 1.9 and 2.7 seconds outside submissions (session 6)
| Outside submissions, same prompts and lengths | Session 6 | Session 7 |
|---|---|---|
| SmolLM2 `Q4_0` | 1902 ms | 42 ms |
| TinyLlama `Q4_0` | 2703 ms | 41 ms |

About 98 % went away with cached, I/O-coherent buffers, bulk copies, marker polling and fewer heat readings. These
changed together, so the part of uncached reads alone is NOT KNOWN.

## Not there
- Queue wait and ioctl time are not separate from submit-to-completion. Layers and operation names are not recorded.
- The cost of `--gpu-stats` itself was within noise on the Mac and is NOT TESTED on the phone.
- A unit trap: `kgsl-run bench` counts two operations a weight, everything else counts a weight once (session 8).
