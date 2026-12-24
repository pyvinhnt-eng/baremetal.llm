#!/usr/bin/env bash
# Fetch TinyStories/TinyLlama/SmolLM2 weights and convert them to GGUF with
# llama.cpp at a pinned commit. Heavy artifacts stay in git-ignored paths:
#   tools/models/.cache/  (llama.cpp checkout/build, HF files, f16 cache, venv)
#   models/               (published GGUFs; only models/README.md is tracked)
#
# usage: tools/models/fetch.sh [--force] [--with-f16] [--with-lfm3]
#   --with-f16  also publish the large F16 GGUFs to models/ (TinyStories F16
#               is always published; large-model F16 is optional)
#   --with-lfm3 also fetch LFM3-Omni-2B Q4_0 (1.0 GB, LFM Open License 1.0)
set -euo pipefail
cd "$(dirname "$0")/../.."

LLAMA_CPP_COMMIT="5f5aa6d05823365c1a1334eec8da508204b94742"
LLAMA_CPP_URL="https://github.com/ggml-org/llama.cpp.git"
TINYLLAMAS_REVISION="99dd1a73db5a37100bd4ae633f4cfce6560e1567"
TINYLLAMA_REVISION="fe8a4ea1ffedaf415f4da2f062534de366a451e6"
SMOLLM2_REVISION="93efa2f097d58c2a74874c7e644dbc9b0cee75a2"
SMOLLM2_INSTRUCT_REVISION="12fd25f77366fa6b3b4b768ec3050bf629380bac"
QWEN35_REVISION="2fc06364715b967f1860aea9cf38778875588b17"
LFM3_REVISION="d508b88f08a5b4286f2d2805a6a8d69a0ff44c72"
CACHE="tools/models/.cache"
LLAMA_DIR="$CACHE/llama.cpp"
SRC_DIR="$CACHE/models"
HF_DIR="$CACHE/hf"
VENV="$CACHE/venv"
MODELS_DIR="models"

FORCE=0
WITH_F16=0
WITH_LFM3=0
for arg in "$@"; do
  case "$arg" in
    --force) FORCE=1 ;;
    --with-f16) WITH_F16=1 ;;
    --with-lfm3) WITH_LFM3=1 ;;
    *) echo "unknown argument: $arg" >&2; exit 2 ;;
  esac
done

mkdir -p "$SRC_DIR" "$LLAMA_DIR" "$HF_DIR" "$MODELS_DIR"

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

fetch_verified() {
  local url="$1" out="$2" want="$3"
  if [ -f "$out" ] && [ "$(sha256_file "$out")" = "$want" ]; then
    return
  fi
  echo "fetching $out" >&2
  curl -fL --retry 3 --retry-delay 2 -o "$out.part" "$url"
  local got
  got="$(sha256_file "$out.part")"
  if [ "$got" != "$want" ]; then
    rm -f "$out.part"
    echo "SHA-256 mismatch for $url" >&2
    echo "  expected $want" >&2
    echo "  got      $got" >&2
    exit 1
  fi
  mv "$out.part" "$out"
}

# ---------------------------------------------------------------- TinyStories
declare -a STORY_NAMES=(stories15M stories260K)
declare -a STORY_URLS=(
  "https://huggingface.co/ggml-org/tiny-llamas/resolve/$TINYLLAMAS_REVISION/stories15M.gguf"
  "https://huggingface.co/ggml-org/tiny-llamas/resolve/$TINYLLAMAS_REVISION/stories260K.gguf"
)
declare -a STORY_SHAS=(
  "61b50d457809a5194818fd22e6724b456cd7bb9a6264c52c8110684c53f3704a"
  "047bf46455a544931cff6fef14d7910154c56afbc23ab1c5e56a72e69912c04b"
)
for i in "${!STORY_NAMES[@]}"; do
  fetch_verified "${STORY_URLS[$i]}" "$SRC_DIR/${STORY_NAMES[$i]}-src.gguf" "${STORY_SHAS[$i]}"
done

# --------------------------------------------------------------- HF sources
# file=sha256 pairs (all files needed by convert_hf_to_gguf.py).
fetch_hf_model() {
  local repo="$1" rev="$2" dir="$3"
  shift 3
  mkdir -p "$dir"
  local pair file sha
  for pair in "$@"; do
    file="${pair%%=*}"
    sha="${pair#*=}"
    fetch_verified "https://huggingface.co/$repo/resolve/$rev/$file" "$dir/$file" "$sha"
  done
}

fetch_hf_model "TinyLlama/TinyLlama-1.1B-Chat-v1.0" "$TINYLLAMA_REVISION" \
  "$HF_DIR/TinyLlama-1.1B-Chat-v1.0" \
  config.json=486bedda3a6988332e60d9638a09ca4b260d34ebcf1b19e22cf3b140b63d8fe9 \
  tokenizer.model=9e556afd44213b6bd1be2b850ebbbd98f5481437a8021afaf58ee7fb1818d347 \
  tokenizer_config.json=7b41ba7d0eb91e77914ca3dafde559ea3e19878769b7e68409e89bed5222e77a \
  special_tokens_map.json=82d96d7a9e6ced037f12394b7ea6a5b02e6ca87e0d11edaa8d60d9be857ce7db \
  model.safetensors=6e6001da2106d4757498752a021df6c2bdc332c650aae4bae6b0c004dcf14933

fetch_hf_model "HuggingFaceTB/SmolLM2-135M" "$SMOLLM2_REVISION" \
  "$HF_DIR/SmolLM2-135M" \
  config.json=1d556eab73b69c7f11f64c557a2f9c6f440bd4c6b89bb2584a6b498c92603843 \
  tokenizer.json=9ca9acddb6525a194ec8ac7a87f24fbba7232a9a15ffa1af0c1224fcd888e47c \
  tokenizer_config.json=4bb9af56a342753d39374f4016a16574cab299fe088e896f425ce3c433f61424 \
  merges.txt=0b54e8aa4e53d5383e2e4bc635a56b43f9647f7b13832d5d9ecd8f82dac4f510 \
  vocab.json=82b84012e3add4d01d12ba14442026e49b8cbbaead1f79ecf3d919784f82dc79 \
  special_tokens_map.json=e786b595b9a23148bf1630df78d9037a048ea671e48bfd3549a1e3c233742bb3 \
  model.safetensors=80521b40281d6ce74e35c9282c22539e75aa0ac8578892b2a59955ef78d55da1

# Chat-tuned SmolLM2 for `bmllm.mode=chat` (ChatML template in its GGUF).
fetch_hf_model "HuggingFaceTB/SmolLM2-135M-Instruct" "$SMOLLM2_INSTRUCT_REVISION" \
  "$HF_DIR/SmolLM2-135M-Instruct" \
  config.json=8eb740e8bbe4cff95ea7b4588d17a2432deb16e8075bc5828ff7ba9be94d982a \
  generation_config.json=87b916edaaab66b3899b9d0dd0752727dff6666686da0504d89ae0a6e055a013 \
  tokenizer.json=9ca9acddb6525a194ec8ac7a87f24fbba7232a9a15ffa1af0c1224fcd888e47c \
  tokenizer_config.json=4ec77d44f62efeb38d7e044a1db318f6a939438425312dfa333b8382dbad98df \
  merges.txt=0b54e8aa4e53d5383e2e4bc635a56b43f9647f7b13832d5d9ecd8f82dac4f510 \
  vocab.json=82b84012e3add4d01d12ba14442026e49b8cbbaead1f79ecf3d919784f82dc79 \
  special_tokens_map.json=2b7379f3ae813529281a5c602bc5a11c1d4e0a99107aaa597fe936c1e813ca52 \
  model.safetensors=5af571cbf074e6d21a03528d2330792e532ca608f24ac70a143f6b369968ab8c

# Qwen3.5-0.8B (Apache-2.0) for the qwen35 parity vectors and real-model
# tests. Phase 20 audit P20-A-08: pinned so CI strict verify can run. The
# converted F16 and the `--pure` Q4_0 are checked against the SHA-256 of
# the files the committed vectors were generated from.
fetch_hf_model "Qwen/Qwen3.5-0.8B" "$QWEN35_REVISION" \
  "$HF_DIR/Qwen3.5-0.8B" \
  chat_template.jinja=273d8e0e683b885071fb17e08d71e5f2a5ddfb5309756181681de4f5a1822d80 \
  config.json=b90b86f35c8e6925ef74ee04d0e758f0a845c83a42089ad82bbaa948de9b4204 \
  LICENSE=bbedc3fda3305820b977265f01b8619d87570a6739de3a5582c3464840f1e57a \
  merges.txt=a9d356d7bdf1ef4949e3e748e95b8e10ad9d4e2e838eddc38a0a7b6b94d1db8d \
  model.safetensors-00001-of-00001.safetensors=04b1c301231dd422b8860db31311ab2721511346a32cb1e079c4c4e5f1fe4696 \
  model.safetensors.index.json=d8a08838a613b025eb7952ed9db11696213e57e76a375661ef5c12f9dd5dcf4e \
  tokenizer_config.json=49e2b6e395f959f077f1e992b338919c0d4a9732fc6e613995e06557f843500c \
  tokenizer.json=5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42 \
  vocab.json=ce99b4cb2983d118806ce0a8b777a35b093e2000a503ebde25853284c9dfa003

# LFM3-Omni-2B as its makers publish it: the file that the vectors are from.
if [ "$WITH_LFM3" = 1 ]; then
  fetch_hf_model "LiquidAI/LFM3-Omni-2B-GGUF" "$LFM3_REVISION" "$MODELS_DIR/lfm3" \
    LFM3-Omni-2B-Q4_0.gguf=6d2273a383b92dd7c5db0eb4c8dfeae13e805b485a6621c4b391ae179c2b5f28
fi

# ------------------------------------------------------------- llama.cpp pin
if [ ! -d "$LLAMA_DIR/.git" ]; then
  git -C "$LLAMA_DIR" init -q
  git -C "$LLAMA_DIR" remote add origin "$LLAMA_CPP_URL" 2>/dev/null || true
fi
if [ "$(git -C "$LLAMA_DIR" rev-parse HEAD 2>/dev/null || true)" != "$LLAMA_CPP_COMMIT" ]; then
  echo "checking out llama.cpp $LLAMA_CPP_COMMIT" >&2
  git -C "$LLAMA_DIR" fetch -q --depth 1 origin "$LLAMA_CPP_COMMIT"
  git -C "$LLAMA_DIR" checkout -q FETCH_HEAD
fi
if [ "$(git -C "$LLAMA_DIR" rev-parse HEAD)" != "$LLAMA_CPP_COMMIT" ]; then
  echo "llama.cpp checkout is not at pinned commit $LLAMA_CPP_COMMIT" >&2
  exit 1
fi

if [ ! -x "$LLAMA_DIR/build/bin/llama-quantize" ] || [ ! -x "$LLAMA_DIR/build/bin/llama-tokenize" ]; then
  echo "building pinned llama.cpp tools" >&2
  # GCC fuses multiply-adds across statements when the processor has them, so
  # the quantized files would depend on the computer. Apple's Clang does not.
  FP_FLAGS=""
  [ "$(uname -s)" = Darwin ] || FP_FLAGS="-ffp-contract=off"
  cmake -S "$LLAMA_DIR" -B "$LLAMA_DIR/build" \
    -DCMAKE_C_FLAGS="$FP_FLAGS" -DCMAKE_CXX_FLAGS="$FP_FLAGS" \
    -DCMAKE_BUILD_TYPE=Release \
    -DGGML_METAL=OFF \
    -DLLAMA_BUILD_TESTS=OFF \
    -DLLAMA_BUILD_SERVER=ON \
    -DLLAMA_BUILD_EXAMPLES=ON >/dev/null
  cmake --build "$LLAMA_DIR/build" --target llama-quantize llama-tokenize \
    -j "$(sysctl -n hw.ncpu 2>/dev/null || nproc 2>/dev/null || echo 4)" >/dev/null
fi
QUANTIZE="$LLAMA_DIR/build/bin/llama-quantize"
if [ ! -x "$QUANTIZE" ]; then
  echo "llama-quantize not found at $QUANTIZE" >&2
  exit 1
fi

# ------------------------------------------------------ conversion environment
ensure_convert_env() {
  if [ -x "$VENV/bin/python" ] && "$VENV/bin/python" -c 'import torch, safetensors, gguf' >/dev/null 2>&1; then
    return
  fi
  echo "creating Python conversion environment in $VENV" >&2
  rm -rf "$VENV"
  if command -v uv >/dev/null 2>&1; then
    uv venv "$VENV" --python "${CONVERT_PYTHON:-3.12}" >/dev/null
    uv pip install --python "$VENV/bin/python" -q \
      -r "$LLAMA_DIR/requirements/requirements-convert_hf_to_gguf.txt" >/dev/null
  else
    "${CONVERT_PYTHON:-python3}" -m venv "$VENV"
    "$VENV/bin/pip" install -q -r "$LLAMA_DIR/requirements/requirements-convert_hf_to_gguf.txt" >/dev/null
  fi
}

HF_PYTHON="$VENV/bin/python"
ensure_convert_env

convert_hf() {
  local dir="$1" out="$2"
  if [ "$FORCE" = 1 ] || [ ! -f "$out" ]; then
    echo "converting $(basename "$dir") -> $(basename "$out")" >&2
    "$HF_PYTHON" "$LLAMA_DIR/convert_hf_to_gguf.py" "$dir" \
      --outfile "$out" --outtype f16 >/dev/null
  fi
}

publish_quantized() {
  local name="$1" f16="$2"
  if [ "$WITH_F16" = 1 ]; then
    cp -f "$f16" "$MODELS_DIR/$name-f16.gguf"
  fi
  for ty in Q8_0 Q4_0; do
    local ty_lc out
    ty_lc="$(printf '%s' "$ty" | tr 'A-Z' 'a-z')"
    out="$MODELS_DIR/$name-$ty_lc.gguf"
    if [ "$FORCE" = 1 ] || [ ! -f "$out" ]; then
      echo "quantizing $name -> $ty (pure)" >&2
      "$QUANTIZE" --pure "$f16" "$out" "$ty" >/dev/null
    fi
  done
}

convert_hf "$HF_DIR/TinyLlama-1.1B-Chat-v1.0" "$SRC_DIR/tinyllama-1.1b-f16.gguf"
convert_hf "$HF_DIR/SmolLM2-135M" "$SRC_DIR/smollm2-135m-f16.gguf"
convert_hf "$HF_DIR/SmolLM2-135M-Instruct" "$SRC_DIR/smollm2-135m-instruct-f16.gguf"
publish_quantized "tinyllama-1.1b" "$SRC_DIR/tinyllama-1.1b-f16.gguf"
publish_quantized "smollm2-135m" "$SRC_DIR/smollm2-135m-f16.gguf"
publish_quantized "smollm2-135m-instruct" "$SRC_DIR/smollm2-135m-instruct-f16.gguf"

QWEN_F16="$SRC_DIR/qwen3.5-0.8b-f16.gguf"
QWEN_F16_CREATED=0
if [ ! -f "$QWEN_F16" ]; then
  QWEN_F16_CREATED=1
fi
check_sha() {
  local f="$1" want="$2" got
  got="$(sha256_file "$f")"
  if [ "$got" != "$want" ]; then
    echo "SHA-256 mismatch for $f (expected $want, got $got)" >&2
    exit 1
  fi
}
check_size() {
  local f="$1" want="$2" got
  got="$(wc -c < "$f" | tr -d ' ')"
  if [ "$got" != "$want" ]; then
    echo "size mismatch for $f (expected $want bytes, got $got bytes)" >&2
    exit 1
  fi
}
cleanup_qwen_f16() {
  if [ "${QWEN_F16_CREATED:-0}" = 1 ]; then
    rm -f "$QWEN_F16"
    QWEN_F16_CREATED=0
    echo "removed intermediate $QWEN_F16" >&2
  fi
}
trap cleanup_qwen_f16 EXIT

convert_hf "$HF_DIR/Qwen3.5-0.8B" "$QWEN_F16"
# `exp` rounds differently by processor; see the script. The check stays exact.
"$HF_PYTHON" tools/models/pin-ssm-a.py "$LLAMA_DIR/gguf-py" "$QWEN_F16"
check_sha "$QWEN_F16" \
  84701c6895c9227290461ac0efc7bc16f355f5b79e50494fdce25ae6808ad7cd
if [ "$WITH_F16" = 1 ]; then
  cp -f "$QWEN_F16" "$MODELS_DIR/qwen3.5-0.8b-f16.gguf"
fi
if [ "$FORCE" = 1 ] || [ ! -f "$MODELS_DIR/qwen3.5-0.8b-q4_0.gguf" ]; then
  echo "quantizing qwen3.5-0.8b -> Q4_0 (pure)" >&2
  "$QUANTIZE" --pure "$QWEN_F16" "$MODELS_DIR/qwen3.5-0.8b-q4_0.gguf" Q4_0 >/dev/null
fi
check_sha "$MODELS_DIR/qwen3.5-0.8b-q4_0.gguf" \
  c538dee0f2f34c2beaa765001d9a385ab20d47f9ac0841c6740312c72270e1e3
# Q4_K_M (not --pure: llama-quantize selects Q4_K/Q6_K per tensor) is the
# Phase 21 K-quant parity model. Its SHA-256 and exact size are hard gates;
# nothing updates these pins. The pinned F16 used to quantize it is only an
# intermediate, so remove it after verification when this run created it.
if [ "$FORCE" = 1 ] || [ ! -f "$MODELS_DIR/qwen3.5-0.8b-q4_k_m.gguf" ]; then
  echo "quantizing qwen3.5-0.8b -> Q4_K_M" >&2
  "$QUANTIZE" "$QWEN_F16" "$MODELS_DIR/qwen3.5-0.8b-q4_k_m.gguf" Q4_K_M 1 >/dev/null
fi
# llama-quantize's search for the best Q6_K scales rounds differently with
# Apple's Clang on ARM (fused multiply-adds) and with the flags above, so
# 0.04 % of the bytes differ. Both files are pinned; the Linux one passes
# tests/kquant_parity.rs within the same bounds.
case "$(uname -s)" in
  Darwin) QWEN_K_SHA=b9742114969df6104646cb09d86bc6bdef9eaa8f069733b7ca0637a9ad36b23c ;;
  *) QWEN_K_SHA=5eb03171c2d6aec8271ef778b9620ca28804c8bd2d6a5cb460b118533c8a12d2 ;;
esac
check_sha "$MODELS_DIR/qwen3.5-0.8b-q4_k_m.gguf" "$QWEN_K_SHA"
check_size "$MODELS_DIR/qwen3.5-0.8b-q4_k_m.gguf" 547308096
cleanup_qwen_f16
trap - EXIT

# ------------------------------------------------------------ TinyStories out
for name in "${STORY_NAMES[@]}"; do
  src="$SRC_DIR/$name-src.gguf"
  f32="$MODELS_DIR/$name-f32.gguf"
  if [ "$FORCE" = 1 ] || [ ! -f "$f32" ]; then
    cp -f "$src" "$f32"
  fi
  for ty in F16 Q8_0 Q4_0; do
    ty_lc="$(printf '%s' "$ty" | tr 'A-Z' 'a-z')"
    out="$MODELS_DIR/$name-$ty_lc.gguf"
    if [ "$FORCE" = 1 ] || [ ! -f "$out" ]; then
      echo "quantizing $name -> $ty" >&2
      "$QUANTIZE" "$f32" "$out" "$ty" >/dev/null
    fi
  done
done

echo "models ready in $MODELS_DIR:"
for name in "${STORY_NAMES[@]}" tinyllama-1.1b smollm2-135m smollm2-135m-instruct qwen3.5-0.8b; do
  for q in f32 f16 q8_0 q4_0 q4_k_m; do
    f="$MODELS_DIR/$name-$q.gguf"
    if [ -f "$f" ]; then
      printf "  %-34s %10s bytes  sha256=%s\n" "$f" "$(wc -c < "$f" | tr -d ' ')" "$(sha256_file "$f")"
    fi
  done
done
