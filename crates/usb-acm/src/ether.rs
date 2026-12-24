//! Ethernet frames between the CDC-ECM endpoints and the network stack.

use crate::descriptors::{NET_COMM_INTERFACE, NET_FRAME};

/// Room for one frame, a multiple of the bulk packet size.
pub const SLOT: usize = 1536;

/// `NETWORK_CONNECTION`: the link is up, or down.
pub fn link_notice(up: bool) -> [u8; 8] {
    [0xa1, 0x00, u8::from(up), 0, NET_COMM_INTERFACE, 0, 0, 0]
}

/// A queue of whole frames in memory given to it. A frame that finds it full
/// is dropped: TCP sends it again.
#[derive(Debug)]
pub struct FrameQueue<'a> {
    slots: &'a mut [[u8; SLOT]],
    len: &'a mut [u16],
    first: usize,
    count: usize,
    dropped: u32,
}

impl<'a> FrameQueue<'a> {
    pub fn new(slots: &'a mut [[u8; SLOT]], len: &'a mut [u16]) -> Self {
        assert_eq!(slots.len(), len.len());
        Self {
            slots,
            len,
            first: 0,
            count: 0,
            dropped: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn is_full(&self) -> bool {
        self.count == self.slots.len()
    }

    pub fn dropped(&self) -> u32 {
        self.dropped
    }

    /// Add a frame of `len` bytes that `fill` writes. False: there is no room,
    /// or it is no Ethernet frame.
    pub fn push_with(&mut self, len: usize, fill: impl FnOnce(&mut [u8])) -> bool {
        if self.is_full() || !(14..=NET_FRAME).contains(&len) {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        let at = (self.first + self.count) % self.slots.len();
        fill(&mut self.slots[at][..len]);
        self.len[at] = len as u16;
        self.count += 1;
        true
    }

    /// Take the oldest frame.
    pub fn pop_with<R>(&mut self, take: impl FnOnce(&[u8]) -> R) -> Option<R> {
        if self.count == 0 {
            return None;
        }
        let at = self.first;
        self.first = (at + 1) % self.slots.len();
        self.count -= 1;
        Some(take(&self.slots[at][..usize::from(self.len[at])]))
    }

    pub fn clear(&mut self) {
        self.count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_come_out_whole_and_in_order() {
        let (mut slots, mut len) = ([[0; SLOT]; 3], [0; 3]);
        let mut q = FrameQueue::new(&mut slots, &mut len);
        assert_eq!(q.pop_with(|_| ()), None);
        for round in 0..5u8 {
            for i in 0..3u8 {
                assert!(q.push_with(14 + usize::from(i), |b| b.fill(round * 3 + i)));
            }
            assert!(q.is_full());
            assert!(!q.push_with(60, |_| panic!("no room")));
            for i in 0..3u8 {
                let whole = |f: &[u8]| {
                    f.len() == 14 + usize::from(i) && f.iter().all(|&b| b == round * 3 + i)
                };
                assert_eq!(q.pop_with(whole), Some(true));
            }
            assert!(q.is_empty());
        }
        assert_eq!(q.dropped(), 5);
    }

    #[test]
    fn what_is_no_frame_is_dropped() {
        let (mut slots, mut len) = ([[0; SLOT]; 2], [0; 2]);
        let mut q = FrameQueue::new(&mut slots, &mut len);
        for bad in [0, 13, NET_FRAME + 1, SLOT, usize::MAX] {
            assert!(!q.push_with(bad, |_| panic!("filled")));
        }
        assert!(q.push_with(NET_FRAME, |b| b.fill(1)));
        q.clear();
        assert!(q.is_empty() && q.dropped() == 5);
    }
}
