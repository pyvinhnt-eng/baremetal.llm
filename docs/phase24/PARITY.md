# Loyal 6GB parity with the patched llama.cpp

Evidence: HOST TESTED on an Apple M5 (macOS), CPU only, F32 KV cache, greedy.
Prompt: `reference/raw-prompt.txt` (9 tokens). Pins are in `CONTRACT.md`.

| Check | Result |
|---|---|
| Next token, fed the reference's tokens | 31 of 32 steps agree |
| The one difference | step 6, reference margin 0.007 between its top two tokens; ours is its runner-up |
| Hidden-state difference, per layer | relative RMS 1.2e-6 at the first norm, about 1e-2 from layer 25 on |
| Logit difference | relative RMS 0.8e-2 to 2.5e-2 |

## Is 1e-2 a bug or rounding?

Activations are rounded to 8 bits before every matmul. A difference in the last
float bit can flip a rounding decision, and 64 layers amplify it until it
reaches the size of the rounding noise itself.

Control: the reference compared with itself, the only change being its flash
attention kernel (same maths, `ORACLE_FLASH=1`). Layers 0-2 are identical and
attention starts at layer 3. From there the reference drifts from itself by
the same amount (relative RMS 1.1e-2 to 1.3e-2 in late layers, 1.0e-2 to 1.7e-2 in
logits). It also flips at step 6 and then produces the same tokens as this
engine: `36023 69532 17898 284 318 16` (`reference/raw-flash-tokens.txt`).

So greedy agreement is required only where the reference margin is larger than
this drift. The largest logit difference between the two reference runs was 0.28
over the seven steps measured.
