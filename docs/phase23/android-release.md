# Android release engineering (Phase 23E)

This document covers the Android release build path after steps 1–7 of the
Phase 23E brief. No phone or emulator install was performed in these steps; the
instrumentation tests described below were compiled only and will be run later
on a phone by the orchestrator.

## 1. Signing model

There is no fixed default password and no silent fallback to an auto-generated
production key. The `debug` build type still uses Gradle's default Android
debug key for development.

### Local developer build (`--dev`)

`apps/android/build-release.sh --dev` produces a release-optimized APK (R8
minify + resource shrink, `debuggable=false`) signed with a local developer
key:

* On first use, creates `~/.bmllm-android/bmllm-dev.keystore` (RSA-2048
  self-signed, alias `bmllm-dev`, `CN=baremetal.llm Developer, OU=Dev,
  O=baremetal.llm, L=Local, ST=Local, C=US`).
* Generates a random store/key password and writes it, with the other signing
  values, to the git-ignored `apps/android/keystore.properties` (mode `0600`,
  `bmllm.release.mode=dev`, `bmllm.release.production=false`).
* Reuses the existing key/properties on later runs; it does not overwrite a
  dev file or regenerate a missing key with a new password.
* Names the main APK `app-release-dev-signed.apk` (or
  `app-release-ounpu-dev-signed.apk` with `--ounpu`). The instrumentation APK
  is `app-release-androidTest.apk`.

This key is for local development only and is not suitable for Play or public
distribution.

**Upgrade warning.** Android requires an update APK to be signed with the same
certificate as the installed app. APKs signed with the new dev key
(`CN=baremetal.llm Developer...`) cannot be installed over an app previously
signed with another key, including the older local
`~/.bmllm-android/bmllm-release.keystore` key or a production key. Uninstalling
the old app first is required, and uninstalling erases app data: imported
models under `filesDir/models`, benchmark results under `filesDir/results`,
SharedPreferences settings, and app-private caches. Export results and note
settings before switching keys. The same applies when switching between dev
and production signed builds.

### Production build (default, no `--dev`)

`apps/android/build-release.sh` without `--dev` refuses to build unless
production credentials are explicitly configured. It never generates a key,
and it has no default password. In addition to the script pre-check, Gradle
refuses release packaging tasks (`assembleRelease`, `packageRelease`,
`bundleRelease`, `assembleReleaseAndroidTest`, install/connected release tasks)
with the same refusal at task-graph time, while debug and unit-test tasks still
work without production credentials.

### How a maintainer sets production credentials

Create and store the production keystore outside the repository using the
maintainer's secret-management process (never commit it). Then choose one of:

**Environment variables (recommended for CI/local shell):**

```sh
export BMLLM_RELEASE_STORE_FILE=/secure/path/bmllm-release.keystore
export BMLLM_RELEASE_STORE_PASSWORD='<from secret manager>'
export BMLLM_RELEASE_KEY_ALIAS=bmllm-release
export BMLLM_RELEASE_KEY_PASSWORD='<from secret manager>'
# Optional: KEY_PASSWORD defaults to STORE_PASSWORD when unset.
apps/android/build-release.sh
```

If any `BMLLM_RELEASE_*` variable is set, all three required variables
(`STORE_FILE`, `STORE_PASSWORD`, `KEY_ALIAS`) must be set; a partial environment
is refused rather than mixed with a properties file. The environment takes
precedence over `keystore.properties`.

**Production `apps/android/keystore.properties` (git-ignored, mode 0600):**

```properties
bmllm.release.mode=production
bmllm.release.production=true
bmllm.release.storeFile=/secure/path/bmllm-release.keystore
bmllm.release.storePassword=<secret>
bmllm.release.keyAlias=bmllm-release
bmllm.release.keyPassword=<secret>
```

A dev `keystore.properties` has `bmllm.release.production=false`, so the
production path refuses it; move the dev file aside or use environment
variables. Missing required values or a non-existent keystore file are also
refused before the Rust/Gradle build starts.

`.gitignore` covers `keystore.properties`, `*.jks`, `*.keystore` and `*.p12`.
The Gradle task `:app:verifyNoTrackedSigningFiles` (wired into `preBuild`) and
`apps/android/build-release.sh` both fail if any such file is tracked by git.

## 2. Versioning and provenance

`VERSION` at the repository root is the single source for `versionName`
(currently `0.1.0-alpha.1`). `versionCode` is derived deterministically at
Gradle configuration time:

```
MAJOR * 10_000_000 + MINOR * 100_000 + PATCH * 1_000 + preRelease
```

* stable release: `preRelease = 999`
* `alpha.N`: `preRelease = N` (1..299)
* `beta.N`: `preRelease = 300 + N`
* `rc.N`: `preRelease = 600 + N`

MINOR and PATCH must be 0..99 and the result must fit Android's
`2147483647` limit. For `0.1.0-alpha.1` the versionCode is `100001`; a later
stable `0.1.0` is `100999`, and `0.1.1-alpha.1` is `101001`. Gradle fails with
a clear error if `VERSION` is not in the supported format.

The Gradle build also embeds git provenance in `BuildConfig`:

* `GIT_COMMIT_SHORT` — `git rev-parse --short HEAD`
* `GIT_COMMIT_FULL` — `git rev-parse HEAD`
* `GIT_DIRTY` — true when `git status --porcelain` is non-empty at
  configuration time (false for a clean checkout; unknown/no git falls back to
  `unknown` and false)

The System screen has an "App build" card showing versionName, versionCode,
short/full commit and clean/dirty state; Settings "About & licences" includes
version, short/full commit and dirty flag. Build from a clean commit for
release provenance; uncommitted changes set `GIT_DIRTY=true`.

## 3. Reproducible local build steps

Prerequisites: JDK 17, Android SDK (`ANDROID_HOME`), NDK `28.2.13676358`
(`ANDROID_NDK_HOME`), Rust with the `aarch64-linux-android` target and
`cargo-ndk`.

```sh
# Developer-signed release APK + release instrumentation APK, from repo root:
ANDROID_HOME="$HOME/Library/Android/sdk" \
ANDROID_NDK_HOME="$HOME/Library/Android/sdk/ndk/28.2.13676358" \
  apps/android/build-release.sh --dev
```

The script builds `platform/android` with `cargo ndk -t arm64-v8a build
--release`, checks JNI symbols, copies `libbmllm_android.so` into
`apps/android/app/src/main/jniLibs/arm64-v8a`, runs `./gradlew assembleRelease
assembleReleaseAndroidTest -Pbmllm.signing.mode=dev`, and writes the outputs
under `apps/android/app/build/outputs/apk/`:

* `release/app-release-dev-signed.apk` (production: `app-release.apk`)
* `androidTest/release/app-release-androidTest.apk`

`apps/android/local.properties` is generated if absent (git-ignored).

Manual checks after a build:

```sh
cd apps/android/app/build/outputs/apk/release
shasum -a 256 -c app-release-dev-signed.apk.sha256   # sha256sum -c on Linux

"$ANDROID_HOME/build-tools/36.0.0/apksigner" verify --print-certs \
  app-release-dev-signed.apk
```

Substitute the latest build-tools version installed under
`$ANDROID_HOME/build-tools/`; the script selects the latest available version.

Unit tests and instrumentation compilation:

```sh
cd apps/android
./gradlew test
./gradlew assembleReleaseAndroidTest -Pbmllm.signing.mode=dev
```

Instrumentation tests are compiled only here and are not installed or run
without the owner/orchestrator phone run.

## 4. Checksums and certificate verification

After each build, `build-release.sh` writes `<apk>.sha256` next to each produced
APK, in the standard format `<sha256>  <basename>`:

* `app-release-dev-signed.apk.sha256` (or `app-release.apk.sha256` in
  production)
* `app-release-androidTest.apk.sha256`
* OUNPU builds: `app-release-ounpu.apk.sha256` or
  `app-release-ounpu-dev-signed.apk.sha256` (experimental variant; not built
  in this pass because `integrations/ounpu-android` depends on the private
  `OpenUnifiedNPU` repository)

The script also runs `apksigner verify --print-certs` from the latest
`$ANDROID_HOME/build-tools/<version>/` on the main and test APKs, fails if
verification fails, and prints only the signer certificate SHA-256 digest line
(`Signer #1 certificate SHA-256 digest: <hex>`). It never prints passwords.

## 5. Manifest audit

Source manifest: `apps/android/app/src/main/AndroidManifest.xml`. Merged
release manifest and APK inspected with `aapt2 dump permissions` and
`aapt2 dump xmltree`:

* **Permissions**: source declares no `<uses-permission>`. Merged release
  manifest contains only androidx's signature-level
  `org.baremetal.llm.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` (and its
  `<permission>` declaration). There is **no `INTERNET` permission** and no
  storage, location, or other dangerous permission. No removal was needed.
* **`android:allowBackup`**: `false`; app-private models, results, settings and
  telemetry are not sent to Android backup/device-transfer. Kept as is.
* **`exported` flags**: `MainActivity` is `exported="true"` because it is the
  `MAIN`/`LAUNCHER` activity (required on API 31+); it exposes no other entry
  point. The merged androidx provider
  `androidx.startup.InitializationProvider` is `exported="false"`. The merged
  androidx `androidx.profileinstaller.ProfileInstallReceiver` is
  `exported="true"` but guarded by `android:permission="android.permission.DUMP"`
  (system-only caller permission). No manifest change was made.

## 6. Lifecycle and regression test coverage

`apps/android/app/src/androidTest/java/org/baremetal/llm/AndroidRegressionTest.java`
is run by `BenchInstrumentation` when the instrumentation APK is started
without a headless `config` (all `@Test` methods, or one via `-e only
<method>`). Model-dependent tests skip if no GGUF is available; `model2` is
needed for the model-switch test; the timing test is opt-in via `-e timing 1`.

### Existing tests

| Test method(s) | Coverage |
|---|---|
| `lifecycleLoadPrefillGenerate` | Load, prefill, generate, non-cancelled stats, session ready and runtime backend |
| `lifecycleStopDuringPrefill` | Stop/cancel during prefill over 20 timed rounds; turn ends and session remains usable |
| `lifecycleCancelEndsGenerationBeforeNextTurn`, `cancelMidDecodeCommitsPartialAndContinues`, `cancelledPartialUiTokensMatchCommittedAssistantTokens`, `cancelMidPrefillRollsBackAndContinues` | Stop during decode/prefill, committed partial vs rollback outcomes, callback/token parity, context continuity |
| `lifecycleRepeatedSessions` | 3 load/generate/destroy sessions |
| `lifecycleMemoryReturnsAfterTwentyCycles` | 20 load/generate/destroy cycles; resident memory after cycle 20 within 5 % of cycle 2 |
| `lifecycleModelSwitch` | Switch model A → B → A (needs `-e model2 <path>`) |
| `lifecycleBackendSwitchSupported`, `lifecycleEveryBackendGenerates`, `lifecycleUnsupportedBackendRefusedWithReason`, `lifecycleProvenanceNamesRealBackend` | Backend switch/refusal, every advertised backend generates, provenance fields |
| `longGenerationExceeds512Tokens` | >512 JNI token callbacks in one native frame and shared metrics |
| `multiTurnReusesKvCache`, `newConversationResetsContext`, `nativeMetricsReportsSharedTelemetry` | KV reuse across turns, reset to context 0, telemetry JSON shape |
| `settingsValidationRejectsInvalidCombinations`, `exportVerificationRequiresExactBytes` | Settings validation and export read-back byte equality |
| `chatPrefillTiming` | Opt-in timing measurement (`-e timing 1`) |
| `invalidModelFailsCleanlyThenValidModelLoads` (added in Phase 23E) | Writes garbage and truncated GGUF files into cacheDir, asserts a clean `RuntimeException` with a message and no loaded/session state, then loads/generates with a valid model in the same manager |
| `repeatedOpenCloseStories260KTwentyTimes` (added in Phase 23E) | Opens/frees the stories260K model directly via JNI 20 times and asserts each open succeeds and exposes config |

### Coverage gaps

The following lifecycle items still have **no instrumentation test** (and
activity recreation, process death and real low-memory pressure were not
tested in this task):

* **Activity recreation**: no instrumentation test that rotates/recreates the
  real Activity/Compose UI and checks model/session continuity. The JVM fake
  test `SessionManagerTest.rotationAndRecreateKeepTheLoadedSession` covers only
  the manager in isolation.
* **Process death**: no test kills the app process and verifies state
  restoration/cleanup.
* **Low memory**: `SessionManager.onLowMemory()` is a no-op because the OS
  reclaims a killed process; only the JVM fake test
  `SessionManagerTest.lowMemoryCallbackLeavesHandlesUntouchedAndSessionUsable`
  exists. No instrumentation/real-device memory-pressure test exists.

## 7. What was tested and what was NOT tested

Tested locally (no phone):

* `apps/android/build-release.sh --dev` succeeded; outputs included
  `app-release-dev-signed.apk`, `app-release-androidTest.apk`, their
  `.sha256` files, and filtered `apksigner` certificate SHA-256 digest lines.
* The production path refuses without credentials (script and direct Gradle
  release tasks) and accepts no generated/default key; debug and unit-test
  tasks do not require production credentials.
* Tracked-signing-file checks fail when a signing file is tracked; `.gitignore`
  covers the required patterns.
* `./gradlew assembleReleaseAndroidTest -Pbmllm.signing.mode=dev` succeeded
  with the new instrumentation test methods compiled into the test APK.
* JVM tests: `./gradlew test` currently runs 36 tests with 1 failure in the
  full-suite run: `SessionManagerTest.hundredLoadGenerateCancelFreeCyclesFreeEveryHandleExactlyOnce`
  fails at `SessionManagerTest.kt:811` (`expected:<100> but was:<101>` for
  `cancelCalls`); the same test passes when run alone. This is a pre-existing
  timing/flakiness issue outside Phase 23E's changed files and was not hidden
  or changed.
* Manifest audit above was performed on the built release APK/merged manifest.

**NOT tested in this task:**

* No phone or emulator install, launch, UI, or instrumentation test execution
  (`adb`/`fastboot` were not used; the new tests are compile-only).
* No production-signed APK was built (production credentials were not
  available; only the refusal path was tested).
* No OUNPU build (private `OpenUnifiedNPU` repository dependency); the script's
  OUNPU output/checksum/certificate path was updated and reviewed only.
* No upgrade/install migration test (including the uninstall-data-loss note
  above), no backup/restore test, and no activity-recreation, process-death or
  low-memory device test.
