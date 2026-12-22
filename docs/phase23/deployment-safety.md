# Deployment safety (Phase 23C)

This document describes the host-side checks that guard the alioth
(POCO F3) RAM-only deployment path. They reduce the chance of booting the
wrong image or touching the wrong device, but they are **not** a signature
scheme and do not prove that hardware will boot safely. No thermal limit,
watchdog default or failsafe default was changed by Phase 23C.

Summary of the checks:

| Check | Primary location | Mocked test coverage |
|---|---|---|
| Explicit serial selection | `tools/device_guard.py` | `tests/deploy/run.sh` |
| Android/fastboot identity | `tools/device_guard.py`, `tools/alioth-run.sh` | `tests/deploy/run.sh` |
| `ANDROID!` boot magic | `tools/alioth-run.sh`, `tools/alioth-bootimg.sh` | `tests/deploy/run.sh` |
| Image manifest sha256/platform | `kernel/mkimage.sh`, `tools/alioth-bootimg.sh`, `tools/alioth-run.sh` | `tests/deploy/run.sh` |
| Embedded variant marker | `kernel/src/lib.rs`, `tools/alioth-bootimg.sh`, `tools/alioth-run.sh` | manifest refusal only |
| USB serial port selection | `tools/alioth-run.sh` | happy-path fake port |
| Destructive-command guard | `tools/verify.sh` | verify stage (self-scan) |
| Mocked deployment tests | `tests/deploy/run.sh`, `tools/verify.sh` | run by verify stage |

## 1. Explicit serial selection

**What it prevents.** A tool silently picking the first/only phone, or a
hard-coded phone serial in the repository, and sending a command to a
different phone.

**Where it lives.** `tools/device_guard.py` (`resolve_serial`,
`enumerate_devices`) and its callers: `tools/alioth-run.sh`,
`tools/bench-harness.sh`, `tools/bench-android.sh`, `tools/alioth-dump.py`.
The serial comes only from `--serial` or `ANDROID_SERIAL`. If neither is set:

* zero visible devices: refuse and show how to pass a serial;
* exactly one visible device: still refuse and show its serial and how to
  pass it (never auto-pick);
* more than one visible device: list them and refuse to guess.

`tools/alioth-run.sh` also checks that the resolved serial is non-empty.

**How it is tested.** `tests/deploy/run.sh` uses fake `adb` and `fastboot`
scripts in a temporary directory placed first on `PATH`; before any test it
asserts `command -v adb` and `command -v fastboot` resolve to that directory
and aborts otherwise. Cases cover no serial/no device, one visible device
without a serial, two visible devices, and `tools/alioth-dump.py` with no
serial.

**What it cannot detect.** A wrong serial explicitly passed by the user or
inherited from `ANDROID_SERIAL` is accepted if `adb`/`fastboot` accept it;
the serial format is not validated. If that other device also reports the
alioth identity strings (see below), the selection check cannot tell it
apart.

## 2. Device identity

**What it prevents.** Booting or installing onto a non-alioth phone, or onto
a device reached in an unexpected state.

**Where it lives.** `tools/device_guard.py`:

* `verify_android_device`: `adb -s <serial> shell getprop ro.product.device`
  must be `alioth` or the documented `aliothin` alias (Mi 11X India, same
  alioth board per `docs/hardware/alioth-capability-matrix.md`).
* `verify_fastboot_product`: `fastboot -s <serial> getvar product` must
  report `alioth`.

`tools/alioth-run.sh` calls the Android check before `adb reboot bootloader`
and the fastboot check before any boot, and checks the fastboot product
again immediately before `fastboot boot`. `tools/bench-android.sh` and
`tools/bench-harness.sh` call the Android identity check before their
device work. Mismatches or unreadable values refuse with recovery guidance.

**How it is tested.** `tests/deploy/run.sh` has fake Android and fastboot
devices with wrong product strings (`beryllium`) and asserts refusal.

**What it cannot detect.** A different SM8250 phone whose Android property
or bootloader `product` string is `alioth`/`aliothin` (for example a spoofed
ROM or a renamed/modified bootloader) is accepted. These are plain string
checks, not hardware attestation. They do not verify the unit is unlocked,
the active slot, battery charge, the panel/touch variant, or that the serial
belongs to the phone the user thinks it does.

## 3. Boot image magic

**What it prevents.** Passing a random file, kernel `Image` or QEMU artifact
to `fastboot boot`, which might make the host fastboot tool synthesise a
different boot image or send garbage to ABL.

**Where it lives.**

* `tools/alioth-run.sh` rejects any image whose first 8 bytes are not
  `ANDROID!` before it talks to the device.
* `tools/alioth-bootimg.sh` checks that the kernel input has the arm64
  `Image` header magic `ARM\x64` at offset `0x38`, checks the produced boot
  image starts with `ANDROID!`, and checks its header v1 geometry
  (`page=2048`, `base=0x10000000`, `kernel_addr=0x10008000`).

**How it is tested.** `tests/deploy/run.sh` supplies a file with a valid
manifest but no `ANDROID!` magic and asserts refusal.

**What it cannot detect.** `ANDROID!` only identifies the container format.
It does not prove the kernel, DTB, ramdisk, cmdline or geometry inside are
correct or alioth-compatible. `tools/alioth-run.sh` does not re-verify the
boot header version/page size/base or the appended DTB; those are checked
only by the builder. A valid `ANDROID!` file can still contain a wrong DTB
or a kernel that fails/hangs on the phone.

## 4. Manifest sha256 and platform

**What it prevents.** Booting the QEMU `qemu-virt` kernel or a stale/
mismatched kernel image on the phone, and mixing an image with another
build's manifest during concurrent builds.

**Where it lives.**

* `kernel/mkimage.sh` holds a build lock and writes a per-variant
  `bmllm-kernel-<variant>.img` plus `<image>.manifest.json` containing
  `platform` (`alioth` or `qemu-virt`), git commit/dirty, cargo features,
  cmdline, image sha256 and build time. A QEMU build and an alioth build
  cannot overwrite each other's output.
* `tools/alioth-bootimg.sh` refuses to package a kernel whose manifest is
  missing, whose `platform` is not `alioth`, or whose `image_sha256` does
  not match the exact kernel file. It then writes the boot image manifest
  next to the output (`platform: alioth`, git commit/dirty, cargo features,
  cmdline, DTB sha256, image sha256, build time, kernel image/manifest
  sha256).
* `tools/alioth-run.sh` requires `<IMG>.manifest.json` by default, checks
  that its `image_sha256` matches the file and that its `platform` is
  `alioth`, and rejects a `qemu-virt` manifest. The explicit
  `--allow-unmanifested-image` opt-in prints a warning, still checks boot
  magic and embedded variant markers, and is intended only for old images.

**How it is tested.** `tests/deploy/run.sh` generates tiny fake boot images
with manifests and asserts refusal for: missing manifest, manifest sha256
mismatch, and a `qemu-virt` manifest.

**What it cannot detect.** The manifest is unsigned metadata, not a
certificate. Anyone can rewrite a manifest to match a modified image and
set `"platform": "alioth"`. A forged manifest on an `ANDROID!` image without
an embedded QEMU marker passes the run-side check. A wrong DTB inside a
valid manifest-backed image is also undetectable at boot: the manifest only
records the DTB hash of whatever was packaged, and `tools/alioth-run.sh`
does not compare it to the phone's live DTB. The `--allow-unmanifested-image`
path deliberately skips the sha/platform metadata checks and relies only on
magic and visible marker strings.

## 5. Embedded variant marker

**What it prevents.** A QEMU kernel carrying an alioth-looking or missing
manifest from being packaged or booted, using a cheap string embedded in
the raw kernel `Image`.

**Where it lives.** `kernel/src/lib.rs` embeds either
`BMLLM_VARIANT:alioth` or `BMLLM_VARIANT:qemu-virt` depending on the build
feature. `tools/alioth-bootimg.sh` rejects the QEMU marker, requires the
alioth marker, and also requires alioth platform code
(`BMLLM: cpufreq summary`). `tools/alioth-run.sh` scans the raw boot image
and, when the header allows, the decompressed gzip kernel for the markers;
the manifest path rejects a QEMU marker that contradicts an alioth manifest,
and the `--allow-unmanifested-image` path requires an alioth marker or
alioth platform string and rejects the QEMU marker.

**How it is tested.** `tests/deploy/run.sh` covers the adjacent
`qemu-virt` manifest refusal. There is no dedicated mocked test of an
embedded marker-only image; the packaging checks are also exercised when
`tools/alioth-bootimg.sh` builds an image.

**What it cannot detect.** Marker strings are not cryptographic proof. A
kernel built for the wrong alioth configuration (features, cmdline, DTB) or
a non-QEMU kernel with copied marker strings still passes. Markers can be
absent from compressed payloads if decompression does not recognise the
header, although the packaging path checks the raw kernel `Image` directly.

## 6. USB serial port selection

**What it prevents.** Picking an arbitrary `/dev/tty.usbmodem*` when several
serial devices are attached, and talking to the wrong USB serial console.

**Where it lives.** `tools/alioth-run.sh`: `--port` or `ALIOTH_PORT` selects
the console explicitly; otherwise it uses `ALIOTH_PORT_GLOB` (default
`/dev/tty.usbmodem*`). If the glob matches more than one port and no
explicit port was given, it refuses before any reboot or boot; a single
match is used and printed. `ALIOTH_PORT_GLOB` is the injection hook used by
tests.

**How it is tested.** `tests/deploy/run.sh` creates a fake pty serial port as
a symlink under a temporary directory and points `ALIOTH_PORT_GLOB` at it,
so the happy path exercises port discovery, capture timeout and the serial
`reboot` write without touching a real device. The
`ALIOTH_RUN_PORT_WAIT_S` and `ALIOTH_RUN_CAPTURE_S` knobs keep waits short.
The multiple-port refusal is implemented but is not currently covered by a
dedicated mocked case.

**What it cannot detect.** The port is not tied cryptographically or by
serial number to the phone: an explicit `--port` (or a single glob match)
can still be another CDC-ACM device. The default glob targets macOS
`/dev/tty.usbmodem*`; Linux's `/dev/ttyACM*` must be selected explicitly or
via `ALIOTH_PORT_GLOB`. Ambiguity is only refused when the glob matches more
than one path.

## 7. Destructive-command guard

**What it prevents.** A script in the repository from containing a
persistent device/storage write command: fastboot flash/erase/format/update/
oem/active-slot changes, `dd` to a block device, `adb shell ... dd`, `mkfs`
or wipe commands.

**Where it lives.** `tools/verify.sh`, function `tools_safety_guard`, run as
the `tools safety guard` stage. It scans repository `.sh`/`.py` files and
`kernel/`/`platform/` `.rs` files (with comment-only lines ignored and
`tools/verify.sh` itself skipped) using regexes for the forbidden patterns.
RAM-only `fastboot boot` remains permitted. `tools/alioth-bootimg.sh`
separately refuses device/storage-related arguments at runtime.

**How it is tested.** The guard is itself a verification stage in
`tools/verify.sh` and reports the number of scanned files and any offending
`file:line`. It is not a compiler or sandbox.

**What it cannot detect.** Obfuscated, split-line, base64/eval, generated or
compiled code; writes performed by a different executable/library (for
example a Python fastboot implementation, `sgdisk`, vendor tool, or manual
commands typed by the user); comments documenting banned commands; and
device changes made outside these repository scripts. It is a guard against
accidental commands committed to tooling, not a hardware write blocker.

## 8. Mocked deployment tests

**What it prevents.** Regressions in the refusal paths and the happy-path
`fastboot -s <serial> boot <img>` invocation, and accidental use of a real
phone during tests.

**Where it lives.** `tests/deploy/run.sh`, wired into `tools/verify.sh` as
the `deployment safety mocks` stage next to the safety guard. The test
writes fake `adb` and `fastboot` executables to a temporary bin directory,
puts it first on `PATH`, verifies `command -v` resolves to those fakes
before running anything, logs every argv to files, controls device state
with environment variables, and uses a temporary fake serial port through
`ALIOTH_PORT_GLOB`. It runs in about two seconds.

Covered cases: no serial/no device; one visible device without serial; two
visible devices; wrong Android product; wrong fastboot product; missing
manifest; manifest sha mismatch; qemu-virt manifest; missing `ANDROID!`
magic; `alioth-dump.py` missing serial; happy path returns to Android;
`fastboot -s FAKE boot <img>` called exactly once; and recorded argv contains
no destructive fastboot subcommand or `dd`.

**What it cannot detect.** Real `adb`/`fastboot`/ABL/tty behaviour, real
USB enumeration, hardware boot success, actual image validity, identity
spoofing, or whether some other script/user runs a real tool. Mocks encode
only the subset of command-line behaviour the tools rely on. The tests do
not cover multiple serial-port ambiguity, embedded-marker-only images or
`--allow-unmanifested-image` accept/reject paths.

## Cross-cutting limits

Even with every check passing, none of these mechanisms can detect:

* a **forged manifest** (unsigned JSON with a matching sha256) or a
  deliberately copied variant marker;
* a **different SM8250 phone that reports `alioth`/`aliothin`** in Android
  and/or fastboot;
* a **wrong DTB inside a valid manifest-backed image**, or a DTB whose IDs
  were not checked because `fdtget` was unavailable during packaging;
* a kernel built with the alioth feature but containing unchanged/wrong
  thermal, memory, watchdog or driver behaviour;
* manifest freshness or whether the recorded git commit/dirty flag matches
  the current checkout (the manifest is informational/provenance, not
  enforced at boot);
* anything done manually outside these scripts, including destructive
  fastboot commands.

The safety boundary remains: RAM-only `fastboot boot`, explicit `--serial`
or `ANDROID_SERIAL`, a manifest-backed alioth image, and a Power-button
hold (or failsafe bootargs) for recovery. See `docs/deployment.md` and
`docs/RECOVERY.md`.
