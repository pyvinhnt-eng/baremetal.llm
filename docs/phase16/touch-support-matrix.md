# Phase 16 Agent D — touch support matrix and dependency review

Scope: FocalTech FT3658U touchscreen on Xiaomi POCO F3 (`alioth`, SM8250) —
`drivers/input`, `drivers/sm8250`, `crates/touch-transform`, and the touch
wiring in `platform/alioth`. No physical device access was performed by this
workstream; every status below is one of `SOURCE VERIFIED`, `HOST TESTED`,
`EMULATED` (none claimed here) or `BLOCKED` (no `PHYSICAL VERIFIED`).

> **Update 2026-12-16:** the touchscreen was brought up on the owner's POCO F3
> in an approved RAM-boot test window and is now **PHYSICAL VERIFIED** for
> `bmllm.touch=on`. See §7 below; the tables in §1–§6 are the original
> pre-hardware workstream record and are kept unchanged for history.

Evidence classes are the Phase 16 ones (`docs/ARCHITECTURE.md` §5).

## 1. Hardware dependency map

| Dependency | Fact (address / value) | Where the fact comes from | Our code | Status |
|---|---|---|---|---|
| Controller | FocalTech FTS SPI, silicon ID `0x5652` (FW `0x1d`, vendor `0x8d`); up to 10 contacts; `display-coords = <0 0 0x21c0 0x4b00>` = 8640 x 19200 | `docs/hardware/raw/sysfs-touch.txt`; `docs/hardware/raw/dt-key-facts.txt` (live FDT capture, read-only) | `drivers/input/src/ft3658u.rs` (SPI frame, CRC-16/KERMIT, 63-byte report parser, bounded init/reset) | SOURCE VERIFIED + HOST TESTED (mock SPI) |
| Bus / SE4 | GENI SPI `spi@990000` (`qupv3_se4_spi`), reg `0x990000` size `0x4000`, CS0, mode 0, max 6 MHz (`spi-max-frequency = 0x5b8d80`) | `docs/hardware/raw/dt-key-facts.txt` §touch; `docs/hardware/raw/sysfs-touch.txt` (§4); vendor DT `spi@990000` node (clock-names `se-clk`, `m-ahb`, `s-ahb`) | `drivers/sm8250/src/geni_spi.rs` (polled FIFO master; read-only `SER_CLK_EN` guard `ClockDisabled`) | SOURCE VERIFIED + HOST TESTED (divider/packing math only; MMIO not run) |
| QUPv3 wrapper | `qupv3_0` wrapper base `0x9c0000` (`qcom,qupv3_0_geni_se@9c0000`), `QUP_HW_VER` at `+0x4` | `docs/hardware/raw/proc-iomem.txt` (`009c0000-009c1fff`); `docs/hardware/raw/dt-key-facts.txt`; DT `qup_virt` nodes | `GeniSpi::new` reads wrapper version; new read-only probe snapshot | SOURCE VERIFIED |
| SE4 clocks | GCC `qcom,gcc@100000` (`reg = <0x100000 0x1f0000>`); SE4 RCG `cmd_rcgr = 0x174d0`; branch halt `0x174cc`; wrapper M/S AHB halt `0x17004`/`0x17008`; enable votes at `0x52008` bits 6 (m-ahb), 7 (s-ahb), 14 (s4); branch halt bit 31 `CBCR_CLK_OFF`, RCG CMD bit 31 `CMD_ROOT_OFF` | DT `clock_gcc` node + `spi@990000` `clocks`/`clock-names`; register facts from Linux v6.12 `drivers/clk/qcom/gcc-sm8250.c`, `clk-branch.{c,h}`, `clk-rcg2.c` (GPL-2.0, read as documentation only; no code copied) — see `docs/provenance.md` | Read-only probe (`platform/alioth/src/touch.rs` + `drivers/sm8250/src/gcc.rs`); `RefusingPower` default; real enable write only behind `bmllm.touch=on` (UNVALIDATED) | SOURCE VERIFIED; clock enable BLOCKED (no physical validation) |
| GDSC | No GDSC for QUPv3 SE4 exists in the alioth DT; QUPv3 is in the RPMh CX power domain. GCC GDSCs in DT: PCIe 0/1/2, UFS card/phy, USB30 prim/sec (`usb30_prim_gdsc` `0x10f004`), HLOS MMU votes. | DT `qcom,gdsc@...` nodes; Linux v6.12 `gcc-sm8250.c` `gdsc` list / `gdsc.c` (`PWR_ON_MASK BIT(31)`) | Probe reports "no touch GDSC" and reads `usb30_prim_gdsc` GDSCR only as a documented GCC status read (not touch power) | SOURCE VERIFIED; BLOCKED (no touch GDSC to control) |
| Interconnect | QUP core/config/memory NoC votes required for reliable operation; `qcom,geni-se-qup` has `iommus`/interconnect references in mainline DT; no interconnect driver in this project | Mainline `sm8250.dtsi` `qup_virt` / `interconnects` (documentation); Phase 0 matrix §4 `raw/sysfs-touch.txt` | Not implemented; no writes, documented blocker | BLOCKED |
| TLMM pins (SPI) | GPIO 8/9/10 = SPI MISO/MOSI/CLK, function `qup4` (mux 1), drive 6 mA, no pull/down; GPIO 11 = CS, function `qup4`, drive 16 mA (clamped to 7), pull-up | `docs/hardware/raw/dt-key-facts.txt` §touch pinmux; vendor DT `qupv3_se4_spi_active` / `ts_cs_active`; Linux `pinctrl-sm8250.c` for mux field | `drivers/sm8250/src/tlmm.rs` (`configure_gpio`/`set_function`); `AliothTouch::new` programs pins 8/9/10/11; probe reads CTL/IO/INTR_CFG | SOURCE VERIFIED; pin writes UNVALIDATED (only behind `bmllm.touch=on`) |
| TLMM pins (reset/IRQ) | Reset = GPIO 33 (output, pull-up, drive per DT 8 mA → field 2?; vendor pinctrl `ts_active` drive 8, pull-up); IRQ = GPIO 39 (`interrupts = <0x27 0x2008>`, input pull-up); DT `pmx_ts_active` uses function `gpio` (mux 0) | `docs/hardware/raw/dt-key-facts.txt`; vendor DT `pmx_ts_active` / `ts_active` / `ts_cs_active`; `docs/hardware/raw/proc-interrupts.txt` (`msmgpio 39 Edge fts_ts`) | `AliothTouch::new` configures GPIO 33 output / GPIO 39 input pull-up and drives reset low 1 ms then high + 200 ms in `Ft3658u::init`; IRQ is polled, not enabled | SOURCE VERIFIED; HOST TESTED (reset sequence via mock delay); MMIO BLOCKED |
| Interrupt | TLMM GPIO 39 falling-edge, routed to AP GIC (`msmgpio 39 Edge fts_ts`, Linux virq 395); SPI IRQ 605 (`0x25d`) from DT `spi@990000` | `docs/hardware/raw/proc-interrupts.txt`; `docs/hardware/raw/dt-key-facts.txt` (`interrupts = <0x00 0x25d 0x04>`); vendor DT `interrupts = <0x27 0x2008>` | Not wired to GIC; driver polls from the UI loop. TLMM `configure_irq` exists but unused | SOURCE VERIFIED (polling path); IRQ path BLOCKED |
| Reset | GPIO 33 active-high pulse; vendor sequence low 1 ms, high, then 200 ms boot delay, poll chip ID 5 x 200 ms | `docs/hardware/raw/dt-key-facts.txt`; `docs/input.md` §3 (vendor `focaltech_core.c` documentation only); `ft3658u.rs::init` | `Ft3658u::init` bounded reset + 200 ms + 5 bounded chip-id polls; `AliothTouch` drives only GPIO 33 | SOURCE VERIFIED + HOST TESTED |
| Rails | VDD = PM8150A L10 (`pm8150a_l10`, min 3.0 V, max 3.3 V), VCC_I2C = PM8150A L1 (`pm8150a_l1`, fixed 1.8 V); both RPMh-controlled (SPMI PMIC) | `docs/hardware/raw/dt-key-facts.txt`; vendor DT `rpmh-regulator-ldoc1` / `rpmh-regulator-ldoc10`; Phase 0 matrix §4 | Not enabled/read; no RPMh/SPMI regulator driver. `TouchPower::enable_power` defaults to refusing; optional alias returns unsupported | BLOCKED |
| Firmware state at handoff | Application firmware already resident in the touch chip (`FW 0x1d`); no `/vendor` FTS firmware blob; do **not** send ROM-boot `0x55 0xAA` | `docs/hardware/raw/sysfs-touch.txt`; Phase 0 matrix §4; `docs/input.md` §3 | `ft3658u.rs` never uploads firmware and never sends ROM-boot; reads ID/FW only | SOURCE VERIFIED |
| Power/clock handoff state | ABL may leave or gate SE4 clocks and PM8150A rails; read-only status registers are the only way to learn without writing | DT register facts above; `docs/deployment.md` notes `ser_clk_hz=0` assumes bootloader state | `bmllm.touch=probe` reads GCC/QUP/SE/TLMM status without writes; prints whether `SER_CLK_EN`, GCC branch votes/halt bits, RCG root enable and pin muxes look configured | SOURCE VERIFIED (read-only plan); HOST TESTED decode; physical values BLOCKED |

## 2. Read-only probe plan (`bmllm.touch=probe`)

All reads are 32-bit aligned volatile MMIO reads in the default Device-nGnRE
stage-2 identity map; there are **no writes, no reset pulses, no delays and no
unbounded loops**. The probe is bounded to a fixed list of registers.

| Block | Address | Registers read | What it tells us |
|---|---|---|---|
| GCC | `0x100000` (DT `clock_gcc`) | `+0x52008` (QUPv3 wrap0/SE4 enable votes); `+0x17004`, `+0x17008` (wrapper m_ahb/s_ahb branch status); `+0x174cc` (SE4 branch status); `+0x174d0`..`+0x174e0` (SE4 RCG CMD/CFG/M/N/D); `+0xf004` (`usb30_prim_gdsc` GDSCR, informational only — QUPv3 has no GDSC) | Whether ABL left the QUPv3 wrapper AHB clocks and SE4 branch voted on, whether the branch reports `CLK_OFF` (bit 31) / NOC FSM on, and whether the SE4 RCG root is on (`CMD_ROOT_OFF` bit 31) with its source/divider |
| QUP wrapper | `0x9c0000` | `+0x4` (`QUP_HW_VER`) | Wrapper is clocked/responding and reports GENI major/minor |
| GENI SE4 | `0x990000` (DT `spi@990000`) | `+0x68` (`GENI_FW_REVISION_RO` protocol), `+0x48` (`GENI_SER_M_CLK_CFG`), `+0xe24` (`SE_HW_PARAM_0`), `+0x64` (`GENI_IF_DISABLE_RO`), `+0x258` (`SE_GENI_DMA_MODE_EN`), `+0x610` (`SE_GENI_M_IRQ_STATUS`) | Protocol is SPI (1), `SER_CLK_EN` bit 0, FIFO geometry, whether FIFO interface is disabled and whether a previous owner left DMA enabled/IRQ pending |
| TLMM | `0xf000000` (DT `pinctrl@f000000`) | For GPIO 8, 9, 10, 11, 33, 39: `+p*0x1000 + 0x00` CTL, `+0x04` IO, `+0x08` INTR_CFG | Pin mux (SPI pins expected `qup4`=1; CS 11 expected `qup4`; reset/IRQ expected `gpio`=0), pull, drive strength, output enable, reset output/IRQ input level, IRQ trigger config |

Decode facts (bit positions) are in `docs/provenance.md` (Linux v6.12
`gcc-sm8250.c`, `clk-branch.h`, `clk-rcg2.c`, `gdsc.c`, `pinctrl-msm.h`,
`geni-se.h`; read as documentation, no code copied). The probe prints raw and
decoded values; it never infers that a rail is on (PMIC rails are not readable
without an RPMh/SPMI driver).

## 3. Init state machine

`drivers/input/src/touch_init.rs` provides `TouchInit` (driven by `TouchStateMachine`):

`Unavailable` → `Probing` → (`ClockOff` | `PowerOff` | `ResetSeq`) →
(`Ready` | `Failed(reason)`).

* Every state has a bounded timeout (`TouchInitConfig::timeout_ticks`) and the
  reset/chip-id path is bounded inside `Ft3658u::init` (5 polls x 200 ms).
* Clock and power enable requests go through the `TouchPower` trait. The
  default `RefusingPower` implementation returns `PowerError::Disabled` and
  performs no MMIO write.
* The real clock-write adapter (`GccTouchPower`, `platform/alioth/src/touch.rs`) is constructed only for
  `bmllm.touch=on` and is documented **UNVALIDATED**; it only writes documented
  GCC clock-enable votes/RCG root enable. PM8150A rails have no RPMh write
  implementation (`PowerError::Unsupported`), so a `PowerOff` state on
  `bmllm.touch=on` fails explicitly instead of guessing PMIC writes.
* `platform/alioth` treats every touch outcome as non-fatal: display and USB
  serial are initialised before the optional touch probe/init, and the result
  is only logged (and exposed for the TUI input backend).

## 4. Input backend interface (for Agent E / `crates/tui`)

`platform/alioth/src/touch.rs` exposes:

* `AliothTouchInput` implementing `platform_api::InputSource`
  (`poll(&mut self, sink: &mut dyn FnMut(InputEvent))`), emitting
  `platform_api::InputEvent::Touch` in framebuffer pixel coordinates through
  the shared `touch_transform::TouchTransform` (alioth 8640x19200 → 1080x2400).
* `touch::take_input() -> Option<AliothTouchInput>` hands the backend to the
  UI loop once (boot is single-threaded); `touch::init_state() -> TouchInit`
  reports the final init state. `KernelPlatform` has no input accessor yet:
  the UI integration (Agent E) calls `touch::take_input()` and feeds
  `InputSource::poll` into `tui::input::EventQueue` / `GestureRecognizer`.
  The controller is read by the timer tick, not by the UI loop (see
  `docs/input.md`, "Sampling on alioth"); `take_input` starts it. A timed-out
  read, or 250 failed reads in a row, disables touch (logged).
* Touch is `None`/`Unavailable` unless `bmllm.touch=on` was passed **and**
  `TouchInit::Ready` was reached; `bmllm.touch=probe` only logs the
  read-only register snapshot and leaves input unavailable.

## 5. Status summary

* Host-tested: FT3658U parser/CRC/report/multi-finger/release/malformed,
  coordinate transform portrait/edges/corners/clamp/rotations, mock SPI →
  `EventQueue` → `tui` input event, `TouchInit` state machine including
  refused clock/power and timeouts, probe register decoders.
* Source verified only: GENI SPI/TLMM MMIO sequences, GCC clock facts, DT
  address/clock/rail facts.
* Blocked on hardware / missing drivers: physical touch on alioth (ACK), GCC
  clock enable validation, RPMh/SPMI rails, interconnect votes, IRQ wiring.
* No workstream claim of `PHYSICAL VERIFIED`.

## 6. Host test evidence (this workstream)

* `cargo test -p input-drivers` (37 tests): report parsing (multi-finger,
  release, malformed/short/overlong, bad id), CRC retry/persistent failure,
  portrait transform corners/edges/clamp, mock SPI -> `EventQueue` ->
  `GestureRecognizer` tap and drag (second finger ignored), `TouchInit` state
  machine (refusal without writes, bounded attempts, timeouts, bus errors).
* `cargo test -p sm8250` (clock-vote bit math, probe decoders).
* `platform/alioth` builds and passes clippy for `aarch64-unknown-none`; the
  `on` path is not executable on host and is UNVALIDATED on hardware.

## 7. Physical bring-up (2026-12-16, owner-approved RAM-boot window)

Evidence: `benchmarks/results/alioth-baremetal/phase16-physical-2026-12-16/`
(`touch-final-boot.log`, `touch-final-taps.log`, earlier `touch-on-*.log`).
Only `fastboot boot` (RAM) was used; nothing was flashed.

| Dependency | What was needed on the phone | Status |
| --- | --- | --- |
| SE4 clocks | Vote QUPv3 wrap0 core (bit 8) and core_2x (bit 9) as well as m/s-AHB and S4 at `0x52008`; poll `CLK_OFF` but skip HWCG branches (s-AHB reports halted while hardware-gated). No RCG write (SE4 RCG is under hardware control, XO 19.2 MHz). | PHYSICAL VERIFIED (`se4_clocked=true`) |
| TLMM pins | Each pin is in one of three tiles (west `0x0f100000`, south `0x0f500000`, north `0x0f900000`); GPIO 8–11 north, 33/39 south. The flat `0x1000*pin` addressing was wrong. | PHYSICAL VERIFIED |
| SPI rate | SE4 parent is 19.2 MHz XO; the serial clock is divided from it (4.8 MHz, under the DT 6 MHz limit). | PHYSICAL VERIFIED |
| Rails | RPMh votes through the apps RSC (DRV 2, `0x18220000`, TCS offset `0xd00`, ACTIVE TCS 0) using cmd-db addresses (`ldoc10`, `ldoc1`): L10C 3000 mV, L1C 1800 mV, HPM, enable — the values the vendor DT requests. | PHYSICAL VERIFIED (`touch rails Ok`, chip answers) |
| Chip identity | `chip_id=0x5652`, firmware 29 | PHYSICAL VERIFIED |
| Report reads | One GENI command per 72-byte frame with both FIFOs serviced while it runs (splitting the frame across commands corrupted it). Reads on a TLMM-latched falling edge of GPIO 39 (INTR_CFG raw-status, no GIC delivery), while the line is low, or at 50 Hz. Until the first touch the chip answers with status-`0x01` frames; these are counted, not fatal. | PHYSICAL VERIFIED |
| UI by touch | Owner tapped through chat, benchmark, system, config and started a chat generation. | PHYSICAL VERIFIED |
| GIC interrupt delivery | Not used (polled latch). | Not implemented |
| Interconnect votes | Not voted; transfers work at 4.8 MHz without them. | Not implemented (works without) |
| Multi-finger / gestures on hardware | Single-finger taps verified; swipes and multi-touch not separately measured. | HOST TESTED only |
