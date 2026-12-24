# A different device for the prompt and for writing

Built: `--prefill-backend` and `--decode-backend`, each `cpu|gpu|share|auto`; `hvx` is refused as unavailable.

**The state needs no transfer.** Only matmuls run on the GPU. KV cache, recurrent and conv state, position and sampling
stay in CPU memory, so nothing is copied or computed again at the switch. All nine pairs of CPU, half share and
GPU give the CPU's tokens and logits, also after a cancelled step (SIMULATED). On the phone the pairs below gave the
CPU's tokens (ANDROID HARDWARE VERIFIED).

## Does it pay?
| Model | Prompt | Writing | Source |
|---|---|---|---|
| Loyal, 12 layers, 60 % / 60 % | +74 % | +32 % | [session 11](GPU-SESSION-11.md) |
| Loyal, 12 layers, 60 % / 80 % (`auto`) | +74 % | **+52 %** | [session 12](GPU-SESSION-12.md) |
| Qwen3.5 0.8B `Q4_0`, 126 to 1008 tokens | no reliable gain | slower | [session 13](GPU-SESSION-13.md) |
| SmolLM2, TinyLlama `Q4_0`, short prompts | slower | slower | [session 10](GPU-SESSION-10.md) |

- **OpenUnifiedNPU's rule, GPU for the prompt and CPU for writing, does not carry over.** Its CPU prefill is slower
  than ours, so its GPU had less to beat ([audit](OUNPU-OPTIMIZATION-AUDIT.md)).
- **Crossover length:** none for `Q4_0` up to 1008 tokens. For Loyal only 65-token prompts (12 layers) and 10 tokens (full
  model) were timed, both faster with the GPU; a lower limit is NOT KNOWN.
- The brief's target, 20 % faster prompts with no loss in writing, is met by Loyal and not by the `Q4_0` models.
- Two different shares cost memory: the CPU keeps the rows between them. Full Loyal uses one share for both.
