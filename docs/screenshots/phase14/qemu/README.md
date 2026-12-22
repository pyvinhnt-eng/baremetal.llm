# Phase 14 TUI screenshots — Emulated QEMU (real inference, not synthetic)

**Evidence level: Emulated (QEMU virt, TCG).** These PNGs are genuine
screendumps of the bare-metal kernel running `bmllm.mode=tui` under
`qemu-system-aarch64` 11.1.4 (`-M virt,gic-version=3 -cpu cortex-a76 -smp 4
-m 2G -device ramfb`, virtio-keyboard + virtio-tablet). The model is the real
`stories15M-q4_0.gguf` embedded with `--features embed-model`; the Chat turns,
streaming output, System telemetry, benchmark run and Config reconfiguration
are real execution through `CoreEngine`, `RealBenchRunner` and
`Engine::reconfigure`. They are not synthetic fixtures, not mockups and not
physical-device evidence.

## Exact command

From the repository root (models are the shared git-ignored checkouts):

```sh
BMLLM_MODEL_PATH=models/stories15M-q4_0.gguf tools/qemu-tui-scenario.sh
```

The script builds the embedded-model kernel (`kernel/mkimage.sh --features
embed-model`), runs the same scripted scenario twice — landscape `1024x768`
(default) and portrait `768x1024` via the kernel boot argument
`bmllm.fb=768x1024` — driving the UI with QMP `input-send-event` tablet taps and
capturing `screendump` PPMs converted losslessly to PNG with
`tools/ppm2png.py`. QEMU ramfb accepts the portrait 768x1024 guest config; it is
a framebuffer-resolution test, not a claim of physical display rotation.
The scenario stops on failure and asserts: the multi-turn context grows
(21 → 40 tokens at both resolutions), the benchmark reaches `finished`, the
Config temperature/max-token changes are accepted and the context 128 → 256
change is rejected (previous config kept).

Raw parsed data is in `benchmarks/results/phase14-ui/qemu-tui-{1024x768,
768x1024}.json`, with the full serial logs beside them.

## Screens (both resolutions)

Each resolution has the same 12 captures, prefixed `1024x768-` or `768x1024-`:

| File suffix | What it shows |
|---|---|
| `chat-boot.png` | Booted to Chat via the persistent bottom navigation (real UI, virtual keyboard visible). |
| `keyboard-shift-active.png` | Keyboard interaction with Shift visibly pressed/active (inverted + thick outline, uppercase key labels). |
| `chat-streaming.png` | Real streamed assistant output mid-generation, with the streaming cursor and live metrics. |
| `chat-first-turn-complete.png` | First turn completed (`[end: limit 16]` after the Config max-token change). |
| `chat-multi-turn.png` | Two-turn conversation; context grows from 21 to 40 tokens in the header. |
| `system-live-telemetry.png` | System overview captured while a third generation is active (live tiles/telemetry). |
| `system-after-generation.png` | System after generation: measured metrics, sparkline history (decode tok/s value/curve), memory/topology/worker sections below the scroll. |
| `chat-cancelled.png` | Cancellation via the composer Stop button; label reflects `Engine::last_cancel_outcome()` (`[cancelled — kept N tokens]` for a committed partial turn, or greyed/struck prompt + `[cancelled during prompt — not sent]` for rollback). |
| `benchmark-progress.png` | Real benchmark run in progress (`status: running … rep 1/4 init`) using `RealBenchRunner`. |
| `benchmark-results.png` | Result screen after tapping View Results (Emulated evidence, prefilled/measured prefill, TTFT, decode/ITL summary). |
| `config-reconfigured.png` | Config after real `Engine::reconfigure` calls (max new tokens 16, temperature 0.05) showing active config and `engine config applied`. |
| `config-rejected.png` | Context 256 rejected against the model limit with the previous config kept and error message. |

## Notes and limits

* Emulated TCG timings are functional evidence only; never a hardware
  performance claim. The QEMU responsiveness numbers are in `benchmarks/results/phase14-ui/`.
* The benchmark result is from the real runner (`crates/tui/src/bench.rs`);
  its `evidence` field is `Emulated`. Serial export framing is covered by
  existing tests/tools; these captures show the in-UI result screen.
* Portrait uses `bmllm.fb=768x1024`; the default remains 1024x768.
