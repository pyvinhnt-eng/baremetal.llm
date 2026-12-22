# Bare-metal chat over USB serial — 2026-12-16

`bmllm.mode=chat` with SmolLM2-135M-Instruct q4_0 (pure, from
`tools/models/fetch.sh`; sha256 `5ab8ee81…920e`), 8 workers, max CPU clocks.
Typed on the Mac with `tools/alioth-chat.py`; replies are streamed to the
serial port and to the phone screen (`you>` cyan, `bot>` green).

* `phone-greedy.log` (`bmllm.temp=0`): multi-turn memory works ("And of
  Germany?" -> Berlin after a France question); `/reset` clears it. One
  greedy reply looped until the 256-token cap (typical for a 135M model
  without sampling).
* `phone-temp0.2.log`: default sampling (temperature 0.2, top-k 40,
  top-p 0.9). The model invents a persona when asked who it is.
* `qemu-greedy.log`: the same scripted session in QEMU (an earlier,
  non-pure q4_0 conversion of the same checkpoint).

Speed per turn (phone): prefill 90-118 tok/s and decode 43-48 tok/s for
the first turn, falling with conversation length: decode ~24 tok/s at ~190
tokens of context, ~18 tok/s at ~365. On the Mac the same context costs
only ~30% (309 -> 218 tok/s at 340 tokens), so the attention path on the
phone is the suspect (open item).
