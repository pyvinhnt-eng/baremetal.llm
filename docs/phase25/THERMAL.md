# Phase 25B: slow down instead of stopping on a fast temperature rise

Status: step 1 (the brake) ran once on a POCO F3
(`benchmarks/results/alioth-baremetal/phase25-hardware/2026-12-22-heat`).
Step 2 (the tuning below) is **HOST TESTED**, with one phone run on 2026-12-22 (22.54 tok/s, peak 53.5 C; `benchmarks/results/alioth-baremetal/phase25-hardware/2026-12-22-heat-step2`). Chip
numbers below are **SIMULATED** unless they are quoted from a log.

Two boot arguments, both off by default, both needing
`bmllm.cpufreq=max|<index>`:

| Boot argument | What it turns on |
|---|---|
| `bmllm.brake=on` | the brake and the trace; combines with `bmllm.ramp=on` or a fixed row |
| `bmllm.governor=on` | the brake, the trace, and the governor capping the row |

Without either, and on QEMU, Android and hosted builds, a `RapidRise` stops the
run at once, as before.

## What changes

The guard still raises `RapidRise` at +8 C within 10 s. With the brake it first
enters `Braking`: every cluster drops to LUT row 0 and the reply continues,
slowly. The chat and TUI show "Slowing down to cool".

```
                  +8 C in 10 s, and clocks controlled, temp < 65 C,
                  fewer than 3 brakes this run
   Ok/Warning/  ------------------------------------------>  Braking: HOLD
   Throttled                                                 row cap 0
      |   ^                                                     |
      |   |  row cap reaches the target row                     | clock confirmed low,
      |   |                                                     | flat or falling 0.5 s,
      |   +----------------  Braking: RECOVER  <----------------+ and 1 C below entry
      |                      row cap from 5, then +1 per second
      |                         | +8 C in 10 s again: back to HOLD
      v                         v
   EmergencyStop  <---  any stop condition below (from any state)
   SensorFault    <---  sensor loss or an implausible reading
```

`+8 C in 10 s` without the other entry conditions goes straight to
`EmergencyStop` with reason `RapidRise`.

## Stop conditions

| Condition | Reason | Applies in |
|---|---|---|
| `>= 70 C` | `OverTemperature` | always, checked first |
| Sensor lost, or a bus fault | `SensorLost`, `UnexpectedSensorError` | always |
| One implausible reading (three outside a brake) | `InvalidReading` | brake |
| `>= 65 C` | `BrakeHot` | hold and recover |
| Clock not reading low at or after 2 s | `BrakeUnconfirmed` | hold |
| Clock leaves row 0, or control is lost | `BrakeClockLost` | hold; control loss also in recover |
| 3 C above the brake-entry reading | `BrakeOvershoot` | hold, and any time in the first 3 s after entry |
| No 3 s flat window by 6 s after entry | `BrakeStillRising` | hold |
| A fourth rapid rise in one run | `RapidRise` | recover |

The 70 C stop, 65 C throttle, 60 C warn, 100 C reset, no-sensor refusal,
cool-down admission, watchdog and firmware limits are unchanged.

## Why the first phone run was slow

`governor=on` decoded at 14.63 tok/s against 32.35 for the run that was
stopped: about 17 s instead of 8 s for 256 tokens. From the log and the fitted
model:

1. **Onset jump.** The reading went from 39.9 to 48.8 C in about a second at
   row 2. That is already +8 C, so the brake engaged at once.
2. **Hold at row 0.** Recovery needed a 3 s flat window: about 3 s at under
   half speed.
3. **Recovery stuck.** The cap rose one row per second and stepped only while
   the rise over 10 s was below 3 C. It reached about row 3 and stayed: the log
   has no `released` event.
4. **Governor caps.** With the jump inside its own 10 s window, the governor
   saw a rise of 6 C or more and capped at row 4, with no upward step at 3 C or
   more.

Items 2 and 3 cost most. Item 4 did not bind once the brake cap was lower.

## The fitted model

`crates/benchmark/src/phone_sim.rs`: three first-order heat stages above a 40 C
idle reading (hotspot 16 C at row 10, 0.3 s; package 4 C, 6 s; body 10 C,
120 s), load linear in gold MHz, decode speed by row from `rp-km-r1.log`, and
the real guard, clock policy, ramp, governor and brake. The 2026-12-19 kernel
heats at 0.55 of the 2026-12-22 one. Two tests keep it tied to the logs:

| | Phone | Model |
|---|---|---|
| No brake, from 41.1 C | `RapidRise`, 27 tokens, 57.0 C | `RapidRise`, 25 tokens, 56.1 C |
| Governor: engaged / confirmed / recovering | 48.8 / 46.9 / 45.7 C | 49.0 / 47.3 / 46.4 C |
| Governor: decode, peak | 14.63 tok/s, 50.4 C | 16.6 tok/s, 51.5 C |
| 2026-12-19 row 10 soaks | `RapidRise` within seconds | the same |
| 2026-12-19 ramp, 60 s peak / 600 s peak | 55 to 57 C / 65 C | 53 C / 61 C |

**The model is optimistic** by about 2 tok/s on the governor run and runs cool
on the long 2026-12-19 ramp (by up to 4 C). It was fitted by hand to a few
samples per run.

## What step 2 changed

No stop changed: 60, 65, 70 and 100 C, the 8 C in 10 s trigger, the 65 C brake
ceiling, clock confirmation, the overshoot and still-rising stops, sensor rules
and three brakes per run are as before. The overshoot stop still covers the
first 3 s after entry even though recovery can now start earlier. One thing is
different in practice: the still-rising stop applies only while holding, and a
hold now ends after 0.5 s flat and 1 C below entry, so it has less chance to
fire. After that a new rise is caught by the 8 C trigger, the 65 C ceiling and
the 70 C stop.

Brake recovery (`BrakeLimits::FAST`):

| Value | Before | Now | Reason |
|---|---|---|---|
| Flat window that starts recovery | 3 s | 0.5 s | The hotspot falls within a second. The chip must still be 1 C below entry, and the still-rising stop still uses 3 s. |
| Row cap at recovery start | 0 | 5, only below 55 C | Skips the slowest rows. The clock policy still climbs one row per 0.5 s. |
| Step up only below this 10 s rise | 3 C | 6 C | Uses the room to the 8 C trigger. |
| Step down from this rise | 5 C | 7 C | Same. |
| No step up at or above | 60 C | 60 C | Unchanged. |
| Step down one row per 5 s from | none | 63 C | Added 2026-12-23, see below. |

**Why the 63 C step was added.** On 2026-12-22 a 30-minute Qwen soak that
started warm (52 C) stopped with `BrakeHot` after 218 s. Recovery had reached
row 5, could not climb (60 C and up) and had no way down, so it stayed in
`Braking` and crept from 60 to 65 C. Outside a brake 65 C is a throttle, inside
one it is a stop. Recovery now slows down first. No stop limit changed.
SIMULATED: over 16 thirty-minute runs, the three that stopped now finish and
the others give the same tokens as before.
HARDWARE VERIFIED 2026-12-23: the same soak, started at 55 C, ran its full 30
minutes, peak 64.0 C, one brake, 0 mismatches
(`benchmarks/results/alioth-baremetal/phase25-hardware/2026-12-23-fair-long`).

**Known cost.** That run ended at row 1 and 13.8 tok/s, at 60 to 61 C, because
recovery does not climb at 60 C or above. Android kept a higher clock at 60 to
65 C. Two things to try next, each with its own long run: a small band above
60 C where recovery may climb one row, and an L3 row above the CPU row
(`2026-12-23-l3-clock`).

Governor (`GovernorTuning::TUNED`):

| Value | Before | Now | Reason |
|---|---|---|---|
| Row between turns | 2 | top below 45 C, 2 below 52 C, else 0 | A cool chip starts fast. A warm one starts low, so the onset jump cannot carry it to 65 C. |
| Onset ignored by the rise caps | none | first 1 s of a load | The jump is not a trend. The guard still sees it. |
| Rise caps (rise: row) | 6 C: 4, 4 C: 10, 2 C: 14 | 7.5 C: 6, 7 C: 8, 6.5 C: 10 | The brake now handles a real fast rise. |
| No step up at or above this rise | 3 C | 6.5 C | Same. |
| Extra cap | none | row 6 from 62 C | A long run settles near 63 C instead of hitting the 65 C throttle. |

The bounds of step 1 and their reasons: confirm 2 s (four 0.5 s ticks),
overshoot 3 C (one tick of delay at up to 4 C/s, plus margin), still-rising
6 s, flat tolerance 0.5 C, hysteresis 1 C, three brakes (a judgement). See
`crates/benchmark/src/brake.rs`.

## Comparison (SIMULATED)

256-token turn unless said; decode tok/s, peak, stop.

| Case | Fixed row 10 + brake | Ramp + brake | Governor, old | Governor, new |
|---|---|---|---|---|
| Cold, 39.9 C | 23.0, 56.1 C | 14.4, 50.1 C | 16.6, 51.5 C | **23.3**, 56.1 C |
| Warm, 50 C | **`RapidRise` stop** | 14.9, 60.1 C | 16.6, 60.4 C | 19.3, 61.9 C |
| Five turns, 70 s apart | 21.7 to 23.3 | 14.4 | 15.5 to 16.6 | 21.2 to 23.3 |
| 10 minutes | 25.5, 65.0 C | 23.8, 65.0 C | 24.5, 65.0 C | 25.1, 62.9 C |
| Body heats twice as much | `BrakeHot` at 71 s | 20.1, completes | `BrakeHot` at 104 s | 20.3, completes |

**The goal of 25 tok/s on the cold turn is not met: about 23 in the model, and
the model is optimistic, so expect about 20 on the phone.** What is left is the
brake itself (it trips on the onset jump of any fast start) and the climb back
at one row per 0.5 s, which is the clock policy and was not in scope. After the
brake the new tuning sits at row 5 or 6 for the rest of a short turn (the old
one at row 3), so the banner stays up until the reply ends.

Across start temperatures of 38 to 58 C and heat of 0.85, 1.0 and 1.15, the
new governor never stops where the old one completed. From 52 C up it can be
up to 1.5 tok/s slower than the old one. Both refuse or stop a turn that starts
at about 57 C or more.

## Limits of the design

* **A rapid rise at 65 C or above still stops.** The recorded stops at
  `cpufreq=max` (67.8 C) and row 15 (68.2 C) would still be stops.
* **The memory clock is not lowered.** `bmllm.memclk` is one active-only RPMh
  request made at boot. Lowering it at run time has never been exercised, and
  it cannot safely be sent from the timer tick. A brake lowers CPU and L3 rows
  only. The governor's fast-memory output is unused.
* **The L3 domain has no `DOMAIN_STATE`.** It gets the same row cap, but only
  the three CPU clusters are confirmed.
* **Between 60 and 65 C the clock does not climb back** outside a brake,
  because the existing policy only restores in state `Ok`. A governor or brake
  that lowers a row in this band leaves it lowered.
* **Polls happen at layer and token boundaries**, in `infer` and `tui` mode
  alike. The readback is judged before the elapsed time, so a first poll that
  comes later than 2 s confirms a brake that reads low; one that does not read
  low still stops. Until that poll the row cap stays where the brake put it.
* A brake during `bmllm.mode=bench` distorts the timings. The log says
  `BMLLM: THERMAL brakes mode=bench count=N`; discard such a record.

## Log lines

Only with `bmllm.brake=on` or `bmllm.governor=on`:

```
BMLLM: THERMAL TRACE ms=<since admission> temp=<mC> state=<state> tok=<generated> row=<s>/<g>/<p> MHz=<s>/<g>/<p>
BMLLM: THERMAL BRAKE event=engaged|confirmed|recovering|released temp=<mC> row_cap=<n|N/A> row=<s>/<g>/<p> MHz=<s>/<g>/<p>
BMLLM: THERMAL brakes mode=<mode> count=<n>
```

The trace is at most one line per second, printed by the running mode between
layers or tokens, never by the timer tick. It appears in the middle of a
streaming reply. At most four brake lines per brake and three brakes per run.
`row` and `MHz` at `engaged` are from before the tick applied the cap.

## Simulated tests

`brake_tests.rs` (state machine and every boundary) and `phone_sim_tests.rs`
(the fit and the comparison above; `--nocapture` prints it).

## Needs the phone

1. Whether a cold turn completes with the new tuning, and its speed against the
   model's 23.3 tok/s.
2. The peak after recovery: the model says 56 C.
3. A second turn and a warm start.
4. The trace, to refit the model: time at each row and the onset jump.

## Phone test commands (not run; need owner approval)

RAM-only `fastboot boot` through `tools/alioth-run.sh`. Never flash. Start each
boot with the phone below 40 C. The Qwen3.5 Q4_K_M model must be on the phone's
model disk.

```sh
export ANDROID_SERIAL=<serial>
COMMON='bmllm.stage=2 bmllm.smp=on bmllm.mode=chat bmllm.cpufreq=10 bmllm.memclk=2092 bmllm.usb=acm bmllm.smmu=usb-bypass bmllm.failsafe=reset bmllm.wdt=on bmllm.deadline=400 bmllm.models=dsu bmllm.model=models/qwen3.5-0.8b-q4_k_m.gguf'

# Candidate 1: governor (tuned) with brake.
tools/alioth-bootimg.sh --dtb target/alioth/alioth.dtb --out target/alioth/heat-gov.img \
  --cmdline "$COMMON bmllm.governor=on"
tools/alioth-run.sh target/alioth/heat-gov.img --hold --log target/alioth/heat-gov-boot.log
tools/alioth-chat.py --say "Explain how a heat pipe works." --log target/alioth/heat-gov-chat.log
# Wait 70 s, send it again (the warm second turn), then reboot.

# Candidate 2: fixed row 10 with brake only.
tools/alioth-bootimg.sh --dtb target/alioth/alioth.dtb --out target/alioth/heat-brake.img \
  --cmdline "$COMMON bmllm.brake=on"
tools/alioth-run.sh target/alioth/heat-brake.img --hold --log target/alioth/heat-brake-boot.log
tools/alioth-chat.py --say "Explain how a heat pipe works." --log target/alioth/heat-brake-chat.log
```

Run candidate 1 first. Candidate 2 is for a cold phone only: like today, it
stops with `RapidRise` if the turn starts at about 50 C or more.

For ten minutes sustained, replace `bmllm.mode=chat` with
`bmllm.mode=soak bmllm.soak=600`, set `bmllm.deadline=900`, and run with
`ALIOTH_RUN_CAPTURE_S=800` and no `--hold`.

### Abort conditions

Stop the session (type `reboot`, or hold Power), keep the log and do not retry
if any of these happens:

* a `THERMAL STOP` with `BrakeUnconfirmed`, `BrakeClockLost` or
  `BrakeOvershoot`;
* a `THERMAL BRAKE event=confirmed` whose MHz is above 300/710/844;
* any reading at or above 70 C that did not stop the run, or a failsafe or
  watchdog reset;
* a wrong or garbled reply, or `mismatches` above 0 in the soak;
* the phone is too hot to hold, or the serial log goes silent for 30 s.

One `BrakeHot`, `BrakeStillRising` or `RapidRise` stop is a recorded failed run,
not a reason to change a limit.
