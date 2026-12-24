//! The running GPU as `gpu_runner`'s device.

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::time::Duration;

use adreno::bringup::{CpParams, Ready};
use adreno::bus::Bus;
use adreno::registers::A650_CHIP_ID;
use adreno::DeviceAddr;
use gpu_runner::gpu::{self, Zones};

use super::memory::ARENA_VA;

const PAGE: usize = 4096;
/// A submission that takes longer has hung.
const TIMEOUT_US: u64 = 1_000_000;

/// Submissions between two looks at the temperature.
const LOOK_EVERY: u32 = 256;
/// From here the GPU runs slower, well before `gpu_runner` turns it off (65 C),
/// until it is this cool again.
const SLOW_AT_MC: i32 = 62_000;
const FAST_AT_MC: i32 = 58_000;

/// The speed for the next submissions: `top`, or half of it when hot.
fn pace(now: u32, top: u32, mc: Option<i32>) -> u32 {
    let slow = (top / 2).max(1);
    match mc {
        Some(t) if t >= SLOW_AT_MC => slow,
        Some(t) if t <= FAST_AT_MC => top,
        // Between the two it stays; from rest it starts fast.
        _ if now == slow => slow,
        _ => top,
    }
}

/// Copy `words` from the arena, which the CPU maps non-cacheable: every load
/// is its own trip to memory, so they are as wide as they can be, 128 bytes a
/// turn in four pairs that may be in flight together. `memcpy` loads 8 bytes
/// at a time, which read the GPU's outputs at 0.6 GB/s on the phone.
///
/// # Safety
/// `from` must be 4-byte aligned and readable, `to` writable, for `words`
/// words each, not overlapping; nothing may be writing `from`. Unaligned
/// stores of 16 bytes must be allowed (Normal memory, `SCTLR_EL1.A` clear).
unsafe fn copy_uncached(mut from: *const u32, mut to: *mut u32, mut words: usize) {
    // Whole 16-byte loads: no load crosses a line or the end of the buffer.
    while words > 0 && !from.addr().is_multiple_of(16) {
        // SAFETY: a word is left, of the caller's `words`.
        unsafe {
            to.write_unaligned(from.read());
            (from, to) = (from.add(1), to.add(1));
        }
        words -= 1;
    }
    #[cfg(target_arch = "aarch64")]
    if words >= 32 {
        // SAFETY: `turns * 32` words are left, so every load and store is
        // within what the caller gave; the registers are declared.
        unsafe {
            core::arch::asm!(
                "2:",
                "ldp q0, q1, [{from}]",
                "ldp q2, q3, [{from}, #32]",
                "ldp q4, q5, [{from}, #64]",
                "ldp q6, q7, [{from}, #96]",
                "add {from}, {from}, #128",
                "stp q0, q1, [{to}]",
                "stp q2, q3, [{to}, #32]",
                "stp q4, q5, [{to}, #64]",
                "stp q6, q7, [{to}, #96]",
                "add {to}, {to}, #128",
                "subs {turns}, {turns}, #1",
                "b.ne 2b",
                from = inout(reg) from,
                to = inout(reg) to,
                turns = inout(reg) words / 32 => _,
                out("v0") _, out("v1") _, out("v2") _, out("v3") _,
                out("v4") _, out("v5") _, out("v6") _, out("v7") _,
                options(nostack),
            );
        }
        words %= 32;
    }
    // SAFETY: the words left of the caller's.
    unsafe { core::ptr::copy_nonoverlapping(from.cast::<u8>(), to.cast::<u8>(), 4 * words) };
}

/// Whole pages of the arena, first fit.
#[derive(Default)]
struct Spans(Vec<Option<(usize, usize)>>);

impl Spans {
    fn take(&mut self, bytes: usize, room: usize) -> Option<usize> {
        let len = bytes.max(1).checked_next_multiple_of(PAGE)?;
        let mut used: Vec<_> = self.0.iter().flatten().copied().collect();
        used.sort_unstable();
        let mut at = 0;
        for (start, size) in used {
            if start - at >= len {
                break;
            }
            at = start + size;
        }
        if at.checked_add(len)? > room {
            return None;
        }
        self.0.push(Some((at, len)));
        Some(self.0.len() - 1)
    }
    fn get(&self, i: usize) -> (usize, usize) {
        self.0.get(i).copied().flatten().unwrap_or((0, 0))
    }
}

/// The bus and queue of a GPU that came up, and the arena both sides see.
#[allow(missing_debug_implementations)]
pub struct Device<'d, 'c, B: Bus> {
    pub bus: &'d mut B,
    pub ready: Ready<'c>,
    cp: &'d CpParams<'c>,
    arena: usize,
    room: usize,
    spans: Spans,
    /// Fence and start time of what runs.
    running: Option<(u32, u64)>,
    /// A submission failed: it may still write memory.
    lost: bool,
    /// The chosen speed level, the present one, and submissions since the
    /// last look at the temperature.
    top: u32,
    level: u32,
    since_look: u32,
}

impl<'d, 'c, B: Bus> Device<'d, 'c, B> {
    /// `level` is the speed the GPU runs at.
    ///
    /// # Safety
    /// `arena` must be `room` bytes of mapped memory that nothing else
    /// uses, visible to the GPU at [`ARENA_VA`] without cache maintenance.
    pub unsafe fn new(
        bus: &'d mut B,
        ready: Ready<'c>,
        cp: &'d CpParams<'c>,
        arena: usize,
        room: usize,
        level: u32,
    ) -> Self {
        Device {
            bus,
            ready,
            cp,
            arena,
            room,
            spans: Spans::default(),
            running: None,
            lost: false,
            top: level,
            level,
            since_look: 0,
        }
    }

    fn set_level(&mut self, level: u32) -> Result<(), String> {
        if level != self.level {
            self.ready
                .speed(self.bus, level)
                .map_err(|e| format!("speed: {e:?}"))?;
            self.level = level;
        }
        Ok(())
    }

    /// Run at `level` from now on.
    pub fn speed(&mut self, level: u32) -> Result<(), String> {
        self.top = level;
        self.set_level(level)
    }

    /// Run slowly until the next submission: for the time between replies.
    pub fn rest(&mut self) -> Result<(), String> {
        if self.running.is_some() || self.lost {
            return Ok(());
        }
        self.since_look = LOOK_EVERY;
        self.set_level(1)
    }

    /// CPU address of `len` words of `buf`; panics outside it.
    fn at(&self, buf: usize, at: usize, len: usize) -> usize {
        assert!(self.running.is_none() && !self.lost, "the GPU may be busy");
        let (start, size) = self.spans.get(buf);
        assert!(at.checked_add(len).is_some_and(|end| end <= size / 4));
        self.arena + start + 4 * at
    }
}

impl<B: Bus> gpu::Device for Device<'_, '_, B> {
    type Buf = usize;

    fn chip_id(&self) -> u32 {
        A650_CHIP_ID
    }
    fn alloc(&mut self, words: usize) -> Result<usize, String> {
        words
            .checked_mul(4)
            .and_then(|bytes| self.spans.take(bytes, self.room))
            .ok_or_else(|| String::from("the GPU arena is full"))
    }
    fn free(&mut self, buf: usize) -> bool {
        if self.running.is_some() || self.lost {
            return false;
        }
        self.spans
            .0
            .get_mut(buf)
            .is_some_and(|s| s.take().is_some())
    }
    fn hung(&self) -> bool {
        self.lost
    }
    fn free_all(&mut self) -> bool {
        if self.running.is_some() || self.lost {
            return false;
        }
        self.spans.0.clear();
        true
    }
    fn addr(&self, buf: usize) -> DeviceAddr {
        DeviceAddr(ARENA_VA + self.spans.get(buf).0 as u64)
    }
    fn words(&self, buf: usize) -> usize {
        self.spans.get(buf).1 / 4
    }
    fn write(&mut self, buf: usize, at: usize, data: &[u32]) {
        let to = self.at(buf, at, data.len()) as *mut u32;
        // SAFETY: in bounds of a live span (checked by `at`), aligned, and the
        // GPU is idle; `data` is not in the arena, which only this type hands
        // out by index.
        unsafe { core::ptr::copy_nonoverlapping(data.as_ptr(), to, data.len()) };
    }
    fn read(&self, buf: usize, at: usize, data: &mut [u32]) {
        let from = self.at(buf, at, data.len()) as *const u32;
        // SAFETY: as in `write`, and the arena is Normal memory on a CPU with
        // alignment checks off (`mmu`). The fence of the last submission was
        // seen, and a barrier followed it.
        unsafe { copy_uncached(from, data.as_mut_ptr(), data.len()) };
    }
    fn read_f32(&mut self, buf: usize, at: usize, data: &mut [f32]) {
        let from = self.at(buf, at, data.len()) as *const u32;
        // SAFETY: as in `read`; any 32 bits are an `f32`.
        unsafe { copy_uncached(from, data.as_mut_ptr().cast(), data.len()) };
    }
    fn begin(&mut self, ib: usize, dwords: usize) -> Result<(), String> {
        if self.running.is_some() || self.lost {
            return Err("an earlier submission has not completed".into());
        }
        if self.since_look >= LOOK_EVERY {
            self.since_look = 0;
            self.set_level(pace(self.level, self.top, super::temperature()))?;
        }
        self.since_look += 1;
        let addr = self.addr(ib);
        // Set until the GPU has taken it: a failure leaves the outcome open.
        self.lost = true;
        let start = self.bus.now_us();
        let seq = self
            .ready
            .submit(self.bus, self.cp, addr, dwords as u32)
            .map_err(|e| format!("submit: {e:?}"))?;
        self.running = Some((seq, start));
        self.lost = false;
        Ok(())
    }
    fn end(&mut self) -> Result<Duration, String> {
        let (seq, start) = self.running.take().ok_or("nothing was submitted")?;
        self.lost = true;
        loop {
            let passed = self
                .ready
                .passed(self.bus, self.cp, seq)
                .map_err(|e| format!("fence: {e:?}"))?;
            let took = self.bus.now_us().saturating_sub(start);
            if passed {
                self.bus.barrier();
                self.lost = false;
                return Ok(Duration::from_micros(took));
            }
            if took > TIMEOUT_US {
                return Err("no completion within a second".into());
            }
            core::hint::spin_loop();
        }
    }
    fn zones(&mut self) -> Zones {
        alloc::vec![super::temperature().map(i64::from)]
    }
    fn clock_hz(&self) -> Option<u64> {
        None
    }
    fn max_clock(&mut self, _: bool) -> Result<(), String> {
        Err("the speed is set with `Ready::speed`".into())
    }
    fn now(&mut self) -> Duration {
        Duration::from_micros(self.bus.now_us())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern crate std;

    #[test]
    fn a_hot_gpu_slows_until_it_is_cool() {
        let mut level = 1; // at rest
        for (mc, want) in [
            (50_000, 7),
            (60_000, 7),
            (62_000, 3),
            (60_000, 3),
            (58_000, 7),
            (60_000, 7),
        ] {
            level = pace(level, 7, Some(mc));
            assert_eq!(level, want, "{mc}");
        }
        assert_eq!(pace(1, 1, Some(70_000)), 1);
        assert_eq!(pace(1, 7, None), 7);
    }

    #[test]
    fn an_uncached_copy_takes_exactly_the_words_asked_for() {
        #[repr(align(16))]
        struct Aligned([u32; 160]);
        let from = Aligned(core::array::from_fn(|i| i as u32 + 1));
        for start in 0..5 {
            for to_at in 0..4 {
                for words in [0, 1, 3, 4, 31, 32, 33, 63, 64, 65, 96, 150] {
                    let mut to = [0u32; 160];
                    // SAFETY: both ranges lie in the arrays.
                    unsafe {
                        copy_uncached(
                            from.0.as_ptr().add(start),
                            to.as_mut_ptr().add(to_at),
                            words,
                        );
                    }
                    assert_eq!(to[to_at..to_at + words], from.0[start..start + words]);
                    let outside = to[..to_at].iter().chain(&to[to_at + words..]);
                    assert!(outside.copied().all(|w| w == 0), "{start} {to_at} {words}");
                }
            }
        }
    }

    #[test]
    fn spans_do_not_overlap_and_are_reused() {
        let mut s = Spans::default();
        let a = s.take(1, 4 * PAGE).unwrap();
        let b = s.take(2 * PAGE, 4 * PAGE).unwrap();
        assert_eq!((s.get(a), s.get(b)), ((0, PAGE), (PAGE, 2 * PAGE)));
        assert_eq!(s.take(2 * PAGE, 4 * PAGE), None);
        s.0[a] = None;
        let c = s.take(PAGE, 4 * PAGE).unwrap();
        assert_eq!(s.get(c), (0, PAGE));
        assert_eq!(s.get(a), (0, 0));
    }
}
