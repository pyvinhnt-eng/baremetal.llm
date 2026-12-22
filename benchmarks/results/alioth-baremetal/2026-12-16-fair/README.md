# Fair Android vs bare-metal run — 2026-12-16

The same engine commit (96c9f14 kernels plus this commit's bench/driver
changes, no inference-path change) on the same phone (POCO F3), same model
(SmolLM2-135M q4_0, sha256 49c84fe2…), the same 32 prompt-token ids
(benchmarks/prompts corpus, prompt sha256 8c5e287a…), 128 greedy tokens,
context 8192, 1 warm-up + 5 measured runs each. Android:
`tools/bench-android.sh --rebuild` (fresh APK). Bare metal: `bmllm.mode=bench
bmllm.bench.prompt=32 bmllm.bench.gen=128 bmllm.bench.warmup=1
bmllm.bench.runs=5 bmllm.bench.ctx=8192 bmllm.bench.tmax=85
bmllm.bench.rise=20`, 4 workers = Prime core + 3 Gold (default), 1 worker =
`bmllm.pool=0` (Prime core). Generated tokens identical across all 20 runs
of both editions. Full comparison: `benchmarks/results/compare-2026-12-16-fair/`.

| median of 5 | Android | bare metal | |
|--|--|--|--|
| decode, 1 worker | 75.2 tok/s | 78.8 tok/s | bare metal +4.8% |
| decode, 4 workers | 183.9 tok/s | 196.5 tok/s | bare metal +6.8% |
| prefill, 1 worker | 229.2 tok/s | 151.5 tok/s | **Android +51%** |
| prefill, 4 workers | 567.0 tok/s | 431.2 tok/s | **Android +31%** |

Thermal: bare-metal CPU sensor 60-76 C during runs, no throttling
(`throttle_steps=0`). The Android record's temperature field reads a fixed
32 C (not a CPU sensor), so Android CPU temperature is unknown.

The earlier "bare metal 1.7x Android" figure compared against an older
Android build (phase15-ab) without today's kernel work; it is superseded by
this table. The prefill gap was found and fixed: see `../2026-12-16-fair2/`.
