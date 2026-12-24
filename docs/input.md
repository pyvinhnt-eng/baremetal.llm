# Input stack: touch, gestures, virtual keyboard, drivers (Agent C)

Scope: the platform-independent input stack in `crates/tui/src/input/`, the
QEMU `virt` virtio-input driver in `drivers/input/`, the alioth FocalTech
touchscreen driver and the SM8250 GENI SPI / TLMM GPIO crates in
`drivers/sm8250/`. The frozen `Gesture`, `UiAction` and `KeyCap` types in
`crates/tui/src/input/mod.rs` are unchanged; `App` was touched only at the
single keyboard integration point described below.

Verification levels (per `docs/ARCHITECTURE.md` §5):

| Area | Level actually verified |
|---|---|
| TUI queue/transform/gesture/keyboard/hwkeys | `HostDevelopment`: unit tests on the workspace host |
| virtio-mmio input driver | `HostDevelopment`: FDT parsing and event decoding; no QEMU runtime run |
| FT3658U report path | `HostDevelopment`: protocol/Crc/report decoding behind a mock SPI bus |
| GENI SPI / TLMM register code | **PHYSICAL VERIFIED** 2026-12-16 (`bmllm.touch=on`) |
| Physical alioth touch | **PHYSICAL VERIFIED** 2026-12-16: owner tapped through all TUI screens; see `docs/phase16/touch-support-matrix.md` §7. Retested 2026-12-22 after the pin driver change and the move to the timer tick: two-thumb typing, Stop, every page, with Qwen3.5 0.8B and Loyal 27B. On by default with `bmllm.mode=tui` since then |

## 1. TUI input stack (`crates/tui/src/input/`)

| File | Contents |
|---|---|
| `queue.rs` | `EventQueue<const N>`: fixed-capacity FIFO, no allocation on push |
| `transform.rs` | re-exports shared `TouchTransform` from `crates/touch-transform` |
| `gesture.rs` | `GestureRecognizer`, `GestureConfig`, synthetic-event tests |
| `keyboard.rs` | `VirtualKeyboard`: two layers, `KeyCap` output, hit testing |
| `hwkeys.rs` | physical key -> `UiAction` (secondary input path) |
| `mod.rs` | frozen `Gesture`, `UiAction`, `KeyCap` + module re-exports |

### Event queue

`push` appends into a fixed `[Option<InputEvent>; N]` ring and never allocates.
On overflow:

1. the oldest queued `Touch { phase: Move }` is evicted, so new motion and all
   already-queued Down/Up events survive;
2. if there is no Move, the oldest key event is evicted (keys are secondary);
3. if the queue holds only Down/Up, an incoming Move is dropped; an incoming
   Down/Up is also dropped and counted in `dropped()` because there is nowhere
   to store it. Capacity 64 (the QEMU board) is well above a realistic contact
   burst; the drop counter makes the pathological case observable.

`pop`, `peek`, `iter`, `len`, `clear` are O(1)/O(N) as appropriate. Tests cover
wraparound, partial drain, Move eviction, Down/Up preservation, key eviction and
the counting path.

### Coordinate transform

`TouchTransform` lives in the small shared `no_std` crate
`crates/touch-transform` (H-A4) and is re-exported unchanged by
`crates/tui/src/input/transform.rs`; `drivers/input` depends on the same crate
instead of keeping a second copy. It applies, per controller axis, inversion,
then optional axis swap, then scales to the native (unrotated) panel size,
then rotates into the framebuffer and clamps to `width-1`/`height-1`. Rotation
is the same convention as `platform_api::Rotation`:

| Rotation | native `(nx, ny)` -> framebuffer | framebuffer size |
|---|---|---|
| `R0` | `(nx, ny)` | `Nw x Nh` |
| `R90` | `(ny, Nw-1-nx)` | `Nh x Nw` |
| `R180` | `(Nw-1-nx, Nh-1-ny)` | `Nw x Nh` |
| `R270` | `(Nh-1-ny, nx)` | `Nh x Nw` |

Scaling uses `u64` intermediates and clamps inputs to the controller range.
Tests include all rotations, alioth 8640x19200 -> 1080x2400 (and rotated
2400x1080), swap/invert combinations, zero dimensions, out-of-range and
`i64::MIN/MAX` inputs.

### Gestures

`GestureRecognizer` consumes `platform_api::InputEvent::Touch` and tracks **slot
0 only**; `InputRouter` runs a second one for the other finger (see "Two thumbs
and key feedback"). Thresholds default to 12 px slop, 400 ms max tap, 500 ms long press,
100 ms long-press repeat and 40 ms debounce.

* **Tap**: Up within slop and max duration.
* **LongPress**: emitted from `tick(now_ns)` at 500 ms while held, then every
  100 ms until release. This repeat is what drives Backspace auto-repeat; the
  matching Up produces no Tap.
* **Drag**: first Move beyond slop emits `Drag` with deltas from the Down
  point; subsequent Moves emit incremental deltas; Up emits `DragEnd`.
* **Debounce**: duplicate Down while down, stray Up while up, and a Down within
  40 ms of an Up are ignored.

Tests feed synthetic sequences for every path, including timestamped long
presses, chatter, drag deltas and secondary-slot interference.

### Virtual keyboard

`VirtualKeyboard::new(rect)` lays out four rows in any rectangle (tested at
1080x288, 1024x288, 800x240 and 320x64). Two layers:

* Letters: `qwertyuiop` / `asdfghjkl` / Shift + `zxcvbnm` + DEL /
  `?123` + cursor-left + SPACE + cursor-right + ENTER.
* Numbers & punctuation: `1234567890-_`, `!@#$%^&*()[]`,
  `{};:'",./\<>`, `=+?|`~` + ABC + DEL + cursor-left + SPACE +
  cursor-right + ENTER.

Every printable ASCII character U+0020..=U+007E is reachable: letters
directly, uppercase through Shift, digits/punctuation on the `?123` layer, space
on both. Shift is one-shot; two Shift taps within 300 ms latch Caps Lock;
tapping Shift again clears it. `press_at(x, y, now_ns)` returns a `UiAction`.
`hit(x, y)` checks exact key rectangles first, then the nearest key within
`max(key_height/3, 4)` px so taps in the gaps still land. `keycaps()` returns
the current `&[KeyCap]` with `active` set for Shift/Caps and the active layer.
`long_press_at(x, y)` repeats Backspace while DEL is held.

Tests verify layout containment, all ASCII characters, one-shot/caps behavior,
layer switching, special keys, centre/edge/tolerance hit testing and rectangle
changes.

### Hardware keys

`hwkeys::map_key(key, pressed)` ignores releases and maps printable characters
to `Insert`, editing keys to their `UiAction`, volume up/down to
`ScrollUp`/`ScrollDown`, Escape to `Back`, and Power to `Cancel`. The helper
`power_action(engine_active)` chooses Cancel while a generation/benchmark runs,
otherwise Back (`map_key_with_context`). This is a secondary path; touch and the
virtual keyboard remain primary.

### App integration (single allowed edit)

`crates/tui/src/app.rs` now owns an optional `VirtualKeyboard`. On a Chat
layout it is created/re-fitted to `chat_rects.keyboard` and its `keycaps()` are
copied into the existing `App::keycaps` buffer (the external `set_keycaps` hook
still wins). A `Gesture::Tap` inside the keyboard rectangle is hit-tested by the
keyboard before screen buttons; the returned `UiAction` goes through
`App::on_action` and the key caps are refreshed (Shift/caps highlights). A
`Gesture::LongPress` over DEL calls `long_press_at`, giving Backspace repeat for
each repeat event from the recognizer. No other Agent B code was changed.

## 2. QEMU `virt`: virtio-mmio input (`drivers/input/src/virtio_input.rs`)

* Virtio-mmio **version 2 (modern)** transport, magic `0x74726976` ("virt"),
  device id 18 (input), status handshake (`ACKNOWLEDGE`, `DRIVER`,
  `FEATURES_OK`, `DRIVER_OK`), `VIRTIO_F_VERSION_1` negotiated from feature
  word 1 bit 0.
* Queue 0, power-of-two size up to 64, event buffers of 8 bytes.
* `fdt::find_virtio_mmio` walks the FDT structure block, tracks
  `#address-cells`/`#size-cells`, and returns the `reg` address of each
  `compatible = "virtio,mmio"` node, up to the caller's output length. QEMU
  `virt` exposes 32 slots at `0x0a00_0000 + 0x200 * n`.
* `VirtioInput::new(base, DmaMemory)` takes caller-provided DMA:
  `desc` (16 bytes/entry, 16-byte aligned), `avail` (`4 + 2*qsize`, 2-byte),
  `used` (`4 + 8*qsize`, 4-byte), `events` (`8*qsize`, 8-byte). All must be
  physically contiguous and identity-mapped (`VA == PA`); the driver keeps the
  slices alive in `_dma` and only uses raw pointers for the rings.
* `poll(now_ns, sink)` reads the used index once, consumes at most one queue of
  buffers, re-publishes each buffer to the avail ring, then notifies. No
  interrupt handler, no busy-wait (the only bounded polls are in the init
  handshake).
* `EventDecoder` maps:
  * `EV_ABS ABS_X/ABS_Y` and `ABS_MT_POSITION_X/Y` 0..=32767 through the
    shared `TouchTransform` (re-exported as `TabletTransform`; the driver
    provides `qemu_transform(w,h)` and `alioth_transform(w,h)` calibrations).
    Raw X/Y are stored and mapped together at `SYN_REPORT`, never axis by
    axis, so R90/R270 rotations are correct (H-N5).
  * `EV_KEY BTN_TOUCH` + `EV_SYN SYN_REPORT` into one Down/Move/Up sequence.
  * `EV_KEY` Linux key codes into `platform_api::Key`, with Shift/Caps for
    letters and the US number row, plus Enter, Backspace, Delete, arrows,
    Home/End/PageUp/PageDown, Tab, Escape, volume and power.

QEMU devices used conceptually:
`-device virtio-keyboard-device -device virtio-tablet-device` (two
`VirtioInput` instances, one per discovered slot). The transport is modern
virtio-mmio **version 2**; QEMU 11 needs
`-global virtio-mmio.force-legacy=false` so the mmio transports expose v2
(without it the constructor rejects `BadVersion(1)`). Runtime QEMU integration
is not done in this task; the host tests exercise FDT parsing, the modern
queue register offsets and the event decoder directly.

### DMA cache contract (H-S5)

`DmaMemory` (descriptors, avail ring, used ring, event buffers) must be
physically contiguous, identity-mapped and exclusively borrowed. On QEMU
`virt` the emulated DMA is coherent with Normal-WB RAM, so ordinary RAM works.
On real non-coherent DMA hardware the caller must map all four regions
**Normal-NC** (or otherwise clean descriptors/avail before notify and
invalidate used/events after observing a new used index); this driver performs
no D-cache clean/invalidate and exposes no cache hook.

## 3. Alioth touchscreen: verified hardware facts

Source of facts: read-only `adb` on the project phone (device serial redacted; no writes;
the phone was unplugged before this task finished) and the merged Phase 0
matrix `docs/hardware/alioth-capability-matrix.md`, `docs/hardware/
device-inventory.md`, `docs/hardware/raw/sysfs-touch.txt` and
`docs/hardware/raw/dt-key-facts.txt`.

| Property | Value | Evidence |
|---|---|---|
| Controller | FocalTech FTS SPI, application IC ID **0x5652**; FW 0x1d, Vendor 0x8d | `fts_driver_info`, Phase 0 raw sysfs |
| Marketing part | vendor source builds `_FT3658U` (0x3658D488) with chip-id pair 0x56/0x52; other projects call it FT8756/FT3658; exact marketing name **unresolved** | Xiaomi `focaltech_config.h`, `focaltech_common.h`; Phase 0 matrix |
| Bus | SPI (`spi1.0`, `focaltech@0`), bus `001c`, mode 0, 6 MHz max (`spi-max-frequency = 0x5b8d80`) | `/proc/bus/input/devices`, DTB |
| Controller window | GENI SE4 `qupv3_se4_spi` at **0x0099_0000** size 0x4000; wrapper `qupv3_0` at 0x009c_0000; SPI IRQ 605 (0x25d) | vendor DTB |
| Reset | TLMM **GPIO 33**, active-high pulse (vendor driver: low 1 ms, high, then 200 ms) | vendor DTB + `focaltech_core.c` |
| IRQ | TLMM **GPIO 39**, vendor driver requests falling edge/one-shot; `/proc/interrupts`: `msmgpio 39 Edge fts_ts`, Linux virq 395. **Not used by the polled driver.** | vendor DTB, `/proc/interrupts` |
| Supplies | `vdd` = PM8150A **L10** 3.0 V (3.0-3.3 V range); `vcc_i2c` = PM8150A **L1** 1.8 V fixed | vendor DTB regulator nodes |
| Coordinates | max 10 contacts; `display-coords = <0 0 0x21c0 0x4b00>` = 8640 x 19200 | vendor DTB, sysfs |
| Firmware | application firmware already resident; no FocalTech firmware file in `/vendor`; normal operation needs **no firmware download** | Phase 0 raw sysfs + vendor source |

SPI pins: GPIO 8/9/10 function `qup4` (6 mA), CS GPIO 11 function `qup4`
(16 mA, pull-up) per the vendor pinctrl nodes; `AliothTouch::new` programs these
through TLMM, along with reset GPIO 33 (output, pull-up) and IRQ GPIO 39 (input,
pull-up). The IRQ is left unused because the driver polls.

### FTS SPI frame

Vendor protocol (`focaltech_spi.c`, GPL-2.0, read as documentation only):

```
write: [addr, 0x00, len_hi, len_lo, 0,0,0, data...]
read : [addr, 0xA0, len_hi, len_lo, 0,0,0, data..., crc_lo, crc_hi]
```

CRC is the vendor's KERMIT-style CRC-16: reflected polynomial `0x8408`,
initial value `0xFFFF`, transmitted little-endian. `rx[3]` is the status byte;
bits 7 or 5 set means failure. Each frame is followed by at least 150 us of CS
high. This is implemented in `drivers/input/src/ft3658u.rs` behind the
`SpiBus` trait (`SpiBus::transfer` must own CS and the inter-frame delay).

### Report layout (register `0x01`, 63 bytes)

Point `i` starts at byte `2 + 6*i`:

| Byte | Bits |
|---|---|
| +0 | event [7:6] (0 down, 1 up, 2 contact), x[14:11] |
| +1 | x[10:3] |
| +2 | id [7:4], y[14:11] |
| +3 | y[10:3] |
| +4 | x[2:0] [7:5], y[2:0] [4:2], pressure [1:0] |
| +5 | area [7:4] |

Point count is `data[1] & 0x0F`. The vendor driver treats a `0x0F` count with
`0xFF` in bytes 2..6 as a lost-state sentinel; the driver returns
`BusError::Protocol`. Only the point with tracking id 0 is reported to the UI;
if it disappears while pressed, an Up is synthesised (vendor protocol-B slot
release). Other contacts are decoded but ignored.

The 63-byte layout is from the vendor source. Phase 0 notes a community report
of an aftermarket panel with a 62-byte report / missing CRC bytes; that variant
is **unverified** and not supported.

## 4. SM8250 GENI SPI / TLMM (`drivers/sm8250/`)

`geni_spi.rs`: polled FIFO master, no DMA/interrupts. It reads the QUP hardware
version and SE protocol, rejects non-SPI or FIFO-disabled engines, computes
FIFO depth/width from `SE_HW_PARAM_0`, programs 8-bit packing, mode 0,
word length, CS demux and (if `ser_clk_hz != 0`) the SE clock divider, then
transfers in `(tx_depth-1)` chunks while holding CS asserted across chunks.
Before any write, `GeniSpi::new` performs a read-only check of
`GENI_SER_M_CLK_CFG.SER_CLK_EN` (bit 0) and refuses with
`GeniError::ClockDisabled` if the SE master clock is not enabled (H-H4).
Every completion/error poll is bounded by `POLL_LIMIT = 2_000_000` iterations.
Register offsets are from mainline Linux v6.12 commit
`adc218676eef25575469234709c2d87185ca223a`:

* `include/linux/soc/qcom/geni-se.h` - common SE registers, CLK_SEL/CLK_DIV,
  M_CMD opcodes, IRQ bits, FIFO status bits.
* `drivers/soc/qcom/qcom-geni-se.c` - init order, packing algorithm,
  hardware-parameter decoding.
* `drivers/spi/spi-geni-qcom.c` - SPI-specific registers (`SE_SPI_CPHA/CPOL/
  DEMUX_SEL/TRANS_CFG/WORD_LEN/TX_TRANS_LEN/RX_TRANS_LEN`), CS assert/deassert
  opcodes, TX/RX FIFO handling.

`tlmm.rs`: GPIO subset with one 0x1000-byte block per pin, CTL mux/pull/drive/
output-enable, IO input/output bits, INTR_CFG trigger/target. Offsets from
mainline `drivers/pinctrl/qcom/pinctrl-sm8250.c` and
`drivers/pinctrl/qcom/pinctrl-msm.{c,h}`. The driver configures the SPI signal
pins, CS, reset and IRQ but does **not** manage clocks, bus votes or PMIC
rails.

Host tests pin the pure math (clock divider, packing words, pull bits, register
field positions, pin bounds); MMIO code is compile-checked only.

## 5. Integration path

A future board bring-up would:

1. enable the QUPv3 SE4 `se-clk`, `m-ahb`, `s-ahb` clocks and the QUP
   interconnect votes (GCC + interconnect drivers);
2. enable PM8150A L10 (3.0 V) and L1 (1.8 V) through RPMh regulators;
3. call `AliothTouch::new(display_w, display_h, ser_clk_hz)` and
   `init(&mut delay)` (reset/chip-id), then `poll(now_ns, sink)` from the UI
   loop; feed the resulting events to `GestureRecognizer`/`App`;
4. optionally move from polling to GPIO 39 interrupts (the TLMM driver can
   configure a falling/level trigger, but no GIC mapping is wired yet).

For QEMU: discover the virtio slots from the DTB with `find_virtio_mmio`, skip
non-input devices (the constructor returns `VirtioError::NotInput`), allocate
the four DMA regions, construct `VirtioInput`, call
`set_transform(qemu_transform(w, h))`, and poll.

### Sampling on alioth (timer tick)

The controller reports only its current state, so reading it from the UI loop
lost taps made while a token was being computed. After init, the 100 Hz timer
tick on core 0 (`touch::on_tick`, last after heat, failsafe, cpufreq and USB)
owns the SPI engine and touch pins:

* it reads on a latched edge, a low report line, or every 20 ms;
* events are stamped with the time of the read and queued in a 256-entry
  lock-free ring (`drivers/input/src/ring.rs`). Move events are refused once
  the ring is half full; Down and Up stay paired;
* one read is limited to 2 ms. A timeout disables touch at once, 250 failed
  reads in a row also do; the kernel carries on;
* the tick never prints. The UI loop prints the recorded errors and a
  `BMLLM: TUI TOUCH` counter line (at most every 5 s);
* the UI loop drains the ring up to each Up and redraws before the next one.

The tick path was tested on the host with a mock chip; it has **not** run on the
phone yet.

### Stop during a slow answer

With touch on, the engine step asks between model layers whether a tap on the
Stop button is queued (`InputRouter::queued_tap_in`, using the current hit
rectangle; other input stays queued in order). A prompt being processed is
dropped, as before. A reply being generated is kept without processing
anything again: the token being computed is finished, so that the model state
stays usable, and then neither shown nor kept, and the two to four tokens that
close the turn go in front of the next prompt. The same is done for a Stop
between tokens when a token takes over 150 ms. No second state buffer and no
work per token. A safety stop still abandons the step between layers.

A prompt step is 32 tokens. For a model whose last measured time per token,
scaled by the prime core's clock now, would make that pass 1 s it is fewer, in
multiples of 8; a large model with nothing measured yet starts at 8. The target
is 1 s and the floor of 8 wins over it: fewer tokens cost more each (tq1probe:
3 tokens as 2+1 take longer than 4), so a very slow model's steps stay past
1 s. Only steps of 8 or more are measured. The phone time of a Loyal step has
not been measured with this. Input other than Stop waits for the step to end. While a prompt needs
more than one step, or the model is slow enough for bounded steps, the line
above the composer says `Reading your message 32/55`, and it is drawn before
the step it describes starts. An earlier 2/4/8 ramp applied to every model
was removed: on the phone the first token took 2.3-2.9 s instead of 0.3-1.2 s.
That log does not settle why. The brake engaged during the first two of those
prompts, which left row 0 until the next poll (now taken between layers), but
the third had no brake before its first token; its clocks were still climbing
from an earlier cap.
`BMLLM: TUI PREFILL` logs the time of each prompt step. `BMLLM: TUI TOUCH stop_delay_ms=` is the time from the
release of the tap to the engine being idle.

### Two thumbs and key feedback

The driver reports tracking ids 0 and 1 as slots 0 and 1. A finger that goes
down on the on-screen keyboard lights its key at once and enters it on release,
whatever the hold time; a second finger enters the held key first (rollover). A
slide of up to a third of a key height stays on the key. Backspace repeats as
before. Outside the keyboard the second finger can only tap. The tap tolerance
follows the panel width (20 px on 1080); Clear, Reboot, Select and the storage
clear buttons keep the earlier 12 px and their confirmation.

A bounce (the same contact back on the same spot within 40 ms of leaving a
key) is ignored. The other thumb is never held to that window.

### Glide after a flick

A flick (released at over 2000 px/s; a slower drag stops with the finger) lets the
conversation, System or Benchmark list carry on and slow to a stop, in whole
text lines as before. A new touch or a page change stops it. While the model is
answering it redraws at most every 150 ms, and a long step never becomes one
long jump.

### No flashing on redraw (alioth)

A redraw clears its rectangle before drawing the text. On alioth the app draws
into a RAM buffer the size of the panel (about 10 MB, allocated once before a
model is loaded) and copies only rows that changed to the screen, so the
cleared state is never visible. If the allocation fails it draws directly. The
System page redraws when a shown value changes, checked every telemetry refresh
(500 ms by default); an idle page redraws only its status bar.

### Config taps

A tap or key on a Config control changes the shown value at once and says
`applying...`; the engine is reconfigured once, 500 ms after the last tap, or
when leaving the page, sending a prompt or starting a benchmark. A rebuild takes
long and taps made during it are queued, so applying each one stalled the screen
for seconds.

### Waiting between answers

A prompt entered during the pacing interval (or a cool-down) is kept in the
composer, and a line above it counts down the seconds until it is sent. Stop or
Escape drops the queued send. The pacing and temperature rules are unchanged.

## 6. Physical blockers (stated precisely)

* **Clocks (H-H4)**: the vendor DTB requests `clock-names = "se-clk",
  "m-ahb", "s-ahb"` with GCC clock ids `0x60`, `0x84`, `0x85` for SE4. This
  project has no GCC clock-controller driver or RCG/DFS programming; without
  them the GENI SE never leaves reset and register accesses may hang the bus.
  `GeniSpi` never enables clocks. It takes `ser_clk_hz` from the caller and can
  leave `SE_GENI_CLK_SEL` untouched (`ser_clk_hz = 0`), which only works if
  firmware/bootloader already enabled and clocked SE4 (unverified for a
  RAM-only `fastboot boot`). `GeniSpi::new` reads
  `GENI_SER_M_CLK_CFG.SER_CLK_EN` and returns `GeniError::ClockDisabled` if the
  bit is clear; a set enable bit still does not prove the parent clock source
  and QUP interconnect votes are actually running.
* **Regulators**: touch `vdd` (PM8150A L10, 3.0 V) and `vcc_i2c` (PM8150A L1,
  1.8 V) are RPMh-controlled PMIC rails. No RPMh/SPMI regulator driver exists
  here, so the controller cannot be powered by this code alone.
* **Interconnect**: QUP core/config/memory votes are required for reliable SE
  operation; no interconnect driver is present.
* Consequently the FT3658U/GENI path is **implemented and host-tested but not
  hardware-run**. Firmware download is *not* one of the blockers: the app
  firmware is resident and no vendor blob is needed for normal touch.
* Phase 12 thermal safety (read-only TSENS v2, `ThermalGate`, EPSS frequency
  caveats) is documented in `docs/thermal.md`; it does not change the touch
  clock/regulator blockers above.

## 7. Quality gate (commands actually run)

Host (Apple M5, macOS Darwin 25.6.0 arm64, rustc 1.94.1):

```
cargo test -p tui                      # 64 passed, 0 failed
cargo test -p touch-transform          # 11 passed, 0 failed
cargo test -p input-drivers -p sm8250  # 20 + 13 passed, 0 failed
cargo clippy -p tui -p input-drivers -p sm8250 --all-targets --no-deps -- -D warnings
cargo build --release --target aarch64-unknown-none -p tui -p touch-transform -p input-drivers -p sm8250
```

`cargo clippy --workspace --all-targets -- -D warnings` is clean after the
integration merge, and `cargo test --workspace` passes. The
`aarch64-unknown-none` release build of `tui`, `input-drivers` and `sm8250`
passes.

## 8. References

* Virtual I/O Device (VIRTIO) 1.2: virtio-mmio transport and input device.
* QEMU v9.2.0 (`ae35f033b874c627d81d51070187fbf55f0bf1a7`),
  `hw/virtio/virtio-mmio.c`, `hw/input/virtio-input*.c` (GPL-2.0, read as
  documentation only).
* Linux v6.12 (`adc218676eef25575469234709c2d87185ca223a`):
  `include/linux/soc/qcom/geni-se.h`, `drivers/soc/qcom/qcom-geni-se.c`,
  `drivers/spi/spi-geni-qcom.c`, `drivers/pinctrl/qcom/pinctrl-msm.{c,h}`,
  `drivers/pinctrl/qcom/pinctrl-sm8250.c` (GPL-2.0, read as documentation;
  no code copied).
* Xiaomi `alioth-r-oss` kernel `2fdca387269615872d4ff798e8da7d33345c1338`:
  `drivers/input/touchscreen/focaltech_spi/*` (GPL-2.0, read as documentation;
  no code copied), `arch/arm64/configs/vendor/alioth_user_defconfig`.
* Vendor DTB captured read-only from the device (`/sys/firmware/fdt`, decoded
  with `dtc`), plus Phase 0 `docs/hardware/raw/*`.
* Phase 0 report: `docs/hardware/alioth-capability-matrix.md` §4 and
  `docs/hardware/device-inventory.md` §5.
