//! HOST TESTED: seeded random operations against a simple model.

mod sim;

use device_memory::*;
use sim::*;

/// `(start, len, guard)` of every live range, checked by brute force.
fn fits(live: &[(u64, u64, u64)], start: u64, size: u64, guard: u64) -> bool {
    live.iter().all(|&(s, l, g)| {
        let gap = g.max(guard);
        start + size + gap <= s || s + l + gap <= start
    })
}

#[test]
fn range_allocator_matches_model() {
    for seed in 1..=300u64 {
        let mut rng = Rng(seed);
        let (base, len) = (rng.below(1 << 12), 1 + rng.below(1 << 12));
        let end = base + len;
        let mut r = RangeAllocator::<16>::new(base, len).unwrap();
        let mut live: Vec<(u64, u64, u64)> = Vec::new();
        for step in 0..200 {
            if rng.below(3) == 0 && !live.is_empty() {
                let (s, l, _) = live.swap_remove(rng.below(live.len() as u64) as usize);
                assert_eq!(r.free(s), Ok(l));
                assert_eq!(r.free(s), Err(MemError::StaleHandle));
                continue;
            }
            let size = 1 + rng.below(len / 4 + 1);
            if rng.below(3) == 0 {
                let start = base.saturating_sub(8) + rng.below(len + 16);
                let want = if start < base || start + size > end {
                    Err(MemError::OutOfBounds)
                } else if !fits(&live, start, size, 0) {
                    Err(MemError::Overlap)
                } else if live.len() == 16 {
                    Err(MemError::Exhausted)
                } else {
                    Ok(())
                };
                assert_eq!(r.alloc_at(start, size), want, "seed {seed} step {step}");
                if want.is_ok() {
                    live.push((start, size, 0));
                }
            } else {
                let align = 1 << rng.below(8);
                let guard = rng.below(2) * (1 + rng.below(32));
                // The lowest aligned start that the model accepts.
                let want = (base.next_multiple_of(align)..end)
                    .step_by(align as usize)
                    .find(|&s| s + size + guard <= end && fits(&live, s, size, guard));
                match r.alloc_guarded(size, align, guard) {
                    Ok(start) => {
                        assert_eq!(Some(start), want, "seed {seed} step {step}");
                        live.push((start, size, guard));
                    }
                    Err(MemError::Exhausted) => assert_eq!(live.len(), 16),
                    Err(MemError::OutOfMemory) => {
                        assert_eq!(want, None, "seed {seed} step {step}")
                    }
                    Err(e) => panic!("{e:?}"),
                }
            }
            assert_eq!(r.used_bytes(), live.iter().map(|x| x.1).sum::<u64>());
        }
    }
}

/// Mixed `allocate` and `allocate_at` through the pool, against a page model.
#[test]
fn pool_placement_matches_model() {
    const WINDOW: u64 = 64;
    let base = IOVA_BASE / PAGE_SIZE;
    for seed in 1..=80u64 {
        let mut rng = Rng(seed);
        let sim = Sim::default();
        let mut c = config(&[]);
        c.iova_len = WINDOW * PAGE_SIZE;
        let mut p: TestPool = Pool::new(c, sim.clone(), sim.clone()).unwrap();
        // (buffer, first page, pages, guard pages)
        let mut live: Vec<(CpuBuffer, u64, u64, u64)> = Vec::new();
        for step in 0..150 {
            if rng.below(3) == 0 && !live.is_empty() {
                let (b, ..) = live.swap_remove(rng.below(live.len() as u64) as usize);
                p.free(b).unwrap();
                continue;
            }
            let pages = 1 + rng.below(8);
            let ranges: Vec<_> = live.iter().map(|x| (x.1, x.2, x.3)).collect();
            let fixed = rng.below(2) == 0;
            let (got, start, guard) = if fixed {
                let start = base - 2 + rng.below(WINDOW + 4);
                let got = p.allocate_at(
                    Iova::new(start * PAGE_SIZE),
                    pages * PAGE_SIZE,
                    Alignment::BYTE,
                );
                let want = if ranges.len() == 8 {
                    Some(MemError::Exhausted)
                } else if start < base || start + pages > base + WINDOW {
                    Some(MemError::OutOfBounds)
                } else if !fits(&ranges, start, pages, 0) {
                    Some(MemError::Overlap)
                } else {
                    None
                };
                assert_eq!(got.as_ref().err().copied(), want, "seed {seed} step {step}");
                (got, start, 0)
            } else {
                let want = (base..base + WINDOW)
                    .find(|&s| s + pages < base + WINDOW && fits(&ranges, s, pages, 1));
                let got = p.allocate(pages * PAGE_SIZE, Alignment::BYTE);
                let err = if ranges.len() == 8 {
                    Some(MemError::Exhausted)
                } else if want.is_none() {
                    Some(MemError::OutOfIova)
                } else {
                    None
                };
                assert_eq!(got.as_ref().err().copied(), err, "seed {seed} step {step}");
                (got, want.unwrap_or(0), 1)
            };
            if let Ok(buf) = got {
                // The device address is where the model put it.
                let dev = p.to_device(buf, Direction::ToDevice).unwrap();
                assert_eq!(
                    dev.iova().get(),
                    start * PAGE_SIZE,
                    "seed {seed} step {step}"
                );
                live.push((p.to_cpu(dev).unwrap(), start, pages, guard));
            }
            let bytes: u64 = live.iter().map(|x| x.2 * PAGE_SIZE).sum();
            assert_eq!(
                p.accounting().live_bytes,
                bytes,
                "a failure retained memory"
            );
        }
        for (b, ..) in live {
            p.free(b).unwrap();
        }
        assert!(p.shutdown().is_ok());
    }
}

#[test]
fn page_tables_match_model() {
    const PAGES_PER_BLOCK: u64 = BLOCK_SIZE / PAGE_SIZE;
    for seed in 1..=60u64 {
        let mut rng = Rng(seed);
        let mut sim = Sim::default();
        let mut t = PageTables::<TABLES>::new(table_area(TABLES), &mut sim).unwrap();
        let mut model = Model::new();
        let mut live: Vec<(u64, u64)> = Vec::new();
        // Straddles a level-1 boundary.
        let base = (2u64 << 30) - 8 * BLOCK_SIZE;
        for step in 0..150 {
            if rng.below(3) == 0 && !live.is_empty() {
                let (iova, len) = live.swap_remove(rng.below(live.len() as u64) as usize);
                t.unmap(&mut sim, Iova::new(iova), len).unwrap();
                t.release_retired();
                for page in 0..len / PAGE_SIZE {
                    model.remove(&(iova + page * PAGE_SIZE));
                }
            } else {
                let block = rng.below(4) == 0;
                let unit = if block { PAGES_PER_BLOCK } else { 1 };
                let iova = base + rng.below(16 * PAGES_PER_BLOCK / unit) * unit * PAGE_SIZE;
                // Physical ranges stay inside the two-block simulated region.
                let (pages, pa_page) = if block {
                    let blocks = 1 + rng.below(2);
                    (blocks * unit, rng.below(3 - blocks) * unit)
                } else {
                    (1 + rng.below(40), rng.below(64))
                };
                let pa = REGION_PHYS + pa_page * PAGE_SIZE;
                let len = pages * PAGE_SIZE;
                let free_before = t.free_tables();
                let clash = (0..pages).any(|p| model.contains_key(&(iova + p * PAGE_SIZE)));
                match t.map(&mut sim, Iova::new(iova), PhysAddr::new(pa), len, ATTRS) {
                    Ok(()) => {
                        assert!(!clash, "seed {seed} step {step}");
                        live.push((iova, len));
                        for p in 0..pages {
                            model.insert(iova + p * PAGE_SIZE, pa + p * PAGE_SIZE);
                        }
                    }
                    Err(e) => {
                        assert!(
                            matches!(e, MemError::AlreadyMapped | MemError::Exhausted),
                            "{e:?}"
                        );
                        assert_eq!(e == MemError::AlreadyMapped, clash, "seed {seed}");
                        assert_eq!(t.free_tables(), free_before);
                    }
                }
            }
            for _ in 0..8 {
                let page = base + rng.below(17 * PAGES_PER_BLOCK) * PAGE_SIZE;
                let got = t.translate(&mut sim, Iova::new(page)).map(PhysAddr::get);
                assert_eq!(got, model.get(&page).copied(), "seed {seed} step {step}");
            }
        }
        // The device's view (cleaned RAM) agrees for every mapped page.
        sim.invalidate_tlb(Timeout::ZERO);
        for (&iova, &pa) in &model {
            sim.dma_write(t.root(), Iova::new(iova), &[0x5a]).unwrap();
            sim.invalidate(CpuVirt::new(REGION_VIRT + (pa - REGION_PHYS)), 1);
            sim.barrier(Barrier::MaintenanceDone);
            let mut b = [0];
            sim.read(CpuVirt::new(REGION_VIRT + (pa - REGION_PHYS)), &mut b);
            assert_eq!(b, [0x5a]);
        }
        for (iova, len) in live {
            t.unmap(&mut sim, Iova::new(iova), len).unwrap();
        }
        t.release_retired();
        assert_eq!(t.free_tables(), TABLES - 1, "seed {seed}");
    }
}
