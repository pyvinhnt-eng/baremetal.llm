#!/bin/bash
# usage: icount.sh <tree> <smp> <tag>  -- deterministic (instruction-counted) QEMU Qwen3.5 infer run
set -u
tree=$1; smp=$2; tag=$3; S=$SCRATCH/p20
cd "$tree"
work=$S/icount-$tag; rm -rf $work; mkdir -p $work
sum=$(shasum -a 256 models/qwen3.5-0.8b-q4_0.gguf | awk '{print $1}')
printf '%s  qwen.gguf\n' "$sum" > $work/sha
tools/mkdisk.sh $work/disk.raw --size-mib 600 --add models/qwen3.5-0.8b-q4_0.gguf models/qwen.gguf --add $work/sha models/qwen.gguf.sha256 >/dev/null
export BMLLM_MODEL_PATH=models/stories15M-q4_0.gguf
img=$(kernel/mkimage.sh --features embed-model | tail -n 1)
cp "$img" $work/kernel.img
timeout 1800 qemu-system-aarch64 -M virt,gic-version=3 -cpu cortex-a76 -smp $smp -m 4G -nographic \
  -icount shift=0 -kernel $work/kernel.img \
  -append "bmllm.mode=infer bmllm.thermal=allow-nosensor bmllm.prompt=fox bmllm.model=models/qwen.gguf" \
  -global virtio-mmio.force-legacy=false -drive if=none,file=$work/disk.raw,format=raw,id=d0 \
  -device virtio-blk-device,drive=d0 </dev/null > $work/qemu.log 2>&1
python3 - $work/qemu.log $tag <<'PY'
import json,sys
t=open(sys.argv[1],errors='replace').read()
l=[x for x in t.splitlines() if 'PROFILE mode=infer' in x]
if not l: print(sys.argv[2],"no PROFILE"); sys.exit()
j=json.loads(l[0][l[0].index('{'):])
ln,lc=j["layer_ns"],j["layer_calls"]
print(f'{sys.argv[2]}: prefill_ms={j["prefill_ns"]/1e6:.1f} decode_tokens={j["decode_tokens"]} calls={lc[0]} per_call_ms={sum(ln)/sum(lc)/1e6:.3f} result={"PASS" if "BMLLM: INFER PASS" in t else "FAIL/stop"}')
PY
