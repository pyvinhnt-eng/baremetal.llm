#!/usr/bin/env bash
# Tests for tools/release/notices.sh: generated notices must include the
# actual licence texts for MIT and Unicode-3.0 crates, not only SPDX ids.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RELEASE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
NOTICES="$RELEASE_DIR/notices.sh"

TMPBASE="${TMPDIR:-/tmp}"
TMPBASE="${TMPBASE%/}"
TMP="$(mktemp -d "$TMPBASE/test-notices.XXXXXX")"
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

OUT="$TMP/THIRD-PARTY-NOTICES.txt"
if ! "$NOTICES" "$OUT" > "$TMP/notices.log" 2>&1; then
    cat "$TMP/notices.log" >&2
    fail "notices.sh exited non-zero"
fi

grep -q "Permission is hereby granted" "$OUT" \
    || fail "MIT licence permission text missing from THIRD-PARTY-NOTICES.txt"
pass "MIT permission text present"

grep -q "UNICODE LICENSE" "$OUT" \
    || fail "Unicode-3.0 licence text missing from THIRD-PARTY-NOTICES.txt"
pass "Unicode-3.0 licence text present"

grep -q "Third-party crate licence texts" "$OUT" \
    || fail "crate licence text section missing"
pass "crate licence text section present"

grep -q "Applies to:" "$OUT" \
    || fail "deduplicated licence text crate list missing"
pass "licence texts list the crates they cover"

echo "All $PASS_COUNT tests passed."
