#!/usr/bin/env bash
# Compare `bmllm` against pinned llama.cpp for greedy generation and store
# reference vectors in tests/vectors/*.json. Checks both the scalar and
# aarch64 backends against llama.cpp. Requires tools/models/fetch.sh (runs it
# automatically if models are missing).
set -euo pipefail
cd "$(dirname "$0")/../.."

LLAMA_CPP_COMMIT="5f5aa6d05823365c1a1334eec8da508204b94742"
CACHE="tools/models/.cache"
LLAMA_DIR="$CACHE/llama.cpp"
REF_DUMP="$CACHE/ref_dump"
BMLLM="target/release/bmllm"
VECTORS="tests/vectors"
PROMPT_STORIES="Once upon a time"
PROMPT_LARGE="The quick brown fox jumps over the lazy dog."
N=64

# 1. Models + pinned llama.cpp tools.
if [ ! -f "models/stories15M-f32.gguf" ] \
  || [ ! -f "models/tinyllama-1.1b-q4_0.gguf" ] \
  || [ ! -f "models/smollm2-135m-q4_0.gguf" ]; then
  tools/models/fetch.sh
fi
if [ "$(git -C "$LLAMA_DIR" rev-parse HEAD 2>/dev/null || true)" != "$LLAMA_CPP_COMMIT" ]; then
  tools/models/fetch.sh
fi

# 2. Build reference dump tool and bmllm (release).
# The cache is shared across worktrees (symlink), so link against the real
# path, and rebuild if the binary cannot load its libraries (stale rpath).
if [ ! -x "$REF_DUMP" ] || [ "tools/models/ref_dump.cpp" -nt "$REF_DUMP" ] \
  || ! "$REF_DUMP" --help >/dev/null 2>&1; then
  echo "building ref_dump against pinned llama.cpp"
  clang++ -std=c++17 -O2 -I "$LLAMA_DIR/include" -I "$LLAMA_DIR/ggml/include" \
    tools/models/ref_dump.cpp \
    -L "$LLAMA_DIR/build/bin" -lllama -lggml -lggml-base -lggml-cpu \
    -Wl,-rpath,"$(cd "$LLAMA_DIR" && pwd -P)/build/bin" -o "$REF_DUMP"
fi
cargo build --release -p platform-hosted --bin bmllm >/dev/null

mkdir -p "$VECTORS"

# 3. Tokenizer parity vectors from `llama-tokenize`.
python3 - "$LLAMA_DIR/build/bin/llama-tokenize" "./$BMLLM" "$VECTORS" <<'PY'
import json, os, subprocess, sys
llama_tok, bmllm, vectors = sys.argv[1:4]

def check(label, model, out_name, prompts):
    if not os.path.exists(model):
        print(f"skipping tokenizer parity {label}: {model} missing")
        return
    cases = []
    for p in prompts:
        r = subprocess.run(
            [llama_tok, "-m", model, "--stdin", "--ids", "--no-escape"],
            input=p.encode("utf-8"), capture_output=True, check=True)
        stdout = r.stdout.decode("utf-8", "replace")
        lines = [ln.strip() for ln in stdout.splitlines() if ln.strip().startswith("[")]
        if not lines:
            raise SystemExit(f"no ids from llama-tokenize for {p!r}: {stdout!r} {r.stderr!r}")
        ref = json.loads(lines[-1])
        r2 = subprocess.run(
            [bmllm, "tokenize", "--model", model, "--text", p, "--ids"],
            capture_output=True, text=True, check=True)
        got = json.loads(r2.stdout.strip())
        if got != ref:
            raise SystemExit(f"tokenizer mismatch {label} for {p!r}:\n  llama.cpp {ref}\n  bmllm       {got}")
        cases.append({"prompt": p, "ids": ref})
    with open(os.path.join(vectors, out_name), "w", encoding="utf-8") as f:
        json.dump({"model": label,
                   "llama_cpp_commit": "5f5aa6d05823365c1a1334eec8da508204b94742",
                   "cases": cases}, f, ensure_ascii=False, indent=2)
        f.write("\n")
    print(f"tokenizer parity OK: {label} ({len(prompts)} prompts) -> {out_name}")

spm_prompts = [
    "Once upon a time",
    "Hello, world!",
    " leading and  multiple   spaces",
    "line\nbreak\ttab",
    "café naïve résumé",
    "日本語のテスト",
    "emoji 😀🚀",
    "👨\u200d👩\u200d👧\u200d👦",
    "quotes \" ' \\ and symbols !@#$%^&*()",
    "A",
    "",
]
bpe_prompts = [
    "Once upon a time",
    "Hello, world! 123",
    " leading and  multiple   spaces",
    "line\nbreak\ttab",
    "café naïve résumé",
    "日本語のテスト",
    "emoji 😀🚀",
    "👨\u200d👩\u200d👧\u200d👦",
    "it's we're they'll",
    "punct!?,.;:()[]{}",
    "a1b22c333",
    "1234567890 42",
    "quotes \" ' \\ and symbols !@#$%^&*()",
    "A",
    "",
]
check("stories15M-SPM", "models/stories15M-f32.gguf", "tokenizer_parity.json", spm_prompts)
check("smollm2-135m-BPE", "models/smollm2-135m-q8_0.gguf", "tokenizer_bpe_parity.json", bpe_prompts)
PY

# 4. Generation parity: generated token ids must be identical on scalar and
#    aarch64; store reference vectors with top-5 logits of the first steps.
CASES=(
  "stories15M|f32|$PROMPT_STORIES"
  "stories15M|f16|$PROMPT_STORIES"
  "stories15M|q8_0|$PROMPT_STORIES"
  "stories15M|q4_0|$PROMPT_STORIES"
  "stories260K|f32|$PROMPT_STORIES"
  "stories260K|f16|$PROMPT_STORIES"
  "stories260K|q8_0|$PROMPT_STORIES"
  "stories260K|q4_0|$PROMPT_STORIES"
  "tinyllama-1.1b|q8_0|$PROMPT_LARGE"
  "tinyllama-1.1b|q4_0|$PROMPT_LARGE"
  "smollm2-135m|q8_0|$PROMPT_LARGE"
  "smollm2-135m|q4_0|$PROMPT_LARGE"
)
for spec in "${CASES[@]}"; do
  IFS='|' read -r name q prompt <<<"$spec"
  model="models/$name-$q.gguf"
  if [ ! -f "$model" ]; then
    echo "skipping parity: $model missing (run tools/models/fetch.sh)" >&2
    continue
  fi
  echo "parity: $model"
  "$REF_DUMP" --model "$model" --prompt "$prompt" -n "$N" --workers 1 \
    --logits-steps 4 --top-logits 5 > "$CACHE/ref.json" 2>/dev/null
  for backend in scalar aarch64; do
    "$BMLLM" run --model "$model" --prompt "$prompt" -n "$N" --workers 4 \
      --backend "$backend" --print-token-ids > "$CACHE/bmllm_tokens_$backend.txt" 2>/dev/null
    python3 - "$CACHE/ref.json" "$CACHE/bmllm_tokens_$backend.txt" "$backend" "$name" "$q" <<'PY'
import json, sys
ref_path, bmllm_path, backend, name, q = sys.argv[1:6]
with open(ref_path, encoding="utf-8") as f:
    ref = json.load(f)
with open(bmllm_path, encoding="utf-8") as f:
    bmllm_tokens = json.load(f)
ref_tokens = ref["generated"]
if ref_tokens != bmllm_tokens:
    for i, (a, b) in enumerate(zip(ref_tokens, bmllm_tokens)):
        if a != b:
            raise SystemExit(
                f"parity mismatch {name}-{q} backend={backend} token {i}: "
                f"llama.cpp={a} bmllm={b}\n  llama.cpp: {ref_tokens}\n  bmllm:       {bmllm_tokens}")
    raise SystemExit(f"parity length mismatch {name}-{q} backend={backend}")
print(f"  {name}-{q} backend={backend}: {len(ref_tokens)} tokens identical")
PY
  done
  python3 - "$CACHE/ref.json" "$VECTORS/$name-$q.json" "$name" "$q" "$LLAMA_CPP_COMMIT" <<'PY'
import json, sys
ref_path, out_path, name, q, commit = sys.argv[1:6]
with open(ref_path, encoding="utf-8") as f:
    ref = json.load(f)
ref["model"] = name
ref["weights"] = q
ref["llama_cpp_commit"] = commit
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(ref, f, ensure_ascii=False, indent=2)
    f.write("\n")
PY
done

echo "parity OK; run: cargo test -p platform-hosted --test parity"
