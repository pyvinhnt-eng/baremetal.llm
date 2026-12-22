# F2b pooled prefill SiLU (HOST TESTED, Apple M5, not a phone result)

SmolLM2 135M Q4_0, context 1024, 8 alternating pairs, 5 measured runs each.
`A` is `phase22` before the change (with F2a), `B` with it. File names:
version, prompt tokens, workers, pair. `summary.txt` has the paired ratios.
Prefill 512 tokens, 4 workers: 1.04x, faster in 8 of 8; decode unchanged.
One worker agent was reading on the machine. Phone: NOT TESTED.
