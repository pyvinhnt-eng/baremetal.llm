# Benchmark results

Schema-v1 JSON records collected on 2026-12-15. Every record carries its
`evidence` level and `boot_env`; host and emulated numbers are **not**
physical-device measurements. See `docs/benchmark-report.md` for the analysis
and `docs/benchmark-schema.md` for the field definitions.

- `host/2026-12-15/` — `obm bench` on the macOS arm64 development host,
  `evidence: host-development`, `boot_env: macos-hosted`. Host matrix results
  (`smollm2-135m-q4_0` full matrix, `tinyllama-1.1b-q4_0` documented subset,
  one q8_0 cell set per large model, one scalar reference cell) plus reference
  cells used for cross-platform parity (prompt 32 / gen 16 for QEMU,
  stories15M q4_0 host reference).
- `qemu/2026-12-15/` — QEMU virt `obm.mode=bench` with the embedded model,
  `evidence: emulated`, `boot_env: qemu-virt`, `-smp 1` and `-smp 4`.
- `android-emulator/2026-12-15/` — Android instrumentation driven by
  `tools/bench-android.sh` against AVD `obm-test` (`evidence: emulated`,
  `boot_env: android-hosted`, `device: android-emulator`); `meta/` holds the
  read-only device-info and manifest snapshots written by the script.
- `benchmarks/report/` — `benchcmp` output generated from the three
  directories above: `results.csv`, `primary-comparison.csv`, `report.md`,
  `parity.md` and the five SVG charts. The primary Android-physical vs
  physical-bare-metal comparison is **not yet measured — physical device
  required** and is `N/A` everywhere; no value is estimated.

The older `benchmarks/results/emulated/qemu-virt-stories15M-q4_0.json` file
(from the integration branch's QEMU smoke check) is left untouched; the fresh
dated QEMU records above supersede it for this report.
- `android/2026-12-15/` and `android/2026-12-15-w1/` — **first physical-device
  records** (`evidence: physical-device`): POCO F3, Android 13 (MIUI V816),
  `tools/bench-android.sh` at `abdcb8e`, SmolLM2-135M q4_0, p32, g32/g128,
  workers 1/2/4/8. The end-of-run `captured_at_end` snapshot in `meta/` is
  empty (`adb: device not found`) because the phone was unplugged after the
  run; the per-run fields in each record are complete. These records expose
  the multi-worker regression analysed in
  `docs/performance/multicore-scaling.md` §10.
- `android/phase15-ab/` — same-session phone A/B, p32 g32/g128 w1/2/4/8:
  `before-r{1,2}` = `abdcb8e` APK, `after-r{1,2}` = worker fix, run in the
  order after-r1, before-r1, before-r2, after-r2.
- `android/2026-12-15-phase15/` — full 48-cell `benchmarks/matrix.toml` on the
  POCO F3 with the worker fix (PhysicalDevice).
- `android/phase15-attn-ab/` — same-session phone A/B for pooled attention,
  p32/p1024 g128 w1/2/4/8: `after-r{1,2}` = `main` 1e2f554 APK, `attn-r{1,2}`
  = pooled attention, order attn-r1, after-r1, after-r2, attn-r2.

## Records removed on 2026-12-22

To keep the repository small, superseded raw output was removed. It stays in
the private Git history (last present in commit `e5ef3f0`); the public snapshot
never contained that history. Older phase documents may still name these paths:

- `phase14-after-c/`, `phase14-after-e/`, `phase14-final/` and `phase15-host/`:
  development-host and QEMU runs replaced by later campaigns.
- `phase14-ui/*-serial.log`: raw serial logs; the parsed JSON remains.
- `phase22-host/`: per-run raw files. `2026-12-20-baseline/` is complete; the
  other campaigns keep their `README.md` and `summary.*`.
- `docs/screenshots/phase13-before/`: screenshots of the interface before
  Phase 14.

No physical-device record was removed.
