#!/usr/bin/env python3
"""Packs `oracle gen` directories into tests/vectors/lfm3-omni-2b-q4_0.json.
Usage: gen_vectors.py OUT DIR..."""
import array, json, sys
cases = []
for d in sys.argv[2:]:
    lines = open(d + "/tokens.txt").read().splitlines()
    logits = array.array("f", open(d + "/logits.f32", "rb").read())
    gen = [l.split() for l in lines[1:]]
    n = len(logits) // len(gen)
    top = []
    for s in range(len(gen)):
        row = logits[s * n:(s + 1) * n]
        best = sorted(range(n), key=row.__getitem__, reverse=True)[:5]
        top.append([[i, round(row[i], 5)] for i in best])
    cases.append({"prompt_tokens": [int(x) for x in lines[0].split()[1:]], "generated": [int(g[2]) for g in gen], "top_logits": top})
json.dump({"model": "LFM3-Omni-2B-Q4_0.gguf", "revision": "d508b88f08a5b4286f2d2805a6a8d69a0ff44c72", "llama_cpp": "b12099", "cases": cases}, open(sys.argv[1], "w"), separators=(",", ":"))
print([(len(c["prompt_tokens"]), len(c["generated"])) for c in cases])
