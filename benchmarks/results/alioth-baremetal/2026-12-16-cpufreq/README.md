# alioth bare-metal CPU clocks — 2026-12-16

stories15M q4_0, 8 workers (`bmllm.smp=on`), unattended runs via
`tools/alioth-run.sh`. Clock control: EPSS PERF_STATE (`bmllm.cpufreq=`),
see `platform/alioth/src/cpufreq.rs`.

## Handoff state (read-only probe, `cf-probe.log`)

| cluster | LUT (MHz) | ABL left | running |
|--|--|--|--|
| Silver cpu0-3 | 300 … 1804 (17 rows) | idx 13 = 1516 | 1516 |
| Gold cpu4-6 | 710 … 2419 (18 rows) | idx 0 = 710 | 710 |
| Prime cpu7 | 844 … 2841, 3187 (21 rows) | idx 0 = 844 | 844 |

Hottest CPU sensor 35 C.

## Max clocks (`bmllm.cpufreq=max`)

Requested top rows; running 1804 / 2419 / **2841** MHz (Prime's 3187 MHz
boost row is capped by hardware with all cores active).

| config | prefill tok/s | decode tok/s |
|--|--|--|
| 1 core, ABL clocks (2026-12-16-smp) | 75-76 | 21.3 |
| 8 cores, ABL clocks (2026-12-16-smp) | 598-609 | 187 |
| 8 cores, max clocks (`cf-max*.log`) | 1205-1207 | 326-336 |

## 60 s soak at max clocks (`soak-max.log`)

284 iterations of the 64-token greedy run: decode 302.0-320.9 tok/s
(steady ~305), **0 token mismatches** vs the first iteration, hottest CPU
sensor rising 47 -> 58-59 C (peak sample 64 C), clocks unchanged, thermal
guard never stepped down (thresholds 85/75/100 C). ~20% of TSENS reads in
the guard returned no valid sample (skipped). Ambient/thermal state of the
phone not controlled; not comparable with Android runs (different model).
