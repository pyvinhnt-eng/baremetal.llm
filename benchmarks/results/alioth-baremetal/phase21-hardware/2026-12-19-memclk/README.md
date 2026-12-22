# POCO F3: memory clock, K-quants, Q8_0x4 and GPU accuracy, 2026-12-19

Owner-approved window. RAM-only `fastboot boot`, UFS read-only from bare metal,
no partition flashed. Evidence class: PHYSICAL VERIFIED for these runs only.
Code: the `km-*` and `q8-*` images are commit `b2b0712`. The earlier `mem-*`,
`qwen-*`, `q1*` and `s24-*` images were built while that commit was in
progress; they differ in still accepting a 2736 MHz request.

## Why bare-metal Qwen3.5 decode was slower than Android

Same probe code on both (`bmllm membench`, `bmllm.mode=memprobe`), 4 big cores:

| System | 1 core GB/s | Pool GB/s | Latency ns |
|---|---|---|---|
| Android | 21.6 | 25.0 | 145 |
| Bare metal, boot loader's request | 19.0 | 17.8 | 202 |
| Bare metal, `memclk=1804` | 20.4 | 20.0 | 182 |
| Bare metal, `memclk=2092` | 21.3 | 21.8 | 154 |
| Bare metal, 2736 requested | 21.2 | 21.8 | 154 |

2736 measured like 2092, so only 1804 and 2092 are accepted now. Android
requested 2092 MHz most of the time during the run (`mem_latency` governor).
The single-core figure differs little; the shared bandwidth and latency do.

## Qwen3.5-0.8B Q4_0 decode (Android, same day: 45.4-45.8 tok/s, 64 tokens)

| CPU setting | memclk | Tokens | Prefill tok/s | Decode tok/s | Peak C | Result |
|---|---|---|---|---|---|---|
| max | off | 64 | 126.9, 128.6 | 36.52, 36.57 | 66 | PASS, 8 guard steps in run 1 |
| max | off | 24 | 128.7 | 37.24 | 69 | PASS |
| max | 2092 | 24 | 144.1 | **45.71** | 71 | PASS, 4 guard steps |
| max | 2092, 2736 | 64 | - | - | 70+ | **stopped: OverTemperature** |
| 15 | off | 64 | 124.4 | 36.60 | 60 | PASS |
| 15 | 2092, 2736 | 64 | - | - | 67 | **stopped: RapidRise** |
| 12 | 2736 | 64 | - | - | 63 | **stopped: RapidRise** |
| 10 | off | 64 | 106.3 | 34.54 | 57 | PASS |
| 10 | 2092 | 64 | 112.9 | **42.43** | 60 | PASS |
| 10 | 2736 | 64 | 112.8, 112.6 | 42.43, 42.43 | 60 | PASS |

The thermal limits were not changed; the stops are the guard working. The
24-token row shows the speed, not a sustained rate. CPU 10 with memclk 2092 is
the fastest setting that finished 64 tokens. Tokens are identical in every
run that finished. Runs per row: one, or as many as values are listed.

## New formats on bare metal (64 tokens, identical to the hosted engine)

| Model | CPU | memclk | Prefill tok/s | Decode tok/s | Peak C |
|---|---|---|---|---|---|
| Qwen3.5-0.8B Q4_K_M | max | off | 71.4 | 20.01 | 69 |
| Qwen3.5-0.8B Q4_K_M | 10 | 2092 | 57.1 | 19.72 | 61 |
| SmolLM2-135M-Instruct Q8_0 (Q8_0x4) | max | off | 414.8 | 120.23 | 67 |
| SmolLM2-135M-Instruct Q8_0, `repack=off` | max | off | 363.6 | 119.06 | 64 |
| SmolLM2-135M-Instruct Q8_0 (Q8_0x4) | 10 | 2092 | 414.0, 413.0 | 132.74, 132.82 | 53 |

K-quant decode does not gain from faster memory. Prompts have 4 tokens, so
prefill rates are short-prompt figures.

## Model disk

The DSU `system_gsi` image was replaced (700 MiB FAT32, Qwen3.5 Q4_K_M and
SmolLM2 Q8_0 with sidecars), then `gsi_tool disable`d. Before the raw write the
72 extents from `lp_metadata` (`lp.py`) matched the file system's own map of the
image file (`fiemap.c`) exactly; the read-back SHA-256 equals the image. The
phone rebooted once between install and write (`reboot,adb`, cause unknown); no
raw write was running.

## Vulkan accuracy bound (Android, Adreno 650, SmolLM2-135M Q8_0)

Rule fixed before measuring: 1.25 x the largest difference from the f32 oracle
over 16 calibration prompts, rounded up to two digits; check on other prompts.

| Backend | Calibration max (16) | Held-out max (8) | Original max (3) | Bound | Result |
|---|---|---|---|---|---|
| Vulkan | 1.734495163e-4 | 1.792907715e-4 | 1.449584961e-4 | 2.2e-4 (new) | 10/10 PASS |
| OUNPU CPU | 2.107620239e-4 (Mac) | 1.382827759e-4 | 1.420974731e-4 | 1.43e-4 (unchanged) | 10/10 PASS |

The CPU backend also exceeds 1.43e-4 on one calibration prompt, so that number
describes the three original prompts, not the backend's general error.

## Sustained runs, 2026-12-20: none lasted (`sk-*.log`)

`bmllm.mode=soak`, asked for 600 s (memclk on) and 300 s (off). The thermal
guard stopped all four within seconds for `RapidRise` (8 C within 10 s), with
and without the faster memory, well below the 70 C limit.

| Model | CPU | memclk | Start C | Stop C | Decode tok/s before the stop |
|---|---|---|---|---|---|
| SmolLM2 Q8_0 | 10 | 2092 | 43.0 | 51.2 | 142.0 |
| Qwen3.5 Q4_K_M | 10 | 2092 | 46.9 | 55.8 | 19.8 |
| SmolLM2 Q8_0 | 10 | off | 44.9 | 53.9 | 119.3 |
| Qwen3.5 Q4_K_M | max | off | 58.5 | 67.8 | - |

So `bmllm.memclk` stays opt-in, and no sustained rate is known for any of these
settings. The guard was not changed.

## With the thermal ramp (`bmllm.ramp=on`, commit `13b4fc2`), 2026-12-20: PASS

Same settings (`cpufreq=10 memclk=2092`), guard limits unchanged. The ramp
images `rp-*` (60 s) were built just before that commit from the same code.
One run each. "Average" is generated tokens over wall time, prefill included.

| Model | Length | Best tok/s | Last tok/s | Average tok/s | Peak C | Mismatches |
|---|---|---|---|---|---|---|
| SmolLM2 Q8_0 | 60 s | 142.2 | 142.1 | 94 | 55 | 0 of 88 |
| Qwen3.5 Q4_K_M | 60 s | 19.8 | 19.8 | 16 | 56 | 0 of 15 |
| SmolLM2 Q8_0 | 600 s | 141.8 | see log | 125 | 65 | 0 of 1175 |
| Qwen3.5 Q4_K_M | 600 s | 18.6 | see log | 17 | 65 | 0 of 158 |

A mismatch is a repeat whose 64 tokens differ from the run's first pass. In the
600 s runs the guard lowered the clocks at 65 C (Q8_0 twice, Q4_K_M once) and
they then stayed lower. The ramp needs about 50 s to reach full speed, and it
restarts for every admitted run, so short replies are slower with it.
