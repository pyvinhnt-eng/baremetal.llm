# Full Loyal with a GPU copy on bare metal: the memory sum (J-EXEC-4)

**ESTIMATE, arithmetic only.** There is no GPU driver in the bare-metal kernel
and no loader that splits a matrix between a CPU and a GPU copy. Nothing here
was run. The GPU rows of this table assume both exist.

## The RAM the boot code has

| Figure | Bytes | Source |
|---|---:|---|
| DRAM banks, `0x80000000 + 0x3bb00000` and `0xc0000000 + 0x1c0000000` | 8,517,582,848 | DTB `/memory`, `docs/hardware/alioth-first-boot.md` |
| **Heap after boot** (banks less kernel, stacks, DTB, memreserve, all 22 reserved-memory nodes, framebuffer, ramoops, DSU pages) | 8,129,880,896 | `heap free=0x1e4942340`, `benchmarks/results/alioth-baremetal/phase24-hardware/2026-12-22/loyal-1.log`; exclusions in `platform/alioth/src/boot.rs` |
| Largest extent (bank 2) | 7,516,192,768 | same log, `heap-extent base=0xc0000000` |

The reserved regions and the firmware's memory are therefore already out of the
heap figure. There is no OS to subtract; 64 MiB is kept free, as the kernel's
own load budget does (`docs/phase24/MEMORY.md`, `kernel/src/tui_mode.rs`).

## What goes in it

| Part | Bytes | Source |
|---|---:|---|
| File as loaded (all weights, header) | 6,163,839,520 | the file; `docs/phase24/MEMORY.md` |
| of which ternary matrices | 5,131,468,800 | its tensor table |
| GPU copy of all ternary rows, `tq1` / `t2` | 5,321,523,200 / 6,461,849,600 | tensor table, 56 / 68 bytes a block (`adreno-repack`) |
| Model copies and tokenizer tables | 27,829,760 | allocated, `docs/phase24/MEMORY.md` |
| KV, recurrent, conv, scratch, context 512, F32 | 231,371,948 | allocated, same |
| The same at context 2048 / 8192 | 432.7 / 1238.3 million | `Session::plan`, same |
| GPU activations, outputs, command buffers | 16 million | ESTIMATE from the buffer shapes; GPU page tables and firmware are not counted |

The bare-metal run of the CPU path left 1,704,742,368 bytes free at context 512
(the log above), which agrees with the CPU row below less the reserve.

## Result

GPU shares are percent of each ternary matrix's rows at prefill/decode. The CPU
keeps the file form of the rows that either phase computes on it, so the copy
dropped is the **smaller** share and the GPU holds the **larger**. Cells: need,
then what is left (GB, 10^9).

| Layout, shares | weights | context 512 | 2048 | 8192 |
|---|---:|---|---|---|
| CPU only | 6.16 | 6.51, +1.62 | 6.71, +1.42 | 7.51, +0.62 |
| `tq1` 50/50 | 6.26 | 6.60, +1.53 | 6.80, +1.33 | 7.61, +0.52 |
| `tq1` 60/60 | 6.28 | 6.62, +1.51 | 6.82, +1.31 | 7.63, +0.50 |
| `tq1` 50/60 | 6.79 | 7.13, +1.00 | 7.33, +0.80 | 8.14, **-0.01** |
| `tq1` 100/100 | 6.35 | 6.70, +1.43 | 6.90, +1.23 | 7.70, +0.43 |
| `t2` 40/40 | 6.70 | 7.04, +1.09 | 7.24, +0.89 | 8.04, +0.09 |
| `t2` 50/50 | 6.83 | 7.17, +0.96 | 7.37, +0.76 | 8.18, **-0.05** |
| `t2` 60/60 | 6.96 | 7.30, +0.83 | 7.51, +0.62 | 8.31, **-0.18** |
| `t2` 65/65 | 7.03 | 7.37, +0.76 | 7.57, +0.56 | 8.38, **-0.25** |
| `t2` 50/60 | 7.47 | 7.82, +0.31 | 8.02, +0.11 | 8.82, **-0.69** |
| `t2` 100/100 | 7.49 | 7.84, +0.29 | 8.04, +0.09 | 8.84, **-0.71** |

**Nothing dropped** (the whole file kept beside the GPU copy) does not fit at
any share from 40 % up: `tq1` at 40 % already needs 8.29 GB of weights.

So, by this arithmetic:

- Equal shares fit at contexts 512 and 2048 in both layouts, and at 8192 in
  `tq1`; `t2` at 8192 fits only up to about 40 %.
- Two different shares cost 0.51 GB per 10 points between them (the ternary
  rows the CPU keeps), in either layout. The Android `auto` default (50/60) is not the
  choice for bare metal.
- A margin under 0.3 GB should not be relied on.

## What the sum does not settle

- **Contiguity.** Only bank 2 has room for anything over about 183 MB. Today's
  loader makes one buffer of the file. A split loader must place the CPU rows,
  the GPU buffers (at most some tens of MB each) and the KV (one buffer) so
  that the big pieces fit bank 2.
- **Loading.** The file must be read and converted a piece at a time, since a
  whole-file buffer and the GPU copy do not fit together. That loader is not
  written.
- **A GPU fault** leaves no CPU copy of the dropped rows: they would have to be
  read from storage again (the load above took 80 s), or the run stops.

## The placement plan's numbers (J-EXEC-5, HOST TESTED; they replace the table above)

`split_load::plan::place` over the 12 free extents of the boot log, from the full file's header
(`split_files.rs`, `the_plan_for_full_loyal`). Nothing was loaded or run on bare metal. The
`Session::plan` sizes are 231,371,948 / 432,747,692 / 1,238,250,668 bytes. The total includes
64 MiB of GPU working buffers (ESTIMATE), 5 MiB of load scratch, model copies, tokenizer and the
64 MiB reserve. Cells: total need in bytes, then bytes left, or **refused**.

| Layout, share | context 512 | 2048 | 8192 |
|---|---|---|---|
| `t2` 60 | 7,361,062,092; 768,802,400 | 7,562,437,836; 567,422,560 | 8,367,940,812; **refused** |
| `t2` 50 | 7,227,692,236; 902,173,280 | 7,429,067,980; 700,797,536 | 8,234,570,956; **refused** |
| `t2` 65 | 7,427,295,436; 702,573,152 | 7,628,671,180; 501,197,408 | 8,434,174,156; **refused** |
| `t2` 40 | 7,094,700,236; 1,035,167,008 | 7,296,075,980; 833,796,064 | 8,101,578,956; 28,293,088 |
| `tq1` 60 | 6,676,866,252; 1,452,997,696 | 6,878,241,996; 1,251,621,952 | 7,683,744,972; 446,118,976 |
| `tq1` 50 | 6,657,529,036; 1,472,340,576 | 6,858,904,780; 1,270,964,832 | 7,664,407,756; 465,461,856 |
| `tq1` 65 | 6,686,673,100; 1,443,189,664 | 6,888,048,844; 1,241,813,920 | 7,693,551,820; 436,310,944 |

The refusals are of total size: at `t2` 60, context 8192, 247,380,992 bytes are unplaced.
The split loader is now written (`SPLIT-LOAD.md`), as is the reread after a GPU fault; contiguity
is settled by the plan as far as arithmetic goes. The GPU driver and the wiring followed; the measured sum is in `LOYAL-GPU.md`.
