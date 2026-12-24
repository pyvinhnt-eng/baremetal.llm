# Full Loyal by GPU share (2026-12-23, bare metal, owner approved)

BARE-METAL HARDWARE VERIFIED. Kernel at `c1a210a7`, 64 layers, prompt `long` (261 tokens), 64 tokens written, context 512,
GPU level 7 with its heat steps, CPU governor on, memory at 2092 MHz. Eleven RAM boots, order changed each round, each
started with the GPU at or under 41.8 C. All eleven wrote the same 64 tokens. Logs: `evidence-shares/`, `summary.py` there prints the table.

| GPU share | Prompt, tok/s: median (range) | Writing, tok/s: median (range) | Load, s | Heap left, MB |
|---|---|---|---|---|
| CPU only (2 runs) | 3.79 (3.65 to 3.93) | 1.04 (0.95 to 1.13) | 48, 49 | |
| 70 % (3 runs) | **6.87** (6.85 to 6.88) | 1.78 (1.76 to 2.06) | 61 | 596 |
| 80 % (3 runs) | 6.17 (6.14 to 6.29) | 2.13 (2.10 to 2.30) | 63 to 64 | 458 |
| 90 % (3 runs) | 5.84 (5.83 to 5.94) | **2.15** (2.08 to 2.23) | 65 to 66 | 321 |

- **The phases want different shares.** The prompt gets slower with every step from 70 to 90; writing gains from 70 to 80 and
  then nothing. 80 % stays the default. 60 % was not run: the prompt may gain further there.
- **Different shares for the two phases do not fit** full Loyal: the CPU would keep the rows between them, 0.51 GB per 10 points,
  more than the heap has left (arithmetic, not tried).
- **Heat limits writing.** After the prompt the CPU is at 62 to 65 C and the governor holds the fast cores at 1.2 to 1.4 GHz of 2.42, the L3
  cache with them. At 70 %, where the CPU does most, 1382 MHz gave 2.06 and 1162 to 1189 MHz gave 1.76 and 1.78.
- The first round of each setting wrote fastest; the later boots started from a warmer phone (the GPU sensor alone does not show it).
- Phase 26's 2.36 came after a prompt of 10 tokens. After 261 tokens it is about 2.1 to 2.3.
- The kernel with the fixes of GPU review 2 ran in all nine GPU boots: F1 (rest during the load) works; F2 was not provoked.

Targets: writing 3 and prompt 8 tok/s are **not reached**.
