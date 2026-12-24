//! SIMULATED device memory. The CPU goes through a write-back cache, the
//! device sees only RAM and translates through its own TLB. Cache maintenance
//! takes effect at the next barrier. No timing and no real hardware behaviour.

#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use device_memory::*;

pub const LINE: u64 = 64;
pub const REGION_VIRT: u64 = 0xffff_0000_4000_0000;
pub const REGION_PHYS: u64 = 0x8_4000_0000;
pub const REGION_LEN: u64 = 4 * 1024 * 1024;
pub const TABLE_VIRT: u64 = 0xffff_0000_5000_0000;
pub const TABLE_PHYS: u64 = 0x8_5000_0000;
pub const TABLES: usize = 16;
pub const IOVA_BASE: u64 = 0x1_0000_0000;
pub const IOVA_LEN: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Clean,
    Invalidate,
    CleanInvalidate,
}

#[derive(Debug, Default)]
pub struct State {
    ram: HashMap<u64, [u8; LINE as usize]>,
    /// line address -> (data, dirty)
    cache: HashMap<u64, ([u8; LINE as usize], bool)>,
    queued: Vec<(Op, u64)>,
    tlb: HashMap<u64, u64>,
    pub fences: HashMap<u32, FenceStatus>,
    pub drop_clean: bool,
    pub drop_invalidate: bool,
    pub drop_barrier: bool,
    pub tlb_fails: bool,
    pub drop_tlb: bool,
    pub reset_fails: bool,
    pub resets: u32,
    pub barriers: Vec<Barrier>,
}

fn to_phys(va: u64) -> u64 {
    if (REGION_VIRT..REGION_VIRT + REGION_LEN).contains(&va) {
        va - REGION_VIRT + REGION_PHYS
    } else {
        assert!(
            (TABLE_VIRT..TABLE_VIRT + TABLES as u64 * PAGE_SIZE).contains(&va),
            "CPU access outside the pool: {va:#x}"
        );
        va - TABLE_VIRT + TABLE_PHYS
    }
}

impl State {
    fn ram_line(&self, line: u64) -> [u8; LINE as usize] {
        self.ram.get(&line).copied().unwrap_or([0; LINE as usize])
    }

    fn cpu_line(&mut self, line: u64) -> &mut ([u8; LINE as usize], bool) {
        let fill = self.ram_line(line);
        self.cache.entry(line).or_insert((fill, false))
    }

    fn queue(&mut self, op: Op, va: u64, len: u64) {
        let dropped = match op {
            Op::Clean => self.drop_clean,
            Op::Invalidate => self.drop_invalidate,
            Op::CleanInvalidate => self.drop_clean || self.drop_invalidate,
        };
        if dropped || len == 0 {
            return;
        }
        let pa = to_phys(va);
        let mut line = pa & !(LINE - 1);
        while line < pa + len {
            self.queued.push((op, line));
            line += LINE;
        }
    }

    fn complete_maintenance(&mut self) {
        for (op, line) in std::mem::take(&mut self.queued) {
            if op != Op::Invalidate {
                if let Some((data, dirty)) = self.cache.get_mut(&line) {
                    if *dirty {
                        self.ram.insert(line, *data);
                        *dirty = false;
                    }
                }
            }
            if op != Op::Clean {
                self.cache.remove(&line);
            }
        }
    }

    /// Adversary: the cache writes back and drops every dirty line.
    pub fn evict_dirty(&mut self) {
        let dirty: Vec<u64> = self
            .cache
            .iter()
            .filter(|(_, v)| v.1)
            .map(|(&k, _)| k)
            .collect();
        for line in dirty {
            let (data, _) = self.cache.remove(&line).unwrap();
            self.ram.insert(line, data);
        }
    }

    /// Adversary: the CPU speculatively fetches a range.
    pub fn speculate(&mut self, va: u64, len: u64) {
        for i in 0..len.div_ceil(LINE) {
            self.cpu_line(to_phys(va) + i * LINE);
        }
    }

    /// Stage-1 walk as the device does it: from RAM, never from the cache.
    fn walk(&self, root: u64, iova: u64) -> Option<u64> {
        let mut table = root;
        for level in 1..=3u32 {
            let shift = 12 + 9 * (3 - level);
            let at = table + ((iova >> shift) & 511) * 8;
            let line = self.ram_line(at & !(LINE - 1));
            let off = (at % LINE) as usize;
            let d = u64::from_le_bytes(line[off..off + 8].try_into().unwrap());
            if d & 1 == 0 {
                return None;
            }
            let addr = d & 0x0000_ffff_ffff_f000;
            if level < 3 && d & 2 != 0 {
                table = addr;
                continue;
            }
            if level == 1 || (level == 3 && d & 2 == 0) {
                return None;
            }
            let size = 1u64 << shift;
            return Some((addr & !(size - 1)) | (iova & (size - 1)));
        }
        None
    }

    fn translate(&mut self, root: u64, iova: u64) -> Option<u64> {
        let page = iova & !(PAGE_SIZE - 1);
        let pa = match self.tlb.get(&page) {
            Some(&pa) => pa,
            None => {
                let pa = self.walk(root, page)?;
                self.tlb.insert(page, pa);
                pa
            }
        };
        Some(pa + (iova - page))
    }
}

/// Handle shared by the pool's two hardware objects and the test.
#[derive(Clone, Debug, Default)]
pub struct Sim(pub Rc<RefCell<State>>);

#[derive(Debug, PartialEq, Eq)]
pub struct Fault;

impl Sim {
    pub fn dma_read(&self, root: PhysAddr, iova: Iova, len: usize) -> Result<Vec<u8>, Fault> {
        let mut s = self.0.borrow_mut();
        (0..len as u64)
            .map(|i| {
                let pa = s.translate(root.get(), iova.get() + i).ok_or(Fault)?;
                Ok(s.ram_line(pa & !(LINE - 1))[(pa % LINE) as usize])
            })
            .collect()
    }

    pub fn dma_write(&self, root: PhysAddr, iova: Iova, data: &[u8]) -> Result<(), Fault> {
        let mut s = self.0.borrow_mut();
        for (i, &b) in data.iter().enumerate() {
            let pa = s
                .translate(root.get(), iova.get() + i as u64)
                .ok_or(Fault)?;
            let line = pa & !(LINE - 1);
            let mut data = s.ram_line(line);
            data[(pa % LINE) as usize] = b;
            s.ram.insert(line, data);
        }
        Ok(())
    }

    pub fn complete(&self, fence: FenceId) {
        self.0
            .borrow_mut()
            .fences
            .insert(fence.0, FenceStatus::Complete);
    }

    pub fn fail(&self, fence: FenceId) {
        self.0
            .borrow_mut()
            .fences
            .insert(fence.0, FenceStatus::Failed);
    }

    pub fn distinct_ram_pages(&self) -> usize {
        let s = self.0.borrow();
        s.ram
            .keys()
            .map(|k| k / PAGE_SIZE)
            .collect::<HashSet<_>>()
            .len()
    }
}

impl PlatformMemory for Sim {
    fn line_size(&self) -> u64 {
        LINE
    }

    fn read(&mut self, va: CpuVirt, out: &mut [u8]) {
        let mut s = self.0.borrow_mut();
        let mut at = to_phys(va.get());
        let mut out = out;
        while !out.is_empty() {
            let off = (at % LINE) as usize;
            let n = out.len().min(LINE as usize - off);
            let (head, tail) = std::mem::take(&mut out).split_at_mut(n);
            head.copy_from_slice(&s.cpu_line(at - off as u64).0[off..off + n]);
            out = tail;
            at += n as u64;
        }
    }

    fn write(&mut self, va: CpuVirt, data: &[u8]) {
        let mut s = self.0.borrow_mut();
        let mut at = to_phys(va.get());
        let mut data = data;
        while !data.is_empty() {
            let off = (at % LINE) as usize;
            let n = data.len().min(LINE as usize - off);
            let line = s.cpu_line(at - off as u64);
            line.0[off..off + n].copy_from_slice(&data[..n]);
            line.1 = true;
            data = &data[n..];
            at += n as u64;
        }
    }

    fn clean(&mut self, va: CpuVirt, len: u64) {
        self.0.borrow_mut().queue(Op::Clean, va.get(), len);
    }

    fn invalidate(&mut self, va: CpuVirt, len: u64) {
        self.0.borrow_mut().queue(Op::Invalidate, va.get(), len);
    }

    fn clean_invalidate(&mut self, va: CpuVirt, len: u64) {
        self.0
            .borrow_mut()
            .queue(Op::CleanInvalidate, va.get(), len);
    }

    fn barrier(&mut self, kind: Barrier) {
        let mut s = self.0.borrow_mut();
        s.barriers.push(kind);
        if !s.drop_barrier {
            s.complete_maintenance();
        }
    }
}

impl DeviceControl for Sim {
    fn poll(&mut self, fence: FenceId) -> FenceStatus {
        *self
            .0
            .borrow()
            .fences
            .get(&fence.0)
            .unwrap_or(&FenceStatus::Pending)
    }

    fn invalidate_tlb(&mut self, _timeout: Timeout) -> bool {
        let mut s = self.0.borrow_mut();
        if s.tlb_fails {
            return false;
        }
        if !s.drop_tlb {
            s.tlb.clear();
        }
        true
    }

    fn stop_and_reset(&mut self, _timeout: Timeout) -> bool {
        let mut s = self.0.borrow_mut();
        if s.reset_fails {
            return false;
        }
        s.resets += 1;
        s.fences.clear();
        true
    }
}

#[derive(Default)]
pub struct Clock(pub Cell<u64>);

impl TickClock for Clock {
    fn now_ticks(&self) -> u64 {
        self.0.set(self.0.get() + 1);
        self.0.get()
    }
}

pub const ATTRS: MapAttrs = MapAttrs {
    attr_index: 1,
    shareability: Shareability::OuterShareable,
    read_only: false,
    unprivileged: true,
    executable: false,
};

pub fn table_area(tables: usize) -> TableArea {
    TableArea {
        virt: CpuVirt::new(TABLE_VIRT),
        phys: PhysAddr::new(TABLE_PHYS),
        tables,
    }
}

pub fn config(exclusions: &[PhysSpan]) -> PoolConfig<'_> {
    PoolConfig {
        region: Region {
            virt: CpuVirt::new(REGION_VIRT),
            phys: PhysAddr::new(REGION_PHYS),
            len: REGION_LEN,
        },
        tables: table_area(TABLES),
        iova_base: Iova::new(IOVA_BASE),
        iova_len: IOVA_LEN,
        attrs: ATTRS,
        exclusions,
        control_timeout: Timeout::ticks(100),
    }
}

pub type TestPool = Pool<Sim, Sim, 8, 4, TABLES>;

pub fn pool(sim: &Sim) -> TestPool {
    Pool::new(config(&[]), sim.clone(), sim.clone()).unwrap()
}

/// Deterministic generator for the property tests.
pub struct Rng(pub u64);

impl Rng {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// Model of what a mapping should translate to, page by page.
pub type Model = BTreeMap<u64, u64>;
