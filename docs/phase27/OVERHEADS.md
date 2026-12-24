# The work around the GPU's work (stream F)

Loyal, bare metal, share 80 (`evidence-s14/2-80p.txt`, a profiled run): decode 431 ms a token, goal 333; prefill
157 ms, goal 125. The gains were **ESTIMATES**; session 15 measured
them (`SESSION-15.md`, profiled run, BARE-METAL HARDWARE VERIFIED): reading the outputs 20 to 9 ms a decoded token, delta net, SiLU and
conv 38 to 14.5 ms, heat readings unchanged at 16 ms.

| Change | Phone now, ms a token (decode / prefill) | ESTIMATE after |
|---|---|---|
| Reading the GPU's outputs | 20 / 20 | 5 to 10 / 5 to 10 |
| Delta net, SiLU, conv on the workers | 38 / (already pooled) | 12 to 18 |
| Heat readings | 16 / 0.5 | 12 to 16 |

Together: decode about 385 to 405, prefill about 142 to 147. **This does not reach either goal by itself.**

## 1. Reading the outputs

**Cause.** The arena is non-cacheable, so each load is its own trip to memory. `Device::read` used `memcpy`, which
loads 8 bytes at a time: 3.26 GB of prefill outputs in 5.33 s, 0.6 GB/s.

**Change.** `copy_uncached` (`platform/alioth/src/gpu/compute.rs`): 128 bytes a turn in four `ldp` pairs, after
word loads up to a 16-byte boundary. It relies on `SCTLR_EL1.A` being clear for the stores (`mmu.rs` clears it).

**HOST TESTED:** every start and destination offset and many lengths copy exactly the words asked for.
**CROSS-COMPILED** (`alioth-gpu-infer`). Speed cannot be measured on the Mac, which has no such mapping.

**Not done.**
- *Cacheable mapping.* The arena is mapped non-cacheable; a second, cacheable view of the same pages is a mismatched
  alias. Making it safe needs a proof about dirty and speculatively fetched lines over all of the arena's life, or
  taking the output pages out of the non-cacheable mapping. Neither was done. Look again only if the wide loads are not
  enough.
- *Several workers.* The device has no pool. It would help if the phone's rate stays low.

## 2. Decode steps on one core

**Cause.** `delta_net_step`, `conv_silu` and `silu_mul` were split over the workers only when more than one token was
computed. Decode computes one.

**Change.** One token is split too: the delta net by head, conv by channel, SiLU in pieces that are multiples of 4
long (the same value lands in the same vector lane or tail). A pool with a work threshold (hosted, Android) keeps
small ones inline, so there only Loyal's delta net changes. The bare-metal pool has no threshold.

**HOST TESTED:** 1 against 2, 3 and 4 workers gives the same logit bits over 5 decoded tokens (scalar backend).
Truncated Loyal (4 layers) on this Mac gave the same tokens in all 14 timed runs.

**HOST MEASURED**, truncated Loyal, ms a token, old and new alternating. The Mac was busy with other agents (load 13 to
22), so take single figures as rough.

| Operation | Old | New |
|---|---|---|
| delta net (4 pairs) | 1.04 to 1.10 | 0.35 to 0.41 (one more run of the new binary gave 0.76) |
| SiLU, pool forced on (3 pairs) | 0.17 to 0.18 | 0.09 to 0.11 |
| conv, pool forced on (3 pairs) | 0.14 to 0.15 | 0.08 to 0.10 |

"Pool forced on" is a temporary build with the hosted threshold at 1, as bare metal behaves. Whole-token speed on the
Mac did not change outside the noise: the output head is most of a token there.

**ESTIMATE** for the phone: delta net 27 to 8 to 14 ms (it moves about 3 MB of state a layer, so memory may limit it
before the cores do), SiLU 6 to 2, conv 5 to 2. More cores working means more heat.

**Attention (12 ms)** is already split over the workers, by head. Not changed.

## 3. Heat readings

**What the code says.** Above 55 C the sensors are read after every submission, about 400 a decoded token; the phone
was there. A reading was 8 device register reads, plus re-reads while a sensor has no sample. 16 ms / 400 is 40 us a
reading in decode but about 17 us in prefill, and single layers differ from 6 to 117 us. The code does not say why.

**Change.** The two version registers are read once a boot, not every time: 6 reads instead of 8. The limits (60 C
start, 65 C stop), the enable, ready and valid checks, fail-closed and the number of readings are unchanged.

**Counters.** `BMLLM: GPU_SENSOR calls= ns= max_ns= rereads=` after `GPU_STATS`, over the whole boot (it includes the
failsafe's readings from the timer interrupt).

**ESTIMATE:** up to a quarter of 16 ms, possibly nothing.

**CROSS-COMPILED** only; the register reads cannot run on the host.

## 4. "Outside the backend" (22 / 15.5 ms)

Not changed. On this Mac without a GPU it is 0.37 ms a token for 4 layers, and a sample shows no large engine loop
beside the matrix kernels. On the phone two likely parts, neither measured:
- the profiler itself: about 10,000 timed calls a token on bare metal, partly counted here;
- loops the engine runs on one core (gated SiLU, sigmoid, rotations, copies). Gated SiLU is about 1 ms by arithmetic.

A run without `bmllm.profile=1` shows what the profile costs.

## 5. Submissions

400 a token: command building 2 ms, and the calling thread's submit part 4.8 ms, about 12 us each. The fence seen late
matters only when the CPU is waiting; decode's GPU is idle 2.9 ms a token in all. `membench`'s 14 us between busy time
and seen completion includes starting the work, not only noticing its end. **Nothing built:** the most that could be
won is a few ms of 431, and fewer submissions would mean changing how the CPU's and GPU's rows overlap.

## Phone session

Same image options and prompt as `evidence-s14/2-80p.txt`, phone cool, `bmllm.gpu=infer bmllm.gpu_share=80
bmllm.gpu_level=7 bmllm.gpu_arena_mb=5100 bmllm.failsafe=reset` and the deadline and watchdog arguments.

1. With `bmllm.profile=1`, `bmllm.tokens=64`: the tokens must equal the earlier run's.
2. `GPU_STATS`: `bytes_down / times.read` is the read rate (was 0.61 GB/s); `times.heat` against `submissions`.
3. `GPU_SENSOR`: `ns / calls`, `max_ns`, `rereads / calls`. Many re-reads mean the sensor's update is the cost; few
   and a high average mean the register reads are slow.
4. `tools/phase27/profile-summary.py`: `delta_net_step`, `silu_mul`, `conv_silu`, and `GPU_END gpu_mc`.
5. One run without `bmllm.profile=1`: decode and prefill ms a token, to compare with 431 and 157.
