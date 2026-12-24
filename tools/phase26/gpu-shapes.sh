#!/usr/bin/env bash
# kgsl-run shapes on the phone: synthetic TQ1_0 weights in Loyal's shapes, one
# factor changed at a time (docs/phase26/GPU-SHAPES.md). No model file. About a
# minute (estimate, not measured); uses about 1.5 GB of GPU memory.
# usage: tools/phase26/gpu-shapes.sh OUT_DIR
set -euo pipefail
[ $# = 1 ] || { sed -n 2,5p "$0"; exit 2; }
BIN=${KGSL_RUN:-tools/kgsl-run/target/aarch64-linux-android/release/kgsl-run}
NAME=kgsl-run
. "$(dirname "$0")/gpu-common.sh"
awake
free_kb=$(adb shell cat /proc/meminfo </dev/null | tr -d '\r' | awk '/^MemAvailable:/ {print $2}')
echo "MemAvailable: $free_kb kB"
[ "${free_kb:-0}" -ge 2500000 ] || { echo "under 2500000 kB: not enough free memory"; exit 1; }
start "$1"
clock_start "$OUT/clock.txt"
status=0
adb shell "cd $DIR && ./kgsl-run shapes --max-clock" </dev/null >"$OUT/shapes.txt" 2>&1 || status=$?
clock_stop "$OUT/clock.txt"
tr -d '\r' <"$OUT/shapes.txt"
[ "$status" = 0 ] || { echo "kgsl-run: exit $status"; exit 1; }
echo "done: $OUT"
