#!/bin/bash
S=$SCRATCH/p20; M=$REPO
for round in 1 2; do for tree in pre post; do
  d=$M; [ $tree = pre ] && d=$S/pre-w4
  (cd $d && tools/qemu-qwen35.sh > $S/qemu-ab-$tree-$round.log 2>&1)
  p=$(grep -a '^BMLLM: PROFILE mode=infer' $d/target/qemu-qwen35/qemu.log | head -1)
  echo "$tree $round load=$(sysctl -n vm.loadavg | awk '{print $2}') $(echo "$p" | python3 -c '
import sys,json,re
l=sys.stdin.read(); j=json.loads(l[l.index("{"):])
ln=j["layer_ns"]; lc=j["layer_calls"]
print("prefill_ms=%.0f decode_tokens=%s per_call_ms=%.1f final=%s" % (j["prefill_ns"]/1e6, j["decode_tokens"], sum(ln)/sum(lc)/1e6, "PASS" if "PASS" in open("'$S'/qemu-ab-'$tree'-'$round'.log").read() else "FAIL"))')"
done; done
