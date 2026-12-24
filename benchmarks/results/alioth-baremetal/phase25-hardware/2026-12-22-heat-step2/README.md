# Tuned thermal brake on the phone (Phase 25B step 2)

HARDWARE VERIFIED, **one run**, POCO F3, 2026-12-22, kernel a966e22, Qwen3.5 0.8B Q4_K_M,
`bmllm.cpufreq=10 bmllm.memclk=2092 bmllm.governor=on`, "Explain how a heat pipe works.", greedy, 256 tokens.

| | Step 1 (same day) | Step 2 | Simulated |
|---|---:|---:|---:|
| Decode tok/s | 14.63 | **22.54** | 23.3 (cold turn) |
| Prefill tok/s (20 tokens) | 55 | 102.09 | |
| Peak | 50.4 C | 53.5 C | 56.1 C |
| Brakes | 1 | 2 | |
| End | all 256 tokens | all 256 tokens | |

The goal of 25 tok/s is not met. No stop limit was reached. Not tested on the phone: `bmllm.brake=on`
alone, warm starts, repeated turns, long runs and larger models.
The second brake engaged at 52.7 C while row 6 was held, so a long run may keep braking at this load.
