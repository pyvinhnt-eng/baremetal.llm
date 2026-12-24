# Acceptance

Labels: SOURCE VERIFIED, HOST TESTED, SIMULATED, EMULATED, CROSS-COMPILED, ANDROID HARDWARE VERIFIED, BARE-METAL HARDWARE VERIFIED, FAILED, BLOCKED, NOT TESTED. Compiling, parsing, mocks and CPU fallback never count as hardware.

| Gate | Passes when |
|---|---|
| Worker pool | new tests fail on the old ordering and pass on the new; tokens equal at 1 and 4 workers |
| Compiler | two clean builds are byte-identical; independent disassembly matches |
| Package parser | every bad input is rejected; mutation test never panics |
| Device memory | simulated device catches each missing cache step; nothing is freed while a device may use it |
| Packets | encoder output equals Mesa's for the same input |
| Android GPU | integer add bit-exact, no fallback, repeated runs, then GEMV/GEMM speed against the CPU |
| Bare-metal GPU (G0 to G7), DSP (H1 to H11) | each stage only after the one before it, each session approved by the owner |
| Automatic use of a device | repeatable end-to-end gain, same correctness, acceptable heat |
