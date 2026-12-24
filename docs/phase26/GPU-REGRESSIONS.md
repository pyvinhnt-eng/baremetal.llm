# What went wrong or got slower, and its state

| What | Found | State |
|---|---|---|
| `dp2acc` kernels gave wrong words | session 1 | fixed in the compiler (register parity), regression vectors kept |
| Uncached output reads and per-call overhead made whole models up to 16 times slower | session 6 | fixed in session 7 |
| GPU speeds reported twice too high (two operations a weight) | session 8 | corrected in the pages, marked where they stood |
| `--soak` gave up the GPU clock after the first run | session 11 | fixed, repeated in session 12 |
| Review findings R1 to R8 | an internal review | fixed; R4's free and R7 not run on the phone |
| Speeds halved while the phone dozed | session 12 | scripts wake it and repeat or record it |

## Slower with the GPU, by design off
- Every `Q4_0` model when writing, by 40 to 65 % at a 33 % share. `auto` leaves them on the CPU.
- `--gpu` with `Q4_0` also slows the CPU's own part (session 13), probably because the faster CPU layout is not made.
- Loyal with all rows on the GPU instead of 80 %: 7.17 against 8.57 tok/s.

## The CPU alone
No GPU option means no GPU memory and the same code path. `--affinity auto` is the new Android default: +20 to 24 %
writing on the small models; TinyLlama's prompt speed fell 4 % (session 10). The worker pool of 26A runs in all
bare-metal images of 2026-12-23; no before-and-after timing exists on the phone.
