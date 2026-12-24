# GPU loading and faults (stream A)

**HOST TESTED** on the simulated GPU and **CROSS-COMPILED**. The loader, its serial form and the normal path ran on
the phone in session 15 with no fault; no real fault has happened there, so the fault paths themselves are not hardware verified.

## The GPU's life
`gpu_offload::Life`, read by `gpu_mode::state()`:

| State | Meaning |
|---|---|
| `NotAsked` | the boot has no `bmllm.gpu=infer` |
| `Ready` | not started |
| `Running` | started, no model: a load failed, and can be tried again |
| `Loaded` | a model is on the GPU; steps may fail until a recovery |
| `Failed` | only a phone reset helps |

`gpu_mode::reason()` says why. `gpu_mode::recover()` and `gpu_mode::hung()` are the rest of the interface.

`Failed` is final after: a GPU start that began and did not finish, a submission whose completion was never seen,
or a device that could not be emptied. A GPU that is too warm to start is refused before anything is used, and stays `Ready`.

## Loading is a transaction
`gpu_offload::load_split` (`crates/gpu-offload/src/load.rs`) does every step that can fail with owned buffers: header,
CPU buffers, GPU backend, the pass over the file with its checksum, parse, model, and handing the matrices to the GPU.
On an error they are dropped. The device goes back to its `Gate` with an empty arena, and `gpu_mode` sets it to rest
speed. After all of it, `Parts::keep` hands over the memory with the backend; the header is parsed and the model built
once more from the same bytes.

## Giving the model up
`gpu_mode::unload()` frees the model and empties the GPU's memory; the state is then `Running`. The touch interface does
it when another model does not fit beside the one on the GPU, and not before: going back to that one is instant while it
is still there. It is refused while an `InUse` exists or after a hang. A GPU that cannot be emptied becomes `Failed`.
BARE-METAL HARDWARE VERIFIED, 2026-12-24, one run: Loyal, LFM3, Loyal; 667503440 bytes of heap free after the first load
of Loyal and 667359872 after the second, the same speed (2.48 and 2.50 tokens/s). HOST TESTED: four loads in a row on the
simulated GPU, the same logits, no heap kept.

The kernel uses the pipeline of `LOADING.md` (16 MiB of bytes, half as many words). `bmllm.load=serial` keeps the old
one-core loader. `MODEL_LOAD` prints `ms`, `load_ms` (the pass over the file alone), `read_ms` and `loader`.
`kernel/src/gpu_mode.rs` has `unsafe` only to give a model up again (P27-U1).

## Faults
A matmul returns nothing, so a fault is a sticky flag: `Backend::lost()`. Every wrapper must say it (no default).
After a split load the GPU's rows are nowhere else, so any GPU failure sets it.

Proved by these rules:
1. From that moment the backend submits nothing, and `cpu_rows` fills its output with NaN instead of reading lost rows.
2. Every forward of the engine asks `lost()` after it has run and before it returns: the Llama and Granite path (paged
   too), Qwen3.5, `verify_batch`, the `h_nextn` chunk and the MTP head. It returns `BACKEND_LOST`.
3. The session then gives **no logits** (`Session::logits()` is empty).
4. Llama: the position does not advance, so keys and values written by the failed step are overwritten before they are
   read. Qwen3.5: the recurrent state took the bad rows in, so the session is cleared. `Conversation` rolls the turn back
   or restores its checkpoint.
5. The flag is cleared only by `recover()`. It is tried by itself at the start of a prefill.

| Class | Causes | What happens |
|---|---|---|
| idle, rows intact | heat stop, unreadable sensor, refused speed vote, a refusal before a submission | recoverable once the GPU is below 60 C; no reload |
| hung | no completion within a second, a failed submit or fence read, a wrong fence word or end marker | the arena is never read, written or freed again; nothing is submitted; reset |

A wrong fence word or marker counts as hung: the completion of the kernels was not seen.

**Hung GPU.** The kernel prints the reason and arms `failsafe::reset_after_hang(15)`. The 100 Hz timer tick then resets
the phone after 15 s, or at once if a GPU sensor reads 65 C or cannot be read. `bmllm.failsafe=reset` is still
required and still the net for a panic. No other model is started in those 15 s: the GPU's page tables do not map the
heap, but that was not shown to hold for a hung GPU, so the run ends in the reset.

**Android.** With the rows still in the file (`restore`), the fallback to the CPU is as before and gives the same tokens.
If they cannot be read again, steps now fail instead of panicking. A backend with whole matrices is unchanged.

## Evidence (HOST TESTED)
`cargo test -p gpu-offload --test faults`, a small Llama and a small ternary Qwen3.5, split:
- A load failed at every file read, every heap piece, every GPU allocation, three bad sidecars, a warm GPU, a failing
  model, with both loaders. Each time: state `Running`, arena empty. With the serial and one-worker pipeline loads no
  heap stays held (but for the reason's text). Then a good load on the same GPU gives the CPU's logits.
- A fault at **every submission** of a generation (the prompt and two tokens): a heat stop and a timeout. Refused vote,
  unreadable sensor, missing fence and missing marker at the first, the last and every 17th. Every step that succeeds has
  the CPU's logits; the failed one gives `BACKEND_LOST` and no logits. Idle class: refused while hot, then the same
  session and a new one give the CPU's logits without a reload. Hung class: no later submission, arena unchanged (the
  simulator panics on any access).
- The chat's `Conversation`: a failed turn is dropped and answered again; for the Llama, with the CPU's tokens.
- The same through `Profile`.

## Not tested
- On a phone: a real timeout, a real heat stop, the timed reset, the TUI and console chat after a fault.
- A refused speed vote on the real GMU: whether the next vote is taken is unknown.
- A fault on worker threads while the GPU is busy does not arise in a split load (the CPU holds its own rows).
- `recover` of the real device (`platform/alioth/src/gpu/compute.rs`): no host fake for it.

## For the phone session
1. Full Loyal, pipeline: `verified=true`, the reference 64 tokens. Then `bmllm.load=serial`; compare `load_ms`.
2. A boot with a wrong `.sha256`, in the TUI: the load is refused with the reason, the GPU is at rest, choosing the model
   again reads it again (it does not say the GPU is used up).
3. Long chat until the GPU reaches 65 C, if it does: "GPU FAIL: heat limit", the reply stops, and after cooling the next
   message is answered with no load. A CPU model chosen meanwhile works.
4. A hung GPU cannot be provoked without a test build. If one is made: the message, then the reset after 15 s.
