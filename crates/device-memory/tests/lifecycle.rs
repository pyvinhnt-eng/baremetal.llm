//! SIMULATED: the failure cases of brief section 9.

mod sim;

use device_memory::*;
use sim::*;
use telemetry::memory::{MemCategory, MemoryLedger};

fn wait(p: &mut TestPool, f: FenceId) -> Result<(), MemError> {
    p.wait(f, Timeout::ticks(20), &Clock::default())
}

fn device_buf(p: &mut TestPool, len: u64) -> DeviceBuffer {
    let b = p.allocate(len, Alignment::BYTE).unwrap();
    p.to_device(b, Direction::Bidirectional).unwrap()
}

#[test]
fn stale_handles_from_another_pool_are_refused() {
    let sim = Sim::default();
    let mut first = pool(&sim);
    let buf = first.allocate(64, Alignment::BYTE).unwrap();
    drop(first);
    let mut second = pool(&sim);
    let other = second.allocate(64, Alignment::BYTE).unwrap();
    assert_eq!(second.write(&buf, 0, &[1]), Err(MemError::StaleHandle));
    let refused = second.to_device(buf, Direction::ToDevice).unwrap_err();
    assert_eq!(refused.error, MemError::StaleHandle);
    assert_eq!(second.free(refused.value), Err(MemError::StaleHandle));
    assert_eq!(second.accounting().buffers, 1);
    second.free(other).unwrap();
}

#[test]
fn double_free_at_the_allocator_is_refused() {
    let mut r = RangeAllocator::<4>::new(0, 1024).unwrap();
    let a = r.alloc(64, 64).unwrap();
    assert_eq!(r.free(a), Ok(64));
    assert_eq!(r.free(a), Err(MemError::StaleHandle));
    assert_eq!(r.free(32), Err(MemError::StaleHandle));
}

#[test]
fn bad_alignment_and_ranges() {
    assert!(Alignment::new(3).is_none());
    assert_eq!(line_span(100, 1, 48), Err(MemError::Misaligned));
    assert_eq!(line_span(100, 1, 64), Ok((64, 64)));
    assert_eq!(line_span(u64::MAX - 3, 8, 64), Err(MemError::Overflow));
    assert_eq!(line_span(u64::MAX - 3, 1, 64), Err(MemError::Overflow));
    assert_eq!(TestPool::footprint(u64::MAX), Err(MemError::Overflow));
    assert_eq!(TestPool::footprint(0), Err(MemError::Invalid));

    let sim = Sim::default();
    let mut c = config(&[]);
    c.region.phys = PhysAddr::new(REGION_PHYS + 8);
    let r: Result<TestPool, _> = Pool::new(c, sim.clone(), sim.clone());
    assert_eq!(r.err(), Some(MemError::Misaligned));
    let mut c = config(&[]);
    c.iova_base = Iova::new(0);
    let r: Result<TestPool, _> = Pool::new(c, sim.clone(), sim.clone());
    assert_eq!(r.err(), Some(MemError::Invalid));
    let mut c = config(&[]);
    c.iova_base = Iova::new(1 << 39);
    let r: Result<TestPool, _> = Pool::new(c, sim.clone(), sim.clone());
    assert_eq!(r.err(), Some(MemError::OutOfBounds));

    let mut p = pool(&sim);
    let buf = p.allocate(10, Alignment::new(1 << 16).unwrap()).unwrap();
    assert_eq!(p.write(&buf, 8, &[0; 3]), Err(MemError::OutOfBounds));
    assert_eq!(p.write(&buf, u64::MAX, &[0]), Err(MemError::Overflow));
    let dev = p.to_device(buf, Direction::ToDevice).unwrap();
    assert_eq!(dev.iova().get() % (1 << 16), 0);
}

#[test]
fn overlapping_and_excluded_regions_are_refused() {
    let sim = Sim::default();
    for base in [REGION_PHYS + REGION_LEN - 1, TABLE_PHYS, REGION_PHYS] {
        let ex = [PhysSpan {
            base: PhysAddr::new(base),
            len: 1,
        }];
        let r: Result<TestPool, _> = Pool::new(config(&ex), sim.clone(), sim.clone());
        assert_eq!(r.err(), Some(MemError::Overlap), "{base:#x}");
    }
    // Adjacent is fine.
    let ex = [PhysSpan {
        base: PhysAddr::new(REGION_PHYS + REGION_LEN),
        len: 4096,
    }];
    assert!(TestPool::new(config(&ex), sim.clone(), sim.clone()).is_ok());
    let mut c = config(&[]);
    c.tables.phys = c.region.phys;
    let r: Result<TestPool, _> = Pool::new(c, sim.clone(), sim.clone());
    assert_eq!(r.err(), Some(MemError::Overlap));
}

#[test]
fn mapping_failures_leave_nothing_behind() {
    let sim = Sim::default();
    // Root only: no table left for levels 2 and 3.
    let mut c = config(&[]);
    c.tables = table_area(1);
    let mut p: TestPool = Pool::new(c, sim.clone(), sim.clone()).unwrap();
    assert_eq!(
        p.allocate(64, Alignment::BYTE).err(),
        Some(MemError::Exhausted)
    );
    assert_eq!(p.accounting().live_bytes, 0);

    let mut c = config(&[]);
    c.iova_len = 2 * PAGE_SIZE;
    let mut p: TestPool = Pool::new(c, sim.clone(), sim.clone()).unwrap();
    assert_eq!(
        p.allocate(2 * PAGE_SIZE, Alignment::BYTE).err(),
        Some(MemError::OutOfIova)
    );
    assert_eq!(
        p.allocate(REGION_LEN + 1, Alignment::BYTE).err(),
        Some(MemError::OutOfMemory)
    );
    // The failed attempts returned their ranges.
    let a = p.allocate(PAGE_SIZE, Alignment::BYTE).unwrap();
    p.free(a).unwrap();
}

#[test]
fn partial_mappings_are_all_or_nothing() {
    let mut sim = Sim::default();
    let mut t = PageTables::<TABLES>::new(table_area(TABLES), &mut sim).unwrap();
    let pa = PhysAddr::new(REGION_PHYS);
    t.map(
        &mut sim,
        Iova::new(IOVA_BASE + 2 * PAGE_SIZE),
        pa,
        PAGE_SIZE,
        ATTRS,
    )
    .unwrap();
    // Overlaps at its third page: the first two must not appear.
    let start = Iova::new(IOVA_BASE);
    assert_eq!(
        t.map(&mut sim, start, pa, 4 * PAGE_SIZE, ATTRS),
        Err(MemError::AlreadyMapped)
    );
    assert_eq!(t.translate(&mut sim, start), None);
    // Unmapping a range with a hole changes nothing.
    assert_eq!(
        t.unmap(
            &mut sim,
            Iova::new(IOVA_BASE + 2 * PAGE_SIZE),
            2 * PAGE_SIZE
        ),
        Err(MemError::NotMapped)
    );
    assert!(t
        .translate(&mut sim, Iova::new(IOVA_BASE + 2 * PAGE_SIZE))
        .is_some());
    // A block cannot be partly unmapped or partly covered.
    let big = Iova::new(IOVA_BASE + 4 * BLOCK_SIZE);
    t.map(&mut sim, big, pa, BLOCK_SIZE, ATTRS).unwrap();
    assert_eq!(t.unmap(&mut sim, big, PAGE_SIZE), Err(MemError::Misaligned));
    assert_eq!(
        t.map(&mut sim, big, pa, PAGE_SIZE, ATTRS),
        Err(MemError::AlreadyMapped)
    );
}

#[test]
fn descriptor_bits() {
    let mut sim = Sim::default();
    let mut t = PageTables::<TABLES>::new(table_area(TABLES), &mut sim).unwrap();
    let attrs = MapAttrs {
        read_only: true,
        ..ATTRS
    };
    let iova = Iova::new(IOVA_BASE);
    t.map(&mut sim, iova, PhysAddr::new(REGION_PHYS), PAGE_SIZE, attrs)
        .unwrap();
    // Root entry 4 (IOVA 4 GiB) -> table 1 -> table 2 -> page.
    let mut read = |table: u64, entry: u64| {
        let mut b = [0; 8];
        sim.read(
            CpuVirt::new(TABLE_VIRT + table * PAGE_SIZE + entry * 8),
            &mut b,
        );
        u64::from_le_bytes(b)
    };
    assert_eq!(read(0, 4), (TABLE_PHYS + PAGE_SIZE) | 3);
    assert_eq!(read(1, 0), (TABLE_PHYS + 2 * PAGE_SIZE) | 3);
    let flags = 3 | (1 << 2) | (1 << 6) | (1 << 7) | (2 << 8) | (1 << 10) | (1 << 11);
    assert_eq!(read(2, 0), REGION_PHYS | flags | (3 << 53));
}

#[test]
fn executable_pages_carry_no_execute_never_bit() {
    let mut sim = Sim::default();
    let mut t = PageTables::<TABLES>::new(table_area(TABLES), &mut sim).unwrap();
    // GMU firmware memory: privileged, writable, executable, slot 0.
    let attrs = MapAttrs {
        attr_index: 0,
        unprivileged: false,
        executable: true,
        ..ATTRS
    };
    let iova = Iova::new(0x4000);
    t.map(&mut sim, iova, PhysAddr::new(REGION_PHYS), PAGE_SIZE, attrs)
        .unwrap();
    let mut b = [0; 8];
    sim.read(CpuVirt::new(TABLE_VIRT + 2 * PAGE_SIZE + 4 * 8), &mut b);
    assert_eq!(u64::from_le_bytes(b), REGION_PHYS | 0xe03);
}

#[test]
fn timeout_with_dma_active_releases_nothing() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    let dev = device_buf(&mut p, REGION_LEN);
    let fence = p.submit(&[&dev]).unwrap();
    assert_eq!(wait(&mut p, fence), Err(MemError::Timeout));
    let refused = p.to_cpu(dev).unwrap_err();
    assert_eq!(refused.error, MemError::Busy);
    let dev = refused.value;
    // The device is still writing, and nobody else can get that memory.
    sim.dma_write(p.table_root(), dev.iova(), &[1; 64]).unwrap();
    assert_eq!(
        p.allocate(PAGE_SIZE, Alignment::BYTE).err(),
        Some(MemError::OutOfMemory)
    );
    // A late completion still releases it normally.
    sim.complete(fence);
    wait(&mut p, fence).unwrap();
    assert_eq!(wait(&mut p, fence), Err(MemError::InvalidFence));
    let buf = p.to_cpu(dev).unwrap();
    p.free(buf).unwrap();
}

#[test]
fn a_stopped_clock_cannot_make_wait_unbounded() {
    struct Stopped;
    impl TickClock for Stopped {
        fn now_ticks(&self) -> u64 {
            0
        }
    }
    let sim = Sim::default();
    let mut p = pool(&sim);
    let dev = device_buf(&mut p, 64);
    let fence = p.submit(&[&dev]).unwrap();
    assert_eq!(
        p.wait(fence, Timeout::ticks(u64::MAX), &Stopped),
        Err(MemError::Timeout)
    );
}

#[test]
fn cancellation_with_confirmed_completion_keeps_the_pool_healthy() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    // Cancelled before submission.
    let dev = device_buf(&mut p, 64);
    let buf = p.to_cpu(dev).unwrap();
    p.free(buf).unwrap();
    // Cancelled after submission: the caller still has to see it finish.
    let dev = device_buf(&mut p, 64);
    let fence = p.submit(&[&dev]).unwrap();
    sim.complete(fence);
    wait(&mut p, fence).unwrap();
    let buf = p.to_cpu(dev).unwrap();
    p.free(buf).unwrap();
    assert_eq!(p.accounting().quarantined_bytes, 0);
}

#[test]
fn abandoned_and_failed_work_is_quarantined_until_a_confirmed_reset() {
    for failed in [false, true] {
        let sim = Sim::default();
        let mut p = pool(&sim);
        let idle = device_buf(&mut p, 64);
        let dev = device_buf(&mut p, PAGE_SIZE);
        let cpu = p.allocate(64, Alignment::BYTE).unwrap();
        let fence = p.submit(&[&dev]).unwrap();
        if failed {
            sim.fail(fence);
            assert_eq!(wait(&mut p, fence), Err(MemError::DeviceFailed));
        } else {
            p.abandon(fence).unwrap();
        }
        let a = p.accounting();
        assert_eq!((a.quarantined_buffers, a.quarantined_bytes), (1, PAGE_SIZE));
        assert_eq!(a.live_bytes, 3 * PAGE_SIZE);
        let refused = p.to_cpu(dev).unwrap_err();
        assert_eq!(refused.error, MemError::Quarantined);
        let dev = refused.value;
        assert_eq!(
            p.allocate(64, Alignment::BYTE).err(),
            Some(MemError::Faulted)
        );
        assert_eq!(p.submit(&[&idle]), Err(MemError::Faulted));
        // Unrelated CPU buffers can still be freed.
        p.free(cpu).unwrap();

        sim.0.borrow_mut().reset_fails = true;
        assert_eq!(p.recover(Timeout::ticks(1)), Err(MemError::ResetFailed));
        sim.0.borrow_mut().reset_fails = false;
        sim.0.borrow_mut().tlb_fails = true;
        assert_eq!(p.recover(Timeout::ticks(1)), Err(MemError::TlbTimeout));
        assert_eq!(p.accounting().quarantined_bytes, PAGE_SIZE);
        sim.0.borrow_mut().tlb_fails = false;

        assert_eq!(p.recover(Timeout::ticks(1)), Ok(1));
        assert_eq!(p.accounting().quarantined_bytes, 0);
        assert_eq!(p.to_cpu(dev).unwrap_err().error, MemError::StaleHandle);
        let buf = p.to_cpu(idle).unwrap();
        p.free(buf).unwrap();
        let again = p.allocate(64, Alignment::BYTE).unwrap();
        p.free(again).unwrap();
        assert_eq!(p.accounting().live_bytes, 0);
    }
}

#[test]
fn unconfirmed_tlb_invalidation_quarantines_the_memory() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    let buf = p.allocate(REGION_LEN, Alignment::BYTE).unwrap();
    sim.0.borrow_mut().tlb_fails = true;
    assert_eq!(p.free(buf), Err(MemError::TlbTimeout));
    assert_eq!(p.accounting().quarantined_bytes, REGION_LEN);
    sim.0.borrow_mut().tlb_fails = false;
    assert_eq!(p.recover(Timeout::ticks(1)), Ok(1));
    let buf = p.allocate(REGION_LEN, Alignment::BYTE).unwrap();
    p.free(buf).unwrap();
}

#[test]
fn device_removal() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    let dev = device_buf(&mut p, 64);
    let cpu = p.allocate(64, Alignment::BYTE).unwrap();
    let fence = p.submit(&[&dev]).unwrap();
    p.remove_device();
    assert_eq!(p.to_cpu(dev).unwrap_err().error, MemError::Quarantined);
    assert_eq!(wait(&mut p, fence), Err(MemError::Timeout));
    assert_eq!(
        p.to_device(cpu, Direction::ToDevice).unwrap_err().error,
        MemError::DeviceRemoved
    );
    sim.0.borrow_mut().reset_fails = true;
    let refused = p.shutdown().map(drop).unwrap_err();
    assert_eq!(refused.error, MemError::Busy);
    let mut p = refused.value;
    assert_eq!(p.recover(Timeout::ticks(1)), Err(MemError::ResetFailed));
    assert_eq!(p.accounting().buffers, 2);
    // Back again and provably stopped: the device-owned buffer is reclaimed.
    sim.0.borrow_mut().reset_fails = false;
    assert_eq!(p.recover(Timeout::ticks(1)), Ok(1));
    assert_eq!(p.accounting().buffers, 1);
}

#[test]
fn fences_are_not_reused_by_a_later_pool() {
    let sim = Sim::default();
    let mut first = pool(&sim);
    let dev = device_buf(&mut first, 64);
    let old = first.submit(&[&dev]).unwrap();
    drop(first);
    let mut second = pool(&sim);
    let dev = device_buf(&mut second, 64);
    let new = second.submit(&[&dev]).unwrap();
    assert_ne!(old, new);
    assert_eq!(wait(&mut second, old), Err(MemError::InvalidFence));
}

#[test]
fn a_new_pool_needs_a_confirmed_reset() {
    let sim = Sim::default();
    sim.0.borrow_mut().reset_fails = true;
    let r: Result<TestPool, _> = Pool::new(config(&[]), sim.clone(), sim.clone());
    assert_eq!(r.err(), Some(MemError::ResetFailed));
    assert_eq!(sim.distinct_ram_pages(), 0, "tables touched before reset");
}

#[test]
fn repeated_setup_and_teardown_leaks_nothing() {
    let sim = Sim::default();
    for round in 0..50u64 {
        let mut p = pool(&sim);
        // The whole region and every slot must be available again.
        let all = p.allocate(REGION_LEN, Alignment::BYTE).unwrap();
        p.free(all).unwrap();
        for _ in 0..3 {
            let bufs: Vec<_> = (0..8)
                .map(|i| p.allocate(1 + (round + i) * 911, Alignment::BYTE).unwrap())
                .collect();
            assert_eq!(
                p.allocate(1, Alignment::BYTE).err(),
                Some(MemError::Exhausted)
            );
            for b in bufs {
                p.free(b).unwrap();
            }
        }
        assert_eq!(p.accounting().live_bytes, 0);
        assert_eq!(p.accounting().buffers, 0);
        assert!(p.shutdown().is_ok());
    }
}

#[test]
fn accounting_fits_the_shared_ledger() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    let mut ledger = MemoryLedger::new();
    ledger.budget = Some(2 * PAGE_SIZE);
    let bytes = TestPool::footprint(5000).unwrap();
    assert!(ledger.admit(bytes));
    ledger.add(MemCategory::BackendBuffers, bytes);
    let buf = p.allocate(5000, Alignment::BYTE).unwrap();
    assert_eq!(p.accounting().live_bytes, ledger.live());
    assert!(!ledger.admit(TestPool::footprint(1).unwrap()));
    p.free(buf).unwrap();
    ledger.sub(MemCategory::BackendBuffers, bytes);
    assert_eq!(p.accounting().live_bytes, ledger.live());
    assert_eq!(p.accounting().peak_bytes, bytes);
}

#[test]
fn large_buffers_use_blocks_and_stay_readable() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    let len = BLOCK_SIZE + 3 * PAGE_SIZE;
    let buf = p.allocate(len, Alignment::BYTE).unwrap();
    p.write(&buf, len - 4, b"tail").unwrap();
    let dev = p.to_device(buf, Direction::ToDevice).unwrap();
    assert_eq!(dev.iova().get() % BLOCK_SIZE, 0);
    let at = Iova::new(dev.iova().get() + len - 4);
    assert_eq!(sim.dma_read(p.table_root(), at, 4).unwrap(), b"tail");
    // The guard page after the buffer faults.
    let past = Iova::new(dev.iova().get() + len);
    assert_eq!(sim.dma_read(p.table_root(), past, 1), Err(Fault));
}

#[test]
fn an_unconfirmed_recover_faults_a_healthy_pool() {
    for tlb in [false, true] {
        let sim = Sim::default();
        let mut p = pool(&sim);
        let dev = device_buf(&mut p, 64);
        sim.0.borrow_mut().reset_fails = !tlb;
        sim.0.borrow_mut().tlb_fails = tlb;
        let want = if tlb {
            MemError::TlbTimeout
        } else {
            MemError::ResetFailed
        };
        assert_eq!(p.recover(Timeout::ticks(1)), Err(want));
        // The device state is unknown: no new work.
        assert_eq!(p.submit(&[&dev]), Err(MemError::Faulted), "tlb {tlb}");
        assert_eq!(
            p.allocate(64, Alignment::BYTE).err(),
            Some(MemError::Faulted)
        );
        sim.0.borrow_mut().reset_fails = false;
        sim.0.borrow_mut().tlb_fails = false;
        assert_eq!(p.recover(Timeout::ticks(1)), Ok(0));
        p.submit(&[&dev]).unwrap();
    }
}

#[test]
fn a_shutdown_with_an_unconfirmed_reset_faults_the_pool() {
    let sim = Sim::default();
    let p = pool(&sim);
    sim.0.borrow_mut().reset_fails = true;
    let refused = p.shutdown().map(drop).unwrap_err();
    assert_eq!(refused.error, MemError::ResetFailed);
    let mut p = refused.value;
    assert_eq!(
        p.allocate(64, Alignment::BYTE).err(),
        Some(MemError::Faulted)
    );
}

#[test]
fn a_failed_recover_never_downgrades_a_removed_device() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    p.remove_device();
    sim.0.borrow_mut().reset_fails = true;
    assert_eq!(p.recover(Timeout::ticks(1)), Err(MemError::ResetFailed));
    assert_eq!(
        p.allocate(64, Alignment::BYTE).err(),
        Some(MemError::DeviceRemoved)
    );
}

fn at(p: &mut TestPool, iova: u64, len: u64) -> Result<CpuBuffer, MemError> {
    p.allocate_at(Iova::new(iova), len, Alignment::BYTE)
}

#[test]
fn fixed_addresses_like_the_gmu_layout() {
    // The a650 GMU space: everything below 0x8000_0000, page 0 unused.
    let sim = Sim::default();
    let mut c = config(&[]);
    c.iova_base = Iova::new(PAGE_SIZE);
    c.iova_len = 0x8000_0000 - PAGE_SIZE;
    let mut p: TestPool = Pool::new(c, sim.clone(), sim.clone()).unwrap();
    // The real icache is 16 MiB less 16 KiB; the simulated region is smaller.
    let icache = at(&mut p, 0x4000, BLOCK_SIZE).unwrap();
    let dummy = at(&mut p, 0x6000_0000, PAGE_SIZE).unwrap();
    // Directly after the dummy page: allowed, with no guard between them.
    let next = at(&mut p, 0x6000_1000, PAGE_SIZE).unwrap();
    let last = at(&mut p, 0x8000_0000 - PAGE_SIZE, PAGE_SIZE).unwrap();
    for (buf, iova) in [(icache, 0x4000), (dummy, 0x6000_0000)] {
        let dev = p.to_device(buf, Direction::ToDevice).unwrap();
        assert_eq!(dev.iova(), Iova::new(iova));
        sim.dma_read(p.table_root(), dev.iova(), 1).unwrap();
    }
    let below = Iova::new(0x3000);
    assert_eq!(sim.dma_read(p.table_root(), below, 1), Err(Fault));
    p.free(next).unwrap();
    p.free(last).unwrap();
}

#[test]
fn fixed_address_checks() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    assert_eq!(at(&mut p, 0, 64).err(), Some(MemError::Invalid));
    assert_eq!(
        at(&mut p, IOVA_BASE + 8, 64).err(),
        Some(MemError::Misaligned)
    );
    let align = Alignment::new(1 << 16).unwrap();
    assert_eq!(
        p.allocate_at(Iova::new(IOVA_BASE + PAGE_SIZE), 64, align)
            .err(),
        Some(MemError::Misaligned)
    );
    let end = IOVA_BASE + IOVA_LEN;
    for (iova, len) in [
        (IOVA_BASE - PAGE_SIZE, PAGE_SIZE),
        (end - PAGE_SIZE, 2 * PAGE_SIZE),
        (end, 1),
        (u64::MAX - 4095, 1),
    ] {
        let got = at(&mut p, iova, len).err();
        assert!(
            matches!(got, Some(MemError::OutOfBounds | MemError::Overflow)),
            "{iova:#x}: {got:?}"
        );
    }
    let auto = p.allocate(PAGE_SIZE, Alignment::BYTE).unwrap();
    // Neither the automatic buffer nor its guard pages can be taken.
    let guard_after = IOVA_BASE + PAGE_SIZE;
    for iova in [IOVA_BASE, guard_after] {
        assert_eq!(at(&mut p, iova, PAGE_SIZE).err(), Some(MemError::Overlap));
    }
    let fixed = at(&mut p, IOVA_BASE + 3 * PAGE_SIZE, PAGE_SIZE).unwrap();
    assert_eq!(
        at(&mut p, IOVA_BASE + 2 * PAGE_SIZE, 2 * PAGE_SIZE).err(),
        Some(MemError::Overlap)
    );
    // All or nothing: every refused request returned its physical pages.
    assert_eq!(p.accounting().live_bytes, 2 * PAGE_SIZE);
    // The next automatic buffer goes past the fixed one and its neighbours.
    let second = p.allocate(PAGE_SIZE, Alignment::BYTE).unwrap();
    let second = p.to_device(second, Direction::ToDevice).unwrap();
    assert_eq!(second.iova().get(), IOVA_BASE + 5 * PAGE_SIZE);
    p.free(auto).unwrap();
    p.free(fixed).unwrap();
}

#[test]
fn a_fixed_mapping_that_runs_out_of_tables_keeps_nothing() {
    let sim = Sim::default();
    let mut c = config(&[]);
    c.tables = table_area(3);
    let mut p: TestPool = Pool::new(c, sim.clone(), sim.clone()).unwrap();
    // Needs a second level-3 table.
    let iova = IOVA_BASE + BLOCK_SIZE - PAGE_SIZE;
    assert_eq!(
        at(&mut p, iova, 2 * PAGE_SIZE).err(),
        Some(MemError::Exhausted)
    );
    assert_eq!(p.accounting().live_bytes, 0);
    let ok = at(&mut p, IOVA_BASE, PAGE_SIZE).unwrap();
    p.free(ok).unwrap();
}
