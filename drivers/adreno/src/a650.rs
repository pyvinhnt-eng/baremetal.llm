//! The A650's own values, for [`crate::bringup::Config`].
//!
//! Recorded on the owner's POCO F3 on 2026-12-23: Android's register writes
//! at six GPU wake-ups, equal in all six, plus the phone's device tree. See
//! `docs/phase26/BRINGUP-VALUES.md` and `docs/phase26/evidence-gpu-wake/`.
//! Nothing here has run without Android yet.

use crate::bringup::Update;
use crate::bus::{reg, Block, Condition, RegWrite};
use crate::hfi;

const fn gpu(offset: u32, value: u32) -> RegWrite {
    RegWrite {
        reg: reg(Block::Gpu, offset),
        value,
    }
}

pub const AHB_FENCE_RANGE_0: u32 = 0x80a0_08a0;
pub const RPMH_CTRL: u32 = 0xf11;
/// Ring of 32 KiB, read pointer written back every 32 bytes.
pub const RB_CNTL: u32 = 0x20c;
/// Just before the GMU start.
pub const GBIF_START: [RegWrite; 1] = [gpu(0x3c45, 0)];

/// `IDR1` of the GPU's SMMU: 4 KiB pages, banks from `0x8000`, five banks.
/// **Reported** by another A650; the bring-up compares it before any write.
pub const SMMU_IDR1: u32 = 0x2000_0005;
/// Context settings for page tables with 39-bit addresses, 4 KiB pages and
/// `MAIR` slot 0 non-cacheable. **Reported** by another A650. The fields are
/// the architecture's (Arm IHI 0062): `TCR` has `T0SZ` 25 and no upper half,
/// `TCR2` 36-bit output, `SCTLR` translation on with faults reported.
pub const SMMU_TCR: u32 = 0x0080_3519;
pub const SMMU_TCR2: u32 = 0x0003_8071;
pub const SMMU_MAIR0: u32 = 0xf404_ff44;
pub const SMMU_SCTLR: u32 = 0x00c0_00e7;
/// `S2CR` shareability "non-shareable" next to the bank number.
pub const SMMU_S2CR_SHARE: u32 = 0x300;

/// GMU clock: 200 MHz from half of GPLL0, no GPU PLL. **Reported** by another
/// A650 and an A690; the trace shows the same clock parents.
pub const GMU_CLOCK: [Update; 3] = [
    update(Block::Gcc, 0x5_2000, 1 << 16, 1 << 16, 0),
    update(Block::Gpucc, 0x1124, 0x0010_371f, 0x0010_0602, 0),
    // Take the new setting over; the hardware clears the bit.
    update(Block::Gpucc, 0x1120, 1, 1, 1),
];

const fn update(block: Block, offset: u32, mask: u32, value: u32, clears: u32) -> Update {
    Update {
        reg: reg(block, offset),
        mask,
        value,
        clears,
    }
}

/// The version word of this phone's `a650_gmu.bin`.
pub const GMU_VERSION: u32 = 0x2001_0008;

/// Mask and value of `FW_INIT_RESULT` after a good start. The version is from
/// this phone's image; the result is what an A650 with the same image (equal
/// CRC-32) reported without Linux. Any other version is refused.
pub fn init_result(version: u32) -> Option<(u32, u32)> {
    (version == GMU_VERSION).then_some((0x1ff, 0x100))
}

const fn host2gmu(bit: u32) -> RegWrite {
    RegWrite {
        reg: hfi::HOST2GMU_INTR_SET,
        value: 1 << bit,
    }
}

/// The request that keeps the GPU powered while the CPU programs it.
pub const OOB_GPU: crate::bringup::OobParams = crate::bringup::OobParams {
    request: host2gmu(30),
    ack: Condition {
        reg: hfi::GMU2HOST_INTR_INFO,
        mask: 1 << 31,
        want: 1 << 31,
    },
    ack_clear: RegWrite {
        reg: hfi::GMU2HOST_INTR_CLR,
        value: 1 << 31,
    },
    release: host2gmu(31),
};

/// From the secure range registers to UBWC. Android sets a secure range
/// (`0xec000000`, 256 MiB); we have none, so those four are zero, as
/// `ADRENO-HARDWARE.md` section 6 lists. Left out: performance counters,
/// clock gating, preemption and the texture filter weights.
pub const INIT: [RegWrite; 39] = [
    gpu(0xf803, 0),
    gpu(0xf800, 0),
    gpu(0xf801, 0),
    gpu(0xf802, 0),
    gpu(0x0842, 0x0000_0001),
    gpu(0x0c01, 0x0000_0001),
    gpu(0x8601, 0x0000_0001),
    gpu(0x8e05, 0x0000_0001),
    gpu(0x9e01, 0x0000_0001),
    gpu(0xbe05, 0x0000_0001),
    gpu(0xa601, 0x0000_0001),
    gpu(0x9601, 0x0000_0001),
    gpu(0x0e00, 0x0000_0001),
    gpu(0xae01, 0x0000_0001),
    gpu(0xb601, 0x0000_0001),
    gpu(0xf810, 0x0000_0001),
    gpu(0x3c03, 0x0007_1620),
    gpu(0x3c04, 0x0007_1620),
    gpu(0x3c05, 0x0007_1620),
    gpu(0x3c06, 0x0007_1620),
    gpu(0x0011, 0x0000_0003),
    gpu(0x050b, 0xffff_ffff),
    gpu(0x0e05, 0xffff_ffc0),
    gpu(0x0e06, 0x0001_ffff),
    gpu(0x0e09, 0xffff_f000),
    gpu(0x0e0a, 0x0001_ffff),
    gpu(0x0e07, 0xffff_f000),
    gpu(0x0e08, 0x0001_ffff),
    gpu(0x0e18, 0x0000_0804),
    gpu(0x0e17, 0x0000_0004),
    gpu(0x08c2, 0x0200_0140),
    gpu(0x08c1, 0x8040_362c),
    gpu(0x08c3, 0x0000_0080),
    gpu(0x9e00, 0x0030_0000),
    gpu(0x098d, 0x0000_0001),
    gpu(0x8e08, 0x0000_0816),
    gpu(0xb604, 0x0000_0006),
    gpu(0xae02, 0x0000_0026),
    gpu(0x0e01, 0x0060_0000),
];

pub const HANG_DETECT: [RegWrite; 1] = [gpu(0x001f, 0x4003_ffff)];

/// `CP_PROTECT_CNTL` and the 34 slots Android uses.
pub const PROTECT: [RegWrite; 35] = [
    gpu(0x084f, 0x0000_000b),
    gpu(0x0850, 0x13fc_0000),
    gpu(0x0851, 0x0014_0501),
    gpu(0x0852, 0x0bd0_050b),
    gpu(0x0853, 0x8000_050e),
    gpu(0x0854, 0x8000_0510),
    gpu(0x0855, 0x8000_0534),
    gpu(0x0856, 0x8208_0800),
    gpu(0x0857, 0x8020_08a0),
    gpu(0x0858, 0x8090_08ab),
    gpu(0x0859, 0x02f0_08d0),
    gpu(0x085a, 0x8134_0900),
    gpu(0x085b, 0x89c8_098d),
    gpu(0x085c, 0x8004_0e00),
    gpu(0x085d, 0x8030_0e03),
    gpu(0x085e, 0x830c_3c00),
    gpu(0x085f, 0x7ffc_3cc4),
    gpu(0x0860, 0x873c_8630),
    gpu(0x0861, 0x8000_8e00),
    gpu(0x0862, 0x8000_8e08),
    gpu(0x0863, 0x807c_8e50),
    gpu(0x0864, 0x89fc_8e80),
    gpu(0x0865, 0x876c_9624),
    gpu(0x0866, 0x8044_9e60),
    gpu(0x0867, 0x861c_9e78),
    gpu(0x0868, 0x873c_a630),
    gpu(0x0869, 0x8000_ae02),
    gpu(0x086a, 0x8cbc_ae50),
    gpu(0x086b, 0x8000_b604),
    gpu(0x086c, 0x801c_b608),
    gpu(0x086d, 0x8004_be02),
    gpu(0x086e, 0xdf7c_be20),
    gpu(0x086f, 0xaffc_f000),
    gpu(0x0870, 0x7ffc_fc00),
    gpu(0x087f, 0x8001_1c00),
];

/// `CP_APRIV_CNTL`; no interrupts, because the driver polls.
pub const AFTER_PROTECT: [RegWrite; 2] = [gpu(0x0844, 0x6e), gpu(0x0038, 0)];

/// Speed and RPMh level of `gfx.lvl`, from the device tree. The phone offers
/// all seven, so its speed bin allows 670 MHz.
pub const GX_LEVELS: [(u32, u16); 8] = [
    (0, 0),
    (305_000, 64),
    (400_000, 128),
    (441_600, 144),
    (490_000, 192),
    (525_000, 224),
    (587_000, 256),
    (670_000, 320),
];
/// The same for the GMU on `cx.lvl`: off, and 200 MHz.
pub const CX_LEVELS: [(u32, u16); 2] = [(0, 0), (200_000, 48)];

/// Payload words of the two tables.
pub const PERF_WORDS: usize = 58;
pub const BW_WORDS: usize = 159;

/// An RPMh vote: the level, then its index in `mx` and in `own`. Both lists
/// are the rising levels of the resource in this phone's CMD-DB.
fn vote(own: &[u16], mx: &[u16], level: u16) -> Option<u32> {
    let k = own.iter().position(|&l| l >= level)?;
    let got = own[k];
    let m = mx
        .iter()
        .position(|&l| l >= got)
        .or(mx.len().checked_sub(1))?;
    let index = |i: usize| u8::try_from(i).ok().map(u32::from);
    Some((u32::from(got) << 16) | (index(m)? << 8) | index(k)?)
}

/// The PERF_TABLE payload. `None` if a list is empty or not rising, or lacks
/// a level.
pub fn perf_table(gfx: &[u16], cx: &[u16], mx: &[u16]) -> Option<[u32; PERF_WORDS]> {
    if [gfx, cx, mx]
        .iter()
        .any(|l| l.first() != Some(&0) || !l.is_sorted_by(|a, b| a < b))
    {
        return None;
    }
    let mut out = [0; PERF_WORDS];
    out[0] = GX_LEVELS.len() as u32;
    out[1] = CX_LEVELS.len() as u32;
    let (gx_part, cx_part) = out[2..].split_at_mut(48);
    for (o, (khz, level)) in gx_part.chunks_exact_mut(3).zip(GX_LEVELS) {
        // The middle word turns adaptive clocking off.
        o.copy_from_slice(&[vote(gfx, mx, level)?, !0, khz]);
    }
    for (o, (khz, level)) in cx_part.chunks_exact_mut(2).zip(CX_LEVELS) {
        o.copy_from_slice(&[vote(cx, mx, level)?, khz]);
    }
    Some(out)
}

/// The BW_TABLE payload with one level, "off": `ddr` are the addresses of
/// MC0, SH0 and ACV, `cnoc` that of CN0. DDR speed then stays the CPU's vote.
pub fn bw_table(ddr: [u32; 3], cnoc: u32) -> [u32; BW_WORDS] {
    let mut out = [0; BW_WORDS];
    // Levels, CNOC and DDR commands, and which of each to wait for.
    out[..5].copy_from_slice(&[1, 1, 3, 1, 1]);
    out[5] = cnoc;
    out[11] = 0x4000_0000;
    out[17] = 0x6000_0001;
    out[23..26].copy_from_slice(&ddr);
    out[31..34].fill(0x4000_0000);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perf_table_has_votes_speeds_and_empty_slots() {
        let gfx = [0, 48, 64, 128, 144, 192, 224, 256, 320, 384];
        let cx = [0, 48, 64, 128, 256];
        let mx = [0, 64, 128, 256];
        let t = perf_table(&gfx, &cx, &mx).unwrap();
        assert_eq!(
            t[..8],
            [8, 2, 0, !0, 0, (64 << 16) | (1 << 8) | 2, !0, 305_000]
        );
        // Above the highest `mx` level its last index is used.
        assert_eq!(t[23..26], [(320 << 16) | (3 << 8) | 8, !0, 670_000]);
        assert!(t[26..50].iter().all(|&w| w == 0));
        assert_eq!(
            t[50..],
            [0, 0, (48 << 16) | (1 << 8) | 1, 200_000, 0, 0, 0, 0]
        );
        assert!(perf_table(&gfx[..4], &cx, &mx).is_none());
        assert!(perf_table(&gfx, &cx, &[]).is_none());
        assert!(perf_table(&[0, 64, 64], &cx, &mx).is_none());
    }

    #[test]
    fn bw_table_matches_the_mesa_layout() {
        let [mc0, sh0, acv, cn0] = crate::rpmh::BW_ADDRS;
        let t = bw_table([mc0, sh0, acv], cn0);
        // Mesa `a6xx_hfi_msg_bw_table` without its header: 5 words, 6
        // addresses, 2 x 6 data, 8 addresses, 16 x 8 data.
        assert_eq!(5 + 6 + 2 * 6 + 8 + 16 * 8, BW_WORDS);
        assert_eq!(
            (t[5], t[5 + 6], t[5 + 6 + 6]),
            (cn0, 0x4000_0000, 0x6000_0001)
        );
        assert_eq!(t[23..27], [mc0, sh0, acv, 0]);
        assert_eq!(t[31..35], [0x4000_0000, 0x4000_0000, 0x4000_0000, 0]);
    }

    #[test]
    fn only_the_known_firmware_has_a_result() {
        assert_eq!(init_result(0x2001_0008), Some((0x1ff, 0x100)));
        assert_eq!(init_result(0x2001_0009), None);
        assert_eq!(init_result(0), None);
    }
}
