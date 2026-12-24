# Operator fusion

Several dispatches in one submission is batching ([PM4-BATCHING.md](PM4-BATCHING.md)), not fusion. **No fused
kernel that joins two model operations was built**, so none was measured.

| Candidate of the brief | State |
|---|---|
| Q, K, V; gate and up | batched, not fused |
| ternary unpacking with accumulation | inside the matmul kernels from the start |
| projection with output conversion | same: the kernels write `f32` |
| SiLU-multiply, norm with quantization, residual with norm, RoPE with KV, attention | not built |

Reasons, from measurements of Loyal cut to 12 layers:
- Those operations run on the CPU. Fusing them first needs about eight new kernels and the state on the GPU. If
  everything beside the matmuls were free, decode would gain at most 18 % (ESTIMATE, [GPU-RESIDENCY.md](GPU-RESIDENCY.md)).
- They are small: in decode of the shared run, matmuls take 7857 ms of thread time, the largest other operation
  (`delta_net_step`) 97 ms, attention 31, SiLU-multiply 15 (`evidence-gpu12-high/runs-80-2.json`).
- Norms, SiLU and attention use roots, divisions and exponentials. Whether the GPU gives the CPU's bits is NOT TESTED.

One token is limited by reading the weights (session 11), which fusing the operations around it does not change.
