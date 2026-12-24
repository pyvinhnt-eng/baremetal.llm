#!/usr/bin/env bash
# Decode on one truncated Loyal file, all on the fast cores, with --gpu-stats:
# CPU, auto, fixed shares 45 and 55, the balancing share, and longer worker
# spin. THE TEXT IS MEANINGLESS. About a minute once the file is on the phone
# (estimate, not measured).
# usage: tools/phase26/gpu-balance.sh TRUNC.gguf OUT_DIR   (TOKENS=24)
set -euo pipefail
[ $# = 2 ] || { sed -n 2,6p "$0"; exit 2; }
. "$(dirname "$0")/gpu-common.sh"
start "$2"
push_model "$1"
model=$(basename "$1")
n=${TOKENS:-24}
base='--context 128 --affinity fast'
g='--gpu --gpu-max-clock'
run_stats cpu "$model" "$n" $base
run_stats cpu-default "$model" "$n" --context 128
run_stats auto "$model" "$n" --context 128 --decode-backend auto
run_stats share45 "$model" "$n" $base $g --prefill-backend cpu --gpu-share 45
run_stats share55 "$model" "$n" $base $g --prefill-backend cpu --gpu-share 55
run_stats balance "$model" "$n" $base $g --prefill-backend cpu --gpu-share 50 --gpu-balance
run_stats balance-spin "$model" "$n" $base $g --prefill-backend cpu --gpu-share 50 --gpu-balance --worker-spin 20000
for r in auto share45 share55 balance balance-spin; do
  on_gpu $r
  same_tokens cpu $r
done
python3 -I "$(dirname "$0")/gpu-stats-summary.py" "$OUT"/*.json
echo "done: $OUT"
