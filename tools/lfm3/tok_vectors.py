#!/usr/bin/env python3
"""Writes tests/vectors/lfm3_tokenizer.json from the llama.cpp oracle.
Usage: tok_vectors.py ORACLE MODEL OUT"""
import json, random, subprocess, sys

T = ["Hello world", " Hello  world ", "", "a", " ", "   ", "\n", "\n\n\n", "\r\n\r\n x", "\t\tif (x) {\n\t\t\treturn 0;\n\t\t}\n",
 "I'll we're YOU'VE it's 'Tis don'T 'd'", "1 12 123 1234 12345678 3.14159 1,000,000 2026-12-24", "x²+y³=½ Ⅷ ٣٤٥ १२३४",
 "cafe\u0301 café naïve Zürich ﬁ", "你好,世界!今天天气怎么样?", "吾輩は猫である。名前はまだ無い。ｶﾀｶﾅ", "안녕하세요 세계, 반갑습니다.",
 "مرحبا بالعالم، كيف حالك؟ السَّلَامُ", "שלום עולם, שָׁלוֹם", "नमस्ते दुनिया, क्या हाल है?", "สวัสดีชาวโลก วันนี้เป็นอย่างไร", "Xin chào thế giới, bạn khỏe không?",
 "Привет, мир! Как дела?", "Γειά σου Κόσμε", "Selamat pagi, apa khabar? Terima kasih banyak-banyak.", "Grüße, Straße, ÄÖÜ ß", "¿Qué tal? ¡Muy bien!", "Žluťoučký kůň İstanbul ığ",
 "😀 😃👍🏽 👨‍👩‍👧‍👦 🇲🇾 ❤️", "→ ∑ ∞ ≠ € £ ™ … — “quoted” ‘x’", "https://example.com/a?b=1&c=%20#frag user@example.com", "```rust\nfn main() { println!(\"{}\", 1 << 3); }\n```",
 "SELECT * FROM t WHERE a>=10 AND b!='x';", "a\u00a0b\u2003c\u200bd\u200de\ufeff", "\u0000x".replace("\u0000", "\u0001"), "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "=================\n-----\n*****", " \n \n  x\n ",
 "<|im_start|>user\nHi<|im_end|>\n<|im_start|>assistant\n<think></think>", "a<|im_end|>b <|im_end|> c", "<think>hmm</think>ok <|not_special|> <image>", "\U00010348\U0001F9FF\u0378 \ue000", "end with space ", "end with newline\n"]
rng = random.Random(3)
pool = [c for s in T for c in s if c not in "<|>"] + list(" \n'.,019aZé")
T += ["".join(rng.choice(pool) for _ in range(rng.randint(1, 60))) for _ in range(300)]
T = [t for t in T if t]
out = subprocess.run([sys.argv[1], "tok", sys.argv[2]], input="\0".join(T).encode(), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, check=True).stdout.decode().splitlines()
assert len(out) == len(T), (len(out), len(T))
cases = [{"prompt": t, "ids": [int(x) for x in o.split()]} for t, o in zip(T, out)]
json.dump({"model": "LFM3-Omni-2B-Q4_0.gguf", "revision": "d508b88f08a5b4286f2d2805a6a8d69a0ff44c72", "llama_cpp": "b12099", "cases": cases}, open(sys.argv[3], "w"), ensure_ascii=True, separators=(",", ":"))
print(len(cases), "cases", sum(len(c["ids"]) for c in cases), "tokens")
