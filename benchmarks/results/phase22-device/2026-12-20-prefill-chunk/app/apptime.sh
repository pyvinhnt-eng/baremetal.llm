#!/bin/bash
# apptime.sh OUT ORDER... : install each app version (install -r, data kept), time the chat path
S=${S:?}; O=$1; shift; mkdir -p $O; a(){ adb -s device-A "$@"; }
a install -r $S/apk/test.apk >/dev/null
i=0; for v in "$@"; do i=$((i+1)); a install -r $S/apk/app-$v.apk | tail -1
 for m in qwen3.5-0.8b-q4_k_m smollm2-135m-instruct-q8_0; do a logcat -c
  a shell am instrument -w -e only chatPrefillTiming -e timing 1 -e timing_runs ${RUNS:-3} -e model /data/local/tmp/p23/$m.gguf org.baremetal.llm.test/org.baremetal.llm.bench.BenchInstrumentation > $O/$i-$v-$m.inst
  a logcat -d -s bmllm-timing:I > $O/$i-$v-$m.log; sleep 5; done; done
