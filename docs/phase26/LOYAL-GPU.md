# Full Loyal on the CPU and GPU without Android

2026-12-23, POCO F3, commit "full Loyal split between CPU and GPU without Android". All 64 layers of
`loyal-6gb.gguf`, prompt "fox" (10 tokens), greedy, context 512, 80 % of the rows of each ternary matrix
on the GPU at 670 MHz, CPU governor on, memory at 2092 MHz.

| | CPU only | CPU + GPU | |
|---|---|---|---|
| prefill, tok/s | 3.54 | 5.41 | +53 % |
| decode, 64 tokens, tok/s | 1.03 | **2.36** | 2.3 times |
| decode, 384 tokens (174 s), tok/s | not run | **2.20** | |
| load, s | 81 | 63 (203 at first, see Loading) | |

- One run each. The 64 tokens are the same in both; the 384-token run starts with the same 64. No CPU
  reference exists for its other tokens. The output repeats the prompt, so it says nothing about quality.
- In the long run the speed per 32 tokens went from 2.37 to 2.09 and stayed there for the last 64. The GPU
  levelled off at 58.5 C and the CPU peaked at 63.6 C; no stop. Heat and the growing context
  were not separated.
- Memory: 5.17 GB of weights on the GPU, 2.05 GB in the heap; 436 MB of heap was left at the end.
- SmolLM2 135M `Q8_0` (`bmllm.gpu_all=1`) gives the same 16 tokens as the CPU build on the Mac.

Logs: `evidence-gpu-start/loyal-*.txt`.

## How it works
The boot sets `bmllm.gpu_arena_mb` aside, mapped non-cacheable for the CPU and with 2 MiB blocks for the GPU.
`bmllm.mode=gpuinfer` (`kernel/src/gpu_mode.rs`) starts the GPU, reads the file once through `split-load`, checks
its SHA-256 sidecar, and runs `gpu-offload` over the CPU backend. After a GPU fault the run stops: the GPU's rows
have no copy in RAM.

## Run it
Kernel features `alioth-gpu-infer` and `alioth-gpu-start-fw` with `BMLLM_GPU_FW`; the image contains the
phone's firmware and must not be published. Arguments besides the usual ones:
`bmllm.gpu=infer bmllm.gpu_level=7 bmllm.gpu_arena_mb=5100 bmllm.mode=gpuinfer bmllm.smp=on bmllm.governor=on
bmllm.cpufreq=10 bmllm.memclk=2092 bmllm.models=dsu bmllm.model=models/loyal-6gb.gguf`, optionally
`bmllm.gpu_share=80 bmllm.tokens=64`. Each boot needs the owner's approval.

## Chat
Same day, later build. Both use the same loaded model and backend (`gpu_mode::load`).

- Context 2048 on both, the console's default; on the touch interface replies are up to 256 tokens. The
  session then takes 433 MB of the 720 MB left after loading. A console conversation of 891 tokens
  (`chat-2048.txt`) recalled a fact from its first message; decode fell from 2.40 to 2.05 tok/s by token 863, and
  the CPU reached 63.2 C. A context filled to 2048 was not tried.
- A tap during a reply is drawn before the next token is computed (`touch-redraw.txt`): 17 ms on average and
  24 ms at most from the input being read to the redraw, against 335 and 484 ms when a whole engine step came
  between. The input is still read only between steps, so a tap also waits for the token in progress (about
  0.45 s, 0.61 s at most in this run; up to 2 s while a prompt is read).
- Console: `bmllm.mode=gpuchat`; the first test was at `bmllm.ctx=512`. Two turns of a conversation: 2.22 and 2.07 tok/s, prompts at 5.5 to 5.8 (`chat.txt`).
- Touch interface: `bmllm.mode=tui bmllm.touch=on` with `bmllm.gpu=infer`: the model of `bmllm.model=` runs split, others
  on the CPU in what heap is left. Choosing it again later does not load it again. One turn: 2.00 tok/s over
  9 tokens (`touch.txt`). Its own benchmark and model switching were not tried with the GPU.
- After a reply the console chat takes the next message at once if the CPU is below 50 C (owner's decision);
  otherwise it refuses until it is, or until 60 s have passed and it is at most 55 C. After an emergency stop the
  60 s always count, as they do between measurements.
- The GPU drops to 305 MHz between replies, and to a middle speed from 62 C until 58 C; `gpu_runner` still stops it
  at 65 C. The step at 62 C is HOST TESTED only: no run got that hot.

## Loading
From 203 to 63 s, of which 35 s is reading: the checksum uses the CPU's SHA-256 instructions (also for CPU-only
loads), and `t2` conversion works on 16 weights at a time (100 to 1193 MB/s on the Mac). Still one core.

## Open
- Other shares and prompts not measured; a real GPU fault was not provoked.
