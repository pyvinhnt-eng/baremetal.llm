//! AArch64 MMU setup: 4 KiB granule, 39-bit identity map (VA == PA).
//!
//! * low 1 GiB (`0x0000_0000..0x4000_0000`): Device-nGnRE, 2 MiB blocks
//! * memory regions from the DTB: Normal Write-Back cacheable, 2 MiB blocks
//! * framebuffer range from the DTB: Normal Non-cacheable, 4 KiB pages
//!
//! The page tables and L3 pool live in `.bss`; allocation of L3 tables is a
//! fixed-size bump within the pool, so init cannot allocate or panic.

use core::ptr;

use crate::fdt::MemoryRegion;

const PAGE_SIZE: u64 = 4096;
const BLOCK_SIZE: u64 = 2 * 1024 * 1024;
const L1_ENTRIES: usize = 512;
const L2_ENTRIES: usize = 512;
const L3_ENTRIES: usize = 512;
const MAX_L1_TABLES: usize = 8;
/// First address outside the identity map. The heap must stay below it.
pub const MAPPED_END: u64 = (MAX_L1_TABLES as u64) << 30;
const L3_POOL_TABLES: usize = 32;

const DESC_VALID: u64 = 0b01;
const DESC_TABLE: u64 = 0b11;
const DESC_PAGE: u64 = 0b11;
const AF: u64 = 1 << 10;
const SH_ISH: u64 = 3 << 8;
const ATTR_DEVICE: u64 = 0;
const ATTR_WB: u64 = 1;
const ATTR_NC: u64 = 2;
const MAIR: u64 = (0x44 << 16) | (0xff << 8) | 0x04;
// 39-bit VA, 4 KiB granule, WB inner-shareable walks, TTBR1 disabled, 40-bit PA.
const TCR: u64 = 25 | (1 << 8) | (1 << 10) | (3 << 12) | (1 << 23) | (2 << 32);

/// A 4 KiB-aligned translation table (512 64-bit descriptors).
#[repr(C, align(4096))]
#[derive(Clone, Copy)]
struct PageTable([u64; L1_ENTRIES]);

static mut L1_TABLE: PageTable = PageTable([0; L1_ENTRIES]);
static mut L2_TABLES: [PageTable; MAX_L1_TABLES] = [PageTable([0; L2_ENTRIES]); MAX_L1_TABLES];
static mut L3_POOL: [PageTable; L3_POOL_TABLES] = [PageTable([0; L3_ENTRIES]); L3_POOL_TABLES];
static mut L3_USED: usize = 0;

/// Framebuffer physical range to map as Normal Non-cacheable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramebufferRange {
    pub base: u64,
    pub size: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MmuError {
    FramebufferTablePoolExhausted,
    FramebufferOutsideMappedMemory,
}

fn l1_ptr() -> *mut u64 {
    &raw mut L1_TABLE as *mut u64
}

fn l2_ptr() -> *mut u64 {
    &raw mut L2_TABLES as *mut u64
}

fn l3_ptr() -> *mut u64 {
    &raw mut L3_POOL as *mut u64
}

fn l3_used_ptr() -> *mut usize {
    &raw mut L3_USED
}

fn attr_desc(attr: u64) -> u64 {
    let sh = if attr == ATTR_DEVICE { 0 } else { SH_ISH };
    AF | sh | (attr << 2)
}

fn block_desc(pa: u64, attr: u64) -> u64 {
    (pa & !(BLOCK_SIZE - 1)) | attr_desc(attr) | DESC_VALID
}

fn page_desc(pa: u64, attr: u64) -> u64 {
    (pa & !(PAGE_SIZE - 1)) | attr_desc(attr) | DESC_PAGE
}

fn table_desc(pa: u64) -> u64 {
    (pa & !0xfff) | DESC_TABLE
}

fn write_entry(table: *mut u64, index: usize, value: u64) {
    // SAFETY: `table` points to one of the static page-table arrays in `.bss`
    // and `index` is bounded by the caller (< 512) while init is single-core.
    unsafe {
        table.add(index).write(value);
    }
}

fn read_entry(table: *const u64, index: usize) -> u64 {
    // SAFETY: as `write_entry`; table entries were initialised before MMU on.
    unsafe { table.add(index).read() }
}

fn zero_tables() {
    // SAFETY: called once from `init` before the MMU is enabled; the static
    // arrays have no other aliases and are zeroed in full.
    unsafe {
        ptr::write_bytes(l1_ptr(), 0, L1_ENTRIES);
        ptr::write_bytes(l2_ptr(), 0, MAX_L1_TABLES * L2_ENTRIES);
        ptr::write_bytes(l3_ptr(), 0, L3_POOL_TABLES * L3_ENTRIES);
        l3_used_ptr().write(0);
    }
}

fn map_block(addr: u64, attr: u64) {
    let l1 = ((addr >> 30) as usize) & (L1_ENTRIES - 1);
    let l2 = ((addr >> 21) as usize) & (L2_ENTRIES - 1);
    if l1 >= MAX_L1_TABLES {
        return;
    }
    let table = l2_ptr();
    // SAFETY: `table` is the static L2 array; offset l1*512 + l2 is in bounds.
    unsafe {
        table
            .add(l1 * L2_ENTRIES + l2)
            .write(block_desc(addr, attr));
    }
}

fn allocate_l3() -> Option<*mut u64> {
    // SAFETY: single-threaded init; L3_USED is only touched here.
    let used = unsafe { l3_used_ptr().read() };
    if used >= L3_POOL_TABLES {
        return None;
    }
    // SAFETY: as above; `used < L3_POOL_TABLES` bounds the sub-table.
    let table = unsafe { l3_ptr().add(used * L3_ENTRIES) };
    // SAFETY: `table` points at one zeroed static L3 table entry array.
    unsafe { ptr::write_bytes(table, 0, L3_ENTRIES) };
    // SAFETY: single-threaded init.
    unsafe { l3_used_ptr().write(used + 1) };
    Some(table)
}

fn split_block_to_pages(
    l3_tables: &mut [Option<*mut u64>; L2_ENTRIES],
    l1: usize,
    l2: usize,
) -> Result<*mut u64, MmuError> {
    if let Some(table) = l3_tables[l2] {
        return Ok(table);
    }
    let l2_entry = read_entry(l2_ptr(), l1 * L2_ENTRIES + l2);
    if l2_entry & 0b11 != DESC_VALID {
        return Err(MmuError::FramebufferOutsideMappedMemory);
    }
    let block_base = ((l1 as u64) << 30) | ((l2 as u64) << 21);
    let table = allocate_l3().ok_or(MmuError::FramebufferTablePoolExhausted)?;
    let attr = (l2_entry >> 2) & 0x7;
    let attr = if attr == ATTR_WB || attr == ATTR_NC {
        attr
    } else {
        ATTR_DEVICE
    };
    for page in 0..L3_ENTRIES {
        let pa = block_base + (page as u64) * PAGE_SIZE;
        write_entry(table, page, page_desc(pa, attr));
    }
    write_entry(l2_ptr(), l1 * L2_ENTRIES + l2, table_desc(table as u64));
    l3_tables[l2] = Some(table);
    Ok(table)
}

fn map_framebuffer(fb: FramebufferRange) -> Result<(), MmuError> {
    if fb.size == 0 {
        return Ok(());
    }
    let start = fb.base & !(PAGE_SIZE - 1);
    let end = fb.base.saturating_add(fb.size);
    if end <= start || end > MAPPED_END {
        // Outside the identity map: report an error instead of leaving
        // an orphan translation table.
        return Err(MmuError::FramebufferOutsideMappedMemory);
    }
    let first_l1 = (start >> 30) as usize;
    let last_l1 = ((end - 1) >> 30) as usize;
    for l1 in first_l1..=last_l1 {
        if l1 >= MAX_L1_TABLES {
            return Err(MmuError::FramebufferOutsideMappedMemory);
        }
        let a = start.max((l1 as u64) << 30);
        let b = end.min(((l1 as u64) + 1) << 30);
        if a >= b {
            continue;
        }
        let mut l3_tables: [Option<*mut u64>; L2_ENTRIES] = [None; L2_ENTRIES];
        let first_l2 = ((a >> 21) as usize) & (L2_ENTRIES - 1);
        let last_l2 = ((b - 1) >> 21) as usize & (L2_ENTRIES - 1);
        for l2 in first_l2..=last_l2 {
            let table = split_block_to_pages(&mut l3_tables, l1, l2)?;
            let block_base = ((l1 as u64) << 30) | ((l2 as u64) << 21);
            let pa = a.max(block_base);
            let pb = b.min(block_base + BLOCK_SIZE);
            let mut page = ((pa - block_base) / PAGE_SIZE) as usize;
            let last_page = (((pb - block_base).div_ceil(PAGE_SIZE)) as usize).min(L3_ENTRIES);
            while page < last_page {
                let page_pa = block_base + (page as u64) * PAGE_SIZE;
                write_entry(table, page, page_desc(page_pa, ATTR_NC));
                page += 1;
            }
        }
    }
    Ok(())
}

fn enable_mmu() {
    let l1 = l1_ptr() as u64;
    // SAFETY: configuring EL1 translation registers and enabling the MMU is
    // the documented sequence; the identity map covers all executing code and
    // data, and barriers order the table writes before the SCTLR write.
    unsafe {
        core::arch::asm!("dsb ish", options(nostack));
        core::arch::asm!("msr mair_el1, {}", in(reg) MAIR, options(nostack));
        core::arch::asm!("msr tcr_el1, {}", in(reg) TCR, options(nostack));
        core::arch::asm!("msr ttbr0_el1, {}", in(reg) l1, options(nostack));
        core::arch::asm!("dsb ish", options(nostack));
        core::arch::asm!("isb", options(nostack));
        core::arch::asm!("tlbi vmalle1", options(nostack));
        core::arch::asm!("dsb ish", options(nostack));
        core::arch::asm!("isb", options(nostack));

        let mut sctlr: u64;
        core::arch::asm!("mrs {}, sctlr_el1", out(reg) sctlr, options(nostack));
        // Clear alignment-check bits A/SA, enable M (MMU), C (D-cache), I (I-cache).
        sctlr &= !((1 << 1) | (1 << 3));
        sctlr |= (1 << 0) | (1 << 2) | (1 << 12);
        core::arch::asm!("msr sctlr_el1, {}", in(reg) sctlr, options(nostack));
        core::arch::asm!("isb", options(nostack));

        // Secondaries enable the same regime in `secondary_entry` (exercises
        // the path alioth needs on real, cached hardware).
        let slot = &raw mut crate::worker::BMLLM_SECONDARY_MMU;
        (*slot) = [MAIR, TCR, l1, sctlr];
        let addr = slot as usize;
        dc_civac(addr);
        dc_civac(addr + 31);
        core::arch::asm!("dsb sy", options(nostack));
    }
}

/// Builds the identity map and turns the MMU on. Must be called once, with
/// the MMU off, after the BSS was cleared.
pub fn init(
    memory: &[MemoryRegion],
    framebuffer: Option<FramebufferRange>,
) -> Result<(), MmuError> {
    zero_tables();

    // Wire the first L1 entries to the static L2 tables.
    for i in 0..MAX_L1_TABLES {
        let l2_addr = l2_ptr() as u64 + (i * L2_ENTRIES * 8) as u64;
        write_entry(l1_ptr(), i, table_desc(l2_addr));
    }

    // Low 1 GiB: Device-nGnRE (UART, GIC, PCIe ECAM, virtio-mmio, flash, ...).
    let device_end = 0x4000_0000u64;
    let mut addr = 0u64;
    while addr < device_end {
        map_block(addr, ATTR_DEVICE);
        addr += BLOCK_SIZE;
    }

    // RAM regions from the device tree: Normal WB cacheable.
    for region in memory {
        if region.size == 0 {
            continue;
        }
        let mut start = region.base & !(BLOCK_SIZE - 1);
        let end = region.base.saturating_add(region.size);
        if end <= start {
            continue;
        }
        while start < end && start < MAPPED_END {
            map_block(start, ATTR_WB);
            start += BLOCK_SIZE;
        }
    }

    if let Some(fb) = framebuffer {
        map_framebuffer(fb)?;
    }

    enable_mmu();
    Ok(())
}

// ------------------------------------------------------------------ cache ops

/// Data cache clean by VA to PoC (one address).
pub fn dc_cvac(addr: usize) {
    // SAFETY: `dc cvac` performs cache maintenance on the given VA; it is
    // safe for any mapped address and does not modify memory contents.
    unsafe {
        core::arch::asm!("dc cvac, {}", in(reg) addr, options(nostack));
    }
}

/// Data cache clean+invalidate by VA to PoC (one address).
pub fn dc_civac(addr: usize) {
    // SAFETY: as `dc_cvac`; invalidates clean lines so the device sees writes
    // and CPU sees device writes.
    unsafe {
        core::arch::asm!("dc civac, {}", in(reg) addr, options(nostack));
    }
}

/// Data cache invalidate by VA to PoC (one address).
pub fn dc_ivac(addr: usize) {
    // SAFETY: as `dc_cvac`; discards cached copies for the given VA.
    unsafe {
        core::arch::asm!("dc ivac, {}", in(reg) addr, options(nostack));
    }
}

/// Instruction cache invalidate all (EL1 inner shareable).
pub fn ic_iallu() {
    // SAFETY: invalidating the instruction cache before executing newly
    // written code or after DMA is a standard maintenance operation.
    unsafe {
        core::arch::asm!("ic iallu", options(nostack));
        core::arch::asm!("dsb ish", options(nostack));
        core::arch::asm!("isb", options(nostack));
    }
}

/// Data synchronization barrier (full system).
pub fn dsb_sy() {
    // SAFETY: barrier instruction only.
    unsafe { core::arch::asm!("dsb sy", options(nostack)) };
}

/// Data synchronization barrier (inner shareable).
pub fn dsb_ish() {
    // SAFETY: barrier instruction only.
    unsafe { core::arch::asm!("dsb ish", options(nostack)) };
}

/// Data memory barrier (inner shareable).
pub fn dmb_ish() {
    // SAFETY: barrier instruction only.
    unsafe { core::arch::asm!("dmb ish", options(nostack)) };
}

/// Instruction synchronization barrier.
pub fn isb() {
    // SAFETY: barrier instruction only.
    unsafe { core::arch::asm!("isb", options(nostack)) };
}

/// Cache line size from CTR_EL0 (DminLine / IminLine). The kernel uses the
/// larger of the two so range maintenance is correct for both.
pub fn cache_line_size() -> usize {
    let ctr: u64;
    // SAFETY: CTR_EL0 is a read-only identification register.
    unsafe {
        core::arch::asm!("mrs {}, ctr_el0", out(reg) ctr, options(nostack));
    }
    let dmin = (ctr >> 16) & 0xf;
    let imin = ctr & 0xf;
    let line = 4usize << dmin.max(imin).min(6);
    line.max(16)
}

fn line_start(addr: usize, line: usize) -> usize {
    addr & !(line - 1)
}

/// Cleans the D-cache for `[start, end)` to the point of coherency.
pub fn clean_range(start: usize, end: usize) {
    if start >= end {
        return;
    }
    let line = cache_line_size();
    let mut addr = line_start(start, line);
    while addr < end {
        dc_cvac(addr);
        addr += line;
    }
    dsb_ish();
}

/// Cleans and invalidates the D-cache for `[start, end)` to the PoC.
pub fn clean_invalidate_range(start: usize, end: usize) {
    if start >= end {
        return;
    }
    let line = cache_line_size();
    let mut addr = line_start(start, line);
    while addr < end {
        dc_civac(addr);
        addr += line;
    }
    dsb_ish();
}

/// Invalidates the D-cache for `[start, end)` (use only when no dirty data
/// must be preserved, e.g. before a DMA write into RAM).
pub fn invalidate_range(start: usize, end: usize) {
    if start >= end {
        return;
    }
    let line = cache_line_size();
    let mut addr = line_start(start, line);
    while addr < end {
        dc_ivac(addr);
        addr += line;
    }
    dsb_ish();
}
