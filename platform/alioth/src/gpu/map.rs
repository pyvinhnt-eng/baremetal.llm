//! Physical addresses of the GPU's register blocks.

use adreno::bus::{Block, Reg};

/// Base, unit of the offsets in bytes, first and last offset + 1 of a block.
const fn window(block: Block) -> (usize, usize, u32, u32) {
    match block {
        Block::Gcc => (0x0010_0000, 1, 0, 0x1f_0000),
        Block::Gpucc => (0x03d9_0000, 1, 0, 0x9000),
        Block::Smmu => (0x03da_0000, 1, 0, 0x1_0000),
        Block::Gpu => (0x03d0_0000, 4, 0, 0x1_0000),
        // `kgsl_gmu_reg` in the device tree: `0x3d6a000`, 0x30000 bytes.
        Block::Gmu => (0x03d0_0000, 4, 0x1_a800, 0x2_6800),
        Block::Rscc => (0x03de_0000, 4, 0, 0x4000),
        Block::Pdc => (0x0b29_0000, 4, 0, 0x4000),
        Block::PdcSeq => (0x0b49_0000, 4, 0, 0x4000),
    }
}

/// The address of a register, or `None` outside its block.
pub const fn address(reg: Reg) -> Option<usize> {
    let (base, unit, first, end) = window(reg.block);
    if reg.offset < first || reg.offset >= end || (unit == 1 && !reg.offset.is_multiple_of(4)) {
        return None;
    }
    Some(base + reg.offset as usize * unit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use adreno::bus::reg;

    #[test]
    fn addresses_match_the_documents() {
        for (r, at) in [
            (reg(Block::Gcc, 0x71004), 0x0017_1004),
            (reg(Block::Gpucc, 0x106c), 0x03d9_106c),
            (reg(Block::Smmu, 0x24), 0x03da_0024),
            (reg(Block::Gpu, 0x0210), 0x03d0_0840),
            // `GMU_CM3_SYSRESET` and the start of the instruction memory.
            (reg(Block::Gmu, 0x1f800), 0x03d7_e000),
            (reg(Block::Gmu, 0x1b400), 0x03d6_d000),
            (reg(Block::Rscc, 0x0180), 0x03de_0600),
            (reg(Block::Pdc, 0x1140), 0x0b29_4500),
        ] {
            assert_eq!(address(r), Some(at), "{r:?}");
        }
        for r in [
            reg(Block::Gpucc, 0x9000),
            reg(Block::Gpucc, 0x1002),
            reg(Block::Gmu, 0x1a7ff),
            reg(Block::Gmu, 0x26800),
            reg(Block::Gpu, 0x1_0000),
        ] {
            assert_eq!(address(r), None, "{r:?}");
        }
    }

    #[test]
    fn every_recorded_write_has_an_address() {
        use adreno::{a650, rpmh};
        let lists: [&[adreno::bus::RegWrite]; 6] = [
            &a650::INIT,
            &a650::HANG_DETECT,
            &a650::PROTECT,
            &a650::AFTER_PROTECT,
            &a650::GBIF_START,
            &rpmh::RSC_REST,
        ];
        assert!(lists
            .iter()
            .all(|l| l.iter().all(|w| address(w.reg).is_some())));
        assert!(a650::GMU_CLOCK.iter().all(|u| address(u.reg).is_some()));
    }
}
