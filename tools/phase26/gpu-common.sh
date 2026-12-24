# Shared by gpu-offload.sh and gpu-loyal.sh. Run on the Mac with the phone on
# adb (ANDROID_SERIAL picks one of several). Writes only under $DIR on the
# phone and OUT on the Mac; the files pushed are removed again on exit.
DIR=/data/local/tmp/p26
BIN=${BIN:-${BMLLM:-target/aarch64-linux-android/release/bmllm}}
PROMPT=${PROMPT:-Once upon a time}
PUSHED=()

# No grep -q in pipes: it closes them early, which pipefail reports as failure.
is_awake() {
  adb shell dumpsys power </dev/null | tr -d '\r' | grep 'mWakefulness=Awake' >/dev/null
}
# Wakes the screen (no unlocking) and looks again before giving up.
awake() {
  is_awake && return
  echo "waking the phone"
  adb shell input keyevent KEYCODE_WAKEUP </dev/null || true
  sleep 1
  is_awake || {
    echo "the phone is not awake (or not reachable): wake and unlock it, then rerun"
    exit 1
  }
}

# Clocks, about twice a second while something else runs: the GPU's (read as
# root) and each CPU core's (no root needed). Nothing is written.
SAMPLER=
clock_start() { # out-file
  (while :; do
    adb shell "su -c 'cat /sys/class/kgsl/kgsl-3d0/gpuclk'" </dev/null 2>/dev/null |
      tr -d '\r' | sed 's/^/gpu /'
    echo "cpu $(adb shell 'cat /sys/devices/system/cpu/cpu[0-7]/cpufreq/scaling_cur_freq' \
      </dev/null 2>/dev/null | tr -d '\r' | tr '\n' ' ')"
    sleep 0.3
  done) >"$1" &
  SAMPLER=$!
}

clock_stop() { # out-file
  [ -n "$SAMPLER" ] || return 0
  kill "$SAMPLER" 2>/dev/null || true
  wait "$SAMPLER" 2>/dev/null || true
  SAMPLER=
  awk '$1 == "gpu" && $2 ~ /^[0-9]+$/ { n++; g[int($2 / 1e6)]++ }
    $1 == "cpu" && NF == 9 { m++; for (i = 2; i <= 9; i++) c[i] += $i }
    END {
      printf "clock: GPU MHz (samples)"
      for (f in g) printf " %d (%d)", f, g[f]
      if (!n) printf " none"
      printf "; CPU cores 0-7 mean MHz"
      for (i = 2; m && i <= 9; i++) printf " %d", c[i] / m / 1000
      print ""
    }' "$1"
}

cleanup() {
  [ -z "$SAMPLER" ] || kill "$SAMPLER" 2>/dev/null || true
  local f
  for f in ${PUSHED[@]+"${PUSHED[@]}"}; do
    adb shell rm -f "$DIR/$f" </dev/null || echo "could not remove $DIR/$f from the phone"
  done
}

put() { # host-path name-on-phone
  PUSHED+=("$2") # first, so that a partial push is removed too
  adb push "$1" "$DIR/$2" >/dev/null
}

start() { # out-dir
  OUT=$1
  [ -f "$BIN" ] || { echo "no binary at $BIN (docs/phase26/GPU-OFFLOAD.md)"; exit 2; }
  awake
  mkdir "$OUT"
  trap cleanup EXIT
  trap 'exit 130' INT TERM
  adb shell mkdir -p "$DIR"
  put "$BIN" "${NAME:-bmllm}"
  adb shell chmod 755 "$DIR/${NAME:-bmllm}"
}

# A file already on the phone with that size is used and left there.
push_model() { # host-path
  local name want have
  name=$(basename "$1")
  want=$(wc -c <"$1" | tr -d ' ')
  have=$(adb shell "stat -c %s $DIR/$name 2>/dev/null" </dev/null | tr -d '\r' || true)
  [ "$have" = "$want" ] || put "$1" "$name"
}

run() { # label model tokens [options...]
  local label=$1 model=$2 n=$3 status=0
  shift 3
  echo "== $label"
  awake
  [ "${SAMPLE:-0}" != 1 ] || clock_start "$OUT/$label.clock"
  adb shell "cd $DIR && ./bmllm run --model $model --prompt '$PROMPT' -n $n --print-token-ids $*" \
    </dev/null >"$OUT/$label.txt" 2>&1 || status=$?
  clock_stop "$OUT/$label.clock"
  tr -d '\r' <"$OUT/$label.txt" | grep -E '^(gpu|prefill:|decode:)' || true
  if [ "$status" != 0 ]; then
    echo "$label: exit $status; see $OUT/$label.txt"
    return 1
  fi
}

same_tokens() { # label label
  local a b
  a=$(grep '^\[' "$OUT/$1.txt" | tr -d '\r')
  b=$(grep '^\[' "$OUT/$2.txt" | tr -d '\r')
  if [ -n "$a" ] && [ "$a" = "$b" ]; then
    echo "tokens: $1 = $2"
  else
    echo "tokens: $1 and $2 DIFFER"
    exit 1
  fi
}

# A --gpu run that fell back to the CPU proves nothing about the GPU.
on_gpu() { # label
  tr -d '\r' <"$OUT/$1.txt" | grep '^gpu: calls=[1-9].*off=false' >/dev/null || {
    echo "$1: NOT a GPU run (see the gpu: lines)"
    exit 1
  }
}

# Run with --gpu-stats and fetch the JSON as $OUT/label.json.
run_stats() { # label model tokens [options...]
  local label=$1
  PUSHED+=("$label.json")
  run "$@" --gpu-stats "$label.json"
  adb shell cat "$DIR/$label.json" </dev/null | tr -d '\r' >"$OUT/$label.json"
}
