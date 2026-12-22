#!/bin/bash
# Idle-machine A/B: pre-wave-4 (b0baf18) vs wave-4 (3e025e4) bmllm, plus CPU-only llama-bench (5f5aa6d).
set -u
cd $REPO
S=$SCRATCH/p20
O=$S/idle-gate; mkdir -p $O
for i in $(seq 1 360); do l=$(sysctl -n vm.loadavg | awk '{print $2}'); awk -v a="$l" 'BEGIN{exit !(a<2.0)}' && break; sleep 10; done
echo "start: $(uptime)"
P="$(python3 -c "print(' '.join(['The history of computing spans many decades of innovation in hardware and software design.']*8))")"
for m in smollm2-135m-q4_0 qwen3.5-0.8b-q4_0; do
  for i in 1 2 3 4 5 6 7 8; do
    for v in prew4 w4; do
      $S/bmllm-$v run --model models/$m.gguf --prompt "$P" -n 128 --workers 4 --print-token-ids > $O/$m-$v-$i.out 2>&1
      echo "$m $v $i $(grep -oE 'prefill: [0-9.]+ tok/s \([0-9]+ tokens' $O/$m-$v-$i.out) $(grep -oE 'decode: [0-9.]+' $O/$m-$v-$i.out)"
    done
  done
  echo "$m ids: $(for f in $O/$m-*.out; do grep -m1 '^\[' $f | md5; done | sort | uniq -c | tr '\n' ' ')"
done
echo "mid: $(uptime)"
LB=tools/models/.cache/llama.cpp/build-cpu/bin/llama-bench
for m in smollm2-135m-q4_0 qwen3.5-0.8b-q4_0; do
  $LB -m models/$m.gguf -p 128 -n 128 -t 4 -r 5 -o md > $O/llamabench-$m.md 2>&1
  echo "== llama-bench $m"; grep -E "pp128|tg128" $O/llamabench-$m.md
done
echo "end: $(uptime)"
