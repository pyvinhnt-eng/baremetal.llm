#!/usr/bin/env bash
# Host regression check for the sampled (non-greedy) decode path: 200 tokens of
# SmolLM2-135M-Instruct Q4_0 at temperature 0.7, seed 3, one worker, on a
# 20x-repeated fox prompt. The MD5 of the printed token-id line must match the
# reference recorded when the aarch64 kernels were last changed (b307464).
# Any change means sampling or numerics changed and needs explaining.
#
# usage: tools/check-sampled-hash.sh   (builds the hosted CLI in release)
set -euo pipefail
cd "$(dirname "$0")/.."
WANT="148182f7f7f9d57432a06f48f07ecf87"
# Greedy decoding gives the same tokens on x86-64, but its rounding differs in
# the last bits, and sampling takes another token after 70 (seen 2026-12-24).
case "$(uname -m)" in
  arm64 | aarch64) ;;
  *) echo "SKIP: the reference is for ARM, this is $(uname -m)"; exit 0 ;;
esac
MODEL="models/smollm2-135m-instruct-q4_0.gguf"
[ -f "$MODEL" ] || { echo "SKIP: $MODEL missing (run tools/models/fetch.sh)"; exit 0; }
cargo build -q --release -p platform-hosted
LONG=$(python3 -c "print(' '.join(['The quick brown fox jumps over the lazy dog.']*20))")
GOT=$(target/release/bmllm run --model "$MODEL" --prompt "$LONG" -n 200 --temp 0.7 --seed 3 \
  --workers 1 --print-token-ids 2>/dev/null | head -1 | { md5sum 2>/dev/null || md5; } | awk '{print $1}')
if [ "$GOT" = "$WANT" ]; then echo "PASS sampled hash $GOT"; else echo "FAIL sampled hash got $GOT want $WANT"; exit 1; fi
