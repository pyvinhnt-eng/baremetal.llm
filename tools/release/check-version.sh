#!/usr/bin/env bash
# Verify the release version policy:
#   - VERSION is the single user-visible release version
#   - CHANGELOG.md top entry is for that version
#   - Android versionName/versionCode derive from VERSION and the documented
#     formula
#   - bmllm --version / -V print that version and a git short sha
#   - docs/RELEASE.md documents the policy
#
# Prints PASS/FAIL per check; exits 1 if any check fails.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

passes=0
failures=0

pass() {
    echo "PASS  $1${2:+ ($2)}"
    passes=$((passes + 1))
}

fail() {
    echo "FAIL  $1${2:+ ($2)}"
    failures=$((failures + 1))
}

version="$(tr -d '[:space:]' < "$ROOT/VERSION")"
if [ -n "$version" ]; then
    pass "VERSION non-empty" "$version"
else
    fail "VERSION non-empty" "missing or empty"
fi

while IFS=$'\t' read -r status name reason; do
    if [ "$status" = "PASS" ]; then
        pass "$name" "$reason"
    else
        fail "$name" "$reason"
    fi
done < <(python3 - "$ROOT" "$version" <<'PY'
import re
import sys

root, version = sys.argv[1], sys.argv[2]


def emit(status, name, reason=""):
    print(f"{status}\t{name}\t{reason}")


ok_format = re.fullmatch(
    r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-(alpha|beta|rc)\.(0|[1-9][0-9]*))?",
    version,
)
if ok_format:
    emit("PASS", "VERSION format", version)
else:
    emit("FAIL", "VERSION format", f"bad VERSION: {version!r}")

headings = [
    line for line in open(f"{root}/CHANGELOG.md", encoding="utf-8").read().splitlines()
    if line.startswith("## [")
]
if not headings:
    emit("FAIL", "CHANGELOG top heading", "no ## [ heading in CHANGELOG.md")
elif headings[0].startswith(f"## [{version}]"):
    emit("PASS", "CHANGELOG top heading", headings[0])
else:
    emit("FAIL", "CHANGELOG top heading", f"top heading {headings[0]!r} != ## [{version}]")

gradle = open(f"{root}/apps/android/app/build.gradle.kts", encoding="utf-8").read()
reads_version = (
    'File(repoRoot, "VERSION")' in gradle
    and "parseVersionName(versionFile.readText()" in gradle
    and "versionName = resolvedVersionName" in gradle
    and "versionCode = resolvedVersionCode" in gradle
)
if reads_version:
    emit("PASS", "Android versionName", f"derived from VERSION = {version}")
else:
    emit("FAIL", "Android versionName", "build.gradle.kts does not derive versionName from VERSION")

formula_re = re.compile(
    r"major\s*\*\s*10_000_000L\s*\+\s*minor\s*\*\s*100_000L\s*\+\s*patch\s*\*\s*1_000L\s*\+\s*preCode"
)
formula_ok = bool(formula_re.search(gradle))
mapping_ok = all(
    snippet in gradle
    for snippet in (
        '"" -> 999L',
        '"alpha" ->',
        "preNumber",
        "300L + preNumber",
        "600L + preNumber",
    )
)
if not (formula_ok and mapping_ok):
    emit(
        "FAIL",
        "Android versionCode formula",
        "build.gradle.kts formula or prerelease mapping differs from docs/RELEASE.md",
    )
elif not ok_format:
    emit("FAIL", "Android versionCode formula", "cannot compute for invalid VERSION")
else:
    major, minor, patch = int(ok_format.group(1)), int(ok_format.group(2)), int(ok_format.group(3))
    label, pre_n = ok_format.group(4), int(ok_format.group(5)) if ok_format.group(5) else 0
    if minor > 99 or patch > 99:
        emit("FAIL", "Android versionCode formula", "MINOR and PATCH must be 0..99")
    else:
        if label == "":
            pre = 999
        elif label == "alpha":
            pre = pre_n
        elif label == "beta":
            pre = 300 + pre_n
        else:
            pre = 600 + pre_n
        code = major * 10_000_000 + minor * 100_000 + patch * 1_000 + pre
        if pre < 0 or code > 2_147_483_647:
            emit("FAIL", "Android versionCode formula", f"invalid versionCode for {version}")
        else:
            emit("PASS", "Android versionCode formula", f"versionCode={code} ({version})")

release_doc = open(f"{root}/docs/RELEASE.md", encoding="utf-8").read()
required = [
    "single user-visible release version",
    "Cargo package versions stay at `0.1.0`",
    "MAJOR * 10_000_000 + MINOR * 100_000 + PATCH * 1_000 + preRelease",
    "tools/release/check-version.sh",
]
missing = [needle for needle in required if needle not in release_doc]
if missing:
    emit("FAIL", "docs/RELEASE.md policy", f"missing: {missing[0]!r}")
else:
    emit("PASS", "docs/RELEASE.md policy", "policy documented")
PY
)

workflow_detail="$(python3 "$ROOT/tools/release/check-workflow-policy.py" "$ROOT" 2>&1)"
workflow_rc=$?
if [ "$workflow_rc" -eq 0 ]; then
    pass "release workflow secret environments" "$workflow_detail"
else
    fail "release workflow secret environments" "$workflow_detail"
fi

# Build the hosted CLI and check its --version / -V output.
build_log="$(mktemp)"
trap 'rm -f "$build_log"' EXIT
if cargo build -p platform-hosted --quiet >"$build_log" 2>&1; then
    target_dir="$(cargo metadata --format-version 1 --no-deps --quiet \
        | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
    bmllm="$target_dir/debug/bmllm"
    if [ ! -x "$bmllm" ]; then
        fail "bmllm --version" "binary not found at target/debug/bmllm"
    else
        # Full id: the automatic short length can grow between build and check.
        expected_sha="$(git rev-parse HEAD 2>/dev/null || echo unknown)"
        for flag in --version -V; do
            out="$("$bmllm" "$flag" 2>&1)"
            rc=$?
            line="$(printf '%s' "$out" | head -n 1)"
            if [ "$rc" -ne 0 ]; then
                fail "bmllm $flag" "exit $rc"
            elif [[ "$line" =~ ^bmllm\ ([^[:space:]]+)\ \(([0-9a-f]{7,}|unknown)\)$ ]]; then
                got_version="${BASH_REMATCH[1]}"
                got_sha="${BASH_REMATCH[2]}"
                if [ "$got_version" != "$version" ]; then
                    fail "bmllm $flag" "prints version $got_version, expected $version"
                elif [ "${expected_sha#"$got_sha"}" = "$expected_sha" ] && [ "$got_sha" != "unknown" ]; then
                    fail "bmllm $flag" "prints sha $got_sha, expected $expected_sha"
                else
                    pass "bmllm $flag" "$line"
                fi
            else
                fail "bmllm $flag" "unexpected output: $line"
            fi
        done
    fi
else
    fail "bmllm --version" "cargo build -p platform-hosted failed"
    tail -n 5 "$build_log" | sed 's/^/      /'
fi

echo
if [ "$failures" -eq 0 ]; then
    echo "check-version: PASS ($passes checks)"
    exit 0
fi
echo "check-version: FAIL ($failures failed, $passes passed)"
exit 1
