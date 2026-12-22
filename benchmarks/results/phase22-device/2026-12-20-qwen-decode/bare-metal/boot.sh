#!/bin/bash
# alternating boots, each from a cool start
cd $WORKTREES/p22; S=$SCRATCH/bm
export PATH=$HOME/Library/Android/sdk/platform-tools:$PATH
for i in "$@"; do
  img=${i%%:*}; n=${i##*:}
  for t in $(seq 1 30); do
    if ! adb devices | grep -q '^device-A[[:space:]]*device'; then
      [ $((t%4)) = 0 ] && perl -e 'alarm 10; exec @ARGV' adb -s adb-device-A-r6VC2t._adb-tls-connect._tcp shell 'svc usb resetUsbGadget' 2>/dev/null
      sleep 5; T=0; continue
    fi
    T=$(adb -s device-A shell '/debug_ramdisk/su -c "cat /sys/class/thermal/thermal_zone*/temp"' 2>/dev/null | awk '$1<150000&&$1>m{m=$1}END{print m+0}')
    U=$(adb -s device-A shell 'cut -d. -f1 /proc/uptime' | tr -d '\r')
    [ "${T:-0}" -gt 0 ] && [ "$T" -lt 40000 ] && [ "${U:-0}" -gt 30 ] && break; sleep 5
  done
  [ "${T:-0}" -gt 0 ] || { echo "STOP: phone not reachable over USB"; exit 1; }
  echo "== $img run $n start_hottest_mc=$T battery_dC=$(adb -s device-A shell dumpsys battery | awk '/temperature/{print $2}' | tr -d "\r") $(date +%T)"
  tools/alioth-run.sh $S/$img.img --log $S/$img-r$n.log 2>&1 | tail -1
  grep -aE 'BENCH|REPACK|prefill|decode|TIMINGS|INFER [PF]|MEMPROBE [rl]|THERMAL|SOAK [A-Z]|SOAK start|SOAK done' $S/$img-r$n.log | cut -c1-230; grep -a 'cpufreq summary' $S/$img-r$n.log
done
