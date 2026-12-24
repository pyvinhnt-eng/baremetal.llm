//! The bring-up sequence of `ADRENO-HARDWARE.md` sections 1 to 8, over
//! [`Bus`] and [`Scm`]. Host tested against a mock only.
//!
//! Every value that the documents and Mesa do not give is a field of
//! [`Config`] with no default. See "Open" in `docs/phase26/NATIVE-GPU.md`.

mod config;
mod stop;
#[cfg(test)]
mod tests;

pub use config::*;
pub use stop::{Diagnostics, Progress};

use crate::addr::DeviceAddr;
use crate::bus::{modify, poll, reg, wait_until, Block, Bus, Condition, Reg, RegWrite, Space};
use crate::gmu_fw::{self, Firmware, FwError, Target};
use crate::hfi::{self, Hfi, HfiError};
use crate::pas::{PasError, PasGate, Scm};
use crate::pm4::{Pm4Error, Stream};
use crate::ring::{Fences, Ring, RingError};
use crate::rpmh;
use crate::smmu::{self, Geometry, SmmuError, SmmuReg};
use crate::state::*;

/// Registers with their sources: offsets from Mesa's XML, or the bring-up
/// document where it names them.
pub mod regs {
    use crate::bus::{reg, Block, Reg};

    // GCC and GPUCC, byte offsets (document section 1).
    pub const GCC_GPU_CBCRS: [Reg; 4] = [
        reg(Block::Gcc, 0x71004),
        reg(Block::Gcc, 0x7100c),
        reg(Block::Gcc, 0x71018),
        reg(Block::Gcc, 0x71154),
    ];
    pub const GPU_CX_GDSCR: Reg = reg(Block::Gpucc, 0x106c);
    pub const GPU_CX_GDS_HW_STATUS: Reg = reg(Block::Gpucc, 0x1540);
    pub const GDSC_SW_COLLAPSE: u32 = 1;
    pub const GPUCC_AHB_CBCR: Reg = reg(Block::Gpucc, 0x1078);
    pub const GPUCC_CXO_CBCR: Reg = reg(Block::Gpucc, 0x109c);
    pub const GPUCC_CX_GMU_CBCR: Reg = reg(Block::Gpucc, 0x1098);

    // GMU (Mesa `a6xx_gmu.xml`).
    pub const ITCM_START: u32 = 0x1b400;
    pub const DTCM_START: u32 = 0x1c400;
    /// Probed before the start, `DTCM_START + 0xff8` dwords.
    pub const FW_PROBE: Reg = reg(Block::Gmu, DTCM_START + 0xff8);
    pub const ICACHE_CONFIG: Reg = reg(Block::Gmu, 0x1f400);
    pub const DCACHE_CONFIG: Reg = reg(Block::Gmu, 0x1f401);
    pub const SYS_BUS_CONFIG: Reg = reg(Block::Gmu, 0x1f40f);
    pub const SYSRESET: Reg = reg(Block::Gmu, 0x1f800);
    pub const BOOT_CONFIG: Reg = reg(Block::Gmu, 0x1f801);
    pub const FW_INIT_RESULT: Reg = reg(Block::Gmu, 0x1f81c);
    pub const CM3_CFG: Reg = reg(Block::Gmu, 0x1f82d);
    pub const INTER_FRAME_CTRL: Reg = reg(Block::Gmu, 0x1f8c0);
    pub const SPTPRAC_PWR_CLK_STATUS: Reg = reg(Block::Gmu, 0x1f8d0);
    pub const GX_HM_GDSC_POWER_OFF: u32 = 1 << 6;
    pub const GX_HM_CLK_OFF: u32 = 1 << 7;
    pub const RPMH_CTRL: Reg = reg(Block::Gmu, 0x1f8e8);
    pub const CX_FAL_INTF: Reg = reg(Block::Gmu, 0x1f8f0);
    pub const PWR_COL_CP_MSG: Reg = reg(Block::Gmu, 0x1f900);
    pub const PWR_COL_CP_RESP: Reg = reg(Block::Gmu, 0x1f901);
    pub const HFI_CTRL_STATUS: Reg = reg(Block::Gmu, 0x1f980);
    pub const HFI_SFR_ADDR: Reg = reg(Block::Gmu, 0x1f982);
    pub const HFI_QTBL_INFO: Reg = reg(Block::Gmu, 0x1f984);
    pub const HFI_QTBL_ADDR: Reg = reg(Block::Gmu, 0x1f985);
    pub const HFI_CTRL_INIT: Reg = reg(Block::Gmu, 0x1f986);
    pub const GENERAL_7: Reg = reg(Block::Gmu, 0x1f9cc);
    pub const RSCC_CONTROL_REQ: Reg = reg(Block::Gmu, 0x23b07);
    pub const RSCC_CONTROL_ACK: Reg = reg(Block::Gmu, 0x23b08);
    pub const GPU_CX_BUSY_STATUS: Reg = reg(Block::Gmu, 0x23b0c);
    pub const GPUBUSYIGNAHB: u32 = 1 << 23;
    pub const AHB_FENCE_RANGE_0: Reg = reg(Block::Gmu, 0x23b11);
    pub const AHB_FENCE_STATUS: Reg = reg(Block::Gmu, 0x23b13);
    pub const RSCC_SEQ_BUSY_DRV0: Reg = reg(Block::Rscc, 0x0101);

    // GPU and CP (Mesa `a6xx.xml`).
    pub const RBBM_GBIF_HALT: Reg = reg(Block::Gpu, 0x0016);
    pub const RBBM_INT_0_STATUS: Reg = reg(Block::Gpu, 0x0201);
    pub const RBBM_STATUS: Reg = reg(Block::Gpu, 0x0210);
    /// The two CP AHB master bits of `RBBM_STATUS`. Which one stays set while
    /// idle is an input.
    pub const RBBM_CP_AHB_MASTERS: u32 = 0b11;
    pub const RBBM_STATUS3: Reg = reg(Block::Gpu, 0x0213);
    pub const CP_RB_BASE: u32 = 0x0800;
    pub const CP_RB_CNTL: Reg = reg(Block::Gpu, 0x0802);
    pub const CP_RB_RPTR_ADDR: u32 = 0x0804;
    pub const CP_RB_RPTR: Reg = reg(Block::Gpu, 0x0806);
    pub const CP_RB_WPTR: Reg = reg(Block::Gpu, 0x0807);
    pub const CP_SQE_CNTL: Reg = reg(Block::Gpu, 0x0808);
    pub const CP_SQE_INSTR_BASE: u32 = 0x0830;
    pub const GBIF_HALT: Reg = reg(Block::Gpu, 0x3c45);
}

/// Where in the sequence something failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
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
    /// After the bring-up: [`Ready::submit`].
    Submit,
}

/// What went wrong there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// An input is unusable or missing.
    Invalid,
    /// A bounded wait expired.
    Timeout,
    /// A value read back is not what it must be.
    Mismatch(u32),
    Firmware(FwError),
    Smmu(SmmuError),
    Hfi(HfiError),
    Pas(PasError),
    Ring(RingError),
    Pm4(Pm4Error),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault {
    pub step: Step,
    pub cause: Cause,
}

const fn fault(step: Step, cause: Cause) -> Fault {
    Fault { step, cause }
}

fn need(ok: bool, step: Step, cause: Cause) -> Result<(), Fault> {
    if ok {
        Ok(())
    } else {
        Err(fault(step, cause))
    }
}

/// A failed bring-up, after the stop path ran.
#[derive(Debug)]
pub struct Failure {
    pub fault: Fault,
    /// `Faulted` or `Quarantined`; pass `reset` to `full_reset`.
    pub stopped: Stopped,
    /// What the stop path confirmed. `None` when no hardware had been written,
    /// so it had nothing to do and confirmed nothing.
    pub reset: Option<ResetObservation>,
    pub diagnostics: Diagnostics,
}

/// A running GPU.
#[derive(Debug)]
pub struct Ready<'a> {
    pub gpu: Gpu<ComputeReady>,
    pub ring: Ring,
    pub fences: Fences,
    queues: Hfi<'a>,
}

impl Ready<'_> {
    /// Ask the GMU to keep the GPU powered from now on. Call before the first
    /// [`Ready::submit`]; there is no release.
    pub fn hold<B: Bus>(&mut self, bus: &mut B, cp: &CpParams<'_>) -> Result<(), Fault> {
        oob_set(bus, cp)
    }

    /// Ask for the speed at `level` of the GX table; the bus vote stays "none".
    pub fn speed<B: Bus>(&mut self, bus: &mut B, level: u32) -> Result<(), Fault> {
        self.queues
            .send(bus, hfi::MSG_GX_BW_PERF_VOTE, &[1, level, 0xff])
            .map_err(|e| fault(Step::GxVote, Cause::Hfi(e)))
    }

    /// Submit `dwords` of commands at `ib`. [`Ready::passed`] tells when the
    /// returned fence is reached. After any error the GPU must not be used.
    pub fn submit<B: Bus>(
        &mut self,
        bus: &mut B,
        cp: &CpParams<'_>,
        ib: DeviceAddr,
        dwords: u32,
    ) -> Result<u32, Fault> {
        let step = Step::Submit;
        let rptr = bus.read32(regs::CP_RB_RPTR);
        let fence = DeviceAddr(cp.fence_va);
        let seq = self
            .ring
            .submit_with(rptr, &mut self.fences, ib, dwords, fence, |at, value| {
                bus.mem_write(Space::Gpu, cp.ring_va + u64::from(at) * 4, value);
            })
            .map_err(|e| fault(step, Cause::Ring(e)))?;
        kick(bus, cp, step, self.ring.wptr())?;
        Ok(seq)
    }

    /// Whether the submission of fence `seq` has completed.
    pub fn passed<B: Bus>(
        &mut self,
        bus: &mut B,
        cp: &CpParams<'_>,
        seq: u32,
    ) -> Result<bool, Fault> {
        let value = bus.mem_read(Space::Gpu, cp.fence_va);
        self.fences
            .observe(value)
            .map_err(|e| fault(Step::Submit, Cause::Mismatch(e.0)))?;
        Ok(self.fences.passed(seq))
    }
}

/// Request power for the GPU and check that it has it.
fn oob_set<B: Bus>(bus: &mut B, cp: &CpParams<'_>) -> Result<(), Fault> {
    bus.write32(cp.oob.request.reg, cp.oob.request.value);
    let set = poll(bus, cp.oob.ack, 100, 10_000);
    need(set, Step::Oob, Cause::Timeout)?;
    bus.write32(cp.oob.ack_clear.reg, cp.oob.ack_clear.value);
    // Touching a GPU register while GX has no power or clock hangs the
    // bus, and with it the phone.
    let gx = bus.read32(regs::SPTPRAC_PWR_CLK_STATUS);
    need(
        gx & (regs::GX_HM_GDSC_POWER_OFF | regs::GX_HM_CLK_OFF) == 0,
        Step::Oob,
        Cause::Mismatch(gx),
    )
}

/// Move the hardware write pointer. The write is fenced: a dropped one is
/// repeated, a bounded number of times.
fn kick<B: Bus>(bus: &mut B, cp: &CpParams<'_>, step: Step, wptr: u32) -> Result<(), Fault> {
    bus.barrier();
    for _ in 0..=cp.fence_retries {
        bus.write32(regs::CP_RB_WPTR, wptr);
        if bus.read32(regs::AHB_FENCE_STATUS) & cp.fence_dropped == 0 {
            return Ok(());
        }
    }
    Err(fault(step, Cause::Timeout))
}

const RSCC_ACK_BIT: u32 = 1 << 1;
const IDLE_TIMEOUT_US: u32 = 1_000_000;
const FENCE_TIMEOUT_US: u32 = 1_000_000;
/// Ring size: 32 KiB.
pub const RING_DWORDS: u32 = 8192;
/// The word the first `CP_MEM_WRITE` writes.
pub const TEST_WORD: u32 = 0x600d_cafe;

struct Seq<'c, 'a, B: Bus, S: Scm> {
    bus: &'c mut B,
    scm: &'c mut S,
    gate: &'c mut PasGate,
    cfg: &'c Config<'a>,
    progress: Progress,
}

/// Run sections 1 to 8. On any failure the stop path runs and `ComputeReady`
/// is not reached. Nothing is retried.
pub fn run<'a, B: Bus, S: Scm>(
    bus: &mut B,
    scm: &mut S,
    gate: &mut PasGate,
    cfg: &Config<'a>,
) -> Result<Ready<'a>, Failure> {
    let mut seq = Seq {
        bus,
        scm,
        gate,
        cfg,
        progress: Progress::default(),
    };
    seq.sequence()
}

/// Unwrap a phase, or stop with the state the GPU is in.
macro_rules! phase {
    ($s:ident, $gpu:ident, $e:expr) => {
        match $e {
            Ok(v) => v,
            Err(f) => {
                let stopped = if $s.progress.gmu_released {
                    $gpu.uncertain()
                } else {
                    $gpu.fault()
                };
                return Err($s.stop(f, stopped));
            }
        }
    };
}

/// A state transition, or stop with what it returned.
macro_rules! advance {
    ($s:ident, $step:expr, $e:expr) => {
        match $e {
            Ok(g) => g,
            Err(stopped) => return Err($s.stop(fault($step, Cause::Invalid), stopped)),
        }
    };
}

impl<'a, B: Bus, S: Scm> Seq<'_, 'a, B, S> {
    fn stop(&mut self, fault: Fault, stopped: Stopped) -> Failure {
        let (reset, diagnostics) = stop::stop(self.bus, self.cfg, &self.progress);
        Failure {
            fault,
            stopped,
            reset,
            diagnostics,
        }
    }

    fn sequence(&mut self) -> Result<Ready<'a>, Failure> {
        let cfg = self.cfg;
        let gpu = Gpu::new();
        let fw = phase!(self, gpu, cfg.validate(self.gate));
        let gpu = advance!(self, Step::Chip, gpu.discover(cfg.chip_id));
        let gpu = advance!(self, Step::Resources, gpu.resources(cfg.resources));
        let sqe_version = phase!(self, gpu, sqe_version(cfg.sqe_image));
        let gmu_bytes = u32::try_from(cfg.gmu_image.len()).unwrap_or(u32::MAX);
        let gpu = advance!(
            self,
            Step::Firmware,
            gpu.firmware(FirmwareObservation {
                sqe_version,
                gmu_bytes,
                zap_bytes: cfg.zap.load_size,
            })
        );

        phase!(self, gpu, self.power());
        let gpu = advance!(
            self,
            Step::CxPower,
            gpu.power(PowerObservation {
                gpu_cx_gdsc_on: true,
                clocks_on: true,
            })
        );

        let status = phase!(self, gpu, self.smmu());
        let gpu = advance!(
            self,
            Step::Smmu,
            gpu.memory(MemoryObservation {
                smmu_context_enabled: true,
                smmu_fault_status: status,
            })
        );

        self.pdc_load();
        phase!(self, gpu, self.rpmh_wake());
        self.gmu_load(&fw);
        let mut queues = phase!(self, gpu, cfg.queues());
        phase!(self, gpu, self.gmu_start(&queues));
        phase!(self, gpu, self.hfi_start());
        phase!(self, gpu, self.hfi_messages(&mut queues));
        phase!(self, gpu, self.gpu_set());
        self.hw_init();
        self.sqe_start();
        let mut ring = phase!(self, gpu, self.me_init());
        let gpu = advance!(
            self,
            Step::MeInit,
            gpu.command_processor(CpObservation {
                gmu_booted: true,
                hfi_up: true,
                me_init_idle: true,
            })
        );

        let scm_result = phase!(self, gpu, self.zap());
        phase!(self, gpu, self.secure_mode(&mut ring));
        let gpu = advance!(
            self,
            Step::SecureMode,
            gpu.authenticate(AuthObservation {
                scm_result,
                secure_mode_left_idle: true,
            })
        );

        let mut fences = Fences::new(0);
        let observed = phase!(self, gpu, self.test_submit(&mut ring, &mut fences));
        let gpu = advance!(self, Step::TestSubmit, gpu.test_submission(observed));
        let release = cfg.cp.oob.release;
        self.bus.write32(release.reg, release.value);
        Ok(Ready {
            gpu,
            ring,
            fences,
            queues,
        })
    }

    fn write(&mut self, r: Reg, value: u32) {
        self.bus.write32(r, value);
    }

    fn write_all(&mut self, list: &[RegWrite]) {
        for w in list {
            self.bus.write32(w.reg, w.value);
        }
    }

    fn wait(
        &mut self,
        step: Step,
        c: Condition,
        step_us: u32,
        timeout_us: u32,
    ) -> Result<(), Fault> {
        need(poll(self.bus, c, step_us, timeout_us), step, Cause::Timeout)
    }

    /// Enable a branch clock and wait until it is not halted.
    fn clock(&mut self, step: Step, r: Reg) -> Result<(), Fault> {
        let p = &self.cfg.power;
        modify(self.bus, r, p.cbcr_enable, p.cbcr_enable);
        let running = Condition {
            reg: r,
            mask: p.cbcr_off,
            want: 0,
        };
        self.wait(step, running, 1, p.cbcr_timeout_us)
    }

    /// Section 1.
    fn power(&mut self) -> Result<(), Fault> {
        let p = &self.cfg.power;
        self.progress.hardware_written = true;
        let [cfg_ahb, memory_clocks @ ..] = regs::GCC_GPU_CBCRS;
        self.clock(Step::GccClocks, cfg_ahb)?;
        self.progress.gpucc_reachable = true;

        self.progress.cx_requested = true;
        modify(self.bus, regs::GPU_CX_GDSCR, regs::GDSC_SW_COLLAPSE, 0);
        self.bus.delay_us(1);
        let on = Condition {
            reg: regs::GPU_CX_GDS_HW_STATUS,
            mask: p.gdsc_on,
            want: p.gdsc_on,
        };
        self.wait(Step::CxPower, on, 1, 2000)?;

        // Another A650's bring-up only waits here: the halted bit of this
        // clock is not reliable.
        modify(self.bus, regs::GPUCC_AHB_CBCR, p.cbcr_enable, p.cbcr_enable);
        self.bus.delay_us(10);
        for r in [regs::GPUCC_CXO_CBCR, regs::GPUCC_CX_GMU_CBCR] {
            self.clock(Step::GpuccClocks, r)?;
        }
        // These stay halted, though enabled, until CX has power.
        for r in memory_clocks {
            self.clock(Step::GccClocks, r)?;
        }
        let (mask, value) = (p.gmu_sleep_wake_mask, p.gmu_sleep_wake_value);
        modify(self.bus, regs::GPUCC_CX_GMU_CBCR, mask, value);
        for u in p.gmu_clock {
            modify(self.bus, u.reg, u.mask, u.value);
            let done = Condition {
                reg: u.reg,
                mask: u.clears,
                want: 0,
            };
            self.wait(Step::GpuccClocks, done, 1, p.cbcr_timeout_us)?;
        }
        self.progress.gmu_clocked = true;
        Ok(())
    }

    /// Section 2: GMU context first, then GPU. Returns the fault status.
    fn smmu(&mut self) -> Result<u32, Fault> {
        let idr1 = self.bus.read32(reg(Block::Smmu, Geometry::IDR1));
        need(
            idr1 == self.cfg.smmu.idr1,
            Step::Smmu,
            Cause::Mismatch(idr1),
        )?;
        // A stream entry in use means that somebody else owns this SMMU.
        let streams = self.bus.read32(reg(Block::Smmu, Geometry::IDR0)) & 0xff;
        for i in 0..streams {
            let entry = self.bus.read32(reg(Block::Smmu, Geometry::SMR0 + 4 * i));
            need(
                entry & Geometry::SMR_VALID == 0,
                Step::Smmu,
                Cause::Mismatch(entry),
            )?;
        }
        self.progress.smmu_written = true;
        self.write_all(self.cfg.smmu.setup);
        // With this bit set every stream would bypass translation.
        let scr0 = self.bus.read32(reg(Block::Smmu, Geometry::SCR0));
        need(
            scr0 & Geometry::CLIENTPD == 0,
            Step::Smmu,
            Cause::Mismatch(scr0),
        )?;
        for (ctx, stream) in [
            (&self.cfg.smmu.gmu, smmu::GMU_STREAM),
            (&self.cfg.smmu.gpu, smmu::GPU_STREAM),
        ] {
            let plan = ctx
                .plan(stream)
                .map_err(|e| fault(Step::Smmu, Cause::Smmu(e)))?;
            let on = ctx.at(SmmuReg::Sctlr);
            for w in plan {
                if w.reg == on {
                    let (flush, done) = ctx.tlb_flush();
                    self.write_all(&flush);
                    self.wait(Step::Smmu, done, 1, 1000)?;
                }
                self.write(w.reg, w.value);
            }
            for w in plan {
                let got = self.bus.read32(w.reg);
                need(got == w.value, Step::Smmu, Cause::Mismatch(got))?;
            }
            let fsr = self.bus.read32(ctx.fsr_reg());
            need(
                fsr & !smmu::FSR_FORMAT == 0,
                Step::Smmu,
                Cause::Mismatch(fsr),
            )?;
        }
        Ok(0)
    }

    /// Section 3.
    fn pdc_load(&mut self) {
        let r = &self.cfg.rsc;
        for e in rpmh::RSC_HEAD {
            self.write(e.write.reg, e.write.value);
        }
        self.write(
            reg(Block::Rscc, rpmh::HIDDEN_TCS_CMD0_DATA),
            r.hidden_tcs_data,
        );
        self.write(
            reg(Block::Rscc, rpmh::HIDDEN_TCS_CMD0_ADDR),
            r.hidden_tcs_addr,
        );
        self.write_all(r.rest);
        self.write(
            rpmh::RSC_SEQ_START.write.reg,
            rpmh::RSC_SEQ_START.write.value,
        );
        self.write(reg(Block::Rscc, rpmh::MATCH_LO_OFFSET), r.match_lo);
        self.write(reg(Block::Rscc, rpmh::MATCH_HI_OFFSET), r.match_hi);
        for e in rpmh::RSC_SEQ_MEM {
            self.write(e.write.reg, e.write.value);
        }
        for e in rpmh::PDC_ENABLE {
            self.write(e.write.reg, e.write.value);
        }
        self.bus.barrier();
    }

    /// Section 4, steps 1 and 2.
    fn rpmh_wake(&mut self) -> Result<(), Fault> {
        self.write(regs::CX_FAL_INTF, 1);
        self.write(regs::GENERAL_7, 1);
        let Some(w) = &self.cfg.gmu.rpmh_wake else {
            return Ok(());
        };
        let status = self.bus.read32(w.sleeping.reg);
        if !w.sleeping.holds(status) {
            return Ok(());
        }
        modify(self.bus, regs::RSCC_CONTROL_REQ, RSCC_ACK_BIT, RSCC_ACK_BIT);
        let ack = Condition {
            reg: regs::RSCC_CONTROL_ACK,
            mask: RSCC_ACK_BIT,
            want: RSCC_ACK_BIT,
        };
        self.wait(Step::RpmhWake, ack, 100, 10_000)?;
        let idle = Condition {
            reg: regs::RSCC_SEQ_BUSY_DRV0,
            mask: !0,
            want: 0,
        };
        self.wait(Step::RpmhWake, idle, 100, 10_000)?;
        self.write(w.release.reg, w.release.value);
        Ok(())
    }

    /// Section 4, steps 3 to 5.
    fn gmu_load(&mut self, fw: &Firmware<'_>) {
        let g = &self.cfg.gmu;
        for block in fw.blocks() {
            for (i, word) in (0u32..).zip(block.words()) {
                match block.target {
                    Target::Itcm => {
                        self.write(reg(Block::Gmu, regs::ITCM_START + block.addr / 4 + i), word)
                    }
                    Target::Dtcm => self.write(
                        reg(
                            Block::Gmu,
                            regs::DTCM_START + (block.addr - gmu_fw::DTCM.0) / 4 + i,
                        ),
                        word,
                    ),
                    Target::Memory => self.bus.mem_write(
                        Space::Gmu,
                        u64::from(block.addr) + u64::from(i) * 4,
                        word,
                    ),
                }
            }
        }
        self.bus.barrier();
        self.write(regs::FW_INIT_RESULT, 0);
        self.write(regs::BOOT_CONFIG, 2);
        self.write(regs::HFI_QTBL_ADDR, self.cfg.hfi.table);
        self.write(regs::HFI_QTBL_INFO, 1);
        self.write(regs::AHB_FENCE_RANGE_0, g.ahb_fence_range0);
        self.write(regs::CM3_CFG, 0x4052);
        // The patch level goes one byte higher than in the chip id.
        let id = self.cfg.chip_id;
        self.write(regs::HFI_SFR_ADDR, (id & 0xffff_0000) | ((id & 0xff) << 8));
        self.write(regs::PWR_COL_CP_MSG, g.pwr_col_cp_msg);
        self.write(regs::SYS_BUS_CONFIG, 1);
        self.write(regs::ICACHE_CONFIG, 1);
        self.write(regs::DCACHE_CONFIG, 1);
        self.write(regs::INTER_FRAME_CTRL, 0x09c4_0400);
        self.write(regs::RPMH_CTRL, g.rpmh_ctrl);
        self.write_all(g.gbif_list);
    }

    /// Section 4, step 6.
    fn gmu_start(&mut self, queues: &Hfi<'_>) -> Result<(), Fault> {
        // The queue table must be there before the firmware runs.
        queues.init(self.bus);
        let probe = self.bus.read32(regs::FW_PROBE);
        let (mask, want) = (self.cfg.gmu.expected_init_result)(probe)
            .ok_or(fault(Step::GmuStart, Cause::Mismatch(probe)))?;
        // FW_INIT_RESULT was zeroed, so zero cannot show a start.
        need(
            want != 0 && want & !mask == 0,
            Step::GmuStart,
            Cause::Invalid,
        )?;
        self.write(regs::SYSRESET, 1);
        self.write(regs::PWR_COL_CP_RESP, 0);
        self.progress.gmu_released = true;
        self.write(regs::SYSRESET, 0);
        let booted = Condition {
            reg: regs::FW_INIT_RESULT,
            mask,
            want,
        };
        self.wait(Step::GmuStart, booted, 100, 100_000)
    }

    /// Section 4, step 7.
    fn hfi_start(&mut self) -> Result<(), Fault> {
        self.write(regs::HFI_CTRL_INIT, 1);
        let up = Condition {
            reg: regs::HFI_CTRL_STATUS,
            mask: 1,
            want: 1,
        };
        self.wait(Step::HfiStart, up, 100, 10_000)
    }

    /// Section 5: the four messages, then the lowest frequency level.
    fn hfi_messages(&mut self, queues: &mut Hfi<'_>) -> Result<(), Fault> {
        let h = &self.cfg.hfi;
        for (step, id, payload) in [
            (Step::HfiPerfTable, hfi::MSG_PERF_TABLE, h.perf_table),
            (Step::HfiBwTable, hfi::MSG_BW_TABLE, h.bw_table),
            (
                Step::HfiCoreFwStart,
                hfi::MSG_CORE_FW_START,
                h.core_fw_start,
            ),
            (Step::HfiGmuStart, hfi::MSG_START, &[]),
            (Step::GxVote, hfi::MSG_GX_BW_PERF_VOTE, h.gx_vote),
        ] {
            queues
                .send(self.bus, id, payload)
                .map_err(|e| fault(step, Cause::Hfi(e)))?;
        }
        Ok(())
    }

    /// Section 6, first step: ask the GMU to keep the GPU powered.
    fn gpu_set(&mut self) -> Result<(), Fault> {
        oob_set(self.bus, &self.cfg.cp)
    }

    /// Section 6, `hw_init` in the listed order up to the SQE.
    fn hw_init(&mut self) {
        let cp = &self.cfg.cp;
        self.progress.gpu_touched = true;
        self.write(regs::GBIF_HALT, 0);
        self.write(regs::RBBM_GBIF_HALT, 0);
        self.write_all(cp.init_before_hang_detect);
        self.write_all(cp.hang_detect);
        self.write_all(cp.protect);
        self.write_all(cp.init_after_protect);
    }

    fn write64(&mut self, low: u32, value: u64) {
        self.write(reg(Block::Gpu, low), value as u32);
        self.write(reg(Block::Gpu, low + 1), (value >> 32) as u32);
    }

    /// Section 6: ucode, ring, start.
    fn sqe_start(&mut self) {
        let cp = &self.cfg.cp;
        let words = self.cfg.sqe_image.get(4..).unwrap_or(&[]);
        for (i, c) in (0u64..).zip(words.chunks_exact(4)) {
            let word = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
            self.bus.mem_write(Space::Gpu, cp.ucode_va + i * 4, word);
        }
        self.bus.barrier();
        self.write64(regs::CP_SQE_INSTR_BASE, cp.ucode_va);
        self.write64(regs::CP_RB_BASE, cp.ring_va);
        self.write(regs::CP_RB_CNTL, cp.rb_cntl);
        self.write64(regs::CP_RB_RPTR_ADDR, cp.rptr_va);
        self.write(regs::CP_SQE_CNTL, 1);
    }

    /// Wait for the ring to be consumed and the GPU to be idle (section 7).
    fn idle(&mut self, step: Step, wptr: u32) -> Result<(), Fault> {
        let ignore = self.cfg.cp.rbbm_idle_ignore;
        let done = wait_until(self.bus, 100, IDLE_TIMEOUT_US, |b| {
            b.read32(regs::CP_RB_RPTR) == wptr
                && b.read32(regs::GPU_CX_BUSY_STATUS) & regs::GPUBUSYIGNAHB == 0
                && b.read32(regs::RBBM_STATUS) & !ignore == 0
        });
        need(done, step, Cause::Timeout)
    }

    /// Put a short packet built by `build` in the ring and wait for idle.
    fn submit_direct(
        &mut self,
        step: Step,
        ring: &mut Ring,
        build: impl FnOnce(&mut Stream<'_>) -> Result<(), Pm4Error>,
    ) -> Result<(), Fault> {
        let mut words = [0u32; 16];
        let mut s = Stream::new(&mut words);
        build(&mut s).map_err(|e| fault(step, Cause::Pm4(e)))?;
        let rptr = self.bus.read32(regs::CP_RB_RPTR);
        let (bus, base) = (&mut *self.bus, self.cfg.cp.ring_va);
        ring.push_with(rptr, s.words(), |at, value| {
            bus.mem_write(Space::Gpu, base + u64::from(at) * 4, value);
        })
        .map_err(|e| fault(step, Cause::Ring(e)))?;
        kick(self.bus, &self.cfg.cp, step, ring.wptr())?;
        self.idle(step, ring.wptr())
    }

    fn me_init(&mut self) -> Result<Ring, Fault> {
        let mut ring = Ring::new(RING_DWORDS).map_err(|e| fault(Step::MeInit, Cause::Ring(e)))?;
        self.submit_direct(Step::MeInit, &mut ring, |s| s.me_init())?;
        Ok(ring)
    }

    /// Section 7, step 2.
    fn zap(&mut self) -> Result<i32, Fault> {
        self.gate
            .authenticate(self.scm, &self.cfg.zap)
            .map_err(|e| fault(Step::Zap, Cause::Pas(e)))?;
        Ok(0)
    }

    /// Section 7, step 3.
    fn secure_mode(&mut self, ring: &mut Ring) -> Result<(), Fault> {
        self.submit_direct(Step::SecureMode, ring, |s| s.leave_secure_mode())
    }

    /// Section 8.
    fn test_submit(
        &mut self,
        ring: &mut Ring,
        fences: &mut Fences,
    ) -> Result<TestObservation, Fault> {
        let step = Step::TestSubmit;
        let cp = &self.cfg.cp;
        let mut words = [0u32; 16];
        let mut ib = Stream::new(&mut words);
        ib.mem_write(DeviceAddr(cp.test_va), &[TEST_WORD])
            .map_err(|e| fault(step, Cause::Pm4(e)))?;
        for (i, &w) in (0u64..).zip(ib.words()) {
            self.bus.mem_write(Space::Gpu, cp.ib_va + i * 4, w);
        }
        let ib_dwords = ib.len() as u32;
        self.bus.mem_write(Space::Gpu, cp.test_va, 0);
        self.bus.mem_write(Space::Gpu, cp.fence_va, fences.issued());

        let rptr = self.bus.read32(regs::CP_RB_RPTR);
        let (bus, base) = (&mut *self.bus, cp.ring_va);
        let seq = ring
            .submit_with(
                rptr,
                fences,
                DeviceAddr(cp.ib_va),
                ib_dwords,
                DeviceAddr(cp.fence_va),
                |at, value| bus.mem_write(Space::Gpu, base + u64::from(at) * 4, value),
            )
            .map_err(|e| fault(step, Cause::Ring(e)))?;
        kick(self.bus, &self.cfg.cp, step, ring.wptr())?;

        let fence_va = cp.fence_va;
        let passed = wait_until(self.bus, 100, FENCE_TIMEOUT_US, |b| {
            fences.observe(b.mem_read(Space::Gpu, fence_va)).is_ok() && fences.passed(seq)
        });
        need(passed, step, Cause::Timeout)?;
        let read = self.bus.mem_read(Space::Gpu, cp.test_va);
        need(read == TEST_WORD, step, Cause::Mismatch(read))?;
        Ok(TestObservation {
            expected: TEST_WORD,
            read,
            fence_passed: passed,
        })
    }
}

/// The file is a header word, which the GPU is not given, then the microcode,
/// whose first word holds the version.
fn sqe_version(image: &[u8]) -> Result<u32, Fault> {
    let bad = fault(Step::Firmware, Cause::Invalid);
    if image.len() <= 8 || !image.len().is_multiple_of(4) {
        return Err(bad);
    }
    match image {
        [_, _, _, _, a, b, c, d, ..] => Ok(u32::from_le_bytes([*a, *b, *c, *d])),
        _ => Err(bad),
    }
}
