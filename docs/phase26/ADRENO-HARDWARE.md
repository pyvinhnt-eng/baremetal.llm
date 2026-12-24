# Adreno 650 on SM8250: bring-up and first compute dispatch

**SOURCE VERIFIED** unless marked. **NOT TESTED** on hardware. Pins and tags:
`SOURCE-PROVENANCE.md`. All L and V files cited are GPL-2.0 (the DTSI is
BSD-3-Clause): use facts, do not copy code.

Applies to: A650, chip id `0x06050002` (L `adreno/a6xx_catalog.c` a650
entry, about lines 1052-1083; V `kona-v2.1-gpu.dtsi` sets the same id). That
the owner's SM8250-AC is this revision is an inference until read back.

## Addressing

GPU base `0x03d00000` (L `sm8250.dtsi:2934-2957`). GPU, CP and GMU register
numbers below are **dword offsets**: byte address = base + 4 x offset (GMU
offsets too; L `adreno/a6xx_gmu.h` `gmu_read`). Other regions: GMU
`0x03d6a000` (size 0x30000), RSCC `0x03de0000`, PDC `0x0b290000`, PDC
sequencer `0x0b490000`, GPUCC `0x03d90000`, GPU SMMU `0x03da0000`, GCC
`0x00100000`. RSCC and PDC offsets are dwords from their own bases. GPUCC and
GCC offsets are **byte** offsets.

GMU offsets (M `fd/registers/adreno/a6xx_gmu.xml`):

| Register | Offset | Register | Offset |
|---|---|---|---|
| CM3_ITCM_START | 0x1b400 | CM3_DTCM_START | 0x1c400 |
| CM3_SYSRESET | 0x1f800 | CM3_BOOT_CONFIG | 0x1f801 |
| CM3_FW_INIT_RESULT | 0x1f81c | CM3_CFG | 0x1f82d |
| HFI_CTRL_STATUS | 0x1f980 | HFI_SFR_ADDR | 0x1f982 |
| HFI_QTBL_INFO | 0x1f984 | HFI_QTBL_ADDR | 0x1f985 |
| HFI_CTRL_INIT | 0x1f986 | GMU2HOST_INTR_CLR | 0x1f991 |
| GMU2HOST_INTR_INFO | 0x1f992 | GMU2HOST_INTR_MASK | 0x1f993 |
| HOST2GMU_INTR_SET | 0x1f994 | RPMH_CTRL | 0x1f8e8 |
| CX_FAL_INTF | 0x1f8f0 | CX_FALNEXT_INTF | 0x1f8f1 |
| PWR_COL_CP_MSG | 0x1f900 | PWR_COL_CP_RESP | 0x1f901 |
| GENERAL_7 | 0x1f9cc | PWR_COL_INTER_FRAME_CTRL | 0x1f8c0 |
| AO_HOST_INTERRUPT_CLR | 0x23b04 | AO_HOST_INTERRUPT_MASK | 0x23b06 |
| RSCC_CONTROL_REQ | 0x23b07 | RSCC_CONTROL_ACK | 0x23b08 |
| GPU_CX_BUSY_STATUS | 0x23b0c | AHB_FENCE_RANGE_0 | 0x23b11 |
| AHB_FENCE_STATUS | 0x23b13 | | |

## Bring-up order

Before step 1 a kernel without Linux must already have: a working SCM/SMC
caller; physical memory it owns; the reserved region for ZAP left untouched
(`0x8681a000`, 0x2000: L `sm8250.dtsi:822`; `docs/hardware/raw/dt-key-facts.txt:153`);
the CMD-DB table mapped (`0x80860000`, 0x20000: `dt-key-facts.txt:145`); the
three firmware files in RAM (`FIRMWARE.md`); a thermal reader
(`REFERENCE-EXECUTION.md` section on sensors).

### 1. CX power and clocks

- GCC: `GPU_CFG_AHB` (0x71004, Linux keeps it always on), `GPU_MEMNOC_GFX`
  (0x7100c), `GPU_SNOC_DVM_GFX` (0x71018), `DDRSS_GPU_AXI` (0x71154)
  (L `drivers/clk/qcom/gcc-sm8250.c:1268-1451,3611`).
- GPU_CX GDSC: GPUCC `0x106c`, hardware status at `0x1540`. Clear the
  software-collapse bit 0, wait about 1 us, poll on for at most 2000 us
  (L `gpucc-sm8250.c:225-238`, `gdsc.c:50-51,104-200`).
- GPUCC clocks (CBCR): AHB 0x1078, CXO 0x109c, CX_GMU 0x1098. CX_GMU also
  gets wake/sleep fields 0xf. PLL1 is configured (L `gpucc-sm8250.c`, probe
  near line 312).
- GMU core clock 200 MHz, hub 150 MHz (L `a6xx_gmu.c:1332-1423`).
- **GPU_GX GDSC (`0x100c`) is not switched on by the CPU.** Linux's enable
  hook does nothing; the GMU controls GX (L `gpucc-sm8250.c:240-249`).

Wrong if: status never sets (GCC clock or parent rail off). Unknown: what ABL
leaves enabled, the CX rail level needed (Linux requests MIN_SVS for the
GMU, `sm8250.dtsi:3036-3043`), and the clock PLL setup values needed for
200 MHz. A read-only session can settle the first.

### 2. GPU SMMU (before the GMU)

SMMU-500 at `0x03da0000`; GPU is stream 0 mask 0x401, GMU stream 5 mask
0x400 (L `sm8250.dtsi:2934-3044`). Clocks: GPUCC AHB, GCC memnoc and
snoc-dvm; power domain GPU_CX. The GMU gets its **own** address space
(VA below 0x80000000) and every address the GMU is given is an IOVA in it
(L `a6xx_gmu.c:1562-1616`). The GPU needs a second context for ring,
shader and buffers.

Fixed GMU mappings for a650 (L `a6xx_gmu.c:2344-2560`): dummy 4 KiB at
0x60000000; icache 16 MiB minus 16 KiB at 0x04000; log 16 KiB; HFI 16 KiB;
others between 0x60001000 and 0x80000000.

Vendor kernel: context banks 5-7 are held by the hypervisor (V
`kona-gpu.dtsi`, `qcom,protect`). **Open:** which context banks and SMMU
global registers a non-secure kernel may write on this phone. Guessing is not
safe; read ID and SMR registers first.

Optional later: SCM `SVC_MP 0x0c` / `CP_SMMU_APERTURE 0x1b` lets the CP
switch page tables (L `qcom_scm.c:1123-1145`, `qcom_scm.h:117-124`). One
fixed context may not need it (not verified).

### 3. RPMh and the RSCC/PDC sequencer

The GMU sends RPMh votes itself; the CPU prepares them. Read from CMD-DB the
ARC levels of `gfx.lvl`, `mx.lvl` (or `gmxc.lvl`), `cx.lvl` and the BCM
addresses (L `a6xx_gmu.c:1741-1935`).

PDC/RSCC load for the a650 family (L `a6xx_gmu.c:687-810`): write RSC
status bit 24, the PDC slave id 1, the hidden TCS registers, sequencer start
0x4520, match values 0x4510/0x4514, sequencer memory words `0xeaaae5a0
0xe1a1ebab 0xa2e0a581 0xecac82e2 0x0020edad`, then `GPU_SEQ_START_ADDR`
(PDC 0x1148) = 0 and `GPU_ENABLE_PDC` (PDC 0x1140) = 0x80000001. Read the
cited function for the complete register list before writing anything; this
summary is not enough to implement from.

Wrong if: a bad sequence or vote can hang a shared power controller and reset
the phone. **This is the riskiest write in the list.**

### 4. GMU firmware load and start

`a650_gmu.bin` is a list of blocks `{addr, size, type, value, data}`.
a650: ITCM at GMU address 0, DTCM at 0x10004000, 16 KiB each; other blocks go
to icache/dcache/dummy buffers (L `a6xx_gmu.c:883-946`).

Order (L `a6xx_gmu.c:948-1094`):

1. `CX_FALNEXT_INTF = 1`, `CX_FAL_INTF = 1`, `GENERAL_7 = 1`. (Recorded on the
   phone: only the last two.)
2. RPMh start: only if PDC sleep status is set, set `RSCC_CONTROL_REQ` bit 1,
   poll `ACK` bit 1 (100 us step, 10 ms), poll `SEQ_BUSY_DRV0 == 0`, write 0
   (lines 626-654).
3. Load blocks. `FW_INIT_RESULT = 0`, `BOOT_CONFIG = 2`.
4. `HFI_QTBL_ADDR`, `HFI_QTBL_INFO = 1`; `AHB_FENCE_RANGE_0` upper 0xa lower
   0xa0 (recorded on the phone: `0x80a008a0`); `CM3_CFG = 0x4052`; `HFI_SFR_ADDR` = chip id; `PWR_COL_CP_MSG` = log
   IOVA and size; GBIF interconnect list.
5. Power config (lines 821-861): bus/icache/dcache config 1, inter-frame
   control 0x9c40400, `RPMH_CTRL` enable bits.
6. Start (lines 310-350): read `DTCM_START + 0xff8` to choose the reset
   value, `SYSRESET = 1`, `PWR_COL_CP_RESP = 0`, `SYSRESET = 0`, poll
   `FW_INIT_RESULT` for the expected value (100 us step, **100 ms**).
7. `HFI_CTRL_INIT = 1`, poll `HFI_CTRL_STATUS` bit 0 (100 us, 10 ms)
   (lines 352-365).

Wrong if: timeout at 6 (wrong TCM/iova mapping, SMMU fault, clock off) or 7.
Recovery in Linux is a forced power-off (lines 1145-1190).

### 5. HFI messages

Queue table version 0, three queues (command 0, response 1, debug 2), 4 KiB
each at 4/8/12 KiB, 1024 dwords, watermarks 1 (L `a6xx_hfi.c`,
`a6xx_hfi_queue_init` line 1128, `a6xx_hfi_init` line 1155). Header:
`seqnum<<20 | 0<<16 | dwords<<8 | id`; pad to 4 dwords with `0xfafafafa`;
data barrier, update write index, `HOST2GMU_INTR_SET = 1`; wait for the
message-queue bit in `GMU2HOST_INTR_INFO` (100 us step, **1 s**) and match
the ACK (lines 72-233).

A650 is not "legacy" HFI (legacy is A630/RGMU only, L `a6xx_gmu.c:2279,2431`).
The path at `a6xx_hfi.c:1060-1108` sends PERF_TABLE (id 4), BW_TABLE (3),
CORE_FW_START (14), START (10). ACD, CLX, IFPC and thin-memory calls in the
same function return early for an a650 without those DT or catalog entries
(inference from the guards).

The a650 bandwidth table Linux sends is a single "off" level with fixed
addresses `0x50000, 0x50004, 0x5007c` (DDR) and `0x500a4` (CNOC; this phone's `CN0` is `0x50074`), data
`0x40000000` / `0x60000001` (lines 525-554). Check them against this phone's
CMD-DB before sending; do not trust them blindly.

GPU frequency: message 30 (`GX_BW_PERF_VOTE`, blocking) with a level index
(lines 1003-1013). Set the lowest level first. OPPs 305 to 670 MHz are
speed-bin dependent (L `sm8250.dtsi:2934-2957`; speed bins in the catalog).

Out-of-band "GPU_SET" (set bit 30, ack bit 31) must be held while the CPU
programs GPU registers (L `a6xx_gmu.c:375-475`, poll 100 us / 10 ms).

### 6. SQE ucode and hardware init

`a650_sqe.fw`: the version is `word1 & 0xfff` (this phone: `0x93`; Linux asks for `0x95`, see `BRINGUP-VALUES.md`); skip the first 4 bytes
into a GPU buffer; `CP_SQE_INSTR_BASE` (0x830) = its IOVA (L
`adreno/a6xx_gpu.c:985-1127`, `adreno_gpu.c:646-664`). The CPU does not
authenticate it.

`hw_init` (L `a6xx_gpu.c:1179-1547`), in order: GPU_SET; clear GBIF halt
(0x3c45, RBBM 0x16); zero secure TSB registers; 64-bit address mode in every
block; clock gating list; bus QoS; UCHE ranges/ways; CP ROQ thresholds and
mem pool; UBWC; hang detect; CP protected ranges (48 slots, 34 used on the phone,
`a6xx_catalog.c:584`); CP_APRIV_CNTL; interrupt mask; SCM aperture call;
SQE base; ring base/size (32 KiB, block 32) and read-pointer shadow;
`CP_SQE_CNTL = 1`.

Skipping CP protect or hang detect may still run, but removes fault
containment. Keep them.

### 7. CP init, ZAP, leaving secure mode

1. `CP_ME_INIT` (opcode 0x48), 8 dwords `0x2f, 0x3, 0x20000000, 0,0,0,0,0`;
   write `CP_RB_WPTR` (0x807); wait idle (L `a6xx_gpu.c:901-928`).
2. Load and authenticate ZAP through SCM (see `FIRMWARE.md`).
3. Submit `CP_SET_SECURE_MODE` (0x66) with 0; wait idle. Only now is the GPU
   in normal mode. **Without a successful step 2 there is no supported way
   on.**

Idle = GMU not busy and `RBBM_STATUS` (0x210) clear apart from the CP AHB
master bit (L `a6xx_gpu.c:118-153`). Linux's idle timeout is 1 s. The write
pointer is fenced: if the GMU has collapsed CX, check `AHB_FENCE_STATUS` and
retry (lines 40-116).

### 8. First submission

Put commands in an indirect buffer. In the ring: cache invalidates,
`CP_INDIRECT_BUFFER` (0x3f: addr lo, hi, dword count), then
`CP_EVENT_WRITE CACHE_FLUSH_TS` with a fence address and sequence number,
then poll that word with a timeout (L `a6xx_gpu.c:360-442`). Make the first
submission a `CP_MEM_WRITE` of a known word, before any shader.

On hang: read `RBBM_STATUS`, `RBBM_INT_0_STATUS` (0x201), GMU fault bits and
SMMU FSR/FAR; halt GBIF; force the GMU off; stop (L `a6xx_gpu.c:2085`
onwards). Do not retry blindly.

## PM4 packets and compute state (M, MIT)

Headers (`fd/common/freedreno_pm4.h`; type values in `adreno_pm4.xml:244-245`):

- type4 (register write): `0x40000000 | cnt | P(cnt)<<7 | (reg & 0x3ffff)<<8 | P(reg)<<27`
- type7 (opcode): `0x70000000 | cnt | P(cnt)<<15 | (op & 0x7f)<<16 | P(op)<<23`
- `P(v)` is odd parity: fold v to 4 bits by xor, then `(~0x6996 >> n) & 1`.
- Mesa's `pm4_pkt4_hdr` takes the register as `uint16_t`, so it cannot encode
  the upper two bits of the 18-bit field. All registers here fit.

Packets:

| Packet | Op | Dwords |
|---|---|---|
| CP_NOP | 0x10 | any; used as ring padding |
| CP_CONTEXT_REG_BUNCH | 0x5c | pairs of register offset and value; computerator writes the compute registers with it |
| CP_INDIRECT_BUFFER | 0x3f | 3: addr lo, hi, dword count [19:0] |
| CP_ME_INIT | 0x48 | 8 (section 7) |
| CP_SET_SECURE_MODE | 0x66 | 1: mode |
| CP_SET_MARKER | 0x65 | 1: mode, `RM6_COMPUTE` = 8 |
| CP_LOAD_STATE6_FRAG | 0x34 | d0: DST_OFF[13:0], STATE_TYPE[15:14] (shader 0, constants 1, UBO 2, UAV 3), STATE_SRC[17:16] (direct 0, indirect 2), STATE_BLOCK[21:18] (CS_SHADER 0xd), NUM_UNIT[31:22]; d1-2: source address (0 when direct, data follows) |
| CP_EXEC_CS | 0x33 | 4: 0, ngroups x, y, z |
| CP_WAIT_FOR_IDLE | 0x26 | 0 |
| CP_WAIT_MEM_WRITES | 0x12 | 0 |
| CP_WAIT_FOR_ME | 0x13 | 0 |
| CP_MEM_WRITE | 0x3d | addr lo, hi, data... |
| CP_EVENT_WRITE | 0x46 | 1 (event only) or 4: d0: EVENT[7:0], IRQ[31]; d1-2 addr; d3 seqno. TIMESTAMP[30] exists but computerator does not set it when writing a seqno on A6XX |
| CP_WAIT_REG_MEM | 0x3c | d0: FUNCTION[2:0] (WRITE_EQ 3), bit 4 POLL_MEMORY; d1-2 addr; d3 ref; d4 mask; d5 delay |
| CP_WAIT_MEM_GTE | 0x14 | d0: 0; d1-2 addr; d3 ref |

Events: CACHE_FLUSH_TS 0x04, RB_DONE_TS 0x16, PC_CCU_INVALIDATE_DEPTH 0x18,
PC_CCU_INVALIDATE_COLOR 0x19, CACHE_INVALIDATE 0x31.

Registers (`fd/registers/adreno/a6xx.xml`, A6XX variant):

| Register | Offset | Fields |
|---|---|---|
| SP_CS_CNTL_0 | 0xa9b0 | THREADMODE[0], HALFREGFOOTPRINT[6:1], FULLREGFOOTPRINT[12:7], BRANCHSTACK[19:13], THREADSIZE[20] (0=64, 1=128), EARLYPREAMBLE[23], MERGEDREGS[31]. Also UNK21, COMPUTERRMODEEN[22] and footprint LSB bits (27, 30), which computerator leaves 0 |
| SP_CS_CNTL_1 | 0xa9b1 | SHARED_SIZE[4:0] = max((bytes-1)/1024, 1); CONSTANTRAMMODE[6:5] (128/192/256 = 0..2; 3 = 512 is A7xx only) |
| SP_CS_BASE | 0xa9b4 | 64-bit shader address |
| SP_CS_PVT_MEM_PARAM / SIZE | 0xa9b6 / 0xa9b9 | private memory per fiber / total per SP |
| SP_CS_PVT_MEM_BASE | 0xa9b7 | 64-bit private memory address |
| SP_CS_PVT_MEM_STACK_OFFSET | 0xa9bd | per-SP size, shifted by 11 |
| SP_CS_CONFIG | 0xa9bb | ENABLED[8], NTEX[16:9], NSAMP[21:17], NUAV[28:22]; bits 0-3 bindless |
| SP_CS_INSTR_SIZE | 0xa9bc | instruction length |
| SP_CS_UAV_BASE / USIZE | 0xa9f2 / 0xaa00 | UAV descriptors and count |
| SP_MODE_CNTL | 0xab00 | bit 0 constant demotion, [2:1] ISAM mode, bit 3 shared consts |
| SP_NC_MODE_CNTL_2 | 0xae04 | per GPU value |
| SP_PERFCTR_SHADER_MASK | 0xae0f | CS = bit 5 |
| SP_CS_CONST_CONFIG | 0xb987 | CONSTLEN[7:0] (vec4 count >> 2), ENABLED[8] |
| SP_CS_NDRANGE_0 | 0xb990 | KERNELDIM[1:0], LOCALSIZE X[11:2] Y[21:12] Z[31:22], each size-1; next registers hold global size and offset |
| SP_CS_CONST_CONFIG_0 | 0xb997 | WGID[7:0], WGSIZE[15:8], WGOFFSET[23:16], LOCALID[31:24] register ids |
| SP_CS_WGE_CNTL | 0xb998 | LINEARLOCALID[7:0], THREADSIZE[9] |
| SP_CS_KERNEL_GROUP_X.. | 0xb999.. | 1 |
| SP_UPDATE_CNTL | 0xbb08 | invalidate shader state: VS..FS_STATE bits 0-4, CS_STATE bit 5, CS_UAV bit 6, GFX_UAV bit 7, CS bindless [13:9], CS shared 19. computerator sets bits 0-5 and 7, **not** CS_UAV |
| TPL1_MODE_CNTL | 0xb309 | texture mode; not used by plain buffer compute |

A650 numbers (`fd/common/freedreno_devices.py:572-600` and the `a6xx_gen3`
block near line 245): 64 vec4 register file unit, instruction cache 127,
shared memory 32 KiB, 3 CCUs (Mesa uses the same count for SP cores when
sizing private memory), fibers per SP 4096, no `has_lpac` (so no
`HLSQ_CS_CTRL_REG1` and no `SP_CS_WIE_*`), plus the "magic" register
list there (for example `SP_CHICKEN_BITS 0x1400`). Program that list as given.

Dispatch order, taken from `fd/computerator/a6xx.cc` (lines 113-640):

1. Restore, as type4 writes: `SP_PERFCTR_SHADER_MASK` (CS), `SP_NC_MODE_CNTL_2`
   = 0, the magic list.
2. One `CP_CONTEXT_REG_BUNCH`: `SP_MODE_CNTL`, `SP_UPDATE_CNTL`,
   `SP_CS_CONST_CONFIG`, `SP_CS_CONFIG`, `SP_CS_INSTR_SIZE`, `SP_CS_CNTL_0`,
   `SP_CS_CNTL_1`, `SP_CS_CONST_CONFIG_0`, `SP_CS_WGE_CNTL`, `SP_CS_BASE`,
   `SP_CS_INSTR_SIZE` again, private memory when used.
3. Load shader (`CP_LOAD_STATE6_FRAG`, shader, indirect, CS_SHADER,
   NUM_UNIT = min(instrlen, 127)).
4. Load constants (direct, DST_OFF = regid/4, NUM_UNIT in vec4).
5. Buffers (next section): storage buffers first, then uniform buffers.
6. `CP_SET_MARKER(8)`, a `CP_CONTEXT_REG_BUNCH` with `SP_CS_NDRANGE_0..6` and
   the three kernel group registers, `CP_EXEC_CS`, `CP_WAIT_FOR_IDLE`.

## Buffer binding and caches

The binding model is chosen by the compiler, so an offline shader must be
saved **with its metadata** (register footprints, constlen, const layout,
immediates, driver params, UBO ranges pushed to constants, shared size,
instruction length). Without it the binary cannot be launched.

- **Constants (simplest first step):** buffer addresses written as constants
  and used with `ldg`/`stg`; no descriptors (computerator lines 327-371).
- **UBO:** 2 dwords, base lo, then base hi[16:0] and size in vec4[31:17]
  (`a6xx_descriptors.xml` `A6XX_UBO`; computerator lines 445-476). ir3 may
  copy UBO ranges into constants (`fd/ir3/ir3_nir.c:1600-1676`).
- **SSBO/UAV:** 16-dword texture-style descriptor: R32_UINT format 0x4b,
  swizzle, element count split WIDTH[14:0]/HEIGHT[29:15], TYPE = buffer (4) in
  dw2[31:29], base address in dw4-5, 64-byte aligned; then
  `SP_CS_UAV_BASE` and `SP_CS_USIZE` (computerator lines 387-443,
  `fd/fdl/fd6_view.cc` `fdl6_buffer_view_init`). Bindless is the other path
  (`ir3_a6xx.c`); not needed for a first test.

Around a dispatch: before, `CACHE_INVALIDATE` if the CPU or another engine
wrote the inputs, `CP_WAIT_FOR_IDLE`. After, `RB_DONE_TS` and wait, then
`CACHE_FLUSH_TS` and `CP_WAIT_MEM_GTE` (computerator lines 478-530); the
Vulkan driver's full order is in `fd/vulkan/tu_cmd_buffer.cc:359-470`
(clean before invalidate, then wait memory writes, WFI, wait for ME). The CPU
side also needs its own cache maintenance or uncached buffers; SM8250 marks
the GPU SMMU `dma-coherent`, which a kernel without Linux must not assume.

## Integer dot product (DP2ACC)

- Mesa enables `has_dp2acc` for the whole gen3 group including 650
  (`freedreno_devices.py` near line 245; still set on main
  `b374f8b63e04633fcc0a5001c92dd766639e2cda`). No `dp4acc`.
- So ir3 offers `udot_4x8` and `sudot_4x8` (with saturation); signed `sdot`
  is not offered (`fd/ir3/ir3_compiler.c:395-405`).
- Each 4x8 dot is two DP2ACC instructions, packed low then high
  (`fd/ir3/ir3_compiler_nir.c:499-535`); they cannot be instruction-repeated
  (`ir3_rpt.c:17`).
- No upstream report of wrong results was found. One other project recorded
  known-answer failures on an A650 for signed x unsigned and unsigned x
  unsigned, fixed by `FD_DEV_FEATURES=has_dp2acc=0`. **Treat DP2ACC as
  untrusted until our own known-answer test passes.** A first test should use
  plain integer add.

## Verdict

**Shortest path to a native integer vector add**

1. On Android (no new firmware risk): build the KGSL tool of
   `REFERENCE-EXECUTION.md`; run the offline IR3 add; keep the exact binary,
   metadata and command stream as the golden reference.
2. Read-only hardware session from our kernel (below).
3. Host-tested code: PM4 encoder, descriptors, CMD-DB parser, HFI queues,
   SMMU tables, MDT loader, SCM calls, firmware parsers.
4. Device, each step separately approved: clocks and GDSC; SMMU; PDC/RSCC;
   GMU boot; HFI; SQE and CP; ZAP; `CP_MEM_WRITE`; then the add, with
   constants only.

This is a long path: steps 4's GMU and power work is the bulk of a GPU
driver. No first add is realistic before GMU boot works.

**Three most likely hard blockers**

1. ZAP authentication from our boot state (TrustZone refuses, or expects
   hypervisor/SMMU state that Android normally sets up).
2. GMU boot: RPMh/PDC sequence, rail votes and clocks without Linux's
   frameworks, where a mistake resets the phone with little evidence.
3. GPU SMMU ownership: which context banks and registers the secure world
   leaves to us.

**What one read-only session could settle** (reads only, only addresses that
are already known safe to read; some blocks fault or reset if read while
unpowered, so power state must be read first and unpowered blocks skipped):
GCC and GPUCC clock and GDSC status as ABL leaves them; CMD-DB contents
(ARC levels, BCM addresses, against the hardcoded table above); PAS support
query for id 13 (a call, not a write); SMMU ID registers if CX is powered;
speed-bin fuse; TSENS GPU sensors. It cannot show that ZAP will authenticate.
