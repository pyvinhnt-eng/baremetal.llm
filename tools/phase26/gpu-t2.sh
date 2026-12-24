#!/usr/bin/env bash
# A sweep of the GPU's share of each phase on one truncated Loyal file (t2
# layout, texel loads): prefill/decode 50/50, 55/60, 60/60, 60/65 and 65/65,
# global loads at 60/60, and the CPU on the fast cores as base. 65 prompt and
# 24 decoded tokens a run; 3 rounds, alternating, after one --gpu-check run.
# 22 runs; about 5 minutes once the file is on the phone (estimate, not
# measured). THE TEXT IS MEANINGLESS.
# usage: tools/phase26/gpu-t2.sh TRUNC.gguf OUT_DIR   (REPS=3)
set -euo pipefail
[ $# = 2 ] || { sed -n 2,8p "$0"; exit 2; }
# 65 tokens with Loyal's tokenizer.
PROMPT='The city library opens at nine in the morning and closes at eight in the evening. Students often come after school to read, to borrow books and to work on projects together at the long tables near the windows. On weekends there are talks about history, science and music, and anyone can attend without paying. Last month the staff'
. "$(dirname "$0")/gpu-common.sh"
start "$2"
push_model "$1"
model=$(basename "$1")
c='--context 128 --affinity fast'
g="$c --gpu --gpu-max-clock --gpu-ternary t2"
split() { echo "--prefill-gpu-share $1 --decode-gpu-share $2"; }
names=(cpu 50-50 55-60 60-60 60-65 65-65 global-60-60)
opt=("$c" "$g $(split 50 50)" "$g $(split 55 60)" "$g $(split 60 60)" "$g $(split 60 65)"
  "$g $(split 65 65)" "$g $(split 60 60) --gpu-loads global")

run check "$model" 2 $g $(split 60 60) --gpu-check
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
echo "== resident memory and GPU bytes, first round"
python3 -I "$(dirname "$0")/gpu-stats-summary.py" "$OUT"/*-1.json
echo "done: $OUT"
