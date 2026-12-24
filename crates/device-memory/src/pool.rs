//! Buffers of one device address space: allocation, ownership, fences,
//! quarantine and accounting.

use core::sync::atomic::{AtomicU32, Ordering};

use crate::{
    line_span, Alignment, Barrier, CpuVirt, DeviceControl, FenceId, FenceStatus, Iova, MapAttrs,
    MemError, PageTables, PhysAddr, PhysSpan, PlatformMemory, RangeAllocator, TableArea, TickClock,
    Timeout, BLOCK_SIZE, PAGE_SIZE,
};

/// Buffers one submission may reference.
pub const MAX_FENCE_REFS: usize = 16;
/// `wait` also gives up after this many polls without the clock advancing, so
/// a stopped clock cannot make it unbounded.
pub const MAX_STALLED_POLLS: u32 = 1 << 20;

static POOL_IDS: AtomicU32 = AtomicU32::new(1);
/// Shared by all pools, so a fence is never reused within a boot.
static FENCE_IDS: AtomicU32 = AtomicU32::new(1);

/// Physically contiguous memory given to the pool, with its CPU mapping. The
/// platform reserves it (outside the heap) and vouches that `virt + n` and
/// `phys + n` are the same byte for `n < len`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub virt: CpuVirt,
    pub phys: PhysAddr,
    pub len: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct PoolConfig<'a> {
    pub region: Region,
    pub tables: TableArea,
    pub iova_base: Iova,
    pub iova_len: u64,
    pub attrs: MapAttrs,
    /// Kernel image, DTB, framebuffer, ramoops, other drivers' DMA pools and
    /// anything else the region and tables must not touch.
    pub exclusions: &'a [PhysSpan],
    /// Bound for TLB invalidation and reset at init.
    pub control_timeout: Timeout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    ToDevice,
    FromDevice,
    Bidirectional,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Handle {
    pool: u32,
    slot: u16,
    generation: u32,
}

/// A buffer the CPU owns. Move-only.
#[derive(Debug)]
pub struct CpuBuffer {
    handle: Handle,
    len: u64,
}

/// A buffer the device owns. Move-only; the CPU cannot reach its bytes.
#[derive(Debug)]
pub struct DeviceBuffer {
    handle: Handle,
    len: u64,
    iova: Iova,
    direction: Direction,
}

impl CpuBuffer {
    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl DeviceBuffer {
    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The address to put in a command. Only a device-owned buffer exposes it.
    pub fn iova(&self) -> Iova {
        self.iova
    }

    pub fn direction(&self) -> Direction {
        self.direction
    }
}

/// A refused transfer, returning what the caller passed in.
#[derive(Debug)]
pub struct Refused<T> {
    pub error: MemError,
    pub value: T,
}

/// Snapshot for a memory ledger. Admit [`Pool::footprint`] before allocating.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Accounting {
    /// Page-rounded bytes of every buffer not yet freed, quarantined included.
    pub live_bytes: u64,
    pub peak_bytes: u64,
    /// Part of `live_bytes` that cannot be reused before recovery.
    pub quarantined_bytes: u64,
    pub buffers: u32,
    pub quarantined_buffers: u32,
    pub in_flight: u32,
    /// Fixed reservation for translation tables.
    pub table_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
    Empty,
    Cpu,
    Device,
    Quarantined,
    /// The generation counter is spent; the slot holds no memory.
    Retired,
}

#[derive(Clone, Copy, Debug)]
struct Slot {
    owner: Owner,
    generation: u32,
    offset: u64,
    bytes: u64,
    iova: u64,
    pending: u32,
    mapped: bool,
    /// `(start, len)` of the bytes the CPU may access and maintenance covers.
    window: (u64, u64),
    /// A device write since the last whole-buffer invalidate: CPU lines
    /// outside the window may be old.
    stale: bool,
}

const EMPTY_SLOT: Slot = Slot {
    owner: Owner::Empty,
    generation: 0,
    offset: 0,
    bytes: 0,
    iova: 0,
    pending: 0,
    mapped: false,
    window: (0, 0),
    stale: false,
};

#[derive(Clone, Copy, Debug)]
struct Flight {
    fence: u32,
    refs: [u16; MAX_FENCE_REFS],
    count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Health {
    Ok,
    Faulted,
    Removed,
}

/// One device address space: at most `B` buffers, `F` submissions in flight
/// and `T` translation tables. Nothing is heap allocated.
#[derive(Debug)]
pub struct Pool<M, D, const B: usize, const F: usize, const T: usize> {
    mem: M,
    dev: D,
    id: u32,
    region: Region,
    table_bytes: u64,
    attrs: MapAttrs,
    control_timeout: Timeout,
    phys: RangeAllocator<B>,
    iova: RangeAllocator<B>,
    tables: PageTables<T>,
    slots: [Slot; B],
    flights: [Option<Flight>; F],
    peak_bytes: u64,
    health: Health,
}

impl<M, D, const B: usize, const F: usize, const T: usize> Pool<M, D, B, F, T>
where
    M: PlatformMemory,
    D: DeviceControl,
{
    /// Stops the device, clears its tables and invalidates its TLB. Safe to
    /// repeat over the same region after an earlier pool was dropped.
    pub fn new(config: PoolConfig<'_>, mut mem: M, mut dev: D) -> Result<Self, MemError> {
        let line = mem.line_size();
        let region = config.region;
        if !line.is_power_of_two() || line > PAGE_SIZE || B > usize::from(u16::MAX) {
            return Err(MemError::Invalid);
        }
        if region.len == 0 || config.iova_len == 0 {
            return Err(MemError::Invalid);
        }
        if !region.virt.is_aligned(PAGE_SIZE)
            || !region.phys.is_aligned(PAGE_SIZE)
            || !region.len.is_multiple_of(PAGE_SIZE)
            || !config.iova_base.is_aligned(PAGE_SIZE)
            || !config.iova_len.is_multiple_of(PAGE_SIZE)
        {
            return Err(MemError::Misaligned);
        }
        // IOVA 0 is never handed out.
        if config.iova_base.get() == 0 {
            return Err(MemError::Invalid);
        }
        region.virt.checked_add(region.len)?;
        // 40-bit output and 39-bit input addresses (see `pagetable`).
        if region.phys.checked_add(region.len)?.get() > 1 << 40
            || config.iova_base.checked_add(config.iova_len)?.get() > 1 << 39
        {
            return Err(MemError::OutOfBounds);
        }
        let table_bytes = (config.tables.tables as u64)
            .checked_mul(PAGE_SIZE)
            .ok_or(MemError::Overflow)?;
        let region_phys = PhysSpan {
            base: region.phys,
            len: region.len,
        };
        let table_phys = PhysSpan {
            base: config.tables.phys,
            len: table_bytes,
        };
        let virt_span = |v: CpuVirt, len| PhysSpan {
            base: PhysAddr::new(v.get()),
            len,
        };
        if region_phys.overlaps(table_phys)
            || virt_span(region.virt, region.len)
                .overlaps(virt_span(config.tables.virt, table_bytes))
            || config
                .exclusions
                .iter()
                .any(|&e| e.overlaps(region_phys) || e.overlaps(table_phys))
        {
            return Err(MemError::Overlap);
        }
        let phys = RangeAllocator::new(0, region.len)?;
        let iova = RangeAllocator::new(config.iova_base.get(), config.iova_len)?;
        if !dev.stop_and_reset(config.control_timeout) {
            return Err(MemError::ResetFailed);
        }
        let tables = PageTables::new(config.tables, &mut mem)?;
        if !dev.invalidate_tlb(config.control_timeout) {
            return Err(MemError::TlbTimeout);
        }
        Ok(Self {
            mem,
            dev,
            id: POOL_IDS.fetch_add(1, Ordering::Relaxed),
            region,
            table_bytes,
            attrs: config.attrs,
            control_timeout: config.control_timeout,
            phys,
            iova,
            tables,
            slots: [EMPTY_SLOT; B],
            flights: [None; F],
            peak_bytes: 0,
            health: Health::Ok,
        })
    }

    pub fn memory_mut(&mut self) -> &mut M {
        &mut self.mem
    }

    pub fn device_mut(&mut self) -> &mut D {
        &mut self.dev
    }

    /// Value for the context bank's `TTBR0`.
    pub fn table_root(&self) -> PhysAddr {
        self.tables.root()
    }

    /// Bytes an allocation of `len` commits, for ledger admission.
    pub fn footprint(len: u64) -> Result<u64, MemError> {
        if len == 0 {
            return Err(MemError::Invalid);
        }
        len.checked_next_multiple_of(PAGE_SIZE)
            .ok_or(MemError::Overflow)
    }

    pub fn accounting(&self) -> Accounting {
        let mut a = Accounting {
            peak_bytes: self.peak_bytes,
            table_bytes: self.table_bytes,
            in_flight: self.flights.iter().flatten().count() as u32,
            ..Accounting::default()
        };
        for s in &self.slots {
            if matches!(s.owner, Owner::Empty | Owner::Retired) {
                continue;
            }
            a.live_bytes += s.bytes;
            a.buffers += 1;
            if s.owner == Owner::Quarantined {
                a.quarantined_bytes += s.bytes;
                a.quarantined_buffers += 1;
            }
        }
        a
    }

    fn usable(&self) -> Result<(), MemError> {
        match self.health {
            Health::Ok => Ok(()),
            Health::Faulted => Err(MemError::Faulted),
            Health::Removed => Err(MemError::DeviceRemoved),
        }
    }

    /// The device state is unknown: refuse new work. A removed device stays
    /// removed.
    fn fault(&mut self) {
        if self.health == Health::Ok {
            self.health = Health::Faulted;
        }
    }

    fn slot(&self, handle: Handle) -> Result<usize, MemError> {
        let i = usize::from(handle.slot);
        match self.slots.get(i) {
            Some(s)
                if handle.pool == self.id
                    && s.generation == handle.generation
                    && !matches!(s.owner, Owner::Empty | Owner::Retired) =>
            {
                Ok(i)
            }
            _ => Err(MemError::StaleHandle),
        }
    }

    fn owned(&self, handle: Handle, owner: Owner) -> Result<usize, MemError> {
        let i = self.slot(handle)?;
        match self.slots[i].owner {
            o if o == owner => Ok(i),
            Owner::Quarantined => Err(MemError::Quarantined),
            _ => Err(MemError::StaleHandle),
        }
    }

    fn va(&self, i: usize) -> CpuVirt {
        // Inside the region, whose end was checked at init.
        CpuVirt::new(self.region.virt.get() + self.slots[i].offset)
    }

    /// Allocates, zeroes and maps a buffer at an address of the pool's
    /// choosing, with an unmapped guard page on both sides. On failure nothing
    /// is retained.
    pub fn allocate(&mut self, len: u64, align: Alignment) -> Result<CpuBuffer, MemError> {
        self.place(None, len, align)
    }

    /// Like [`Self::allocate`], at exactly `iova`.
    ///
    /// The range must lie in the pool's IOVA window (which excludes 0) and be
    /// aligned to `align` and to a page. It must not overlap a buffer or the
    /// guard page of an automatically placed one (`Overlap`). It reserves no
    /// guard of its own: the pages around it fault while nothing is mapped
    /// there, but another `allocate_at` may take them, and then there is no
    /// guard between the two. `allocate` never takes them.
    pub fn allocate_at(
        &mut self,
        iova: Iova,
        len: u64,
        align: Alignment,
    ) -> Result<CpuBuffer, MemError> {
        self.place(Some(iova), len, align)
    }

    fn place(
        &mut self,
        at: Option<Iova>,
        len: u64,
        align: Alignment,
    ) -> Result<CpuBuffer, MemError> {
        self.usable()?;
        let bytes = Self::footprint(len)?;
        let align = (align.bytes() as u64).max(PAGE_SIZE);
        if let Some(iova) = at {
            if iova.get() == 0 {
                return Err(MemError::Invalid);
            }
            if !iova.is_aligned(align) {
                return Err(MemError::Misaligned);
            }
        }
        let i = self
            .slots
            .iter()
            .position(|s| s.owner == Owner::Empty)
            .ok_or(MemError::Exhausted)?;
        // Alignment applies to the addresses, so convert it to region offsets.
        if !self.region.phys.is_aligned(align) || !self.region.virt.is_aligned(align) {
            return Err(MemError::Misaligned);
        }
        // Block mappings need both addresses 2 MiB aligned.
        let large = bytes >= BLOCK_SIZE
            && at.is_none_or(|v| v.is_aligned(BLOCK_SIZE))
            && self.region.phys.is_aligned(BLOCK_SIZE)
            && self.region.virt.is_aligned(BLOCK_SIZE);
        let align = if large { align.max(BLOCK_SIZE) } else { align };
        let offset = self.phys.alloc(bytes, align)?;
        let iova = match at {
            Some(v) => self.iova.alloc_at(v.get(), bytes).map(|()| v.get()),
            None => self
                .iova
                .alloc_guarded(bytes, align, PAGE_SIZE)
                .map_err(|e| match e {
                    MemError::OutOfMemory => MemError::OutOfIova,
                    other => other,
                }),
        };
        let iova = match iova {
            Ok(v) => v,
            Err(e) => {
                self.phys.free(offset)?;
                return Err(e);
            }
        };
        let va = CpuVirt::new(self.region.virt.get() + offset);
        let zero = [0u8; 256];
        let mut done = 0;
        while done < bytes {
            self.mem.write(CpuVirt::new(va.get() + done), &zero);
            done += zero.len() as u64;
        }
        self.mem.clean_invalidate(va, bytes);
        self.mem.barrier(Barrier::MaintenanceDone);
        let phys = PhysAddr::new(self.region.phys.get() + offset);
        if let Err(e) = self
            .tables
            .map(&mut self.mem, Iova::new(iova), phys, bytes, self.attrs)
        {
            self.phys.free(offset)?;
            self.iova.free(iova)?;
            return Err(e);
        }
        let generation = self.slots[i].generation;
        self.slots[i] = Slot {
            owner: Owner::Cpu,
            generation,
            offset,
            bytes,
            iova,
            pending: 0,
            mapped: true,
            window: (0, len),
            stale: false,
        };
        self.peak_bytes = self.peak_bytes.max(self.accounting().live_bytes);
        Ok(CpuBuffer {
            handle: Handle {
                pool: self.id,
                slot: i as u16,
                generation,
            },
            len,
        })
    }

    fn range(&self, i: usize, offset: u64, len: usize) -> Result<CpuVirt, MemError> {
        let end = offset.checked_add(len as u64).ok_or(MemError::Overflow)?;
        let (start, window) = self.slots[i].window;
        if offset < start || end > start + window {
            return Err(MemError::OutOfBounds);
        }
        Ok(CpuVirt::new(self.va(i).get() + offset))
    }

    pub fn write(&mut self, buf: &CpuBuffer, offset: u64, data: &[u8]) -> Result<(), MemError> {
        let i = self.owned(buf.handle, Owner::Cpu)?;
        let va = self.range(i, offset, data.len())?;
        self.mem.write(va, data);
        Ok(())
    }

    pub fn read(&mut self, buf: &CpuBuffer, offset: u64, out: &mut [u8]) -> Result<(), MemError> {
        let i = self.owned(buf.handle, Owner::Cpu)?;
        let va = self.range(i, offset, out.len())?;
        self.mem.read(va, out);
        Ok(())
    }

    /// The window rounded to cache lines. Buffers are page aligned and page
    /// sized, so this never reaches a neighbour. Inside the buffer, the bytes
    /// added by rounding are never dirty: the CPU cannot write outside the
    /// window.
    fn lines(&self, i: usize) -> Result<(CpuVirt, u64), MemError> {
        let (offset, len) = self.slots[i].window;
        let (start, len) = line_span(self.va(i).get() + offset, len, self.mem.line_size())?;
        Ok((CpuVirt::new(start), len))
    }

    /// CPU to device.
    pub fn to_device(
        &mut self,
        buf: CpuBuffer,
        direction: Direction,
    ) -> Result<DeviceBuffer, Refused<CpuBuffer>> {
        let checked = self
            .usable()
            .and_then(|()| self.owned(buf.handle, Owner::Cpu))
            .and_then(|i| Ok((i, self.lines(i)?)));
        let (i, (va, len)) = match checked {
            Ok(v) => v,
            Err(error) => return Err(Refused { error, value: buf }),
        };
        match direction {
            Direction::ToDevice => self.mem.clean(va, len),
            // Also removes dirty lines that could be evicted over device data.
            Direction::FromDevice | Direction::Bidirectional => self.mem.clean_invalidate(va, len),
        }
        self.mem.barrier(Barrier::MaintenanceDone);
        self.slots[i].owner = Owner::Device;
        self.slots[i].stale |= direction != Direction::ToDevice;
        Ok(DeviceBuffer {
            handle: buf.handle,
            len: buf.len,
            iova: Iova::new(self.slots[i].iova),
            direction,
        })
    }

    /// Device to CPU. Refused while any submission using it is unconfirmed.
    pub fn to_cpu(&mut self, buf: DeviceBuffer) -> Result<CpuBuffer, Refused<DeviceBuffer>> {
        let len = buf.len;
        self.hand_back(buf, 0, len)
    }

    /// Like [`Self::to_cpu`], but only `[offset, offset + len)` is maintained
    /// and accessible. The whole buffer still changes owner. Until the next
    /// transfer, `read` and `write` outside the range return `OutOfBounds`,
    /// and the next `to_device` cleans only the range.
    pub fn to_cpu_range(
        &mut self,
        buf: DeviceBuffer,
        offset: u64,
        len: u64,
    ) -> Result<CpuBuffer, Refused<DeviceBuffer>> {
        match offset.checked_add(len) {
            Some(end) if len != 0 && end <= buf.len => self.hand_back(buf, offset, len),
            _ => Err(Refused {
                error: MemError::OutOfBounds,
                value: buf,
            }),
        }
    }

    fn hand_back(
        &mut self,
        buf: DeviceBuffer,
        offset: u64,
        len: u64,
    ) -> Result<CpuBuffer, Refused<DeviceBuffer>> {
        let checked = self.owned(buf.handle, Owner::Device).and_then(|i| {
            if self.slots[i].pending != 0 {
                return Err(MemError::Busy);
            }
            Ok(i)
        });
        let i = match checked {
            Ok(i) => i,
            Err(error) => return Err(Refused { error, value: buf }),
        };
        let previous = self.slots[i].window;
        self.slots[i].window = (offset, len);
        let (va, bytes) = match self.lines(i) {
            Ok(v) => v,
            Err(error) => {
                self.slots[i].window = previous;
                return Err(Refused { error, value: buf });
            }
        };
        if self.slots[i].stale {
            // Drops lines fetched before or during a device write. None is
            // dirty: `to_device` wrote back everything the CPU had written.
            self.mem.invalidate(va, bytes);
            self.mem.barrier(Barrier::MaintenanceDone);
            if (offset, len) == (0, buf.len) {
                self.slots[i].stale = false;
            }
        }
        self.slots[i].owner = Owner::Cpu;
        Ok(CpuBuffer {
            handle: buf.handle,
            len: buf.len,
        })
    }

    /// Records a submission that uses `buffers`. Ring the doorbell after this
    /// returns, not before.
    pub fn submit(&mut self, buffers: &[&DeviceBuffer]) -> Result<FenceId, MemError> {
        self.usable()?;
        if buffers.is_empty() || buffers.len() > MAX_FENCE_REFS {
            return Err(MemError::Invalid);
        }
        let mut refs = [0u16; MAX_FENCE_REFS];
        for (r, b) in refs.iter_mut().zip(buffers) {
            *r = self.owned(b.handle, Owner::Device)? as u16;
        }
        let free = self
            .flights
            .iter()
            .position(Option::is_none)
            .ok_or(MemError::Exhausted)?;
        // Rust 1.100 renames it to `try_update`, which 1.94 does not have.
        #[allow(deprecated)]
        let fence = FENCE_IDS
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| MemError::Exhausted)?;
        for &r in &refs[..buffers.len()] {
            self.slots[usize::from(r)].pending += 1;
        }
        self.flights[free] = Some(Flight {
            fence,
            refs,
            count: buffers.len(),
        });
        self.mem.barrier(Barrier::BeforeDeviceStart);
        Ok(FenceId(fence))
    }

    fn flight(&self, fence: FenceId) -> Result<usize, MemError> {
        self.flights
            .iter()
            .position(|f| f.is_some_and(|f| f.fence == fence.0))
            .ok_or(MemError::InvalidFence)
    }

    /// Waits at most `timeout` ticks. `Ok` releases the submission's hold on
    /// its buffers. `Timeout` releases nothing and the fence stays pending;
    /// wait again, or give up with [`Self::abandon`].
    pub fn wait(
        &mut self,
        fence: FenceId,
        timeout: Timeout,
        clock: &impl TickClock,
    ) -> Result<(), MemError> {
        let index = self.flight(fence)?;
        let start = clock.now_ticks();
        let mut last = start;
        let mut stalled = 0;
        loop {
            match self.dev.poll(fence) {
                FenceStatus::Complete => break,
                FenceStatus::Failed => {
                    self.abandon(fence)?;
                    return Err(MemError::DeviceFailed);
                }
                FenceStatus::Pending => {}
            }
            let now = clock.now_ticks();
            stalled = if now == last { stalled + 1 } else { 0 };
            last = now;
            if now.saturating_sub(start) >= timeout.max_ticks || stalled >= MAX_STALLED_POLLS {
                return Err(MemError::Timeout);
            }
            core::hint::spin_loop();
        }
        self.mem.barrier(Barrier::AfterDeviceDone);
        if let Some(f) = self.flights[index].take() {
            for &r in &f.refs[..f.count] {
                self.slots[usize::from(r)].pending -= 1;
            }
        }
        Ok(())
    }

    /// Gives up on a submission whose completion is unknown (timeout,
    /// cancellation, fault). Its buffers are quarantined and the pool refuses
    /// new work until [`Self::recover`] succeeds.
    pub fn abandon(&mut self, fence: FenceId) -> Result<(), MemError> {
        let index = self.flight(fence)?;
        if let Some(f) = self.flights[index] {
            for &r in &f.refs[..f.count] {
                self.slots[usize::from(r)].owner = Owner::Quarantined;
            }
        }
        // The record stays: a late confirmed completion does not un-quarantine.
        self.fault();
        Ok(())
    }

    /// The device disappeared. Every buffer it owns is quarantined.
    pub fn remove_device(&mut self) {
        self.health = Health::Removed;
        for s in &mut self.slots {
            if s.owner == Owner::Device {
                s.owner = Owner::Quarantined;
            }
        }
    }

    /// Unmaps slot `i`, without the TLB invalidation.
    fn unmap_slot(&mut self, i: usize) -> Result<(), MemError> {
        if self.slots[i].mapped {
            let s = self.slots[i];
            self.tables
                .unmap(&mut self.mem, Iova::new(s.iova), s.bytes)?;
            self.slots[i].mapped = false;
        }
        Ok(())
    }

    /// Returns slot `i`'s memory. Only after a confirmed TLB invalidation.
    fn release_slot(&mut self, i: usize) -> Result<(), MemError> {
        let s = self.slots[i];
        self.phys.free(s.offset)?;
        self.iova.free(s.iova)?;
        // A slot whose generation would wrap is never used again.
        let (generation, owner) = match s.generation.checked_add(1) {
            Some(g) => (g, Owner::Empty),
            None => (s.generation, Owner::Retired),
        };
        self.slots[i] = Slot {
            owner,
            generation,
            ..EMPTY_SLOT
        };
        Ok(())
    }

    /// Unmaps and frees. If the TLB invalidation is not confirmed the memory
    /// is quarantined instead, and `TlbTimeout` is returned.
    pub fn free(&mut self, buf: CpuBuffer) -> Result<(), MemError> {
        let i = self.owned(buf.handle, Owner::Cpu)?;
        self.unmap_slot(i)?;
        if !self.dev.invalidate_tlb(self.control_timeout) {
            self.slots[i].owner = Owner::Quarantined;
            self.fault();
            return Err(MemError::TlbTimeout);
        }
        self.tables.release_retired();
        self.release_slot(i)
    }

    /// Resets the device and, only if that and the TLB invalidation are
    /// confirmed, frees every quarantined or in-flight buffer. Returns how many
    /// were reclaimed; their tokens become stale.
    pub fn recover(&mut self, timeout: Timeout) -> Result<u32, MemError> {
        if !self.dev.stop_and_reset(timeout) {
            self.fault();
            return Err(MemError::ResetFailed);
        }
        // The device is stopped: its in-flight buffers hold uncertain data.
        for s in &mut self.slots {
            if s.pending != 0 {
                s.owner = Owner::Quarantined;
            }
        }
        self.flights = [None; F];
        for i in 0..B {
            if self.slots[i].owner == Owner::Quarantined {
                self.slots[i].pending = 0;
                self.unmap_slot(i)?;
            }
        }
        if !self.dev.invalidate_tlb(timeout) {
            self.fault();
            return Err(MemError::TlbTimeout);
        }
        self.tables.release_retired();
        let mut reclaimed = 0;
        for i in 0..B {
            if self.slots[i].owner == Owner::Quarantined {
                self.release_slot(i)?;
                reclaimed += 1;
            }
        }
        self.health = Health::Ok;
        Ok(reclaimed)
    }

    /// Tears down an empty pool and returns the platform and device objects.
    /// Refused while any buffer or submission is left, or if the reset fails
    /// (which also faults the pool).
    // The pool is returned by value: there is no allocator to box it with.
    #[allow(clippy::result_large_err)]
    pub fn shutdown(mut self) -> Result<(M, D), Refused<Self>> {
        let a = self.accounting();
        let error = if a.buffers != 0 || a.in_flight != 0 {
            Some(MemError::Busy)
        } else if !self.dev.stop_and_reset(self.control_timeout) {
            self.fault();
            Some(MemError::ResetFailed)
        } else {
            None
        };
        match error {
            Some(error) => Err(Refused { error, value: self }),
            None => Ok((self.mem, self.dev)),
        }
    }
}
