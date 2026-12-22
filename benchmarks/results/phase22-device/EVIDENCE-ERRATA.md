# Evidence-label errata: Phase 22 device records

The 140 JSON records under this directory were produced on 2026-12-20 by the
standalone `bmllm` CLI run on the physical POCO F3 over `adb`. They were
measured in Android userspace on the phone; the per-campaign run logs are the
READMEs in the subdirectories:

- [`2026-12-20-android/README.md`](2026-12-20-android/README.md) (`pairs-512/`,
  `lengths/`, `llamacpp/`)
- [`2026-12-20-prefill-chunk/README.md`](2026-12-20-prefill-chunk/README.md)
  (`ab1/`, `ab3/`, `ab4/`, `ab5/`, `ab6/`, `ab7/`, `ab8/`)
- [`2026-12-20-qwen-decode/README.md`](2026-12-20-qwen-decode/README.md)
  (`p32/`, `p512/`)

The sibling bare-metal campaigns (`2026-12-20-fixed-clock/`,
`2026-12-20-infer/`, `2026-12-20-sustained/`) contain boot logs and READMEs,
not `bmllm` JSON records.

Every one of these JSON records carries `"device":"hosted-android"`,
`"boot_env":"android-hosted"`, `"evidence":"host-development"` and provenance
`evidence_classification: "host-development"`. That label is wrong for
physical-phone runs: it was written because the hosted `bmllm bench` path
hardcoded `EvidenceLevel::HostDevelopment` and `EnvironmentClass::HostDevelopment`
even when compiled for Android, and `tools/bench/phase22.py` hardcoded
`"evidence": "host-development"` in its summaries. The code is fixed: an
Android-targeted hosted `bmllm bench` now classifies a non-emulator device as
`physical-device` / `android_physical_userspace` (and `emulated` /
`android_emulator` only when `getprop ro.kernel.qemu` or `ro.boot.qemu` is
`1`), and `phase22.py` inherits the evidence label from the record it read.

The raw JSON files, and the summaries already recorded alongside them, are
intentionally left unchanged as evidence; this erratum is the correction of
record. `tools/benchcmp` therefore still treats these records as
`host-development` (printed as `NOT hardware`), excludes them from hardware
charts, and will not use them as `physical-device` pairs for speedup or
latency-reduction comparisons. They remain valid functional and run-log
evidence for the phone measurements described in the campaign READMEs.
