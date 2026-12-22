#!/bin/bash
# tri.sh TAG PAIRS NEWBIN : old / new / llama.cpp, rotating order, 32-token prompt, 64 generated
W=$SCRATCH/qd; O=$W/$1; mkdir -p $O; a(){ adb -s device-A "$@"; }
M=qwen3.5-0.8b-q4_k_m.gguf
ours(){ a shell "cd /data/local/tmp/p23; taskset f0 ./$1 bench --model $M --prompt-tokens 512 --gen 64 --ctx 1024 --workers 4 --reps 1 --warmup 0 --repack --json t.json >/dev/null 2>&1; cat t.json; rm t.json" > $2; }
for p in $(seq 1 $2); do case $((p%3)) in 1) o="old new llama";; 2) o="new llama old";; 0) o="llama old new";; esac
 for v in $o; do case $v in old) ours bmllm-new $O/old-$p.json;; new) ours $3 $O/new-$p.json;;
 llama) a shell "cd /data/local/tmp/p23; taskset f0 ./llamacpp-tokens --model $M --tokens-file qwen3.5-0.8b-q4_k_m.ids --context 1024 --threads 4 --gen 64 --warmup 0 2>/dev/null" > $O/llama-$p.json;; esac; sleep 2; done; done
python3 - $O $2 <<'P'
import json,sys,statistics as s
O,n=sys.argv[1],int(sys.argv[2]); R={k:[] for k in('old','new','llama')}; G={}; Q={}
for p in range(1,n+1):
    for k in R:
        d=json.load(open(f'{O}/{k}-{p}.json')); d=d['runs'][0] if k!='llama' else d
        R[k].append(1e9/s.median(d['token_latencies_ns'])); Q.setdefault(k,[]).append(512e9/d['prefill_ns']); G.setdefault(k,[]).append(d['generated'])
for k in R: print(k,' '.join('%.1f'%x for x in R[k]),'median %.1f'%s.median(R[k]))
for x,y in(('new','old'),('new','llama')): r=[a/b for a,b in zip(R[x],R[y])]; print(x+'/'+y,'%.3f (%.3f-%.3f)'%(s.median(r),min(r),max(r)))
[print('reading',k,' '.join('%.1f'%x for x in Q[k])) for k in Q]
print('old/new text identical:',all(a==b for a,b in zip(G['old'],G['new'])))
P
