# Phase 23.1 host A/B: start commit vs release candidate

HOST TESTED only (Apple-silicon Mac, `bmllm bench`, evidence
`host-development`). Not a phone result. Purpose: check that Phase 23.1
changed no performance (compute optimisations were frozen).

- A = `5420bc6` (Phase 23 head, start of Phase 23.1)
- B = `a3ba2a1` (release candidate code; later commits change docs only)
- Prompt 128 tokens, 64 generated, context 1024, 4 workers, greedy,
  warmup 1, NEON + dot product + FP16 backend.

| Run | Model | Reps per invocation | Prefill A → B | Decode A → B |
|---|---|---:|---|---|
| `smollm2-135m-instruct-q8_0/` (final) | SmolLM2 135M Instruct Q8_0 | 5, 4 alternating pairs, B first | 2389 → 2368 tok/s (−0.9%) | 417 → 419 tok/s (+0.6%) |
| `qwen3.5-0.8b-q4_k_m/` (final) | Qwen3.5 0.8B Q4_K_M | 5, 4 pairs, B first | 391.7 → 410.1 tok/s (+4.7%) | 101.6 → 101.7 tok/s (+0.2%) |

Generated tokens are identical across every A and B record of each model.
All differences are inside the run-to-run spread; no regression.

## Superseded runs (kept for the record)

- `loaded-3rep/`: first attempt, 3 reps, while fuzzers and review builds were
  running (load average about 8 on 10 cores). Showed −1% to −14%; not usable.
- `quiet-3rep/`: quiet machine, 3 reps, A first. Showed SmolLM2 prefill −25%.
  Per-rep data show why: within one invocation, prefill speed ramps by rep
  position (about 1880, 1830, then 2400–2650 tok/s) for both builds, and with
  3 reps the median fell on the ramp differently. The 5-rep reversed-order runs
  above remove the artifact.
