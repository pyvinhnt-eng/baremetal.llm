#!/usr/bin/env bash
# CPU against Adreno OpenCL with one llama-bench binary, on the phone.
# Needs the owner's approval for the session. Reads temperatures, changes no
# setting, and removes its own directory at the end.
#
#   SERIAL=... BENCH=<llama-bench built with GGML_OPENCL> OUT=<dir> \
#       tools/bench/android-llamacpp-gpu.sh model.gguf...
set -euo pipefail
: "${SERIAL:?}" "${BENCH:?}" "${OUT:?}"
[ $# -gt 0 ] || { echo "no model given" >&2; exit 2; }
DIR=/data/local/tmp/bmllm-gpu2
sh_() { adb -s "$SERIAL" shell "$@"; }
sh_ "mkdir $DIR" # fails if it exists: never reuse or delete another's files
trap 'sh_ "rm -rf $DIR"' EXIT
mkdir -p "$OUT"
adb -s "$SERIAL" push "$BENCH" "$DIR/llama-bench" >/dev/null

# run <seconds> <args>: starts below 50 C; killed at 65 C GPU, 80 C CPU core, or
# after the time.
cat >"$OUT/run.sh" <<'P'
hot() { m=0; g=0; for z in /sys/class/thermal/thermal_zone*; do
  case $(cat $z/type 2>/dev/null) in gpuss*usr) t=$(cat $z/temp 2>/dev/null); [ "${t:-0}" -gt $g ] && g=$t;;
  cpu-*usr) t=$(cat $z/temp 2>/dev/null); [ "${t:-0}" -gt $m ] && m=$t;; esac
done; }
limit=$1; shift; n=0
hot; [ $m -gt 0 ] && [ $g -gt 0 ] || { echo "no readable temperature"; exit 3; }
while [ $m -ge 50000 ] || [ $g -ge 50000 ]; do sleep 2; hot; n=$((n+1)); [ $n -lt 45 ] || { echo "too hot to start"; exit 3; }; done
echo "start_mC cpu $m gpu $g"
LD_LIBRARY_PATH=/vendor/lib64 ./llama-bench "$@" & p=$!
end=$(($(date +%s)+limit)); mm=0; mg=0
while kill -0 $p 2>/dev/null; do
  hot; [ $m -gt $mm ] && mm=$m; [ $g -gt $mg ] && mg=$g
  if [ $g -ge 65000 ] || [ $m -ge 80000 ]; then echo "STOPPED at cpu $m gpu $g mC"; kill -9 $p; break; fi
  if [ $(date +%s) -ge $end ]; then echo "STOPPED after $limit s"; kill -9 $p; break; fi
  sleep 0.3
done
wait $p; echo "exit $? max_mC cpu $mm gpu $mg"
P
adb -s "$SERIAL" push "$OUT/run.sh" "$DIR/run.sh" >/dev/null
sh_ "chmod 755 $DIR/llama-bench"
sh_ "cd $DIR && LD_LIBRARY_PATH=/vendor/lib64 ./llama-bench --list-devices" 2>&1 | tee "$OUT/devices.txt"

for model in "$@"; do
  name=$(basename "$model" .gguf)
  adb -s "$SERIAL" push "$model" "$DIR/m.gguf" >/dev/null
  for where in cpu gpu; do
    # "-dev none": with -ngl 0 alone large batches may still go to the GPU.
    if [ $where = cpu ]; then a="-dev none -ngl 0"; else a="-ngl 99"; fi
    sh_ "cd $DIR && sh run.sh 100 -m m.gguf $a -t 4 -C 0xf0 -p 32,128,512 -n 32 -r 3 -o md" \
      >"$OUT/$name-$where.txt" 2>&1 || true
    echo "== $name $where"; grep -E '^\||STOPPED|exit|start_mC|hot|rror' "$OUT/$name-$where.txt" || tail -5 "$OUT/$name-$where.txt"
  done
done
