//! What the boot loader left of the GPU's clocks and power, and this phone's
//! voltage tables. Reads only.
//!
//! A register whose clock or power is off can hang the bus and reset the
//! phone. So each block is read only after the block before it showed that it
//! is reachable: GCC is always on; GPUCC needs the GPU's AHB clock; the SMMU
//! needs CX power and two running clocks; the GMU needs its own clock.

use core::fmt;

use adreno::bringup::regs;
use adreno::bus::{reg, Block, Reg};
use adreno::rpmh::BW_ADDRS;
use adreno::{a650, smmu::Geometry};
use sm8250::rpmh::{cmd_db_bcm, cmd_db_levels, RpmhError, ALIOTH_CMD_DB_SIZE};

use super::map::address;

const HALTED: u32 = 1 << 31;
const GDSC_ON: u32 = 1 << 31;
/// Stream entries read; `IDR0` can state up to 128, this SMMU six.
const MAX_STREAMS: u32 = 16;

/// Payloads for the GMU, made from this phone's CMD-DB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tables {
    pub perf: [u32; a650::PERF_WORDS],
    pub bw: [u32; a650::BW_WORDS],
    pub addrs: [u32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableError {
    CmdDb(&'static str, RpmhError),
    /// A rail lacks a level the speed table needs.
    Level,
    /// The bus addresses are not the ones the driver was written for.
    Addresses([u32; 4]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub tables: Result<Tables, TableError>,
    pub cx_on: bool,
    /// `IDR1`, if the SMMU could be read.
    pub smmu_idr1: Option<u32>,
}

fn tables(byte: &mut dyn FnMut(usize) -> u8, say: Say<'_>) -> Result<Tables, TableError> {
    let mut rail = |name| {
        let rail = cmd_db_levels(ALIOTH_CMD_DB_SIZE, &mut *byte, name)
            .map_err(|e| TableError::CmdDb(name, e))?;
        say(format_args!("{name} levels {:?}", rail.levels()));
        Ok(rail)
    };
    let (gfx, cx, mx) = (rail("gfx.lvl")?, rail("cx.lvl")?, rail("mx.lvl")?);
    let perf = a650::perf_table(gfx.levels(), cx.levels(), mx.levels()).ok_or(TableError::Level)?;
    let mut bus = |name| {
        cmd_db_bcm(ALIOTH_CMD_DB_SIZE, &mut *byte, name)
            .map(|b| b.addr)
            .map_err(|e| TableError::CmdDb(name, e))
    };
    let addrs = [bus("MC0")?, bus("SH0")?, bus("ACV")?, bus("CN0")?];
    if addrs != BW_ADDRS {
        return Err(TableError::Addresses(addrs));
    }
    let [mc0, sh0, acv, cn0] = addrs;
    Ok(Tables {
        perf,
        bw: a650::bw_table([mc0, sh0, acv], cn0),
        addrs,
    })
}

type Say<'a> = &'a mut dyn FnMut(fmt::Arguments<'_>);

/// Read and print. `word` reads a register at a physical address, `byte` a
/// byte of CMD-DB.
pub fn run(
    word: &mut dyn FnMut(usize) -> u32,
    byte: &mut dyn FnMut(usize) -> u8,
    say: Say<'_>,
) -> Found {
    let made = tables(byte, say);
    match &made {
        Ok(t) => {
            // The first number of each vote is what the GMU will send.
            for (i, l) in t.perf[2..2 + 3 * a650::GX_LEVELS.len()]
                .chunks_exact(3)
                .enumerate()
            {
                say(format_args!("speed {i}: vote={:#010x} khz={}", l[0], l[2]));
            }
            say(format_args!("bus addresses {:#x?}", t.addrs));
        }
        Err(e) => say(format_args!("voltage table refused: {e:x?}")),
    }

    let mut get = |name: &str, r: Reg, say: Say<'_>| {
        // Every register below is a constant inside its block.
        let value = address(r).map_or(u32::MAX, &mut *word);
        say(format_args!("{name} {:#x} = {value:#010x}", r.offset));
        value
    };
    let running = |v: u32| v & HALTED == 0;
    let names = ["gcc cfg_ahb", "gcc memnoc", "gcc snoc_dvm", "gcc ddrss_axi"];
    let mut gcc = [false; 4];
    for ((on, r), name) in gcc.iter_mut().zip(regs::GCC_GPU_CBCRS).zip(names) {
        *on = running(get(name, r, say));
    }
    get("gcc gpll0 gates", a650::GMU_CLOCK[0].reg, say);
    let mut found = Found {
        tables: made,
        cx_on: false,
        smmu_idr1: None,
    };
    let [cfg_ahb, memnoc, ..] = gcc;
    if !cfg_ahb {
        say(format_args!("GPU clock block is off: not read"));
        return found;
    }
    let ahb = running(get("gpucc ahb", regs::GPUCC_AHB_CBCR, say));
    get("gpucc cxo", regs::GPUCC_CXO_CBCR, say);
    let gmu = running(get("gpucc cx_gmu", regs::GPUCC_CX_GMU_CBCR, say));
    get("gpucc gmu cfg", a650::GMU_CLOCK[1].reg, say);
    get("gpucc cx gdscr", regs::GPU_CX_GDSCR, say);
    found.cx_on = get("gpucc cx status", regs::GPU_CX_GDS_HW_STATUS, say) & GDSC_ON != 0;
    if !(found.cx_on && ahb && memnoc) {
        say(format_args!("GPU power is off: SMMU and GMU not read"));
        return found;
    }
    let smmu = |offset| reg(Block::Smmu, offset);
    get("smmu scr0", smmu(Geometry::SCR0), say);
    let streams = get("smmu idr0", smmu(0x20), say) & 0xff;
    found.smmu_idr1 = Some(get("smmu idr1", smmu(Geometry::IDR1), say));
    for i in 0..streams.min(MAX_STREAMS) {
        get("smmu smr", smmu(0x800 + 4 * i), say);
        get("smmu s2cr", smmu(0xc00 + 4 * i), say);
    }
    if gmu {
        get("gmu reset", regs::SYSRESET, say);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    extern crate std;

    /// Run against made-up registers; returns the addresses read.
    fn probe(value: impl Fn(usize) -> u32) -> (Found, Vec<usize>) {
        let mut seen = Vec::new();
        let found = run(
            &mut |at| {
                seen.push(at);
                value(at)
            },
            &mut |_| 0,
            &mut |_| {},
        );
        (found, seen)
    }
    const GPUCC: core::ops::Range<usize> = 0x03d9_0000..0x03d9_9000;
    const REST: core::ops::Range<usize> = 0x03d0_0000..0x03d9_0000;
    const SMMU: core::ops::Range<usize> = 0x03da_0000..0x03db_0000;

    #[test]
    fn nothing_behind_a_stopped_clock_is_read() {
        let (found, seen) = probe(|_| HALTED);
        assert_eq!((found.cx_on, found.smmu_idr1), (false, None));
        assert!(seen.iter().all(|a| *a < 0x03d0_0000 || *a >= 0x0400_0000));
    }

    #[test]
    fn the_smmu_needs_power_and_clocks() {
        // GCC clocks run, CX is off.
        let (_, seen) = probe(|_| 1);
        assert!(seen.iter().any(|a| GPUCC.contains(a)));
        assert!(!seen.iter().any(|a| SMMU.contains(a) || REST.contains(a)));
        // CX is on, but one needed clock is halted.
        for halted in [0x0017_100c, 0x03d9_1078] {
            let (found, seen) = probe(|a| match a {
                0x03d9_1540 => GDSC_ON,
                a if a == halted => HALTED,
                _ => 1,
            });
            assert!(found.cx_on);
            assert!(!seen.iter().any(|a| SMMU.contains(a) || REST.contains(a)));
        }
    }

    #[test]
    fn with_power_the_smmu_is_described() {
        let on = |gmu: u32| {
            move |a| match a {
                0x03d9_1540 => GDSC_ON,
                0x03d9_1098 => gmu,
                0x03da_0020 => 0x4c01_7e06,
                0x03da_0024 => a650::SMMU_IDR1,
                _ => 1,
            }
        };
        let (found, seen) = probe(on(1));
        assert_eq!(found.smmu_idr1, Some(a650::SMMU_IDR1));
        // Six stream entries, and the GMU's reset register.
        assert!(seen.contains(&0x03da_0814) && !seen.contains(&0x03da_0818));
        assert!(seen.contains(&0x03d7_e000));
        let (_, seen) = probe(on(HALTED));
        assert!(!seen.iter().any(|a| REST.contains(a)));
    }

    #[test]
    fn a_missing_command_db_is_reported() {
        let (found, _) = probe(|_| HALTED);
        assert_eq!(
            found.tables,
            Err(TableError::CmdDb("gfx.lvl", RpmhError::CmdDbInvalid))
        );
    }
}
