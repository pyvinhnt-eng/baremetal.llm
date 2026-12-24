//! `gpu_offload::membench` on a device that completes submissions without
//! running them: the runner checks every dispatch's arguments and buffer
//! lengths before it submits. No rate means anything here. HOST TESTED only.

use std::time::Duration;

use adreno::decode::{check, Packet};
use adreno::pm4::op;
use adreno::DeviceAddr;
use gpu_offload::membench::{self, Plan, Pool};
use kgsl::gpu::{Device, Runner};

const BASE: u64 = 0x10_0000_0000;
const SPAN: u64 = 1 << 32;

/// Performs only a stream's memory writes: the fence, markers and counters.
#[derive(Default)]
struct Idle {
    buffers: Vec<Vec<u32>>,
    ib: (usize, usize),
    ticks: u32,
    dispatches: u64,
}

impl Device for Idle {
    type Buf = usize;
    fn chip_id(&self) -> u32 {
        adreno::registers::A650_CHIP_ID
    }
    fn alloc(&mut self, words: usize) -> Result<usize, String> {
        self.buffers.push(vec![0; words.max(1)]);
        Ok(self.buffers.len() - 1)
    }
    fn addr(&self, buf: usize) -> DeviceAddr {
        DeviceAddr(BASE + buf as u64 * SPAN)
    }
    fn words(&self, buf: usize) -> usize {
        self.buffers[buf].len()
    }
    fn write(&mut self, buf: usize, at: usize, data: &[u32]) {
        self.buffers[buf][at..at + data.len()].copy_from_slice(data);
    }
    fn read(&self, buf: usize, at: usize, data: &mut [u32]) {
        data.copy_from_slice(&self.buffers[buf][at..at + data.len()]);
    }
    fn begin(&mut self, ib: usize, dwords: usize) -> Result<(), String> {
        self.ib = (ib, dwords);
        Ok(())
    }
    fn end(&mut self) -> Result<Duration, String> {
        let stream = self.buffers[self.ib.0][..self.ib.1].to_vec();
        let mut writes = Vec::new();
        let mut dispatches = 0;
        check(&stream, |p| {
            if let Packet::Op { opcode, payload } = p {
                match opcode {
                    op::MEM_WRITE => writes.push((payload[0], payload[1], Some(payload[2]))),
                    op::EVENT_WRITE if payload.len() == 4 => {
                        // A counter if bit 30 is set, else the packet's value.
                        let value = (payload[0] >> 30 & 1 == 0).then_some(payload[3]);
                        writes.push((payload[1], payload[2], value));
                    }
                    op::EXEC_CS => dispatches += 1,
                    _ => {}
                }
            }
        })
        .map_err(|e| format!("{e:?}"))?;
        self.dispatches += dispatches;
        for (lo, hi, value) in writes {
            let at = (u64::from(lo) | (u64::from(hi) << 32)) - BASE;
            let (b, i) = ((at / SPAN) as usize, (at % SPAN) as usize / 4);
            match value {
                Some(v) => self.buffers[b][i] = v,
                None => {
                    self.ticks += 19_200;
                    self.buffers[b][i] = self.ticks;
                }
            }
        }
        Ok(Duration::from_micros(100))
    }
    fn zones(&mut self) -> Vec<Option<i64>> {
        vec![Some(40_000)]
    }
    fn clock_hz(&self) -> Option<u64> {
        None
    }
    fn max_clock(&mut self, _on: bool) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn every_measurement_is_made_and_printed() {
    let dispatch = |n: usize, f: &(dyn Fn(usize) + Sync)| (0..n).for_each(f);
    let pool = Pool {
        workers: 3,
        run: &dispatch,
    };
    let clock = std::time::Instant::now();
    let now = move || clock.elapsed().as_nanos() as u64;
    let plan = Plan {
        cpu_bytes: 1 << 20,
        gpu_bytes: 1 << 20,
        reps: 2,
        rounds: 3,
    };
    let mut lines = Vec::new();
    let mut say = |l: std::fmt::Arguments<'_>| lines.push(l.to_string());
    membench::cpu(&pool, &now, plan, &mut say).unwrap();
    membench::pool_rounds(&pool, &now, plan, &mut say);
    let mut run = Runner::new(Idle::default()).unwrap();
    membench::gpu(&mut run, &pool, &now, plan, &mut say).unwrap();
    let count = |start: &str| lines.iter().filter(|l| l.starts_with(start)).count();
    // Three kinds on the CPU, two GPU kernels, each beside the three kinds.
    assert_eq!(count("bmprof mem who=cpu "), 3, "{lines:#?}");
    assert_eq!(count("bmprof mem who=gpu "), 2);
    assert_eq!(count("bmprof mem who=both "), 6);
    assert_eq!(count("bmprof sync what=pool_round "), 2);
    assert_eq!(count("bmprof sync what=submit "), 2);
    assert_eq!(count("bmprof sync what=wait "), 2);
    assert!(run.dev.dispatches > 64);
}
