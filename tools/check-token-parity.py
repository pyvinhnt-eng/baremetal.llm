#!/usr/bin/env python3
"""Compare a kernel console log's PROMPT_TOKENS/TOKENS lines with a llama.cpp
reference vector (tests/vectors/*.json). Exit 0 on exact match.

usage: tools/check-token-parity.py LOG VECTOR.json
"""
import json
import re
import sys

log = open(sys.argv[1], "rb").read().decode("utf-8", "replace")
vec = json.load(open(sys.argv[2]))


def last(tag):
    hits = re.findall(r"BMLLM: " + tag + r" ([0-9,]+)", log)
    return [int(x) for x in hits[-1].split(",")] if hits else None


prompt, gen = last("PROMPT_TOKENS"), last("TOKENS")
ok = True
if prompt != vec["prompt_tokens"]:
    print(f"FAIL prompt tokens: got {prompt} expected {vec['prompt_tokens']}")
    ok = False
if gen is None:
    print("FAIL: no TOKENS line in log")
    sys.exit(1)
ref = vec["generated"][: len(gen)]
diverge = next((i for i, (a, b) in enumerate(zip(gen, ref)) if a != b), None)
if diverge is not None or len(gen) < len(vec["generated"]):
    if diverge is not None:
        print(f"FAIL generated tokens diverge at index {diverge}: got {gen[diverge]} expected {ref[diverge]}")
    else:
        print(f"FAIL only {len(gen)} of {len(vec['generated'])} tokens")
    ok = False
print(("PASS" if ok else "FAIL") + f": {len(gen)} tokens vs {sys.argv[2]} ({vec.get('model')} {vec.get('weights')})")
sys.exit(0 if ok else 1)
