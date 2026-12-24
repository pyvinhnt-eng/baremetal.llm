# Long Qwen3.5-0.8B Q4_K_M runs: bare metal, our Android build, llama.cpp (2026-12-22/23)

HARDWARE VERIFIED on the owner's POCO F3, plugged in. Same model file, four fast cores, 64 generated tokens at a time, clock limit 1248/1766/1977 MHz on all three. Each system's own heat control was on. Android ran a fixed amount of work, so its runs last longer than the bare-metal ones.

Mean decode tok/s:

| Run | Bare metal | Our Android build | llama.cpp |
|---|---:|---:|---:|
| 10 min, first minute (bare) or first tenth (Android) | 27.9 | 33.5 | 33.4 |
| 10 min, from 5 min (bare) or second half (Android) | 23.9 | 27.0 | 27.5 |
| 30 min, minutes 0 to 5 | 18.0 | 28.6 | 23.3 |
| 30 min, minutes 10 to 15 | 14.6 | 26.7 | 19.9 |
| 30 min, minutes 25 to 30 | 13.8 | 20.9 | 19.7 |

Bare-metal 10 min: 028cf85, `fair-soak10.log`, 65.1 C peak, 235 repeats, 0 mismatches. Bare-metal 30 min: 00d9bb7, `fair-soak30-b.log`, 64.0 C peak, one brake, 415 repeats, 0 mismatches.

**First 30-minute bare-metal run: stopped** (`fair-soak30.log`, 028cf85). `BrakeHot` at 65.1 C after 218 s. Cause and fix: `docs/phase25/THERMAL.md`. The second run has the fix; it started warmer (55 C against 52 C).

## Reading these numbers

* The 30-minute order was our Android build, llama.cpp, bare metal, with 2 minutes or less between the Android runs and a restart before bare metal. Later runs had a warmer phone, so this table does not rank the three engines. The two Android builds are about equal in the 10-minute run.
* Android held Gold/Prime near 1056/1075 MHz at 60 to 65 C for most of the long run, with the L3 at 826 MHz. Bare metal settled at row 1 (825/960 MHz, L3 403 MHz) at 60 to 61 C for the last 15 minutes: recovery does not climb at 60 C or above, and row 1 keeps this phone just above that. It is safe but slower than it needs to be.
* DDR clocks were not matched: 2092 MHz fixed on bare metal, Android's own choice otherwise.
