#!/usr/bin/env bash
# check-workflow-policy.py: a job using release secrets must name a real
# environment; null, ~ and empty values gate nothing (review Lh-6).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
CHECK="$ROOT/tools/release/check-workflow-policy.py"
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
mkdir -p "$TMP/.github/workflows"
fails=0
check() {
    local value="$1" want="$2"
    printf 'name: r\njobs:\n  apk:\n    runs-on: ubuntu-latest\n    environment: %s\n    steps:\n      - run: echo ${{ secrets.BMLLM_RELEASE_STORE_PASSWORD }}\n' \
        "$value" > "$TMP/.github/workflows/release.yml"
    local rc=0; python3 "$CHECK" "$TMP" >/dev/null 2>&1 || rc=$?
    if [ "$rc" -eq "$want" ]; then echo "PASS: environment [$value] -> rc $rc"
    else echo "FAIL: environment [$value] -> rc $rc, want $want"; fails=$((fails+1)); fi
}
check null 1
check '~' 1
check '""' 1
check "''" 1
check release-signing 0
check 'release-signing  # comment' 0
rc=0; python3 "$CHECK" "$ROOT" >/dev/null || rc=$?
if [ "$rc" -eq 0 ]; then echo "PASS: repository release.yml"; else echo "FAIL: repository release.yml"; fails=$((fails+1)); fi
[ "$fails" -eq 0 ] && echo "All workflow policy tests passed." || exit 1
