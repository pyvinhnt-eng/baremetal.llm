#!/bin/bash
# ab.sh TAG ROUNDS BIN... : rotate binaries, 512-token prefill, 16 generated
S=${S:?set S to the folder with the binaries}; T=$1; N=$2; shift 2; B=("$@"); O=$S/$T; mkdir -p $O
a(){ adb -s device-A "$@"; }; M=${M:-qwen3.5-0.8b-q4_k_m.gguf}
for b in "${B[@]}"; do a push $S/$b /data/local/tmp/p23/ >/dev/null; done
for p in $(seq 1 $N); do k=$((p % ${#B[@]})); for i in $(seq 0 $((${#B[@]}-1))); do b=${B[$(((i+k) % ${#B[@]}))]}
 a shell "cd /data/local/tmp/p23; chmod +x $b; taskset f0 ./$b bench --model $M --prompt-tokens 512 --gen 16 --ctx 1024 --workers 4 --reps 1 --warmup 0 --repack --json t.json >/dev/null 2>&1; cat t.json; rm t.json" > $O/$b-$p.json; sleep 3; done; done
python3 - $O $N "${B[@]}" <<'P'
import json,sys,statistics as st
O,n,B=sys.argv[1],int(sys.argv[2]),sys.argv[3:]
G={}
for b in B:
  r=[json.load(open(f'{O}/{b}-{p}.json'))['runs'][0] for p in range(1,n+1)]
  q=[512e9/x['prefill_ns'] for x in r]; G[b]=[x['generated'] for x in r]
  print(b,'prefill',' '.join('%.1f'%x for x in q),'median %.1f'%st.median(q))
print('same tokens:',all(G[b]==G[B[0]] for b in B))
P
