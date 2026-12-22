//! Fixed-capacity input event queue (no allocation on push).
//!
//! Overflow policy
//! ---------------
//! The queue never allocates and holds at most `N` events. When a push
//! arrives at a full queue:
//!
//! 1. The oldest `Touch { phase: Move, .. }` is evicted to make room, so the
//!    newest motion always survives. Down/Up events are never chosen for
//!    eviction while any Move is queued.
//! 2. If there is no Move, the oldest key event is evicted (key input is
//!    secondary, see `hwkeys`).
//! 3. If the queue holds only touch Down/Up events, an incoming Move is
//!    dropped; an incoming Down/Up is also dropped and counted in `dropped()`
//!    because there is nowhere to put it. Sizing `N` well above the maximum
//!    burst of simultaneous contacts (the QEMU build uses 64) keeps this
//!    unreachable in practice.
//!
//! Events are stored in insertion order and returned FIFO by `pop`.

use platform_api::{InputEvent, TouchPhase};

/// Outcome of a `push` into a full queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushResult {
    /// Event was appended without discarding anything.
    Enqueued,
    /// A queued Move (or key, see module docs) was evicted for the new event.
    Evicted,
    /// The new event was discarded because nothing droppable was queued.
    Dropped,
}

/// Fixed-capacity FIFO of `InputEvent`s.
#[derive(Clone, Debug)]
pub struct EventQueue<const N: usize> {
    slots: [Option<InputEvent>; N],
    head: usize,
    len: usize,
    dropped: u64,
}

impl<const N: usize> Default for EventQueue<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> EventQueue<N> {
    pub fn new() -> Self {
        assert!(N > 0, "EventQueue capacity must be non-zero");
        Self {
            slots: [None; N],
            head: 0,
            len: 0,
            dropped: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        N
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Number of pushes rejected because the queue had no evictable event.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    pub fn clear(&mut self) {
        for slot in self.slots.iter_mut() {
            *slot = None;
        }
        self.head = 0;
        self.len = 0;
    }

    fn physical(&self, logical: usize) -> usize {
        (self.head + logical) % N
    }

    fn remove_logical(&mut self, logical: usize) {
        let mut i = logical;
        while i + 1 < self.len {
            let next = self.physical(i + 1);
            let cur = self.physical(i);
            self.slots[cur] = self.slots[next];
            i += 1;
        }
        let last = self.physical(self.len - 1);
        self.slots[last] = None;
        self.len -= 1;
    }

    /// Finds the oldest queued event matching `pred`.
    fn find_oldest(&self, pred: impl Fn(&InputEvent) -> bool) -> Option<usize> {
        (0..self.len).find(|&i| self.slots[self.physical(i)].is_some_and(|e| pred(&e)))
    }

    fn is_move(ev: &InputEvent) -> bool {
        matches!(
            ev,
            InputEvent::Touch {
                phase: TouchPhase::Move,
                ..
            }
        )
    }

    fn is_key(ev: &InputEvent) -> bool {
        matches!(ev, InputEvent::Key { .. })
    }

    /// Appends `ev`, applying the documented overflow policy when full.
    pub fn push(&mut self, ev: InputEvent) -> PushResult {
        if self.len < N {
            let idx = self.physical(self.len);
            self.slots[idx] = Some(ev);
            self.len += 1;
            return PushResult::Enqueued;
        }

        if let Some(pos) = self.find_oldest(Self::is_move) {
            self.remove_logical(pos);
            let idx = self.physical(self.len);
            self.slots[idx] = Some(ev);
            self.len += 1;
            return PushResult::Evicted;
        }

        if let Some(pos) = self.find_oldest(Self::is_key) {
            self.remove_logical(pos);
            let idx = self.physical(self.len);
            self.slots[idx] = Some(ev);
            self.len += 1;
            return PushResult::Evicted;
        }

        self.dropped = self.dropped.saturating_add(1);
        PushResult::Dropped
    }

    /// Removes and returns the oldest event.
    pub fn pop(&mut self) -> Option<InputEvent> {
        if self.len == 0 {
            return None;
        }
        let ev = self.slots[self.head].take();
        self.head = (self.head + 1) % N;
        self.len -= 1;
        ev
    }

    /// Peeks at the oldest event without removing it.
    pub fn peek(&self) -> Option<InputEvent> {
        if self.len == 0 {
            None
        } else {
            self.slots[self.head]
        }
    }

    /// Iterates oldest to newest.
    pub fn iter(&self) -> impl Iterator<Item = InputEvent> + '_ {
        (0..self.len).filter_map(move |i| self.slots[self.physical(i)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use platform_api::Key;

    fn t(phase: TouchPhase, x: u32, t_ns: u64) -> InputEvent {
        InputEvent::Touch {
            slot: 0,
            phase,
            x,
            y: 0,
            t_ns,
        }
    }

    fn k(key: Key, pressed: bool, t_ns: u64) -> InputEvent {
        InputEvent::Key { key, pressed, t_ns }
    }

    #[test]
    fn fifo_order_and_wraparound() {
        let mut q: EventQueue<4> = EventQueue::new();
        assert!(q.is_empty());
        for i in 0..3 {
            assert_eq!(
                q.push(t(TouchPhase::Move, i, i as u64)),
                PushResult::Enqueued
            );
        }
        assert_eq!(q.pop(), Some(t(TouchPhase::Move, 0, 0)));
        assert_eq!(q.pop(), Some(t(TouchPhase::Move, 1, 1)));
        // Wrap: head is now 2; push two more to fill and wrap.
        assert_eq!(q.push(t(TouchPhase::Move, 3, 3)), PushResult::Enqueued);
        assert_eq!(q.push(t(TouchPhase::Move, 4, 4)), PushResult::Enqueued);
        assert_eq!(q.len(), 3);
        assert_eq!(q.push(t(TouchPhase::Move, 5, 5)), PushResult::Enqueued);
        assert_eq!(q.len(), 4);
        let got: alloc::vec::Vec<_> = q.iter().collect();
        assert_eq!(
            got,
            alloc::vec![
                t(TouchPhase::Move, 2, 2),
                t(TouchPhase::Move, 3, 3),
                t(TouchPhase::Move, 4, 4),
                t(TouchPhase::Move, 5, 5),
            ]
        );
    }

    #[test]
    fn full_queue_evicts_oldest_move_and_keeps_down_up() {
        let mut q: EventQueue<4> = EventQueue::new();
        let down = t(TouchPhase::Down, 100, 1);
        let up = t(TouchPhase::Up, 100, 2);
        assert_eq!(q.push(down), PushResult::Enqueued);
        assert_eq!(q.push(t(TouchPhase::Move, 10, 3)), PushResult::Enqueued);
        assert_eq!(q.push(t(TouchPhase::Move, 11, 4)), PushResult::Enqueued);
        assert_eq!(q.push(up), PushResult::Enqueued);
        // Queue is [down, move10, move11, up]. A new move evicts move10.
        let new_move = t(TouchPhase::Move, 12, 5);
        assert_eq!(q.push(new_move), PushResult::Evicted);
        let got: alloc::vec::Vec<_> = q.iter().collect();
        assert_eq!(
            got,
            alloc::vec![down, t(TouchPhase::Move, 11, 4), up, new_move]
        );
        // A new down evicts move11, never the earlier down/up.
        let down2 = t(TouchPhase::Down, 200, 6);
        assert_eq!(q.push(down2), PushResult::Evicted);
        let got: alloc::vec::Vec<_> = q.iter().collect();
        assert_eq!(got, alloc::vec![down, up, new_move, down2]);
    }

    #[test]
    fn never_evicts_touch_transitions_for_moves() {
        let mut q: EventQueue<3> = EventQueue::new();
        let d = t(TouchPhase::Down, 1, 1);
        let u = t(TouchPhase::Up, 1, 2);
        let d2 = t(TouchPhase::Down, 2, 3);
        assert_eq!(q.push(d), PushResult::Enqueued);
        assert_eq!(q.push(u), PushResult::Enqueued);
        assert_eq!(q.push(d2), PushResult::Enqueued);
        // No Move to evict: incoming Move is dropped, Down/Up stay.
        let m = t(TouchPhase::Move, 9, 4);
        assert_eq!(q.push(m), PushResult::Dropped);
        assert_eq!(q.dropped(), 1);
        let got: alloc::vec::Vec<_> = q.iter().collect();
        assert_eq!(got, alloc::vec![d, u, d2]);
    }

    #[test]
    fn key_events_are_evicted_before_touch_transitions() {
        let mut q: EventQueue<2> = EventQueue::new();
        let key = k(Key::VolumeUp, true, 1);
        let down = t(TouchPhase::Down, 5, 2);
        assert_eq!(q.push(key), PushResult::Enqueued);
        assert_eq!(q.push(down), PushResult::Enqueued);
        let up = t(TouchPhase::Up, 5, 3);
        assert_eq!(q.push(up), PushResult::Evicted);
        let got: alloc::vec::Vec<_> = q.iter().collect();
        assert_eq!(got, alloc::vec![down, up]);
    }

    #[test]
    fn wrap_after_partial_drain_keeps_order() {
        let mut q: EventQueue<3> = EventQueue::new();
        for i in 0..3u32 {
            q.push(t(TouchPhase::Move, i, i as u64));
        }
        assert!(q.pop().is_some());
        assert_eq!(q.push(t(TouchPhase::Move, 3, 3)), PushResult::Enqueued);
        // Full: [1,2,3]; push 4 evicts 1 (oldest Move).
        assert_eq!(q.push(t(TouchPhase::Move, 4, 4)), PushResult::Evicted);
        let got: alloc::vec::Vec<_> = q.iter().collect();
        assert_eq!(
            got,
            alloc::vec![
                t(TouchPhase::Move, 2, 2),
                t(TouchPhase::Move, 3, 3),
                t(TouchPhase::Move, 4, 4)
            ]
        );
        assert_eq!(q.pop(), Some(t(TouchPhase::Move, 2, 2)));
        assert_eq!(q.pop(), Some(t(TouchPhase::Move, 3, 3)));
        assert_eq!(q.pop(), Some(t(TouchPhase::Move, 4, 4)));
        assert!(q.pop().is_none());
    }

    #[test]
    fn clear_resets_state() {
        let mut q: EventQueue<2> = EventQueue::new();
        q.push(t(TouchPhase::Move, 0, 0));
        q.push(t(TouchPhase::Move, 1, 1));
        q.clear();
        assert!(q.is_empty());
        assert_eq!(q.len(), 0);
        assert_eq!(q.peek(), None);
        assert_eq!(q.push(t(TouchPhase::Down, 7, 7)), PushResult::Enqueued);
    }
}
