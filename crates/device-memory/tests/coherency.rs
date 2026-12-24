//! SIMULATED: the maintenance in each ownership transfer is necessary.

mod sim;

use device_memory::*;
use sim::*;

const N: usize = 4096;

fn fill(seed: u8) -> Vec<u8> {
    (0..N).map(|i| (i as u8).wrapping_add(seed)).collect()
}

/// CPU writes, device reads it. Returns what the device saw.
fn outbound(sim: &Sim, pool: &mut TestPool) -> Vec<u8> {
    let buf = pool.allocate(N as u64, Alignment::BYTE).unwrap();
    pool.write(&buf, 0, &fill(1)).unwrap();
    let dev = pool.to_device(buf, Direction::ToDevice).unwrap();
    let fence = pool.submit(&[&dev]).unwrap();
    let seen = sim.dma_read(pool.table_root(), dev.iova(), N);
    sim.complete(fence);
    pool.wait(fence, Timeout::ticks(10), &Clock::default())
        .unwrap();
    seen.unwrap_or_default()
}

/// Device writes, CPU reads it, with an adversarial cache. Returns what the
/// CPU saw.
fn inbound(sim: &Sim, pool: &mut TestPool, direction: Direction) -> Vec<u8> {
    let buf = pool.allocate(N as u64, Alignment::BYTE).unwrap();
    pool.write(&buf, 0, &fill(7)).unwrap();
    let dev = pool.to_device(buf, direction).unwrap();
    let fence = pool.submit(&[&dev]).unwrap();
    let va = REGION_VIRT;
    sim.0.borrow_mut().speculate(va, N as u64);
    sim.dma_write(pool.table_root(), dev.iova(), &fill(9))
        .unwrap();
    sim.0.borrow_mut().evict_dirty();
    sim.complete(fence);
    pool.wait(fence, Timeout::ticks(10), &Clock::default())
        .unwrap();
    let buf = pool.to_cpu(dev).unwrap();
    let mut out = vec![0; N];
    pool.read(&buf, 0, &mut out).unwrap();
    out
}

#[test]
fn correct_protocol_round_trips() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    assert_eq!(outbound(&sim, &mut p), fill(1));
    for d in [Direction::FromDevice, Direction::Bidirectional] {
        let sim = Sim::default();
        let mut p = pool(&sim);
        assert_eq!(inbound(&sim, &mut p, d), fill(9), "{d:?}");
    }
}

#[test]
fn bidirectional_device_sees_cpu_data() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    let buf = p.allocate(100, Alignment::BYTE).unwrap();
    p.write(&buf, 3, b"abc").unwrap();
    let dev = p.to_device(buf, Direction::Bidirectional).unwrap();
    let got = sim.dma_read(p.table_root(), dev.iova(), 8).unwrap();
    assert_eq!(&got, b"\0\0\0abc\0\0");
}

#[test]
fn missing_clean_is_caught() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    let buf = p.allocate(64, Alignment::BYTE).unwrap();
    p.write(&buf, 0, &[5; 64]).unwrap();
    sim.0.borrow_mut().drop_clean = true;
    let dev = p.to_device(buf, Direction::ToDevice).unwrap();
    let got = sim.dma_read(p.table_root(), dev.iova(), 64).unwrap();
    assert_eq!(got, vec![0; 64], "device saw CPU data without a clean");
}

#[test]
fn missing_invalidate_is_caught() {
    for d in [Direction::FromDevice, Direction::Bidirectional] {
        let sim = Sim::default();
        let mut p = pool(&sim);
        sim.0.borrow_mut().drop_invalidate = true;
        assert_ne!(inbound(&sim, &mut p, d), fill(9), "{d:?}");
    }
}

#[test]
fn missing_barrier_is_caught() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    let buf = p.allocate(64, Alignment::BYTE).unwrap();
    p.write(&buf, 0, &[5; 64]).unwrap();
    sim.0.borrow_mut().drop_barrier = true;
    let dev = p.to_device(buf, Direction::ToDevice).unwrap();
    p.submit(&[&dev]).unwrap();
    let got = sim.dma_read(p.table_root(), dev.iova(), 64).unwrap();
    assert_ne!(got, vec![5; 64]);
}

#[test]
fn missing_table_clean_is_caught() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    sim.0.borrow_mut().drop_clean = true;
    let buf = p.allocate(64, Alignment::BYTE).unwrap();
    let dev = p.to_device(buf, Direction::ToDevice).unwrap();
    assert_eq!(sim.dma_read(p.table_root(), dev.iova(), 1), Err(Fault));
}

#[test]
fn missing_tlb_invalidation_is_visible_to_the_model() {
    for drop_tlb in [false, true] {
        let sim = Sim::default();
        sim.0.borrow_mut().drop_tlb = drop_tlb;
        let mut p = pool(&sim);
        let buf = p.allocate(64, Alignment::BYTE).unwrap();
        let dev = p.to_device(buf, Direction::ToDevice).unwrap();
        let iova = dev.iova();
        sim.dma_read(p.table_root(), iova, 1).unwrap();
        let buf = p.to_cpu(dev).unwrap();
        p.free(buf).unwrap();
        assert_eq!(sim.dma_read(p.table_root(), iova, 1).is_ok(), drop_tlb);
    }
}

#[test]
fn barriers_bracket_a_submission() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    let buf = p.allocate(64, Alignment::BYTE).unwrap();
    sim.0.borrow_mut().barriers.clear();
    let dev = p.to_device(buf, Direction::FromDevice).unwrap();
    let fence = p.submit(&[&dev]).unwrap();
    sim.complete(fence);
    p.wait(fence, Timeout::ZERO, &Clock::default()).unwrap();
    p.to_cpu(dev).unwrap();
    use Barrier::*;
    assert_eq!(
        sim.0.borrow().barriers,
        [
            MaintenanceDone,
            BeforeDeviceStart,
            AfterDeviceDone,
            MaintenanceDone
        ]
    );
}

fn run(sim: &Sim, pool: &mut TestPool, dev: &DeviceBuffer, data: &[u8], at: u64) {
    let fence = pool.submit(&[dev]).unwrap();
    // Adversary: the CPU prefetches the whole buffer before the device writes.
    sim.0.borrow_mut().speculate(REGION_VIRT, N as u64);
    let iova = Iova::new(dev.iova().get() + at);
    sim.dma_write(pool.table_root(), iova, data).unwrap();
    sim.0.borrow_mut().evict_dirty();
    sim.complete(fence);
    pool.wait(fence, Timeout::ticks(10), &Clock::default())
        .unwrap();
}

#[test]
fn a_range_write_keeps_the_device_data_around_it() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    let buf = p.allocate(N as u64, Alignment::BYTE).unwrap();
    let dev = p.to_device(buf, Direction::Bidirectional).unwrap();
    run(&sim, &mut p, &dev, &fill(9), 0);

    // Neither end of the range is line aligned.
    let buf = p.to_cpu_range(dev, 100, 10).unwrap();
    let mut got = [0; 10];
    p.read(&buf, 100, &mut got).unwrap();
    assert_eq!(got, fill(9)[100..110]);
    assert_eq!(p.read(&buf, 99, &mut got), Err(MemError::OutOfBounds));
    assert_eq!(p.write(&buf, 101, &[0; 10]), Err(MemError::OutOfBounds));
    p.write(&buf, 100, &[0xee; 10]).unwrap();

    let dev = p.to_device(buf, Direction::Bidirectional).unwrap();
    let mut want = fill(9);
    want[100..110].fill(0xee);
    assert_eq!(sim.dma_read(p.table_root(), dev.iova(), N).unwrap(), want);
    let buf = p.to_cpu(dev).unwrap();
    let mut all = vec![0; N];
    p.read(&buf, 0, &mut all).unwrap();
    assert_eq!(all, want);
}

/// Lines outside a range stay old until something invalidates them, even if
/// the transfers in between only send data to the device.
#[test]
fn a_full_transfer_after_a_range_sees_all_device_data() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    let buf = p.allocate(N as u64, Alignment::BYTE).unwrap();
    let dev = p.to_device(buf, Direction::FromDevice).unwrap();
    run(&sim, &mut p, &dev, &fill(9), 0);
    let buf = p.to_cpu_range(dev, 0, 64).unwrap();
    let dev = p.to_device(buf, Direction::ToDevice).unwrap();
    let buf = p.to_cpu(dev).unwrap();
    let mut all = vec![0; N];
    p.read(&buf, 0, &mut all).unwrap();
    assert_eq!(all, fill(9));
}

#[test]
fn bad_ranges_are_refused() {
    let sim = Sim::default();
    let mut p = pool(&sim);
    let buf = p.allocate(100, Alignment::BYTE).unwrap();
    let mut dev = p.to_device(buf, Direction::ToDevice).unwrap();
    for (offset, len) in [(0, 0), (0, 101), (100, 1), (u64::MAX, 2)] {
        let refused = p.to_cpu_range(dev, offset, len).unwrap_err();
        assert_eq!(refused.error, MemError::OutOfBounds);
        dev = refused.value;
    }
    p.to_cpu_range(dev, 99, 1).unwrap();
}
