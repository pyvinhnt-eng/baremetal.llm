#!/usr/bin/env bash
# Build the Phase 22 fixed-token-id llama.cpp runner against the pinned
# CPU-only llama.cpp build (read-only; nothing is downloaded or built there).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
PROJECT_NAME="$(basename "$(dirname "$ROOT")")"
ORCA_ROOT="$(cd "$ROOT/../../.." && pwd)"

# Pinned CPU-only build in the main Orca project checkout.  An explicit
# PHASE22_LLAMACPP_DIR may point at the same layout for tests.
LLAMA_DIR="${PHASE22_LLAMACPP_DIR:-$ORCA_ROOT/projects/$PROJECT_NAME/tools/models/.cache/llama.cpp}"
# PHASE22_LLAMACPP_BUILD and PHASE22_LLAMACPP_OUT select another build of the
# same commit, e.g. one limited to the POCO F3's instruction set:
#   cmake -S <llama.cpp> -B <build> -DCMAKE_BUILD_TYPE=Release \
#     -DGGML_NATIVE=OFF -DGGML_CPU_ARM_ARCH=armv8.2-a+dotprod+fp16 \
#     -DGGML_METAL=OFF -DGGML_ACCELERATE=OFF -DGGML_BLAS=OFF
#   cmake --build <build> --target llama
BIN_DIR="${PHASE22_LLAMACPP_BUILD:-$LLAMA_DIR/build-cpu}/bin"
SRC="$ROOT/tools/bench/llamacpp_tokens.c"
OUT_DIR="$ROOT/target"
OUT="${PHASE22_LLAMACPP_OUT:-$OUT_DIR/llamacpp-tokens}"

if [ ! -f "$LLAMA_DIR/include/llama.h" ] || [ ! -d "$LLAMA_DIR/ggml/include" ]; then
    echo "build-llamacpp-tokens: error: pinned llama.cpp headers missing under $LLAMA_DIR (expected include/llama.h and ggml/include); this script does not download or build llama.cpp" >&2
    exit 2
fi

LIB=""
for candidate in "$BIN_DIR/libllama.dylib" "$BIN_DIR/libllama.so"; do
    if [ -e "$candidate" ]; then
        LIB="$candidate"
        break
    fi
done
if [ ! -e "$LIB" ]; then
    echo "build-llamacpp-tokens: error: pinned CPU-only llama.cpp build missing at $BIN_DIR (expected libllama.dylib or libllama.so); this script does not download or build llama.cpp" >&2
    exit 2
fi

if ! COMMIT="$(git -C "$LLAMA_DIR" rev-parse HEAD 2>/dev/null)" || [ -z "$COMMIT" ]; then
    echo "build-llamacpp-tokens: error: cannot read llama.cpp commit from $LLAMA_DIR (not a git checkout?)" >&2
    exit 2
fi

mkdir -p "$OUT_DIR"
clang -O2 -std=c11 -Wall -Wextra -Werror \
    -DLLAMACPP_COMMIT="\"$COMMIT\"" \
    -I"$LLAMA_DIR/include" -I"$LLAMA_DIR/ggml/include" \
    "$SRC" -o "$OUT" \
    -L"$BIN_DIR" -lllama -lggml-base -Wl,-rpath,"$BIN_DIR"

echo "build-llamacpp-tokens: built $OUT"
echo "build-llamacpp-tokens: llama.cpp commit $COMMIT"
