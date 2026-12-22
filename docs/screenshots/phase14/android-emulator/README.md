# Phase 14 — Android emulator evidence (Agent G)

Evidence level: **Emulated** (Android 16 / API 36, `arm64-v8a` AVD
`bmllm-test`, serial `emulator-5554`; `ro.kernel.qemu=1`). The physical
POCO F3 was never connected to or used by this work.

## Build

```sh
apps/android/build-release.sh
```

Committed build snapshot: `evidence/build-info.txt`.

* `apps/android/app/build/outputs/apk/release/app-release.apk` — 6,250,725
  bytes, sha256 `cbb3ac8b1574ad009b5091bd71e9a7bc824eeb9f0e6a10b3edeaf6795139cf12`
  (release, R8 minified, signed with `~/.bmllm-android/bmllm-release.keystore`).
* `apps/android/app/build/outputs/apk/androidTest/release/app-release-androidTest.apk` —
  142,549 bytes, sha256 `1936aeabc678789276d0558e0065d30217463670eaf18727710d20182a10b679`.
* No INTERNET or storage permission; only the AndroidX-generated
  `org.baremetal.llm.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` (see
  `evidence/build-info.txt`).

## Instrumentation tests (final APK, 3 consecutive runs)

```sh
adb -s emulator-5554 install -r apps/android/app/build/outputs/apk/release/app-release.apk
adb -s emulator-5554 install -r apps/android/app/build/outputs/apk/androidTest/release/app-release-androidTest.apk
adb -s emulator-5554 shell \
  "am instrument -w org.baremetal.llm.test/org.baremetal.llm.bench.BenchInstrumentation"
```

Result: **9/9 passed in each of 3 consecutive runs** (`ok=true`,
`tests_failed=0`); raw instrumentation output and filtered `BMLLM_TEST`
logcat for each run are committed in
`evidence/instrumentation-run{1,2,3}.txt` and
`evidence/logcat-run{1,2,3}.txt`. No run hung; the >512-token regression and
the cancel tests completed each time.

The tests (run-1 log numbers quoted from `evidence/logcat-run1.txt`):

* `cancelMidDecodeCommitsPartialAndContinues` (H14-1) — cancels after 15 ms
  during an 800-token decode on `stories260K-f32.gguf` (Raw template, no
  end-of-turn token): run 1 `generated=189 callbacks=189 p2=5
  committed_context=207 continued_context=219`. Asserts
  `cancel_outcome=committed_partial`, committed assistant tokens == generated
  == UI callbacks, `position == boundary == context used`, and the next turn
  continues from that committed partial turn by exactly `p3 + 8` tokens.
* `cancelledPartialUiTokensMatchCommittedAssistantTokens` (H14-1, new) —
  cancels mid-decode and asserts the tokens emitted to the UI callback equal
  `cancel_assistant_tokens` and `generated`; run 1 `uiTokens=221
  committedAssistantTokens=221 position=239 continuedContext=251`, with a
  real next turn continuing from the committed partial reply.
* `cancelMidPrefillRollsBackAndContinues` — cancels after 20 ms during a
  961-token prefill: run 1 `prefilled=272/961 generated=0
  rollback_context=13 continued_context=28`. Asserts
  `cancel_outcome=rolled_back`, `cancel_assistant_tokens=0`, `position ==
  boundary == previous boundary`, and the next turn succeeds from that
  boundary.
* `multiTurnReusesKvCache` — 3 turns, 8 generated tokens each: run 1
  `context_used c1=13 c2=28 c3=40 (p2=7, p3=4)`, proving later turns append
  only the new turn's tokens (`position == boundary == context_used`).
* `newConversationResetsContext` — `nativeReset` resets `context_used`,
  `position`, `boundary` and `generated` to 0; the next first turn rebuilds
  the same 13-token context from 0.
* `longGenerationExceeds512Tokens` — extended-context copy of
  `stories260K-f32.gguf` (`llama.context_length` patched to 2048 in a
  temporary app-private copy), context 1024, one `nativeGenerate` frame with
  600 callbacks: run 1 `callbacks=600 generated=600 elapsedMs=83
  position=629`, no JNI local-reference exhaustion (H-A7 `with_local_frame`
  per token retained).
* `nativeMetricsReportsSharedTelemetry` — `nativeMetrics(session)` JSON has
  all shared `InferenceMetrics`/`MemoryBreakdown` fields, measured
  prefill/decode/TTFT/ITL, `engine_current_bytes > 0`,
  `engine_peak_bytes >= engine_current_bytes`, weights equal model
  `weight_bytes`, CPU list non-empty; `nativeMetrics(0)` reports null
  inference/session memory fields. `active_workers` is documented and
  labelled as the configured session worker count on Android (H14-14), with
  the same count also emitted as `configured_workers`.
* `settingsValidationRejectsInvalidCombinations`.
* `exportVerificationRequiresExactBytes`.

### Cancellation contract exercised by the tests and UI

* Cancel during decode commits the visible partial assistant reply plus the
  template end-of-turn token when it fits (`cancel_outcome=committed_partial`,
  `cancel_assistant_tokens=N`); Chat keeps the reply, labels it
  `[cancelled — kept partial reply, N tokens committed]`, and the context
  indicator shows the committed position.
* Cancel during prefill rolls the whole turn back (`cancel_outcome=rolled_back`);
  Chat marks the prompt `YOU · NOT SENT (CANCELLED)` in grey with strikethrough,
  shows `[cancelled during prompt — not sent]`, no assistant bubble, and the
  context indicator stays at the previous boundary.
* Tokens decoded by `decode_step` are emitted before cancellation is honoured,
  so UI callback tokens equal committed assistant tokens (H14-1); error paths
  discard the uncommitted turn rather than committing it.

## Benchmark adapter cpufreq honesty (H14-2)

`platform/android/src/bench.rs` now records `cpu_khz_start`/`cpu_khz_end` as
`null` (N/A) when running on an emulator (`is_emulator`) or when a reading is
implausibly low (< 100 MHz). Schema v1 has no separate reason field; the null
means emulator/synthetic or implausible clock. A fresh emulator benchmark
record on the final APK is committed as
`evidence/benchmark-cpufreq-null.json` (plus its instrumentation output in
`evidence/benchmark-cpufreq-null-instrumentation.txt`, `git_commit`
`16626fa...`): run 0 has `cpu_khz_start=null`, `cpu_khz_end=null`.

The earlier committed records in
`benchmarks/results/android-emulator/2026-12-15/*.json` still contain the
emulator-synthetic 1–2 kHz values; they were not rewritten. Their README now
carries the H14-2 annotation stating those `cpu_khz` values are synthetic and
must be ignored.

The same instrumentation component also keeps the existing headless
`prepare` / `bench` / `stress` operations used by `tools/bench-android.sh`.

## Screenshots

All PNGs were captured directly from the running emulator with
`adb -s emulator-5554 exec-out screencap -p`; none are mockups or synthetic
fixtures.

| File | Contents |
|---|---|
| `chat.png` | Multi-turn Chat mid-stream on turn 2 (`ASSISTANT · STREAMING`, Stop button, live prefill/decode/TTFT, context usage bar, template `raw`, backend/worker badges) |
| `chat-multiturn.png` | Completed 2-turn Chat: KV reuse shown by the context counter after each turn, ITL p50/p95, real output |
| `chat-cancelled.png` | Refreshed cancellation screenshot from the final APK: Stop pressed mid-decode on `smollm2-135m-q4_0.gguf`; partial reply kept and labelled `ASSISTANT · CANCELLED — KEPT N TOKENS`, banner `[cancelled — kept partial reply, N tokens committed]`, context indicator matches committed tokens. |
| `chat-cancelled-prefill.png` | Stop pressed during prompt prefill: `[cancelled during prompt — not sent]`, greyed/struck prompt `YOU · NOT SENT (CANCELLED)`, no assistant reply, context stays at the previous boundary. |
| `benchmark.png` | Benchmark after a real 3-run headless benchmark on `stories260K-f32.gguf` with schema-v1 persistence in app-private storage and results history |
| `system.png` | Refreshed System screen from the final APK: inference performance cards with `Configured workers` label (H14-14), decode throughput sparkline from a real generation, engine-managed memory breakdown |
| `system-telemetry.png` | Refreshed System scrolled: separate `process RSS (not comparable)`, platform thermal status/battery temperature, read-only per-core `scaling_cur_freq` shown as N/A with the emulated-vCPU reason, and session/settings worker configuration labels |
| `settings.png` | Settings (dark theme): theme selector, sampling/generation, session controls |
| `settings-light.png` | Same Settings screen in light theme |

Screenshot values are visible in the committed PNGs themselves. Observed
machine-readable values (test measurements, benchmark record fields) are in
the committed raw files under `evidence/` and
`benchmarks/results/android-emulator/2026-12-15/`; no unbacked benchmark
means are quoted here.

## Not verified / caveats

* Physical-device install, timings, thermal status, real cpufreq readings and
  runtime CPU features are unverified (no physical device touched).
* Persistent conversation is implemented with `inference_core::Conversation`
  (template detection, `user_turn_tokens`, KV reuse, cancel commit-partial /
  rollback, reset) and verified on the emulator with `stories260K` (Raw
  template) and interactively with `smollm2-135m-q4_0` (Raw template).
  Templated models (`TinyLlama` Zephyr) were not exercised on the emulator.
* Scroll-follow-while-reading and the new-conversation confirmation were not
  exercised interactively on the emulator; they are implemented in Compose.
  The native reset path is covered by `newConversationResetsContext`.
* Per-worker active-worker sampling is not wired on Android; `active_workers`
  reports the configured session worker count and the UI labels it
  `Configured workers` (H14-14).
