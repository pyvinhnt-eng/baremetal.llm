#!/usr/bin/env bash
# CPU only: the default workers against --affinity fast, alternating.
# usage: tools/phase26/cpu-affinity.sh MODEL.gguf OUT_DIR   (REPS=3)
set -euo pipefail
[ $# = 2 ] || { sed -n 2,3p "$0"; exit 2; }
PROMPT='The city library opens at nine in the morning and closes at eight in the evening. Students often come after school to read, to borrow books and to work on projects together at the long tables near the windows.'
. "$(dirname "$0")/gpu-common.sh"
start "$2"
push_model "$1"
model=$(basename "$1")
names=(default fast)
opt=("--context 128 --affinity none" "--context 128 --affinity fast")
for rep in $(seq 1 "${REPS:-3}"); do
  for i in "${!names[@]}"; do
    run_stats "${names[$i]}-$rep" "$model" 48 ${opt[$i]}
    same_tokens default-1 "${names[$i]}-$rep"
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
