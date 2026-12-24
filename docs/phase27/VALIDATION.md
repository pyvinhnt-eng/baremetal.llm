# Phase 27 B: validation of the native interface

This covers the code after the merge of `p27-combined`, before a phone ran it. The phone ran steps 1 to 3 and 5 to 9 of the
list below, with taps sent over USB: `SESSION-15.md`. Hand touches (step 4), `cancel` during a benchmark (step 8) and
a heat stop (step 10) are pending.

## Defects fixed
| Defect | Fix |
|---|---|
| Console chat: a prompt that did not fit could print `CHAT recovered` only, and a full context said "conversation reset" when nothing was reset | says the context is full, with the position, and that `/reset` starts again |
| Console chat: a failure to begin a turn printed `prefill None` | the real error is printed |
| Touch: a prompt refused for a full context said only `error:` | adds that `/new` starts a new chat |
| Benchmark: named its backend by the live name, which changes if the GPU turns itself off, so it would refuse to start | names kept from when it was built |
| The backend shown stayed `a650-kgsl+cpu` after the GPU turned itself off | shows the backend computing now |
| Benchmark: no contiguous-memory check for its own session | checked; refusal says to lower the context |
| Selecting the GPU model again recorded a load time near 0 in benchmark records | the first load's time is kept |
| After a GPU fault the touch reply did not say the GPU was the cause | a warning line in the chat and `BMLLM: TUI GPU fault hung=... why=...` on the console (cross-compiled only) |

## Results
| Case | Result | Where |
|---|---|---|
| context 2048 filled, engine | clear error, again on retry, no panic, reset works | HOST TESTED, `engine_v2.rs` |
| context 2048 filled, touch app over the real engine | message, `/new`, next prompt works | HOST TESTED, `engine_v2.rs` |
| context 2048 filled, console chat | said full at 1950/2048 with a 121-token message not sent; `/reset`, then a normal turn | EMULATED, SmolLM2 135M, 8-token replies, merged code |
| cancel during the prompt | next prompt gives a fresh session's tokens | HOST TESTED; Qwen3.5 rollback by the existing test |
| cancel before the first token and during decode, then new conversation | fresh session's tokens | HOST TESTED |
| Stop during a reply, then a new prompt | works | EMULATED, `qemu-tui-midstep.sh` |
| model selection, persisted and restored | pass | EMULATED, `qemu-tui-persist.sh` |
| repeated load and drop of a model | pass (stories260K, SmolLM2 instruct, Qwen3.5) | EMULATED, `qemu-disk-lifecycle.sh` |
| GPU submission refused during a reply | step fails, no token from missing rows, same engine then gives the CPU's tokens | HOST TESTED, simulated GPU, `gpu_sim.rs` |
| backend lost in the prompt or a later token | turn dropped, next prompt as a fresh session | HOST TESTED, `engine_v2.rs` |
| touch benchmark over the split model | runs on the GPU backend; the record names `a650-kgsl+cpu` | HOST TESTED, simulated GPU, `gpu_sim.rs` |
| failed load, then another model | covered by existing app tests | HOST TESTED |

QEMU touch mode was not filled to 2048: the host test covers it with a tiny model.

`tools/verify-public.sh` on the merged code: guards, formatting, clippy, workspace and platform tests, `no_std`, both
kernel builds, QEMU smoke and three lifecycles, security scan and unsafe inventory all pass.

## The touch benchmark with the GPU model selected
The first point is host tested. The rest is from the code (`engine_and_bench`, `select_gpu`):
- It runs the loaded split model through the same `GpuBackend`: CPU and GPU together. The record's backend is
  `a650-kgsl+cpu`, or the CPU backend's name if the GPU was turned off.
- It allocates a second session of the context on Config. At 2048 that is about 433 MB beside the chat's 433 MB, of
  some 710 MB left after loading (figures from `LOYAL-GPU.md`). Expect the refusal; set the context to 512 first.
- Not checked: what `weight_bytes` in the record counts for a split model.

`gpu_sim.rs` runs the real engine and benchmark runner over `GpuBackend` with the simulated device and a tiny Llama.
It does not run the kernel glue (`select_gpu`, the fault line, the hung-GPU refusal). QEMU has no GPU.

With the merged code, a model asked for on the GPU is never opened on the CPU: a failed load answers with its reason.

## Only the phone can show
Boot the touch interface as in `LOYAL-GPU.md`. Send one console line at a time; during a reply leave 2 s between
lines. Take rectangles from `status` (`BMLLM: TUI HIT name x y w h`) and tap their centre.

1. `status`: `backend=a650-kgsl+cpu` in the LATENCY line.
2. `tap` on `nav_chat`; `key tell me a long story`; `enter`.
3. During the prompt and again during the reply: four `tap` lines on the conversation. Each must show an outline at
   once.
4. Touch the screen by hand several times during a reply, then `tap` on `chat_stop`: the reply ends within a layer.
5. Read the `LATENCY reason=generation_end` line. Targets: `sample_to_draw_us.p95` (hand touches) under 100000;
   `read_gap_us.max` shows the longest blind part.
6. `key hi`; `enter`: a normal reply.
7. Repeat 2 and 5 with `bmllm.midstep=off` and the same prompt: compare decode tok/s with the on run, with no taps
   in either.
8. `tap` on `nav_benchmark`, start it at context 2048: expect the memory refusal. Lower the context on Config, start
   again, send `cancel` during it: it ends inside the step.
9. Select another model, then the GPU model again: no second load, context 2048 if the boot started with it.
10. If the GPU stops for heat during a reply: the chat shows "reply stopped by a GPU fault", `tap` still answers, and
    after cooling the next message is answered with no load.

## Left for others
- The layer hook is the only safe point; finer ones need `inference-core` or `gpu-offload`.
