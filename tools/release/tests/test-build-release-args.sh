#!/usr/bin/env bash
# Tests for apps/android/build-release.sh argument handling only.
# Never invokes Gradle or touches signing keys.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
BUILD_RELEASE="$ROOT/apps/android/build-release.sh"

TMPBASE="${TMPDIR:-/tmp}"
TMPBASE="${TMPBASE%/}"
TMP="$(mktemp -d "$TMPBASE/test-build-release-args.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT HUP INT TERM

PASS_COUNT=0
pass() {
    echo "PASS: $1"
    PASS_COUNT=$((PASS_COUNT + 1))
}
fail() {
    echo "FAIL: $1" >&2
    exit 1
}

run_check_ok() {
    local name="$1"
    shift
    if ! bash "$BUILD_RELEASE" --check-args-only "$@" >"$TMP/out" 2>"$TMP/err"; then
        cat "$TMP/err" >&2
        fail "$name: expected --check-args-only to succeed"
    fi
    pass "$name"
}

run_check_rejected() {
    local name="$1"
    local pattern="$2"
    shift 2
    if bash "$BUILD_RELEASE" --check-args-only "$@" >"$TMP/out" 2>"$TMP/err"; then
        fail "$name: expected refusal"
    fi
    grep -qF "$pattern" "$TMP/err" \
        || { cat "$TMP/err" >&2; fail "$name: refusal message missing '$pattern'"; }
    pass "$name"
}

run_check_ok "plain --check-args-only"
run_check_ok "benign flags and Gradle arguments" --dev --ounpu --info -Pfoo=bar
run_check_ok "benign split -P property" -P foo=bar
for a in "--init-script x.gradle" "-I x.gradle" "--init-script=x.gradle" "-b other.gradle" \
         "--build-file=other.gradle" "-c other.settings.gradle" "--project-dir other" \
         "-p other" "--include-build other" "-Dorg.gradle.jvmargs=x" "--system-prop=a=b"; do
    # shellcheck disable=SC2086
    run_check_rejected "Lh-5 refuses $a" "can change build logic" $a
done

run_check_rejected "reject -Pbmllm.signing.mode=dev" "bmllm.signing.mode" \
    -Pbmllm.signing.mode=dev
run_check_rejected "reject -Pbmllm.signing.mode without value" "bmllm.signing.mode" \
    -Pbmllm.signing.mode
run_check_rejected "reject split -P bmllm.signing.mode=dev" "bmllm.signing.mode" \
    -P bmllm.signing.mode=dev
run_check_rejected "reject --project-prop=bmllm.signing.mode=dev" "bmllm.signing.mode" \
    --project-prop=bmllm.signing.mode=dev
run_check_rejected "reject split --project-prop bmllm.signing.mode=dev" "bmllm.signing.mode" \
    --project-prop bmllm.signing.mode=dev
run_check_rejected "reject -Pandroid.injected.signing.store.file" "signing" \
    -Pandroid.injected.signing.store.file=/nonexistent
run_check_rejected "reject -Pandroid.injected.signing.key.alias" "signing" \
    -Pandroid.injected.signing.key.alias=dev
run_check_rejected "reject split -P android.injected.signing.store.password" "signing" \
    -P android.injected.signing.store.password=secret
run_check_rejected "reject --project-prop=android.injected.signing.store.file" "signing" \
    --project-prop=android.injected.signing.store.file=/nonexistent

# Lc-4: xtrace must be disabled before any credential values are touched.
FAKE_STORE_FILE="MARKER_STORE_FILE_5a8f"
FAKE_STORE_PASS="MARKER_STORE_PASS_9f3c1a"
FAKE_KEY_ALIAS="MARKER_KEY_ALIAS_2d7e"
FAKE_KEY_PASS="MARKER_KEY_PASS_7b2e4d"

assert_no_secret_markers() {
    local label="$1"
    local errfile="$2"
    local outfile="$3"
    local marker
    for marker in "$FAKE_STORE_FILE" "$FAKE_STORE_PASS" "$FAKE_KEY_ALIAS" "$FAKE_KEY_PASS"; do
        if grep -qF "$marker" "$errfile" "$outfile"; then
            fail "$label: leaked secret marker into output"
        fi
    done
}

xtrace_check() {
    local label="$1"
    local errfile="$TMP/xtrace-$label.err"
    local outfile="$TMP/xtrace-$label.out"
    if ! env BMLLM_RELEASE_STORE_FILE="$FAKE_STORE_FILE" \
        BMLLM_RELEASE_STORE_PASSWORD="$FAKE_STORE_PASS" \
        BMLLM_RELEASE_KEY_ALIAS="$FAKE_KEY_ALIAS" \
        BMLLM_RELEASE_KEY_PASSWORD="$FAKE_KEY_PASS" \
        bash -x "$BUILD_RELEASE" --check-args-only >"$outfile" 2>"$errfile"; then
        cat "$errfile" >&2
        fail "$label: --check-args-only failed under bash -x"
    fi
    grep -qF "tracing is disabled to protect signing secrets" "$errfile" \
        || { cat "$errfile" >&2; fail "$label: xtrace warning missing"; }
    assert_no_secret_markers "$label" "$errfile" "$outfile"
}
xtrace_check "bash-x"
pass "bash -x disables tracing and does not leak fake credential values"

# Exercise validate_production_credentials under xtrace with a partial
# production environment; it must refuse and leak none of the marker values.
ERR="$TMP/xtrace-partial.err"
OUT="$TMP/xtrace-partial.out"
if env BMLLM_RELEASE_STORE_FILE="$FAKE_STORE_FILE" \
    BMLLM_RELEASE_STORE_PASSWORD="$FAKE_STORE_PASS" \
    bash -x "$BUILD_RELEASE" >"$OUT" 2>"$ERR"; then
    fail "partial production credentials under bash -x unexpectedly succeeded"
fi
grep -qF "tracing is disabled to protect signing secrets" "$ERR" \
    || { cat "$ERR" >&2; fail "partial production run: xtrace warning missing"; }
grep -qF "missing: BMLLM_RELEASE_KEY_ALIAS" "$ERR" \
    || { cat "$ERR" >&2; fail "partial production run: expected missing-alias refusal"; }
assert_no_secret_markers "partial-production" "$ERR" "$OUT"
pass "validate_production_credentials under bash -x does not leak secret values"

ERR="$TMP/shellopts.err"
OUT="$TMP/shellopts.out"
if ! env SHELLOPTS=xtrace \
    BMLLM_RELEASE_STORE_FILE="$FAKE_STORE_FILE" \
    BMLLM_RELEASE_STORE_PASSWORD="$FAKE_STORE_PASS" \
    BMLLM_RELEASE_KEY_ALIAS="$FAKE_KEY_ALIAS" \
    BMLLM_RELEASE_KEY_PASSWORD="$FAKE_KEY_PASS" \
    bash "$BUILD_RELEASE" --check-args-only >"$OUT" 2>"$ERR"; then
    cat "$ERR" >&2
    fail "inherited SHELLOPTS=xtrace: --check-args-only failed"
fi
grep -qF "tracing is disabled to protect signing secrets" "$ERR" \
    || { cat "$ERR" >&2; fail "inherited SHELLOPTS=xtrace: xtrace warning missing"; }
assert_no_secret_markers "shellopts" "$ERR" "$OUT"
pass "inherited SHELLOPTS=xtrace disables tracing and does not leak"

echo "All $PASS_COUNT tests passed."
