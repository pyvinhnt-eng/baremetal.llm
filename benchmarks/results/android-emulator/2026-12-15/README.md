# Android emulator benchmark records (2026-12-15, Emulated)

Collected with `tools/bench-android.sh` against AVD `obm-test` (Android 16
API 36 `arm64-v8a`, serial `emulator-5554`), model
`models/smollm2-135m-q4_0.gguf`, small matrix
`benchmarks/matrix-android-emulator.toml` (workers `{1,2,4}`, prompt
`{32,128}`, gen `{32}`, 5 measured runs + 1 warm-up, greedy, fixed work),
`--context-len 2048`, `--cooldown-seconds 5`. All 6 cells completed in the
committed run. Every record has
`boot_env=android-hosted`, `evidence=emulated`, `device=android-emulator`;
these are **not** physical POCO F3 measurements. `meta/` contains the
script's read-only device-info and manifest snapshots.

> **CPU frequency annotation (H14-2, added after collection):** the
> `cpu_khz_start` / `cpu_khz_end` values in these six committed JSON records
> are the Android emulator's synthetic sysfs `scaling_cur_freq` readings
> (1–2 kHz, see the `cpufreq_policies` snapshots in `meta/`) captured before
> the Android benchmark adapter filtered emulator and implausible readings.
> They are **not measured CPU clocks and must be ignored**; the records were
> left byte-for-byte unchanged (history is annotated, not rewritten). The
> current adapter records `null` (N/A) whenever `is_emulator` is true or the
> reading is below 100 MHz, matching the System screen's N/A policy. Schema
> v1 has no separate reason field; the null reason is emulator/synthetic or
> implausible clock.
