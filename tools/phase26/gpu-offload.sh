#!/usr/bin/env bash
# bmllm --gpu on the phone: SmolLM2 Q4_0 with --gpu-check, then plain and GPU
# speed for SmolLM2 and TinyLlama Q4_0. Under 3 minutes once the models
# are on the phone (estimate, not measured). Refuses a sleeping phone and
# removes the files it pushed when it ends.
# usage: tools/phase26/gpu-offload.sh SMOLLM2.gguf TINYLLAMA.gguf OUT_DIR
set -euo pipefail
[ $# = 3 ] || { sed -n 2,7p "$0"; exit 2; }
. "$(dirname "$0")/gpu-common.sh"
start "$3"
push_model "$1"
push_model "$2"
smol=$(basename "$1") tiny=$(basename "$2")

# Q4_0 is slower on the GPU: --gpu-all is for the correctness check and to
# have a measured end-to-end figure.
run smol-cpu8 "$smol" 8
run smol-check "$smol" 8 --gpu-all --gpu-check
on_gpu smol-check
same_tokens smol-cpu8 smol-check
run smol-cpu "$smol" 32
run smol-gpu "$smol" 32 --gpu-all --gpu-max-clock
on_gpu smol-gpu
same_tokens smol-cpu smol-gpu
sleep 10
run tiny-cpu "$tiny" 16
run tiny-gpu "$tiny" 16 --gpu-all --gpu-max-clock
on_gpu tiny-gpu
same_tokens tiny-cpu tiny-gpu
echo "done: $OUT"
