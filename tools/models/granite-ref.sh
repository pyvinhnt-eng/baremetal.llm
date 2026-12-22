#!/usr/bin/env bash
# Reference vector for granitemoe (Granite 3.1 1B-A400M Instruct Q8_0) from
# the pinned llama.cpp build.
#
# Produces:
#   tests/vectors/granite-3.1-1b-a400m-q8_0.json
#
# Each generation case stores the greedy run (prompt token ids, 64 greedy
# tokens without EOG stop, top-5 logits for the first 4 steps).
#
# usage: tools/models/granite-ref.sh
set -euo pipefail
cd "$(dirname "$0")/../.."

LLAMA_CPP_COMMIT="5f5aa6d05823365c1a1334eec8da508204b94742"
CACHE="tools/models/.cache"
LLAMA_DIR="$CACHE/llama.cpp"
REF_DUMP="$CACHE/ref_dump"
VECTORS="tests/vectors"
MODEL="models/granite-3.1-1b-a400m-instruct-Q8_0.gguf"
N=64
LOGIT_STEPS=4
TOP_LOGITS=5
PROMPTS=(
  "Once upon a time"
  "The quick brown fox jumps over the lazy dog."
)

if [ ! -f "$MODEL" ]; then
  echo "granite model not found: $MODEL" >&2
  exit 1
fi

if [ ! -d "$LLAMA_DIR/.git" ] || [ "$(git -C "$LLAMA_DIR" rev-parse HEAD 2>/dev/null || true)" != "$LLAMA_CPP_COMMIT" ]; then
  echo "pinned llama.cpp not found at $LLAMA_DIR; run tools/models/fetch.sh first" >&2
  exit 1
fi

if [ ! -x "$REF_DUMP" ] || [ "tools/models/ref_dump.cpp" -nt "$REF_DUMP" ] \
  || ! "$REF_DUMP" --help >/dev/null 2>&1; then
  echo "building ref_dump against pinned llama.cpp"
  clang++ -std=c++17 -O2 -I "$LLAMA_DIR/include" -I "$LLAMA_DIR/ggml/include" \
    tools/models/ref_dump.cpp \
    -L "$LLAMA_DIR/build/bin" -lllama -lggml -lggml-base -lggml-cpu \
    -Wl,-rpath,"$(cd "$LLAMA_DIR" && pwd -P)/build/bin" -o "$REF_DUMP"
fi

mkdir -p "$VECTORS"

echo "granite reference: $MODEL (q8_0)"
python3 - "$REF_DUMP" "$MODEL" "$VECTORS/granite-3.1-1b-a400m-q8_0.json" \
  "$LLAMA_CPP_COMMIT" "$N" "$LOGIT_STEPS" "$TOP_LOGITS" "${PROMPTS[@]}" <<'PY'
import json, subprocess, sys

(ref_dump, model, out_path, commit, n, logit_steps, top_k) = sys.argv[1:8]
prompts = sys.argv[8:]

def dump(prompt):
    cmd = [ref_dump, "--model", model, "--prompt", prompt, "-n", n,
           "--workers", "1", "--logits-steps", logit_steps,
           "--top-logits", top_k]
    r = subprocess.run(cmd, capture_output=True, text=True, check=True)
    return json.loads(r.stdout)

cases = []
for prompt in prompts:
    c = dump(prompt)
    print(f"  {prompt!r}: prompt_tokens={c['prompt_tokens']} "
          f"first_tokens={c['generated'][:4]}")
    cases.append({
        "prompt": prompt,
        "n": int(n),
        "prompt_tokens": c["prompt_tokens"],
        "generated": c["generated"],
        "top_logits": c["top_logits"],
    })

doc = {
    "model": "granite-3.1-1b-a400m-instruct",
    "weights": "q8_0",
    "llama_cpp_commit": commit,
    "cases": cases,
}
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(doc, f, ensure_ascii=False, indent=2)
    f.write("\n")
print(f"wrote {out_path} ({len(cases)} prompts)")
PY
