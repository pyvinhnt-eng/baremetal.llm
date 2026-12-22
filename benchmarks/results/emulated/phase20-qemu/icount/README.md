# Instruction-counted QEMU A/B (EMULATED, deterministic)

`run.sh <tree> <smp> <tag>` boots the same Qwen3.5 infer run as
`tools/qemu-qwen35.sh` but with `-icount shift=0`: the guest clock advances
one nanosecond per executed guest instruction, so every `*_ms` value below is
millions of guest instructions and does not depend on host load.

pre = `b0baf18` (before the wave-4 execution graph), post = `5e66495`
(final Phase 20 tree, all audit fixes).

| run | prefill | decode (63 tokens) | per layer call | result |
|---|---|---|---|---|
| pre, 1 vCPU | 1797.6 M | 18,444.6 M | 13.178 M | PASS |
| post, 1 vCPU | 1784.4 M | 18,368.8 M | 13.120 M | PASS |
| pre, 4 vCPU | 1985.6 M | 23,917.9 M | 16.864 M | PASS |
| post, 4 vCPU | 1983.2 M | 22,515.2 M | 15.949 M | PASS |

The final tree executes 0.4% (1 vCPU) and 5.9% (4 vCPU, decode) **fewer**
guest instructions than the pre-wave-4 tree. The earlier wall-clock QEMU
A/B (+6.5% / +19.5% per layer call, `../qemu-ab-*.log`) was host-load noise.
With 4 vCPUs the run needs ~24.5 G guest instructions for the 30 s budget,
i.e. ~820 M instructions per wall-clock second from TCG; the stage therefore
passes only when the host gives QEMU enough CPU.
