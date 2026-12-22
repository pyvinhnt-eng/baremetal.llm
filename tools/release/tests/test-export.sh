#!/usr/bin/env bash
# Tests for the public export tooling. Builds a tiny temporary git repository;
# all fixtures and identities are fake.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RELEASE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
EXPORT="$RELEASE_DIR/export-public.sh"
INIT="$RELEASE_DIR/init-public-repo.sh"

TMPBASE="${TMPDIR:-/tmp}"
TMPBASE="${TMPBASE%/}"
TMP="$(mktemp -d "$TMPBASE/test-export.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT HUP INT TERM

FAKE_NAME="Test"
FAKE_LOCAL="test"
FAKE_DOMAIN="example.invalid"
FAKE_EMAIL="${FAKE_LOCAL}@${FAKE_DOMAIN}"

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
MANIFEST="$TMP/manifest.toml"
mkdir -p "$REPO/docs" "$REPO/tools"
git init -q "$REPO"

cat > "$MANIFEST" <<'EOF'
version = 1
[options]
include_ounpu_integrations = true

[[exclude]]
pattern = "docs/HANDOFF.md"
reason = "owner-specific handoff notes"

[[forbidden]]
pattern = ".env"
reason = "environment file"
EOF

cat > "$REPO/README.md" <<'EOF'
# Tiny test repo
EOF
echo "internal handoff" > "$REPO/docs/HANDOFF.md"
printf '#!/bin/sh\necho ok\n' > "$REPO/tools/run.sh"
chmod +x "$REPO/tools/run.sh"
ln -s ../outside.txt "$REPO/escape"

git -C "$REPO" add -A
git -C "$REPO" -c user.name="$FAKE_NAME" -c user.email="$FAKE_EMAIL" \
    commit -q -m "fixture with escaping symlink"

# 1. Escaping symlink is rejected and reports its path.
set +e
(cd "$REPO" && "$EXPORT" --commit HEAD --out "$TMP/out-escape" --manifest "$MANIFEST") \
    > "$TMP/escape.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "escaping symlink export unexpectedly succeeded"
grep -q 'escape' "$TMP/escape.log" || fail "escaping symlink path not reported"
[ ! -e "$TMP/out-escape" ] || fail "failed export created an output tree"
pass "escaping symlink rejected with path"

# Replace the escaping symlink with an inside symlink.
rm "$REPO/escape"
ln -s tools/run.sh "$REPO/link"
git -C "$REPO" add -A
git -C "$REPO" -c user.name="$FAKE_NAME" -c user.email="$FAKE_EMAIL" \
    commit -q -m "fixture with safe symlink"
GOOD_SHA="$(git -C "$REPO" rev-parse HEAD)"

# 2. Real export: exclusion, exec bit, inside symlink.
(cd "$REPO" && "$EXPORT" --commit "$GOOD_SHA" --out "$TMP/out1" --manifest "$MANIFEST") \
    > "$TMP/export1.log"
[ ! -e "$TMP/out1/docs/HANDOFF.md" ] || fail "excluded file was exported"
if grep -q 'docs/HANDOFF.md' "$TMP/out1/EXPORT-MANIFEST.txt"; then
    fail "excluded file appears in EXPORT-MANIFEST.txt"
fi
[ -x "$TMP/out1/tools/run.sh" ] || fail "executable bit was not preserved"
[ ! -e "$TMP/out1/escape" ] || fail "escaping symlink leaked into export"
[ -L "$TMP/out1/link" ] || fail "inside symlink was not preserved as a symlink"
[ "$(readlink "$TMP/out1/link")" = "tools/run.sh" ] || fail "inside symlink target changed"
grep -Eq '^[0-9a-f]{64}  100755  tools/run\.sh$' "$TMP/out1/EXPORT-MANIFEST.txt" \
    || fail "manifest is missing executable entry"
grep -Eq '^[0-9a-f]{64}  120000  link$' "$TMP/out1/EXPORT-MANIFEST.txt" \
    || fail "manifest is missing symlink entry"
pass "exclusion applied"

# 3. Dry run reports counts/reasons and creates no tree.
(cd "$REPO" && "$EXPORT" --commit "$GOOD_SHA" --out "$TMP/dry-out" \
    --manifest "$MANIFEST" --dry-run) > "$TMP/dry.log"
[ ! -e "$TMP/dry-out" ] || fail "dry run created the output tree"
grep -q '^included_files: 3$' "$TMP/dry.log" || fail "dry run included count wrong"
grep -q '^excluded_files: 1$' "$TMP/dry.log" || fail "dry run excluded count wrong"
grep -q '^included_bytes: ' "$TMP/dry.log" || fail "dry run missing total bytes"
grep -q 'docs/HANDOFF.md: owner-specific handoff notes' "$TMP/dry.log" \
    || fail "dry run does not list excluded file with reason"
pass "dry-run creates no tree"

# 4. Determinism: two exports give byte-identical manifests and source files.
(cd "$REPO" && "$EXPORT" --commit "$GOOD_SHA" --out "$TMP/out2" --manifest "$MANIFEST") \
    > "$TMP/export2.log"
cmp -s "$TMP/out1/EXPORT-MANIFEST.txt" "$TMP/out2/EXPORT-MANIFEST.txt" \
    || fail "two exports produced different EXPORT-MANIFEST.txt"
cmp -s "$TMP/out1/EXPORT-SOURCE.txt" "$TMP/out2/EXPORT-SOURCE.txt" \
    || fail "two exports produced different EXPORT-SOURCE.txt"
pass "deterministic export manifests"

# 5. Dirty worktree refuses HEAD, but not an explicitly different commit.
echo "dirty" >> "$REPO/README.md"
set +e
(cd "$REPO" && "$EXPORT" --commit HEAD --out "$TMP/out-dirty" --manifest "$MANIFEST") \
    > "$TMP/dirty.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "dirty worktree HEAD export was not refused"
[ ! -e "$TMP/out-dirty" ] || fail "dirty refusal created an output tree"
git -C "$REPO" checkout -- README.md
pass "dirty worktree refuses HEAD"

# 6. A forbidden path at the commit fails the export.
echo "TOKEN=1" > "$REPO/.env"
git -C "$REPO" add -A
git -C "$REPO" -c user.name="$FAKE_NAME" -c user.email="$FAKE_EMAIL" \
    commit -q -m "fixture with forbidden file"
set +e
(cd "$REPO" && "$EXPORT" --commit HEAD --out "$TMP/out-forbidden" --manifest "$MANIFEST") \
    > "$TMP/forbidden.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "forbidden file export unexpectedly succeeded"
grep -q 'forbidden file at commit: .env' "$TMP/forbidden.log" \
    || fail "forbidden file was not reported"
pass "forbidden path rejected"

# Export the earlier safe commit while HEAD has moved on.
(cd "$REPO" && "$EXPORT" --commit "$GOOD_SHA" --out "$TMP/init-dir" --manifest "$MANIFEST") \
    > "$TMP/export-init.log"

# 7. init-public-repo blocks without an identity and stages the files.
set +e
BLOCKED_OUT="$(env -u PUBLIC_GIT_NAME -u PUBLIC_GIT_EMAIL "$INIT" "$TMP/init-dir" 2>&1)"
RC=$?
set -e
[ "$RC" -eq 2 ] || fail "init without identity exited $RC, expected 2"
[ "$BLOCKED_OUT" = "BLOCKED: public identity not configured" ] \
    || fail "unexpected blocked message: $BLOCKED_OUT"
if git -C "$TMP/init-dir" rev-parse --verify -q HEAD >/dev/null 2>&1; then
    fail "init created a commit without identity"
fi
git -C "$TMP/init-dir" status --porcelain | grep -q '^A  ' \
    || fail "init without identity did not stage files"
pass "init-public-repo BLOCKED without identity"

# 8. init-public-repo with a fake identity creates exactly one commit, no
#    local identity config, no remote, and the source commit date.
PUBLIC_GIT_NAME="$FAKE_NAME" PUBLIC_GIT_EMAIL="$FAKE_EMAIL" \
    "$INIT" "$TMP/init-dir" > "$TMP/init.log"
COUNT="$(git -C "$TMP/init-dir" rev-list --count HEAD)"
[ "$COUNT" = "1" ] || fail "expected exactly 1 commit, got $COUNT"
IDENT="$(git -C "$TMP/init-dir" log -1 --format='%an <%ae>')"
[ "$IDENT" = "$FAKE_NAME <$FAKE_EMAIL>" ] || fail "unexpected commit identity: $IDENT"
SRC_DATE="$(git -C "$REPO" show -s --format=%ct "$GOOD_SHA")"
PUB_DATE="$(git -C "$TMP/init-dir" log -1 --format=%ct)"
PUB_TZ="$(git -C "$TMP/init-dir" log -1 --format=%cI)"
case "$PUB_TZ" in *+00:00|*Z) ;; *) fail "public commit date is not UTC: $PUB_TZ" ;; esac
[ "$SRC_DATE" = "$PUB_DATE" ] || fail "commit date does not match source commit date"
if git -C "$TMP/init-dir" config --local --get user.name >/dev/null 2>&1; then
    fail "user.name was written to repository config"
fi
if git -C "$TMP/init-dir" config --local --get user.email >/dev/null 2>&1; then
    fail "user.email was written to repository config"
fi
[ -z "$(git -C "$TMP/init-dir" remote)" ] || fail "init-public-repo added a remote"
grep -q "$GOOD_SHA" <(git -C "$TMP/init-dir" log -1 --format=%B) \
    || fail "initial commit message does not record the source commit"
set +e
PUBLIC_GIT_NAME="$FAKE_NAME" PUBLIC_GIT_EMAIL="$FAKE_EMAIL" \
    "$INIT" "$TMP/init-dir" > "$TMP/init2.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "init-public-repo allowed a second commit"
COUNT="$(git -C "$TMP/init-dir" rev-list --count HEAD)"
[ "$COUNT" = "1" ] || fail "commit count changed to $COUNT"
pass "init-public-repo creates exactly one commit with fake identity"

# 9. Symlink containment must resolve directory components like the OS:
#    `d -> .` then `d/../outside` lexically looks like `outside` but actually
#    reaches the file one level above the export root.
printf 'outside export root\n' > "$TMP/outside"
SYMLINK_REPO="$TMP/repo-symlink-dot"
mkdir -p "$SYMLINK_REPO"
git init -q "$SYMLINK_REPO"
echo "tracked outside" > "$SYMLINK_REPO/outside"
ln -s . "$SYMLINK_REPO/d"
ln -s d/../outside "$SYMLINK_REPO/l"
git -C "$SYMLINK_REPO" add -A
git -C "$SYMLINK_REPO" -c user.name="$FAKE_NAME" -c user.email="$FAKE_EMAIL" \
    commit -q -m "fixture with directory symlink escape"
set +e
(cd "$SYMLINK_REPO" && "$EXPORT" --commit HEAD --out "$TMP/out-symlink-dot" --manifest "$MANIFEST") \
    > "$TMP/symlink-dot.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "d/../outside symlink export unexpectedly succeeded"
grep -q 'l -> d/../outside' "$TMP/symlink-dot.log" \
    || fail "escaping symlink path not reported"
[ ! -e "$TMP/out-symlink-dot" ] || fail "failed symlink export created an output tree"
pass "directory-component symlink escape rejected"

# 10. Two-hop chain through a directory symlink: a -> b -> dir/../outside.
CHAIN_REPO="$TMP/repo-symlink-chain"
mkdir -p "$CHAIN_REPO"
git init -q "$CHAIN_REPO"
echo "tracked outside" > "$CHAIN_REPO/outside"
ln -s . "$CHAIN_REPO/dir"
ln -s b "$CHAIN_REPO/a"
ln -s dir/../outside "$CHAIN_REPO/b"
git -C "$CHAIN_REPO" add -A
git -C "$CHAIN_REPO" -c user.name="$FAKE_NAME" -c user.email="$FAKE_EMAIL" \
    commit -q -m "fixture with two-hop symlink chain"
set +e
(cd "$CHAIN_REPO" && "$EXPORT" --commit HEAD --out "$TMP/out-symlink-chain" --manifest "$MANIFEST") \
    > "$TMP/symlink-chain.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "two-hop symlink chain export unexpectedly succeeded"
[ ! -e "$TMP/out-symlink-chain" ] || fail "failed chain export created an output tree"
pass "two-hop directory symlink chain rejected"

# 11. verify-export reports FAIL no-symlink-escapes on hand-made trees with
#     both escape shapes.
HAND="$TMP/hand-made-symlinks"
mkdir -p "$HAND"
echo "inside" > "$HAND/outside"
ln -s . "$HAND/d"
ln -s d/../outside "$HAND/l"
set +e
"$RELEASE_DIR/verify-export.sh" "$HAND" > "$TMP/verify-symlinks.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "verify unexpectedly succeeded on escaping symlink tree"
grep -q '^FAIL no-symlink-escapes$' "$TMP/verify-symlinks.log" \
    || fail "verify did not report FAIL no-symlink-escapes"
pass "verify rejects directory-component symlink escape"

HAND_CHAIN="$TMP/hand-made-symlink-chain"
mkdir -p "$HAND_CHAIN"
echo "inside" > "$HAND_CHAIN/outside"
ln -s . "$HAND_CHAIN/dir"
ln -s b "$HAND_CHAIN/a"
ln -s dir/../outside "$HAND_CHAIN/b"
set +e
"$RELEASE_DIR/verify-export.sh" "$HAND_CHAIN" > "$TMP/verify-symlink-chain.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "verify unexpectedly succeeded on chained symlink tree"
grep -q '^FAIL no-symlink-escapes$' "$TMP/verify-symlink-chain.log" \
    || fail "verify did not report FAIL no-symlink-escapes for chain"
pass "verify rejects two-hop symlink chain escape"

# 12. verify-export rejects an exported path matching an [[exclude]] rule,
#     even when the snapshot manifest lists it with a matching hash.
TRUSTED_MANIFEST="$RELEASE_DIR/public-manifest.toml"
VERIFY="$RELEASE_DIR/verify-export.sh"
(cd "$REPO" && "$EXPORT" --commit "$GOOD_SHA" --out "$TMP/verify-good" \
    --manifest "$TRUSTED_MANIFEST") > "$TMP/verify-good-export.log"

cp -R "$TMP/verify-good" "$TMP/verify-excluded"
python3 - "$TMP/verify-excluded" <<'PY'
import hashlib
import os
import sys

root = sys.argv[1]
rel = "docs/phase22/HANDOFF.md"
path = os.path.join(root, *rel.split("/"))
os.makedirs(os.path.dirname(path), exist_ok=True)
with open(path, "wb") as fh:
    fh.write(b"internal handoff\n")
os.chmod(path, 0o644)
digest = hashlib.sha256(open(path, "rb").read()).hexdigest()
manifest = os.path.join(root, "EXPORT-MANIFEST.txt")
with open(manifest, "r", encoding="utf-8") as fh:
    lines = fh.readlines()
lines.append("%s  100644  %s\n" % (digest, rel))
lines.sort(key=lambda line: line.split("  ", 2)[2].encode("utf-8"))
with open(manifest, "w", encoding="utf-8", newline="\n") as fh:
    fh.writelines(lines)
PY
set +e
"$VERIFY" "$TMP/verify-excluded" > "$TMP/verify-excluded.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "verify accepted an export containing an excluded path"
grep -q 'docs/phase22/HANDOFF.md' "$TMP/verify-excluded.log" \
    || fail "verify did not name the excluded path"
grep -q '^FAIL no-excluded-paths$' "$TMP/verify-excluded.log" \
    || fail "verify did not report FAIL no-excluded-paths"
pass "verify rejects exported path matching exclude rule"

# 13. verify-export rejects a tampered manifest_sha256 in EXPORT-SOURCE.txt.
cp -R "$TMP/verify-good" "$TMP/verify-bad-manifest-sha"
python3 - "$TMP/verify-bad-manifest-sha/EXPORT-SOURCE.txt" <<'PY'
import sys

path = sys.argv[1]
with open(path, "r", encoding="utf-8") as fh:
    lines = fh.readlines()
with open(path, "w", encoding="utf-8", newline="\n") as fh:
    for line in lines:
        if line.startswith("manifest_sha256="):
            line = "manifest_sha256=" + ("0" * 64) + "\n"
        fh.write(line)
PY
set +e
"$VERIFY" "$TMP/verify-bad-manifest-sha" > "$TMP/verify-bad-manifest-sha.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "verify accepted a tampered manifest_sha256"
grep -q 'manifest_sha256 mismatch' "$TMP/verify-bad-manifest-sha.log" \
    || fail "verify did not report manifest_sha256 mismatch"
grep -q '^FAIL export-source-manifest-sha256$' "$TMP/verify-bad-manifest-sha.log" \
    || fail "verify did not report FAIL export-source-manifest-sha256"
pass "verify rejects tampered manifest_sha256"

# 14. Verification uses trusted tooling: an export whose own allowlist allows
#     a planted fake secret, and whose own scan/doc-link scripts exit 0, still
#     fails the trusted scan.
cp -R "$TMP/verify-good" "$TMP/verify-own-allowlist"
mkdir -p "$TMP/verify-own-allowlist/tools/security" \
    "$TMP/verify-own-allowlist/tools/ci"
cat > "$TMP/verify-own-allowlist/leaked-notes.txt" <<'EOF'
storePassword = "fixture-fake-secret-value"
EOF
cat > "$TMP/verify-own-allowlist/tools/security/allowlist.txt" <<'EOF'
# Weakened allowlist shipped inside the export fixture.
store-password	leaked-notes.txt	planted fake secret allowed by export allowlist
EOF
cat > "$TMP/verify-own-allowlist/tools/security/scan-repo.sh" <<'EOF'
#!/usr/bin/env bash
exit 0
EOF
cat > "$TMP/verify-own-allowlist/tools/ci/check-doc-links.py" <<'EOF'
#!/usr/bin/env python3
import sys
print("check-doc-links: PASS")
sys.exit(0)
EOF
chmod 644 "$TMP/verify-own-allowlist/leaked-notes.txt" \
    "$TMP/verify-own-allowlist/tools/security/allowlist.txt" \
    "$TMP/verify-own-allowlist/tools/security/scan-repo.sh" \
    "$TMP/verify-own-allowlist/tools/ci/check-doc-links.py"
python3 - "$TMP/verify-own-allowlist" <<'PY'
import hashlib
import os
import sys

root = sys.argv[1]
added = [
    "leaked-notes.txt",
    "tools/security/allowlist.txt",
    "tools/security/scan-repo.sh",
    "tools/ci/check-doc-links.py",
]
manifest = os.path.join(root, "EXPORT-MANIFEST.txt")
with open(manifest, "r", encoding="utf-8") as fh:
    lines = fh.readlines()
for rel in added:
    path = os.path.join(root, *rel.split("/"))
    digest = hashlib.sha256(open(path, "rb").read()).hexdigest()
    lines.append("%s  100644  %s\n" % (digest, rel))
lines.sort(key=lambda line: line.split("  ", 2)[2].encode("utf-8"))
with open(manifest, "w", encoding="utf-8", newline="\n") as fh:
    fh.writelines(lines)
PY
set +e
"$VERIFY" "$TMP/verify-own-allowlist" > "$TMP/verify-own-allowlist.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "verify trusted an allowlist shipped inside the export"
grep -q '^FAIL scan-repo-tree$' "$TMP/verify-own-allowlist.log" \
    || fail "verify did not report FAIL scan-repo-tree for planted secret"
grep -q 'leaked-notes.txt' "$TMP/verify-own-allowlist.log" \
    || fail "verify did not name the file with the planted secret"
grep -q 'store-password' "$TMP/verify-own-allowlist.log" \
    || fail "verify did not report the planted secret finding"
pass "verify ignores allowlist and scripts inside export"

# 15. Missing scanners block unless --allow-missing-scanners is passed.
SHIMBIN="$TMP/no-scanner-bin"
mkdir -p "$SHIMBIN"
for tool in bash sh env python3 git sort cat mktemp rm mkdir cp mv tr sed grep awk head tail dirname basename; do
    tool_path="$(command -v "$tool" || true)"
    [ -n "$tool_path" ] || continue
    ln -sf "$tool_path" "$SHIMBIN/$tool"
done
set +e
PATH="$SHIMBIN" "$VERIFY" "$TMP/verify-good" \
    > "$TMP/verify-missing-scanners.log" 2>&1
RC=$?
set -e
[ "$RC" -ne 0 ] || fail "verify succeeded with missing scanners"
grep -q '^BLOCKED: gitleaks not installed$' "$TMP/verify-missing-scanners.log" \
    || fail "verify did not print BLOCKED for missing gitleaks"
grep -q '^BLOCKED: trufflehog not installed$' "$TMP/verify-missing-scanners.log" \
    || fail "verify did not print BLOCKED for missing trufflehog"
set +e
PATH="$SHIMBIN" "$VERIFY" --allow-missing-scanners "$TMP/verify-good" \
    > "$TMP/verify-allow-missing-scanners.log" 2>&1
RC=$?
set -e
[ "$RC" -eq 0 ] || fail "verify --allow-missing-scanners failed"
grep -q '^WARNING: gitleaks not installed' "$TMP/verify-allow-missing-scanners.log" \
    || fail "verify did not print WARNING for missing gitleaks"
grep -q '^WARNING: trufflehog not installed' "$TMP/verify-allow-missing-scanners.log" \
    || fail "verify did not print WARNING for missing trufflehog"
pass "missing scanners block unless allowed"

echo "All $PASS_COUNT tests passed."
