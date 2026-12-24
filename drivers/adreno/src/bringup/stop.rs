//! The stop and reset path: from any point of the bring-up to a
//! [`ResetObservation`]. Every `true` in it is either read back or follows
//! from a step that never ran. Nothing is retried.

use super::{regs, Config};
use crate::bus::{modify, poll, wait_until, Bus, Condition};
use crate::state::ResetObservation;

/// How far the bring-up got. A flag is set before the writes it names.
#[derive(Clone, Copy, Debug, Default)]
pub struct Progress {
    pub hardware_written: bool,
    /// The GCC clocks run, so GPUCC can be read.
    pub gpucc_reachable: bool,
    pub cx_requested: bool,
    /// The GPUCC clocks run, so GMU and SMMU registers can be read.
    pub gmu_clocked: bool,
    pub smmu_written: bool,
    /// The GMU was taken out of reset: from here on work may be running.
    pub gmu_released: bool,
    pub gpu_touched: bool,
}

/// Registers read before anything is switched off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Diagnostics {
    pub rbbm_status: Option<u32>,
    pub rbbm_int0: Option<u32>,
    pub rbbm_status3: Option<u32>,
    pub gmu2host_info: Option<u32>,
    /// GPU and GMU context fault status.
    pub fsr: [Option<u32>; 2],
}

const STEP_US: u32 = 10;
const NOTHING: ResetObservation = ResetObservation {
    gmu_forced_off: false,
    gx_collapsed: false,
    cx_collapsed: false,
    smmu_context_disabled: false,
};

pub(super) fn stop<B: Bus>(
    bus: &mut B,
    cfg: &Config<'_>,
    p: &Progress,
) -> (Option<ResetObservation>, Diagnostics) {
    let mut d = Diagnostics::default();
    if !p.hardware_written {
        return (None, d);
    }
    if !p.gpucc_reachable {
        // Reading an unpowered block may reset the phone: confirm nothing.
        return (Some(NOTHING), d);
    }
    let timeout = cfg.stop.timeout_us;
    let off = Condition {
        reg: regs::GPU_CX_GDS_HW_STATUS,
        mask: cfg.power.gdsc_on,
        want: 0,
    };
    let collapse = |bus: &mut B| {
        modify(
            bus,
            regs::GPU_CX_GDSCR,
            regs::GDSC_SW_COLLAPSE,
            regs::GDSC_SW_COLLAPSE,
        );
        poll(bus, off, STEP_US, timeout)
    };

    if off.holds(bus.read32(off.reg)) {
        // CX is off, so nothing in it can be read. Only what never ran is
        // confirmed.
        let cx = collapse(bus);
        let o = ResetObservation {
            gmu_forced_off: cx && !p.gmu_released,
            gx_collapsed: cx && !p.gmu_released,
            cx_collapsed: cx,
            smmu_context_disabled: cx && !p.smmu_written,
        };
        return (Some(o), d);
    }

    // GPU registers are read only while GX reports power.
    let gx_powered =
        p.gpu_touched && bus.read32(regs::SPTPRAC_PWR_CLK_STATUS) & regs::GX_HM_GDSC_POWER_OFF == 0;
    if gx_powered {
        d.rbbm_status = Some(bus.read32(regs::RBBM_STATUS));
        d.rbbm_int0 = Some(bus.read32(regs::RBBM_INT_0_STATUS));
        d.rbbm_status3 = Some(bus.read32(regs::RBBM_STATUS3));
    }
    if p.gmu_released {
        d.gmu2host_info = Some(bus.read32(crate::hfi::GMU2HOST_INTR_INFO));
    }
    if p.smmu_written {
        d.fsr = [
            Some(bus.read32(cfg.smmu.gpu.fsr_reg())),
            Some(bus.read32(cfg.smmu.gmu.fsr_reg())),
        ];
    }
    if gx_powered {
        bus.write32(regs::GBIF_HALT, cfg.stop.gbif_halt);
    }

    let mut o = ResetObservation {
        gmu_forced_off: !p.gmu_clocked,
        gx_collapsed: !p.gmu_released,
        cx_collapsed: false,
        smmu_context_disabled: !p.smmu_written,
    };
    if p.gmu_clocked {
        if p.gmu_released {
            for w in cfg.stop.force_off {
                bus.write32(w.reg, w.value);
            }
        }
        bus.write32(regs::SYSRESET, 1);
        o.gmu_forced_off = bus.read32(regs::SYSRESET) & 1 == 1;
    }
    if p.gmu_released {
        let gx_off = Condition {
            reg: regs::SPTPRAC_PWR_CLK_STATUS,
            mask: regs::GX_HM_GDSC_POWER_OFF,
            want: regs::GX_HM_GDSC_POWER_OFF,
        };
        o.gx_collapsed = poll(bus, gx_off, STEP_US, timeout);
    }
    if p.smmu_written {
        let mut disabled = true;
        for ctx in [&cfg.smmu.gpu, &cfg.smmu.gmu] {
            use crate::smmu::SmmuReg::{Sctlr, Smr};
            // Unroute the stream first, then stop translation.
            let writes = [
                (ctx.at(Smr), ctx.smr_invalid),
                (ctx.at(Sctlr), ctx.sctlr_disabled),
            ];
            for (r, v) in writes {
                bus.write32(r, v);
            }
            disabled &= wait_until(bus, STEP_US, timeout, |b| {
                writes.iter().all(|&(r, v)| b.read32(r) == v)
            });
        }
        o.smmu_context_disabled = disabled;
    }
    // With the GMU or GX possibly running, CX stays up: cutting it under them
    // is not a documented step, and the memory stays quarantined either way.
    if o.gmu_forced_off && o.gx_collapsed {
        o.cx_collapsed = collapse(bus);
    }
    (Some(o), d)
}
