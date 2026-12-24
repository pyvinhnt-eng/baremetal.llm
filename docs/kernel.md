# baremetal.llm freestanding AArch64 kernel (Agent A)

This document covers the kernel and `platform/qemu-virt` board support, plus
the `platform/alioth` stage-1 paint boot (default for the alioth image) and
the opt-in stage-2 alioth bring-up: what exists, how it boots, the memory
maps, the boot protocol shared with Qualcomm ABL (`fastboot boot`), and what
was verified under QEMU or on the phone. Committed physical logs record
RAM-only stage-1/stage-2 boots, inference, SMP, opt-in clocks, USB serial and
serial chat (`docs/hardware/alioth-first-boot.md`,
`benchmarks/results/alioth-baremetal/`); ramoops recovery, physical touch and
phone storage remain unverified (see `docs/deployment.md`, `docs/STATUS.md`).

## 1. Crates and build layout

| Path | Crate | Notes |
|---|---|---|
| `kernel/` | `bmllm-kernel` (`#![no_std] #![no_main]`) | Own Cargo package, excluded from the root workspace. `.cargo/config.toml` sets `build.target = "aarch64-unknown-none"`; `build.rs` passes `linker.ld`. Link base is `0x4008_0000`; release profile mirrors the root (opt-level 3, fat LTO, panic=abort, debug=1). |
| `platform/qemu-virt/` | `platform-qemu-virt` | Standalone no_std package (`[workspace]` table) with FDT parser, MMU, cache ops, heap backing, PL011, GICv3, generic timer, PSCI, worker pool, virtio-blk (`virtio_blk.rs`), optional embedded model store and `KernelPlatform`. |
| `platform/alioth/` | `platform-alioth` | Alioth board: stage-1 facts/DTB check/framebuffer paint/ramoops/WFE boot, opt-in stage-2 (see `docs/deployment.md`), plus `touch.rs` (`bmllm.touch=probe|on`), `cpufreq.rs`, `failsafe.rs`, `usb/` (`bmllm.usb=acm`) and the read-only `bmllm.ufs=probe` snapshot. Stage 1/2, SMP, clocks, USB and chat have committed physical logs; touch and UFS remain unvalidated. |

Build and convert to a raw arm64 `Image` (adds the 64-byte header and strips
the ELF container):

```sh
kernel/mkimage.sh                 # builds and writes kernel/target/aarch64-unknown-none/release/bmllm-kernel.img
kernel/mkimage.sh --features embed-model   # BMLLM_MODEL_PATH: absolute, or relative to the repo root
tools/qemu-smoke.sh               # non-interactive, 60 s timeout, requires "BMLLM: SELFTEST PASS"
tools/qemu-infer.sh               # embedded stories15M-q4_0 inference vs llama.cpp vectors (-smp 4 and 1)
tools/qemu-tui-shot.sh            # headless ramfb TUI screenshots via QMP tablet taps
tools/qemu-bench.sh               # kernel bench mode -> benchmarks/results/emulated/*.json
tools/qemu-run.sh                 # interactive, adds ramfb + virtio keyboard/tablet
tools/qemu-alioth-stage1.sh       # QEMU emulation of alioth stage 1 + labelled PNG (--update-docs)
tools/alioth-bootimg.sh --dtb <dtb>   # build-only alioth boot image (--features alioth; see docs/deployment.md)
# alioth feature switches (all off by default except `alioth` itself):
#   kernel/mkimage.sh --features alioth          stage 1 only (default image)
#   kernel/mkimage.sh --features alioth-stage2   stage 2 forced on (or bootarg bmllm.stage=2)
#   kernel/mkimage.sh --features alioth-smp      stage 2 + PSCI CPU_ON secondaries over SMC
```

`kernel/target/aarch64-unknown-none/release/bmllm-kernel` is the ELF (with
`.rela.dyn` needed by the self-relocator); `bmllm-kernel.img` is the flat
`Image` file to boot on QEMU or pass to ABL.

Dependencies are only in-tree path crates: `platform-api`, `benchmark`
(`CountingAlloc`, runner, ThermalGate), `compute`, `backend-scalar`,
`backend-aarch64`, `model-format`, `tokenizer`, `inference-core`, `tui`,
`fb-drivers`, `input-drivers`, and (for the build-only alioth crate) `sm8250`.

## 2. Boot protocol and Image header

The raw binary starts with the standard 64-byte Linux arm64 `Image` header:

| Offset | Field | Value / meaning |
|---|---|---|
| `0x00` | `code0` | `b _entry` (branch over the header) |
| `0x04` | `code1` | `0` |
| `0x08` | `text_offset` | `0x80000` (QEMU `virt`: RAM base `0x4000_0000` + offset = `0x4008_0000`) |
| `0x10` | `image_size` | effective image size (`__image_end - __image_start`, includes NOBITS `.bss`/`.stacks`, per the arm64 boot protocol, so the bootloader keeps the DTB clear of them) |
| `0x18` | `flags` | `0` (little-endian, 4 KiB granule) |
| `0x20`–`0x30` | `res2..res4` | `0` |
| `0x38` | `magic` | `0x644d5241` = `"ARM\x64"` little-endian |
| `0x3c` | `res5` | `0` |

At entry `x0` holds the physical address of the DTB. The entry code:

1. Preserves `x0` in `x19`.
2. Supports EL1 (QEMU `-kernel` default) and EL2: at EL2 it sets
   `HCR_EL2.RW=1`, `CPTR_EL2=0`, `CNTHCTL_EL2=3`, `SPSR_EL2=0x3c5` (EL1h,
   DAIF masked), sets `ELR_EL2` to the EL1 label and `eret`s. EL3 is not
   supported and halts.
3. Sets `SP` to the top of core 0's 64 KiB stack slot, enables FP/SIMD
   (`CPACR_EL1.FPEN=0b11`), resets `FPCR`/`FPSR` to 0 (deterministic rounding,
   no flush-to-zero/special NaN) and installs `VBAR_EL1` (2 KiB-aligned vector
   table). Secondaries reset `FPCR`/`FPSR` the same way.
4. **Self-relocates** the image (see below), clears BSS, and calls
   `kernel_main(dtb)`.

### Position independence / relocation

The kernel is linked at `0x4008_0000` but is position-independent and
**relocates itself**, so QEMU and ABL may load the same flat `Image` at
different physical addresses:

* Built with `-C relocation-model=pic -C link-arg=-pie -C link-arg=-Bsymbolic`.
  Linker script keeps `.rela.dyn` in the loaded image and exposes
  `__rela_start`/`__rela_end`.
* At boot the assembly computes `delta = runtime(_image_start) - 0x4008_0000`
  and walks every 24-byte `Elf64_Rela` entry: writes `r_addend + delta` for
  `R_AARCH64_RELATIVE` (1027) and adds `delta` to the stored value for
  `R_AARCH64_ABS64` (257). Relocations are applied even when `delta == 0`
  because rust-lld leaves relative targets as addends in `.rela.dyn`; only
  applying them when delta is non-zero would leave vtable pointers zero.
* `llvm-readobj --relocations` on the release ELF shows only
  `R_AARCH64_RELATIVE` entries.
* Verified by patching `text_offset` to `0`: QEMU loaded the image at
  `0x4020_0000` and the kernel booted and passed all self-tests.

The boot code assumes the whole image is loaded contiguously and that the load
address is 4 KiB aligned (so `.text`/`.data`/`.rela.dyn` keep their relative
layout). ABL load behaviour is not verified on hardware.

## 3. Memory map (QEMU `virt`, 4 KiB granule, 39-bit VA, identity VA == PA)

Alioth stage 1 keeps the MMU **off** (Device-nGnRnE data accesses, no cache
maintenance). Alioth stage 2 uses its own map in `platform/alioth/src/mmu.rs`
(see §6b): default Device-nGnRE 2 MiB blocks for the low 10 GiB, DTB
`/memory` plus kernel/DTB ranges overwritten Normal-WB, and the
`0x9c000000` continuous-splash framebuffer split to 4 KiB Normal-NC pages;
10 L1 tables, 48 L3 tables, `MAIR`/`TCR` identical to the QEMU map below.

Page tables are static 4 KiB-aligned tables in `.bss`: one L1 table, four L2
tables (covering 0..4 GiB) and a 32-table L3 pool for framebuffer splitting.
`MAIR_EL1` assigns three attributes: Device-nGnRE (0), Normal WB cacheable (1)
and Normal Non-cacheable (2). `TCR_EL1`: `T0SZ=25` (39-bit), `TG0=0` (4 KiB),
`EPD1=1`, IPS=40-bit; `TTBR0_EL1` only. Caches are enabled with the MMU.

| VA/PA range | Mapping |
|---|---|
| `0x0000_0000..0x4000_0000` | Device-nGnRE, 2 MiB blocks: PL011 `0x0900_0000`, GICD `0x0800_0000`, GICR `0x080a_0000`, virtio-mmio, PCIe ECAM, flash. |
| RAM regions from `/memory` (QEMU `-m 2G`: `0x4000_0000..0xc000_0000`) | Normal WB cacheable, 2 MiB blocks. |
| Framebuffer from `simple-framebuffer` reg, if present | Normal Non-cacheable, split to 4 KiB L3 pages (the containing 2 MiB block is first populated from its previous attribute, then the framebuffer pages are overridden). Excluded from heap. |
| `>= 0x1_0000_0000` | Not mapped in this round. |

Observed QEMU boot (`-m 2G`, DTB placed at `0x4800_0000`): `/memory` reports
one region `0x4000_0000` size `0x8000_0000`; DTB blob is 1 MiB (padded by
QEMU), kernel image is at `0x4008_0000..~0x4013_4480`; free heap is
`0x7fe4_ab80` in 3 extents with no framebuffer.

### Exceptions from the heap

Heap free extents are computed from DTB `/memory` minus:

* kernel image `[__image_start, __image_end)` including `.bss` page tables and
  the eight 64 KiB stack slots;
* DTB blob `[x0, x0 + totalsize)` (so the parser's lifetime assumption holds);
* DTB memreserve map entries and `/reserved-memory` child `reg` entries;
* `simple-framebuffer` region (if present).

The heap (`platform/qemu-virt/src/heap.rs`) is a checked first-fit coalescing
extent list (64 blocks max) behind a spinlock. All arithmetic is `checked_*`;
out-of-memory returns null (so `try_reserve` returns `Err`); deallocation
re-inserts and merges with neighbours. `kernel` wraps it in
`benchmark::alloc_counter::CountingAlloc` as `#[global_allocator]`.

### Cache maintenance

`mmu.rs` exports `dc_cvac`, `dc_civac`, `dc_ivac`, `ic_iallu`, `dsb_sy`,
`dsb_ish`, `dmb_ish`, `isb`, `cache_line_size()` (from `CTR_EL0`), and
`clean_range`, `clean_invalidate_range`, `invalidate_range`.

## 4. Device tree parser (bounded, no alloc)

`platform/qemu-virt/src/fdt.rs` parses a DTB at `x0` with `totalsize` capped
at 4 MiB (QEMU expands a supplied `-dtb` to ~1.7 MiB and ABL may pad/overlay
the appended alioth DTB) and all offsets/lengths bounds-checked against the
blob. It supports 1- or 2-cell `#address-cells`/`#size-cells`, inherited
per depth from each node (so a GIC under `/soc` with 1/1 cells and root
memory with 2/2 both parse), and device nodes at depth 2 (QEMU virt) or under
a simple-bus at depth 3 (alioth `/soc` GICv3/timer). Parsed data is copied
into fixed-size arrays (no heap use): memory (8), memreserve/reserved-memory
(48, alioth has 22 reserved-memory nodes), CPUs (8), fixed 128-byte strings.
Malformed input returns `FdtError`.

Nodes handled:

* root `#address-cells`/`#size-cells`, `model`, `compatible`;
* `/memory` `reg` and `/reserved-memory` child `reg`;
* CPU feature decode uses `ID_AA64PFR0_EL1`, `ID_AA64ISAR0_EL1` (`dotprod`)
  and `ID_AA64ISAR1_EL1` (`i8mm` at [55:52]); `fp16 = (PFR0.FP == 1)` is kept
  per orchestrator triage, `neon = (AdvSIMD != 0xF)` (0/1/2 all implemented),
  and the boot summary prints `id_aa64pfr0`, `id_aa64isar0` and `id_aa64isar1`.
  Synthetic cortex-a57/a72 (`PFR0=0x01000022`) and absent-AdvSIMD samples are
  checked by the `cpu_features` selftest; booting QEMU with `-cpu cortex-a57`
  and `-cpu cortex-a72` prints `neon=true` (H-S3b).
* `/cpus/*` `reg` + `enable-method`; `/psci` `method` (`hvc`/`smc`) and
  `cpu_on`/`cpu_off`/`migrate`/`system_off` (standard 0.2/1.0 IDs if absent);
  deeper `cpu-map` nodes are skipped;
* GICv3 (`arm,gic-v3`) `reg` -> distributor/redistributor bases;
* architected timer (`arm,armv8-timer`/`armv7-timer`) `interrupts` -> chooses
  virtual-timer PPI (QEMU: 11 -> INTID 27), fallback NS-phys;
* PL011 (`arm,pl011`) `reg` and `/chosen` `stdout-path` + `/aliases` `serial0`;
* any `simple-framebuffer` node (`reg`, `width`, `height`, `stride`,
  `format`) at depth 2 or 3.

A hardware summary (DTB/memory/reserved, CPUs, PSCI, GICv3, timer frequency,
PL011/stdout-path, framebuffer, CPU features from `ID_AA64PFR0_EL1` and
`ID_AA64ISAR0_EL1`) is printed over the PL011 at boot.

## 5. Interrupts, timer, SMP and platform handle

* **GICv3**: distributor (DS/ARE_NS/Group1), boot-core redistributor wake,
  PPI priority/group/enable in the redistributor, ICC_SRE/CTLR(EOImode=1)/
  PMR/IGRPEN1; acknowledge -> handler -> EOIR1+DIR.
* **Clock + timer**: `GenericTimer` implements `platform_api::Clock` from
  `CNTVCT_EL0`/`CNTFRQ_EL0` (QEMU 62.5 MHz); `CNTV` is armed at 100 Hz using
  the DTB PPI. The IRQ handler re-arms `CNTV_CVAL_EL0`, increments an atomic
  tick counter and EOI/deactivates. The main loop stays polled (busy
  self-tests); the timer self-test spins until `ticks()` advances, proving the
  IRQ path.
* **PSCI**: HVC or SMC chosen from `/psci/method`; `CPU_ON` starts secondaries
  at the assembly `secondary_entry`. Each secondary derives its stack slot
  from `MPIDR_EL1.Aff0`, sets FP/VBAR and enters `secondary_main`.
* **WorkerPool**: `platform_api::WorkerPool`; core 0 participates. The job
  descriptor (closure pointer, task count, `next`/`done` atomics) is published
  with release ordering, epoch is incremented, `sev` wakes `wfe`-parked
  secondaries; workers claim indices with `fetch_add`, call `f(i)` and publish
  completion with release `fetch_add(done)`. Core 0 drains the queue, acquires
  `done == n_tasks`, then waits for all secondary idle bits (acquire) before
  dropping the stack job descriptor. `workers()` counts online CPUs including
  core 0.
* **`KernelPlatform`** (public fields): `clock: GenericTimer`, `console:
  Pl011Uart`, `workers: WorkerPool`, `info: PlatformInfo` (`device =
  "qemu-virt"`, `BootEnvironment::QemuVirt`, runtime `CpuFeatures`,
  `cpu_count`, `ram_total_bytes`), `framebuffer: Option<FramebufferRegion>`
  (`base`, `size`, `platform_api::FramebufferInfo`). Methods:
  `model_store() -> Option<&'static dyn ModelStore>`, `power_off() -> !`
  (PSCI SYSTEM_OFF).
* `kernel_main` initializes the platform, calls the single entry point
  `bmllm_main(platform: &mut KernelPlatform)` (currently runs self-tests), then
  calls `platform.power_off()`.
* **Optional `embed-model` feature**: `include_bytes!(env!("BMLLM_MODEL_PATH"))`
  in a 32-byte-aligned (`#[repr(C, align(32))]`) static, exposed through
  `ModelStore` (count 1, name `embedded-model.gguf`, bytes slice).

### Self-tests

`platform_api`/`kernel::selftests` cover: allocator stress (pattern vectors,
4 KiB aligned `GlobalAlloc`, 32 live allocations, coalescing back to the same
free bytes, oversized/overflow `try_reserve` errors, `CountingAlloc` live
bytes back to baseline), timer monotonicity + tick interrupt, multicore
WorkerPool sum over 4096 tasks plus a second 300-task run (workers 1, 2 or 4
depending on `-smp`), tiny `backend-scalar` F32 matvec (4x8), framebuffer
report and model store report. All tests print PASS/FAIL lines; all pass
prints `BMLLM: SELFTEST PASS`.

### Panic and allocation failure

`#[panic_handler]` prints `BMLLM: PANIC at file:line:col: message` and halts in
`wfi`. On stable Rust the `#[alloc_error_handler]` attribute is unstable
(feature `alloc_error_handler`); the standard `alloc` handler is used and
routes infallible allocation failure through `rust_begin_unwind`/our panic
handler, which prints the "memory allocation of N bytes failed" message and
halts. Fallible allocation (`try_reserve`) returns `Err` because the heap
returns null. The panic/exception paths print but are not part of the passing
self-test run.

### Exception vectors

16-entry 2 KiB-aligned table: Current-EL-SP0, Current-EL-SPx (sync, IRQ, FIQ,
SError), Lower-EL AArch64 and AArch32. Synchronous/FIQ/SError (and unexpected
IRQ entries) save a 288-byte `TrapFrame` (x0..x30, original SP, ELR, SPSR,
ESR, FAR), print ESR/ELR/FAR/SPSR and all registers, then halt. The current-EL
IRQ fast path saves a 704-byte frame: caller-saved GPRs (`x0..x18`, `x30`),
ELR/SPSR, `FPCR`/`FPSR` (offsets 688/696), and all 32 SIMD/FP registers
(`q0..q31`, 176..687) with 32-byte pair strides; it calls `irq_handler`,
restores every register/FP state and `eret`s. The vector path deliberately
clobbers `q8..q15` after saving (simulating an AAPCS64 Rust handler that may
clobber the caller-saved upper halves) so the IRQ-frame save is exercised; the
boot selftest `irq_fp` holds known 128-bit values in v8..v15 across a forced
timer IRQ and checks them. (An earlier 560-byte version had overlapping `q`
pair offsets and skipped `q8..q15`; timer interrupts during inference corrupted
FP registers and made tokens non-deterministic. Saving all 32 q registers with
32-byte pair strides fixed both determinism and llama.cpp parity.)


## 6a. Execution modes (`/chosen/bootargs`)

`kernel_main` initializes `platform-qemu-virt`, then calls `bmllm_main(platform)`.
`bmllm_main` selects the mode from `/chosen/bootargs` (`bmllm.mode=...`):
default (no mode) runs the boot self-tests; `infer`, `tui` and `bench` are
described below. QEMU `-append "bmllm.mode=..."` populates `/chosen/bootargs`.

### `infer` — headless inference parity

`kernel/src/infer.rs` requires the `embed-model` feature with
`BMLLM_MODEL_PATH=models/stories15M-q4_0.gguf`; `platform-qemu-virt/build.rs`
resolves a relative path from the repo root and exposes an absolute path to
`include_bytes!` with 32-byte alignment. Prompt `Once upon a time`, greedy
sampler, exactly 64 generated tokens, `backend-aarch64` constructed with
`platform.info.cpu_features`, and the PSCI `WorkerPool` (all online cores).
Pre-fill/decode timings use the generic timer and are labelled
`Emulated (QEMU TCG) — not a hardware measurement`. It prints:

```text
BMLLM: PROMPT_TOKENS 1,9038,2501,263,931
BMLLM: TEXT <generated text>
BMLLM: TOKENS 29892,727,...,263
BMLLM: MODEL name=embedded-model.gguf weights=... kv_cache=... scratch=... peak_alloc=... live_alloc=... workers=4 backend=aarch64-neon-dotprod-fp16
BMLLM: TIMINGS label="Emulated (QEMU TCG) — not a hardware measurement" prefill_tok_s=... decode_tok_s=... ttft_ms=... ...
BMLLM: INFER PASS
```

`tools/qemu-infer.sh` builds the embedded-model kernel, runs it with `-smp 4`
and `-smp 1`, and requires all 64 token IDs from both runs to be **identical**
to `tests/vectors/stories15M-q4_0.json` (Agent D's llama.cpp reference
vectors). In the final verification run both runs matched exactly; smp4 printed
129.41 prefill tok/s, 132.52 decode tok/s and 38.9 ms TTFT, smp1 printed
58.68 prefill tok/s, 60.62 decode tok/s and 85.5 ms TTFT (QEMU TCG figures,
varying run to run; not hardware measurements). The parity test also caught
and verified the IRQ SIMD frame fix described above.

### `tui` — framebuffer UI on ramfb with virtio-input

`kernel/src/tui_mode.rs` discovers the `qemu,fw-cfg-mmio` window from the DTB
(`fw_cfg` in `FdtInfo`/`KernelPlatform`), allocates a page-aligned 1024x768
XRGB8888 buffer (3 MiB, stride 4096), configures QEMU ramfb through
`fb-drivers` and wraps it to `dc cvac` dirty rows to PoC in `present` (heap
RAM is mapped Normal WB). `tui::App` runs with `CoreEngine` over the embedded
model, caller `PlatformInfo`, optional platform thermal sensor and the PSCI
WorkerPool (context 128 for stories15M). The event loop is poll input →
`on_gesture`/`on_action` → `app.tick(now)` (one bounded engine step) →
`app.render(fb)`.

Input uses Agent C's `input-drivers::virtio_input::VirtioInput` driver
(modern v2 queue offsets `0x090` avail / `0x0a0` used, fixed by Agent C with
exact-offset tests) plus `EventDecoder`, shared `touch-transform`
`qemu_transform`, `GestureRecognizer`, `VirtualKeyboard`, `EventQueue` and
`hwkeys` from DTB `virtio,mmio` nodes. QEMU needs
`-global virtio-mmio.force-legacy=false` on this QEMU 11.1.4 to expose the
modern v2 transport. `Ramfb::new` receives `mmu::clean_range` as its mandatory
cache-clean hook for the Normal-WB heap pixel buffer (`Ramfb` cleans the DMA
descriptor and dirty rows to PoC); `CoreEngine::new` gets a leaked `'static
Model` and the `Tokenizer` built once from the embedded GGUF bytes.

`tools/qemu-tui-shot.sh` boots with `-display none -device ramfb -global
virtio-mmio.force-legacy=false -device virtio-keyboard-device -device
virtio-tablet-device -qmp unix:...`, waits for the Home render, takes a
screendump, then uses QMP `input-send-event` absolute tablet taps (button
`"touch"`, Down/Up in separate reports) to tap the Home Chat row and every
on-screen virtual-keyboard key for `Once upon a time` + ENTER, waits for 8
generated tokens, taps the header Stop button, and screendumps
`target/qemu-shots/chat.ppm`. Both `target/qemu-shots/home.ppm` and
`target/qemu-shots/chat.ppm` are 1024x768 P6 PPMs. UART is no longer a UI
input path (only output); UART is never the touchscreen deliverable.

### `bench` — schema-v2 benchmark JSON

`kernel/src/bench_mode.rs` selects the embedded or disk model
(`kernel/src/model_store.rs`; `bmllm.model=<path>`), computes its SHA-256,
tokenizes the shared `benchmarks/prompts/benchmark_corpus.txt`, builds a
deterministic prompt via `benchmark::prompt::build_prompt`, and calls
`benchmark::runner::run` + `build_record` with boot_env/evidence derived from
`KernelPlatform`, CPU features/backend from `Aarch64`, and the fail-closed
`ThermalGuard` (`kernel/src/thermal.rs`, `StepHook`). Fixed work for TCG: 32
prompt tokens + 16 generated tokens, context = model max, 1 warm-up + 2
measured runs. It prints the JSON (schema v2, provenance block) between
`BMLLM-JSON-BEGIN` and `BMLLM-JSON-END`; `tools/qemu-bench.sh` extracts it to
a fresh timestamped file under `benchmarks/results/emulated/` and validates
schema 2, `boot_env == qemu-virt`, `evidence == emulated`.

### Thermal guard and alioth wiring

`KernelPlatform` exposes optional `thermal: Option<&'static dyn
ThermalSensor>` and `frequency: Option<&'static dyn CpuFrequency>`; QEMU
boot sets both to `None` (temp/frequency `N/A`). Alioth stage 2 binds
`AliothCpuThermal` (TSENS0, hottest CPU/cluster sensor; `None` when TSENS is
disabled/invalid); production alioth leaves the benchmark frequency source
unset (`None`). Every kernel mode (`infer`, `chat`, `bench`, `soak`, TUI)
builds the fail-closed `benchmark::thermal_guard::ThermalGuard` via
`kernel/src/thermal.rs`: a validated reading is required unless
`bmllm.thermal=allow-nosensor` is passed explicitly (then at most 256 tokens
and 30 s when the platform has no sensor), implausible or lost readings latch
a fault, and stops log `BMLLM: THERMAL STOP reason=...`. Alioth's opt-in
`bmllm.cpufreq=max|<index>` controller is fail-closed too
(`platform/alioth/src/cpufreq.rs`, `docs/phase16/thermal-safety.md`).

## 6b. Alioth board support (stage 1 default, stage 2 opt-in)

`platform/alioth` (`#![no_std]`, features `fb-xbgr8888`, `wdt-pet`,
`stage2`, `smp`; kernel features `alioth`, `alioth-stage2`, `alioth-smp`) has
QEMU coverage and committed RAM-only physical logs for stage 1/stage 2,
inference, SMP, opt-in EPSS clocks, USB CDC-ACM and serial chat; physical
touch, `bmllm.ufs=probe` and ramoops recovery are still unvalidated:

* **Stage 1** (`stage1.rs`, `facts.rs`; default with `--features alioth` and
  in `tools/alioth-bootimg.sh`): before any risky action it records CurrentEL,
  `x0`, MIDR, CNTFRQ; checks the DTB at `x0` (FDT magic, model/compatible for
  `alioth`/`kona`, else falls back to built-in constants); paints the 1080x2400
  stride-4320 framebuffer at `0x9c000000` (8 labelled colour bars + facts
  block with Spleen fonts, XRGB/XBGR readable); appends the facts to the
  ramoops DBGC console at `0xB0000000` (preserving an existing Android record);
  then idles in a `wfe` loop. Writes are bounds-asserted to the framebuffer
  and ramoops regions only. No GIC, timer IRQ, PSCI, secondary, watchdog or
  other MMIO. **MMU decision:** off, because Device-nGnRnE accesses reach DRAM
  directly without cache maintenance (`RamoopsLog::new_direct` skips
  `dc cvac`), so the first boot cannot fault on page tables/MMIO mappings and
  the framebuffer is written without needing a Normal-NC mapping.
* **Stage 2** (`boot.rs`, `mmu.rs`, `screen.rs`; opt-in via bootarg
  `bmllm.stage=2` or kernel feature `alioth-stage2`/`alioth-smp`, default
  OFF): parses the DTB, installs the alioth identity MMU map (default
  Device-nGnRE 2 MiB blocks for the low 10 GiB covering GIC/TSENS/EPSS/watchdog
  MMIO; DTB `/memory` banks plus kernel/DTB ranges Normal-WB; continuous-splash
  framebuffer Normal-NC 4 KiB pages), builds the heap free extents from
  `/memory` minus kernel, DTB, memreserve, **every parsed `/reserved-memory`
  node** (22 on alioth, including `cont_splash`), the framebuffer and the
  `0xB0000000` 4 MiB ramoops range, initialises GICv3 at the DT addresses
  (`0x17a00000`/`0x17a60000` on alioth), arms the architected timer (reads
  `CNTFRQ_EL0`; logs a warning if it differs from the alioth 19.2 MHz constant
  — QEMU reports 62.5 MHz), and creates a Spleen 12x24 on-screen text console
  routed from `uart::write_str`/`print!` to the Normal-NC framebuffer. `infer`
  mode prints the embedded/selected `stories15M` tokens on that screen; `tui`
  mode runs the event-driven app through `SimpleFb`, consuming USB serial
  diagnostic input (`SerialInput`) and, when touch (on by default in this mode,
  `bmllm.touch=off` disables it) reached
  `TouchInit::Ready`, the optional touch backend. Secondaries use PSCI CPU_ON
  over the DT-selected conduit (SMC on alioth) when enabled at runtime with
  `bmllm.smp=on` or forced by the `smp` compile-time feature (implies
  `stage2`), with alioth core-id mapping from DT CPU reg
  `0x0,0x100..0x700` (Aff1); otherwise `worker::bring_up` issues no PSCI
  CPU_ON and `workers=1`. Touch probe/init is non-fatal (`touch.rs`), and the
  opt-in `cpufreq.rs`, `failsafe.rs` and `usb/` paths are documented in
  `docs/deployment.md`.
* `board.rs` (`unsafe fn init`, MMU/memory-map contract): continuous-splash
  framebuffer `0x9c000000` size 35 MiB, 1080x2400, stride 4320, default
  `Xrgb8888` (format feature `fb-xbgr8888` selects the alternate R,G,B,X byte
  order; unverified on panel); `framebuffer_nc_region()` returns the range;
  also documents alioth RAM banks, GICv3 bases and 19.2 MHz timer.
* `ramoops.rs`: opens Android's `0xB000_0000` 4 MiB `persistent_ram` console
  zone (zone 2 MiB) **without clearing it**: a valid existing `start=0`
  DBGC record is preserved and BMLLM appends after its size (updating only the
  header/size); a wrapped (`start != 0`) record is preserved byte-for-byte
  read-only; a fresh header is installed only when no valid `DBGC` signature
  exists. Flushes header+data to PoC (`new_direct` skips cache maintenance for
  MMU-off stage 1).
* `watchdog.rs`: read-only APSS watchdog state (`0x17c10000`, EN/STS/BARK/
  BITE); `pet()` writes `RST` only when built with the explicit `wdt-pet`
  feature (disabled by default for hardware safety; see
  `docs/deployment.md`).
* `tools/alioth-bootimg.sh` builds `target/alioth/bmllm-alioth-boot.img`
  (header v1, page 2048, base `0x10000000`, kernel_offset `0x8000`,
  gzip(Image with `--features alioth`)+appended user DTB) using pinned AOSP
  `mkbootimg.py`; it requires `--dtb <path>`, verifies `qcom,msm-id`/
  `qcom,board-id` via `fdtget` when present, refuses every device/storage
  argument, prints the SHA-256 and never touches a device.
* `tools/qemu-alioth-stage1.sh` boots the alioth Image under
  `qemu-system-aarch64 -M virt -cpu cortex-a76 -m 4G`, waits for the WFE loop
  by polling the ramoops DBGC record, dumps framebuffer+ramoops with the QEMU
  monitor `pmemsave`, asserts the 8 colour bars/text/ramoops fields, and emits
  a labelled PNG (caption "QEMU emulation of alioth stage 1 - not a device
  capture"; committed at `docs/screenshots/alioth-stage1-emulated.png`).

## 6. Verified under QEMU

Host: macOS arm64, QEMU `11.1.4`, Rust `1.94.1` stable. All QEMU runs used
`-M virt,gic-version=3 -cpu cortex-a76 -m 2G -nographic` unless noted.

| Check | Result |
|---|---|
| `tools/qemu-smoke.sh` (`-smp 4`) | PASS, exit 0; `smp online=4/4`, allocator/timer/worker_pool/scalar_matvec/framebuffer/model_store PASS, `BMLLM: SELFTEST PASS`, PSCI SYSTEM_OFF exits QEMU cleanly. |
| `-smp 1` | PASS, `smp online=1/1`, `workers=1`, all self-tests pass (single-core path). |
| `-smp 2` | PASS, `smp online=2/2`, `workers=2`. |
| `-machine virt,virtualization=on` (`PSCI method = smc`) | PASS, `smp online=4/4`, `boot_el=1`; HVC path normal, SMC path verified through QEMU. |
| Patched `text_offset=0` (loaded at `0x4020_0000`) | PASS; `image base=0x40200000` printed; self-relocation works. |
| Crafted DTB (QEMU's DTB + `simple-framebuffer` at `0x6000_0000`, 1280x800) | PASS; framebuffer parsed (`Xrgb8888`, stride 5120), heap split/excluded region, NC page-table split did not fault. |
| `--features embed-model` with a 21-byte dummy file at `BMLLM_MODEL_PATH` | Compiles and boots; `model_store name=embedded-model.gguf bytes=21`, PASS. |
| `tools/qemu-infer.sh` (`stories15M-q4_0.gguf`) | PASS: smp4 and smp1 both matched all 64 llama.cpp reference token IDs (`tests/vectors/stories15M-q4_0.json`) exactly; backend `aarch64-neon-dotprod-fp16`; in the final audit-fix run smp4 ~129 prefill tok/s / 132 decode tok/s / 38.9 ms TTFT, smp1 ~58.7 / 60.6 / 85.5 ms (Emulated QEMU TCG, not hardware). |
| `tools/qemu-tui-shot.sh` | PASS: 1024x768 P6 screenshots `target/qemu-shots/home.ppm` and `chat.ppm`; QMP tablet taps on on-screen keyboard typed the prompt and generated text, Stop tapped to freeze frame. |
| `tools/qemu-bench.sh` | PASS: schema-v2 JSON with provenance block extracted to a fresh timestamped file under `benchmarks/results/emulated/`, `boot_env=qemu-virt`, `evidence=emulated` (taken from `KernelPlatform`), 2 measured runs, 16 tokens each, `backend=aarch64-neon-dotprod-fp16`. |
| `tools/alioth-bootimg.sh --dtb target/alioth/alioth-sanitized.dtb` | PASS on host: default Image built with `--features alioth`, header v1 page 2048 base 0x10000000 kernel_addr 0x10008000, gzip(Image)+DTB payload, SHA-256 printed (no device access; sanitized DTB copied into git-ignored `target/alioth/`). |
| `tools/qemu-alioth-stage1.sh` | PASS: stage 1 reaches the WFE loop, ramoops DBGC record (573 B) has the expected facts, framebuffer bars/text verified, PNG `docs/screenshots/alioth-stage1-emulated.png` (caption "QEMU emulation of alioth stage 1 - not a device capture"). |
| alioth stage 2 under QEMU (`--features alioth`, `-append "bmllm.stage=2 bmllm.mode=infer"`) | PASS: stage-2 logs drawn to the emulated alioth framebuffer, heap extents exclude reserved/ramoops/framebuffer, GICv3/timer init at QEMU DT addresses, `PSCI CPU_ON not called` (`smp online=1/1`), embedded stories15M generated 64 tokens, `BMLLM: INFER PASS`, tokens visible on the emulated screen; QEMU 62.5 MHz timer warning logged (not 19.2 MHz hardware). |
| alioth stage 2 TUI under QEMU (`--features alioth`, `-append "bmllm.stage=2 bmllm.mode=tui"`) | PASS: event-driven TUI rendered 1080x2400 directly via `SimpleFb`; device `xiaomi-alioth`, env `physical-bare-metal`; serial diagnostic input backend included (`docs/tui.md`). |
| alioth DTB parser probe (host, sanitized DTB) | PASS: parses 842 KiB DTB: 2 memory banks (`0x80000000+0x3bb00000`, `0xc0000000+0x1c0000000`), 22 reserved-memory regions, 8 CPUs (`0x0,0x100..0x700`), GICv3 `0x17a00000`/`0x17a60000`, timer INTID 27, PSCI SMC, model/compatible alioth/kona. Not a hardware boot. |
| `platform/alioth` host tests | `cargo test` (5 ramoops tests pass), aarch64-unknown-none clippy/build pass (default, `wdt-pet,fb-xbgr8888`; kernel `--features alioth`, `alioth-stage2`, `alioth-smp` clippy clean). |

### Audit-fix verification notes (Agent H)

* H-S3b: `neon = AdvSIMD != 0xF`; QEMU cortex-a57/a72/a76 boot checks pass.
* H-S11/H-H7: alioth watchdog `new/state/pet` and `board::init` are unsafe
  with documented MMU/memory contracts; ramoops opening preserves Android
  records and appends only (never clears the zone).
* H-A11/A12/A13/A15: `BMLLM_MODEL_PATH` resolves relative to repo root with a
  clear absolute-path fallback; qemu-bench writes fresh timestamped files and
  never touches tracked results; bench mode derives boot_env/evidence from
  `KernelPlatform`; infer prefill/decode rates and TTFT print `N/A` for 0-ns
  clock deltas (`infer_rate_text` selftest).
* H-S1: IRQ frame now 704 bytes with full q0..q31 + FPCR/FPSR; new selftest
  `BMLLM: selftest irq_fp ticks=... bytes=128 ok` passes with deliberate q8..q15
  clobber in the IRQ path.
* H-S3': `i8mm` read from `ID_AA64ISAR1_EL1[55:52]` (ISAR0 no longer used for
  it), `isar1` printed in the hardware summary; boot selftest
  `cpu_features` decodes synthetic PFR0/ISAR0/ISAR1 samples.
* H-S2: PSCI HVC/SMC inline asm declares `clobber_abi("C")` (x4-x18 clobbers).
* H-S4: `tools/verify.sh` runs kernel/qemu-virt/alioth clippy on
  aarch64-unknown-none.
* H-S6: WorkerPool core-0 synchronization uses bounded spins and panics with a
  diagnostic (kernel panic handler prints and halts); bring-up timeout prints
  an SMP diagnostic.
* H-S8: allocator OOM selftest derives the oversized request from
  `heap::stats().free_bytes`; verified PASS under both `-m 2G` and `-m 4G`.
* H-S9: `mmu::init` returns `MmuError::FramebufferOutsideMappedMemory` when a
  framebuffer hits an unmapped L2 block or is outside the 4 GiB map, instead
  of allocating an orphan L3 table.
* H-H1/H-H5: alioth boot image tool and deployment runbook exist; the builder
  never executes fastboot, refuses device/storage-related arguments, prints
  the manual RAM-only command, and verify.sh has a grep safety guard against
  fastboot flash/erase/update/--set-active and `dd ... of=/dev/` in tools/.
* H-H2: `tools/qemu-run.sh` uses virtio-mmio `-device virtio-keyboard-device`
  / `virtio-tablet-device` with `-global virtio-mmio.force-legacy=false`.
* H-A1/H-A2/H-S10: kernel links TUI/inference/drivers and this document's
  stale clippy/alioth-skeleton/CPU-feature notes are corrected; the
  one-row-per-unsafe-block inventory rule is still open for alioth/sm8250 as finding F16-18.

### Unverified / limitations

* EL2 -> EL1 drop code is implemented and the EL2 path for PSCI SMC is
  exercised only as far as QEMU `-kernel` enters at EL1 (`boot_el=1`); EL2
  entry itself is **unverified** under QEMU. EL3 is not supported.
* Physical alioth: EL1 entry, DTB handoff, XRGB panel, stage-2
  MMU/heap/GICv3/timer/inference, SMP, opt-in clocks, USB serial and serial
  chat have committed logs (`docs/hardware/alioth-first-boot.md`). Physical
  touch, ramoops persistence across reset, the Phase 16 thermal stop/fault
  windows and the `bmllm.ufs=probe` snapshot remain unverified/blocked.
* QEMU `ramfb` + virtio keyboard/tablet are driven by the kernel
  (`drivers/framebuffer`, `drivers/input`); `ramfb` does not add a
  `simple-framebuffer` node to the DTB in this QEMU version, so the TUI uses
  `Ramfb` directly. Alioth `SimpleFb` uses the continuous-splash framebuffer.
* The QEMU-virt MMU only maps the low 4 GiB; the alioth stage-2 MMU maps the
  low 10 GiB. Both assume 1- or 2-cell DTB cell sizes; DTB parser caps
  (8 memory regions, 48 reserved, 8 CPUs, 4 MiB DTB) are enforced with
  errors, not extended.
* Default stable allocation-failure handler behaviour is described above;
  no runtime test deliberately triggers an infallible OOM (it would halt).
* Ramoops persistence across reset, physical touch, the UFS probe and
  per-core feature validation remain open; the alioth boot image packages the
  `--features alioth` kernel (stage-1 paint boot, stage 2 opt-in). The legacy
  `board::init` remains unused; stage 2 wires the TSENS sensor directly and
  the opt-in `cpufreq.rs` owns EPSS writes (see `docs/deployment.md` §8).
* QEMU 11.1.4 needs `-global virtio-mmio.force-legacy=false` for modern v2
  virtio-mmio transports (the scripts pass it). `input-drivers::VirtioInput`
  is Agent C's fixed driver and is used directly by the kernel.
* `tools/verify.sh` now also lints `kernel/`, `platform/qemu-virt/` and
  `platform/alioth/` on `aarch64-unknown-none` with `-D warnings`; the root
  workspace clippy is clean. (The previous "clippy fails in compute" note was
  stale, H-A2.)
