//! Alioth stage-2 identity MMU: 4 KiB granule, 39-bit VA, 40-bit PA.
//!
//! Map policy (all identity VA == PA):
//! * default for the low 10 GiB covered by `/memory` on alioth: Device-nGnRE
//!   2 MiB blocks, so GIC (`0x17a00000`), watchdog/TSENS/EPSS and other low
//!   MMIO windows are never cacheable;
//! * every `/memory` region from the DTB plus the kernel image and DTB
//!   ranges: Normal Write-Back cacheable 2 MiB blocks;
//! * the continuous-splash framebuffer (`0x9c00_0000`, `0x0230_0000`) and
//!   the USB DMA pool: Normal Non-cacheable 4 KiB pages (the containing WB
//!   block is split into an L3 table first), so the display engine and the
//!   DWC3 DMA master see CPU writes without cache maintenance;
//! * the DWC3 wrapper/core window (`0xa60_0000`, 1 MiB, low MMIO below DRAM):
//!   explicitly mapped Device-nGnRE;
//! * ramoops (`0xb000_0000`, 4 MiB) stays inside DRAM Normal-WB; it is
//!   excluded from the heap separately.
//!
//! Page tables and the L3 pool are static `.bss` arrays; init cannot allocate
//! or panic. Nothing here is validated on physical hardware.

use core::ptr;

use platform_qemu_virt::fdt::MemoryRegion;

const PAGE_SIZE: u64 = 4096;
const BLOCK_SIZE: u64 = 2 * 1024 * 1024;
const L1_ENTRIES: usize = 512;
const L2_ENTRIES: usize = 512;
const L3_ENTRIES: usize = 512;
/// Covers 0..10 GiB (`0x0..0xa_0000_0000`), including alioth's second bank
/// ending at `0x2_8000_0000`.
const MAX_L1_TABLES: usize = 10;
/// Alioth's 35 MiB framebuffer splits 18 2 MiB blocks; the USB DMA pool adds
/// at most one or two page tables; keep headroom.
const L3_POOL_TABLES: usize = 56;

const DESC_VALID: u64 = 0b01;
const DESC_TABLE: u64 = 0b11;
const DESC_PAGE: u64 = 0b11;
const AF: u64 = 1 << 10;
const SH_ISH: u64 = 3 << 8;
const ATTR_DEVICE: u64 = 0;
const ATTR_WB: u64 = 1;
const ATTR_NC: u64 = 2;
// Attr0 Device-nGnRE (0x04), Attr1 Normal-WB (0xff), Attr2 Normal-NC (0x44).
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

/// Framebuffer physical range to map Normal Non-cacheable (identity VA == PA).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramebufferRange {
    pub base: u64,
    pub size: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MmuError {
    TablePoolExhausted,
    FramebufferOutsideMappedMemory,
    MemoryRegionOutsideMap,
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
    // SAFETY: as `write_entry`; entries were initialised before the MMU on.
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
    // SAFETY: `l2_ptr()` is the static L2 array; offset l1*512+l2 is in
    // bounds because l1 < MAX_L1_TABLES and l2 < 512.
    unsafe {
        l2_ptr()
            .add(l1 * L2_ENTRIES + l2)
            .write(block_desc(addr, attr));
    }
}

fn map_wb_range(base: u64, size: u64) -> Result<(), MmuError> {
    if size == 0 {
        return Ok(());
    }
    let end = base
        .checked_add(size)
        .ok_or(MmuError::MemoryRegionOutsideMap)?;
    let limit = (MAX_L1_TABLES as u64) << 30;
    if end > limit {
        return Err(MmuError::MemoryRegionOutsideMap);
    }
    let mut addr = base & !(BLOCK_SIZE - 1);
    let end = end.div_ceil(BLOCK_SIZE) * BLOCK_SIZE;
    while addr < end {
        map_block(addr, ATTR_WB);
        addr += BLOCK_SIZE;
    }
    Ok(())
}

/// Maps every 2 MiB block intersecting `base..base+size` as Device-nGnRE.
/// Used for the DWC3 wrapper/core MMIO window; on alioth it lies below DRAM
/// and is already Device by default, but the mapping is made explicit.
fn map_device_range(base: u64, size: u64) -> Result<(), MmuError> {
    if size == 0 {
        return Ok(());
    }
    let end = base
        .checked_add(size)
        .ok_or(MmuError::MemoryRegionOutsideMap)?;
    let limit = (MAX_L1_TABLES as u64) << 30;
    if end <= base || end > limit {
        return Err(MmuError::MemoryRegionOutsideMap);
    }
    let mut addr = base & !(BLOCK_SIZE - 1);
    let end = end.div_ceil(BLOCK_SIZE) * BLOCK_SIZE;
    while addr < end {
        map_block(addr, ATTR_DEVICE);
        addr += BLOCK_SIZE;
    }
    Ok(())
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

fn split_block_to_pages(l1: usize, l2: usize) -> Result<*mut u64, MmuError> {
    let l2_entry = read_entry(l2_ptr(), l1 * L2_ENTRIES + l2);
    if l2_entry & 0b11 == DESC_TABLE {
        return Ok((l2_entry & !0xfff) as *mut u64);
    }
    if l2_entry & 0b11 != DESC_VALID {
        return Err(MmuError::FramebufferOutsideMappedMemory);
    }
    let attr = (l2_entry >> 2) & 0x7;
    let attr = if attr == ATTR_WB || attr == ATTR_NC {
        attr
    } else {
        ATTR_DEVICE
    };
    let block_base = ((l1 as u64) << 30) | ((l2 as u64) << 21);
    let table = allocate_l3().ok_or(MmuError::TablePoolExhausted)?;
    for page in 0..L3_ENTRIES {
        let pa = block_base + (page as u64) * PAGE_SIZE;
        write_entry(table, page, page_desc(pa, attr));
    }
    write_entry(l2_ptr(), l1 * L2_ENTRIES + l2, table_desc(table as u64));
    Ok(table)
}

fn map_nc_range(fb: FramebufferRange) -> Result<(), MmuError> {
    if fb.size == 0 {
        return Ok(());
    }
    let end = fb
        .base
        .checked_add(fb.size)
        .ok_or(MmuError::FramebufferOutsideMappedMemory)?;
    if end <= fb.base || end > ((MAX_L1_TABLES as u64) << 30) {
        return Err(MmuError::FramebufferOutsideMappedMemory);
    }
    let start = fb.base & !(PAGE_SIZE - 1);
    let end = end.div_ceil(PAGE_SIZE) * PAGE_SIZE;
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
        let first_l2 = ((a >> 21) as usize) & (L2_ENTRIES - 1);
        let last_l2 = ((b - 1) >> 21) as usize & (L2_ENTRIES - 1);
        for l2 in first_l2..=last_l2 {
            let block_base = ((l1 as u64) << 30) | ((l2 as u64) << 21);
            let whole = a <= block_base && block_base + BLOCK_SIZE <= b;
            if whole && read_entry(l2_ptr(), l1 * L2_ENTRIES + l2) & 0b11 == DESC_VALID {
                map_block(block_base, ATTR_NC);
                continue;
            }
            let table = split_block_to_pages(l1, l2)?;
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
    // SAFETY: EL1 translation-register setup followed by SCTLR_EL1.M/C/I
    // enable; the identity map covers the executing code, data, MMIO and the
    // framebuffer, and barriers order the table writes before SCTLR write.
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

        // Publish the same translation regime for secondary cores, cleaned
        // to PoC: they read it with their MMU (and caches) still off.
        let slot = &raw mut crate::worker::BMLLM_SECONDARY_MMU;
        (*slot) = [MAIR, TCR, l1, sctlr];
        let addr = slot as usize;
        dc_civac(addr);
        dc_civac(addr + 31);
        core::arch::asm!("dsb sy", options(nostack));
    }
}

/// Builds the alioth identity map and turns the MMU on. Must be called once,
/// with the MMU off, after BSS was cleared.
///
/// * `memory`: DTB `/memory` regions mapped Normal-WB.
/// * `extra_wb`: additional regions to map Normal-WB (kernel image, DTB).
/// * `framebuffer`: region carved out as Normal-NC 4 KiB pages.
/// * `dma_nc`: optional USB DMA pool mapped Normal-NC 4 KiB pages.
/// * `gpu_nc`: optional GPU pool, mapped like `dma_nc`.
/// * `usb_mmio`: optional DWC3 MMIO window mapped Device-nGnRE 2 MiB blocks.
pub fn init(
    memory: &[MemoryRegion],
    extra_wb: &[MemoryRegion],
    framebuffer: FramebufferRange,
    dma_nc: Option<FramebufferRange>,
    gpu_nc: Option<FramebufferRange>,
    usb_mmio: Option<FramebufferRange>,
) -> Result<(), MmuError> {
    zero_tables();

    // Wire L1 entries 0..MAX_L1_TABLES to the static L2 tables.
    for i in 0..MAX_L1_TABLES {
        let l2_addr = l2_ptr() as u64 + (i * L2_ENTRIES * 8) as u64;
        write_entry(l1_ptr(), i, table_desc(l2_addr));
    }

    // Default everywhere in the mapped 10 GiB: Device-nGnRE 2 MiB blocks.
    // GIC/timer MMIO in the low address space is therefore Device, never
    // cacheable; DRAM regions below are overridden to Normal-WB.
    let mut addr = 0u64;
    let limit = (MAX_L1_TABLES as u64) << 30;
    while addr < limit {
        map_block(addr, ATTR_DEVICE);
        addr += BLOCK_SIZE;
    }

    for region in memory {
        map_wb_range(region.base, region.size)?;
    }
    for region in extra_wb {
        map_wb_range(region.base, region.size)?;
    }
    if let Some(mmio) = usb_mmio {
        map_device_range(mmio.base, mmio.size)?;
    }
    map_nc_range(framebuffer)?;
    for dma in [dma_nc, gpu_nc].into_iter().flatten() {
        map_nc_range(dma)?;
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

/// Cache line size from CTR_EL0 (DminLine/IminLine, larger of the two).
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

/// Cleans the D-cache for `[start, end)` to the point of coherency.
pub fn clean_range(start: usize, end: usize) {
    if start >= end {
        return;
    }
    let line = cache_line_size();
    let mut addr = start & !(line - 1);
    while addr < end {
        dc_cvac(addr);
        addr += line;
    }
    // SAFETY: DSB ISH is a barrier with no memory operands.
    unsafe {
        core::arch::asm!("dsb ish", options(nostack));
    }
}

/// Cleans and invalidates the D-cache for `[start, end)` to the PoC.
pub fn clean_invalidate_range(start: usize, end: usize) {
    if start >= end {
        return;
    }
    let line = cache_line_size();
    let mut addr = start & !(line - 1);
    while addr < end {
        dc_civac(addr);
        addr += line;
    }
    // SAFETY: DSB ISH is a barrier with no memory operands.
    unsafe {
        core::arch::asm!("dsb ish", options(nostack));
    }
}
