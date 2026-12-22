#!/bin/bash
# img.sh TREE(base|p22) NAME MODE("infer"|"bench"|"soak SECONDS") MODEL [extra args]
set -e
W=$WORKTREES; D=$SCRATCH/bm
t=$W/p22; [ "$1" = base ] && t=$W/p22-base
set -- "$t" "$2" "$3" "$4" "${5:-}"
case "$3" in
 bench) m="bmllm.mode=bench bmllm.bench.prompt=512 bmllm.bench.gen=64 bmllm.bench.warmup=1 bmllm.bench.runs=3 bmllm.bench.ctx=1024 bmllm.deadline=150";;
 infer) m="bmllm.mode=infer bmllm.deadline=150";;
 soak*) s=${3#soak }; m="bmllm.mode=soak bmllm.soak=$s bmllm.deadline=$((s+90))";;
esac
cd "$1"; git rev-parse --short HEAD
tools/alioth-bootimg.sh --dtb $SCRATCH/p21/alioth.dtb --out $D/$2.img --cmdline "bmllm.stage=2 bmllm.smp=on bmllm.cpufreq=${CF:-10} bmllm.usb=acm bmllm.smmu=usb-bypass bmllm.failsafe=reset bmllm.wdt=on $m bmllm.model=models/$4.gguf $5" 2>&1 | grep -E ' sha256|error|refus|marker' | sed "s/^/$2 /"
