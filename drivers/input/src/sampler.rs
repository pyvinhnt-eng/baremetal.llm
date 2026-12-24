//! The interrupt-side half of touch input: decides when to read the
//! controller, stores what it reports in a [`TouchRing`] with the time it was
//! read, and records counters for the UI loop to print.
//!
//! Everything here runs in the timer interrupt: no allocation, no printing, no
//! waiting. The only unbounded-looking operation is the port's read, which the
//! port must limit in time.

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use platform_api::{InputEvent, TouchPhase};

use crate::ft3658u::BusError;
use crate::ring::TouchRing;

/// Contact slots that are tracked.
pub const SLOTS: usize = 2;
/// Fallback read period when no edge was latched and the line is high.
pub const FALLBACK_READ_NS: u64 = 20_000_000;
/// Consecutive failed reads that disable touch (about 5 s at the fallback
/// rate). A timed-out read disables it at once.
pub const MAX_CONSECUTIVE_ERRORS: u32 = 250;

/// Controller access as seen from the tick.
pub trait TouchPort {
    /// Consumes a latched report edge.
    fn take_edge(&mut self) -> bool;
    /// True while the report line is asserted.
    fn line_low(&mut self) -> bool;
    /// Reads one report and emits its events stamped `t_ns`. Must return
    /// within the port's time limit.
    fn read(&mut self, t_ns: u64, sink: &mut dyn FnMut(InputEvent)) -> Result<(), BusError>;
    /// First bytes of the last frame received, for error reports.
    fn last_rx(&self) -> u64;
}

/// Counters written by the tick and read by the UI loop.
#[derive(Debug)]
pub struct TouchStats {
    pub downs: AtomicU32,
    pub ups: AtomicU32,
    /// Down/Up events that found the ring full.
    pub lost_edges: AtomicU32,
    /// Failed reads since the first good report.
    pub read_errors: AtomicU32,
    /// Failed reads before the first good report (the controller answers
    /// "not ready" until the panel is first touched).
    pub not_ready: AtomicU32,
    pub longest_read_ns: AtomicU64,
    /// Non-zero once a report has been read.
    pub reporting: AtomicU32,
    /// [`error_code`] of the last failed read, 0 if none.
    pub last_error: AtomicU32,
    pub last_rx: AtomicU64,
    /// Non-zero once touch has disabled itself.
    pub disabled: AtomicU32,
}

impl TouchStats {
    pub const fn new() -> Self {
        Self {
            downs: AtomicU32::new(0),
            ups: AtomicU32::new(0),
            lost_edges: AtomicU32::new(0),
            read_errors: AtomicU32::new(0),
            not_ready: AtomicU32::new(0),
            longest_read_ns: AtomicU64::new(0),
            reporting: AtomicU32::new(0),
            last_error: AtomicU32::new(0),
            last_rx: AtomicU64::new(0),
            disabled: AtomicU32::new(0),
        }
    }
}

impl Default for TouchStats {
    fn default() -> Self {
        Self::new()
    }
}

/// Compact form of a [`BusError`] for [`TouchStats::last_error`].
pub const fn error_code(e: BusError) -> u32 {
    match e {
        BusError::Io => 1,
        BusError::Protocol => 2,
        BusError::Crc => 3,
        BusError::Timeout => 4,
        BusError::InvalidReport => 5,
    }
}

/// Name for an [`error_code`].
pub const fn error_name(code: u32) -> &'static str {
    match code {
        1 => "Io",
        2 => "Protocol",
        3 => "Crc",
        4 => "Timeout",
        5 => "InvalidReport",
        _ => "None",
    }
}

/// Stores events while keeping every contact's Down and Up paired, whatever
/// the ring refuses.
#[derive(Clone, Copy, Debug, Default)]
struct Outbox {
    /// An Up that found the ring full and must still be delivered.
    owed_up: [Option<InputEvent>; SLOTS],
    /// The contact's Down was lost, so its Move/Up events are dropped too.
    swallow: [bool; SLOTS],
}

impl Outbox {
    fn flush<const N: usize>(&mut self, ring: &TouchRing<N>, stats: &TouchStats) {
        for owed in &mut self.owed_up {
            if let Some(up) = *owed {
                if ring.push(up) {
                    stats.ups.fetch_add(1, Ordering::Relaxed);
                    *owed = None;
                }
            }
        }
    }

    fn send<const N: usize>(&mut self, event: InputEvent, ring: &TouchRing<N>, stats: &TouchStats) {
        let InputEvent::Touch { slot, phase, .. } = event else {
            return;
        };
        let i = usize::from(slot).min(SLOTS - 1);
        match phase {
            TouchPhase::Down => {
                if self.owed_up[i].is_none() && ring.push(event) {
                    self.swallow[i] = false;
                    stats.downs.fetch_add(1, Ordering::Relaxed);
                } else {
                    self.swallow[i] = true;
                    stats.lost_edges.fetch_add(1, Ordering::Relaxed);
                }
            }
            TouchPhase::Move => {
                if !self.swallow[i] {
                    ring.push(event);
                }
            }
            TouchPhase::Up => {
                if self.swallow[i] {
                    self.swallow[i] = false;
                } else if ring.push(event) {
                    stats.ups.fetch_add(1, Ordering::Relaxed);
                } else {
                    self.owed_up[i] = Some(event);
                }
            }
        }
    }
}

/// Tick-side state.
#[derive(Clone, Copy, Debug)]
pub struct Sampler {
    /// No reads before this time (controller settling after init).
    ready_ns: u64,
    last_read_ns: u64,
    consecutive_errors: u32,
    reporting: bool,
    disabled: bool,
    outbox: Outbox,
}

impl Sampler {
    pub const fn new(ready_ns: u64) -> Self {
        Self {
            ready_ns,
            last_read_ns: 0,
            consecutive_errors: 0,
            reporting: false,
            disabled: false,
            outbox: Outbox {
                owed_up: [None; SLOTS],
                swallow: [false; SLOTS],
            },
        }
    }

    /// One timer tick. Reads at most one report: on a latched edge, a low
    /// line, or every [`FALLBACK_READ_NS`] so that a lift-off whose edge was
    /// consumed is still seen. `clock` is the monotonic time in nanoseconds.
    pub fn tick<P: TouchPort, const N: usize>(
        &mut self,
        port: &mut P,
        clock: &dyn Fn() -> u64,
        ring: &TouchRing<N>,
        stats: &TouchStats,
    ) {
        if self.disabled {
            return;
        }
        self.outbox.flush(ring, stats);
        let now = clock();
        let edge = port.take_edge();
        if now < self.ready_ns {
            return;
        }
        let low = port.line_low();
        let due = now.saturating_sub(self.last_read_ns) >= FALLBACK_READ_NS;
        if !edge && !low && !due {
            return;
        }
        self.last_read_ns = now;
        let outbox = &mut self.outbox;
        let result = port.read(now, &mut |event| outbox.send(event, ring, stats));
        let took = clock().saturating_sub(now);
        if took > stats.longest_read_ns.load(Ordering::Relaxed) {
            stats.longest_read_ns.store(took, Ordering::Relaxed);
        }
        match result {
            Ok(()) => {
                self.consecutive_errors = 0;
                if !self.reporting {
                    self.reporting = true;
                    stats.reporting.store(1, Ordering::Release);
                }
            }
            Err(e) => {
                stats.last_rx.store(port.last_rx(), Ordering::Relaxed);
                stats.last_error.store(error_code(e), Ordering::Relaxed);
                if self.reporting {
                    self.consecutive_errors += 1;
                    stats.read_errors.fetch_add(1, Ordering::Release);
                } else {
                    stats.not_ready.fetch_add(1, Ordering::Release);
                }
                if e == BusError::Timeout || self.consecutive_errors >= MAX_CONSECUTIVE_ERRORS {
                    self.disabled = true;
                    stats.disabled.store(1, Ordering::Release);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use core::cell::Cell;

    use tui::input::{Gesture, GestureRecognizer};

    use super::*;
    use crate::ft3658u::tests::{good_bus, report, MockBus};
    use crate::ft3658u::Ft3658u;
    use crate::virtio_input::alioth_transform;

    const MS: u64 = 1_000_000;

    /// Mock chip: it only ever reports its *current* state.
    struct Chip {
        ft: Ft3658u,
        bus: MockBus,
        fail: Option<BusError>,
        reads: u32,
    }

    impl Chip {
        fn new() -> Self {
            Self {
                ft: Ft3658u::new(),
                bus: good_bus(),
                fail: None,
                reads: 0,
            }
        }

        fn finger(&mut self, down: bool) {
            self.bus.report = if down {
                report(1, &[(0, 2, 4320, 9600)])
            } else {
                report(0, &[])
            };
        }
    }

    impl TouchPort for Chip {
        fn take_edge(&mut self) -> bool {
            false
        }
        fn line_low(&mut self) -> bool {
            false
        }
        fn read(&mut self, t_ns: u64, sink: &mut dyn FnMut(InputEvent)) -> Result<(), BusError> {
            self.reads += 1;
            if let Some(e) = self.fail {
                return Err(e);
            }
            let transform = alioth_transform(1080, 2400);
            self.ft
                .poll(&mut self.bus, &transform, 0, t_ns, sink)
                .map(|_| ())
        }
        fn last_rx(&self) -> u64 {
            0
        }
    }

    fn run<const N: usize>(
        sampler: &mut Sampler,
        chip: &mut Chip,
        ring: &TouchRing<N>,
        stats: &TouchStats,
        from_ms: u64,
        to_ms: u64,
    ) {
        let now = Cell::new(0);
        for ms in (from_ms..to_ms).step_by(10) {
            now.set(ms * MS);
            sampler.tick(chip, &|| now.get(), ring, stats);
        }
    }

    #[test]
    fn a_tap_during_a_two_second_token_arrives_once_with_its_real_duration() {
        let (ring, stats) = (TouchRing::<256>::new(), TouchStats::new());
        let (mut sampler, mut chip) = (Sampler::new(0), Chip::new());
        // The UI loop is busy for 2 s; only the tick runs. 80 ms tap.
        run(&mut sampler, &mut chip, &ring, &stats, 0, 500);
        chip.finger(true);
        run(&mut sampler, &mut chip, &ring, &stats, 500, 580);
        chip.finger(false);
        run(&mut sampler, &mut chip, &ring, &stats, 580, 2000);

        let events: Vec<InputEvent> = core::iter::from_fn(|| ring.pop()).collect();
        let times: Vec<u64> = events
            .iter()
            .map(|e| match e {
                InputEvent::Touch { t_ns, .. } => *t_ns,
                _ => 0,
            })
            .collect();
        assert_eq!(times, std::vec![500 * MS, 580 * MS]);
        let mut rec = GestureRecognizer::default();
        let gestures: Vec<Gesture> = events.iter().filter_map(|e| rec.handle(*e)).collect();
        assert_eq!(gestures, std::vec![Gesture::Tap { x: 540, y: 1200 }]);
        assert_eq!(rec.tick(2000 * MS), None);
        assert_eq!(stats.downs.load(Ordering::Relaxed), 1);
        assert_eq!(stats.ups.load(Ordering::Relaxed), 1);
    }

    fn touch(phase: TouchPhase, t_ns: u64) -> InputEvent {
        InputEvent::Touch {
            slot: 0,
            phase,
            x: 1,
            y: 2,
            t_ns,
        }
    }

    #[test]
    fn a_full_ring_drops_moves_and_keeps_down_and_up() {
        let (ring, stats) = (TouchRing::<8>::new(), TouchStats::new());
        let mut outbox = Outbox::default();
        outbox.send(touch(TouchPhase::Down, 1), &ring, &stats);
        for t in 0..20 {
            outbox.send(touch(TouchPhase::Move, 10 + t), &ring, &stats);
        }
        outbox.send(touch(TouchPhase::Up, 100), &ring, &stats);
        assert_eq!(ring.dropped_moves(), 17);
        let got: Vec<InputEvent> = core::iter::from_fn(|| ring.pop()).collect();
        assert_eq!(got.first(), Some(&touch(TouchPhase::Down, 1)));
        assert_eq!(got.last(), Some(&touch(TouchPhase::Up, 100)));
        assert_eq!(stats.lost_edges.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn an_up_refused_by_a_full_ring_is_delivered_later_and_pairs_stay_whole() {
        let (ring, stats) = (TouchRing::<4>::new(), TouchStats::new());
        let mut outbox = Outbox::default();
        for t in [1, 3] {
            outbox.send(touch(TouchPhase::Down, t), &ring, &stats);
            outbox.send(touch(TouchPhase::Up, t + 1), &ring, &stats);
        }
        // Full: a whole further tap is lost as a pair, never as half.
        outbox.send(touch(TouchPhase::Down, 5), &ring, &stats);
        outbox.send(touch(TouchPhase::Up, 6), &ring, &stats);
        assert_eq!(stats.lost_edges.load(Ordering::Relaxed), 1);
        // A Down that fits, with its Up refused.
        ring.pop();
        outbox.send(touch(TouchPhase::Down, 7), &ring, &stats);
        outbox.send(touch(TouchPhase::Up, 8), &ring, &stats);
        outbox.flush(&ring, &stats);
        while ring.pop().is_some() {}
        outbox.flush(&ring, &stats);
        assert_eq!(ring.pop(), Some(touch(TouchPhase::Up, 8)));
    }

    #[test]
    fn reads_are_at_fifty_hertz_when_idle_and_wait_for_the_settle_time() {
        let (ring, stats) = (TouchRing::<8>::new(), TouchStats::new());
        let (mut sampler, mut chip) = (Sampler::new(1000 * MS), Chip::new());
        run(&mut sampler, &mut chip, &ring, &stats, 0, 1000);
        assert_eq!(chip.reads, 0);
        run(&mut sampler, &mut chip, &ring, &stats, 1000, 2000);
        assert_eq!(chip.reads, 50);
    }

    #[test]
    fn a_timeout_disables_touch_at_once() {
        let (ring, stats) = (TouchRing::<8>::new(), TouchStats::new());
        let (mut sampler, mut chip) = (Sampler::new(0), Chip::new());
        chip.fail = Some(BusError::Timeout);
        run(&mut sampler, &mut chip, &ring, &stats, 20, 1000);
        assert_eq!(chip.reads, 1);
        assert_eq!(stats.disabled.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn errors_disable_only_after_the_first_report() {
        let (ring, stats) = (TouchRing::<8>::new(), TouchStats::new());
        let (mut sampler, mut chip) = (Sampler::new(0), Chip::new());
        chip.fail = Some(BusError::Protocol);
        run(&mut sampler, &mut chip, &ring, &stats, 0, 20_000);
        assert_eq!(stats.disabled.load(Ordering::Relaxed), 0);
        chip.fail = None;
        run(&mut sampler, &mut chip, &ring, &stats, 20_000, 20_100);
        chip.fail = Some(BusError::Crc);
        let before = chip.reads;
        run(&mut sampler, &mut chip, &ring, &stats, 20_100, 40_000);
        assert_eq!(stats.disabled.load(Ordering::Relaxed), 1);
        assert_eq!(chip.reads - before, MAX_CONSECUTIVE_ERRORS);
    }
}
