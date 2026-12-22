#!/usr/bin/env bash
# Tests for tools/release/source-archive.sh and check-source-tarball.py.
# Builds a tiny temporary git repository with fake content.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RELEASE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
ARCHIVE="$RELEASE_DIR/source-archive.sh"
CHECK="$RELEASE_DIR/check-source-tarball.py"

TMPBASE="${TMPDIR:-/tmp}"
TMPBASE="${TMPBASE%/}"
TMP="$(mktemp -d "$TMPBASE/test-stage-source.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT HUP INT TERM

FAKE_NAME="Test"
FAKE_EMAIL="test@example.invalid"

PASS_COUNT=0
pass() {
    echo "PASS: $1"
    PASS_COUNT=$((PASS_COUNT + 1))
}
fail() {
    echo "FAIL: $1" >&2
    exit 1
}

REPO="$TMP/repo"
mkdir -p "$REPO/docs" "$REPO/crates/secret/src" "$REPO/tools/release" "$REPO/nested"
git init -q "$REPO"

cat > "$REPO/tools/release/public-manifest.toml" <<'EOF'
version = 1
[options]
include_ounpu_integrations = true

[[exclude]]
pattern = "docs/HANDOFF.md"
reason = "owner notes"

[[exclude]]
pattern = "crates/secret/**"
reason = "held back"

[[exclude]]
pattern = "*.local.*"
reason = "machine local"
EOF

echo "readme" > "$REPO/README.md"
mkdir -p "$REPO/src"
echo "fn main() {}" > "$REPO/src/main.rs"
echo "secret" > "$REPO/docs/HANDOFF.md"
echo "gpl" > "$REPO/crates/secret/src/lib.rs"
echo "local root" > "$REPO/local.toml.local.bak"
echo "local nested" > "$REPO/nested/thing.local.cfg"

git -C "$REPO" add -A
git -C "$REPO" -c user.name="$FAKE_NAME" -c user.email="$FAKE_EMAIL" \
    commit -q -m "fixture"
SHA="$(git -C "$REPO" rev-parse HEAD)"

"$ARCHIVE" --root "$REPO" --commit "$SHA" --version 9.9.9 --out "$TMP/source.tar.gz"

LIST="$TMP/source.list"
tar -tzf "$TMP/source.tar.gz" > "$LIST"
PREFIX="baremetal.llm-9.9.9/"
grep -qx "${PREFIX}README.md" "$LIST" || fail "included file missing from source tarball"
grep -qx "${PREFIX}src/main.rs" "$LIST" || fail "nested included file missing"
if grep -q 'HANDOFF.md' "$LIST"; then fail "excluded file docs/HANDOFF.md is in source tarball"; fi
if grep -q 'crates/secret' "$LIST"; then fail "excluded directory crates/secret/ is in source tarball"; fi
if grep -q 'local\.' "$LIST"; then fail "excluded *.local.* path is in source tarball"; fi
pass "source tarball omits every manifest-excluded path"

if python3 "$CHECK" "$TMP/source.tar.gz" \
        --manifest "$REPO/tools/release/public-manifest.toml" --prefix "baremetal.llm-9.9.9" \
        > "$TMP/check-good.log" 2>&1; then
    pass "check-source-tarball accepts clean tarball"
else
    cat "$TMP/check-good.log" >&2
    fail "check-source-tarball rejected clean tarball"
fi

# Positive control: a tarball containing an excluded path must be rejected.
mkdir -p "$TMP/bad/${PREFIX}crates/secret/src"
cp "$REPO/crates/secret/src/lib.rs" "$TMP/bad/${PREFIX}crates/secret/src/lib.rs"
tar -czf "$TMP/bad.tar.gz" -C "$TMP/bad" "baremetal.llm-9.9.9"
set +e
python3 "$CHECK" "$TMP/bad.tar.gz" \
    --manifest "$REPO/tools/release/public-manifest.toml" --prefix "baremetal.llm-9.9.9" \
    > "$TMP/check-bad.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "check-source-tarball accepted excluded path"
grep -q 'crates/secret/src/lib.rs' "$TMP/check-bad.log" \
    || fail "check-source-tarball did not name the excluded path"
pass "check-source-tarball rejects excluded path"

echo "All $PASS_COUNT tests passed."
