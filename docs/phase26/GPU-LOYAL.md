# Loyal 27B on the GPU

The full model is in [LOYAL-GPU.md](LOYAL-GPU.md), its memory in [LOYAL-MEMORY.md](LOYAL-MEMORY.md). This page answers
the brief's list.

| Where | Decode CPU | Decode CPU + GPU | Label |
|---|---|---|---|
| 64 layers, bare metal, 64 tokens | 1.03 tok/s | **2.36** | BARE-METAL HARDWARE VERIFIED, one run each |
| first 12 layers, Android | 5.64 | **8.57** | ANDROID HARDWARE VERIFIED, session 12, median of 3 |
| 64 layers, Android | does not fit | does not fit | BLOCKED: 7.6 GB in all, about 3.3 GB available |

## Modes of the brief
| Mode | State |
|---|---|
| CPU only | measured, both |
| ternary matrices on the GPU only | measured, 12 layers: slower than sharing (7.17 against 8.57) |
| GPU prefill, CPU decode, and the reverse | selectable; not measured as pairs with the present kernels |
| ternary matrices and the `Q3_K` head | not built: no `Q3_K` kernel; at most about 7 % (ESTIMATE) |
| auto | 60 % at prefill, 80 % at decode under Android; bare metal uses one share, 80 % |
| some layers only | not built; every ternary matrix gives the same part of its rows |

## Memory
No second full copy: each row is held by the side that computes it. The GPU's 2-bit form is 26 % larger than the
file's rows. Under Android the planned bytes are compared with the free memory before any upload; on bare metal the
loader places every piece first and refuses a plan that does not fit ([SPLIT-LOAD.md](SPLIT-LOAD.md)).

## The projection of 2.08 tok/s
It was wrong: the kernel figure counted two operations a weight (session 8), so that kernel would have given about
1.04. The 2.36 measured come from a better layout, longer consecutive reads and the CPU working at the same time.
