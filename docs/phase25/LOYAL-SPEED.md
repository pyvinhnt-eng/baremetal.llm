# Phase 25C: Loyal speed

Goal: a faster `TQ1_0` x `Q8_K` product and rotation on Cortex-A77, with the
same bits. Everything measured here is from an Apple M5 (HOST TESTED,
2026-12-22). Nothing has run on the phone; statements about the A77 are
**PROPOSED**.

## Result on the Mac

`bmllm bench --prompt-tokens 64 --gen 16 --ctx 512 --workers 4`, medians of 3
alternating runs of each binary (tok/s):

| Binary | Prefill | Decode |
|---|---:|---:|
| start (`efa7984`) | 12.20 | 6.03 |
| tiled kernel | 16.10 | 6.04 |
| tiled kernel + rotation (final) | 16.88 | 6.12 |

Prefill is 1.3 to 1.4 times faster. **Decode is unchanged.** Raw values:
`benchmarks/results/phase25-host/loyal-m5-e2e.csv`. Other programs were
running; a second set (96 prompt tokens, tiled 16.17 / 5.71, final
16.26 / 5.82) does not separate the two changed binaries.

## 1. Where the time goes

macOS `sample`, 4 workers, before any change. Shares of all thread samples.

| Part | Decode | Prefill (101 tokens) |
|---|---:|---:|
| `TQ1_0` dots | 76% | 89% |
| `Q3_K` output head | 8% | under 1% |
| pool waiting and spinning | about 12% | about 5% |
| DeltaNet recurrence | 1% | 3% |
| rotation (serial, one thread) | 0.3% (about 1% of wall) | 0.9% (about 3.5% of wall) |
| attention | under 0.1% | 0.2% |

The `--op-profile` flag gives the same picture but counts all matmul types
together.

## 2. Kernel cost per block on the A77

Source: *Arm Cortex-A77 Software Optimization Guide*, r1p1, issue 4.0, the
Advanced SIMD tables.

| Instruction | Latency | Per cycle | Pipes |
|---|---:|---:|---|
| `ADD`, `SUB`, `CMHI` | 2 | 2 | V0, V1 |
| `SDOT` | 2 | 2 | V |
| `MUL` (16B) | 5 | 1/2 | V0 only |

For one weight row and 16 elements, unpacking is 2 `CMHI`, 1 `SUB` and 1
`MUL` (the next byte, `q * 3`), which is 5 pipe-cycles. Each token then adds
one `SDOT`. So for one token unpacking is 5 of 6 pipe-cycles, and it is the
thing to share.

The `MUL` chain is one per row and source (8 live in the first 160 elements,
4 after). At 2 cycles of V0 each, a round of 4 or 8 takes 8 or 16 cycles,
longer than the 5-cycle latency, so the pipe limits it and not the chain.

Variants tried (kernel bench, Mac):

| Variant | Before → after | Kept |
|---|---|---|
| next byte by two `ADD`s instead of `MUL` | 1 token, streamed: 1.55 → 1.83 ms | no; same 5 pipe-cycles on the A77 by the table, so it stays in the probe |
| one token, vector f32 sums (`fused`) | streamed: 1.557 → 1.549 ms | no, no gain |
| `PRFM` 640 bytes ahead on the weights | streamed: 1.513 → 1.521 ms | no |
| 8 rows per pass | not tried | the four-row kernel already fills the registers |

Four rows already share every activation load.

## 3. Tiled product (kept, above 4 tokens)

Each block of 4 rows is unpacked once into 1 KiB on the stack and used by up
to 32 tokens. The earlier kernel unpacked it once per group of 4 tokens.

Kernel bench, one core, 5120 columns, GMAC/s
(`benchmarks/results/phase25-host/tq1-kernels-m5.txt`):

| Tokens | 64 rows: before → after | 16384 rows: before → after | Used |
|---:|---|---|---|
| 1 | 41 → 45 | 54 → 42 | earlier kernel |
| 4 | 127 → 111 | 122 → 100 | earlier kernel |
| 8 | 127 → 146 | 122 → 140 | tiled |
| 16 | 127 → 166 | 122 → 157 | tiled |

The 64-row, one-token figures are the first case of each run and moved between
31 and 56 GMAC/s from run to run; trust the 16384-row column there.

No extra copy of the weights: the only new memory is stack (1 KiB of trits,
512 B of sums).

**Superseded, see section 6.** For 16 tokens and 4 rows the pipe count per 16
elements falls from 4 x (20 + 16) = 144 pipe-cycles to 20 + 64 = 84, a bound
of 1.7 times. Loads, stores and register spills are not counted. The earlier
four-token kernel needs 16 accumulators and 16 byte registers at once, more
than fits in 32 with its constants, so the gain may be larger than on the
Mac. I expect phone prefill to go from 0.68 to about 0.9 to 1.1 tok/s, and
decode to stay near 0.51.

## 4. Rotation (kept)

`fwht_blocks_fast` does two butterfly levels per pass so the compiler
vectorizes from the first level. Same f32 operations in the same order;
`fwht_blocks` stays the reference. Safe Rust, no SIMD intrinsics.

| Row, block 1024 | `fwht_blocks` | `fwht_blocks_fast` |
|---|---:|---:|
| 5120 | 7.0 us | 3.2 us |
| 17408 | 9.9 us | 5.3 us |

(Best of 3000, a one-off harness, not committed.) This is about half of a 1 to
4% share, below what the end-to-end runs can resolve.

Not tried: rotating the rows of a prefill batch in parallel. It is still
serial on one thread while the others wait.

## 5. Scheduling (no change)

The pool already hands out 4 tasks per worker, claimed dynamically. Tried 1
(close to a static split) and 16. Medians of 3, prefill / decode tok/s:

| Workers | 1 task | 4 tasks | 16 tasks |
|---:|---|---|---|
| 4 | 11.50 / 4.19 | 10.90 / 4.28 | 12.09 / 4.39 |
| 10 | 20.39 / 4.70 | 23.65 / 4.48 | 15.00 / 4.11 |

Runs of one binary differ by up to 2x (other programs were running), so **no
conclusion**; `TASKS_PER_WORKER` stays 4. The M5 is also a poor stand-in for
four equal A77 cores.

## 6. The phone run, and the real limit

First `tq1probe` run on the POCO F3 (`bmllm.cpufreq=10`, prime core requested
at 1977 MHz, clock not measured during the run). Every case `same=true`.
Pool, 8192 rows, GMAC/s: 1 token 18.92; 4 tokens 30.23 (tiled 26.49);
8 tokens 30.26 to 31.72; 16 tokens 30.31 to 34.55. The add variants never won
and the one-token `fused` kernel never won; both are removed. One core did
about 2.8 MAC per cycle on one token, against 5.3 allowed by the pipes.

### Cause: strict alignment

`aarch64-unknown-none` builds with `+strict-align`. A 16-byte load from an
address the compiler cannot prove aligned becomes 16 `LDRB`s joined by shifts
and `ORR`s. Rows of 54-byte blocks and activations at offset 4 are never
provably aligned, so every weight and activation vector was built this way: the
one-row kernel had about 290 byte loads per block for 16 `SDOT`s. Weight
vectors also went to the stack as two 8-byte stores and came back as one
16-byte load, which cannot be forwarded. The Mac build has neither.

The CPU never needed it: `mmu.rs` clears `SCTLR_EL1.A`, and `LD1` of bytes
needs only byte alignment in any case. The kernels now name `LD1`
(`load16`, `load8` in `ternary.rs`). The target settings are unchanged,
because early boot runs with the MMU off.

### Instructions, counted

Exact retired instructions from the bare-metal binary in QEMU with `-icount`
(`benchmarks/results/phase25-host/tq1-instructions-qemu.txt`), per thousand
multiply-adds:

| Tokens | before (`bytewise`) | `inter4` | `inter2` | `tiled4x4` | `tiled2x8` |
|---:|---:|---:|---:|---:|---:|
| 1 | 1523 | 452 | 467 | 631 | 691 |
| 2 | 1144 | 300 | 328 | 407 | 436 |
| 4 | 959 | 268 | 254 | 243 | 309 |
| 8 | 959 | 268 | 254 | 187 | 237 |
| 16 | 959 | 268 | 254 | 159 | 205 |
| 32 | 959 | 268 | 254 | 145 | 189 |

1523 at 2.8 MAC per cycle is 4.3 instructions per cycle: the old kernel was
limited by instruction count, not by the pipes or memory.

For one block of 4 rows and one token the section 2 table gives about 390
instructions (16 layers x (16 unpack + 4 `SDOT` + 1 load), plus sources,
scales and the reduction); `inter4` retires 463, the old kernel about 1560.
The float work is one reduction per block and token group (about 15
instructions per token and block). The 16 `bsums` are not read: trits are
signed and need no offset.

Single stages per block of 4 rows: unpacking 373 instructions; `SDOT` of
ready trits 193 (1 token) and 506 (4 tokens); reduction 59 (4 tokens).

Spills: the new kernels keep the trits in registers for one token. The
four-token shapes still spill some vectors with whole 16-byte `STR`/`LDR`,
which forward (about 7 cycles a round trip in the earlier `spill_chain` probe).

### What is used

After this run: up to 4 tokens `inter4`, above that `tiled4x4`. Section 8
changes the first to `inter2` and removes the other shapes.

**PROPOSED:** for one token the pipes now bind first (5.3 MAC per cycle, about
10.5 GMAC/s at 1977 MHz), so I expect 8 to 10 GMAC/s on core 7 against 5.6,
and at 16 tokens more than twice the 10 measured. Phone decode would go from
0.51 to about 0.65 to 0.75 tok/s.

`Q3_K` and `Q2_K` had the same byte loads; section 7 covers them and the rest
of the image.

## 7. Byte loads in the rest of the image

### Fixed

Every function of `backend_aarch64` is now free of values assembled from byte
loads. The load helpers live in `neon.rs` and `ternary.rs` uses them too.

| Function | Merge sites before | Note |
|---|---:|---|
| `matmul_q3_k` (and its `q3_sdot` copies) | 1094 | Loyal's output head, once per decoded token |
| `matmul_q2_k` (and `q2_sdot` copies) | 952 | Loyal's `token_embd` type |
| `matmul_q5_k` | 16 | scale and `bsums` decode, byte lane loads |
| `Aarch64::matvec` (inlined paths), `attention_head_q8` | 16, 2 | F16 and F32 tails, Q8 scales |
| `matmul_f16_neon`, `matmul_f16_fp16`, `matvec_f16_fp16`, `matmul_f32` | 13, 1, 1, 12 | software F16 widening and row tails |

`Q3_K` on one core, 31 rows, QEMU `-icount`, retired instructions per thousand
multiply-adds:

| Tokens | before | after |
|---:|---:|---:|
| 1 | 2788 | 1019 |
| 4 | 1645 | 626 |

`Q2_K` was not counted on its own; its change is the same substitution.

### Check

`tools/ci/byte-load-check.py ELF` disassembles the image and fails if any
function of `backend_aarch64` joins loaded bytes into a wider value or loads
single bytes into vector lanes, and if it cannot find the kernels. It runs as
`tools/ci/nostd.sh kernel-byte-loads` (part of `all`, which CI runs, and of
`tools/verify.sh`). `--all` lists every function with merges.

The check reads patterns, not data flow: a chain the compiler builds in some
other shape would pass. It does fail on the image from before this change.

### Found and left

Merge sites in the alioth image after the change. None of these has a measured
share of time.

| Function | Sites | Why left |
|---|---:|---|
| `compute::hadamard::rotate_row` (`apply_signs`) | 24 | reads the `i8` signs 16 at a time, once per rotated row; the crate forbids `unsafe`, so there is no `LD1` |
| `compute::dequantize_row` | 219 | one embedding row per token, against a whole forward pass |
| `backend_scalar` `dot_row_q4_k`, `q5_k`, `q6_k` | 37, 50, 228 | portable scalar crate; on this CPU they run for `Q5_K`/`Q6_K` token tails (batches not a multiple of 4) and without `SDOT`. Not Loyal's types. **The check does not cover them** |
| `backend_scalar::Scalar::matvec`, `attention_head_q8`, `dot_block_*` | 2 to 190 | scalar fallbacks |
| `WeightMatrix::q8_0_block`, `q4_0_block` | 45, 19 | block accessors of the scalar paths |
| `memcpy`, `memmove` (`compiler_builtins`) | 4, 8 | their misaligned head and tail |
| `tui` screens, `screen::flush_state`, `line_colour`, glyph blit | 2 to 48 | UI, a few values per draw |
| exFAT, FAT32, GPT, FDT, GGUF and tokenizer parsing, UFS command | 1 to 112 | headers and metadata, not per-token data |

No merges: SHA-256 (`compress`, `update`), `softmax`, the sampler, DeltaNet,
`attention_head_batch`, `quantize_row_q8_k`, and UFS data copies (through
`memcpy`).

`crates/tui/src/shadow.rs` (the off-screen display copy) is not on this branch;
it is on `quanliew28/p25-touch`. From its source, `row_hash` builds each `u64`
from an 8-byte slice, which this target will likely compile to byte loads. It
runs over every drawn row. Not built or counted here.

## 8. Second phone run

Loyal on the POCO F3 with the `LD1` `TQ1_0` kernels: prefill 0.87 to 3.16
tok/s, decode 0.57 to 0.92 tok/s, tokens identical (`next-loyal.log`, image
`d9d059e`).

`tq1probe` (`tq1probe2.log`), pool of four A77, 8192 rows, GMAC/s. Every case
that ran was `same=true` on one core; that probe did not check pool outputs.

| Tokens | `inter4` | `inter2` | `tiled4x4` |
|---:|---:|---:|---:|
| 1 | 34.95 | 36.64 | 26.61 |
| 2 | 56.44 | 57.40 | 44.46 |
| 4 | 66.44 | 82.85 | 79.35 |
| 5 | 55.60 | 64.06 | 82.96 |
| 8 | 65.19 | 81.74 | 105.62 |
| 16 | 66.38 | 83.28 | 134.49 |

So 1 to 4 tokens now use `inter2`, and from 5 `tiled4x4`. A remainder of at
most 4 tokens after whole tiles of 32 goes to `inter2`; a remainder of 1 to 3
inside a smaller tile stays with the tiled kernel, which already holds the
unpacked block (at 5 tokens it beats `inter2` by 30%).

The run ended `FAIL` with no wrong output: the thermal guard stopped it
(`RapidRise`, 53.9 C) in the last pool cases.

### The output head

The decode profile times each block; the last bucket also holds the output
norm and head. Over 16 passes block 63 took 2803 ms, and the blocks in the
same position of the repeating pattern took 240 to 252 ms. The difference is
about **160 ms per decoded token, about 15%** of the 1.08 s a token took. Most
of it is the `Q3_K` product (248320 x 5120); the figure includes the rotation,
`Q8_K` quantization and norm, and the clock varied under the brake during the
run. That image still had the byte-load `Q3_K` kernel.

**PROPOSED:** section 7 cuts that kernel's instructions 2.7 times. If its time
falls by 1.5 to 2 times, as `TQ1_0` did for a similar cut, the head takes 80
to 105 ms and decode gains about 5 to 8%. Not measured.

`Q2_K` in Loyal is the token embedding, read by `dequantize_row` one row per
token. The `Q2_K` matmul kernel is not on Loyal's path, so fixing it does not
change Loyal's speed.

## Phone measurement

Boot arguments, unchanged:

```
bmllm.stage=2 bmllm.smp=on bmllm.mode=tq1probe bmllm.cpufreq=10 bmllm.memclk=2092 bmllm.usb=acm bmllm.smmu=usb-bypass bmllm.failsafe=reset bmllm.wdt=on bmllm.deadline=300
```

It needs no model, runs under the thermal guard and stops itself after 25 s.
Lines:

* `stage <name>`: unpacking, `SDOT` and reduction alone on core 7;
* `core rows=.. tokens=.. <kernel>`: `inter2` and `tiled4x4`, with MAC per
  cycle, instructions and `mhz=before/during/after`;
* `q3k ...`: the `Q3_K` kernel on core 7, cached rows, 1 and 4 tokens;
* `pool ...`: all pool cores, with the core clock range before and after, each
  output compared with the calling core's;
* `pool q3k`: the `Q3_K` kernel on the pool at 1 token;
* the last line: `PASS`; `FAIL mismatches=N` for a wrong output; or
  `INCOMPLETE reason=heat|time|..` if the run stopped with none wrong.

Wanted from the next run: the two `q3k` lines and `pool q3k`, and a Loyal run
for decode tok/s and the last block's time. There is no earlier probe figure
for `Q3_K`.

In QEMU every case is `same=true` and a shortened time limit ends
`INCOMPLETE reason=time`. QEMU has no sensor, so those runs used temporary
bounded admission and smaller sizes that are not committed.

Host version: `cargo run --release -p backend-aarch64 --example tq1_bench`.

## Checks

| Check | Result |
|---|---|
| `TQ1_0` variants against scalar (all 256 byte values, extreme and random blocks, `SDOT` and plain NEON, 1 to 128 tokens) | pass |
| `cargo test -p compute -p backend-aarch64`, debug and release (round 1) | 59 passed, 0 failed |
| `cargo test -p backend-aarch64`, debug and release (after section 6; includes misaligned buffers) | 34 passed, 0 failed |
| `cargo test --release -p inference-core` | 243 passed, 0 failed, 8 ignored |
| Loyal layer parity (`loyal_layer_parity`) | pass: 31 of 32 next tokens, step 6 differs at margin 0.007, as in `docs/phase24/PARITY.md` |
| 16 greedy tokens of "The quick brown fox jumps over the lazy dog." | unchanged |
| `cargo fmt --check`, `clippy -D warnings` (touched crates) | clean |
| After section 7: backend and `inference-core` tests, layer parity (logits identical to the run before), greedy tokens, `fmt`, `clippy`, byte-load check | pass |
| After section 8: kernels and dispatch against scalar (also 36 and 37 tokens), byte-load check, probe in QEMU | pass |
| `tools/ci/nostd.sh all` | all stages but one pass; `alioth-kernel-clippy` cannot find its model in a fresh worktree and passes when run by hand with `BMLLM_MODEL_PATH` set |

Plain NEON and scalar fallbacks are unchanged; no `i8mm` is used.
