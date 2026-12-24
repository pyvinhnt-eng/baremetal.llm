# Reference execution on the phone (26D)

`tools/kgsl-run` runs the compiled kernels on the A650 through Android's KGSL
driver. Sessions 1 to 3 ran on the phone on 2026-12-23
([`GPU-SESSION-1.md`](GPU-SESSION-1.md), [`GPU-SESSION-2.md`](GPU-SESSION-2.md),
[`GPU-SESSION-3.md`](GPU-SESSION-3.md)). **The session 4 build (`dp2acc` kernels
with mixed source parity, the extended marker probe, `bench --max-clock`) has
not**: it is HOST TESTED against a simulated device (`src/sim.rs`) and an
interpreter of the probe source, and CROSS-COMPILED only. Device use needs the
owner's approval.

Session 4 asks whether the `dp2acc` kernels are now exact, whether the parity
rule holds for every combination of parities
([`DP2ACC-STUDY.md`](DP2ACC-STUDY.md)), and how fast the kernels are with and
without the highest GPU power level. A pass validates the shaders, the package
metadata and the dispatch packets. It does **not** validate any bare-metal
bring-up step: KGSL does power, firmware, ZAP and ring setup.

## Commands (session 4)

Build on the Mac from a clean commit (the tool records it, with `-dirty` if the
tree has changes). The remap options keep host paths out of the binary.

```sh
NDK=$HOME/Library/Android/sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/darwin-x86_64/bin
cd tools/kgsl-run
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$NDK/aarch64-linux-android30-clang
RUSTFLAGS="-C target-feature=+crt-static --remap-path-prefix=$(git rev-parse --show-toplevel)=. --remap-path-prefix=$HOME=~" \
    cargo build -j4 --release --target aarch64-linux-android
```

On the phone, with the screen on and the phone cool, from `tools/kgsl-run`. Each
of `suite`, `bench` and `bench --max-clock` is expected to take under a minute
and `probe` a few seconds (estimates, not measured):

```sh
adb push target/aarch64-linux-android/release/kgsl-run /data/local/tmp/
adb shell chmod 755 /data/local/tmp/kgsl-run
adb shell 'cd /data/local/tmp && ./kgsl-run suite --out suite.json' | tee kgsl-suite.txt
adb shell 'cd /data/local/tmp && ./kgsl-run probe --out probe.json' | tee kgsl-probe.txt
adb shell 'cd /data/local/tmp && ./kgsl-run bench --out bench.json' | tee kgsl-bench.txt
adb shell 'cd /data/local/tmp && ./kgsl-run bench --max-clock --out bench-max.json' | tee kgsl-bench-max.txt
for f in suite probe bench bench-max; do adb pull /data/local/tmp/$f.json; done
```

Stop the session if `suite` fails, and after a timeout, a GPU fault or guard
damage. Let the phone cool between the two benches if the GPU is near 60 C (the
tool refuses to start there). If `/dev/kgsl-3d0` or the thermal zones give
"Permission denied" for the shell user, run the same commands as `su -c '...'`.
`--max-clock` is meant to work without it.

If `probe` reports `probe_regs_mov` `WRONG`, on the Mac from the repository root:

```sh
python3 -B tools/adreno-compiler/side/gen_probe_regs.py --explain tools/kgsl-run/probe.json
```

It lists each case whose words the rule did not predict, with the register or
half register the accumulator held.

Remove everything afterwards:

```sh
adb shell rm -f /data/local/tmp/kgsl-run /data/local/tmp/suite.json /data/local/tmp/probe.json \
    /data/local/tmp/bench.json /data/local/tmp/bench-max.json
```

The tool writes only its JSON files, writes no setting and installs nothing.
GPU buffers, the context and its power request are released when the process
exits. If `su` was used, the files are root's and need `su -c rm`.

### `--max-clock`

`bench --max-clock` sends `IOCTL_KGSL_SETPROPERTY` with
`KGSL_PROP_PWR_CONSTRAINT` (type power level, level "max") for the tool's own
context, and type "none" when the run ends, passed or not. 60 C and 65 C limits
are unchanged. If the request fails, nothing is run (exit 2). The numbers and
layouts are from `msm_kgsl.h` (copy in Mesa 26.3.3). The header does **not** say
that the property takes `kgsl_device_constraint` (read from the names), that
the context must be created with `KGSL_CONTEXT_PWR_CONSTRAINT` (set since the
phone ignored the request without it), or that closing the context drops the request (expected of the driver).
**Whether it raises the clock is unknown**: `warmup_series` and `gpu_hz_*` of the
two benches show it. A request that the driver accepts and ignores looks like a
run without the option.

## What it does

`suite`: `memwrite`, then noop, add_i32, add_f32, mul_f32, dot_f32, gemv_f32,
gemm_f32, then 20 rows of integer dot and `Q4_0`, `Q8_0`, `TQ1_0` matrix
kernels (`GPU-KERNELS.md`): all plain integer ones first, then the `dp2acc`
dots, the other `dp2acc` rows, and the wrap-around
cases. Vector sizes 1, 63, 64, 65, 4099; matrix shapes up to 300x257 and a
1x1x4099 GEMM. Each size runs with finite data and with edge data (signed
zeros, denormals, infinities, quiet and signalling NaNs, 1e38, 1e-38). Outputs
and inputs have 64 guard words. It stops at the first failure.

Every output word is compared bit for bit with a CPU reference that keeps the
shader's order (pairwise tree for dot, index order from +0 for the matmuls, each
product and sum rounded):

| Class | Meaning | Stops |
|---|---|---|
| `exact` | same bits | no |
| `nan_bits` | both NaN, different bits | no |
| `denormal` | equals a model that flushes denormal inputs or results to zero, but not IEEE | no |
| `wrong` | anything else | yes |

`passed` means no `wrong` word and no damaged guard. `bit_exact` also requires
no `nan_bits` or `denormal` word. There is no tolerance.

`probe`: `memwrite`, the marker probe `probe_regs_mov` (`PROBES` in
`table.rs`; its expected words are what the parity rule predicts, so `right`
confirms the rule), then every `_dp2` row of the suite, on their suite cases.
**Wrong words do not stop it.**
Guard or input damage, a submission error or timeout, or heat stop it at once.
The JSON holds every output word, got and expected, and each row's verdict
(`right`, `WRONG`, `STOPPED`). The last line lists the wrong rows. Exit code 1
if any word was wrong.

`bench [--max-clock]` (under a minute, one submission in flight):

- noop, 100 times: cost of submit plus wait;
- dot_f32 on 8 to 64 MiB of input (read-heavy);
- gemv_f32 with 4096 columns, 8 to 64 MiB of matrix;
- gemm_f32 from 128 to at most 1024 square;
- the quantized matrix kernels on the bench cases of their vector files. No new
  work is submitted after 55 s; rows not reached report "no time left".

A size is run only if twice the time predicted from the previous one is under
80 ms. The largest reached is then submitted back to back for 1 s and timed 20
times. The second is reported as `warmup_series`: per 50 ms, the submissions, their
total, shortest and median time; a change of the GPU clock would show there. The
heat is read between submissions, so the GPU is not busy the whole second. No
clock or governor is written. Fewer runs are timed only if the
55 s run out or one run exceeds 160 ms, and the report says how many. Minimum
and median are reported. 8 outputs of each are compared with the CPU, and guard
words are checked. A row with wrong samples stops the run. Times are wall time around the submit and wait ioctls, overhead
included. The GPU clock is still Android's choice.

## Adding a kernel

The kernels are the rows of `tools/kgsl-run/src/table.rs`. A new one is one row:

```rust
Entry { name: "x", package: akp!("x"), source: Source::Vectors(include_bytes!("...")) },
```

The package's parameter table says how buffers and scalars are bound. The
vector file holds, per case, the scalars, group counts and, per buffer, the
input words and expected words; the format is described in
`tools/kgsl-run/src/vectors.rs`. Cases with the bench flag are the `bench` work
(smallest first), the others the `suite` cases. A file that does not match its
package, or has no suite case, is refused before the GPU is used.

A vector row is compared word for word. The only differences tolerated as
findings are NaN for NaN in `F32` outputs and a denormal expected word read as
zero; a flushed denormal *input* shows as `wrong`, because there is no second
reference to explain it. The generator must choose its inputs with that in
mind.

## Limits and safety

- Refuses any chip id but `0x06050002`.
- Refuses to start at 60 C on a `gpuss` zone, or without a readable one; checks
  after every submission and stops at 65 C. Nothing watches during a
  submission.
- Waits at most 1 s for a submission. After a timeout or any error it submits
  nothing more and does not retry.
- Buffer lengths are checked against the scalar arguments before submission.
- The GPU also draws the screen: a hung or very slow kernel can freeze the
  display until Android's own GPU recovery acts. If it does not, reboot the
  phone. Nothing persistent was changed.

## Expected output

`suite`, on a correct device:

```text
chip_id 0x06050002
memwrite: read 0x600dcafe, expected 0x600dcafe
noop [] finite: exact 0, nan_bits 0, denormal 0, wrong 0
add_i32 [1] finite: exact 1, nan_bits 0, denormal 0, wrong 0
...
suite: PASSED, bit exact; in passed cases exact N, nan_bits 0, denormal 0
```

The last line may instead be `PASSED with NaN or denormal differences`; the
first differing words are printed under their case. `bench` prints (numbers are
placeholders, not results):

```text
noop: 100 runs, min A us, median B us
dot_f32 [n]: W warm-up runs, 20 runs, min A us, median B us; best/median X/Y GB/s of data, X/Y Gop/s; sampled outputs wrong 0 of 8
gemv_f32 [rows, cols]: ...
gemm_f32 [m, n, k]: ...
bench: completed in S s
```

The JSON holds the same plus tool commit, package SHA-256s, chip id, GPU
temperatures (start, highest, end) and the GPU clock before and after
(`null` if unreadable). It holds no serial number and no path. After a suite
failure it also holds the failing command stream. Exit code: 0 passed, 1 a
check failed or the run stopped, 2 it could not run.

## What a failure means

| Failure | Likely meaning |
|---|---|
| `/dev/kgsl-3d0: ...` | permission; try `su` |
| `ioctl 0x...` at open or allocation | our struct layout does not match this kernel; nothing ran |
| `chip_id ..., expected` | not the GPU the packages were built for |
| `no gpuss thermal zone` | sensor path or permission |
| `not starting: ... GPU at` | too warm; wait |
| memwrite fails | submission or buffer mapping is wrong, before any shader |
| noop times out or fence word wrong | dispatch packets or program registers |
| add_i32 wrong | constant layout (addresses, `n`), invocation ids, or memory access |
| add_f32/mul_f32 `wrong`, add_i32 right | float behaviour not explained by flushing, for example another rounding mode; the examples show which |
| dot_f32 wrong or times out, earlier right | shared memory size, barriers, or the workgroup id |
| gemv/gemm wrong, earlier right | loop code, the scalar constants, 2-D groups, or `mad.f32` rounding differently from `mul` + `add` |
| guard words written | group counts or bounds test |
| `no completion` | a hang; reboot if the screen stays frozen |

## Reading the speed figures

The kernels are the plain ones: one element per load, no register blocking or
tiling, `gemm` walks B by column. The figures are a floor for this GPU, not its
limit. The GPU clock is whatever Android's governor chose. Compare with the
project's CPU figures for the same phone at the same operation; this tool does
not measure the CPU.

## Background

### Choice: Android + KGSL

The phone is rooted on stock Android, whose GPU driver is KGSL
(`/dev/kgsl-3d0`). This needs no firmware work and no kernel change.

`fd/computerator` (MIT) cannot do it as is: it uses `libfreedreno_drm`, which
has only `msm` and `virtio` backends (`fd/drm/`). Linux with msm DRM would run
computerator unchanged, but needs a mainline Linux boot for this phone, which
is a separate project.

### ioctls (V `include/uapi/linux/msm_kgsl.h`, type `0x09`)

| Step | ioctl | nr | Notes |
|---|---|---|---|
| Identify | `KGSL_IOC_DEVICE_GETPROPERTY` | 0x02 | property `KGSL_PROP_DEVICE_INFO` (1) gives `chip_id`, GMEM size |
| Context | `KGSL_IOC_DRAWCTXT_CREATE` | 0x13 | flags `NO_GMEM_ALLOC` 0x2, `PREAMBLE` 0x10, as Turnip does (`fd/vulkan/tu_knl_kgsl.cc:59-75`, which also sets SAVE_GMEM) |
| Buffers | `KGSL_IOC_GPUOBJ_ALLOC` 0x45, `GPUOBJ_INFO` 0x47, `GPUOBJ_FREE` 0x46 | | `mmap` offset = `id << 12` (`tu_knl_kgsl.cc` near line 463); GPU address from INFO |
| Cache | `KGSL_IOC_GPUOBJ_SYNC` | 0x49 | needed unless mapped uncached/write-combined |
| Submit | `KGSL_IOC_GPU_COMMAND` | 0x4A | flags `KGSL_CMDBATCH_SUBMIT_IB_LIST` 0x4; command objects point at the IB (`KGSL_CMDLIST_IB` 0x1) |
| Wait | `KGSL_IOC_DEVICE_WAITTIMESTAMP_CTXTID` | 0x07 | millisecond timeout |

Take struct layouts from the header at build time; check `ioctl` size codes
against the phone's kernel (its source is not the pinned tree). KGSL does the
power, ZAP and CP setup itself, so **a pass here validates the shader and
dispatch packets only**, not any bring-up step.


### Temperature sensors (SM8250 TSENS)

TSENS0 TM `0x0c263000` (16 sensors), TSENS1 TM `0x0c265000` (9). Status of
sensor n at TM + `0xa0 + 4n` (already in `drivers/sm8250/src/tsens.rs`).

| Zone | Controller, sensor | Source |
|---|---|---|
| GPU top | TSENS0, 15 | L `sm8250.dtsi:6889-6892`; V `kona-thermal.dtsi:478-481` (`gpuss-0-usr`) |
| GPU bottom | TSENS1, 8 | L `:7034-7037`; V `:658-662` (`gpuss-1-usr`) |
| Q6 HVX | TSENS1, 4 | L `:6978-6981`; V `:578-581` |
| Compute | TSENS1, 6 | L thermal zones |
| NPU | TSENS1, 7 | L thermal zones |
| DDR | TSENS1, 3 | L thermal zones |

Android shows `gpuss-0-usr` as a live zone
(`docs/hardware/raw/sysfs-battery-thermal.txt`). Any GPU or DSP experiment
must read the two GPU sensors (and Q6 HVX for the DSP) as well as the CPU ones
and keep the existing limits. `0x0c264000` is **not** a sensor (it is
`pshold-base`).
