#!/usr/bin/env bash
# Heat: decode repeated for 5 minutes on one truncated Loyal file, first the
# CPU on the fast cores, then CPU and GPU shared as `auto` does. Every 30 s:
# decode tok/s, the GPU clock and the hottest GPU and CPU sensors. A run is
# stopped at 65 C on a GPU sensor (bmllm itself also turns its GPU off there).
# Each run starts below 45 C (waiting at most 5 minutes). About 11 to 20
# minutes in all (estimate, not measured). THE TEXT IS MEANINGLESS.
# usage: tools/phase26/gpu-soak.sh TRUNC.gguf OUT_DIR   (SECONDS_EACH=300)
set -euo pipefail
[ $# = 2 ] || { sed -n 2,9p "$0"; exit 2; }
PROMPT='The city library opens at nine in the morning and closes at eight in the evening. Students often come after school to read, to borrow books and to work on projects together at the long tables near the windows. On weekends there are talks about history, science and music, and anyone can attend without paying. Last month the staff'
. "$(dirname "$0")/gpu-common.sh"
start "$2"
push_model "$1"
model=$(basename "$1")
trap 'adb shell pkill bmllm </dev/null >/dev/null 2>&1 || true; cleanup' EXIT

# "GPU CPU": the hottest sensor of each, millidegrees.
temps() {
  adb shell 'for z in /sys/class/thermal/thermal_zone*; do
      echo "$(cat $z/type) $(cat $z/temp)"; done 2>/dev/null' </dev/null | tr -d '\r' |
    awk '$1 ~ /^gpuss/ && $2 > g { g = $2 } $1 ~ /^cpu/ && $2 > c { c = $2 }
      END { print g + 0, c + 0 }'
}
mhz() {
  adb shell "su -c 'cat /sys/class/kgsl/kgsl-3d0/gpuclk'" </dev/null 2>/dev/null | tr -d '\r' |
    awk '{ print int($1 / 1000000) }'
}

soak() { # label [options...]
  local label=$1 pid seen=0 n g c waited=0
  shift
  awake
  while read -r g c <<<"$(temps)" && [ "$g" -ge 45000 ] && [ "$waited" -lt "${COOL:-300}" ]; do
    sleep 10
    waited=$((waited + 10))
  done
  echo "== $label (starts at GPU $g, CPU $c mC)"
  adb shell "cd $DIR && ./bmllm run --model $model --prompt '$PROMPT' -n 97 --context 256 --print-token-ids --soak ${SECONDS_EACH:-300} $*" \
    </dev/null >"$OUT/$label.txt" 2>&1 &
  pid=$!
  : >"$OUT/$label.temps"
  while kill -0 "$pid" 2>/dev/null; do
    read -r g c <<<"$(temps)"
    [ "$g" -gt 0 ] || { echo "$label: no GPU sensor, stopping"; g=65000; }
    f=$(mhz)
    echo "$g $c ${f:-?}" >>"$OUT/$label.temps"
    n=$(grep -c '^soak:' "$OUT/$label.txt" || true)
    if [ "$n" -gt "$seen" ]; then
      grep '^soak:' "$OUT/$label.txt" | tail -n $((n - seen)) | tr -d '\r' |
        sed "s/\$/ | GPU $g mC ${f:-?} MHz, CPU $c mC/" | tee -a "$OUT/soak.txt" |
        sed "s/^/$label /"
      seen=$n
    fi
    if [ "$g" -ge 65000 ]; then
      echo "$label: stopped, GPU sensor at $g mC" | tee -a "$OUT/soak.txt"
      adb shell pkill bmllm </dev/null || true
      break
    fi
    sleep "${POLL:-3}"
  done
  wait "$pid" || echo "$label: ended with an error or was stopped; see $OUT/$label.txt"
  # A window that closed after the last poll.
  grep '^soak:' "$OUT/$label.txt" | tail -n +$((seen + 1)) | tr -d '\r' | sed "s/^/$label /" || true
  awk '$1 > g { g = $1 } $2 > c { c = $2 } END { print "hottest: GPU", g, "mC, CPU", c, "mC" }' \
    "$OUT/$label.temps"
}

soak cpu --affinity fast
soak shared --affinity fast --prefill-backend auto --decode-backend auto
echo "done: $OUT"
