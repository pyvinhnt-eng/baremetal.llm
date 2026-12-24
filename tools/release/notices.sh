#!/usr/bin/env bash
# Assemble THIRD_PARTY_NOTICES.txt for release artifacts from:
#   - the project NOTICE
#   - every file under docs/licenses/
#   - the Apache-2.0 LICENSE
#   - non-workspace Rust crates with their licence fields from `cargo metadata`
#     for the root workspace and platform/android (deduplicated, sorted),
#     plus their package licence file texts (deduplicated). A crate with no
#     licence file makes the script exit non-zero unless it is listed in
#     tools/release/notices-missing-ok.txt.
#   - the Android APK runtime libraries in tools/release/android-runtime-deps.txt
#
# Usage: tools/release/notices.sh OUTFILE
set -euo pipefail

if [ "$#" -ne 1 ]; then
    echo "usage: $0 OUTFILE" >&2
    exit 2
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUTFILE="$1"
mkdir -p "$(dirname "$OUTFILE")"

TMP="$(mktemp)"
trap 'rm -f "$TMP"' EXIT

{
    echo "baremetal.llm - Third-Party Notices"
    echo "====================================="
    echo
    cat "$ROOT/NOTICE"
    echo
    echo "--- drivers/adreno/MESA-NOTICE.md ---"
    echo
    cat "$ROOT/drivers/adreno/MESA-NOTICE.md"
    echo
    echo "======================================================================"
    echo "Additional licences (docs/licenses/)"
    echo "======================================================================"
    for file in "$ROOT"/docs/licenses/*; do
        [ -f "$file" ] || continue
        echo
        echo "--- $(basename "$file") ---"
        echo
        cat "$file"
    done
    echo
    echo "======================================================================"
    echo "Apache License 2.0 (baremetal.llm project licence, LICENSE)"
    echo "======================================================================"
    echo
    cat "$ROOT/LICENSE"
    echo
    echo "======================================================================"
    echo "Rust crates"
    echo "======================================================================"
    echo
    python3 - "$ROOT" <<'PY'
import json
import os
import subprocess
import sys

root = sys.argv[1]
crates = {}
for manifest in ("Cargo.toml", "platform/android/Cargo.toml"):
    meta = json.loads(
        subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--format-version",
                "1",
                "--manifest-path",
                f"{root}/{manifest}",
            ]
        )
    )
    members = set(meta["workspace_members"])
    for pkg in meta["packages"]:
        if pkg["id"] in members or not pkg.get("source"):
            continue
        crates[(pkg["name"], pkg["version"])] = pkg

print(f"{len(crates)} crates from the root workspace and platform/android:")
print()
for (name, version), pkg in sorted(crates.items()):
    lic = pkg.get("license") or "to confirm by owner"
    print(f"{name} {version} - {lic}")

# Optional allowlist for crates that ship no licence file in their package
# directory. Format: <name> <version> - <reason>
allow = {}
allow_path = os.path.join(root, "tools/release/notices-missing-ok.txt")
if os.path.isfile(allow_path):
    with open(allow_path, encoding="utf-8") as fh:
        for lineno, raw in enumerate(fh, 1):
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            parts = line.split(None, 2)
            if len(parts) < 3:
                sys.exit(
                    "notices.sh: %s:%d: expected '<name> <version> - <reason>'"
                    % (allow_path, lineno)
                )
            reason = parts[2].strip()
            if reason.startswith("-"):
                reason = reason[1:].strip()
            if not reason:
                sys.exit(
                    "notices.sh: %s:%d: allowlist entry needs a reason"
                    % (allow_path, lineno)
                )
            allow[(parts[0], parts[1])] = reason

LICENCE_PREFIXES = ("LICENSE", "LICENCE", "COPYING", "UNLICENSE")
licence_texts = {}  # normalized text -> list of (crate label, file name)
missing = []
for (name, version), pkg in sorted(crates.items()):
    pkg_dir = os.path.dirname(pkg["manifest_path"])
    label = f"{name} {version}"
    files = []
    try:
        for entry in sorted(os.listdir(pkg_dir)):
            path = os.path.join(pkg_dir, entry)
            if os.path.isfile(path) and entry.upper().startswith(LICENCE_PREFIXES):
                files.append(entry)
    except OSError:
        files = []
    found_text = False
    for entry in files:
        path = os.path.join(pkg_dir, entry)
        try:
            with open(path, encoding="utf-8", errors="replace") as fh:
                text = fh.read().replace("\r\n", "\n").replace("\r", "\n").rstrip()
        except OSError:
            continue
        if not text.strip():
            continue
        found_text = True
        licence_texts.setdefault(text, []).append((label, entry))
    if not found_text:
        missing.append((label, pkg.get("license") or "to confirm by owner"))

print()
print("======================================================================")
print("Third-party crate licence texts")
print("======================================================================")
print()
print(
    "Each distinct licence file text is printed once, followed by the crates "
    "whose package directory contains that text."
)

failed = False
if missing:
    print()
    for label, lic in missing:
        key = tuple(label.split(" ", 1))
        if key in allow:
            print(
                f"NO LICENCE FILE FOUND: {label} (Cargo.toml license: {lic}) "
                f"-- allowlisted: {allow[key]}"
            )
        else:
            print(
                f"NO LICENCE FILE FOUND: {label} (Cargo.toml license: {lic}) "
                "-- not listed in tools/release/notices-missing-ok.txt"
            )
            print(
                f"notices.sh: NO LICENCE FILE FOUND for {label}",
                file=sys.stderr,
            )
            failed = True

for index, (text, entries) in enumerate(
    sorted(licence_texts.items(), key=lambda item: item[1][0]), 1
):
    covered = ", ".join(f"{label} ({entry})" for label, entry in entries)
    print()
    print(f"--- Licence text {index} (covers {len(entries)} licence file(s)) ---")
    print()
    print(text)
    print()
    print(f"Applies to: {covered}")

if failed:
    sys.exit(1)
PY
    echo
    echo "======================================================================"
    echo "Android application libraries (APK only; Apache-2.0, text above)"
    echo "======================================================================"
    echo
    grep -v '^#' "$ROOT/tools/release/android-runtime-deps.txt"
} > "$TMP" || rc=$?

mv "$TMP" "$OUTFILE"
trap - EXIT
echo "wrote $OUTFILE"
if [ "${rc:-0}" -ne 0 ]; then
    echo "notices.sh: FAILED: one or more crates have no licence file (see above)" >&2
    exit "$rc"
fi
