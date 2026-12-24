#!/usr/bin/env bash
# Alternating CPU-only speed runs of baremetal.llm and a patched llama-bench.
# usage: tools/loyal/bench.sh MODEL.gguf LLAMA_BENCH OUT_DIR
# OUT_DIR must not exist yet. Run it on an otherwise idle machine.
set -euo pipefail
[ $# = 3 ] || { sed -n 2,4p "$0"; exit 2; }
model=$1 llama_bench=$2 out=$3
ours=${BMLLM:-target/release/bmllm}
mkdir "$out"
run_ours() {
  "$ours" bench --model "$model" --prompt-tokens 32 --gen 16 --ctx 512 --workers "$1" \
    --reps 1 --warmup 0 --backend aarch64 --json "$out/ours-$1-$2.json" > "$out/ours-$1-$2.txt" 2>&1
}
run_llama() {
  "$llama_bench" -m "$model" -p 32 -n 16 -t "$1" -r 1 -o json \
    > "$out/llama-$1-$2.json" 2> "$out/llama-$1-$2.err"
}
for round in 1 2 3; do
  for threads in 4 8 10; do
    if [ $((round % 2)) = 1 ]; then
      run_ours $threads $round; run_llama $threads $round
    else
      run_llama $threads $round; run_ours $threads $round
    fi
  done
done
