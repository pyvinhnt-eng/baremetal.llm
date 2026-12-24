# Thermal brake, first phone comparison (2026-12-22)

HARDWARE VERIFIED, one run each, owner approved, RAM-only boot. POCO F3, kernel
`7fd2a01`, Qwen3.5-0.8B Q4_K_M, `cpufreq=10 memclk=2092`, first chat turn
("Explain how a heat pipe works."), hottest CPU sensor 39 C at handoff in both.

| | `bmllm.governor=on` | off |
|---|---|---|
| End of reply | 256-token limit | `RapidRise` stop after 27 tokens |
| Decode | 14.63 tok/s | 32.35 tok/s |
| Prefill (20 tokens) | 55.13 tok/s | 102.13 tok/s |
| Highest reading | 50.4 C | 57.0 C |
| Brakes | 1 (engaged 48.8, clocks confirmed 288/710/844 MHz at 46.9, recovering 45.7 C) | n/a |

The brake works and the clocks read back low. The reply is less than half as fast
as the stopped run: the governor held rows 0 to 2 with about 20 C left before
the 70 C stop. Tuning is open.
