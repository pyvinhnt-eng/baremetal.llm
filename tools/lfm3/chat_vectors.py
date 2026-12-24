#!/usr/bin/env python3
"""Renders chats with the model's own template and tokenizes them with
llama.cpp, for tests/vectors/lfm3_chat.json. Needs jinja2.
Usage: chat_vectors.py ORACLE MODEL OUT"""
import json, re, struct, subprocess, sys
import jinja2

def template(path):
    f = open(path, "rb")
    u = lambda c: struct.unpack("<" + c, f.read(struct.calcsize("<" + c)))[0]
    s = lambda: f.read(u("Q")).decode("utf-8", "replace")
    kinds = {0: "B", 1: "b", 2: "H", 3: "h", 4: "I", 5: "i", 6: "f", 7: "?", 10: "Q", 11: "q", 12: "d"}
    def value(t):
        if t == 8:
            return s()
        if t == 9:
            e = u("I")
            return [value(e) for _ in range(u("Q"))]
        return u(kinds[t])
    f.read(4), u("I"), u("Q")
    for _ in range(u("Q")):
        key = s()
        v = value(u("I"))
        if key == "tokenizer.chat_template":
            return v

chats = [["Hello!"], ["What is 2+3?", "It is 5.", "And times 4?"],
         ["Hai, apa khabar?", "Khabar baik!\n\n1. Satu\n2. Dua", "你好 😀", "你好!", "```c\nint x;\n```\nExplain."]]
env = jinja2.Environment(trim_blocks=True, lstrip_blocks=True, extensions=["jinja2.ext.loopcontrols"])
env.filters["tojson"] = lambda v, **_: json.dumps(v, ensure_ascii=False)
def fail(m):
    raise ValueError(m)
env.globals["raise_exception"] = fail
# `generation` only marks the answers for training; it prints nothing.
source = re.sub(r"\{%(-?)\s*(?:end)?generation\s*(-?)%\}", r"{%\1 if true \2%}{% endif %}", template(sys.argv[2]))
t = env.from_string(source)
texts = [t.render(messages=[{"role": "assistant" if i % 2 else "user", "content": c} for i, c in enumerate(chat)],
                  bos_token="<|startoftext|>", add_generation_prompt=True, tools=None) for chat in chats]
print(texts[1])
out = subprocess.run([sys.argv[1], "tok", sys.argv[2]], input="\0".join(texts).encode(), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, check=True).stdout.decode().splitlines()
json.dump({"cases": [{"turns": c, "ids": [int(x) for x in o.split()]} for c, o in zip(chats, out)]}, open(sys.argv[3], "w"), separators=(",", ":"))
