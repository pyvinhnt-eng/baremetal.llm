//! GPU SMMU context bank set-up as an ordered write plan.
//!
//! The documents give the stream ids and masks. Register offsets and field
//! encodings are the SMMUv2 architecture's, as in OpenBSD's `smmureg.h`; where
//! the banks start is read from `IDR1`. Which bank and stream entry are free,
//! and the values that depend on the page tables, are inputs. The order is
//! checked: a bank is fully described before translation is enabled, and a
//! stream is routed to it only after that.

use crate::bus::{Block, Condition, Reg, RegWrite};

/// GPU stream id and mask (`sm8250.dtsi`).
pub const GPU_STREAM: (u32, u32) = (0, 0x401);
/// GMU stream id and mask.
pub const GMU_STREAM: (u32, u32) = (5, 0x400);
/// Context banks the vendor kernel leaves to the hypervisor.
pub const HYPERVISOR_BANKS: core::ops::RangeInclusive<u32> = 5..=7;

/// The registers of one context, in the SMMU block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmmuReg {
    /// Selects the 64-bit table format.
    Cba2r,
    Cbar,
    Tcr2,
    Ttbr0Lo,
    Ttbr0Hi,
    Tcr,
    Mair0,
    Mair1,
    Sctlr,
    S2cr,
    Smr,
}

impl SmmuReg {
    pub const ALL: [SmmuReg; 11] = [
        SmmuReg::Cba2r,
        SmmuReg::Cbar,
        SmmuReg::Tcr2,
        SmmuReg::Ttbr0Lo,
        SmmuReg::Ttbr0Hi,
        SmmuReg::Tcr,
        SmmuReg::Mair0,
        SmmuReg::Mair1,
        SmmuReg::Sctlr,
        SmmuReg::S2cr,
        SmmuReg::Smr,
    ];
}

const fn smmu(offset: u32) -> Reg {
    Reg {
        block: Block::Smmu,
        offset,
    }
}

/// `CBA2R`: 64-bit translation tables.
pub const CBA2R_VA64: u32 = 1;
/// `CBAR`: stage 1 with stage 2 bypassed, write-back, non-shareable bypass.
pub const CBAR_STAGE1: u32 = 0x0001_f300;
/// `S2CR` for a stream that translates through `bank`.
pub const fn s2cr_translate(bank: u32) -> u32 {
    bank & 0xff
}
/// A valid stream match entry.
pub const fn smr_encode(id: u32, mask: u32) -> u32 {
    1 << 31 | (mask & 0x7fff) << 16 | (id & 0x7fff)
}

/// Where the register pages are, from `IDR1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    pub page: u32,
    /// Offset of context bank 0.
    pub banks_at: u32,
    pub banks: u32,
}

impl Geometry {
    /// Offset of `IDR1` in the SMMU block.
    pub const IDR1: u32 = 0x24;
    /// Offset of `IDR0`, whose low byte is the number of stream entries.
    pub const IDR0: u32 = 0x20;
    /// Offset of the first stream match entry; bit 31 of an entry is "valid".
    pub const SMR0: u32 = 0x800;
    pub const SMR_VALID: u32 = 1 << 31;
    /// Offset of `sCR0`, and its bit that lets every stream bypass.
    pub const SCR0: u32 = 0;
    pub const CLIENTPD: u32 = 1;

    pub const fn from_idr1(idr1: u32) -> Self {
        let page = if idr1 >> 31 == 1 { 0x1_0000 } else { 0x1000 };
        Geometry {
            page,
            banks_at: page << (((idr1 >> 28) & 7) + 1),
            banks: idr1 & 0xff,
        }
    }

    /// The offsets of a bank and stream entry, in [`SmmuReg::ALL`] order, and
    /// of the bank's fault status register.
    pub const fn offsets(&self, bank: u32, smr_index: u32) -> ([u32; 11], u32) {
        let cb = self.banks_at + bank * self.page;
        (
            [
                self.page + 0x800 + bank * 4,
                self.page + bank * 4,
                cb + 0x10,
                cb + 0x20,
                cb + 0x24,
                cb + 0x30,
                cb + 0x38,
                cb + 0x3c,
                cb,
                0xc00 + smr_index * 4,
                0x800 + smr_index * 4,
            ],
            cb + 0x58,
        )
    }
}

/// Bits of a context bank's `FSR` that show the translation table format
/// (read only, Arm IHI 0062). They are not faults: a 64-bit bank reads `0x400`.
pub const FSR_FORMAT: u32 = 0b11 << 9;

/// Everything about one context bank. No field has a default.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub bank: u32,
    pub smr_index: u32,
    /// Register offsets, in [`SmmuReg::ALL`] order.
    pub offsets: [u32; 11],
    /// Fault status register offset.
    pub fsr: u32,
    pub cba2r: u32,
    pub cbar: u32,
    pub tcr2: u32,
    /// Physical address of the translation table root.
    pub table_root: u64,
    /// Tags this context's TLB entries. The banks share a TLB, so it must
    /// differ between them, and 0 is refused.
    pub asid: u16,
    pub tcr: u32,
    pub mair0: u32,
    pub mair1: u32,
    pub sctlr_enabled: u32,
    pub sctlr_disabled: u32,
    pub s2cr: u32,
    /// The stream match value for a stream id and mask.
    pub smr_encode: fn(u32, u32) -> u32,
    pub smr_invalid: u32,
    /// Write order, each register once.
    pub order: &'a [SmmuReg],
}

/// Why a plan was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmmuError {
    Bank,
    TableRoot,
    Asid,
    Offsets,
    Order,
    /// Enabled and disabled values cannot be told apart.
    Values,
}

impl Context<'_> {
    pub fn at(&self, r: SmmuReg) -> Reg {
        Reg {
            block: Block::Smmu,
            offset: self.offsets[r as usize],
        }
    }

    pub const fn fsr_reg(&self) -> Reg {
        Reg {
            block: Block::Smmu,
            offset: self.fsr,
        }
    }

    /// Drop this context's TLB entries: invalidate by ASID, start a sync, and
    /// the condition that shows it is done. `SCTLR` is the bank's first
    /// register.
    pub const fn tlb_flush(&self) -> ([RegWrite; 2], Condition) {
        let cb = self.offsets[SmmuReg::Sctlr as usize];
        (
            [
                RegWrite {
                    reg: smmu(cb + 0x610),
                    value: self.asid as u32,
                },
                RegWrite {
                    reg: smmu(cb + 0x7f0),
                    value: 0,
                },
            ],
            Condition {
                reg: smmu(cb + 0x7f4),
                mask: 1,
                want: 0,
            },
        )
    }

    fn value(&self, r: SmmuReg, stream: (u32, u32)) -> u32 {
        match r {
            SmmuReg::Cba2r => self.cba2r,
            SmmuReg::Cbar => self.cbar,
            SmmuReg::Tcr2 => self.tcr2,
            SmmuReg::Ttbr0Lo => self.table_root as u32,
            SmmuReg::Ttbr0Hi => (self.table_root >> 32) as u32 | (u32::from(self.asid) << 16),
            SmmuReg::Tcr => self.tcr,
            SmmuReg::Mair0 => self.mair0,
            SmmuReg::Mair1 => self.mair1,
            SmmuReg::Sctlr => self.sctlr_enabled,
            SmmuReg::S2cr => self.s2cr,
            SmmuReg::Smr => (self.smr_encode)(stream.0, stream.1),
        }
    }

    /// The writes for `stream`, in the given order.
    pub fn plan(&self, stream: (u32, u32)) -> Result<[RegWrite; 11], SmmuError> {
        if HYPERVISOR_BANKS.contains(&self.bank) {
            return Err(SmmuError::Bank);
        }
        if self.table_root == 0 || self.table_root & 0xfff != 0 || self.table_root >= 1 << 48 {
            return Err(SmmuError::TableRoot);
        }
        if self.asid == 0 {
            return Err(SmmuError::Asid);
        }
        let all = self.offsets.iter().chain(core::iter::once(&self.fsr));
        if all
            .clone()
            .enumerate()
            .any(|(i, o)| o % 4 != 0 || all.clone().take(i).any(|p| p == o))
        {
            return Err(SmmuError::Offsets);
        }
        if self.sctlr_enabled == self.sctlr_disabled
            || (self.smr_encode)(stream.0, stream.1) == self.smr_invalid
        {
            return Err(SmmuError::Values);
        }
        let pos = |r: SmmuReg| self.order.iter().position(|&x| x == r);
        if self.order.len() != SmmuReg::ALL.len() || SmmuReg::ALL.iter().any(|&r| pos(r).is_none())
        {
            return Err(SmmuError::Order);
        }
        let described = [
            SmmuReg::Cba2r,
            SmmuReg::Cbar,
            SmmuReg::Tcr2,
            SmmuReg::Ttbr0Lo,
            SmmuReg::Ttbr0Hi,
            SmmuReg::Tcr,
            SmmuReg::Mair0,
            SmmuReg::Mair1,
        ];
        if described.iter().any(|&r| pos(r) > pos(SmmuReg::Sctlr))
            || pos(SmmuReg::Sctlr) > pos(SmmuReg::S2cr)
            || pos(SmmuReg::S2cr) > pos(SmmuReg::Smr)
        {
            return Err(SmmuError::Order);
        }
        let mut out = [RegWrite {
            reg: self.at(SmmuReg::Cbar),
            value: 0,
        }; 11];
        for (w, &r) in out.iter_mut().zip(self.order) {
            *w = RegWrite {
                reg: self.at(r),
                value: self.value(r, stream),
            };
        }
        Ok(out)
    }
}
