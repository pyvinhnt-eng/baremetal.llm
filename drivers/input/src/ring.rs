//! Lock-free single-writer / single-reader ring for touch events.
//!
//! The writer is the timer interrupt that reads the controller; the reader is
//! the UI loop, on another core or (with `bmllm.main=0`) the very code the
//! interrupt preempted. Neither side ever waits.
//!
//! Each slot is two relaxed atomics. The writer fills a slot and then
//! publishes it with a release store of `head`; the reader acquires `head`
//! before looking, and releases `tail` only after it has copied the slot out,
//! which the writer acquires before reusing it.
//!
//! When the reader falls behind, Move events are refused once the ring is half
//! full, so that the other half stays free for Down and Up.

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use platform_api::{InputEvent, TouchPhase};

struct Slot {
    t_ns: AtomicU64,
    word: AtomicU64,
}

impl Slot {
    const fn new() -> Self {
        Self {
            t_ns: AtomicU64::new(0),
            word: AtomicU64::new(0),
        }
    }
}

/// Ring of `N` touch events (`N` must be a power of two).
pub struct TouchRing<const N: usize> {
    slots: [Slot; N],
    /// Events published so far (writer), wrapping.
    head: AtomicU32,
    /// Events consumed so far (reader), wrapping.
    tail: AtomicU32,
    dropped_moves: AtomicU32,
}

fn pack(slot: u8, phase: TouchPhase, x: u32, y: u32) -> u64 {
    let phase = match phase {
        TouchPhase::Down => 0u64,
        TouchPhase::Move => 1,
        TouchPhase::Up => 2,
    };
    (x.min(0xFF_FFFF) as u64)
        | ((y.min(0xFF_FFFF) as u64) << 24)
        | ((slot as u64) << 48)
        | (phase << 56)
}

fn unpack(word: u64, t_ns: u64) -> InputEvent {
    let phase = match word >> 56 {
        0 => TouchPhase::Down,
        1 => TouchPhase::Move,
        _ => TouchPhase::Up,
    };
    InputEvent::Touch {
        slot: (word >> 48) as u8,
        phase,
        x: (word & 0xFF_FFFF) as u32,
        y: ((word >> 24) & 0xFF_FFFF) as u32,
        t_ns,
    }
}

impl<const N: usize> TouchRing<N> {
    pub const fn new() -> Self {
        assert!(N.is_power_of_two() && N >= 4);
        Self {
            slots: [const { Slot::new() }; N],
            head: AtomicU32::new(0),
            tail: AtomicU32::new(0),
            dropped_moves: AtomicU32::new(0),
        }
    }

    /// Writer side. Returns `false` if the event was not stored: a Move with
    /// the ring half full (counted), or any event with the ring full. Events
    /// other than touches are not stored either.
    pub fn push(&self, event: InputEvent) -> bool {
        let InputEvent::Touch {
            slot,
            phase,
            x,
            y,
            t_ns,
        } = event
        else {
            return false;
        };
        let head = self.head.load(Ordering::Relaxed);
        let used = head.wrapping_sub(self.tail.load(Ordering::Acquire)) as usize;
        if phase == TouchPhase::Move && used >= N / 2 {
            self.dropped_moves.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        if used >= N {
            return false;
        }
        let cell = &self.slots[head as usize % N];
        cell.t_ns.store(t_ns, Ordering::Relaxed);
        cell.word.store(pack(slot, phase, x, y), Ordering::Relaxed);
        self.head.store(head.wrapping_add(1), Ordering::Release);
        true
    }

    /// Reader side: events waiting.
    pub fn len(&self) -> usize {
        self.head
            .load(Ordering::Acquire)
            .wrapping_sub(self.tail.load(Ordering::Relaxed)) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Reader side: the `index`-th waiting event, left in place.
    pub fn peek(&self, index: usize) -> Option<InputEvent> {
        if index >= self.len() {
            return None;
        }
        let at = self.tail.load(Ordering::Relaxed).wrapping_add(index as u32);
        let cell = &self.slots[at as usize % N];
        Some(unpack(
            cell.word.load(Ordering::Relaxed),
            cell.t_ns.load(Ordering::Relaxed),
        ))
    }

    /// Reader side: takes the oldest event.
    pub fn pop(&self) -> Option<InputEvent> {
        let event = self.peek(0)?;
        let tail = self.tail.load(Ordering::Relaxed);
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        Some(event)
    }

    pub fn dropped_moves(&self) -> u32 {
        self.dropped_moves.load(Ordering::Relaxed)
    }
}

impl<const N: usize> core::fmt::Debug for TouchRing<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("TouchRing")
            .field("capacity", &N)
            .field("len", &self.len())
            .finish_non_exhaustive()
    }
}

impl<const N: usize> Default for TouchRing<N> {
    fn default() -> Self {
        Self::new()
    }
}
