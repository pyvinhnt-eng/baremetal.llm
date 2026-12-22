# Prefill on the phone: 64-token chunks in the bench and the app

POCO F3, Android, USB power, `taskset f0`, 4 threads, CPU only, 512-token
prompt, 16 generated tokens, no warm-up. Binaries run in rotating order
(`ab.sh`), 3 rounds each. No restart, nothing flashed. "HEAD" is `86d8820`
(`72a9e89d…`), "new" is this change (`1d107c02…`). llama.cpp is `5f5aa6d`
(`llamacpp-tokens`, `n_ubatch` 512).

## Cause

`bmllm bench` and the Android app built their sessions with `Session::new`,
which uses the engine default of 16 prompt tokens per chunk. `bmllm run`
already used `HOSTED_PREFILL_BATCH` (64). With 16-token chunks a 512-token
prompt streams every weight matrix 32 times instead of 8. So the "Qwen
prefill 0.85x of llama.cpp" reported earlier was measured with the small chunk.

## Change

- The app's chat loop steps CPU-only sessions by their chunk (see "The app").
- `BenchStepper::with_prefill_batch` and `run_with_prefill_batch`
  (`crates/benchmark`). Each prefill step then feeds whole chunks. Without it
  (bare metal, TUI) nothing changes.
- `bmllm bench` (hosted) and the Android bench use `HOSTED_PREFILL_BATCH`.
- The Android app's CPU-only session uses `HOSTED_PREFILL_BATCH`. With an
  accelerator attached the engine still requires 16, so that path is unchanged.

## Results (prefill tok/s, median of 3)

| Model | HEAD (16) | New (64) | New/HEAD | llama.cpp | New/llama.cpp |
|---|---:|---:|---:|---:|---:|
| Qwen3.5 0.8B Q4_K_M (`ab5`) | 131.8 | 144.7 | 1.098 | 156.4 | 0.925 |
| SmolLM2 135M instruct Q8_0 (`ab6`) | 647.0 | 752.5 | 1.163 | 883.9 | 0.851 |

HEAD and new generated the same 16 tokens in every round for both models.
Qwen's llama.cpp runs are `ab5/llama-*.json` (generation 1, prefill only) and
SmolLM2's are `ab6/llama-*.json`; they use the same 512 token ids as our bench.

Scratch memory (Qwen, from the JSON): 3.5 MB (16), 8.9 MB (64), 16.8 MB (128),
next to 536 MB of weights.

**128-token chunks** (`ab7`, `ab8`, built with `HOSTED_PREFILL_BATCH = 128`;
not committed): Qwen 145.0 -> 146.5 (+1.0 %), SmolLM2 749.4 -> 762.7
(+1.8 %), same tokens. The constant stays 64. This is an option for later.

## Tried and rejected

- **Fewer instructions in the Q4_K 16-token tile** (`ab1`, `ab4`): LDP loads
  with immediate offsets and post-increment in the inner loop, and STR with
  offsets in the unpack. The kernel's instructions fell 21 % (43.5G to 34.5G
  per 512 tokens), but its cycles did not change (15.6G to 15.8G), and prefill
  was 0.5 % to 0.7 % slower (`ab4`: 144.2 with it, 145.2 without, both
  64-token chunks). Reverted.
- **Row split instead of the 16-token task split** in `matmul_pooled`, with
  64-row kernel calls (`ab4`, `b64rB`): 140.6 vs 145.2. Not kept.

## Where the rest of the gap is (Qwen, simpleperf, 16-token chunks)

User cycles per token, ours vs llama.cpp: Q4_K matmul 30.5M vs 26.4M, Q6_K
matmul 15.1M vs 12.5M, attention 5.9M vs about 3.3M, delta net 5.5M vs 4.9M.
In the Q4_K kernel, backend stalls were 35 % of cycles for us and 20 % for
llama.cpp, with 2.7x the L2 refills. The 64-token chunk cuts the weight
traffic. After it, the next suspect is that each 16-token task still reads
the whole matrix. Raw profiles were not kept.

## The app (`app/`, PHYSICAL VERIFIED)

Release APKs installed with `install -r` (app data kept), timed with the
opt-in `chatPrefillTiming` instrumentation test: the app's own
`SessionManager.generate`, a fresh session per run, a prompt of about 500
words plus the chat template (533 tokens for Qwen, 536 for SmolLM2), 16
greedy tokens, context 2048, 4 workers, no CPU pinning. `apptime.sh` installs
the versions in the order old, new, new, old (3 runs each), then old, fix,
fix, old. APK and library hashes: `app/apks.txt`.

The first version ("new", `5cdf962`) did **not** help the app (`t1`): Qwen
125.4 -> 125.6, SmolLM2 622.4 -> 626.1. Its session had the 64-token chunk
(8.98 MB scratch vs 3.56 MB), but the app's chat loop still called
`prefill_step(16)` (`PREFILL_CHUNK`, for Stop checks between steps), so every
engine call held 16 tokens. "Fix" steps CPU-only sessions by their own chunk
(`SessionState::prefill_chunk`); sessions with an accelerator keep 16.

| App, prefill tok/s, median of 6 (`t2`) | Old | Fix | Fix/old |
|---|---:|---:|---:|
| Qwen3.5 0.8B Q4_K_M | 124.6 | 140.5 | 1.127 |
| SmolLM2 135M instruct Q8_0 | 621.0 | 699.1 | 1.126 |

Decode did not change (Qwen 35.5 and 35.1, SmolLM2 106.9 and 107.3). One fix
run of Qwen read at 128.7, the others at 140.0 to 140.9. Old and fix
generated the same 16 token ids for both models (`t3`, one run each).

Stop now waits for up to 64 prompt tokens instead of 16, about 0.45 s on
Qwen. The full instrumentation suite with `stories260K-f32` (its intended
model) passed 19 of 19 on both old and fix, with 1 skip (the timing test),
including the Stop-during-prompt tests (`suite-fix.txt`, `suite-old.txt`).
With SmolLM2 as the model both old and fix fail the same 5 tests with the
same messages (the suite expects a raw-continuation model;
`suite-old-smol.txt`; the fix run's raw output was overwritten, not kept).

NOT TESTED: bare metal (still 16-token chunks: `PREFILL_BATCH`), the OUNPU
APK.
