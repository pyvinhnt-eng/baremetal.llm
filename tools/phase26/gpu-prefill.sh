#!/usr/bin/env bash
# Prompt speed with a small GPU share, alternating with the CPU, on the fast
# cores, on one truncated Loyal file. THE TEXT IS MEANINGLESS. About a minute
# once the file is on the phone (estimate, not measured).
# usage: tools/phase26/gpu-prefill.sh TRUNC.gguf OUT_DIR   (REPS=2)
set -euo pipefail
[ $# = 2 ] || { sed -n 2,5p "$0"; exit 2; }
# 65 tokens with Loyal's tokenizer.
PROMPT='The city library opens at nine in the morning and closes at eight in the evening. Students often come after school to read, to borrow books and to work on projects together at the long tables near the windows. On weekends there are talks about history, science and music, and anyone can attend without paying. Last month the staff'
. "$(dirname "$0")/gpu-common.sh"
start "$2"
push_model "$1"
model=$(basename "$1")
base='--context 128 --affinity fast'
for rep in $(seq 1 "${REPS:-2}"); do
  run cpu-$rep "$model" 2 $base
  for share in 20 25 30 35; do
    run_stats share$share-$rep "$model" 2 $base --prefill-backend share --prefill-gpu-share $share --gpu-max-clock
    on_gpu share$share-$rep
    same_tokens cpu-$rep share$share-$rep
  done
done
python3 -I "$(dirname "$0")/gpu-stats-summary.py" "$OUT"/share*.json
echo "done: $OUT"
