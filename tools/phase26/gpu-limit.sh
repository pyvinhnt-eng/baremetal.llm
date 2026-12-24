#!/usr/bin/env bash
# What bounds one ternary token: kgsl-run suite (every word of every row, the
# probes included), then kgsl-run limit --max-clock (memory read rates, the
# weight window and dispatch sizes; docs/phase26/GPU-KERNEL-OPTIMIZATION.md).
# Synthetic weights, no model file. About a minute (estimate, not measured).
# usage: tools/phase26/gpu-limit.sh OUT_DIR
set -euo pipefail
[ $# = 1 ] || { sed -n 2,6p "$0"; exit 2; }
BIN=${KGSL_RUN:-tools/kgsl-run/target/aarch64-linux-android/release/kgsl-run}
NAME=kgsl-run
. "$(dirname "$0")/gpu-common.sh"
awake
free_kb=$(adb shell cat /proc/meminfo </dev/null | tr -d '\r' | awk '/^MemAvailable:/ {print $2}')
echo "MemAvailable: $free_kb kB"
[ "${free_kb:-0}" -ge 1500000 ] || { echo "under 1500000 kB: not enough free memory"; exit 1; }
start "$1"
PUSHED+=(suite.json)
status=0
adb shell "cd $DIR && ./kgsl-run suite --out suite.json" </dev/null >"$OUT/suite.txt" 2>&1 || status=$?
adb pull "$DIR/suite.json" "$OUT/suite.json" >/dev/null 2>&1 || true
tr -d '\r' <"$OUT/suite.txt" | grep -E '^suite:|WRONG|FAILED' || true
echo "suite: exit $status"
clock_start "$OUT/clock.txt"
rc=0
adb shell "cd $DIR && ./kgsl-run limit --max-clock" </dev/null >"$OUT/limit.txt" 2>&1 || rc=$?
clock_stop "$OUT/clock.txt"
tr -d '\r' <"$OUT/limit.txt"
[ "$rc" = 0 ] && [ "$status" = 0 ] || { echo "kgsl-run: suite exit $status, limit exit $rc"; exit 1; }
echo "done: $OUT"
