# Phase 16 thermal protection and frequency-management safety (Agent A)

Scope: the thermal/frequency path on alioth (SM8250 / POCO F3): TSENS v2
read-only driver, the benchmark/runtime thermal policy, CPU frequency guard,
and the thermal hooks in every kernel inference mode.

Evidence classes used in this document: `HOST TESTED` means executed by
`cargo test` on the Mac; `SOURCE VERIFIED` means reviewed in source only;
`PHYSICAL VERIFIED` is never claimed here (only the orchestrator runs the
phone).

## Findings at HEAD

Audited at base `phase16` (`cad0258`). `platform/qemu-virt` has no thermal
sensor (`platform/qemu-virt/src/lib.rs:469`), so on QEMU every mode sees
`platform.thermal == None`. On alioth the platform sensor is TSENS0 CPU
hottest (`platform/alioth/src/boot.rs:566-571`). A hardware version other than
v2 prevents binding (`drivers/sm8250/src/tsens.rs:96-101`). A disabled TSENS
or a lack of any valid CPU sample returns `None` (`tsens.rs:160-190,239-240`).

### `infer` (`kernel/src/infer.rs`)

| Case | Behaviour at HEAD | Evidence |
|---|---|---|
| No sensor | Runs the full 64-token greedy workload (`MAX_TOKENS` line 51; loop lines 169-185) with no thermal admission or checks. | SOURCE VERIFIED |
| Invalid sensor (out of range / stuck / TRDY never set) | Sensor is never read at all; no range or plausibility check exists. TRDY never set would surface as `None` in `tsens.rs:167-175`, still ignored. | SOURCE VERIFIED |
| Lost mid-run | Not detected; inference uses `&mut NoHook` for prefill/decode (`infer.rs:152`, `:176`) and never polls the sensor. | SOURCE VERIFIED |
| Over-temperature | Not checked; no temperature limit exists in this mode. | SOURCE VERIFIED |
| Rapid rise | Not checked. | SOURCE VERIFIED |

### `chat` (`kernel/src/chat_mode.rs`)

| Case | Behaviour at HEAD | Evidence |
|---|---|---|
| No sensor | Runs without any thermal admission. Interactive loop blocks in `read_line` (`chat_mode.rs:36-65`) and generates up to `max_reply` tokens (default 256, clamped `1..=context_len/2`, lines 103-106, loop lines 197-222). | SOURCE VERIFIED |
| Invalid sensor (out of range, stuck, or TRDY never set) | Sensor never read (`chat_mode.rs:171-222`); all three conditions go undetected. | SOURCE VERIFIED |
| Lost mid-run | Not detected; `Conversation`/`decode_step` are driven without a thermal `StepHook` (`chat_mode.rs:171-222`). | SOURCE VERIFIED |
| Over-temperature | Not checked. | SOURCE VERIFIED |
| Rapid rise | Not checked. | SOURCE VERIFIED |

### `bench` (`kernel/src/bench_mode.rs`)

Uses the legacy `ThermalGate` (`crates/benchmark/src/thermal_gate.rs`) with
defaults 70 °C stop, 8 °C rise in 10 s, 1 s poll, 60 s cool-down, 55 °C
resume (`thermal_gate.rs:40-54`). `bmllm.bench.tmax=` (50..85 °C) and
`bmllm.bench.rise=` (4..20 °C) can relax those thresholds
(`bench_mode.rs:263-271`).

| Case | Behaviour at HEAD | Evidence |
|---|---|---|
| No sensor | `ThermalGate::begin_run_now(total_tokens, NO_SENSOR_MAX_NS)` (`bench_mode.rs:279`) admits only when requested tokens <= 256 and requested duration <= 30 s (`thermal_gate.rs:213-225`). Default bench is 48 total tokens (16 × (1+2)) so it is admitted bounded on QEMU; a larger sustained run is refused with `NoValidatedSensor` (`bench_mode.rs:280-290`). No opt-in is required for the bounded allowance and nothing records it in the record. | SOURCE VERIFIED |
| Invalid sensor | Only `None` is rejected; any `Some(t)` below 70 °C is accepted (`thermal_gate.rs:230-239`). Out-of-range low/negative values (e.g. -40 °C) are accepted as valid; stuck values are accepted forever; TRDY never set appears as `None` -> no-sensor path. | SOURCE VERIFIED |
| Lost mid-run | Detected on the next poll (1 s cadence, `thermal_gate.rs:316-322`) -> `ThermalStop::SensorLost`, cancels through `StepHook`. | SOURCE VERIFIED |
| Over-temperature | Polled at most every 1 s (`thermal_gate.rs:316-328`); `t >= max_millicelsius` (70 °C default, or `tmax`) cancels `OverTemperature`. | SOURCE VERIFIED |
| Rapid rise | Baseline set at admission/check; when elapsed >= `rise_window_ns` (10 s) a rise >= 8 °C (`rise` override) cancels `RapidRise`; otherwise baseline resets (`thermal_gate.rs:329-343`). | SOURCE VERIFIED |

Additional HEAD issue: even with a sensor the bench time budget is capped at
`NO_SENSOR_MAX_NS` (30 s), because `bench_mode.rs:279` always passes
`NO_SENSOR_MAX_NS` as the requested duration.

### `tui` (`kernel/src/tui_mode.rs`, owned by Agent E; `crates/tui/src/bench.rs`)

| Case | Behaviour at HEAD | Evidence |
|---|---|---|
| No sensor | QEMU TUI path (`tui_mode.rs:547-690`) uses `ThermalGate::begin_run(now, context_len.clamp(1, 256), NO_SENSOR_MAX_NS)` (`:634-635`), so short bounded runs are admitted; larger requests are refused and cancel generation (`:650-653`). The alioth TUI branch (`:492-502`) has no gate at all (it only ticks/renders and has no input). TUI benchmark adapter admits in `prepare` via `begin_run_now(total_tokens, NO_SENSOR_MAX_NS)` (`crates/tui/src/bench.rs:291-301`). | SOURCE VERIFIED |
| Invalid sensor | The legacy `ThermalGate` accepts any sub-70 °C value, including out-of-range and stuck readings (`thermal_gate.rs:213-239`). TRDY timeout enters the no-sensor policy. The alioth TUI branch does not check any of these cases. | SOURCE VERIFIED |
| Lost mid-run | Polled by `gate.check(now)` each loop; `None` stops with `SensorLost` (`tui_mode.rs:657-672`). TUI bench uses `GateHook` (`crates/tui/src/bench.rs:89-98`) and fails the benchmark with `thermal stop: ...` when cancelled (`:429-440`). | SOURCE VERIFIED |
| Over-temperature | Stops at 70 °C (`gate.check`); printed as `BMLLM: TUI thermal stop ...` (`tui_mode.rs:669`), not the uniform `BMLLM: THERMAL STOP` line. | SOURCE VERIFIED |
| Rapid rise | 8 °C / 10 s `RapidRise` stop through `ThermalGate`. | SOURCE VERIFIED |

### `soak` (`kernel/src/infer.rs:226-352`)

| Case | Behaviour at HEAD | Evidence |
|---|---|---|
| No sensor | No gate, no admission; repeats the workload until `bmllm.soak=<s>` expires (`infer.rs:284-337`). | SOURCE VERIFIED |
| Invalid sensor (out of range, stuck, or TRDY never set) | The soak loop never polls for control. The optional alioth cpufreq status suffix reports only (`infer.rs:330-331`). | SOURCE VERIFIED |
| Lost mid-run | Not detected; all prefill/decode calls use `&mut NoHook` (`infer.rs:294`, `:304`). | SOURCE VERIFIED |
| Over-temperature | Not checked by soak itself; relies entirely on the opt-in cpufreq guard, which is fail-open on sensor loss (below). | SOURCE VERIFIED |
| Rapid rise | Not checked. | SOURCE VERIFIED |

### CPU frequency guard (`platform/alioth/src/cpufreq.rs`)

| Case | Behaviour at HEAD | Evidence |
|---|---|---|
| Boot default (no `bmllm.cpufreq=`) | `configure` returns immediately (`cpufreq.rs:140-146`); no EPSS `PERF_STATE` write, no thermal guard armed; `on_tick` returns while `ACTIVE` is false (`:198-201`). Default is safe (no boost). | SOURCE VERIFIED |
| `bmllm.cpufreq=probe` | Reads/report LUTs, `PERF_STATE`, `DOMAIN_STATE`, temperature; `target_for` returns `None`, no write, `ACTIVE` stays false (`:165-186`). | SOURCE VERIFIED |
| `bmllm.cpufreq=max|<index>` | Initializes its own `AliothCpuThermal` (`:149-151`, independently of the platform sensor created later at `boot.rs:566-571`), computes `top = lut_len - 1` from LUT rows read from hardware (`:165-172`, `:89-100`), clamps a numeric index to `top`, writes that index to each enabled domain (`:174-183`), then sets `ACTIVE = true` (`:194`). It does **not** refuse if TSENS init failed or the initial reading is missing/invalid/hot. | SOURCE VERIFIED |
| Sensor fails at boot / never valid | `THERMAL` is `None` (`:149-151`), but `max|<index>` still writes the boosted `PERF_STATE`; every 0.5 s tick increments `NO_READING` and returns (`:211-214`), leaving the requested high frequency in place. Fail-open. | SOURCE VERIFIED |
| Sensor fails mid-run / invalid reading | `hottest_c()` maps `Some(m)` to `m/1000` with no plausibility or range check (`:115-120`, `:211-212`); an implausibly low or negative reading never throttles; `None` returns without changing frequency. No drop to the lowest LUT row. | SOURCE VERIFIED |
| Over-temperature | 0.5 s tick (`:203-209`): at >= 85 °C each domain steps down 3 LUT rows (`:228-230`) using `cur.saturating_sub(3)`; at < 75 °C steps back up 1 row toward target (`:231-233`); at >= 100 °C prints critical and calls failsafe reset (`:218-224`). Throttle state itself has no plausibility guard, and a truncated/zero LUT is not rechecked in `write_perf_state` (`:73-81`). | SOURCE VERIFIED |
| Rapid rise | No rate-of-rise guard; only absolute 85/100 °C thresholds. | SOURCE VERIFIED |

### TSENS v2 sensor driver (`drivers/sm8250/src/tsens.rs`)

* Disabled controller (`TSENS_EN` clear), invalid VALID bit, or TRDY never set
  all return `None` after at most 200 bounded retries (`tsens.rs:160-175`);
  callers cannot distinguish "disabled" from "no CPU sensor valid" from
  "TRDY timeout".
* `decode_status` accepts any 12-bit signed value, i.e. -204.8..=204.7 °C
  (`tsens.rs:196-210`), and the hottest-of loop (`:179-190`) has no
  plausibility range, so a corrupt/deci-Celsius glitch is passed through to
  every caller above as a normal `Some(i32)`.
* No register writes are performed by this driver (`tsens.rs:25-27`).

## Policy and implementation

`crates/benchmark/src/thermal_guard.rs` implements the allocation-free policy.
`kernel/src/thermal.rs` supplies the platform sensor and clock, reports outcomes,
and forwards state transitions to the EPSS guard on alioth.

| State | Meaning |
|---|---|
| Ok | Valid reading below 60 °C. |
| Warning | At least 60 °C and below 65 °C, a bounded no-sensor run, or an implausible reading below the consecutive-failure limit. |
| Throttled | At least 65 °C and below 70 °C. While EPSS control is active, it steps down at the next frequency tick. |
| EmergencyStop | At least 70 °C (`OverTemperature`) or at least 8 °C of rise over any sampled interval of up to 10 s (`RapidRise`). Cancel the run. |
| Cooldown | Following completion or an emergency stop, a reused guard requires 60 s and a fresh reading at or below 55 °C. An opted-in no-sensor run uses the time condition. |
| SensorFault | Missing sensor (`NoSensor`), a read error (`SensorLost` or `UnexpectedSensorError`), implausible admission sample, or three consecutive implausible runtime samples. The fault stays latched for the guard's lifetime unless explicitly reset. |

| Policy | Default and enforcement |
|---|---|
| Admission | All boots require a validated reading. `bmllm.thermal=allow-nosensor` opts in to at most 256 generated tokens and 30 s when the platform has no sensor object. The QEMU launch scripts pass this option explicitly. A present but unreadable sensor still fails closed. Soak requires a sensor. |
| Sample validation | The mode guard polls once per second during active generation. The plausibility range is −20 to 125 °C inclusive. On alioth, TSENS requires a plausible reading from each CPU/cluster channel, so a missing channel, TRDY timeout or out-of-range channel makes the aggregate unavailable immediately. |
| Limits | Infer, chat, bench and soak use the same ceilings. The legacy bench `tmax` and `rise` arguments no longer change them. Bench admission counts warmup and measured output tokens. |
| Diagnostics | `BMLLM: THERMAL STOP reason=<R> temp=<mC\|N/A> state=<S> mode=<m>`. `temp` is the last validated sample. `BMLLM: THERMAL summary` records last/min/max values, total sample attempts, invalid sample count, throttle events and termination. The bench JSON `failure` field records thermal cancellation. |

The platform sensor API carries a value or an unavailable indication. A
constant plausible reading with TSENS `TRDY` and `VALID` still asserted cannot
be distinguished from a stable temperature through this interface.

Infer and soak check the guard between emitted tokens and pass it to prefill
and decode. Bench passes the same hook into the runner. Serial chat reuses a
guard across turns and passes it to conversation prefill, decode and commit.
The underlying session checks before each prefill batch and between decode
layers. Actual stop latency includes the poll interval and the longest
uninterrupted inference unit.

### TUI integration (Agent E)

Keep one `thermal::new_guard(platform)` per TUI session. Call
`thermal::admit(&mut guard, "tui", tokens, 0)` before scheduling inference.
When admitted, call `guard.check_now()` between steps and `guard.note_token()`
per token. Use the guard as a `StepHook` where the TUI can pass one through.
On `false`, cancel the turn and call `thermal::finish(&mut guard, "tui")`
before polling again. The same finish call records successful completion.
Use `guard.state()`, `guard.reason()`, `guard.cooldown_remaining_ns(now)` and
`guard.telemetry()` for display. The TUI migration remains with Agent E.

### cpufreq safety

* The boot default leaves firmware frequency in place. `probe` is read-only.
  `max` or a numeric index requires a plausible TSENS reading below 75 °C.
  Requests address only enabled domains and are clamped to their hardware-read
  LUT. An empty LUT produces no request.
* Every 0.5 s while active, sensor fault or mode emergency stop requests row
  0. A mode emergency holds that request through cooldown. Mode throttling or
  85 °C steps down three rows. Below 75 °C the tick restores one row toward the
  target while the mode guard is Ok. At 100 °C the tick requests row 0 for
  every controlled domain before the existing failsafe reset.
* `cpufreq::guard_state()` exposes the frequency guard read-only. Frequency
  control writes the existing `PERF_STATE` register, documented in
  `platform/alioth/src/cpufreq.rs`.

### Tests and evidence

| Check | Coverage | Evidence |
|---|---|---|
| `cargo test -p benchmark thermal_guard` (21 tests) | Refusal and opt-in, implausible, hot-admission `EmergencyStop` and lost sensor, unexpected `Err`, absolute and rolling-rise stops, cooldown recovery, budgets, cadence, reset, telemetry, hardware LUT bounds and tick decisions | HOST TESTED |
| `cargo test -p sm8250 tsens` (5 tests) | TSENS status decoding, address format, invalid initialization, complete CPU sample requirement | HOST TESTED |
| `cargo test -p inference-core --test conversation` (6 tests) | Chat cancellation during prefill, decode and commit, plus existing conversation and logits parity tests | HOST TESTED |
| Kernel and alioth release Clippy | Cross-target kernel wiring, including `--features alioth-smp`, and alioth platform | HOST TESTED |
| Real TSENS availability, EPSS transitions, and time from sensor fault to cancellation | Device test window and instrumentation owned by the orchestrator | BLOCKED |
