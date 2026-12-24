//! SMMU stage-1 page-table writer. Pure logic: it writes descriptors into
//! memory through [`PlatformMemory`] and touches no register.
//!
//! Format: VMSAv8-64 long descriptors, 4 KiB granule, 39-bit input address
//! (levels 1 to 3), 40-bit output address, 4 KiB pages and 2 MiB blocks. An
//! SMMUv2 (Arm MMU-500) context bank uses this format when it is set to
//! AArch64 translation (Arm IHI 0062; descriptor layout Arm DDI 0487). The
//! bit positions match `platform/alioth/src/mmu.rs`.
//!
//! Rules: a valid entry is never overwritten, so no break-before-make is
//! needed. A table emptied by `unmap` is retired and is reused only after
//! [`PageTables::release_retired`], which the caller runs after a confirmed
//! TLB invalidation.

use crate::{Barrier, CpuVirt, Iova, MemError, PhysAddr, PlatformMemory, BLOCK_SIZE, PAGE_SIZE};

const ENTRIES: u64 = 512;
const INPUT_BITS: u32 = 39;
const OUTPUT_BITS: u32 = 40;
const ADDR_MASK: u64 = 0x0000_ffff_ffff_f000;
const BLOCK: u64 = 0b01;
/// Table descriptor at levels 1 and 2, page descriptor at level 3.
const TABLE_OR_PAGE: u64 = 0b11;
const AP_UNPRIVILEGED: u64 = 1 << 6;
const AP_READ_ONLY: u64 = 1 << 7;
const AF: u64 = 1 << 10;
const NOT_GLOBAL: u64 = 1 << 11;
const PXN: u64 = 1 << 53;
const UXN: u64 = 1 << 54;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shareability {
    NonShareable = 0b00,
    OuterShareable = 0b10,
    InnerShareable = 0b11,
}

/// Leaf attributes. `attr_index` selects a MAIR slot that the context-bank
/// setup must fill; this crate does not choose the memory type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapAttrs {
    pub attr_index: u8,
    pub shareability: Shareability,
    pub read_only: bool,
    /// Sets AP\[1\]; needed when the device issues unprivileged transactions.
    pub unprivileged: bool,
    /// The device may fetch instructions from it (GMU firmware).
    pub executable: bool,
}

/// Memory reserved for translation tables: `tables` consecutive 4 KiB pages.
/// The first one is the root (the value for `TTBR0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableArea {
    pub virt: CpuVirt,
    pub phys: PhysAddr,
    pub tables: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Table {
    Free,
    Used,
    Retired,
}

/// Writer state for one address space with at most `T` tables.
#[derive(Debug)]
pub struct PageTables<const T: usize> {
    area: TableArea,
    state: [Table; T],
    /// Valid entries per table.
    valid: [u16; T],
}

fn index(iova: u64, level: u32) -> u64 {
    (iova >> (12 + 9 * (3 - level))) & (ENTRIES - 1)
}

fn check_range(iova: Iova, len: u64) -> Result<u64, MemError> {
    if len == 0 {
        return Err(MemError::Invalid);
    }
    if !iova.is_aligned(PAGE_SIZE) || !len.is_multiple_of(PAGE_SIZE) {
        return Err(MemError::Misaligned);
    }
    let end = iova.get().checked_add(len).ok_or(MemError::Overflow)?;
    if end > 1 << INPUT_BITS {
        return Err(MemError::OutOfBounds);
    }
    Ok(end)
}

impl<const T: usize> PageTables<T> {
    /// Zeroes and cleans the whole area. The device must not be walking it.
    pub fn new<M: PlatformMemory>(area: TableArea, mem: &mut M) -> Result<Self, MemError> {
        if area.tables == 0 || area.tables > T || area.tables > usize::from(u16::MAX) {
            return Err(MemError::Invalid);
        }
        if !area.phys.is_aligned(PAGE_SIZE) || !area.virt.is_aligned(PAGE_SIZE) {
            return Err(MemError::Misaligned);
        }
        let bytes = (area.tables as u64)
            .checked_mul(PAGE_SIZE)
            .ok_or(MemError::Overflow)?;
        area.virt.checked_add(bytes)?;
        if area.phys.checked_add(bytes)?.get() > 1 << OUTPUT_BITS {
            return Err(MemError::OutOfBounds);
        }
        let zero = [0u8; 64];
        let mut offset = 0;
        while offset < bytes {
            mem.write(area.virt.checked_add(offset)?, &zero);
            offset += 64;
        }
        mem.clean(area.virt, bytes);
        mem.barrier(Barrier::MaintenanceDone);
        let mut state = [Table::Free; T];
        state[0] = Table::Used;
        Ok(Self {
            area,
            state,
            valid: [0; T],
        })
    }

    pub fn root(&self) -> PhysAddr {
        self.area.phys
    }

    /// Tables neither in use nor waiting for a TLB invalidation.
    pub fn free_tables(&self) -> usize {
        self.state[..self.area.tables]
            .iter()
            .filter(|&&s| s == Table::Free)
            .count()
    }

    fn entry_va(&self, table: usize, entry: u64) -> CpuVirt {
        CpuVirt::new(self.area.virt.get() + table as u64 * PAGE_SIZE + entry * 8)
    }

    fn get<M: PlatformMemory>(&self, mem: &mut M, table: usize, entry: u64) -> u64 {
        let mut b = [0u8; 8];
        mem.read(self.entry_va(table, entry), &mut b);
        u64::from_le_bytes(b)
    }

    fn set<M: PlatformMemory>(&self, mem: &mut M, table: usize, entry: u64, value: u64) {
        let va = self.entry_va(table, entry);
        mem.write(va, &value.to_le_bytes());
        mem.clean(va, 8);
    }

    /// Table number a table descriptor points at.
    fn child(&self, descriptor: u64) -> Result<usize, MemError> {
        (descriptor & ADDR_MASK)
            .checked_sub(self.area.phys.get())
            .map(|off| (off / PAGE_SIZE) as usize)
            .filter(|&t| t < self.area.tables)
            .ok_or(MemError::Invalid)
    }

    /// Returns `(level, table, entry, descriptor)` where the walk stops.
    fn walk<M: PlatformMemory>(
        &self,
        mem: &mut M,
        iova: u64,
    ) -> Result<(u32, usize, u64, u64), MemError> {
        let mut table = 0;
        let mut level = 1;
        loop {
            let entry = index(iova, level);
            let d = self.get(mem, table, entry);
            if level == 3 || d & 0b11 != TABLE_OR_PAGE {
                return Ok((level, table, entry, d));
            }
            table = self.child(d)?;
            level += 1;
        }
    }

    /// Software walk of the CPU view.
    pub fn translate<M: PlatformMemory>(&self, mem: &mut M, iova: Iova) -> Option<PhysAddr> {
        if iova.get() >= 1 << INPUT_BITS {
            return None;
        }
        let (level, _, _, d) = self.walk(mem, iova.get()).ok()?;
        let size = match (level, d & 0b11) {
            (3, TABLE_OR_PAGE) => PAGE_SIZE,
            (2, BLOCK) => BLOCK_SIZE,
            _ => return None,
        };
        Some(PhysAddr::new(
            (d & ADDR_MASK & !(size - 1)) | (iova.get() & (size - 1)),
        ))
    }

    /// Maps `len` bytes. All or nothing: every failure is detected before the
    /// first descriptor is written.
    pub fn map<M: PlatformMemory>(
        &mut self,
        mem: &mut M,
        iova: Iova,
        phys: PhysAddr,
        len: u64,
        attrs: MapAttrs,
    ) -> Result<(), MemError> {
        let end = check_range(iova, len)?;
        if !phys.is_aligned(PAGE_SIZE) {
            return Err(MemError::Misaligned);
        }
        if phys.checked_add(len)?.get() > 1 << OUTPUT_BITS {
            return Err(MemError::OutOfBounds);
        }
        if attrs.attr_index > 7 {
            return Err(MemError::Invalid);
        }
        let block_fits = |at: u64, pa: u64| {
            at.is_multiple_of(BLOCK_SIZE) && pa.is_multiple_of(BLOCK_SIZE) && end - at >= BLOCK_SIZE
        };

        // Pass 1: no overlap, and count the tables the mapping needs.
        let mut needed = 0;
        let mut counted_l2 = u64::MAX;
        let mut counted_l3 = u64::MAX;
        let mut at = iova.get();
        while at < end {
            let pa = phys.get() + (at - iova.get());
            let step = if block_fits(at, pa) {
                BLOCK_SIZE
            } else {
                PAGE_SIZE
            };
            let (level, _, _, d) = self.walk(mem, at)?;
            // A table where a block would go counts as a mapping: it cannot
            // be empty, because empty tables are unlinked.
            if d & 1 != 0 || (step == BLOCK_SIZE && level == 3) {
                return Err(MemError::AlreadyMapped);
            }
            if level == 1 && counted_l2 != at >> 30 {
                counted_l2 = at >> 30;
                needed += 1;
            }
            if step == PAGE_SIZE && level < 3 && counted_l3 != at >> 21 {
                counted_l3 = at >> 21;
                needed += 1;
            }
            at += step;
        }
        if needed > self.free_tables() {
            return Err(MemError::Exhausted);
        }

        // Pass 2: cannot fail.
        let mut leaf = AF
            | NOT_GLOBAL
            | (u64::from(attrs.attr_index) << 2)
            | ((attrs.shareability as u64) << 8);
        if !attrs.executable {
            leaf |= PXN | UXN;
        }
        if attrs.read_only {
            leaf |= AP_READ_ONLY;
        }
        if attrs.unprivileged {
            leaf |= AP_UNPRIVILEGED;
        }
        let mut at = iova.get();
        while at < end {
            let pa = phys.get() + (at - iova.get());
            let (target, step, kind) = if block_fits(at, pa) {
                (2, BLOCK_SIZE, BLOCK)
            } else {
                (3, PAGE_SIZE, TABLE_OR_PAGE)
            };
            let mut table = 0;
            for level in 1..target {
                let entry = index(at, level);
                let d = self.get(mem, table, entry);
                table = if d & 1 == 0 {
                    let new = self.state[..self.area.tables]
                        .iter()
                        .position(|&s| s == Table::Free)
                        .ok_or(MemError::Exhausted)?;
                    self.state[new] = Table::Used;
                    let pa = self.area.phys.get() + new as u64 * PAGE_SIZE;
                    self.set(mem, table, entry, pa | TABLE_OR_PAGE);
                    self.valid[table] += 1;
                    new
                } else {
                    self.child(d)?
                };
            }
            self.set(mem, table, index(at, target), pa | leaf | kind);
            self.valid[table] += 1;
            at += step;
        }
        mem.barrier(Barrier::MaintenanceDone);
        Ok(())
    }

    /// Removes a mapping. The range must be fully mapped and must cover whole
    /// blocks. The caller must then invalidate the TLB.
    pub fn unmap<M: PlatformMemory>(
        &mut self,
        mem: &mut M,
        iova: Iova,
        len: u64,
    ) -> Result<(), MemError> {
        let end = check_range(iova, len)?;
        let mut at = iova.get();
        while at < end {
            let (level, _, _, d) = self.walk(mem, at)?;
            let size = match (level, d & 0b11) {
                (3, TABLE_OR_PAGE) => PAGE_SIZE,
                (2, BLOCK) => BLOCK_SIZE,
                _ => return Err(MemError::NotMapped),
            };
            if !at.is_multiple_of(size) || end - at < size {
                return Err(MemError::Misaligned);
            }
            at += size;
        }
        let mut at = iova.get();
        while at < end {
            // Path from the root, so emptied tables can be unlinked.
            let mut path = [(0usize, 0u64); 3];
            let mut table = 0;
            let mut depth = 0;
            let size = loop {
                let level = depth as u32 + 1;
                let entry = index(at, level);
                let d = self.get(mem, table, entry);
                path[depth] = (table, entry);
                if level == 3 {
                    break PAGE_SIZE;
                }
                if d & 0b11 == BLOCK {
                    break BLOCK_SIZE;
                }
                table = self.child(d)?;
                depth += 1;
            };
            loop {
                let (table, entry) = path[depth];
                self.set(mem, table, entry, 0);
                self.valid[table] -= 1;
                if self.valid[table] != 0 || table == 0 {
                    break;
                }
                self.state[table] = Table::Retired;
                depth -= 1;
            }
            at += size;
        }
        mem.barrier(Barrier::MaintenanceDone);
        Ok(())
    }

    /// Makes retired tables reusable. Call only after a confirmed TLB
    /// invalidation.
    pub fn release_retired(&mut self) {
        for s in &mut self.state {
            if *s == Table::Retired {
                *s = Table::Free;
            }
        }
    }
}
