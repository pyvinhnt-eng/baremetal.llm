#!/usr/bin/env bash
# Local release gate (the full internal gate): everything tools/verify.sh
# --strict checks, the Phase 23 privacy, licence and advisory checks, plus the
# OpenUnifiedNPU integrations that default builds leave out on purpose
# (C21-1..3). OpenUnifiedNPU is a private repository, which the GitHub job
# token of this repository cannot read, so this gate runs locally and hosted
# CI does not cover it. No device is used: a PASS is never a hardware result.
#
# usage: tools/release-gate.sh [--fast]
#   --fast  skip verify.sh --strict (for work on the integrations only;
#           the summary then says INCOMPLETE and the exit status is 3)
set -uo pipefail
cd "$(dirname "$0")/.."
fast=0
case "${1:-}" in
  "") ;;
  --fast) fast=1 ;;
  *) echo "usage: tools/release-gate.sh [--fast]" >&2; exit 2 ;;
esac
logs="$PWD/target/release-gate"
mkdir -p "$logs"
rc=0
names=(); results=()
record() { names+=("$1"); results+=("$2"); echo "$2  $1"; [ "$2" = FAIL ] && rc=1; return 0; }
stage() { # name log-name command...
  local name="$1" log="$logs/$2.log"; shift 2
  if "$@" >"$log" 2>&1; then record "$name" PASS
  else record "$name" FAIL; echo "      log: $log"; tail -n 5 "$log" | sed 's/^/      /'; fi
}

pins="$(grep -hoE 'rev = "[0-9a-f]{40}"' integrations/*/Cargo.toml | sort -u)"
one_pin() { echo "$pins"; [ "$(printf '%s\n' "$pins" | grep -c .)" -eq 1 ]; }
clean_tree() { git status --porcelain; [ -z "$(git status --porcelain)" ]; }

echo "commit: $(git rev-parse HEAD)"
echo "OpenUnifiedNPU pin: ${pins:-none}"
stage "clean work tree" tree clean_tree
stage "one OpenUnifiedNPU revision in all integrations" pin one_pin

# Phase 23 release checks (also in tools/verify-public.sh): no personal data or
# secrets in the tree, licence/source policy, known advisories.
stage "privacy and secret scan" scan tools/security/scan-repo.sh
deny_all() { cargo deny check && cargo deny --manifest-path platform/android/Cargo.toml check; }
stage "cargo deny (root, platform/android)" deny deny_all
audit_all() { cargo audit && cargo audit --file platform/android/Cargo.lock; }
stage "cargo audit (root, platform/android)" audit audit_all

# Alone: verify.sh runs QEMU stages with time limits.
if [ "$fast" -eq 0 ]; then stage "verify.sh --strict" verify tools/verify.sh --strict; fi
# These two build in separate target directories and can share the CPU.
tools/qemu-ounpu.sh >"$logs/qemu-ounpu.log" 2>&1 &
qemu_pid=$!
stage "OUNPU integration tests" integrations tools/ci/integrations.sh
stage "OUNPU kernel inference in QEMU (qemu-ounpu.log)" qemu-ounpu-wait wait "$qemu_pid"

if [ -n "${ANDROID_NDK_HOME:-}" ] && [ -d "$ANDROID_NDK_HOME" ]; then
  jni() { # crate dir, expected library
    (cd "$1" && cargo ndk -t arm64-v8a build --release) || return 1
    tools/android-jni-symbols.sh "$2"
  }
  stage "standard JNI library and symbols" jni-std jni platform/android platform/android/target/aarch64-linux-android/release/libbmllm_android.so
  stage "OUNPU JNI library and symbols" jni-ounpu jni integrations/ounpu-android/jni integrations/ounpu-android/target/aarch64-linux-android/release/libbmllm_android_ounpu.so
else
  record "JNI libraries and symbols (ANDROID_NDK_HOME not set)" FAIL
fi

echo
echo "device tests: NOT TESTED by this gate"
if [ "$rc" -ne 0 ]; then echo "release gate: FAIL"; exit 1; fi
if [ "$fast" -eq 1 ]; then echo "release gate: INCOMPLETE (verify.sh --strict skipped)"; exit 3; fi
echo "release gate: PASS"
