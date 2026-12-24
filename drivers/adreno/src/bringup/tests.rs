//! The whole sequence against a recording mock that stands in for the GMU,
//! the CP and the secure world. Every input value here is made up for the
//! test; none of them is a claim about the hardware.

extern crate std;

use super::regs as r;
use super::*;
use crate::bus::reg;
use crate::gmu_fw::BlockLayout;
use crate::hfi::{QUEUE_HEADER, READ_AT, TABLE_HEADER, WRITE_AT};
use crate::pas::{PasCall, ZapImage, CMD_AUTH_AND_RESET, CMD_INIT_IMAGE, CMD_MEM_SETUP};
use crate::smmu::{Context, SmmuReg};
use crate::state::ResourceObservation;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::vec;
use std::vec::Vec;

const TABLE: u32 = 0x6000_4000;
const RING_VA: u64 = 0x1_0000_0000;
const IDR1: u32 = 0x2000_0005;
const BOOT_RESULT: u32 = 0x1234;
const OOB_SET: Reg = reg(Block::Gmu, 0x23000);
const OOB_ACK: Reg = reg(Block::Gmu, 0x23001);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Write(Reg, u32),
    Mem(Space, u64, u32),
    Scm(u8),
    Load,
}

/// Something the hardware does wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Break {
    GccClock,
    MemoryClock,
    Gdsc,
    GpuccClock,
    SmmuReadback,
    SmmuFsr,
    SmmuShape,
    SmmuBypass,
    SmmuTaken,
    SmmuTlb,
    GmuClock,
    RscAck,
    RscBusy,
    GmuBoot,
    HfiUp,
    NoAck(u8),
    AckError(u8),
    Oob,
    GxClock,
    FenceDropped,
    /// The CP stops consuming at this kick (0 is ME_INIT).
    CpHang(u32),
    Scm(u8),
    Load,
    NoFence,
    WrongWord,
    // Stop path.
    SysresetStuck,
    GxStuckOn,
    CxStuckOn,
    SmmuStuck,
}

struct Mock {
    regs: HashMap<Reg, u32>,
    mem: HashMap<(Space, u64), u32>,
    log: Rc<RefCell<Vec<Op>>>,
    breaks: Vec<Break>,
    now: u64,
    clock_stuck: bool,
    kicks: u32,
}

impl Mock {
    fn new(breaks: &[Break]) -> Self {
        let mut m = Mock {
            regs: HashMap::new(),
            mem: HashMap::new(),
            log: Rc::default(),
            breaks: breaks.to_vec(),
            now: 0,
            clock_stuck: false,
            kicks: 0,
        };
        m.regs.insert(r::GPU_CX_GDSCR, r::GDSC_SW_COLLAPSE);
        m.regs
            .insert(r::SPTPRAC_PWR_CLK_STATUS, r::GX_HM_GDSC_POWER_OFF);
        m
    }

    fn broken(&self, b: Break) -> bool {
        self.breaks.contains(&b)
    }

    fn get(&self, reg: Reg) -> u32 {
        self.regs.get(&reg).copied().unwrap_or(0)
    }

    fn word(&self, space: Space, addr: u64) -> u32 {
        self.mem.get(&(space, addr)).copied().unwrap_or(0)
    }

    /// The GMU: answer every unread command.
    fn gmu(&mut self) {
        let field =
            |q: u32, f: u32| u64::from(TABLE) + u64::from(TABLE_HEADER + q * QUEUE_HEADER + f) * 4;
        let data = |q: u32, i: u32| u64::from(TABLE) + u64::from((q + 1) * 1024 + i % 1024) * 4;
        let mut read = self.word(Space::Gmu, field(0, READ_AT));
        let write = self.word(Space::Gmu, field(0, WRITE_AT));
        while read != write {
            let head = self.word(Space::Gmu, data(0, read));
            let id = head as u8;
            read = (read + ((head >> 8) & 0xff).next_multiple_of(4)) % 1024;
            self.mem.insert((Space::Gmu, field(0, READ_AT)), read);
            if self.broken(Break::NoAck(id)) {
                continue;
            }
            let at = self.word(Space::Gmu, field(1, WRITE_AT));
            let ack = [
                // As this firmware does: the ACK repeats the id.
                crate::hfi::header(0, 3, id) | (1 << 16),
                head,
                u32::from(self.broken(Break::AckError(id))),
                crate::hfi::PAD,
            ];
            for (i, w) in (0u32..).zip(ack) {
                self.mem.insert((Space::Gmu, data(1, at + i)), w);
            }
            self.mem
                .insert((Space::Gmu, field(1, WRITE_AT)), (at + 4) % 1024);
            *self.regs.entry(crate::hfi::GMU2HOST_INTR_INFO).or_default() |= crate::hfi::MSGQ;
        }
    }

    /// The CP: run packets of `words`.
    fn run(&mut self, words: &[u32]) {
        let mut i = 0;
        while i < words.len() {
            let head = words[i];
            assert_eq!(head >> 28, 7, "not a type 7 packet: {head:#x}");
            let count = (head & 0x3fff) as usize;
            let op = (head >> 16) & 0x7f;
            let p = &words[i + 1..i + 1 + count];
            let addr = |lo: u32, hi: u32| u64::from(lo) | u64::from(hi) << 32;
            match op {
                // CP_INDIRECT_BUFFER
                0x3f => {
                    let base = addr(p[0], p[1]);
                    let ib: Vec<u32> = (0..u64::from(p[2]))
                        .map(|n| self.word(Space::Gpu, base + n * 4))
                        .collect();
                    self.run(&ib);
                }
                // CP_MEM_WRITE
                0x3d => {
                    let v = if self.broken(Break::WrongWord) {
                        p[2] ^ 1
                    } else {
                        p[2]
                    };
                    self.mem.insert((Space::Gpu, addr(p[0], p[1])), v);
                }
                // CP_EVENT_WRITE with a timestamp
                0x46 if count == 4 && !self.broken(Break::NoFence) => {
                    self.mem.insert((Space::Gpu, addr(p[1], p[2])), p[3]);
                }
                _ => {}
            }
            i += 1 + count;
        }
    }

    fn kick(&mut self, wptr: u32) {
        let kick = self.kicks;
        self.kicks += 1;
        if self.broken(Break::CpHang(kick)) {
            return;
        }
        let mut at = self.get(r::CP_RB_RPTR);
        let mut words = Vec::new();
        while at != wptr {
            words.push(self.word(Space::Gpu, RING_VA + u64::from(at) * 4));
            at = (at + 1) % RING_DWORDS;
        }
        self.run(&words);
        self.regs.insert(r::CP_RB_RPTR, wptr);
    }
}

impl Bus for Mock {
    fn read32(&mut self, at: Reg) -> u32 {
        let v = self.get(at);
        if r::GCC_GPU_CBCRS.contains(&at) {
            // As on the phone: the memory clocks stand still without CX.
            let cx = self.get(r::GPU_CX_GDSCR) & 1 == 0;
            let first = at == r::GCC_GPU_CBCRS[0];
            let off = v & 1 == 0
                || !(first || cx)
                || self.broken(Break::GccClock)
                || (!first && self.broken(Break::MemoryClock));
            // Bit 31 is read only.
            return (v & !(1 << 31)) | (u32::from(off) << 31);
        }
        if [r::GPUCC_AHB_CBCR, r::GPUCC_CXO_CBCR, r::GPUCC_CX_GMU_CBCR].contains(&at) {
            let off = v & 1 == 0 || self.broken(Break::GpuccClock);
            // Bit 31 is read only.
            return (v & !(1 << 31)) | (u32::from(off) << 31);
        }
        if at == r::GPU_CX_GDS_HW_STATUS {
            let wanted = self.get(r::GPU_CX_GDSCR) & 1 == 0;
            let on = if wanted {
                !self.broken(Break::Gdsc)
            } else {
                self.broken(Break::CxStuckOn)
            };
            return u32::from(on) << 31;
        }
        if at.block == Block::Smmu {
            if at.offset == 0x24 {
                return IDR1 + u32::from(self.broken(Break::SmmuShape));
            }
            if at.offset == 0x20 {
                return 6;
            }
            if at.offset == 0x814 && self.broken(Break::SmmuTaken) {
                return 1 << 31;
            }
            if at.offset == 0 {
                return u32::from(self.broken(Break::SmmuBypass));
            }
            if at.offset % 0x1000 >= 0x7f4 {
                return u32::from(self.broken(Break::SmmuTlb));
            }
            if at.offset % 0x1000 == 0x58 {
                return 0x400 | (u32::from(self.broken(Break::SmmuFsr)) * 2);
            }
            if self.broken(Break::SmmuReadback) && at.offset == 0x1000 {
                return !v;
            }
        }
        if at == reg(Block::Gpucc, 0x2000) && self.broken(Break::GmuClock) {
            return v | 0x10;
        }
        if at == r::SPTPRAC_PWR_CLK_STATUS && self.broken(Break::GxClock) {
            return v | r::GX_HM_CLK_OFF;
        }
        if at == r::AHB_FENCE_STATUS {
            return u32::from(self.broken(Break::FenceDropped));
        }
        v
    }

    fn write32(&mut self, at: Reg, value: u32) {
        self.log.borrow_mut().push(Op::Write(at, value));
        // A stuck SMMU ignores the disable writes.
        if at.block == Block::Smmu && self.broken(Break::SmmuStuck) && value == 0 {
            return;
        }
        if at == r::SYSRESET && value == 1 && self.broken(Break::SysresetStuck) {
            return;
        }
        if at == crate::hfi::GMU2HOST_INTR_CLR {
            *self.regs.entry(crate::hfi::GMU2HOST_INTR_INFO).or_default() &= !value;
            return;
        }
        if at == reg(Block::Gpucc, 0x1120) {
            // The clock update bit clears itself.
            self.regs.insert(at, value & !1);
            return;
        }
        let before = self.get(at);
        self.regs.insert(at, value);
        if at == r::RSCC_CONTROL_REQ && !self.broken(Break::RscAck) {
            self.regs.insert(r::RSCC_CONTROL_ACK, value);
            self.regs.insert(
                r::RSCC_SEQ_BUSY_DRV0,
                u32::from(self.broken(Break::RscBusy)),
            );
        }
        if at == r::SYSRESET && value == 0 && before == 1 {
            self.regs.insert(r::SPTPRAC_PWR_CLK_STATUS, 0);
            if !self.broken(Break::GmuBoot) {
                self.regs.insert(r::FW_INIT_RESULT, BOOT_RESULT);
            }
        }
        if at == r::SYSRESET && value == 1 && !self.broken(Break::GxStuckOn) {
            self.regs
                .insert(r::SPTPRAC_PWR_CLK_STATUS, r::GX_HM_GDSC_POWER_OFF);
        }
        if at == r::HFI_CTRL_INIT && !self.broken(Break::HfiUp) {
            self.regs.insert(r::HFI_CTRL_STATUS, 1);
        }
        if at == crate::hfi::HOST2GMU_INTR_SET {
            self.gmu();
        }
        if at == OOB_SET && !self.broken(Break::Oob) {
            self.regs.insert(OOB_ACK, value);
        }
        if at == r::CP_RB_WPTR && !self.broken(Break::FenceDropped) {
            self.kick(value);
        }
    }

    fn mem_read(&mut self, space: Space, addr: u64) -> u32 {
        self.word(space, addr)
    }

    fn mem_write(&mut self, space: Space, addr: u64, value: u32) {
        self.log.borrow_mut().push(Op::Mem(space, addr, value));
        self.mem.insert((space, addr), value);
    }

    fn barrier(&mut self) {}

    fn delay_us(&mut self, us: u32) {
        if !self.clock_stuck {
            self.now += u64::from(us);
        }
    }

    fn now_us(&mut self) -> u64 {
        self.now
    }
}

struct World {
    log: Rc<RefCell<Vec<Op>>>,
    breaks: Vec<Break>,
    calls: Vec<PasCall>,
}

impl Scm for World {
    fn call(&mut self, call: &PasCall) -> i32 {
        self.calls.push(*call);
        self.log.borrow_mut().push(Op::Scm(call.command));
        if self.breaks.contains(&Break::Scm(call.command)) {
            -22
        } else {
            0
        }
    }

    fn load_segments(&mut self, base: u64, size: u32) -> bool {
        assert_eq!((base, size), (0x8681_a000, 0x1000));
        self.log.borrow_mut().push(Op::Load);
        !self.breaks.contains(&Break::Load)
    }
}

/// A GMU image block in the test layout: addr, size in bytes, type, value.
fn block(addr: u32, words: &[u32]) -> Vec<u8> {
    let head = [addr, words.len() as u32 * 4, 0, 0];
    head.iter()
        .chain(words)
        .flat_map(|w| w.to_le_bytes())
        .collect()
}

fn gmu_image() -> Vec<u8> {
    [
        block(0, &[0xa0, 0xa1]),
        block(0x1000_4004, &[0xb0]),
        block(0x4000, &[0xc0]),
    ]
    .concat()
}

/// Header word, then the first words of this phone's version.
const SQE: [u8; 12] = [0, 0, 0, 0, 0x93, 0xd0, 0x6d, 1, 5, 6, 7, 8];

const ORDER: [SmmuReg; 11] = SmmuReg::ALL;

fn context(bank: u32) -> Context<'static> {
    let base = bank * 0x1000 + 0x1000;
    let mut offsets = [0; 11];
    for (i, o) in (0u32..).zip(offsets.iter_mut()) {
        *o = base + i * 4;
    }
    Context {
        bank,
        smr_index: bank,
        offsets,
        fsr: base + 0x58,
        cba2r: 0x10,
        cbar: 0x11,
        tcr2: 0x12,
        asid: bank as u16 + 1,
        table_root: 0x9_0000_0000 + u64::from(bank) * 0x1000,
        tcr: 0x22,
        mair0: 0x33,
        mair1: 0x44,
        sctlr_enabled: 1,
        sctlr_disabled: 0,
        s2cr: 0x55,
        smr_encode: |id, mask| 0x8000_0000 | mask << 16 | id,
        smr_invalid: 0,
        order: &ORDER,
    }
}

fn gpu_write(offset: u32, value: u32) -> RegWrite {
    RegWrite {
        reg: reg(Block::Gpu, offset),
        value,
    }
}

/// Buffers a `Config` borrows.
struct Fixture {
    gmu_image: Vec<u8>,
    clock: [Update; 1],
    rest: [RegWrite; 1],
    gbif: [RegWrite; 1],
    protect: Vec<RegWrite>,
    before: [RegWrite; 1],
    hang: [RegWrite; 1],
    after: [RegWrite; 1],
    force_off: [RegWrite; 1],
    bw: [u32; 4],
}

impl Fixture {
    fn new() -> Self {
        Fixture {
            gmu_image: gmu_image(),
            clock: [Update {
                reg: reg(Block::Gpucc, 0x2000),
                mask: 0xf,
                value: 9,
                clears: 0x10,
            }],
            rest: [RegWrite {
                reg: reg(Block::PdcSeq, 0),
                value: 7,
            }],
            gbif: [gpu_write(0x3c00, 3)],
            protect: (0x84f..=0x87f).map(|i| gpu_write(i, i)).collect(),
            before: [gpu_write(0x100, 1)],
            hang: [gpu_write(0x101, 2)],
            after: [gpu_write(0x844, 3)],
            force_off: [RegWrite {
                reg: reg(Block::Gmu, 0x1f9f0),
                value: 0xf,
            }],
            bw: crate::rpmh::BW_ADDRS,
        }
    }

    fn config(&self) -> Config<'_> {
        Config {
            chip_id: 0x0605_0002,
            resources: ResourceObservation {
                zap_region_reserved: true,
                cmd_db_mapped: true,
                thermal_reader_working: true,
            },
            gmu_image: &self.gmu_image,
            sqe_image: &SQE,
            zap: ZapImage {
                metadata_phys: 0x9000_0000,
                load_size: 0x1000,
                relocatable: true,
            },
            power: PowerParams {
                cbcr_enable: 1,
                cbcr_off: 1 << 31,
                cbcr_timeout_us: 100,
                gdsc_on: 1 << 31,
                gmu_sleep_wake_mask: 0xff0,
                gmu_sleep_wake_value: 0xff0,
                gmu_clock: &self.clock,
            },
            smmu: SmmuParams {
                setup: &[],
                idr1: IDR1,
                gmu: context(0),
                gpu: context(1),
            },
            rsc: RscParams {
                hidden_tcs_addr: 0xaaaa,
                hidden_tcs_data: 0xbbbb,
                match_lo: 0x4510,
                match_hi: 0x4514,
                rest: &self.rest,
            },
            gmu: GmuParams {
                layout: BlockLayout {
                    header_words: 4,
                    addr_word: 0,
                    size_word: 1,
                    type_word: 2,
                    value_word: 3,
                    size_in_bytes: true,
                },
                extra_windows: &[],
                rpmh_wake: Some(RpmhWake {
                    sleeping: Condition {
                        reg: reg(Block::Rscc, 0x500),
                        mask: 1,
                        want: 0,
                    },
                    release: RegWrite {
                        reg: r::RSCC_CONTROL_REQ,
                        value: 0,
                    },
                }),
                ahb_fence_range0: 0x00a0_00a0,
                pwr_col_cp_msg: 0x77,
                gbif_list: &self.gbif,
                rpmh_ctrl: 0x1,
                expected_init_result: |probe| (probe == 0).then_some((0xffff, BOOT_RESULT)),
            },
            hfi: HfiParams {
                table: TABLE,
                queue_ids: &[0, 1],
                perf_table: &[1],
                bw_table: &self.bw,
                core_fw_start: &[2],
                gx_vote: &[4],
                cmd_db_bw_addrs: crate::rpmh::BW_ADDRS,
            },
            cp: CpParams {
                oob: OobParams {
                    request: RegWrite {
                        reg: OOB_SET,
                        value: 4,
                    },
                    ack: Condition {
                        reg: OOB_ACK,
                        mask: 4,
                        want: 4,
                    },
                    ack_clear: RegWrite {
                        reg: OOB_SET,
                        value: 0,
                    },
                    release: RegWrite {
                        reg: OOB_SET,
                        value: 8,
                    },
                },
                init_before_hang_detect: &self.before,
                hang_detect: &self.hang,
                protect: &self.protect,
                init_after_protect: &self.after,
                rbbm_idle_ignore: 2,
                rb_cntl: 0x66,
                fence_dropped: 1,
                fence_retries: 2,
                ucode_va: 0x1_0001_0000,
                ring_va: RING_VA,
                rptr_va: 0x1_0002_0000,
                ib_va: 0x1_0002_1000,
                fence_va: 0x1_0002_2000,
                test_va: 0x1_0002_3000,
            },
            stop: StopParams {
                force_off: &self.force_off,
                gbif_halt: 1,
                timeout_us: 100,
            },
        }
    }
}

struct Outcome<'a> {
    result: Result<Ready<'a>, Failure>,
    mock: Mock,
    world: World,
    gate: PasGate,
}

impl Outcome<'_> {
    fn log(&self) -> Vec<Op> {
        self.mock.log.borrow().clone()
    }
}

fn go_with<'a>(cfg: &Config<'a>, mut mock: Mock, mut gate: PasGate) -> Outcome<'a> {
    let mut world = World {
        log: mock.log.clone(),
        breaks: mock.breaks.clone(),
        calls: Vec::new(),
    };
    let result = run(&mut mock, &mut world, &mut gate, cfg);
    Outcome {
        result,
        mock,
        world,
        gate,
    }
}

fn go(breaks: &[Break]) -> Outcome<'static> {
    // The result borrows the settings.
    let f = std::boxed::Box::leak(std::boxed::Box::new(Fixture::new()));
    let cfg = std::boxed::Box::leak(std::boxed::Box::new(f.config()));
    go_with(cfg, Mock::new(breaks), PasGate::new())
}

#[test]
fn success_writes_in_the_documented_order() {
    use Op::{Load, Mem, Scm, Write};
    let out = go(&[]);
    let ready = out.result.as_ref().expect("bring-up");
    assert_eq!(ready.fences.issued(), 1);
    let cfg_f = Fixture::new();
    let cfg = cfg_f.config();

    let g = |offset, value| Write(reg(Block::Gmu, offset), value);
    let w = Write;
    let rscc = |offset, value| Write(reg(Block::Rscc, offset), value);
    let mut want: Vec<Op> = Vec::new();
    // Section 1.
    // Read-modify-write: the halted bit (31) is read back before the enable.
    want.push(w(r::GCC_GPU_CBCRS[0], 0x8000_0001));
    want.push(w(r::GPU_CX_GDSCR, 0));
    for c in [r::GPUCC_AHB_CBCR, r::GPUCC_CXO_CBCR, r::GPUCC_CX_GMU_CBCR] {
        want.push(w(c, 0x8000_0001));
    }
    for &c in &r::GCC_GPU_CBCRS[1..] {
        want.push(w(c, 0x8000_0001));
    }
    want.push(w(r::GPUCC_CX_GMU_CBCR, 0xff1));
    want.push(w(reg(Block::Gpucc, 0x2000), 9));
    // Section 2: GMU context, then GPU.
    for (bank, smr) in [(0u32, 0x8400_0005u32), (1, 0x8401_0000)] {
        let base = bank * 0x1000 + 0x1000;
        let values = [
            0x10,
            0x11,
            0x12,
            bank * 0x1000,
            9 | (bank + 1) << 16,
            0x22,
            0x33,
            0x44,
            1,
            0x55,
            smr,
        ];
        for (i, v) in (0u32..).zip(values) {
            if i == 8 {
                // The TLB is emptied just before translation goes on.
                want.push(w(reg(Block::Smmu, base + 32 + 0x610), bank + 1));
                want.push(w(reg(Block::Smmu, base + 32 + 0x7f0), 0));
            }
            want.push(w(reg(Block::Smmu, base + i * 4), v));
        }
    }
    // Section 3.
    want.extend([
        rscc(0x0004, 1 << 24),
        rscc(0x000b, 1),
        rscc(0x000e, 0xbbbb),
        rscc(0x000d, 0xaaaa),
        w(reg(Block::PdcSeq, 0), 7),
        rscc(0x0008, 0x4520),
        rscc(0x0009, 0x4510),
        rscc(0x000a, 0x4514),
        rscc(0x0180, 0xeaaa_e5a0),
        rscc(0x0181, 0xe1a1_ebab),
        rscc(0x0182, 0xa2e0_a581),
        rscc(0x0183, 0xecac_82e2),
        rscc(0x0184, 0x0020_edad),
        w(reg(Block::Pdc, 0x1148), 0),
        w(reg(Block::Pdc, 0x1140), 0x8000_0001),
    ]);
    // Section 4.
    want.extend([
        g(0x1f8f0, 1),
        g(0x1f9cc, 1),
        g(0x23b07, 2),
        g(0x23b07, 0),
        g(0x1b400, 0xa0),
        g(0x1b401, 0xa1),
        g(0x1c401, 0xb0),
        Mem(Space::Gmu, 0x4000, 0xc0),
        g(0x1f81c, 0),
        g(0x1f801, 2),
        g(0x1f985, TABLE),
        g(0x1f984, 1),
        g(0x23b11, 0x00a0_00a0),
        g(0x1f82d, 0x4052),
        g(0x1f982, 0x0605_0200),
        g(0x1f900, 0x77),
        g(0x1f40f, 1),
        g(0x1f400, 1),
        g(0x1f401, 1),
        g(0x1f8c0, 0x09c4_0400),
        g(0x1f8e8, 1),
        w(reg(Block::Gpu, 0x3c00), 3),
    ]);
    // The queue table.
    let t = |dword: u32, v| Mem(Space::Gmu, u64::from(TABLE) + u64::from(dword) * 4, v);
    for (i, v) in (0u32..).zip([0, 120, 6, 12, 2, 2]) {
        want.push(t(i, v));
    }
    for q in 0..2 {
        let iova = TABLE + (q + 1) * 4096;
        let head = [1, iova, 0xa00 | q, 1024, 0, 0, 1, 1, 1, 0, 0, 0];
        for (field, v) in (0u32..).zip(head) {
            want.push(t(6 + q * 12 + field, v));
        }
    }
    want.extend([g(0x1f800, 1), g(0x1f901, 0), g(0x1f800, 0), g(0x1f986, 1)]);
    // Section 5: PERF_TABLE, BW_TABLE, CORE_FW_START, START, vote.
    let mut at = 0;
    let mut answered = 0;
    let messages: [(u8, &[u32]); 5] = [
        (4, &[1]),
        (3, &crate::rpmh::BW_ADDRS),
        (14, &[2]),
        (10, &[]),
        (30, &[4]),
    ];
    for (seq, (id, payload)) in (0u32..).zip(messages) {
        let dwords = payload.len() as u32 + 1;
        let padded = dwords.next_multiple_of(4);
        for i in 0..padded {
            let v = match i {
                0 => seq << 20 | dwords << 8 | u32::from(id),
                _ => *payload.get(i as usize - 1).unwrap_or(&0xfafa_fafa),
            };
            want.push(t(1024 + at + i, v));
        }
        at += padded;
        answered += 4;
        want.extend([
            t(6 + 11, at),
            g(0x1f994, 1),
            g(0x1f991, 1),
            t(18 + 10, answered),
        ]);
    }
    // Section 6.
    want.extend([w(OOB_SET, 4), w(OOB_SET, 0)]);
    want.extend([w(r::GBIF_HALT, 0), w(r::RBBM_GBIF_HALT, 0)]);
    want.extend([w(reg(Block::Gpu, 0x100), 1), w(reg(Block::Gpu, 0x101), 2)]);
    want.extend(cfg.cp.protect.iter().map(|p| w(p.reg, p.value)));
    want.push(w(reg(Block::Gpu, 0x844), 3));
    want.push(Mem(Space::Gpu, 0x1_0001_0000, 0x016d_d093));
    want.push(Mem(Space::Gpu, 0x1_0001_0004, 0x0807_0605));
    let p = |offset, value| Write(reg(Block::Gpu, offset), value);
    want.extend([
        p(0x830, 0x0001_0000),
        p(0x831, 1),
        p(0x800, 0),
        p(0x801, 1),
        p(0x802, 0x66),
        p(0x804, 0x0002_0000),
        p(0x805, 1),
        p(0x808, 1),
    ]);

    // Up to here the log is exact.
    let got = out.log();
    for (i, (a, b)) in got.iter().zip(&want).enumerate() {
        assert_eq!(a, b, "op {i}");
    }
    let rest = &got[want.len()..];

    // Sections 7 and 8: ME_INIT, the PAS calls, secure mode off, the test.
    let kicks: Vec<usize> = (0..rest.len())
        .filter(|&i| matches!(rest[i], Write(a, _) if a == r::CP_RB_WPTR))
        .collect();
    assert_eq!(kicks.len(), 3);
    let scm: Vec<Op> = rest[kicks[0]..kicks[1]]
        .iter()
        .copied()
        .filter(|o| matches!(o, Scm(_) | Load))
        .collect();
    assert_eq!(scm, [Scm(1), Scm(2), Load, Scm(5)]);
    let ring = |range: &[Op]| -> Vec<u32> {
        range
            .iter()
            .filter_map(|o| match *o {
                Mem(Space::Gpu, a, v) if (RING_VA..RING_VA + 0x8000).contains(&a) => Some(v),
                _ => None,
            })
            .collect()
    };
    let mut words = [0; 16];
    let mut s = Stream::new(&mut words);
    s.me_init().unwrap();
    assert_eq!(ring(&rest[..kicks[0]]), s.words());
    let mut words = [0; 16];
    let mut s = Stream::new(&mut words);
    s.leave_secure_mode().unwrap();
    assert_eq!(ring(&rest[kicks[0]..kicks[1]]), s.words());
    assert_eq!(
        ring(&rest[kicks[1]..kicks[2]]).len(),
        crate::ring::SUBMIT_DWORDS
    );
    // The last write releases the out-of-band request.
    assert_eq!(rest.last(), Some(&w(OOB_SET, 8)));
    assert_eq!(out.mock.word(Space::Gpu, cfg.cp.test_va), TEST_WORD);

    // Submissions after the start, and what a wrong fence gives.
    let mut mock = out.mock;
    let mut ready = out.result.unwrap();
    ready.hold(&mut mock, &cfg.cp).unwrap();
    ready.speed(&mut mock, 1).unwrap();
    for want in 2..5 {
        let seq = ready
            .submit(&mut mock, &cfg.cp, DeviceAddr(cfg.cp.ib_va), 4)
            .unwrap();
        assert_eq!(seq, want);
        assert_eq!(ready.passed(&mut mock, &cfg.cp, seq), Ok(true));
    }
    mock.mem.insert((Space::Gpu, cfg.cp.fence_va), 99);
    let wrong = fault(Step::Submit, Cause::Mismatch(99));
    assert_eq!(ready.passed(&mut mock, &cfg.cp, 4), Err(wrong));

    // Arguments of the calls.
    let args: Vec<(u8, Vec<u64>)> = out
        .world
        .calls
        .iter()
        .map(|c| (c.command, c.args().to_vec()))
        .collect();
    assert_eq!(
        args,
        [
            (CMD_INIT_IMAGE, vec![13, 0x9000_0000]),
            (CMD_MEM_SETUP, vec![13, 0x8681_a000, 0x1000]),
            (CMD_AUTH_AND_RESET, vec![13]),
        ]
    );
    assert_eq!(out.world.calls[0].function_id(), 0x4200_0201);
}

/// Break, the step that must report it, whether the GMU had been released, and
/// whether the stop path can confirm a full reset.
const CASES: &[(Break, Step, bool)] = &[
    (Break::GccClock, Step::GccClocks, false),
    (Break::MemoryClock, Step::GccClocks, false),
    (Break::Gdsc, Step::CxPower, false),
    (Break::GpuccClock, Step::GpuccClocks, false),
    (Break::SmmuReadback, Step::Smmu, false),
    (Break::SmmuFsr, Step::Smmu, false),
    (Break::SmmuShape, Step::Smmu, false),
    (Break::SmmuBypass, Step::Smmu, false),
    (Break::SmmuTlb, Step::Smmu, false),
    (Break::SmmuTaken, Step::Smmu, false),
    (Break::GmuClock, Step::GpuccClocks, false),
    (Break::RscAck, Step::RpmhWake, false),
    (Break::RscBusy, Step::RpmhWake, false),
    (Break::GmuBoot, Step::GmuStart, true),
    (Break::HfiUp, Step::HfiStart, true),
    (Break::NoAck(4), Step::HfiPerfTable, true),
    (Break::AckError(4), Step::HfiPerfTable, true),
    (Break::NoAck(3), Step::HfiBwTable, true),
    (Break::NoAck(14), Step::HfiCoreFwStart, true),
    (Break::NoAck(10), Step::HfiGmuStart, true),
    (Break::AckError(30), Step::GxVote, true),
    (Break::Oob, Step::Oob, true),
    (Break::GxClock, Step::Oob, true),
    (Break::FenceDropped, Step::MeInit, true),
    (Break::CpHang(0), Step::MeInit, true),
    (Break::Scm(CMD_INIT_IMAGE), Step::Zap, true),
    (Break::Scm(CMD_MEM_SETUP), Step::Zap, true),
    (Break::Scm(CMD_AUTH_AND_RESET), Step::Zap, true),
    (Break::Load, Step::Zap, true),
    (Break::CpHang(1), Step::SecureMode, true),
    (Break::CpHang(2), Step::TestSubmit, true),
    (Break::NoFence, Step::TestSubmit, true),
    (Break::WrongWord, Step::TestSubmit, true),
];

#[test]
fn every_failure_stops_and_never_reaches_compute_ready() {
    for &(broken, step, released) in CASES {
        let out = go(&[broken]);
        let failure = out.result.expect_err("must not be ready");
        assert_eq!(failure.fault.step, step, "{broken:?}");
        assert_eq!(
            matches!(failure.stopped, Stopped::Quarantined(_)),
            released,
            "{broken:?}"
        );
        // GCC clocks that never start leave GPUCC unreadable.
        let confirmed = broken != Break::GccClock;
        let reset = failure.reset.expect("stop ran");
        assert_eq!(
            failure.stopped.full_reset(reset).is_ok(),
            confirmed,
            "{broken:?} {reset:?}"
        );
        // Bounded: the longest path is a handful of one second waits.
        assert!(out.mock.now < 3_000_000, "{broken:?} {}", out.mock.now);
    }
}

#[test]
fn every_wait_ends_with_a_stuck_clock() {
    let f = Fixture::new();
    for &(broken, step, _) in CASES {
        let mut mock = Mock::new(&[broken]);
        mock.clock_stuck = true;
        let out = go_with(&f.config(), mock, PasGate::new());
        assert_eq!(out.result.expect_err("fails").fault.step, step);
    }
}

#[test]
fn timeouts_last_as_documented() {
    for (broken, at_least, below) in [
        (Break::Gdsc, 2_000, 2_300),
        (Break::GmuBoot, 100_000, 101_000),
        (Break::HfiUp, 10_000, 11_000),
        (Break::NoAck(4), 1_000_000, 1_001_000),
        (Break::CpHang(0), 1_000_000, 1_001_000),
        (Break::NoFence, 1_000_000, 1_001_000),
    ] {
        let now = go(&[broken]).mock.now;
        assert!((at_least..below).contains(&now), "{broken:?} {now}");
    }
}

#[test]
fn an_unconfirmed_stop_keeps_the_state() {
    for stuck in [
        Break::SysresetStuck,
        Break::GxStuckOn,
        Break::CxStuckOn,
        Break::SmmuStuck,
    ] {
        for first in [Break::HfiUp, Break::NoFence] {
            let out = go(&[first, stuck]);
            let failure = out.result.expect_err("fails");
            let reset = failure.reset.expect("stop ran");
            let kept = failure.stopped.full_reset(reset).expect_err("unconfirmed");
            assert!(matches!(kept, Stopped::Quarantined(_)), "{stuck:?}");
        }
    }
}

#[test]
fn stop_path_order() {
    use Op::Write;
    let out = go(&[Break::NoFence]);
    let failure = out.result.as_ref().expect_err("fails");
    let cfg_f = Fixture::new();
    let cfg = cfg_f.config();
    let log = out.log();
    let from = log
        .iter()
        .rposition(|o| matches!(o, Write(a, _) if *a == r::CP_RB_WPTR))
        .unwrap();
    let g = &cfg.smmu.gpu;
    let m = &cfg.smmu.gmu;
    assert_eq!(
        log[from + 1..],
        [
            Write(r::GBIF_HALT, 1),
            Write(reg(Block::Gmu, 0x1f9f0), 0xf),
            Write(r::SYSRESET, 1),
            Write(g.at(SmmuReg::Smr), 0),
            Write(g.at(SmmuReg::Sctlr), 0),
            Write(m.at(SmmuReg::Smr), 0),
            Write(m.at(SmmuReg::Sctlr), 0),
            Write(r::GPU_CX_GDSCR, 1),
        ]
    );
    assert_eq!(failure.diagnostics.rbbm_status, Some(0));
    assert_eq!(failure.diagnostics.fsr, [Some(0x400), Some(0x400)]);
}

#[test]
fn every_step_is_covered() {
    // A new `Step` does not compile until it is listed here.
    let covered = |s: Step| match s {
        // Refused before any write, in the tests below.
        Step::Config | Step::Resources | Step::Chip | Step::Firmware => true,
        other => CASES.iter().any(|c| c.1 == other),
    };
    use Step::*;
    for s in [
        Config,
        Resources,
        Chip,
        Firmware,
        GccClocks,
        CxPower,
        GpuccClocks,
        Smmu,
        RpmhWake,
        GmuStart,
        HfiStart,
        HfiPerfTable,
        HfiBwTable,
        HfiCoreFwStart,
        HfiGmuStart,
        GxVote,
        Oob,
        MeInit,
        Zap,
        SecureMode,
        TestSubmit,
    ] {
        assert!(covered(s), "{s:?}");
    }
}

/// The run is refused at `step` without a single hardware write.
fn refused(change: impl FnOnce(&mut Config<'_>), step: Step) {
    let f = Fixture::new();
    let mut cfg = f.config();
    change(&mut cfg);
    let out = go_with(&cfg, Mock::new(&[]), PasGate::new());
    let failure = out.result.as_ref().expect_err("refused");
    assert_eq!(failure.fault.step, step);
    assert!(out.log().is_empty());
    assert!(failure.reset.is_none());
    assert!(matches!(failure.stopped, Stopped::Faulted(_)));
}

#[test]
fn bad_inputs_are_refused_before_any_write() {
    refused(|c| c.chip_id = 0x0605_0000, Step::Chip);
    refused(|c| c.resources.cmd_db_mapped = false, Step::Resources);
    refused(
        |c| c.sqe_image = &[0x95, 0, 0, 0, 0x92, 0, 0, 0, 1, 2, 3, 4],
        Step::Firmware,
    );
    refused(
        |c| c.sqe_image = &[0, 0, 0, 0, 0x95, 0, 0, 0],
        Step::Firmware,
    );
    refused(|c| c.gmu_image = &[0; 3], Step::Firmware);
    refused(|c| c.hfi.table = 0x6000_0000, Step::Config);
    refused(|c| c.hfi.cmd_db_bw_addrs[0] += 4, Step::Config);
    refused(|c| c.hfi.bw_table = &[1], Step::Config);
    refused(|c| c.hfi.perf_table = &[], Step::Config);
    refused(|c| c.hfi.gx_vote = &[], Step::Config);
    refused(|c| c.hfi.queue_ids = &[0], Step::Config);
    refused(|c| c.rsc.rest = &[], Step::Config);
    refused(|c| c.rsc.match_hi = 0x4510, Step::Config);
    refused(|c| c.gmu.rpmh_ctrl = 0, Step::Config);
    refused(|c| c.cp.protect = &[], Step::Config);
    refused(|c| c.cp.hang_detect = &[], Step::Config);
    refused(|c| c.cp.init_before_hang_detect = &[], Step::Config);
    refused(|c| c.cp.init_after_protect = &[], Step::Config);
    refused(|c| c.cp.fence_dropped = 0, Step::Config);
    refused(|c| c.cp.rbbm_idle_ignore = 0, Step::Config);
    refused(|c| c.cp.rbbm_idle_ignore = 4, Step::Config);
    refused(|c| c.cp.ring_va += 4, Step::Config);
    refused(|c| c.cp.test_va = c.cp.fence_va, Step::Config);
    refused(|c| c.cp.ib_va = 0, Step::Config);
    refused(|c| c.cp.oob.ack.mask = 0, Step::Config);
    refused(|c| c.power.gmu_clock = &[], Step::Config);
    refused(|c| c.smmu.gpu.asid = 1, Step::Config);
    refused(|c| c.smmu.gpu.asid = 0, Step::Config);
    refused(|c| c.smmu.idr1 = 0x2000_0001, Step::Config);
    refused(|c| c.power.cbcr_off = 0, Step::Config);
    refused(|c| c.cp.protect = &c.cp.protect[1..], Step::Config);
    refused(|c| c.cp.protect = &c.cp.protect[..48], Step::Config);
    refused(|c| c.zap.load_size = 0x2004, Step::Config);
    refused(|c| c.smmu.gpu.bank = 5, Step::Config);
    refused(|c| c.smmu.gpu.bank = 0, Step::Config);
    refused(|c| c.smmu.gmu.table_root = 0x1001, Step::Config);
}

#[test]
fn a_pas_refusal_is_final() {
    let f = Fixture::new();
    let first = go_with(
        &f.config(),
        Mock::new(&[Break::Scm(CMD_INIT_IMAGE)]),
        PasGate::new(),
    );
    assert_eq!(first.world.calls.len(), 1);
    assert_eq!(first.gate.refused(), Some(-22));
    // Nothing after the refusal leaves secure mode or submits work.
    let log = first.log();
    let at = log.iter().position(|o| *o == Op::Scm(1)).unwrap();
    assert!(log[at..]
        .iter()
        .all(|o| !matches!(o, Op::Write(a, _) if *a == r::CP_RB_WPTR) && *o != Op::Load));
    // The same gate refuses a later attempt before any write or call.
    let second = go_with(&f.config(), Mock::new(&[]), first.gate);
    let failure = second.result.as_ref().expect_err("refused");
    assert_eq!(failure.fault.step, Step::Config);
    assert_eq!(failure.fault.cause, Cause::Pas(PasError::Refused(-22)));
    assert!(second.log().is_empty());
    assert!(second.world.calls.is_empty());
}

#[test]
fn a_non_relocatable_image_skips_mem_setup() {
    let f = Fixture::new();
    let mut cfg = f.config();
    cfg.zap.relocatable = false;
    let out = go_with(&cfg, Mock::new(&[]), PasGate::new());
    assert!(out.result.is_ok());
    let commands: Vec<u8> = out.world.calls.iter().map(|c| c.command).collect();
    assert_eq!(commands, [1, 5]);
}

#[test]
fn the_recorded_a650_values_are_accepted() {
    use crate::a650;
    let f = Fixture::new();
    let mut cfg = f.config();
    let mut image = f.gmu_image.clone();
    image.extend(block(0x1000_7fe0, &[a650::GMU_VERSION]));
    let mx = [0, 48, 64, 128, 144, 192, 224, 256, 320];
    let perf = a650::perf_table(&mx, &mx, &mx).unwrap();
    let [mc0, sh0, acv, cn0] = crate::rpmh::BW_ADDRS;
    let bw = a650::bw_table([mc0, sh0, acv], cn0);
    cfg.gmu_image = &image;
    cfg.power.gmu_clock = &a650::GMU_CLOCK;
    cfg.smmu.idr1 = a650::SMMU_IDR1;
    cfg.rsc.rest = &crate::rpmh::RSC_REST;
    cfg.gmu.rpmh_wake = None;
    cfg.gmu.ahb_fence_range0 = a650::AHB_FENCE_RANGE_0;
    cfg.gmu.rpmh_ctrl = a650::RPMH_CTRL;
    cfg.gmu.gbif_list = &a650::GBIF_START;
    cfg.gmu.expected_init_result = a650::init_result;
    cfg.hfi.perf_table = &perf;
    cfg.hfi.bw_table = &bw;
    cfg.hfi.core_fw_start = &[0];
    cfg.cp.oob = a650::OOB_GPU;
    cfg.cp.init_before_hang_detect = &a650::INIT;
    cfg.cp.hang_detect = &a650::HANG_DETECT;
    cfg.cp.protect = &a650::PROTECT;
    cfg.cp.init_after_protect = &a650::AFTER_PROTECT;
    cfg.cp.rb_cntl = a650::RB_CNTL;
    cfg.cp.rbbm_idle_ignore = 1;
    cfg.stop.force_off = &[];
    let fw = cfg.validate(&PasGate::new()).expect("accepted");
    assert_eq!(fw.blocks().count(), 4);
    // The mock's firmware does not report the A650's result, so the run stops
    // there: the version word was read back and looked up.
    let out = go_with(&cfg, Mock::new(&[]), PasGate::new());
    let fault = out.result.as_ref().expect_err("made-up result").fault;
    assert_eq!((fault.step, fault.cause), (Step::GmuStart, Cause::Timeout));
}
