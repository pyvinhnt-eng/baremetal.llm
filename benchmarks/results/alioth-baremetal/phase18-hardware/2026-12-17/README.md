# Phase 18 physical window — 2026-12-17 (POCO F3 alioth)

Owner-authorized ("lets test phone now"). Every boot was RAM-only
`fastboot boot` via `tools/alioth-run.sh`; UFS read-only; nothing flashed,
formatted or written. DSU `system_gsi` (FAT32, installed/disabled) read via
extents. Evidence class: **PHYSICAL VERIFIED** where marked PASS.

| Item | Result | Evidence | Image SHA-256 (prefix) |
|---|---|---|---|
| H18-01 RAM-only boot | PASS: INFER PASS, PROFILE line, back in Android t+36 s | h18-01/console.log | 4f257b587b81fa28 |
| H18-03 GPT listing | PASS: all LUN GPTs primary, no `entries invalid`; names match Android by-name | h18-03/ufs-gpt.log | 1990d2cf9ce036d3 |
| H18-03/06 FAT32 DSU load + infer | PASS: `STORAGE fs=fat32 source=dsu read_only=true`, integrity verified, 64 tokens identical to Phase 17, decode 214.17 tok/s | h18-03/fat32-dsu.log | a91e4be6b53852ad |
| H18-07 model switching (10 cycles) | FOUND BUG, FIXED, PASS after fix (see below) | h18-07/ | 77f88a49cccefcb5 (pass) |
| H18-09 storage error: missing model | PASS: `MODEL_SOURCE refused path=models/does-not-exist.gguf reason=storage: not found`, no tokens, no panic, back in Android | h18-09/missing-model.log | 3548dcd5c177361b |
| H18-10 30-min soak | NOT PASSED (see below) | h18-10/ | f84743746d524dba / 0e04b672cf7776d7 |
| H18-11 safe return to Android | PASS: `alioth`, slot `_b`, ANDROID_OK after the H18-09 run | h18-11/android-check.txt | — |
| H18-02 touch, H18-04/05/08 exFAT, H18-09 other cases | NOT RUN (need owner: taps; Android-side DSU reprovision/corruption) | — | — |

## H18-07 heap leak (found on hardware)

* `switch-selftest-run1.log`: the self-test also cycled Qwen3.5 (unsupported then) -> FAIL; fixed to skip unsupported entries.
* `switch-selftest-run2.log` (416041a2): CountingAlloc live bytes back to baseline every cycle, but free heap -17 MB/cycle (-169 MB after 10).
  Cause: freed ranges dropped when the 64-entry free-list table was full.
* `switch-selftest-fixed.log` (c760973d, 3f0d60e: 4096 entries + lost_bytes counter): heap_lost still +17 MB/cycle — a tokenizer drop leaves far more holes than any fixed table.
* `switch-selftest-arenas-run1.log` (77f88a49, 624765d: small-object arenas): heap_lost=0, free flat at -33 KB for 7 cycles, then the phone reset silently during cycle 8 (no panic/FAILSAFE line; returned to Android by itself). Not reproduced:
* `switch-selftest-arenas.log` (same image): **PASS** 10/10, heap_lost=0, free_delta=-33184 (one-time arena tails), live exact.
* Open: the single silent reset in arenas-run1 is unexplained (watchdog bite pattern).

## H18-10 soak

* `max-clock-*` (f8474374, bmllm.cpufreq=max): fail-closed thermal guard stopped after the first iteration,
  `THERMAL STOP reason=RapidRise` 51.5 -> 63.2 C (limit +8 C / 10 s); decode ~1471 tok/s heats much faster than the
  2026-12-16 60 s soak (~310 tok/s). Correct safety outcome, not a 30-min pass.
* `default-clock-*` (0e04b672, handoff clocks 1516/710/844 MHz): 716 s clean (7888 iterations, ~718 tok/s,
  mismatches=0), then the USB serial port disappeared: the owner accidentally moved the phone/cable. The phone was not
  reachable over USB afterwards (owner to recover); no end-of-run evidence. `temp=-1C` in those lines is the cpufreq
  suffix (no cpufreq target -> no tick sampling), not the guard; 82b8a4d adds `guard_temp=` from the guard itself.
* Rerun needed with the phone left undisturbed.
