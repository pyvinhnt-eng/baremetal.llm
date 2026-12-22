//! Telemetry sampler: fills a bounded [`Snapshot`] and per-core view from
//! platform traits at a controlled refresh interval.
//!
//! The TUI and Android frontends call [`Sampler::sample`]. It reads only
//! measured data:
//!
//! * inference timings come from the engine (`InferenceMetrics`);
//! * worker counters and the currently active worker count come from
//!   [`WorkerPool::worker_stats`];
//! * temperature from [`ThermalSensor`] (`None` -> `N/A`);
//! * per-core descriptions from [`CpuTopology`], frequencies from
//!   [`CpuFrequency`] (`None` -> `N/A`);
//! * platform memory fields from an optional [`MemorySource`].
//!
//! Engine worker utilisation is `busy / (busy + wait)` of *pool workers*
//! (see [`worker_utilisation_permille`]). It is **not** system-wide CPU
//! utilisation; this crate has no system-CPU field and bare metal does not
//! measure whole-system CPU time, so frontends must not label worker busy
//! time as system CPU utilisation.

use platform_api::{
    Clock, CoreInfo, CpuFrequency, CpuTopology, ThermalSensor, WorkerPool, WorkerStat,
};

use crate::{InferenceMetrics, MemoryBreakdown, Snapshot, MAX_CORES};

/// One core row for the per-core view. `worker` is `Some` only when the pool
/// reports a worker bound to that logical CPU (`WorkerStat::cpu`); on an
/// unpinned host pool the core row still carries its measured frequency but
/// worker assignment stays `None` (displayed as N/A, never guessed).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CoreView {
    pub info: CoreInfo,
    pub worker: Option<WorkerStat>,
    pub current_khz: Option<u32>,
}

/// Provider of platform-measured memory fields. Implementations fill only the
/// fields they actually measure; engine fields (`weights_bytes`,
/// `kv_cache_bytes`, `scratch_bytes`, `engine_*`) are supplied by the engine
/// before sampling and must not be overwritten with estimates.
pub trait MemorySource {
    fn fill_memory(&self, out: &mut MemoryBreakdown);
}

/// Fixed platform memory measurements, usable as a [`MemorySource`].
/// `None` fields are left untouched (displayed as N/A).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlatformMemory {
    pub framebuffer_bytes: Option<u64>,
    pub kernel_runtime_bytes: Option<u64>,
    pub firmware_reserved_bytes: Option<u64>,
    pub heap_free_bytes: Option<u64>,
    pub heap_total_bytes: Option<u64>,
}

impl MemorySource for PlatformMemory {
    fn fill_memory(&self, out: &mut MemoryBreakdown) {
        if let Some(v) = self.framebuffer_bytes {
            out.framebuffer_bytes = Some(v);
        }
        if let Some(v) = self.kernel_runtime_bytes {
            out.kernel_runtime_bytes = Some(v);
        }
        if let Some(v) = self.firmware_reserved_bytes {
            out.firmware_reserved_bytes = Some(v);
        }
        if let Some(v) = self.heap_free_bytes {
            out.heap_free_bytes = Some(v);
        }
        if let Some(v) = self.heap_total_bytes {
            out.heap_total_bytes = Some(v);
        }
    }
}

/// Platform services consumed by [`Sampler::sample`]. All optional traits
/// report unavailable data (`None`) when absent.
pub struct PlatformSources<'a> {
    pub clock: &'a dyn Clock,
    pub pool: Option<&'a dyn WorkerPool>,
    pub topology: Option<&'a dyn CpuTopology>,
    pub frequency: Option<&'a dyn CpuFrequency>,
    pub thermal: Option<&'a dyn ThermalSensor>,
    pub memory: Option<&'a dyn MemorySource>,
    /// Whether a thermal gate is currently holding work back.
    pub cooling_down: bool,
}

impl core::fmt::Debug for PlatformSources<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PlatformSources")
            .field("has_pool", &self.pool.is_some())
            .field("has_topology", &self.topology.is_some())
            .field("has_frequency", &self.frequency.is_some())
            .field("has_thermal", &self.thermal.is_some())
            .field("has_memory", &self.memory.is_some())
            .field("cooling_down", &self.cooling_down)
            .finish_non_exhaustive()
    }
}

impl<'a> PlatformSources<'a> {
    pub fn new(clock: &'a dyn Clock) -> Self {
        Self {
            clock,
            pool: None,
            topology: None,
            frequency: None,
            thermal: None,
            memory: None,
            cooling_down: false,
        }
    }
}

/// Refresh-interval controller + snapshot builder.
#[derive(Clone, Debug)]
pub struct Sampler {
    interval_ns: u64,
    last_ns: Option<u64>,
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new(1000)
    }
}

impl Sampler {
    /// `refresh_ms == 0` samples on every call.
    pub fn new(refresh_ms: u32) -> Self {
        Self {
            interval_ns: u64::from(refresh_ms).saturating_mul(1_000_000),
            last_ns: None,
        }
    }

    pub fn with_interval_ns(interval_ns: u64) -> Self {
        Self {
            interval_ns,
            last_ns: None,
        }
    }

    pub fn set_interval_ms(&mut self, refresh_ms: u32) {
        self.interval_ns = u64::from(refresh_ms).saturating_mul(1_000_000);
    }

    pub fn interval_ms(&self) -> u32 {
        (self.interval_ns / 1_000_000).min(u64::from(u32::MAX)) as u32
    }

    pub fn set_interval_ns(&mut self, interval_ns: u64) {
        self.interval_ns = interval_ns;
    }

    pub fn interval_ns(&self) -> u64 {
        self.interval_ns
    }

    pub fn last_sample_ns(&self) -> Option<u64> {
        self.last_ns
    }

    pub fn reset(&mut self) {
        self.last_ns = None;
    }

    /// Whether a sample is due at `now_ns` (does not update state).
    pub fn due(&self, now_ns: u64) -> bool {
        match self.last_ns {
            None => true,
            Some(last) => now_ns < last || now_ns.saturating_sub(last) >= self.interval_ns,
        }
    }

    /// Takes a sample if the refresh interval has elapsed and fills `snapshot`
    /// and `cores` (bounded by `MAX_CORES`). Returns the number of core rows
    /// written, or `None` when the interval has not elapsed yet (nothing is
    /// modified in that case).
    ///
    /// Callers may pre-fill `snapshot.memory` with engine memory fields; the
    /// platform [`MemorySource`] then fills its measured platform fields.
    pub fn sample(
        &mut self,
        sources: &PlatformSources<'_>,
        inference: &mut InferenceMetrics,
        snapshot: &mut Snapshot,
        cores: &mut [CoreView],
    ) -> Option<usize> {
        let now = sources.clock.now_ns();
        if !self.due(now) {
            return None;
        }
        self.last_ns = Some(now);

        let mut stats = [WorkerStat::default(); MAX_CORES];
        let mut n_workers = 0usize;
        if let Some(pool) = sources.pool {
            n_workers = pool.worker_stats(&mut stats).min(MAX_CORES);
            let active = stats[..n_workers].iter().filter(|s| s.active).count();
            inference.active_workers = active as u32;
        }

        snapshot.at_ns = now;
        snapshot.inference = *inference;
        snapshot.thermal.temp_millicelsius = sources.thermal.and_then(|t| t.read_millicelsius());
        snapshot.thermal.cooling_down = sources.cooling_down;
        if let Some(memory) = sources.memory {
            memory.fill_memory(&mut snapshot.memory);
        }

        let mut infos = [CoreInfo::default(); MAX_CORES];
        let n_cores = match sources.topology {
            Some(topology) => topology.cores(&mut infos).min(MAX_CORES),
            None => 0,
        };
        let cap = cores.len().min(n_cores).min(MAX_CORES);
        for (i, slot) in cores.iter_mut().enumerate().take(cap) {
            let info = infos[i];
            let worker = stats[..n_workers]
                .iter()
                .find(|s| s.cpu == Some(info.cpu))
                .copied();
            let current_khz = sources
                .frequency
                .and_then(|f| f.current_khz(info.cpu as usize));
            *slot = CoreView {
                info,
                worker,
                current_khz,
            };
        }
        Some(cap)
    }
}

/// Engine-worker utilisation in per-mille (`0..=1000`) = `busy / (busy + wait)`.
///
/// This is *pool worker* busy time, never system-wide CPU utilisation. It is
/// `None` unless both `busy_ns` and `wait_ns` were measured and their sum is
/// non-zero.
pub fn worker_utilisation_permille(stat: &WorkerStat) -> Option<u16> {
    let busy = u128::from(stat.busy_ns?);
    let wait = u128::from(stat.wait_ns?);
    let total = busy + wait;
    if total == 0 {
        return None;
    }
    Some(((busy * 1000) / total) as u16)
}

/// Engine-worker utilisation as a fraction in `0.0..=1.0`.
pub fn worker_utilisation(stat: &WorkerStat) -> Option<f32> {
    worker_utilisation_permille(stat).map(|p| f32::from(p) / 1000.0)
}

/// Pool-wide engine-worker utilisation: summed busy / summed (busy + wait)
/// across workers that report both fields.
pub fn aggregate_worker_utilisation_permille(stats: &[WorkerStat]) -> Option<u16> {
    let mut busy = 0u128;
    let mut total = 0u128;
    for s in stats {
        if let (Some(b), Some(w)) = (s.busy_ns, s.wait_ns) {
            busy += u128::from(b);
            total += u128::from(b) + u128::from(w);
        }
    }
    (total > 0).then(|| ((busy * 1000) / total) as u16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use platform_api::{
        CoreInfo, CpuFrequency, CpuTopology, ThermalSensor, WorkerPool, WorkerStat,
    };

    struct FakeClock(u64);
    impl Clock for FakeClock {
        fn now_ns(&self) -> u64 {
            self.0
        }
    }

    struct TestPool {
        stats: [WorkerStat; 2],
    }
    impl WorkerPool for TestPool {
        fn workers(&self) -> usize {
            2
        }
        fn run(&self, _n: usize, _f: &(dyn Fn(usize) + Sync)) {}
        fn worker_stats(&self, out: &mut [WorkerStat]) -> usize {
            let n = out.len().min(self.stats.len());
            out[..n].copy_from_slice(&self.stats[..n]);
            n
        }
    }

    struct TestTopology;
    impl CpuTopology for TestTopology {
        fn cores(&self, out: &mut [CoreInfo]) -> usize {
            if out.len() < 2 {
                return 0;
            }
            out[0] = CoreInfo {
                cpu: 0,
                mpidr: Some(0),
                cluster: None,
                part: Some("Cortex-A77"),
                max_khz: Some(2_419_200),
            };
            out[1] = CoreInfo {
                cpu: 1,
                mpidr: Some(1),
                cluster: None,
                part: Some("Cortex-A55"),
                max_khz: Some(1_804_800),
            };
            2
        }
    }

    struct TestFreq;
    impl CpuFrequency for TestFreq {
        fn current_khz(&self, cpu: usize) -> Option<u32> {
            (cpu == 0).then_some(2_000_000)
        }
    }

    struct TestThermal(Option<i32>);
    impl ThermalSensor for TestThermal {
        fn read_millicelsius(&self) -> Option<i32> {
            self.0
        }
    }

    struct TestMemory;
    impl MemorySource for TestMemory {
        fn fill_memory(&self, out: &mut MemoryBreakdown) {
            out.framebuffer_bytes = Some(1024);
            out.kernel_runtime_bytes = Some(4096);
            out.heap_free_bytes = Some(8192);
        }
    }

    #[test]
    fn sampler_respects_refresh_interval() {
        let clock = FakeClock(0);
        let mut sampler = Sampler::new(100); // 100 ms
        let sources = PlatformSources::new(&clock);
        let mut inf = InferenceMetrics::default();
        let mut snap = Snapshot::default();
        let mut cores = [CoreView::default(); MAX_CORES];
        assert!(sampler.due(0));
        let n = sampler.sample(&sources, &mut inf, &mut snap, &mut cores);
        assert_eq!(n, Some(0));
        assert!(!sampler.due(50_000_000));
        assert_eq!(
            sampler.sample(&sources, &mut inf, &mut snap, &mut cores),
            None
        );
        assert!(sampler.due(100_000_000));
        let clock2 = FakeClock(100_000_000);
        let sources2 = PlatformSources::new(&clock2);
        assert_eq!(
            sampler.sample(&sources2, &mut inf, &mut snap, &mut cores),
            Some(0)
        );
        assert_eq!(snap.at_ns, 100_000_000);
        // Interval control.
        sampler.set_interval_ms(0);
        assert_eq!(sampler.interval_ms(), 0);
        assert!(sampler.due(100_000_000));
        sampler.reset();
        assert_eq!(sampler.last_sample_ns(), None);
        assert!(sampler.due(0));
    }

    #[test]
    fn sampler_fills_snapshot_cores_and_worker_assignment() {
        let clock = FakeClock(42);
        let pool = TestPool {
            stats: [
                WorkerStat {
                    worker: 0,
                    cpu: Some(1),
                    runs: 3,
                    tasks: 9,
                    busy_ns: Some(75),
                    wait_ns: Some(25),
                    dispatch_ns: Some(5),
                    active: true,
                },
                WorkerStat {
                    worker: 1,
                    cpu: None,
                    runs: 2,
                    tasks: 4,
                    busy_ns: Some(20),
                    wait_ns: Some(80),
                    dispatch_ns: None,
                    active: false,
                },
            ],
        };
        let thermal = TestThermal(Some(41_500));
        let sources = PlatformSources {
            clock: &clock,
            pool: Some(&pool),
            topology: Some(&TestTopology),
            frequency: Some(&TestFreq),
            thermal: Some(&thermal),
            memory: Some(&TestMemory),
            cooling_down: true,
        };
        let mut sampler = Sampler::new(0);
        let mut inf = InferenceMetrics {
            decode_tok_s: Some(12.5),
            ..Default::default()
        };
        let mut snap = Snapshot {
            memory: MemoryBreakdown {
                weights_bytes: Some(999),
                kv_cache_bytes: Some(111),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut cores = [CoreView::default(); MAX_CORES];
        let n = sampler.sample(&sources, &mut inf, &mut snap, &mut cores);
        assert_eq!(n, Some(2));
        assert_eq!(snap.at_ns, 42);
        assert_eq!(snap.inference.decode_tok_s, Some(12.5));
        assert_eq!(snap.inference.active_workers, 1);
        assert_eq!(inf.active_workers, 1);
        assert_eq!(snap.thermal.temp_millicelsius, Some(41_500));
        assert!(snap.thermal.cooling_down);
        // Engine memory fields are preserved; platform fields are filled.
        assert_eq!(snap.memory.weights_bytes, Some(999));
        assert_eq!(snap.memory.framebuffer_bytes, Some(1024));
        assert_eq!(snap.memory.heap_free_bytes, Some(8192));
        assert_eq!(snap.memory.heap_total_bytes, None);
        // Core 1 is matched to worker 0 by WorkerStat::cpu; core 0 has no
        // assigned worker (its frequency is still reported).
        assert_eq!(cores[0].info.cpu, 0);
        assert_eq!(cores[0].worker, None);
        assert_eq!(cores[0].current_khz, Some(2_000_000));
        assert_eq!(cores[1].info.cpu, 1);
        assert_eq!(cores[1].info.part, Some("Cortex-A55"));
        assert_eq!(cores[1].current_khz, None);
        assert_eq!(cores[1].worker.unwrap().tasks, 9);
        assert!(cores[1].worker.unwrap().active);
    }

    #[test]
    fn missing_sensors_and_platform_info_stay_none() {
        let clock = FakeClock(7);
        let sources = PlatformSources::new(&clock);
        let mut sampler = Sampler::new(0);
        let mut inf = InferenceMetrics::default();
        let mut snap = Snapshot::default();
        let mut cores = [CoreView::default(); MAX_CORES];
        assert_eq!(
            sampler.sample(&sources, &mut inf, &mut snap, &mut cores),
            Some(0)
        );
        assert_eq!(snap.thermal.temp_millicelsius, None);
        assert!(!snap.thermal.cooling_down);
        assert_eq!(snap.memory, MemoryBreakdown::default());
        // No topology / frequency / worker stats -> no fabricated core rows.
        assert_eq!(snap.inference.active_workers, 0);
        // A topology with no pool/frequency still reports cores with N/A fields.
        let sources2 = PlatformSources {
            clock: &clock,
            pool: None,
            topology: Some(&TestTopology),
            frequency: None,
            thermal: None,
            memory: None,
            cooling_down: false,
        };
        assert_eq!(
            sampler.sample(&sources2, &mut inf, &mut snap, &mut cores),
            Some(2)
        );
        assert_eq!(cores[0].worker, None);
        assert_eq!(cores[0].current_khz, None);
        assert_eq!(snap.thermal.temp_millicelsius, None);
    }

    #[test]
    fn core_view_output_is_bounded_by_max_cores_and_slice() {
        struct ManyCpus;
        impl CpuTopology for ManyCpus {
            fn cores(&self, out: &mut [CoreInfo]) -> usize {
                let n = out.len().min(32);
                for (i, slot) in out.iter_mut().enumerate().take(n) {
                    *slot = CoreInfo {
                        cpu: i as u16,
                        ..Default::default()
                    };
                }
                n
            }
        }
        let clock = FakeClock(0);
        let topo = ManyCpus;
        let sources = PlatformSources {
            clock: &clock,
            pool: None,
            topology: Some(&topo),
            frequency: None,
            thermal: None,
            memory: None,
            cooling_down: false,
        };
        let mut sampler = Sampler::new(0);
        let mut inf = InferenceMetrics::default();
        let mut snap = Snapshot::default();
        let mut cores = [CoreView::default(); 20];
        assert_eq!(
            sampler.sample(&sources, &mut inf, &mut snap, &mut cores),
            Some(MAX_CORES)
        );
        assert_eq!(cores[MAX_CORES - 1].info.cpu as usize, MAX_CORES - 1);
        // Caller-provided smaller slice bounds the output too.
        let mut few = [CoreView::default(); 3];
        assert_eq!(
            sampler.sample(&sources, &mut inf, &mut snap, &mut few),
            Some(3)
        );
    }

    #[test]
    fn worker_utilisation_is_busy_over_busy_plus_wait() {
        let s = WorkerStat {
            busy_ns: Some(75),
            wait_ns: Some(25),
            ..Default::default()
        };
        assert_eq!(worker_utilisation_permille(&s), Some(750));
        assert_eq!(worker_utilisation(&s), Some(0.75));
        let zero = WorkerStat {
            busy_ns: Some(0),
            wait_ns: Some(0),
            ..Default::default()
        };
        assert_eq!(worker_utilisation_permille(&zero), None);
        let missing = WorkerStat::default();
        assert_eq!(worker_utilisation_permille(&missing), None);
        let stats = [
            s,
            WorkerStat {
                busy_ns: Some(25),
                wait_ns: Some(75),
                ..Default::default()
            },
            missing,
        ];
        assert_eq!(aggregate_worker_utilisation_permille(&stats), Some(500));
        assert_eq!(aggregate_worker_utilisation_permille(&[missing]), None);
        // Extreme values do not overflow (u128 arithmetic).
        let big = WorkerStat {
            busy_ns: Some(u64::MAX),
            wait_ns: Some(u64::MAX),
            ..Default::default()
        };
        assert_eq!(worker_utilisation_permille(&big), Some(500));
    }
}
