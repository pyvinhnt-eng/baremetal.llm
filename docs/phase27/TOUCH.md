# Phase 27 B: input while a token is computed

On the phone (**BARE-METAL HARDWARE VERIFIED**, `SESSION-15.md`): read gap 13 / 28 / 87 ms (p50 / p95 / max) against
470 / 570 / 1851 ms with it off, the same decode speed, Stop within 0.24 s. Touches by hand are pending.

## Problem
The loop read input only between engine steps: 0.45 s a token with full Loyal, up to 2 s while a prompt is read.

## What changed
- The engine already calls a hook between layers (64 in full Loyal). The kernel's hook now gives input a short turn
  there, at most once in 10 ms (`crates/tui/src/midstep.rs`, `kernel/src/tui_mode.rs`).
- A turn reads what is new and draws a small outline where a finger came down. The event stays queued and is
  dispatched after the step as before. The app, engine and model are not entered.
- A tap on Stop, or the console line `cancel`, takes effect at that layer. A token being computed is finished and
  not shown, as before.
- A tap read between steps during a reply gets the same outline.
- The outline is drawn over the picture, its pixels saved and put back. Only its square is presented. It stays
  200 ms.
- `bmllm.midstep=off` turns all of this off.
- The benchmark now asks between layers too, so `cancel` ends it inside a step.
- A step the GPU fails (`BACKEND_LOST`) ends the reply with a warning line. The loop and input go on. A turn
  between layers reads no logits, so it needs nothing for this.

## Constraints
- Sources: touch events come from the ring the 100 Hz timer tick fills, so the hook makes no bus transfer. The
  controller is on SPI, not I2C. The tick, and with it the watchdog, failsafe and clock work, is unchanged. The
  thermal check still runs first in the hook.
- Console: the hook reads at most one line, at most 256 bytes a turn, and acts only on `tap X Y` and `cancel`.
  The line is handled normally after the step.
- No allocation in a turn: marks, the held queue and the line buffer are allocated beforehand. Checked by reading
  the code, not with an allocator counter.
- Locks: only the USB driver's, for one byte at a time. The engine holds none of it.

## Measurement
Console, at the end of each reply or benchmark and on `status`:

    BMLLM: TUI LATENCY reason=generation_end {"midstep":true,"read_to_draw_us":{"n":,"p50":,"p95":,"max":},
    "sample_to_draw_us":{...},"read_gap_us":{...},"polls":,"poll_us_total":,"poll_us_max":}

(one line on the console). `status` puts `backend=NAME` before the JSON.
- `read_to_draw_us`: from the main core reading an event to its feedback on the screen.
- `sample_to_draw_us`: touch only, from the tick that read the controller.
- `read_gap_us`: time between two reads while something is computed.
- The finger-to-read part is **not measured**. It is bounded by the gap plus the tick's 10 ms for touch.
- The cost to decode is `poll_us_total`; compare decode speed with `bmllm.midstep=off`.

## Evidence
EMULATED (QEMU TCG, SmolLM2 135M Q4_0, `tools/qemu-tui-midstep.sh`; the times say nothing about the phone):

| | midstep on | midstep off |
|---|---|---|
| read gap p50 / p95 / max | 10.8 / 39 / 43 ms | 136 / 150 / 167 ms |
| read to draw p95 (n) | 2.7 ms (10) | 92 ms (1) |
| turns / total time | 280 / 0.5 ms | 0 |

These are from the merged code. With polling off a tap is read only after the step, so the gap shows the wait.

HOST TESTED: percentiles, outline restore, interval and counters, the early console line, cancel from inside a
benchmark step.

## What was expected on the phone (estimate made before session 15)
About 7 ms a layer while decoding (0.45 s over 64 layers), so a turn about every 14 ms. About 31 ms a layer for a
32-token prompt step (2 s over 64). The parts with no turn are the output head with sampling, and the redraw
between steps. p95 from touch to outline should be under 100 ms; the phone has to show it.

## Not done
- No turn inside a layer, so none during one GPU wait. That needs hooks in `inference-core` or `gpu-offload`.
- A held tap has only the outline until the step ends; scrolling does not move during a step.
- Model selection and loading block input as before.
