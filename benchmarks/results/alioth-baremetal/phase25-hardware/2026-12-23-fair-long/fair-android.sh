#!/bin/bash
# usage: fair-android.sh OUTDIR short|soak10|soak30
# Phone in Android. Clock limits are sysfs writes that a restart clears; they
# are also restored at the end. Nothing is flashed.
set -u
D=<adb-serial>; O=$1; W=$2; mkdir -p "$O"; T=/data/local/tmp/fair
P=<repo>
MODEL=<main-checkout>/models/qwen3.5-0.8b-q4_k_m.gguf
sh_() { adb -s $D shell "$@"; }
root() { adb -s $D shell "/debug_ramdisk/su -c '$1'"; }
F=/sys/devices/system/cpu/cpufreq
for i in $(seq 1 120); do [ "$(sh_ getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && break; sleep 2; done
root id | grep -q uid=0 || { echo "no root"; exit 1; }
sh_ mkdir -p $T
push() { a=$(shasum -a 256 "$1" | cut -d' ' -f1); b=$(sh_ "sha256sum $T/$2 2>/dev/null" | cut -d' ' -f1); [ "$a" = "$b" ] || adb -s $D push "$1" $T/$2 >/dev/null; b=$(sh_ "sha256sum $T/$2" | cut -d' ' -f1); [ "$a" = "$b" ] || { echo "hash mismatch $2"; exit 1; }; echo "$a $2" >> "$O/hashes.txt"; }
push $P/target/aarch64-linux-android/release/bmllm bmllm; push $P/target/llama-android/bin/llama-bench llama-bench; push $MODEL model.gguf
sh_ chmod 755 $T/bmllm $T/llama-bench
caps() { cat <<E | adb -s $D shell /debug_ramdisk/su -c sh
echo $1 > $F/policy0/scaling_max_freq; echo $2 > $F/policy4/scaling_max_freq; echo $3 > $F/policy7/scaling_max_freq
echo $4 > $F/policy0/scaling_min_freq; echo $5 > $F/policy4/scaling_min_freq; echo $6 > $F/policy7/scaling_min_freq
E
}
orig=$(root "cat $F/policy0/scaling_max_freq $F/policy4/scaling_max_freq $F/policy7/scaling_max_freq $F/policy0/scaling_min_freq $F/policy4/scaling_min_freq $F/policy7/scaling_min_freq" | tr -d '\r' | tr '\n' ' ')
echo "original limits: $orig" | tee "$O/clocks.txt"
root "cat $F/policy4/scaling_available_frequencies $F/policy7/scaling_available_frequencies" >> "$O/clocks.txt"
trap 'caps $orig; echo restored' EXIT
state() { root "echo cur \$(cat $F/policy0/scaling_cur_freq $F/policy4/scaling_cur_freq $F/policy7/scaling_cur_freq) max \$(cat $F/policy0/scaling_max_freq $F/policy4/scaling_max_freq $F/policy7/scaling_max_freq); for q in /sys/class/devfreq/*l3*/cur_freq /sys/class/devfreq/*ddr*/cur_freq; do [ -r \$q ] && echo \$q \$(cat \$q); done; for z in /sys/class/thermal/thermal_zone*; do t=\$(cat \$z/type); case \$t in cpu-1-*|cpu-0-0*) echo \$t \$(cat \$z/temp);; esac; done" | tr -d '\r' | tr '\n' ' '; echo; }
cool() { for i in $(seq 1 60); do m=$(root "cat /sys/class/thermal/thermal_zone*/type /dev/null" >/dev/null; state | grep -oE 'cpu-1-[0-9]-usr [0-9]+' | awk '{print $2}' | sort -n | tail -1); [ -n "$m" ] && [ "$m" -lt 45000 ] && break; sleep 5; done; echo "start hottest=$m"; }
run() { n=$1; shift; { cool; state; } > "$O/$n.state"; sh_ "cd $T && taskset f0 $*" > "$O/$n.txt" 2>&1; echo "exit $?" >> "$O/$n.txt"; state >> "$O/$n.state"; echo "$n done"; }
if [ "$W" = short ]; then
  caps 614400 1056000 1190400 614400 1056000 1190400; state | tee -a "$O/clocks.txt"
  for r in 1 2; do for c in 32:64 128:64 512:64 2048:32; do p=${c%:*}; g=${c#*:}
    a() { run bmllm-p$p-r$r ./bmllm bench --model model.gguf --prompt-tokens $p --gen $g --ctx 4096 --reps 3 --warmup 1 --workers 4 --backend aarch64; }
    b() { run llama-p$p-r$r ./llama-bench -m model.gguf -p $p -n $g -r 3 -t 4 -o md; }
    if [ $r = 1 ]; then a; b; else b; a; fi
  done; done
else
  n=${W#soak}; caps 1248000 1766400 1977600 300000 710400 844800; state | tee -a "$O/clocks.txt"
  reps=$((n*60*36/64))
  ( while true; do echo "$(date +%s) $(state)"; sleep 10; done ) > "$O/$W-trace.txt" & TR=$!
  run $W-bmllm ./bmllm bench --model model.gguf --prompt-tokens 32 --gen 64 --ctx 512 --reps $reps --warmup 0 --workers 4 --backend aarch64
  sleep 120
  run $W-llama ./llama-bench -m model.gguf -p 0 -n 64 -r $reps -t 4 -o jsonl
  kill $TR
fi
echo "FAIR $W FINISHED"
