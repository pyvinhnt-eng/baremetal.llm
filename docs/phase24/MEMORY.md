# Loyal 6GB memory: what it really needs

Evidence: HOST TESTED on an Apple M5 (10 cores, 24 GB), macOS, CPU only,
2026-12-22. Only the bare-metal POCO F3 run noted below was on a phone.

The file is 6163839520 bytes (5.74 GiB), of which 6152718336 are packed
weights. **The model does not run in 6 GB of RAM with resident weights.**

## Resident and paged totals

Heap bytes, in GiB (1 GiB = 2^30). "Resident" is the whole file, the model's
own copies (10.7 MB), the tokenizer (17.1 MB) and the session. "Paged floor"
is header metadata, the model copies, the session and one 1 MiB frame, without
a tokenizer (the paged driver takes token ids). Session figures come from
`Session::plan` at the default prefill batch of 16; `bmllm run` uses 64, which
adds 18.6 MB.

| Context | KV type | Session (MiB) | Resident (GiB) | Paged floor (GiB) |
|---:|---|---:|---:|---:|
| 512 | f32 | 220.7 | 5.98 | 0.23 |
| 512 | f16 | 188.7 | 5.95 | 0.20 |
| 512 | q8_0 | 173.7 | 5.94 | 0.18 |
| 2048 | f32 | 412.7 | 6.17 | 0.41 |
| 2048 | f16 | 284.7 | 6.04 | 0.29 |
| 2048 | q8_0 | 224.7 | 5.99 | 0.23 |
| 8192 | f32 | 1180.9 | 6.92 | 1.16 |
| 8192 | f16 | 668.9 | 6.42 | 0.66 |
| 8192 | q8_0 | 428.9 | 6.19 | 0.43 |
| 262144 | f32 | 32932.6 | 37.93 | 32.17 |
| 262144 | f16 | 16548.6 | 21.93 | 16.17 |
| 262144 | q8_0 | 8868.6 | 14.43 | 8.67 |

The DeltaNet recurrent state is 144 MiB and the convolution history 5.6 MiB at
every context length. Only attention KV grows. F16 and Q8_0 KV change the
numbers the model computes; the parity runs used F32.

Heap is not the whole process: code, thread stacks and allocator overhead come
on top (11 to 24 MB over the heap in the paged runs below).

## What this means for phones

These are deductions from the table. How much RAM Android gives one app was not
measured.

* **6 GB phone.** Resident needs 5.94 GiB or more before the OS and every other
  process. It does not fit. Paged inference fits at contexts up to 8192 given
  about 1 GiB, but see the speed below.
* **8 GB phone (the owner's POCO F3).** See the next section: bare metal fits
  by arithmetic up to context 8192; Android leaves very little.
* **16 GB phone.** Resident needs about 6 to 7 GiB up to context 8192, which is
  plausible if the OS grants one app that much; untested. The full 262144
  context does not fit: even Q8_0 KV needs 14.4 GiB resident.

## 8 GB POCO F3 (alioth)

**HARDWARE VERIFIED 2026-12-22: Loyal loads and runs on this phone** (80 s to
load, 0.51 tok/s decode at modest clocks, tokens equal to the Mac's); see
`benchmarks/results/alioth-baremetal/phase24-hardware/2026-12-22/`. The rest of
this section was written before that run, from repository records and source.

### Bare metal, resident

The stage-2 boot logs show about 7.6 GiB of free heap
(`docs/hardware/alioth-first-boot.md`), and the second DRAM bank,
`0xc0000000 + 0x1c0000000` (7.00 GiB), appears as a single heap extent (Phase 19
and 21 boot logs). The stage-2 MMU maps the first 10 GiB, which ends exactly at
the top of that bank.

* **One 5.74 GiB buffer.** `bmllm.model=` loads through
  `load_verified_file_with_policy_estimated` into a single contiguous buffer of
  the file size plus 31 bytes. No other extent is larger than about 183 MB, so
  it can only come from bank 2, which leaves 1.26 GiB there.
* **No second copy.** The SHA-256 is computed over the loaded buffer in place,
  repacking is in place (and Loyal has nothing to repack), and only the small
  tensors (10.7 MB) are copied. The heap is first fit from the lowest address,
  so small early allocations do not split bank 2.
* **Pre-load gate.** The kernel estimates F32 KV at context 2048 with a 64 MiB
  reserve: about 6.72e9 bytes against about 8.16e9 free, so it would be
  admitted.
* **Contexts.** 512, 2048 and 8192 fit for F32, F16 and Q8_0 KV. KV is one
  contiguous buffer, so what bank 2 has left bounds it: at most about 10
  thousand tokens with F32, 20 thousand with F16 and 38 thousand with Q8_0,
  less whatever else lands in bank 2. 262144 does not fit. The kernel's infer
  mode uses up to 512 and chat defaults to 2048; a bench run that asks for the
  full context would be refused.
* **Split files.** Only the single-file loader above was traced for
  `bmllm.model=`.

### The disk path

* **FAT32 cannot hold the file.** A FAT32 file is at most 4 GiB minus 1 byte;
  this one is 6163839520 bytes. The DSU image would have to be exFAT (read-only
  driver, mounted automatically). Every alioth boot log in the repository that
  names its filesystem says FAT32; the exFAT run (`docs/phase20`, H20-02) has no
  recorded hardware result.
* **The image must grow.** The logged image is 1228800 sectors (about 0.6 GB).
  The owner would have to create one larger than the file.

### Load time

| Measured rate | Source | Time for 6163839520 bytes |
|---|---|---:|
| about 1.4 MB/s | `docs/phase19/REPORT.md` (2026-12-17) | about 73 minutes |
| 32 to 50 MiB/s | alioth `MODEL_LOAD` lines, `phase21-hardware` (2026-12-19), SHA-256 included | about 2 to 3 minutes |

The later rates were measured on files of 78 to 547 MB from FAT32, not on a
6 GB file from exFAT.

### Android, resident

Android reports `MemTotal: 7777068 kB` (7.42 GiB,
`docs/hardware/device-inventory.md`). Resident F32 leaves about 1.44 GiB at
context 512, 1.25 GiB at 2048 and 0.50 GiB at 8192 for the OS and everything
else. Treat it as not fitting in an ordinary app.

### Paged

The kernel has no paged load path. At the 2026-12-19 bare-metal read rate of
about 42 MiB/s, the 4.9 GB a 1 GiB-budget token reads would take about 110
seconds.

## Estimate against allocation (real file, context 512, F32)

| Class | Estimated | Allocated |
|---|---:|---:|
| File buffer (packed weights, header, tokenizer data) | 6163839551 | 6163839520 |
| Parsed header tables (peak, transient) | 412640 | 167064 |
| Model copies, layer descriptors, rotation tables | 10750834 | 10687882 |
| Tokenizer tables | 46541092 | 17141878 |
| KV, recurrent, conv, scratch, graphs (batch 16) | 231371948 | 231371948 |
| Total | 6452916065 | 6423119090 |
| Paged peak with a 256 MiB frame cache | 512073146 | 511451214 |

Reproduce:

    LOYAL_GGUF=<file> cargo test --release -p platform-hosted \
      --test memory_admission -- --ignored --nocapture --test-threads=1

The estimate is a bound, not exact: the tokenizer formula over-states by 29 MB.

Gaps found and fixed: the rotated-row scratch, the rotation sign tables and
names, the DeltaNet convolution copies, layer descriptors (512 bytes each was
too low), a KV type other than F32, a ledger entry for the model's own heap,
and the frame budget needing to hold the largest small tensor (160 KiB).
`models inspect` now reports a rotated model the engine would refuse as
unsupported, with the reason.

## Refusal

* `--ram-budget-mib N` (`bmllm run` and `paged-bench run`) decides from the
  header, before the file or any frame is allocated, and fails with
  `ModelError::OutOfBudgetEstimate`. It is opt-in: the host measures no free
  RAM.
* `Session::new` with `max_bytes` one byte under its plan fails with
  `OutOfMemoryBudget`, resident and paged. Qwen3.5 builds its fixed-size graph
  templates (about 23 KB) before that comparison.
* `--max-bytes` bounds the session only, and is checked after the file is read.
* A refused resident run is never turned into a paged one.

## Paged runs of the real file

Prompt `reference/raw-prompt.txt` (9 tokens), context 512, F32 KV, 8 generated
tokens, `--ram-budget-mib`, 1 MiB frames, MRU eviction, warm OS file cache.
Every run produced `16267 40134 20042 303 780 944 36023 69532`, the same ids as
resident. Pages are whole rows, and activations are rotated as in the resident
path.

| Run | Peak heap (bytes) | Decode tok/s | Read per decode token |
|---|---:|---:|---:|
| Resident | 6449304448 (process footprint) | 2.01 | 0 |
| Paged, 1 GiB | 1071387618 | 1.52 | 4.90 GB |
| Paged, 3 GiB | 3214996018 | 1.94 | 2.75 GB |

The machine was shared, so treat tok/s as rough (another 1 GiB run gave 0.85).
With 64 KiB frames the 1 GiB run fell to 0.12 tok/s, because the frame cache
searches its frames linearly.

**Paging is correct but not usable for interactive text on a phone.** The
speeds above come from a Mac's file cache. A phone reads storage instead:
divide the bytes per token by its measured read bandwidth. At an assumed
1 GB/s that is 4.9 s per token with 1 GiB and 2.75 s with 3 GiB; at 2 GB/s,
2.4 s and 1.4 s, plus compute. A 9-token prompt also reads 5.7 GB.
