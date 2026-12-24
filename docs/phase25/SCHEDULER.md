# Phase 25E: which cores do the work

Decision: **keep the default** (`bmllm.pool=f0`, the three Gold cores and the Prime core). No new scheduler code.

* Rows are already claimed in small tasks, so a fast core takes more of them (`matmul_pooled`, `docs/performance/multicore-scaling.md`).
* Loyal 27B with all eight cores: decode +4%, prefill -15%, same tokens (HARDWARE VERIFIED at one fixed clock, two runs each, `benchmarks/results/alioth-baremetal/phase25-hardware/2026-12-22-loyal-cores`).
* Smaller models were slower with the Cortex-A55 cores (2026-12-16).

Left for later: all cores for the decode steps of Loyal only. It is worth at most about 4%, and it needs the set of cores to change between steps, which the worker pool does not yet guard against (finding Lb-7 of the Phase 23.1 audit). That has to be fixed first.
