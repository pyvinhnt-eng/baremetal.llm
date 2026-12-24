//! The memory the GMU and the GPU see during the bring-up, and their two page
//! tables. Everything comes from one pool that the CPU maps non-cacheable, so
//! no cache maintenance is needed.

use adreno::bus::Space;
use adreno::gmu_fw::{FwMap, Target};
use adreno::hfi::TABLE_BYTES;
use device_memory::{
    CpuVirt, Iova, MapAttrs, MemError, PageTables, PhysAddr, PlatformMemory, Shareability,
    TableArea,
};

pub const POOL_SIZE: u64 = 0x10_0000;
pub const POOL_ALIGN: u64 = 0x10_0000;
/// GPU address of the memory for kernels and their buffers.
pub const ARENA_VA: u64 = 0x2_0000_0000;
/// Where the arena is in the region set aside.
pub const ARENA_AT: u64 = 2 << 20;
pub const REGION_ALIGN: u64 = 2 << 20;

/// What the boot sets aside for an arena of `arena` bytes.
pub const fn region_size(arena: u64) -> u64 {
    if arena == 0 {
        POOL_SIZE
    } else {
        ARENA_AT + arena
    }
}
const PAGE: u64 = 4096;

/// GMU addresses of the message queues and the log, as Android places them.
pub const HFI_TABLE: u32 = 0x6000_1000;
const GMU_LOG: u32 = 0x6000_6000;
/// `PWR_COL_CP_MSG`: the log's address, plus its pages minus one.
pub const GMU_LOG_WORD: u32 = GMU_LOG;

/// GPU addresses (our choice). A free page follows each.
pub const UCODE_VA: u64 = 0x1_0000_0000;
pub const UCODE_LEN: u64 = 0x8000;
pub const RING_VA: u64 = 0x1_0001_0000;
const RING_LEN: u64 = 0x8000;
pub const RPTR_VA: u64 = 0x1_0002_0000;
pub const IB_VA: u64 = 0x1_0002_2000;
pub const FENCE_VA: u64 = 0x1_0002_4000;
pub const TEST_VA: u64 = 0x1_0002_6000;

const GMU_TABLES: usize = 8;
/// The root, two for the fixed buffers and one for each GiB of the arena.
const GPU_TABLES: usize = 11;
/// Room for the ZAP headers and hashes.
pub const METADATA_LEN: u64 = 0x2000;
const MAX_PIECES: usize = 16;

#[derive(Clone, Copy, Debug)]
struct Piece {
    space: Space,
    iova: u64,
    phys: u64,
    len: u64,
}

/// What was placed where.
#[derive(Debug)]
pub struct Layout {
    pieces: [Option<Piece>; MAX_PIECES],
    pub gmu_root: u64,
    pub gpu_root: u64,
    pub metadata: u64,
    /// CPU and physical address of the arena.
    pub arena: u64,
    /// Its bytes; 0 if there is none.
    pub arena_len: u64,
}

struct Builder<'m, M> {
    mem: &'m mut M,
    next: u64,
    end: u64,
    pieces: [Option<Piece>; MAX_PIECES],
    count: usize,
}

impl<M: PlatformMemory> Builder<'_, M> {
    /// Zeroed whole pages.
    fn take(&mut self, len: u64) -> Result<u64, MemError> {
        let at = self.next;
        let end = len
            .checked_next_multiple_of(PAGE)
            .and_then(|l| at.checked_add(l))
            .filter(|&e| len != 0 && e <= self.end)
            .ok_or(MemError::Exhausted)?;
        for a in (at..end).step_by(64) {
            self.mem.write(CpuVirt::new(a), &[0; 64]);
        }
        self.next = end;
        Ok(at)
    }

    fn tables<const T: usize>(&mut self) -> Result<PageTables<T>, MemError> {
        let at = self.take(T as u64 * PAGE)?;
        let area = TableArea {
            virt: CpuVirt::new(at),
            phys: PhysAddr::new(at),
            tables: T,
        };
        PageTables::new(area, self.mem)
    }

    fn add<const T: usize>(
        &mut self,
        tables: &mut PageTables<T>,
        space: Space,
        iova: u64,
        len: u64,
        attrs: MapAttrs,
    ) -> Result<(), MemError> {
        let phys = self.take(len)?;
        let len = len.next_multiple_of(PAGE);
        tables.map(self.mem, Iova::new(iova), PhysAddr::new(phys), len, attrs)?;
        *self.pieces.get_mut(self.count).ok_or(MemError::Exhausted)? = Some(Piece {
            space,
            iova,
            phys,
            len,
        });
        self.count += 1;
        Ok(())
    }
}

/// Attributes another A650 used: `MAIR` slot 0 (non-cacheable), outer
/// shareable. The GMU is privileged; the GPU is not.
const fn attrs(space: Space, read_only: bool, executable: bool) -> MapAttrs {
    MapAttrs {
        attr_index: 0,
        shareability: Shareability::OuterShareable,
        read_only,
        unprivileged: matches!(space, Space::Gpu),
        executable,
    }
}

impl Layout {
    /// Fill the pool at `base` ([`POOL_SIZE`] bytes, physical and CPU address
    /// equal), and map the `arena_len` bytes after it for the GPU. `maps` is what the GMU image asks for.
    pub fn build<M: PlatformMemory>(
        mem: &mut M,
        base: u64,
        arena_len: u64,
        maps: impl Iterator<Item = FwMap>,
    ) -> Result<Self, MemError> {
        if base == 0 || !base.is_multiple_of(POOL_ALIGN) {
            return Err(MemError::Misaligned);
        }
        let mut b = Builder {
            mem,
            next: base,
            end: base.checked_add(POOL_SIZE).ok_or(MemError::Overflow)?,
            pieces: [None; MAX_PIECES],
            count: 0,
        };
        let mut gmu = b.tables::<GMU_TABLES>()?;
        let mut gpu = b.tables::<GPU_TABLES>()?;
        let metadata = b.take(METADATA_LEN)?;

        for m in maps.filter(|m| m.target == Target::Memory) {
            // Only the instruction cache window holds code.
            let (icache, len) = adreno::gmu_fw::ICACHE;
            let code = (icache..icache + len).contains(&m.addr);
            let a = attrs(Space::Gmu, false, code);
            b.add(&mut gmu, Space::Gmu, m.addr.into(), m.len.into(), a)?;
        }
        for (at, len) in [(HFI_TABLE, u64::from(TABLE_BYTES)), (GMU_LOG, PAGE)] {
            let a = attrs(Space::Gmu, false, false);
            b.add(&mut gmu, Space::Gmu, at.into(), len, a)?;
        }
        for (at, len, read_only) in [
            (UCODE_VA, UCODE_LEN, true),
            (RING_VA, RING_LEN, false),
            (RPTR_VA, PAGE, false),
            (IB_VA, PAGE, true),
            (FENCE_VA, PAGE, false),
            (TEST_VA, PAGE, false),
        ] {
            let a = attrs(Space::Gpu, read_only, true);
            b.add(&mut gpu, Space::Gpu, at, len, a)?;
        }
        let arena = base + ARENA_AT;
        if arena_len != 0 {
            let a = attrs(Space::Gpu, false, true);
            let (iova, phys) = (Iova::new(ARENA_VA), PhysAddr::new(arena));
            gpu.map(b.mem, iova, phys, arena_len, a)?;
        }
        Ok(Layout {
            arena,
            arena_len,
            pieces: b.pieces,
            gmu_root: gmu.root().get(),
            gpu_root: gpu.root().get(),
            metadata,
        })
    }

    /// CPU address of a 32-bit word the device sees at `addr`.
    pub fn word(&self, space: Space, addr: u64) -> Option<u64> {
        self.pieces.iter().flatten().find_map(|p| {
            let at = addr.checked_sub(p.iova)?;
            (p.space == space && addr.is_multiple_of(4) && at < p.len).then_some(p.phys + at)
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use device_memory::Barrier;
    use std::vec;
    use std::vec::Vec;

    extern crate std;

    pub const BASE: u64 = 0x9000_0000;
    /// As large as the full Loyal needs, and more.
    const ARENA: u64 = 7 << 30;

    pub struct Ram(Vec<u8>);

    impl Ram {
        pub fn new() -> Self {
            Ram(vec![0xaa; POOL_SIZE as usize])
        }
        fn at(&self, va: u64) -> usize {
            usize::try_from(va - BASE).unwrap()
        }
        fn entry(&self, va: u64) -> u64 {
            let i = self.at(va);
            u64::from_le_bytes(self.0[i..i + 8].try_into().unwrap())
        }
        /// The leaf the device's own walk ends at.
        fn leaf(&self, root: u64, iova: u64) -> u64 {
            let mut table = root;
            for level in 1..=3 {
                let e = self.entry(table + ((iova >> (39 - 9 * level)) & 511) * 8);
                if e & 3 != 3 || level == 3 {
                    return e;
                }
                table = e & 0x0000_ffff_ffff_f000;
            }
            0
        }
    }

    impl PlatformMemory for Ram {
        fn line_size(&self) -> u64 {
            64
        }
        fn read(&mut self, va: CpuVirt, out: &mut [u8]) {
            let i = self.at(va.get());
            out.copy_from_slice(&self.0[i..i + out.len()]);
        }
        fn write(&mut self, va: CpuVirt, data: &[u8]) {
            let i = self.at(va.get());
            self.0[i..i + data.len()].copy_from_slice(data);
        }
        fn clean(&mut self, _: CpuVirt, _: u64) {}
        fn invalidate(&mut self, _: CpuVirt, _: u64) {}
        fn clean_invalidate(&mut self, _: CpuVirt, _: u64) {}
        fn barrier(&mut self, _: Barrier) {}
    }

    /// The memory this phone's `a650_gmu.bin` lists.
    fn phone() -> impl Iterator<Item = FwMap> {
        [
            (0, 0x200, Target::Itcm),
            (0x4000, 0x8000, Target::Memory),
            (0x14_4000, 0x1_3000, Target::Memory),
            (0x15_7000, 0x9000, Target::Memory),
            (0x6000_0000, 0x1000, Target::Memory),
        ]
        .into_iter()
        .map(|(addr, len, target)| FwMap { addr, len, target })
    }

    #[test]
    fn both_page_tables_lead_to_the_cpu_view() {
        let mut ram = Ram::new();
        let l = Layout::build(&mut ram, BASE, ARENA, phone()).unwrap();
        let mut seen = Vec::new();
        for (space, root, va, flags) in [
            // Privileged, writable; only firmware memory is executable.
            (Space::Gmu, l.gmu_root, 0x4000, 0xe03),
            (Space::Gmu, l.gmu_root, 0x15_f000, 0xe03),
            (Space::Gmu, l.gmu_root, 0x6000_0000, 0xe03 | 3 << 53),
            (Space::Gmu, l.gmu_root, 0x6000_4000, 0xe03 | 3 << 53),
            (Space::Gmu, l.gmu_root, 0x6000_6000, 0xe03 | 3 << 53),
            // Unprivileged; firmware and commands are read only.
            (Space::Gpu, l.gpu_root, UCODE_VA + 0x7000, 0xec3),
            (Space::Gpu, l.gpu_root, RING_VA, 0xe43),
            (Space::Gpu, l.gpu_root, IB_VA, 0xec3),
            (Space::Gpu, l.gpu_root, TEST_VA, 0xe43),
        ] {
            let phys = l.word(space, va).unwrap();
            assert_eq!(ram.leaf(root, va), phys | flags, "{va:#x}");
            assert_eq!(ram.entry(phys), 0, "not zeroed: {va:#x}");
            seen.push(phys);
        }
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 9);
        for (space, va) in [
            (Space::Gmu, 0),
            (Space::Gmu, 0xc000),
            (Space::Gmu, 0x6000_5000),
            (Space::Gpu, 0x4000),
            (Space::Gpu, TEST_VA + PAGE),
            (Space::Gpu, RING_VA + 2),
        ] {
            assert_eq!(l.word(space, va), None, "{va:#x}");
        }
        assert_eq!(ram.leaf(l.gmu_root, RING_VA), 0);
        // The arena is not reached through `word`.
        assert_eq!(l.word(Space::Gpu, ARENA_VA), None);
        for at in [0, 2 << 20, ARENA - (2 << 20)] {
            assert_eq!(ram.leaf(l.gpu_root, ARENA_VA + at), (l.arena + at) | 0xe41);
        }
        assert_eq!(ram.leaf(l.gpu_root, ARENA_VA + ARENA), 0);
    }

    #[test]
    fn requests_that_do_not_fit_are_refused() {
        let mut ram = Ram::new();
        let big = |addr, len| {
            core::iter::once(FwMap {
                addr,
                len,
                target: Target::Memory,
            })
        };
        let mut go = |addr, len| Layout::build(&mut ram, BASE, 0, big(addr, len)).err();
        assert_eq!(go(0x4000, 0x10_0000), Some(MemError::Exhausted));
        // Over the message queues.
        assert_eq!(go(HFI_TABLE, 0x1000), Some(MemError::AlreadyMapped));
        assert_eq!(
            Layout::build(&mut ram, BASE + 0x1000, 0, phone()).err(),
            Some(MemError::Misaligned)
        );
    }
}
