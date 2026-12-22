# Phase 16 physical acceptance: 9-step standalone TUI demo (2026-12-16)

Device: POCO F3 (alioth), RAM-only `fastboot boot` via `tools/alioth-run.sh --hold`,
replay by `tools/alioth-tui-demo.py` over USB CDC-ACM. Nothing flashed.
Cmdline: `bmllm.stage=2 bmllm.mode=tui bmllm.smp=on bmllm.cpufreq=max bmllm.usb=acm
bmllm.smmu=usb-bypass bmllm.failsafe=reset bmllm.wdt=on bmllm.deadline=600`
(touch off: `bmllm.touch` not given). Model: embedded SmolLM2-135M-Instruct Q4_0.

| Run | Image | Result |
|---|---|---|
| 1 | phase16 `ae57242`, sha256 `da856784…` | Steps 1-3 PASS; step 4 stopped by ThermalGuard `SensorLost` at ~60 tokens, CPU 34.5 C |
| 2 | `ae57242` + TSENS latched-read fix, sha256 `a6853073…` | **All 9 steps PASS**, 0 thermal stops; reboot to Android confirmed (boot_completed=1) |

Run 1 root cause: the F16-15 change bounded the hottest-sensor snapshot to 8
whole passes (a few microseconds), so one channel briefly mid-update under 8-core
load failed the whole read, and the fail-closed guard stopped generation as
designed. Fix: latch each channel's first VALID sample and re-read only missing
channels within a 512-read MMIO budget (`drivers/sm8250/src/tsens.rs`). Guard
semantics unchanged.

Run 2 observations: first reply 64 tokens, TTFT ~86 ms, ~31-33 tok/s decode in
the TUI; input-to-render avg 7-10 ms, max 22 ms; thermal armed at 48-50 C;
cancel after first token honoured (2 tokens); benchmark screen 1 warm-up + 1
measured rep finished; config change applied. Touch: `ft3658u-unavailable`
(expected; touch not enabled). Evidence class: PHYSICAL VERIFIED for the
serial-driven TUI demo, thermal guard arming/fail-closed stop, and return to
Android. Physical touchscreen input was NOT verified in run 2; it was verified later the same day (below).

## Touchscreen (PHYSICAL VERIFIED, 2026-12-16)

Image: `bmllm.touch=on`, sha256 `f730399f971c4a8fd310a9b4c71f9d3464983a05af7461cd2ed765e4c011aa6a` (RAM boot only).

- `touch-on-boot.log`: RPMh votes L10C 3.0 V / L1C 1.8 V (`touch rails Ok`), FT3658U identified (`chip_id=0x5652 fw=Some(29)`).
- `touch-on-taps.log`: owner tapping the panel. Touch events move the TUI between chat, benchmark, system and config, and a chat generation runs to completion. Counters at the end of the capture: `edges=356 reads=1657 events=67 errors=105`. All 105 errors happened in the first seconds after init and stayed flat afterwards.

What fixed it: SE4 SPI now runs one GENI command per frame and services both FIFOs while it runs. The 72-byte report frame is longer than the FIFO, so the old split into separate commands broke the FTS frame. Reads are triggered by a latched falling edge on GPIO 39, the line being low, or a 50 Hz fallback.

### Final build (same day)

Image sha256 `6f0d68fb97d41e96510716af0cc085cd9a27663c294dbe3eed5c5bea9dd775f1` (`touch-final-boot.log`, `touch-final-taps.log`). Bring-up counters removed. What the startup errors were: until the panel produces its first report, the FT3658U answers every report read with a status-`0x01` frame. On the phone that lasts until the first touch. Those reads are now counted quietly and never disable the backend. A cleanup build without this rule (`tui-touchon14`) disabled touch after 5 s, before the owner tapped. That was a regression, fixed in the final build. With the final build the owner tapped through chat, benchmark, system and config, and started a chat generation by touch.
