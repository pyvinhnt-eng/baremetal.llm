# QEMU benchmark records (2026-12-15, Emulated)

Generated with `tools/qemu-bench.sh` (`kernel/src/bench_mode.rs`, embedded GGUF,
`-M virt,gic-version=3 -cpu cortex-a76 -m 2G -nographic`). Every record has
`boot_env=qemu-virt`, `evidence=emulated`, backend from the emulated CPU
features (`aarch64-neon-dotprod-fp16`), fixed work: 32 prompt tokens, 16
generated tokens, context = model max, 1 warm-up + 2 measured runs, greedy
sampler, workers from `-smp 1` / `-smp 4`. QEMU TCG timings are emulated
evidence and **not** hardware measurements. The older
`benchmarks/results/emulated/qemu-virt-stories15M-q4_0.json` smoke artifact is
left untouched.
