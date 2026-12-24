#!/usr/bin/env bash
# Decode speed, alternating configurations, on one truncated Loyal file: CPU and
# CPU+GPU sharing, unpinned and on the fast cores (taskset f0 = cores 4 to 7).
# THE TEXT IS MEANINGLESS. Prints every run and the medians.
# usage: tools/phase26/gpu-ab.sh TRUNC.gguf OUT_DIR   (REPS=3 TOKENS=24)
set -euo pipefail
[ $# = 2 ] || { sed -n 2,6p "$0"; exit 2; }
. "$(dirname "$0")/gpu-common.sh"
start "$2"
push_model "$1"
model=$(basename "$1")
g='--gpu --gpu-max-clock --gpu-share'
names=(cpu cpu-fast4 share50 share50-fast4 share60-fast4 share60-fast3)
pre=('' 'taskset f0' '' 'taskset f0' 'taskset f0' 'taskset f0')
# Android's default is now --affinity auto, which pins as taskset f0 does.
u='--affinity none'
opt=("$u" "$u --workers 4" "$u $g 50" "$u $g 50 --workers 4" "$u $g 60 --workers 4"
  "$u $g 60 --workers 3")
: >"$OUT/runs.txt"
for rep in $(seq 1 "${REPS:-3}"); do
  for i in "${!names[@]}"; do
    awake
    f=$OUT/${names[$i]}-$rep.txt
    adb shell "cd $DIR && ${pre[$i]} ./bmllm run --model $model --prompt '$PROMPT' -n ${TOKENS:-24} --context 128 --print-token-ids ${opt[$i]}" \
      </dev/null >"$f" 2>&1 || { echo "${names[$i]}: failed, see $f"; exit 1; }
    ids=$(tr -d '\r' <"$f" | grep '^\[' | cksum | cut -d' ' -f1)
    d=$(tr -d '\r' <"$f" | sed -n 's/^decode: \([0-9.]*\) tok.*/\1/p')
    off=$(tr -d '\r' <"$f" | sed -n 's/^gpu: calls.*off=/off=/p')
    echo "${names[$i]} $rep $d $ids $off" | tee -a "$OUT/runs.txt"
  done
done
[ "$(cut -d' ' -f4 "$OUT/runs.txt" | sort -u | wc -l | tr -d ' ')" = 1 ] || { echo 'tokens DIFFER'; exit 1; }
echo 'tokens: all runs equal'
for n in "${names[@]}"; do
  echo "$n median $(awk -v n="$n" '$1 == n {print $3}' "$OUT/runs.txt" | sort -n | awk '{a[NR]=$1} END {print a[int((NR+1)/2)], "min", a[1], "max", a[NR]}')"
done
