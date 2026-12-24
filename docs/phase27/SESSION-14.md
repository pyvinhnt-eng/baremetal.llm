# Phone session 14: what bounds full Loyal (2026-12-23)

**BARE-METAL HARDWARE VERIFIED.** Nine RAM boots, all PASS, no throttle event of the governor's hard limit, at most 64.7 C.
Code: `db67972f`, before the fault and load-pipeline work reached the kernel. Prompt `long` (261 tokens), 64 tokens out, context 512, GPU level 7.
All seven Loyal runs gave the tokens of the share sweep (`SHARES.md`). Script order: mem, 80 profiled, 60, 80 with 256 KiB reads, 60, 80 profiled,
80 with 256 KiB reads, 60, mem. Each boot waited for a GPU under 42 C. Evidence: `evidence-s14/`.

## Runs
| # | Setting | Load s | of it reading s | Prefill tok/s | Decode tok/s |
|---|---|---|---|---|---|
| 2 | 80 %, profiled | 63.6 | 35.8 | 6.39 | 2.32 |
| 3 | 60 % | 58.2 | 34.9 | 6.40 | 1.72 |
| 4 | 80 %, `bmllm.ufs_kib=256` | 50.4 | 22.2 | 6.39 | 2.15 |
| 5 | 60 % | 57.9 | 34.9 | 6.55 | 1.58 |
| 6 | 80 %, profiled | 64.0 | 35.8 | 6.08 | 2.06 |
| 7 | 80 %, `bmllm.ufs_kib=256` | 51.1 | 22.9 | 6.09 | 2.04 |
| 8 | 60 % | 57.7 | 34.9 | 6.05 | 1.49 |

- **Reads of 256 KiB save 13 s of loading** (two of two; checksum right). They stay opt-in until the new loader ran with them.
- **60 % is not better than 80 %** for the prompt and clearly slower in decode (1.49 to 1.72 against 2.04 to 2.32). With the sweep, 70 % reads a prompt fastest, 80 to 90 % decodes fastest.
- Speeds fell during the session in every setting, as the phone warmed. Compare settings only between neighbours.
- The profiled runs were not slower than the unprofiled ones beside them, so the profile's cost is below this noise.

## Where a decoded token goes (80 %, runs 2 and 6)
| Part | ms |
|---|---|
| CPU rows beside the GPU | 182, 214 |
| waiting for the GPU after them | 41, 24 |
| reading back and the rest of the wait | 37, 45 |
| CPU matmuls: nearly all the `Q3_K` output head | 89, 106 |
| other CPU operations (delta net, attention, ...) | 56, 67 |
| submitting | 5, 5 |
| outside the backend | 22, 26 |
| **all** | **431, 486** |

The target of 3 tok/s is 333 ms. In run 2 the output head took 86 ms, reading the GPU's outputs 20 ms, heat checks 16 ms.
For a prompt token (157, 165 ms; the target is 125): the GPU bounds the matrices; reading its outputs takes 20 ms.

## Memory (two boots, MB/s)
| | alone | beside the other's reads |
|---|---|---|
| CPU read | 10,843 and 10,732 | 14,050 and 14,020 |
| GPU read | 36,462 and 36,436 | 29,088 and 29,078 |

The CPU read 30 % faster beside the GPU's reads. Repeated, cause not known. The benchmark cannot tell: it measures the CPU alone before the
GPU is started and all else after it, and beside the GPU's `add` the CPU read 10.7 GB/s, as alone. No vote of ours explains it. To settle it, run the CPU
pass before the start, after it with the GPU idle, and beside the GPU's reads. The output head asks for 5 to 6 GB/s, half of what the CPU reads
alone, so it is probably bound by computing, not by memory (INFERRED).

An empty submission takes about 20 us, of which the GPU is busy 5.

## Next
Stream E: the output head on the GPU. Stream F: read-back, heat checks, CPU operations. Then one session with the new loader and 256 KiB reads together.
