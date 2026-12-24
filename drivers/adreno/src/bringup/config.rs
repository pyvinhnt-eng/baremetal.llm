//! Inputs of the bring-up. No type here has a default: what the documents do
//! not give must be stated by the caller.

use super::{fault, need, Cause, Fault, Step, RING_DWORDS};
use crate::bus::{Block, Condition, Reg, RegWrite};
use crate::gmu_fw::{self, BlockLayout, Firmware, Window};
use crate::hfi::{self, Hfi};
use crate::pas::{PasError, PasGate, ZapImage, ZAP_REGION};
use crate::rpmh::BW_ADDRS;
use crate::smmu::{self, SmmuError};
use crate::state::ResourceObservation;

/// `CP_PROTECT_CNTL`, then the 48 slots of the CP protected range list.
pub const CP_PROTECT: core::ops::RangeInclusive<u32> = 0x084f..=0x087f;

/// Section 1.
#[derive(Clone, Copy, Debug)]
pub struct PowerParams<'a> {
    /// Enable and halted bits of a branch clock register.
    pub cbcr_enable: u32,
    pub cbcr_off: u32,
    pub cbcr_timeout_us: u32,
    /// The "powered" bit of the GDSC hardware status.
    pub gdsc_on: u32,
    pub gmu_sleep_wake_mask: u32,
    pub gmu_sleep_wake_value: u32,
    /// The GMU's clock source and divider, after the GPUCC branch clocks.
    pub gmu_clock: &'a [Update],
}

/// A read-modify-write, then a wait until the bits of `clears` are 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Update {
    pub reg: Reg,
    pub mask: u32,
    pub value: u32,
    pub clears: u32,
}

/// Section 2.
#[derive(Clone, Copy, Debug)]
pub struct SmmuParams<'a> {
    /// SMMU writes needed before the two contexts (global registers, TLB
    /// invalidation). Not documented; an empty list states that none are.
    pub setup: &'a [RegWrite],
    /// The `IDR1` that the offsets below were made for. Any other value stops
    /// the bring-up before the first SMMU write.
    pub idr1: u32,
    pub gpu: smmu::Context<'a>,
    pub gmu: smmu::Context<'a>,
}

/// Section 3.
#[derive(Clone, Copy, Debug)]
pub struct RscParams<'a> {
    pub hidden_tcs_addr: u32,
    pub hidden_tcs_data: u32,
    /// `0x4510` and `0x4514`, assigned by the caller.
    pub match_lo: u32,
    pub match_hi: u32,
    /// Everything the summary leaves out, written before the sequencer start
    /// address (candidate: [`crate::rpmh::RSC_REST`]).
    pub rest: &'a [RegWrite],
}

/// Section 4, step 2.
#[derive(Clone, Copy, Debug)]
pub struct RpmhWake {
    /// The "PDC sleep status is set" test.
    pub sleeping: Condition,
    /// The final "write 0".
    pub release: RegWrite,
}

/// Section 4.
#[derive(Clone, Copy, Debug)]
pub struct GmuParams<'a> {
    pub layout: BlockLayout,
    /// Load windows besides ITCM, DTCM, icache and dummy.
    pub extra_windows: &'a [Window],
    /// Only to wake from a GPU sleep. `None` for a cold start.
    pub rpmh_wake: Option<RpmhWake>,
    pub ahb_fence_range0: u32,
    pub pwr_col_cp_msg: u32,
    /// Bus interface writes just before the start. May be empty.
    pub gbif_list: &'a [RegWrite],
    pub rpmh_ctrl: u32,
    /// From the firmware version at `DTCM_START + 0xff8` to the mask and
    /// value of the `FW_INIT_RESULT` that means success; `None` refuses.
    pub expected_init_result: fn(u32) -> Option<(u32, u32)>,
}

/// Section 5.
#[derive(Clone, Copy, Debug)]
pub struct HfiParams<'a> {
    /// GMU address of the 16 KiB queue table.
    pub table: u32,
    /// Ids of the command, response and (if any) debug queue.
    pub queue_ids: &'a [u8],
    /// Message payloads (header excluded). `MSG_START` has none.
    pub perf_table: &'a [u32],
    pub bw_table: &'a [u32],
    pub core_fw_start: &'a [u32],
    pub gx_vote: &'a [u32],
    /// The four BCM addresses read from this phone's CMD-DB.
    pub cmd_db_bw_addrs: [u32; 4],
}

/// The out-of-band `GPU_SET` request. The documents and Mesa disagree on the
/// bit numbers, so registers and bits are inputs.
#[derive(Clone, Copy, Debug)]
pub struct OobParams {
    pub request: RegWrite,
    pub ack: Condition,
    pub ack_clear: RegWrite,
    pub release: RegWrite,
}

/// Sections 6 to 8.
#[derive(Clone, Copy, Debug)]
pub struct CpParams<'a> {
    pub oob: OobParams,
    /// `hw_init` from the TSB registers to UBWC.
    pub init_before_hang_detect: &'a [RegWrite],
    pub hang_detect: &'a [RegWrite],
    /// `CP_PROTECT_CNTL` first, then the slots in use, ending with the last
    /// slot.
    pub protect: &'a [RegWrite],
    /// `CP_APRIV_CNTL`, interrupt mask.
    pub init_after_protect: &'a [RegWrite],
    /// The `RBBM_STATUS` bit or bits (of 0 and 1) that may stay set while
    /// idle.
    pub rbbm_idle_ignore: u32,
    /// Encoded ring size and block size.
    pub rb_cntl: u32,
    /// Bits of `AHB_FENCE_STATUS` that mean the write was dropped.
    pub fence_dropped: u32,
    pub fence_retries: u32,
    /// GPU addresses.
    pub ucode_va: u64,
    pub ring_va: u64,
    pub rptr_va: u64,
    pub ib_va: u64,
    pub fence_va: u64,
    pub test_va: u64,
}

/// The forced power-off. Its steps are not in the documents. An empty
/// `force_off` states that none are known: GX is then not shown to be off
/// after a fault, the memory stays quarantined and the phone must be reset.
#[derive(Clone, Copy, Debug)]
pub struct StopParams<'a> {
    pub force_off: &'a [RegWrite],
    /// Value for `GBIF_HALT`.
    pub gbif_halt: u32,
    pub timeout_us: u32,
}

/// Every input of one bring-up.
#[derive(Clone, Copy, Debug)]
pub struct Config<'a> {
    /// Read from the hardware by the caller.
    pub chip_id: u32,
    pub resources: ResourceObservation,
    pub gmu_image: &'a [u8],
    pub sqe_image: &'a [u8],
    pub zap: ZapImage,
    pub power: PowerParams<'a>,
    pub smmu: SmmuParams<'a>,
    pub rsc: RscParams<'a>,
    pub gmu: GmuParams<'a>,
    pub hfi: HfiParams<'a>,
    pub cp: CpParams<'a>,
    pub stop: StopParams<'a>,
}

/// Every write of `list` is in one of `blocks`.
fn within(list: &[RegWrite], blocks: &[Block]) -> bool {
    list.iter().all(|w| blocks.contains(&w.reg.block))
}

/// The control register first, then slots in rising order, the last one used.
fn protects(list: &[RegWrite]) -> bool {
    let at = |w: Option<&RegWrite>| w.map(|w| w.reg.offset);
    within(list, &[Block::Gpu])
        && list.len() > 2
        && at(list.first()) == Some(*CP_PROTECT.start())
        && at(list.last()) == Some(*CP_PROTECT.end())
        && list.is_sorted_by(|a, b| a.reg.offset < b.reg.offset)
}

/// A list that must be given.
fn required(list: &[RegWrite], blocks: &[Block]) -> bool {
    !list.is_empty() && within(list, blocks)
}

impl<'a> Config<'a> {
    pub(super) fn queues(&self) -> Result<Hfi<'a>, Fault> {
        let h = &self.hfi;
        Hfi::new(h.table, h.queue_ids).map_err(|e| fault(Step::Config, Cause::Hfi(e)))
    }

    /// Check everything that can be checked before the first write, and parse
    /// the GMU image.
    pub(super) fn validate(&self, gate: &PasGate) -> Result<Firmware<'a>, Fault> {
        let invalid = |ok| need(ok, Step::Config, Cause::Invalid);
        if let Some(code) = gate.refused() {
            return Err(fault(Step::Config, Cause::Pas(PasError::Refused(code))));
        }
        let p = &self.power;
        invalid(
            p.cbcr_enable != 0
                && p.cbcr_off != 0
                && p.cbcr_timeout_us != 0
                && p.gdsc_on != 0
                && p.gmu_sleep_wake_mask != 0
                && p.gmu_sleep_wake_value & !p.gmu_sleep_wake_mask == 0
                && !p.gmu_clock.is_empty()
                && p.gmu_clock.iter().all(|u| {
                    [Block::Gcc, Block::Gpucc].contains(&u.reg.block)
                        && u.mask != 0
                        && u.value & !u.mask == 0
                }),
        )?;

        invalid(within(self.smmu.setup, &[Block::Smmu]))?;
        let (a, b) = (&self.smmu.gpu, &self.smmu.gmu);
        for (ctx, stream) in [(a, smmu::GPU_STREAM), (b, smmu::GMU_STREAM)] {
            ctx.plan(stream)
                .map_err(|e| fault(Step::Config, Cause::Smmu(e)))?;
        }
        let banks = smmu::Geometry::from_idr1(self.smmu.idr1).banks;
        invalid(a.bank < banks && b.bank < banks && a.asid != b.asid)?;
        need(
            a.bank != b.bank && a.smr_index != b.smr_index,
            Step::Config,
            Cause::Smmu(SmmuError::Bank),
        )?;

        let r = &self.rsc;
        invalid(
            [r.match_lo, r.match_hi] == [0x4510, 0x4514]
                || [r.match_lo, r.match_hi] == [0x4514, 0x4510],
        )?;
        invalid(required(r.rest, &[Block::Rscc, Block::Pdc, Block::PdcSeq]))?;

        let g = &self.gmu;
        invalid(g.rpmh_ctrl != 0 && within(g.gbif_list, &[Block::Gpu, Block::Gmu]))?;

        let h = &self.hfi;
        self.queues()?;
        invalid(h.table > gmu_fw::DUMMY.0 && h.table < gmu_fw::GMU_VA_LIMIT - hfi::TABLE_BYTES)?;
        for payload in [h.perf_table, h.bw_table, h.core_fw_start, h.gx_vote] {
            invalid(!payload.is_empty() && payload.len() < hfi::MAX_DWORDS as usize - 3)?;
        }
        invalid(h.cmd_db_bw_addrs == BW_ADDRS && BW_ADDRS.iter().all(|a| h.bw_table.contains(a)))?;

        let c = &self.cp;
        invalid(
            c.rbbm_idle_ignore != 0 && c.rbbm_idle_ignore & !super::regs::RBBM_CP_AHB_MASTERS == 0,
        )?;
        invalid(
            c.oob.request.value != 0
                && c.oob.ack.mask != 0
                && c.oob.ack.want != 0
                && c.fence_dropped != 0
                && protects(c.protect)
                && required(c.hang_detect, &[Block::Gpu])
                && required(c.init_before_hang_detect, &[Block::Gpu])
                && required(c.init_after_protect, &[Block::Gpu]),
        )?;
        let ranges = [
            (c.ucode_va, self.sqe_image.len() as u64),
            (c.ring_va, u64::from(RING_DWORDS) * 4),
            (c.rptr_va, 4),
            (c.ib_va, 64),
            (c.fence_va, 4),
            (c.test_va, 4),
        ];
        for (i, &(base, len)) in ranges.iter().enumerate() {
            invalid(crate::DeviceAddr(base).valid(len, 4))?;
            // `valid` bounds both ends below 2^49.
            invalid(
                ranges
                    .iter()
                    .take(i)
                    .all(|&(o, l)| base >= o + l || o >= base + len),
            )?;
        }
        invalid(c.ring_va.is_multiple_of(4096))?;

        invalid(
            self.stop.timeout_us != 0 && within(self.stop.force_off, &[Block::Gpu, Block::Gmu]),
        )?;
        invalid(
            self.zap.metadata_phys != 0
                && self.zap.metadata_phys & 3 == 0
                && self.zap.load_size != 0
                && self.zap.load_size <= ZAP_REGION.1,
        )?;

        let fw = gmu_fw::parse(self.gmu_image, &g.layout, g.extra_windows)
            .map_err(|e| fault(Step::Firmware, Cause::Firmware(e)))?;
        // Nothing may be loaded over the queues.
        let (start, end) = (u64::from(h.table), u64::from(h.table + hfi::TABLE_BYTES));
        let used = fw
            .blocks()
            .map(|b| (b.addr, b.data.len() as u64))
            .chain(fw.maps().map(|m| (m.addr, u64::from(m.len))));
        for (at, len) in used {
            let at = u64::from(at);
            need(
                at >= end || at + len <= start,
                Step::Firmware,
                Cause::Invalid,
            )?;
        }
        Ok(fw)
    }
}
