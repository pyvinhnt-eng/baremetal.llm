#!/usr/bin/env bash
# One-token kernels and decode shares on one truncated Loyal file (t2 layout,
# prefill share 60): global loads against the texel kernel that reads runs of
# blocks, the CPU on the fast cores as base. 65 prompt and 24 decoded tokens a
# run, alternating rounds after one --gpu-check run. THE TEXT IS MEANINGLESS.
# usage: tools/phase26/gpu-decode.sh TRUNC.gguf OUT_DIR   (REPS=3 HIGH=0; HIGH=1: 80, 90 and 100 %)
set -euo pipefail
[ $# = 2 ] || { sed -n 2,6p "$0"; exit 2; }
PROMPT='The city library opens at nine in the morning and closes at eight in the evening. Students often come after school to read, to borrow books and to work on projects together at the long tables near the windows. On weekends there are talks about history, science and music, and anyone can attend without paying. Last month the staff'
. "$(dirname "$0")/gpu-common.sh"
start "$2"
push_model "$1"
model=$(basename "$1")
c='--context 128 --affinity fast'
g="$c --gpu --gpu-max-clock --gpu-ternary t2 --prefill-gpu-share 60"
names=(cpu global-60 runs-60 runs-70 runs-80)
opt=("$c" "$g --decode-gpu-share 60 --gpu-loads texel-batches"
  "$g --decode-gpu-share 60 --gpu-loads texel" "$g --decode-gpu-share 70 --gpu-loads texel"
  "$g --decode-gpu-share 80 --gpu-loads texel")
if [ "${HIGH:-0}" = 1 ]; then
  names=(cpu runs-80 runs-90 runs-100)
  opt=("$c" "${opt[4]}" "$g --decode-gpu-share 90 --gpu-loads texel"
    "$g --decode-gpu-share 100 --gpu-loads texel")
fi
run check "$model" 2 ${opt[${#opt[@]} - 1]} --gpu-check
on_gpu check
for rep in $(seq 1 "${REPS:-3}"); do
  for i in "${!names[@]}"; do
    for try in 1 2 3; do
      run_stats "${names[$i]}-$rep" "$model" 24 ${opt[$i]} >/dev/null
      is_awake && break
      # A sleeping phone runs at about half speed: not a measurement.
      echo "${names[$i]}-$rep: the phone slept during the run (try $try)"
      [ "$try" != 3 ] || exit 1
    done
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
