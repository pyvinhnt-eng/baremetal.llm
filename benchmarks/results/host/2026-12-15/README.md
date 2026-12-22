# Host benchmark records (2026-12-15, HostDevelopment)

Generated with `./target/release/obm bench` on the macOS arm64 development
host; every record has `boot_env=macos-hosted`, `evidence=host-development`.
All host matrix cells use `context_len=2048`, greedy sampler, fixed work
(`stop_at_eos=false`), 5 measured repetitions and 1 warm-up.

- `host-smollm2-135m-q4_0-*.json` — full standard matrix: workers
  `{1,2,4,8}` × prompt `{32,128,512,1024}` × gen `{32,128,256}` = 48 cells
  (all fit `context_len=2048`; none skipped), backend `aarch64`.
- `host-tinyllama-1.1b-q4_0-*.json` — documented 19-cell subset of the
  standard matrix (the full 48-cell matrix was too slow for this collection
  window): workers `{1,2,4,8}` × prompt `{32,128}` × gen `{32,128}` (16
  cells) plus `p512/g32/w4`, `p1024/g32/w4`, `p128/g256/w4` (3 cells). All 4
  workers, all 4 prompt sizes and all 3 gen sizes are exercised; the
  remaining 29 cells were not run (no context skips).
- `host-smollm2-135m-q8_0-p32-g32-w4-c2048-aarch64.json` and
  `host-tinyllama-1.1b-q8_0-p32-g32-w4-c2048-aarch64.json` — one q8_0 cell
  set per large model.
- `host-smollm2-135m-q4_0-p32-g32-w4-c2048-scalar.json` — scalar backend
  reference cell.
- `host-stories15M-q4_0-p32-g16-*` and `host-smollm2-135m-q4_0-p32-g16-*` —
  extra host reference cells matching QEMU's fixed prompt 32 / gen 16 work
  for cross-platform parity (stories15M `context_len=128` matching its QEMU
  context; smollm2 `context_len=2048`; QEMU uses its model-max context).
