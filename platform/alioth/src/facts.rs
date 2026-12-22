//! Stage-1 boot facts captured before any risky action.
//!
//! Records `CurrentEL`, the `x0` DTB pointer, `MIDR_EL1` and `CNTFRQ_EL0`, and
//! (when `x0` holds a valid FDT) checks whether the device tree describes this
//! alioth/kona board. No heap or MMIO is touched here.

use platform_qemu_virt::fdt::{self, FixedStr};

const FDT_MAGIC: u32 = 0xd00d_feed;
/// Plausible physical range for a DTB on alioth/QEMU test (RAM banks cover
/// 0x8000_0000..0x2800_0000; QEMU places its DTB lower in RAM). Used only to
/// avoid dereferencing an obviously bogus x0 before checking the magic.
const DTB_SCAN_MIN: u64 = 0x4000_0000;
const DTB_SCAN_MAX: u64 = 0x2_8000_0000;

#[derive(Clone, Copy)]
pub struct Stage1Facts {
    pub current_el: u64,
    pub x0: u64,
    pub midr: u64,
    pub cntfrq: u64,
    pub dtb_magic: u32,
    pub dtb_magic_ok: bool,
    pub dtb_parsed: bool,
    pub board_match: bool,
    pub model: FixedStr,
    pub compatible: FixedStr,
    pub bootargs: Option<FixedStr<{ fdt::MAX_BOOTARGS }>>,
}

fn read_current_el() -> u64 {
    let value: u64;
    // SAFETY: CurrentEL is a read-only AArch64 system register.
    unsafe {
        core::arch::asm!("mrs {}, currentel", out(reg) value, options(nostack));
    }
    (value >> 2) & 0x3
}

fn read_midr() -> u64 {
    let value: u64;
    // SAFETY: MIDR_EL1 is a read-only identification register.
    unsafe {
        core::arch::asm!("mrs {}, midr_el1", out(reg) value, options(nostack));
    }
    value
}

fn read_cntfrq() -> u64 {
    let value: u64;
    // SAFETY: CNTFRQ_EL0 is a read-only counter frequency register.
    unsafe {
        core::arch::asm!("mrs {}, cntfrq_el0", out(reg) value, options(nostack));
    }
    value
}

fn read_be32(addr: u64) -> Option<u32> {
    if !(DTB_SCAN_MIN..DTB_SCAN_MAX).contains(&addr) || !addr.is_multiple_of(4) {
        return None;
    }
    // SAFETY: `addr` is inside the plausible RAM/DTB range above and 4-byte
    // aligned; MMU-off data accesses to RAM are non-cacheable and safe to
    // read. A valid DTB must start with the big-endian FDT magic.
    let word = unsafe { (addr as *const u32).read_volatile() };
    Some(u32::from_be(word))
}

/// Captures the stage-1 facts from architectural registers and, if `x0`
/// points at a valid FDT magic, parses it (bounded, no allocation).
pub fn capture(dtb: usize) -> Stage1Facts {
    let x0 = dtb as u64;
    let mut facts = Stage1Facts {
        current_el: read_current_el(),
        x0,
        midr: read_midr(),
        cntfrq: read_cntfrq(),
        dtb_magic: 0,
        dtb_magic_ok: false,
        dtb_parsed: false,
        board_match: false,
        model: FixedStr::empty(),
        compatible: FixedStr::empty(),
        bootargs: None,
    };
    if let Some(magic) = read_be32(x0) {
        facts.dtb_magic = magic;
        facts.dtb_magic_ok = magic == FDT_MAGIC;
    }
    if facts.dtb_magic_ok {
        // SAFETY: stage-1 `read_be32` already checked `dtb` lies in the
        // plausible DRAM range and is 4-byte aligned, its first word matches
        // the FDT magic, and MMU-off data accesses to DRAM are non-cacheable
        // Device memory on this boot path.
        if let Ok(info) = unsafe { fdt::parse(dtb) } {
            facts.dtb_parsed = true;
            if let Some(model) = info.model {
                facts.model = model;
            }
            if let Some(compat) = info.compatible {
                facts.compatible = compat;
            }
            facts.bootargs = info.bootargs;
            let model_has = facts.model.as_str().contains("alioth");
            let compat_has = facts.compatible.as_str().contains("alioth")
                || facts.compatible.as_str().contains("kona");
            facts.board_match = model_has || compat_has;
        }
    }
    facts
}

/// Returns whether stage 2 was requested: always true with the compile-time
/// `stage2` feature (`alioth-stage2`/`alioth-smp` kernel features, default
/// OFF), otherwise only when `/chosen/bootargs` contains `bmllm.stage=2`.
pub fn stage2_requested(facts: &Stage1Facts) -> bool {
    if cfg!(feature = "stage2") {
        return true;
    }
    match facts.bootargs {
        Some(args) => args
            .as_str()
            .split_whitespace()
            .any(|tok| tok == "bmllm.stage=2"),
        None => false,
    }
}
