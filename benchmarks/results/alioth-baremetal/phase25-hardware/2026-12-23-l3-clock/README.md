# L3 cache clock, Qwen3.5-0.8B Q4_K_M (2026-12-23)

HARDWARE VERIFIED on the owner's POCO F3 at 468c7ac. CPU fixed at row 3 (614/1056/1190 MHz), `bmllm.memclk=2092`, 3 runs per row, only `bmllm.l3` changes. No brake or throttle. Generated tokens identical in every row of one prompt length.

| Prompt | L3 | Prefill tok/s | Decode tok/s | Hottest |
|---:|---|---:|---:|---:|
| 2048 | 614 MHz (default, follows the CPU row) | 45.0 | 15.3 | 54.6 C |
| 2048 | 1017 MHz (`bmllm.l3=7`) | 52.2 | 17.8 | 55.8 C |
| 2048 | 1324 MHz (`bmllm.l3=10`) | 55.0 | 18.4 | 57.0 C |
| 128 | 614 MHz (`../2026-12-22-fair-short`) | 67.7 | 20.2 | 51.2 C |
| 128 | 1017 MHz (`bmllm.l3=7`) | 68.7 | 21.8 | 54.6 C |

Our Android build at the same CPU clocks: 53.8, 54.9 and 17.2, 17.4 at 2048 tokens; 74.2, 74.1 and 21.5, 21.5 at 128 (`../2026-12-22-fair-short`). So the L3 clock explains the decode gap and nearly all of the 2048-token prefill gap, but not the 128-token prefill gap (68.7 against 74).

At `bmllm.cpufreq=10` the L3 already runs at 1324 MHz, so this matters only when the CPU row is low: a hot phone or a low row limit. Start temperatures differ between runs, so the last column is only a rough guide to the extra heat. The default is unchanged.
