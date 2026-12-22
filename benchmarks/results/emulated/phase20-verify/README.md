# Phase 20 `tools/verify.sh` logs

Complete stage output of local runs on the integrated `phase20` tree (Apple
M5 host, macOS; QEMU stages EMULATED), kept as the evidence behind the
wave-end gates. `verify-wave1.log` is a developer-mode run (no
`release real-model parity` stage); the others are `--strict`. The idle-host
reruns of the QEMU Qwen3.5 stage that preceded the wave-2 push were run
separately and their output was not retained.

| Log | Result |
|---|---|
| verify-wave1.log | all stages PASS |
| verify-wave2.log | FAIL `qemu qwen3.5 infer + chat` only (time budget under load) |
| verify-wave3.log | all stages PASS (qwen3.5 THINK 29.8 s wall against the 30 s budget) |
| verify-wave4.log | FAIL `host tests` (estimator vs exec-graph bytes, fixed in 3092803) and `qemu qwen3.5 infer + chat` (time budget, load ~5.5) |
| verify-wave4b.log | FAIL `qemu qwen3.5 infer + chat` only (time budget, load ~5.5) |

| verify-final-acc184a.log | final run on `acc184a`, all audit fixes merged: 22 stages PASS, FAIL `qemu qwen3.5 infer + chat` only (time budget; load 1.98 at start, 5.86 at end). The stage's QEMU log is `qemu-qwen35-final-acc184a.log` (TimeBudget stop after 44 layer calls, 28.4 ms per call) |

| verify-final-c853139.log | **final Phase 20 run** on `c853139` (QEMU Qwen3.5 stage boots with `-icount`, owner decision): all 23 stages PASS, strict mode, load 2.7 at start and 6.3 at end |

The final Phase 20 run is `verify-final-c853139.log`.
