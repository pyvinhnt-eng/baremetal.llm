//! RSCC and PDC sequencer words and the bandwidth vote constants, as data.
//!
//! "Summary" below is `docs/phase26/ADRENO-HARDWARE.md`, which cites Linux
//! files that this crate's authors must not open. It says of its RSCC/PDC list
//! that it is **not complete**: the caller must supply the rest.
//! Register names and offsets: Mesa `a6xx_gmu.xml`.

use crate::bus::{reg, Block, RegWrite};

/// A table entry with where it comes from.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub write: RegWrite,
    pub source: &'static str,
}

const fn entry(block: Block, offset: u32, value: u32, source: &'static str) -> Entry {
    Entry {
        write: RegWrite {
            reg: reg(block, offset),
            value,
        },
        source,
    }
}

/// First the RSC status and slave id.
pub const RSC_HEAD: [Entry; 2] = [
    entry(
        Block::Rscc,
        0x0004,
        1 << 24,
        "summary s3: RSC status bit 24; Mesa GPU_RSCC_RSC_STATUS0_DRV0",
    ),
    entry(
        Block::Rscc,
        0x000b,
        1,
        "summary s3: PDC slave id 1; Mesa RSCC_PDC_SLAVE_ID_DRV0",
    ),
];

/// After the hidden TCS registers: the sequencer start address.
pub const RSC_SEQ_START: Entry = entry(
    Block::Rscc,
    0x0008,
    0x4520,
    "summary s3: sequencer start 0x4520; Mesa RSCC_PDC_SEQ_START_ADDR",
);

/// `RSCC_PDC_MATCH_VALUE_LO` and `_HI`. The summary lists `0x4510/0x4514`
/// without saying which is which, so the values are inputs.
pub const MATCH_LO_OFFSET: u32 = 0x0009;
pub const MATCH_HI_OFFSET: u32 = 0x000a;
pub const HIDDEN_TCS_CMD0_ADDR: u32 = 0x000d;
pub const HIDDEN_TCS_CMD0_DATA: u32 = 0x000e;

/// The entries the summary leaves out, in their place before the sequencer
/// start address. Two reports agree on them (A690 capture, A650 on SM8250
/// without Linux); this phone's own values were **not** seen, because
/// Android loads them once at boot and not at a GPU wake.
pub const RSC_REST: [RegWrite; 5] = [
    rscc(0x0010, 0),
    rscc(0x000f, 0),
    rscc(0x0012, 0x8000_0000),
    rscc(0x0011, 0),
    rscc(0x0100, 0),
];

const fn rscc(offset: u32, value: u32) -> RegWrite {
    RegWrite {
        reg: reg(Block::Rscc, offset),
        value,
    }
}

/// Sequencer memory, consecutive from `RSCC_SEQ_MEM_0_DRV0`.
pub const RSC_SEQ_MEM: [Entry; 5] = [
    entry(
        Block::Rscc,
        0x0180,
        0xeaaa_e5a0,
        "summary s3 word 0; Mesa RSCC_SEQ_MEM_0_DRV0",
    ),
    entry(Block::Rscc, 0x0181, 0xe1a1_ebab, "summary s3 word 1"),
    entry(Block::Rscc, 0x0182, 0xa2e0_a581, "summary s3 word 2"),
    entry(Block::Rscc, 0x0183, 0xecac_82e2, "summary s3 word 3"),
    entry(Block::Rscc, 0x0184, 0x0020_edad, "summary s3 word 4"),
];

/// Last: start address, then enable.
pub const PDC_ENABLE: [Entry; 2] = [
    entry(Block::Pdc, 0x1148, 0, "summary s3: GPU_SEQ_START_ADDR = 0"),
    entry(
        Block::Pdc,
        0x1140,
        0x8000_0001,
        "summary s3: GPU_ENABLE_PDC",
    ),
];

/// Addresses of `MC0`, `SH0`, `ACV` (DDR) and `CN0` (CNOC), as this phone's
/// CMD-DB gave them on 2026-12-23. Our summary has `0x500a4` for the last one,
/// which is another resource here. They are compared with CMD-DB at every boot.
pub const BW_ADDRS: [u32; 4] = [0x50000, 0x50004, 0x5007c, 0x50074];
