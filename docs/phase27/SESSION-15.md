# Phone session 15: loading, the head on the GPU, long chat, touch (2026-12-23 and 24)

Evidence: `evidence-s15/` (files `a-` to `f-` by part). RAM boots only; the phone's storage was only read.

| Target | Result |
|---|---|
| Loading under 45 s | **MET**: 19.6 to 22.9 s |
| Decode 3 tok/s | **NOT MET**: 2.08 to 2.90; from a cool phone 2.85 to 2.90 (part F) |
| Prefill 8 tok/s | **NOT MET**: 6.44 to 6.99 |
| 30 minutes of inference | met **only with pauses**: about 64 % of the time computing |
| Touch p95 under 100 ms | **PENDING** hand touches; about 50 ms INFERRED |
| Same tokens | held in every run |

## Part A: Android, code f37b140c (HARDWARE VERIFIED on Android, not bare metal)
- Kernel suite PASSED: exact 113199, nan_bits 5059, denormal 1626; GPU at most 32.5 C. Benchmark ended rc=0, at most 48.0 C.
- `gemv_q3kr4_tex_dp2`, 20480 x 16384 shape as printed `[20, 0, 16384]`: median 3061 us, 11.99 GB/s, sampled outputs wrong 0 of 8.
- Truncated Loyal (12 layers), 5-token prompt, 8 out, GPU share 80: same tokens for head share 0, 80, 100. With `--gpu-check`, 9,004,112 values equal.
  Decode tok/s, one run each, 7 tokens: 0 -> 9.02, 80 -> 11.24, 100 -> 10.10. Too short to choose a share; part B decides.
- Qwen3.5 0.8B Q4_0, 119-token prompt, 32 out, 11 runs, the same tokens in all; 22,364,608 values checked equal.

| Setting | Prefill tok/s | Decode tok/s |
|---|---|---|
| CPU | 171.59, 172.88 | 43.76, 48.80 |
| GPU prompt, CPU decode, repacked | 49.37, 49.22 | 46.72, 47.95 |
| the same, `--no-repack` | 49.06, 49.32 | 37.31, 37.32 |
| GPU share 33 %, repacked | 150.12, 150.42 | 27.63, 27.88 |
| the same, `--no-repack` | 150.04, 150.16 | 27.76, 27.64 |

The repack fix gives CPU decode back (+27 %). At a 33 % share it changes nothing measurable. For this small model the CPU alone is fastest.

## Part B: bare metal, full Loyal (BARE-METAL HARDWARE VERIFIED)
Ten RAM boots of images built from `f37b140c`, all PASS, all with the same 64 tokens. No GPU fault, no throttle event of the hard limit, at most 64.3 C (GPU guard) and 65 C (CPU).
Prompt `long` (261 tokens), 64 out, context 512, GPU level 7, matrix share 80 %, 256 KiB reads. Each boot waited for a GPU under 42 C.

| # | Output head on the GPU | Start C | Load s | Prefill tok/s | Decode tok/s | first 32 |
|---|---|---|---|---|---|---|
| 1 | 0 | 31.0 | 21.2 | 6.99 | 2.60 | 2.72 |
| 2 | 100 % | 38.7 | 22.9 | 6.83 | 2.81 | 2.97 |
| 3 | 80 % | 40.7 | 20.6 | 6.72 | 2.65 | 2.80 |
| 4 | 50 % | 40.7 | 19.6 | 6.71 | 2.45 | 2.61 |
| 5 | 100 %, profiled | 41.5 | 20.6 | 6.56 | 2.36 | 2.47 |
| 6 | 0, serial loader | 41.8 | 50.9 | 6.45 | 2.21 | 2.34 |
| 7 | 50 % | 41.8 | 20.3 | 6.61 | 2.26 | 2.38 |
| 8 | 80 % | 41.8 | 21.2 | 6.56 | 2.39 | 2.47 |
| 9 | 100 % | 41.5 | 20.7 | 6.44 | 2.30 | 2.40 |
| 10 | 0 | 41.8 | 20.4 | 6.62 | 2.08 | 2.17 |

- **Loading: 19.6 to 22.9 s in nine boots, 50.9 s with the serial loader. Target under 45 s: MET.** The SHA-256 was right each time.
- **Decode: 2.08 to 2.81 tok/s. Target 3: NOT MET.** The head on the GPU helps: 80 and 100 % beat 0 in both rounds (warm: 2.39 and 2.30 against 2.08).
  80 and 100 % cannot be told apart; 50 % is worse than both.
- **Prefill: 6.44 to 6.99 tok/s. Target 8: NOT MET.** The head share does not change it.
- Heat: every setting was slower in its repeat. The first four boots ended at 1382 MHz on the gold cores, 7 to 10 at 1171 MHz. Compare neighbours only.
- Profile of run 5 against `evidence-s14/2-80p.txt`, ms a decoded token: reading outputs 20 to 9; delta net 27 to 10.5, SiLU and conv 11 to 4;
  the head 86 on the CPU to about 42 on the GPU (runs 1 and 2, `gpu_time`). The ternary matrices are now the largest part: `ffn_up`, `ffn_gate`,
  `ffn_down` about 42 each on the CPU side, and the CPU waits for the GPU after them.
- **Why warm decode is slower.** The GPU needs 99 to 102 ms a prompt token in every boot, so its clock holds. A decoded token, with the head on the CPU, needs
  228 ms of GPU time in run 1 and 282 in run 10. Decode reads weights from memory with little arithmetic, so memory that slows down on a warm phone would explain it. INFERRED; not measured.

## Part C: 30 minutes of chat (BARE-METAL HARDWARE VERIFIED)
Full Loyal, context 2048, head share 100 %, temperature 0, replies up to 256 tokens, `soak.py`. 1842 s, 11 turns.
- No GPU fault, no panic; at most 63.6 C. The phone answered `reboot` at the end.
- **The context limit was reached three times** (stop at the 2048th token). Each time the reply was dropped, the chat stood at 1954/2048 as before it,
  and the console said the context is full and that `/reset` starts again. The script did not send `/reset`: it looked for another line.
- **Not continuous.** After a reply the heat guard stayed in `Cooldown` until about 50 C and refused 58 messages (one try each 10 s). The phone computed
  for about 64 % of the time. One turn ended after one token (`BrakeOvershoot`). The target "sustained 30-minute inference" is **met only with pauses**.
- Decode fell from 2.29 tok/s in the first reply to 1.58 to 1.76 in the last ones, with a fuller context and a warmer phone.

## Part D: touch interface, driven over USB (BARE-METAL HARDWARE VERIFIED; no finger touched the screen)
The same prompt for 45 s, both boots from 41.8 C, one run each:

| `bmllm.midstep` | tokens | read gap p50 / p95 / max |
|---|---|---|
| on | 90 | 13.0 / 28.0 / 87.4 ms |
| off | 91 | 470 / 570 / 1851 ms |

- The turns between layers cost nothing measurable: 6.7 ms in total over 3058 of them.
- Taps during a prompt and a reply (18): read to outline 0.2 ms at the median, 3.4 ms at p95 and at most. Read gap in that run 13.5 / 35 / 90 ms.
- From a finger to the outline that suggests about 50 ms at p95 (10 ms tick + gap + drawing), INFERRED. **The target p95 under 100 ms is pending**: only hand touches fill `sample_to_draw_us`.
- `chat_stop`: idle 0.24 s after the tap. The next message was answered normally.
- The benchmark at context 2048 refused with the reason (412 MB beside the chat's session).

## Part E: context, benchmark and model switching in the touch interface (BARE-METAL HARDWARE VERIFIED, over USB)
Full Loyal, chat at 2048 tokens. The first attempt at each of these was refused; the fixes were made and checked in this session.

| Step | At first (`f37b140c`) | Now (`4fc99105`) |
|---|---|---|
| Empty chat to 512 tokens | refused, "not enough memory" | accepted; the next reply is normal |
| Benchmark at 512 | not reachable | runs to the end on the GPU model (65 of 65 steps); its figures are on the screen only and were not read |
| Back to 2048 | not reachable | accepted after a new chat; a chat with messages is told to start a new one |

- Causes: two sessions of 433 and 220 MB do not fit beside each other; small buffers split the hole a smaller cache leaves; the chat's snapshot
  (150 MB) was not counted. Now an empty chat changes its cache in place, buffers under 1 MiB come from the top of memory, and an empty chat lends
  its snapshot to the benchmark.
  The empty snapshot also makes way while the cache grows back.
- One wrong turn, kept here because it matters for the heap: with *large* buffers from the top (`f04ab194`) Loyal loaded but its chat was refused, and
  the interface fell back to the built-in model. The phone's memory is in pieces with the largest on top.
- The new placement also uncovered an old fault on QEMU: its board mapped 4 GB and gave the heap memory up to 5 GB, so a kernel that used it all would
  have crashed. It maps 8 GB now and never hands out more (EMULATED, 4 and 9 GB). The phone's board maps all of its memory.
- Switching: Loyal to SmolLM2 135M in 1.68 s (two boots), back in 0.89 to 0.92 s with no reload and a normal GPU reply. Qwen3.5 0.8B is refused beside
  Loyal with the reason (737 MB needed, 668 free).
- No fault line in any of these boots.

## Part F: from a cool phone (BARE-METAL HARDWARE VERIFIED)
Two more boots of the 100 % image of part B, after about 20 minutes of rest each. Same tokens, no fault.

| Start C | Prefill tok/s | Decode tok/s | first 32 |
|---|---|---|---|
| 34.1 | 6.83 | 2.85 | 2.98 |
| 32.9 | 6.95 | 2.88 | 3.01 |

The phase's final code (`a11aa9fc`), one boot: same tokens, load 21.5 s, prefill 6.88, decode 2.90, first 32 at 3.01. The full release gate passes on it.

A cool start adds little over run 2 of part B (2.81 from 38.7 C) and does not reach 3 over 64 tokens.

## Still open
- Hand touches for the finger-to-outline time.
- Decode 3 and prefill 8 tok/s. Candidates, none tried: find out why decode's GPU time grows with heat; read the GPU's outputs through a
  cacheable mapping (9 ms a token); fewer heat readings (16 ms).
- A real GPU fault, hang or 65 C stop during a reply has not happened on the phone.
- `op` line for a head computed by the GPU alone.
