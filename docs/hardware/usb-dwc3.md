# alioth USB device-mode CDC-ACM research note (Phase 16)

Status: sections 1–7 are the Phase 0/16 research note (external references and
design assumptions); the implementation is `crates/usb-acm` (host-tested
protocol core) and `platform/alioth/src/usb/` (DWC3 hardware layer, opt-in
`bmllm.usb=acm`), built by `tools/alioth-bootimg.sh --dtb <dtb> --cmdline
'bmllm.stage=2 bmllm.mode=infer bmllm.usb=acm bmllm.smmu=usb-bypass
bmllm.failsafe=reset bmllm.wdt=on bmllm.deadline=300'`. The console path was
exercised on the phone on 2026-12-16 with `bmllm.smmu=usb-bypass`: host
enumeration and console output are committed in
`docs/hardware/alioth-first-boot.md` and
`benchmarks/results/alioth-baremetal/2026-12-16-usb-acm/`. Disconnect
re-registration, overflow recovery and TX/RX ring bounds are HOST TESTED only;
hardware edge cases still need a device window. The description below remains
the design record.

## 1. Hardware facts (from the live DT)

Read from the git-ignored `target/alioth/alioth-sanitized.dts` (never commit the
DTB/DTS) and `docs/hardware/alioth-capability-matrix.md` §6:

| Item | Value |
|---|---|
| Wrapper | `ssusb@a600000`, compatible `qcom,dwc-usb3-msm`, `reg = <0xa600000 0x100000>`, `dr_mode = "drd"` |
| Core | child `dwc3@a600000`, compatible `snps,dwc3`, `reg = <0xa600000 0xd93c>`, **`maximum-speed = "high-speed"`** (USB 2.0 only) |
| HS PHY | `hsphy@88e3000` (`qcom,usb-hsphy-snps-femto`), reg `<0x88e3000 0x110, 0x88e2000 0x04>` |
| SS PHY | `ssphy@88e8000` (`qcom,usb-ssphy-qmp-dp-combo`), status disabled in DT; not used |
| DMA coherency | **No `dma-coherent` property** on the wrapper/core. DMA buffers must be mapped Normal-NC or explicitly cleaned/invalidated |
| Wrapper clocks/resets | `core_clk`, `iface_clk`, `bus_aggr_clk`, `utmi_clk`, `sleep_clk`, `xo`; `core_reset`; `USB3_GDSC-supply`; HS PHY regulators/ref clock |
| Existing owner | Android UDC `a600000.dwc3` is active (`state=configured`, `function=g1`, `current_speed=high-speed`) |

The wrapper uses a Qualcomm IOMMU (`iommus = <... 0x00 0x00>`). We do not
program the SMMU or any IOMMU context. The assumption is that the bootloader's
identity/CPU physical addressing for the DWC3 DMA master remains usable in the
same way the external alioth projects observe; e.g. HakiOS's loader drives this
controller bare-metal at `0xa600000` without an SMMU driver. **Unverified on
our boot path**: if the SMMU is left translating by ABL, verbatim DMA addresses
will fault. Diagnostic symptom would be: controller registers respond
(`GSNPSID` valid) but no events/transfers, or event buffer overflow/halt.

### 1.1 Assumption: reuse ABL's clock/PHY state

ABL's fastboot uses this controller in device mode right before `fastboot boot`;
USB disconnects 4–7 s after the jump (ABL jumped to our kernel), which suggests
ABL stopped the controller (`DCTL.RUN_STOP=0`) but very likely left clocks, GDSC,
HS PHY and regulators enabled. **Design assumption to verify on hardware: reuse
ABL's clock/PHY state; do not program GCC clocks, GDSCs, RPMh or PMIC
regulators.** We do not touch `0x88e3000` (HS PHY), GCC, GDSC, SMMU or PMIC.
We also do not write Qualcomm wrapper scratch registers; the only DWC3 core-level
PHY control we touch is `GUSB2PHYCFG(0)` bits `SUSPHY`/`ENBLSLPM` while issuing
endpoint commands (see §3).

If the clocks are actually gated off, reads of the core register window return
`0xffffffff` or `0x00000000` (or bus timeouts); the first boot diagnostic dump
of `GSNPSID`, `GCTL`, `DCFG`, `DCTL`, `DSTS`, `GUSB2PHYCFG` is therefore printed
to the screen console before any register write, so the first boot is
diagnostic even if enumeration fails.

## 2. DWC3 register map used

Offsets are from the DWC3 core base `0xa600000`. These match the Synopsys
DesignWare Core USB3 databook register layout and are the same offsets used by
the public Linux `drivers/usb/dwc3` and U-Boot/HakiOS references (read as
documentation only; see `docs/provenance.md`). All accesses are 32-bit
little-endian MMIO, mapped Device-nGnRE.

### 2.1 Global registers

| Register | Offset | Use |
|---|---|---|
| `GSBUSCFG0/1` | `0xc100`/`0xc104` | read-only diagnostic (we leave AXI/bus config from ABL) |
| `GCTL` | `0xc110` | `PRTCAPDIR` bits [13:12]: `2` = device; bit 11 `CORESOFTRESET`; bit 1 `GBLHIBERNATIONEN` |
| `GSTS` | `0xc118` | read-only diagnostic (`CURMOD` bits [1:0], IP bits) |
| `GSNPSID` | `0xc120` | ID: upper 16 bits `0x5533` (DWC_usb3) or `0x3331` (DWC_usb31), low 16 revision (e.g. `0x5533330a`) |
| `GHWPARAMS0` | `0xc140` | mode (`bits[2:0]`: 0 gadget, 1 host, 2 DRD), MDWIDTH [15:8], SDWIDTH [23:16] |
| `GHWPARAMS1` | `0xc144` | number of event/interrupter buffers `bits[20:15]` (`EN_PWROPT` [25:24]) |
| `GHWPARAMS3` | `0xc14c` | SSPHY/HSPHY/FSPHY interface and endpoint counts: `NUM_EPS` bits [17:12], `NUM_IN_EPS` bits [22:18], `HSPHY_IFC` bits [3:2] (`1`=UTMI, `3`=UTMI/ULPI) |
| `GHWPARAMS4` | `0xc150` | read-only diagnostic |
| `GHWPARAMS6/7` | `0xc158`/`0xc15c` | `EN_FPGA`; `RAM1_DEPTH`/`RAM2_DEPTH` (TX FIFO depth) |
| `GUSB2PHYCFG(n)` | `0xc200 + 4n` | `SUSPHY` bit 6, `ENBLSLPM` bit 8, `ULPI_UTMI` bit 4, `PHYIF` bits [4:3], `USBTRDTIM` bits [13:10], `PHYSOFTRST` bit 31; one USB2 port on alioth (`n=0`) |
| `GUSB3PIPECTL(n)` | `0xc2c0 + 4n` | not used (high-speed only) |
| `GTXFIFOSIZ(0)` | `0xc300` | TX FIFO depth/start address (read diagnostic) |
| `GRXFIFOSIZ(0)` | `0xc380` | RX FIFO depth (read diagnostic) |
| `GEVNTADRLO(n)` | `0xc400 + 0x10n` | event buffer base low 32 bits |
| `GEVNTADRHI(n)` | `0xc404 + 0x10n` | event buffer base high 32 bits |
| `GEVNTSIZ(n)` | `0xc408 + 0x10n` | event buffer size low 16 bits; bit 31 `INTMASK` (we set it to 1 to mask IRQ, polled operation) |
| `GEVNTCOUNT(n)` | `0xc40c + 0x10n` | bytes of pending events in bits [15:2] (`0xfffc`); bit 31 `EHB`; write back the number of bytes consumed (4 per event) to clear |

### 2.2 Device registers

| Register | Offset | Use |
|---|---|---|
| `DCFG` | `0xc700` | `DEVSPD` bits [2:0] = `0` (high-speed 2.0); `DEVADDR` bits [10:3] (`addr << 3`); `LPM_CAP` bit 22; `NUMP` bits [21:17] (we leave unless clearing) |
| `DCTL` | `0xc704` | `RUN_STOP` bit 31 (`1` = run, `0` = stop); `CSFTRST` bit 30 (core soft reset, self-clearing); `TSTCTRL` bits [4:1] |
| `DEVTEN` | `0xc708` | device event enables: `DISCONNEVTEN` bit 0, `USBRSTEN` bit 1, `CONNECTDONEEN` bit 2, `ERRTICERREN` bit 9, `EVNTOVERFLOWEN` bit 11 (we do not enable SOF/suspend interrupts) |
| `DSTS` | `0xc70c` | `CONNECTSPD` bits [2:0] (`0`=HS, `1`=FS); `DEVCTRLHLT` bit 22; `COREIDLE` bit 23; `USBLNKST` bits [21:18]; `SOFFN` bits [16:3] |
| `DGCMDPAR` | `0xc710` | generic command parameter |
| `DGCMD` | `0xc714` | generic command (not used in the basic path) |
| `DALEPENA` | `0xc720` | bit per physical endpoint (see §2.4); write `0x3` for EP0 out/in before enumeration, `0x3b` (`bits 0,1,3,4,5`) when configured |
| `DEPCMDPAR2(n)` | `0xc800 + 0x10n` | endpoint command parameter 2 |
| `DEPCMDPAR1(n)` | `0xc804 + 0x10n` | endpoint command parameter 1 |
| `DEPCMDPAR0(n)` | `0xc808 + 0x10n` | endpoint command parameter 0 |
| `DEPCMD(n)` | `0xc80c + 0x10n` | endpoint command (see §2.5) |

### 2.3 Minimal init sequence (device mode, polled, high-speed)

1. Read and print the diagnostic dump (`GSNPSID`, `GHWPARAMS0..3`, `GCTL`,
   `DCFG`, `DCTL`, `DSTS`, `GUSB2PHYCFG(0)`, `GEVNTCOUNT(0)`, `DALEPENA`).
2. Validate `GSNPSID` upper half is `0x5533` or `0x3331` and `GHWPARAMS1`
   interrupter count is `1..=32`; otherwise report a clear init failure.
3. Stop the device side: clear `DCTL.RUN_STOP`; poll `DSTS.DEVCTRLHLT` with a
   bounded timeout, draining every interrupter's `GEVNTCOUNT`/`GEVNTSIZ` as in
   the HakiOS reference so a previous USB owner's pending events cannot hang
   the halt.
4. Core soft reset limited to the DWC3 core: set `DCTL.CSFTRST`, poll until it
   self-clears. No GCC reset, no wrapper reset, no PHY reset, no GDSC.
5. Disable interrupts/endpoints (`DEVTEN=0`, `DALEPENA=0`), disable and clear
   all event rings (`GHWPARAMS1` interrupter count), zero the DMA pool, and
   point ring 0 at the 4 KiB event buffer (`GEVNTADRLO/HI`, `GEVNTSIZ =
   4096 | INTMASK`).
6. Set `GCTL.PRTCAPDIR = DEVICE (2)` (clear `GBLHIBERNATIONEN`), set
   `DCFG.DEVSPD = HIGHSPEED (0)` and `DEVADDR = 0`, clear `LPM_CAP`.
7. Enable `DEVTEN` bits for disconnect, reset, connect-done, erratic error and
   event overflow.
8. `DEPSTARTCFG` with parameter 0 on endpoint 0; configure physical endpoints
   0 (EP0 out control, 64), 1 (EP0 in control, 64), 3 (EP1 IN interrupt, 16),
   4 (EP2 OUT bulk, 512), 5 (EP2 IN bulk, 512) with `DEPCFG` and
   `DEPXFERCFG(1)`; enable `DALEPENA = 0x3` (EP0 out/in only).
9. Set `DCTL.RUN_STOP = 1`; poll events (no IRQ wiring). The host sees connect
   and sends a bus reset; handle device events and arm the EP0 SETUP TRB on
   `CONNECTDONE`.

`GUSB2PHYCFG(0)`: for high-speed endpoint commands the databook requires
`SUSPHY` and `ENBLSLPM` clear while the command is issued; the driver saves,
clears and restores those bits around each endpoint command (as the Linux and
HakiOS references do). No PHY register at `0x88e3000` is written.

### 2.4 Physical endpoint numbering

DWC3 USB endpoint `n` maps to physical endpoint `(n << 1) | dir` where `dir=1`
for IN. Physical index 0/1 are the bidirectional control endpoint 0
(OUT/IN), 2/3 are USB endpoint 1 OUT/IN, 4/5 are USB endpoint 2 OUT/IN.
`DEPCFG` parameter 1 carries the physical endpoint number in bits [29:25];
TX FIFO number is `physical >> 1` in parameter 0 bits [21:17] for IN
endpoints.

## 3. Endpoint commands (`DEPCMD`)

`DEPCMD(n)` bits: command type bits [3:0], `CMDIOC` bit 8, `CMDACT` bit 10,
`HIPRI_FORCERM` bit 11, command status bits [15:12], command parameter bits
[31:16]. `PAR0/1/2` hold the 3 x 32-bit parameters. Issuing: write PAR0..2,
write `DEPCMD = cmd | CMDACT`, poll `CMDACT` until 0 (bounded), check status
`(value >> 12) & 0xf == 0`. For `STARTTRANSFER`, capture the transfer resource
index `(value >> 16) & 0x7f` into the endpoint's software state (used for
`ENDTRANSFER`/`UPDATETRANSFER`).

| Command | Value | Parameters |
|---|---|---|
| `DEPSTARTCFG` | `0x09` | param0 = transfer resource index (`0` resets all endpoint resources; `2` resets non-control endpoints, used at SET_CONFIGURATION) |
| `DEPCFG` (`SETEPCONFIG`) | `0x01` | param0: `EP_TYPE` bits [2:1] (`0` control, `2` bulk, `3` interrupt), `MAX_PACKET_SIZE` bits [13:3], `FIFO_NUMBER` bits [21:17] for IN, action bits [31:30] (`0` init, `2` modify, `1` restore); param1: `XFER_COMPLETE_EN` bit 8, `XFER_NOT_READY_EN` bit 10, `BINTERVAL_M1` bits [23:16] (interrupt), `EP_NUMBER` bits [29:25]; param2: 0 |
| `DEPXFERCFG` (`SETTRANSFRESOURCE`) | `0x02` | param0 = number of transfer resources (`1`) |
| `DEPSTRTXFER` (`STARTTRANSFER`) | `0x06` | param0 = TRB address high 32, param1 = TRB address low 32 |
| `DEPENDXFER` (`ENDTRANSFER`) | `0x08` | param0/1 = 0; param2? command parameter bits [22:16] = resource index; `HIPRI_FORCERM` bit 11. For DWC_usb31 use the documented no-IOC wait (~1 ms) instead of polling `CMDACT` |
| `DEPCSTALL` (`SETSTALL`) | `0x04` | none (used on EP0 to stall malformed setup) |
| `DEPCLRSTALL` (`CLEARSTALL`) | `0x05` | none (used for `CLEAR_FEATURE(ENDPOINT_HALT)`) |
| `DEPUPDXFER` | `0x07` | resource index in command param; not needed because we use one TRB per transfer and a fresh `STARTTRANSFER` |

`DEPCFG` action at connect-done is `MODIFY (2 << 30)` for already-initialized
endpoints; at SET_CONFIGURATION we re-initialize the non-control endpoints
(action `INIT`, keeping the allocated resource) so the data toggle resets to
DATA0 (same approach as the HakiOS reference, which fixed a real data-toggle
bug on alioth). With `DEPCFG` action INIT, issue `DEPXFERCFG(1)` as well.

## 4. Event buffer

- One event ring (ring 0) at a 4 KiB-aligned physical address inside the
  Normal-NC DMA pool, size 4096 bytes, `GEVNTSIZ = 4096 | (1 << 31)` so the
  event interrupt is masked (polled operation).
- `GEVNTCOUNT(0) & 0xfffc` gives pending bytes; software consumes 4 bytes per
  event and writes `4` back to `GEVNTCOUNT(0)` for each consumed event
  (w1c-style decrement). Software must keep the read offset modulo the ring
  size. If count > buffer size, treat the ring as overflowed/reset.
- Event word (one little-endian u32 per event). Decoding is host-tested in
  `crates/usb-acm/src/event.rs`:
  - **Endpoint event**: bit 0 = `0`; bits [5:1] physical endpoint number;
    bits [9:6] endpoint event (`1` XferComplete, `2` XferInProgress,
    `3` XferNotReady, `4` RxTxFifoEvt, `6` StreamEvt, `7` EpCmdComplete);
    bits [11:10] reserved; bits [15:12] status; bits [31:16] parameters.
    - XferComplete status bits: bit 0 bus error, bit 1 short packet, bit 2
      IOC, bit 3 LST.
    - XferNotReady status: `1` = control DATA phase, `2` = control STATUS
      phase (`bit 3` = transfer active).
  - **Device event**: bit 0 = `1`, bits [7:1] = `0` (device event type
    field), bits [11:8] = event code (`0` disconnect, `1` USB reset,
    `2` connect done, `3` link status change, `4` wakeup, `6` EOPF/suspend,
    `7` SOF, `9` erratic error, `10` cmd complete, `11` event overflow,
    `12` vendor test), bits [24:16] `event_info`.
  - E.g. raw `0x00000101` is USB reset; raw `0x00000042` is endpoint 1
    XferComplete with status 0.

## 5. TRB format

16 bytes, little-endian, at a 16-byte-aligned address in the Normal-NC DMA
pool:

| Offset | Field | Meaning |
|---|---|---|
| 0x00 | `bpl` | buffer pointer low 32 bits (physical address) |
| 0x04 | `bph` | buffer pointer high 32 bits |
| 0x08 | `size` | bits [23:0] transfer length (or residual on completion); bits [25:24] PCM1; bits [31:28] TRB status (`0` OK, `2` SETUP_PENDING, `4` XFER_IN_PROG) |
| 0x0c | `ctrl` | `HWO` bit 0, `LST` bit 1, `CHN` bit 2, `CSP` bit 3, `TRBCTL` bits [9:4], `ISP_IMI` bit 10, `IOC` bit 11, `SID_SOFN` bits [31:14] |

TRB types (`TRBCTL` field): `NORMAL`=1, `CONTROL_SETUP`=2, `CONTROL_STATUS2`=3
(2-stage status, no data phase), `CONTROL_STATUS3`=4 (3-stage status),
`CONTROL_DATA`=5, `ISOCH_FIRST`=6, `ISOCH`=7, `LINK`=8.

A single TRB per physical endpoint (one 64-byte slot each in the DMA pool) is
sufficient for this polled design: every transfer writes `bpl/bph/size/ctrl`
including `HWO|LST|ISP_IMI|IOC`, a barrier, then issues `DEPSTRTXFER` with the
TRB address. Buffer regions are separate 4 KiB slots per endpoint in the same
DMA pool. The DMA pool is mapped **Normal-NC**, so no `dc civac` is required
for these buffers (we still issue `dmb ish`/`dsb ish` via atomics around TRB
publication and event reads). `bpl/bph` are CPU physical addresses equal to
the pool's identity VA because the stage-2 alias map is identity VA==PA.

## 6. EP0 control flow

The DWC3 gadget side does not auto-handle standard requests; software drives
the control transfer TRBs. Polled state machine in the usb-acm core
(`crates/usb-acm/src/control.rs`) + hardware endpoint stage machine
(`platform/alioth/src/usb/dwc3.rs`):

1. At `CONNECTDONE` (speed must be HS or FS; alioth is HS), configure EP0/1
   and the data/notification endpoints (`DEPCFG` modify) and arm a
   `CONTROL_SETUP` TRB of 8 bytes on physical EP0 (OUT).
2. Host sends SETUP -> XferComplete on EP0 with residual 0 -> read the 8-byte
   setup packet from EP0's buffer -> `usb-acm` parses and validates it and
   fills its reply buffer.
3. Three outcomes:
   - **Data IN** (`GET_DESCRIPTOR`, `GET_STATUS`, `GET_LINE_CODING`, ...):
     wait for `XferNotReady(ep1, status=CONTROL_DATA)`, arm `CONTROL_DATA` on
     EP1 (IN) with the reply length; on XferComplete (residual 0) wait for
     `XferNotReady(ep0, status=CONTROL_STATUS)`, arm `CONTROL_STATUS3` on EP0
     with length 0.
   - **Data OUT** (`SET_LINE_CODING`, 7 bytes): wait for
     `XferNotReady(ep0, status=CONTROL_DATA)`, arm `CONTROL_DATA` on EP0 with
     **64 bytes** (wMaxPacketSize; the DWC3 OUT control path is queued
     maxpacket-aligned and the residual tells how many bytes arrived), on
     XferComplete check residual == `64 - 7` and feed the 7 bytes to the core,
     then wait for `XferNotReady(ep1, status=CONTROL_STATUS)`, arm
     `CONTROL_STATUS3` on EP1 with length 0.
   - **No data** (`SET_ADDRESS`, `SET_CONFIGURATION`,
     `SET_CONTROL_LINE_STATE`, `SET_INTERFACE`, `CLEAR_FEATURE`, ...):
     perform the side effect (`DCFG.DEVADDR`, endpoint config, clear stall)
     and wait for `XferNotReady(ep1, status=CONTROL_STATUS)`, arm
     `CONTROL_STATUS2` on EP1 with length 0.
   - **Malformed / unsupported**: `SETSTALL` (`DEPCSTALL`) on EP0 and re-arm
     the EP0 `CONTROL_SETUP` TRB.
4. On status-stage XferComplete: reset protocol state to SETUP and arm a new
   `CONTROL_SETUP` TRB on EP0.
5. `XferComplete` TRB status `SETUP_PENDING` (a new SETUP arrived while a data
   TRB was pending): re-arm `CONTROL_SETUP` and return to the setup phase.
6. `SET_ADDRESS`: validate `wValue <= 127`, `wIndex == 0`, `wLength == 0`;
   write `DCFG.DEVADDR = value << 3`; status stage is IN. The core latches the
   new address after the status stage; bus reset clears `DEVADDR` to 0.
7. Bus reset (`device event 1`): clear configured state and DTR, reset
   protocol state, reset `DCFG.DEVADDR` to 0, disable non-control endpoints
   (`DALEPENA = 0x3`), end any active data/status transfer on EP0/1, and keep
   an already-armed EP0 SETUP TRB armed across the reset (the HakiOS reference
   observed that re-arming a still-armed SETUP yields a command failure
   `0x1006` on alioth after suspend/reset). `CONNECTDONE` arms SETUP only if
   it is not already armed.

## 7. CDC-ACM descriptors and class requests

Test identity **only** (not a production assignment): VID `0x1209`
(pid.codes), PID `0x0001` (documented test PID). Strings: manufacturer
`baremetal.llm`, product `BMLLM alioth CDC-ACM`, serial `alioth-acm-0001`.
The descriptor builder in `crates/usb-acm/src/descriptors.rs` builds:

- **Device descriptor** (18 bytes): `bcdUSB=0x0200`, `bDeviceClass=0xEF`,
  `bDeviceSubClass=0x02`, `bDeviceProtocol=0x01` (Misc / Common Class / IAD,
  as required by the USB IAD ECN when an IAD is present), `bMaxPacketSize0=64`,
  VID/PID, `bcdDevice`, string indices 1/2/3, `bNumConfigurations=1`.
- **Device qualifier** (10 bytes, HS-capable): `bcdUSB=0x0200`,
  class/subclass/protocol 0, maxpkt0 64, numconfigs 1, reserved 0.
- **Configuration descriptor** (`wTotalLength=75`): config header (9:
  2 interfaces, value 1, bus-powered `0x80`, 100 mA), **IAD** (8: first
  interface 0, interface count 2, class 0x02 CDC, subclass 0x02 ACM, protocol
  0x01 AT), communication interface 0 (9: 1 endpoint, class 0x02 subclass
  0x02 protocol 0x01), CDC header functional (5: `05 24 00 10 01`, bcdCDC
  1.10), call-management functional (5: `05 24 01 00 01`), ACM functional
  (4: `04 24 02 02`, supports line coding/control line state), union
  functional (5: `05 24 06 00 01`), notification endpoint 0x81 interrupt 16
  bytes interval 10, data interface 1 (9: 2 endpoints, class 0x0A), bulk OUT
  endpoint 0x02 (7) and bulk IN endpoint 0x82 (7) both bulk with
  `wMaxPacketSize=512` at high speed (`64` in the other-speed/FS descriptor),
  bInterval 0. (Count: 9+8+9+5+5+4+5+7+9+7+7 = 75 bytes including the 8-byte
  IAD. The 67-byte figure in the HakiOS reference omits the IAD; we include
  the IAD and compute `wTotalLength` from the actual bytes.)
- **String descriptors** (UTF-16LE): index 0 = `0x0409` (English US), 1, 2, 3
  as above.
- **Other-speed configuration** (type 7): same layout with FS bulk max
  packet 64.

Class/CDC requests handled by the core (`ControlPipe`):

| Request | bmRequestType | bRequest | wValue | wLength | Handling |
|---|---|---|---|---|---|
| `SET_LINE_CODING` | `0x21` | `0x20` | 0 | 7 (OUT data) | receive 7 bytes: `dwDTERate` LE32, `bCharFormat`, `bParityType`, `bDataBits`; validate format/parity/data bits; store; status IN |
| `GET_LINE_CODING` | `0xA1` | `0x21` | 0 | 7 (IN data) | return current 7-byte line coding (default 115200 8N1: `00 C2 01 00 00 00 08`) |
| `SET_CONTROL_LINE_STATE` | `0x21` | `0x22` | bits [1:0] DTR/RTS | 0 | store bit0 DTR, bit1 RTS; status IN |
| `SEND_BREAK` | `0x21` | `0x23` | duration | 0 | accept/ack (status IN); no wire break generated |

Standard requests handled: `GET_STATUS`, `CLEAR_FEATURE`/`SET_FEATURE`
(endpoint halt), `SET_ADDRESS`, `GET_DESCRIPTOR` (device, configuration,
string, device qualifier, other-speed configuration), `GET_CONFIGURATION`,
`SET_CONFIGURATION` (0 or 1), `GET_INTERFACE`, `SET_INTERFACE` (interface 0/1,
alt 0), `SET_SEL`/`SET_ISOCH_DELAY` are not needed for HS and stall; malformed
requests (wrong direction/type/length/index/value, IAD/descriptor not found,
unknown request) return Stall.

## 8. Driver integration design (implemented; console path exercised on hardware)

- Opt-in bootarg: `bmllm.usb=acm` (default OFF). Stage 1 stays untouched.
- Stage 2 reserves a 64 KiB-aligned, heap-excluded DMA region (32 KiB used,
  carved from the free regions after reserving kernel/DTB/memreserve/
  reserved-memory/framebuffer/ramoops, so it never overlaps reserved memory)
  and extends the alioth MMU to map:
  - `0xa600000` size `0x100000` explicitly as **Device-nGnRE**;
  - the DMA region as **Normal-NC** 4 KiB pages.
  The SMMU identity bypass `bmllm.smmu=usb-bypass` is required on alioth or
  the first USB DMA faults (`platform/alioth/src/boot.rs`,
  `docs/hardware/alioth-first-boot.md`).
- After the screen console, GIC/timer init and IRQ unmask, stage 2 initialises
  the USB driver, prints the register dump to the screen console, then waits a
  bounded 10 s (using the architected counter) for enumeration
  (`CONNECTDONE` + configured). Timeout prints a clear warning and continues;
  the driver stays alive and polled so a late host can still enumerate and the
  console keeps running without stalling inference. Hard failures (invalid ID,
  timeout, command failure, halt timeout) print a clear reason and disable USB;
  inference continues.
- Mirroring: `uart::write_str` appends to a 4 KiB TX ring (drop-oldest when
  full) and polls the controller; the 100 Hz timer tick also polls (via a
  try-lock so it never deadlocks against the console path). TX sends at most
  511 bytes per bulk IN transfer (short packet, avoids needing ZLP handling)
  and re-arms as soon as the host completes it. RX arms a 4096-byte bulk OUT
  transfer; completed bytes go into a 2 KiB RX ring exposed through
  `platform_alioth::usb::read_byte() -> Option<u8>` for the TUI later. The
  notification endpoint 0x81 is configured but no serial-state notifications
  are generated yet.
- Polling only: no new GIC SPI wiring, no USB interrupts enabled (`GEVNTSIZ`
  bit 31 set, `DEVTEN` enables device events only). All unsafe MMIO stays in
  `platform/alioth/src/usb/` and is listed in `docs/unsafe-inventory.md`.

## 9. Host symptoms / bring-up checklist (console path observed; edge cases unverified)

- On success, host `dmesg` should show a new USB device with VID `1209`, PID
  `0001`, `cdc_acm` binding and a `/dev/ttyACM0` (Linux) or
  `/dev/tty.usbmodem*` (macOS) node. `screen /dev/tty.usbmodemXXXX 115200`
  should show the console output from the point USB became active.
- If `GSNPSID` is `0xffffffff`/`0x0`: clocks/PHY were gated off by ABL;
  blocker is GCC/GDSC/PHY bring-up (out of scope here, do not guess).
- If registers look sane but no host enumeration: check `DSTS` (`USBLNKST`,
  `DEVCTRLHLT`, `CONNECTSPD`), `DEVTEN`, `DALEPENA`, event count after reset,
  and whether the Qualcomm IOMMU/SMMU is translating DWC3 DMA (assumption in
  §1).
- If the host sees the device but no data: verify `DTR`/bulk IN TRB arming,
  endpoint FIFO sizes (`GTXFIFOSIZ`), and that EP configuration uses
  `DEPCFG` correctly (`bMaxPacketSize=512`, physical EP numbers 4/5).
- Anything requiring a Qualcomm wrapper scratch register or PHY sequencing is
  a blocker to record here rather than guessing.

## 10. Hardware blockers / explicit non-goals

- No GCC clock, GDSC, RPMh, PMIC regulator, SS PHY or SMMU programming.
- No UART; no IRQ wiring for USB.
- No `dma-coherent`: Normal-NC pool + explicit barriers, no `dc civac` needed.
- No firmware fallback / composite gadget framework; single CDC-ACM function
  with fixed test VID/PID.
- Enumeration and `/dev/tty.usbmodem*` console output were observed on the
  phone on 2026-12-16 (`docs/hardware/alioth-first-boot.md`). Disconnects:
  section 11; long-run cases remain to be exercised in a device window.

## 11. Going on after a disconnect

The phone keeps its latest console output with a running byte count. After a
reconnect the computer asks for everything since the last byte it has, and
output that is no longer kept is reported as `[N bytes lost]`. The phone never
waits for the computer: a reply goes on with the cable out. The wire format is in
`crates/usb-acm/src/link.rs`; `tools/alioth-console.py` and
`tools/alioth-chats.py` use it through `tools/alioth_link.py`.

BARE-METAL HARDWARE VERIFIED on 2026-12-24 (POCO F3, commit `977b0d64`, Loyal
27B): 25 forced disconnects of 50 to 1000 ms, made by the phone leaving the bus,
18 while idle and 7 during one reply. All 25 came back, the 18 idle ones after a
median of 0.83 s (longest 1.53 s), with 0 bytes lost and no panic. The
interrupted reply had the same 72 tokens' text as the uninterrupted one before
it, at 2.68 tokens/s in both.

PENDING: pulling the real cable, and touch with the cable out. A forced
disconnect does not remove the 5 V supply, so it does not cover them.
