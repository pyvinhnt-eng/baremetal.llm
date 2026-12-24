//! Tests of the findings in `docs/phase26/GPU-REVIEW-1.md`.
//! HOST TESTED on the simulated device only.

#[path = "support/models.rs"]
#[allow(dead_code)]
mod models;
#[path = "support/sim.rs"]
#[allow(dead_code)]
mod sim;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::time::Duration;

use adreno::DeviceAddr;
use compute::{Backend, GgmlType, WeightMatrix};
use gpu_offload::{Config, GpuBackend};
use kgsl::gpu::Device;
use sim::{Fault, Sim};

const ROWS: usize = 64;
const COLS: usize = 256;

/// The simulated device with what it lacks: a timed-out submission stays in
/// flight (as `kgsl::device::Device` keeps it), and the sensors can be slow.
struct Wrapped {
    sim: Sim,
    hung: AtomicBool,
    /// Told when a submission is being waited for, then waits for the go.
    pause: Option<(SyncSender<()>, Receiver<()>)>,
    zone_delay: Duration,
}

impl Wrapped {
    fn new(fault: Fault) -> Wrapped {
        Wrapped {
            sim: Sim::new(fault),
            hung: AtomicBool::new(false),
            pause: None,
            zone_delay: Duration::ZERO,
        }
    }
}

impl Device for Wrapped {
    type Buf = usize;
    fn chip_id(&self) -> u32 {
        self.sim.chip_id()
    }
    fn alloc(&mut self, words: usize) -> Result<usize, String> {
        self.sim.alloc(words)
    }
    fn addr(&self, buf: usize) -> DeviceAddr {
        self.sim.addr(buf)
    }
    fn words(&self, buf: usize) -> usize {
        self.sim.words(buf)
    }
    fn write(&mut self, buf: usize, at: usize, data: &[u32]) {
        assert!(
            !self.hung.load(Ordering::SeqCst),
            "write while a submission may be running"
        );
        self.sim.write(buf, at, data);
    }
    fn read(&self, buf: usize, at: usize, data: &mut [u32]) {
        self.sim.read(buf, at, data);
    }
    fn begin(&mut self, ib: usize, dwords: usize) -> Result<(), String> {
        self.sim.begin(ib, dwords)
    }
    fn end(&mut self) -> Result<Duration, String> {
        if let Some((entered, go)) = self.pause.take() {
            entered.send(()).unwrap();
            go.recv().unwrap();
        }
        let done = self.sim.end();
        if done.is_err() {
            self.hung.store(true, Ordering::SeqCst);
        }
        done
    }
    fn zones(&mut self) -> Vec<Option<i64>> {
        std::thread::sleep(self.zone_delay);
        self.sim.zones()
    }
    fn clock_hz(&self) -> Option<u64> {
        None
    }
    fn max_clock(&mut self, on: bool) -> Result<(), String> {
        self.sim.max_clock(on)
    }
}

/// One token of activations and the matrix bytes.
fn inputs() -> (Vec<u8>, Vec<f32>, Vec<u8>) {
    let data = models::matrix_bytes(1, GgmlType::TQ1_0, ROWS, COLS);
    let x: Vec<f32> = (0..COLS).map(|i| (i % 17) as f32 / 9.0 - 1.0).collect();
    let mut q = vec![0; 292];
    backend_scalar::quantize_row_q8_k(&x, &mut q);
    (data, x, q)
}

fn cpu() -> backend_aarch64::Aarch64 {
    backend_aarch64::Aarch64::new(platform_hosted::detect_cpu_features())
}

/// R1: a caller that passed the `is_off` test while another call was timing out
/// goes on to write to the device.
#[test]
fn r1_a_call_waiting_behind_a_timeout_does_not_touch_the_device() {
    let (data, x, q) = inputs();
    let w = WeightMatrix::new(GgmlType::TQ1_0, ROWS, COLS, &data).unwrap();
    let cpu = cpu();
    let (entered, waiting) = sync_channel(1);
    let (go, gone) = sync_channel(1);
    let mut dev = Wrapped::new(Fault::Timeout(1));
    dev.pause = Some((entered, gone));
    let gpu = GpuBackend::new(&cpu, dev, Config::default()).unwrap();
    gpu.upload(&w);
    let call = || {
        let mut out = vec![0.0; ROWS];
        gpu.matmul(&w, &x, None, Some(&q), 1, 0..ROWS, &mut out);
    };
    std::thread::scope(|s| {
        let first = s.spawn(call);
        waiting.recv().unwrap();
        let second = s.spawn(call);
        // Long enough for the second call to reach the lock.
        std::thread::sleep(Duration::from_millis(200));
        go.send(()).unwrap();
        assert!(first.join().is_ok());
        assert!(second.join().is_ok(), "the second call panicked");
    });
}

/// R6: in a shared call the time of the sensor reading is counted as GPU time
/// as well as heat time.
#[test]
fn r6_a_shared_call_does_not_count_the_sensor_reading_as_gpu_time() {
    let (data, x, q) = inputs();
    let w = WeightMatrix::new(GgmlType::TQ1_0, ROWS, COLS, &data).unwrap();
    let cpu = cpu();
    let mut dev = Wrapped::new(Fault::None);
    dev.zone_delay = Duration::from_millis(50);
    let config = Config {
        prefill_percent: 50,
        decode_percent: 50,
        ..Config::default()
    };
    let gpu = GpuBackend::new(&cpu, dev, config).unwrap();
    gpu.upload(&w);
    let mut out = vec![0.0; ROWS];
    assert!(gpu.start_matmul(&w, &x, None, Some(&q), 1) > 0);
    assert!(gpu.finish_matmul(&w, &x, None, Some(&q), 1, &mut out));
    let times = gpu.stats().times;
    assert!(times.heat >= Duration::from_millis(50), "{times:?}");
    assert!(times.wait < Duration::from_millis(50), "{times:?}");
    // The simulated submission takes no time of its own.
    assert!(
        gpu.stats().gpu_time < Duration::from_millis(50),
        "{:?} {times:?}",
        gpu.stats().gpu_time
    );
}
