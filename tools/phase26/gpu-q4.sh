#!/usr/bin/env bash
# Q4_0 sharing on TinyLlama 1.1B, whose large matrices take the four-row
# kernels: CPU on the fast cores against the GPU taking 33 % of the rows, and
# 60 % at prefill with 33 % at decode. Alternating, after one --gpu-check run.
# About 4 minutes once the file is on the phone (estimate, not measured).
# usage: tools/phase26/gpu-q4.sh TINYLLAMA.gguf OUT_DIR   (REPS=3)
set -euo pipefail
[ $# = 2 ] || { sed -n 2,6p "$0"; exit 2; }
PROMPT='The city library opens at nine in the morning and closes at eight in the evening. Students often come after school to read, to borrow books and to work on projects together at the long tables near the windows.'
. "$(dirname "$0")/gpu-common.sh"
start "$2"
push_model "$1"
model=$(basename "$1")
c='--context 128 --affinity fast'
g="$c --gpu --gpu-max-clock --gpu-all --gpu-share"
names=(cpu share33 split60-33)
opt=("$c" "$g 33" "$g 33 --prefill-gpu-share 60")

run check "$model" 2 $g 33 --gpu-check
on_gpu check
for rep in $(seq 1 "${REPS:-3}"); do
  for i in "${!names[@]}"; do
    run_stats "${names[$i]}-$rep" "$model" 24 ${opt[$i]}
    [ "$i" = 0 ] || on_gpu "${names[$i]}-$rep"
    same_tokens cpu-1 "${names[$i]}-$rep"
  done
done
median() { # name phase
  cat "$OUT/$1"-[0-9].txt | tr -d '\r' | sed -n "s/^$2: \([0-9.]*\) tok.*/\1/p" | sort -n |
    awk '{a[NR]=$1} END {print a[int((NR+1)/2)], "(" a[1], "to", a[NR] ")"}'
}
echo "== medians, tok/s (min to max)"
for n in "${names[@]}"; do
  echo "$n: prefill $(median $n prefill), decode $(median $n decode)"
done
echo "done: $OUT"
