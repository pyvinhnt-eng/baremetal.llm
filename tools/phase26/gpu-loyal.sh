#!/usr/bin/env bash
# bmllm --gpu with layer-truncated Loyal (TQ1_0) on the phone. THE TEXT IS
# MEANINGLESS: only token identity and time per layer count. Make the files
# once on the Mac:
#   python3 -I tools/phase26/truncate_gguf.py LOYAL.gguf target/loyal-trunc --layers 4 12
# usage: tools/phase26/gpu-loyal.sh TRUNC-12l.gguf TRUNC-4l.gguf OUT_DIR
# Under 3 minutes once the files are on the phone (estimate, not measured); the
# runs with the second file are left out when the first ones took too long.
# Files this script pushes are removed when it ends.
set -euo pipefail
[ $# = 3 ] || { sed -n 2,10p "$0"; exit 2; }
for f in "$1" "$2"; do
  [[ $f =~ -([0-9]+)l\.gguf$ && -f $f ]] || { echo "not a truncated file: $f"; exit 2; }
done
[[ $1 =~ -([0-9]+)l\.gguf$ ]] && deep=${BASH_REMATCH[1]}
[[ $2 =~ -([0-9]+)l\.gguf$ ]] && shallow=${BASH_REMATCH[1]}
[ "$deep" -gt "$shallow" ] || { echo "the first file must have more layers"; exit 2; }
ALL=64
# 65 tokens with Loyal's tokenizer.
PROMPT='The city library opens at nine in the morning and closes at eight in the evening. Students often come after school to read, to borrow books and to work on projects together at the long tables near the windows. On weekends there are talks about history, science and music, and anyone can attend without paying. Last month the staff'
. "$(dirname "$0")/gpu-common.sh"
awake
free_kb=$(adb shell cat /proc/meminfo </dev/null | tr -d '\r' | awk '/^MemAvailable:/ {print $2}')
need_kb=$(($(wc -c <"$1") / 1024 + 1048576))
echo "MemAvailable: $free_kb kB, needed: $need_kb kB (file + 1 GiB)"
[ "${free_kb:-0}" -ge "$need_kb" ] || { echo "not enough free memory"; exit 1; }
start "$3"
push_model "$1"
push_model "$2"
big=$(basename "$1") small=$(basename "$2")
gpu='--gpu --gpu-max-clock'
ctx='--context 128'

SAMPLE=1
began=$SECONDS

run check "$big" 2 $ctx $gpu --gpu-check
on_gpu check
run check-share "$big" 2 $ctx $gpu --gpu-share 50 --gpu-check
on_gpu check-share
run cpu "$big" 8 $ctx
run gpu "$big" 8 $ctx $gpu
on_gpu gpu
same_tokens cpu gpu
# Part of every matrix on the GPU, the rest on the CPU workers.
for share in 40 50 60; do
  run share-$share "$big" 8 $ctx $gpu --gpu-share $share
  on_gpu share-$share
  same_tokens cpu share-$share
done
# Do CPU steps run slower beside the GPU because the dispatching thread polls?
run gpu-nospin "$big" 8 $ctx $gpu --gpu-spin 0
same_tokens cpu gpu-nospin
for r in cpu gpu gpu-nospin share-50; do
  case $r in
    cpu) opt= ;;
    gpu) opt=$gpu ;;
    gpu-nospin) opt="$gpu --gpu-spin 0" ;;
    share-50) opt="$gpu --gpu-share 50" ;;
  esac
  run $r-profile "$big" 8 $ctx $opt --op-profile
  tr -d '\r' <"$OUT/$r-profile.txt" | grep -E '^op-profile (prefill|decode) ' | grep -v ' scheduler ' || true
done

# Time for all layers needs the second depth; skip it if the time is up.
if [ $((SECONDS - began)) -ge 120 ]; then
  echo "over 2 minutes so far: no $shallow-layer runs and no estimate"
  echo "done: $OUT"
  exit 0
fi
run cpu-$shallow "$small" 8 $ctx
run gpu-$shallow "$small" 8 $ctx $gpu
on_gpu gpu-$shallow
same_tokens cpu-$shallow gpu-$shallow

# Per layer and token from the two depths; all layers add that for each missing
# one to the deeper run, so the output head is counted once.
ms() { # label phase -> "tokens milliseconds"
  tr -d '\r' <"$OUT/$1.txt" | sed -n "s/^$2: .*(\([0-9]*\) tokens in \([0-9.]*\) ms).*/\1 \2/p"
}
echo "== ESTIMATE for all $ALL layers (not measured; full-model memory and heat not included)"
for r in cpu gpu; do
  for phase in prefill decode; do
    echo "$(ms $r $phase) $(ms $r-$shallow $phase)" |
      awk -v d="$deep" -v s="$shallow" -v all=$ALL -v run=$r -v phase=$phase 'NF == 4 {
        layer = ($2 - $4) / (d - s); total = $2 + (all - d) * layer
        if (layer > 0) printf "ESTIMATE %s %s: %.2f ms per layer and token, %.3g tok/s\n",
          run, phase, layer / $1, $1 * 1000 / total
        else printf "ESTIMATE %s %s: none, the deeper run was not slower\n", run, phase
      }'
  done
done
echo "done: $OUT"
