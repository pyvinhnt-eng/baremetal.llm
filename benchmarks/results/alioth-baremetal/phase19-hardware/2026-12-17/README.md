# Phase 19 physical window — 2026-12-17 (POCO F3 alioth)

Owner-authorized ("lets run phone test"). RAM-only `fastboot boot` via
`tools/alioth-run.sh`; UFS read-only; nothing flashed or written. Model read
from the DSU `system_gsi` FAT32 image (installed/disabled) through extents.
Built from `phase19` (c2f72eb). Evidence class: **PHYSICAL VERIFIED** unless noted.

| Run | Result | Evidence | Image SHA-256 (prefix) |
|---|---|---|---|
| Qwen3.5-0.8B Q4_0 infer from DSU, max clocks | **PASS**: `MODEL_SOURCE ... bytes=447418944 integrity=verified`; 64 generated tokens **identical** to llama.cpp (`tests/vectors/qwen3.5-0.8b-q4_0.json` case 1, "The quick brown fox jumps over the lazy dog."); prefill 31.67 tok/s, decode 29.64 tok/s, TTFT 316 ms, 4 workers (big cores), peak heap 501 MB | qwen-infer/console.log | c2aa2de7ac32c12f |
| H18-10 soak 30 min (stories15M, default handoff clocks) | **PASS**: 1800 s, 19 833 iterations, mismatches=0, decode 694–720 tok/s; thermal guard 1800 samples, 0 invalid, 0 throttle, 39.9 → max 52.3 °C; phone back in Android t+1835 s | soak/console.log | fc611888e000a980 |
| TUI model switching incl. Qwen3.5 (8 cycles, 4 DSU models) | **PASS**: catalogue lists `qwen3.5-0.8b-q4_0.gguf arch=qwen35 supported=true`; Qwen loaded twice; heap_lost=0 every cycle, live exact, free_delta -112 B | tui-switch/console.log | 83eda37301b4cb69 |
| Qwen3.5 chat, max clocks | Reply started ("The capital of France is **Paris**. It is the largest"), then the fail-closed guard stopped it: `THERMAL STOP reason=RapidRise` 49.2 -> 67.1 C. Correct safety outcome; the immediate 2nd turn was refused (cooldown) | chat/max-clock-*.log | c495debc8d7a5320 |
| Qwen3.5 chat, default clocks, turns 65 s apart | **PASS**: turn 1 "The capital of France is **Paris**. ..." (identical text to the QEMU run), turn 2 "And what is the capital of Japan?" -> "The capital of Japan is **Tokyo**. ..." continuing the same conversation (ctx 46 -> 93), stop=eot, decode ~12.8 tok/s, no thermal events | chat/boot.log, chat/chat-turn1.log, chat/chat-turn2.log | 64b5c7a2fc50a096 |

Notes:
* `chat/run2-*`: same default-clock image, second question sent immediately
  -> refused by the guard's fixed 60 s post-run cool-down (DEFAULT_COOL_DOWN_NS),
  not by temperature (46.9 C). Expected behaviour.
* The sentences after "Paris"/"Tokyo" are factually wrong: that is the 0.8B
  model's own greedy output (matches llama.cpp), not an engine error.
* Model load from DSU took ~5.5 min (447 MB at ~1.4 MB/s, sha256 included);
  SmolLM2 loads at the same ~1.3 MB/s (Phase 18). UFS read throughput is a
  follow-up, not Qwen-specific.
* Battery files are empty: adb did not answer at the moment they were read.
* Chat responses contain no thinking text: the non-thinking prompt
  (`<think>\n\n</think>\n\n`) is used.
