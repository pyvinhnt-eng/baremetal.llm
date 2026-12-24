# Hexagon CDSP (698) on SM8250

**SOURCE VERIFIED** unless marked; **NOT TESTED**. Tags:
`SOURCE-PROVENANCE.md`. Extends `docs/phase21/sm8250-dsp-feasibility.md`,
`docs/phase21/dsp-transport.md` and `docs/phase22/hvx-transport.md`.

## Instruction set facts

- Compile target is `hexagonv66` with HVX (LL `Hexagon.td:46-52,448-452`);
  Hexagon 698 = v66 is taken from the earlier phase 21 study, not re-read
  from hardware.
- HVX: 32 vector registers, 4 predicate registers; 64- or 128-byte mode (LL
  `HexagonRegisterInfo.td:223,283-286,507-519`, `Hexagon.td:82-90`). Use 128
  bytes.
- **No HVX floating point on v66**: `qf16/qf32` instructions require v68 (LL
  `HexagonDepInstrInfo.td`, `V6_vadd_qf16` near line 30292:
  `Requires<[UseHVXV68,UseHVXQFloat]>`). Plan integer kernels.
- **No HMX**: LLVM 21.1.0 has no HMX feature or instruction, and no public
  source checked shows HMX on v66. This is absence of evidence plus the
  earlier study's conclusion, not a hardware read.
- Number of HVX contexts and VTCM size on this part: **not established**.

## Path to running our code on the CDSP

| Step | What | Source |
|---|---|---|
| 1 | Power: CX rail vote (RPMHPD_CX), xo clock, interconnect bandwidth, AOSS QMP "cdsp" load state | L `sm8250.dtsi` cdsp node from line 3789; `qcom_q6v5_pas.c:1328-1341`; V `kona.dtsi:3956-3990` |
| 2 | Load `cdsp.mdt/.bNN` into `0x87800000` (20 MiB), PAS id 18 | `FIRMWARE.md` |
| 3 | SMP2P: wait for ready / handover; also wdog, fatal, stop-ack | L cdsp node; SPI 578 for watchdog |
| 4 | SMEM and GLINK over IPCC (remote pid 5) | L cdsp `glink-edge` |
| 5 | FastRPC: context banks on apps SMMU streams `0x1001..` mask `0x0460` | V `kona.dtsi:4129-4147`; L `drivers/misc/fastrpc.c` |
| 6 | Create a user process on the DSP: pass the shell ELF, then serve its file requests | below |
| 7 | Open our module and invoke | FastRPC |

Step 6 is easy to miss. `FASTRPC_INIT_CREATE` takes the shell file from the
**host** (L `fastrpc.c` near lines 1665-1760; F `src/fastrpc_apps_user.c`
around 4305-4345), and the host also answers reverse calls with which the DSP
opens and loads files (F `src/listener_android.c`, `apps_remotectl_open` and
the listener loop). An unsigned module needs the unsigned process domain
(F `fastrpc_apps_user.c:154,278-279,2821`): the file is
`fastrpc_shell_unsigned_3`. Whether this phone's CDSP image allows unsigned
domains for a non-Android host is **not known**; it is the DSP firmware's
decision.

The SM8250 also has a secure CDSP heap placed differently on the phone
(`0x8e100000`, `raw/dt-key-facts.txt:161`) than in mainline; use the phone's
device tree.

## Exact blockers without Linux

1. No firmware supplied to the kernel, and no reader for the `modem`
   partition.
2. No RPMh/CX vote, interconnect vote or AOSS QMP client for the CDSP.
3. No hardware-backed SCM, IPCC, SMEM write, cache maintenance or SMMU
   implementation behind `crates/qcom-ipc`: it has traits and a mock only
   (`docs/phase22/hvx-transport.md`); its GLINK endpoint is not driven by the
   transport.
4. PAS acceptance from our boot state is untested.
5. FastRPC needs the shell upload and the reverse-call server.
6. No Hexagon compiler step in the build (LLVM can assemble v66 HVX; the
   module format the shell loads is a Hexagon shared object).

Stage gates already written: `docs/phase22/device-acceptance.md` section 3.

## What needs new code because `qcom-ipc` is GPL-derived

`docs/phase23.1/licensing-final.md` and `review-d.md:19,54-68` mark these as
following GPL functions: `glink.rs`, `fastrpc.rs`, `scm.rs`, `mdt.rs`,
`ipcc.rs`, `smp2p.rs` (parts). The crate is private and outside the
Apache-licensed workspace.

For a publishable path, those six areas need independent implementations from
protocol facts and tests, by someone not transcribing the GPL source (or the
owner keeps the DSP path private, or gets legal advice). `smem.rs` parsing is
classed as independent code there. F (BSD-3-Clause) is a permissive reference
for the FastRPC user-side protocol, not for the kernel transport.

## Verdict

The DSP is a longer route to a first add than the GPU on Android, but its
bare-metal boot has one large piece fewer than the GPU (no GMU/RPMh
sequencer): PAS load, SMP2P, GLINK, FastRPC, plus file serving. The likely
hard blockers are PAS acceptance, the FastRPC process creation without
Android's services, and the licence rewrite.
