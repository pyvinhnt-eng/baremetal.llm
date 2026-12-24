#!/usr/bin/env bash
# Does `auto` hold the GPU clock, and who lowers it? First CPU against auto
# (three alternating short runs), then a soak of auto with the GPU clock, the
# phone's own thermal limit on it, CPU clock limits and sensors every second.
# Read only: nothing about heat is changed.
# usage: tools/phase26/gpu-heat-clock.sh TRUNC.gguf OUT_DIR   (SOAK=75)
set -euo pipefail
[ $# = 2 ] || { sed -n 2,7p "$0"; exit 2; }
PROMPT='The city library opens at nine in the morning and closes at eight in the evening. Students often come after school to read, to borrow books and to work on projects together at the long tables near the windows. On weekends there are talks about history, science and music, and anyone can attend without paying. Last month the staff'
. "$(dirname "$0")/gpu-common.sh"
start "$2"
push_model "$1"
model=$(basename "$1")
auto='--context 256 --prefill-backend auto --decode-backend auto'
sample() {
  adb shell "su -c 'k=/sys/class/kgsl/kgsl-3d0; c=/sys/devices/system/cpu
    echo mhz \$((\$(cat \$k/gpuclk)/1000000)) limit \$((\$(cat \$k/max_gpuclk)/1000000)) level \$(cat \$k/thermal_pwrlevel) \
cpu4 \$(cat \$c/cpu4/cpufreq/scaling_cur_freq)/\$(cat \$c/cpu4/cpufreq/scaling_max_freq) \
cpu7 \$(cat \$c/cpu7/cpufreq/scaling_cur_freq)/\$(cat \$c/cpu7/cpufreq/scaling_max_freq)
    for z in /sys/class/thermal/thermal_zone*; do t=\$(cat \$z/type); case \$t in gpuss*|*skin*|*xo*|*quiet*|battery|conn*|*therm-usr) echo \$t \$(cat \$z/temp);; esac; done'" \
    </dev/null 2>/dev/null | tr -d '\r' | tr '\n' ' '
  echo
}
for rep in 1 2 3; do
  run_stats "cpu-$rep" "$model" 24 --context 256 --affinity fast
  run_stats "auto-$rep" "$model" 24 $auto
  on_gpu "auto-$rep"
  same_tokens cpu-1 "auto-$rep"
done
echo "== soak"
adb shell "cd $DIR && ./bmllm run --model $model --prompt '$PROMPT' -n 97 --print-token-ids --soak ${SOAK:-75} $auto" \
  </dev/null >"$OUT/soak.txt" 2>&1 &
pid=$!
while kill -0 "$pid" 2>/dev/null; do
  sample >>"$OUT/samples.txt"
  sleep 1
done
wait "$pid" || echo "soak: failed or stopped; see $OUT/soak.txt"
grep '^soak' "$OUT/soak.txt" || true
awk 'NR % 5 == 1' "$OUT/samples.txt" | cut -c1-420
echo "done: $OUT"
