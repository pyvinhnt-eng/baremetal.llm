#!/usr/bin/env bash
# Host tests of the OpenUnifiedNPU integration workspaces (integrations/*).
# They are excluded from the root workspace and from tools/verify.sh on
# purpose (C21-1..3: default builds never resolve OpenUnifiedNPU), so a trait
# change in crates/compute or crates/backend-api can break them unnoticed.
# Run this after such changes and before a release. Needs the pinned
# OpenUnifiedNPU revision (network or an already populated cargo git cache).
# usage: tools/ci/integrations.sh
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
host="$(rustc -vV | sed -n 's/^host: //p')"
logs="$root/target/integrations-ci"
mkdir -p "$logs"
pids=(); names=()
run() { # name dir args...
  local name="$1" dir="$2"; shift 2
  (cd "$root/$dir" && cargo test --locked "$@") >"$logs/$name.log" 2>&1 &
  pids+=("$!"); names+=("$name")
}
run ounpu-android integrations/ounpu-android --release --workspace
run ounpu-kernel integrations/ounpu-kernel --target "$host"
rc=0
for i in "${!pids[@]}"; do
  if wait "${pids[$i]}"; then echo "PASS  ${names[$i]}"
  else rc=1; echo "FAIL  ${names[$i]} ($logs/${names[$i]}.log)"
    grep -E "^error|FAILED|panicked" "$logs/${names[$i]}.log" | head -10 || true; fi
done
exit "$rc"
