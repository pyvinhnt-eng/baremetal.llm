//! Fixed-capacity byte ring used by the DWC3 driver for console TX
//! (drop-oldest) and USB RX (drop-newest). Pure logic, host-testable.
//!
/// Small byte ring for console TX (drop-oldest) and USB RX (drop-newest).
#[derive(Debug)]
pub struct ByteRing<const N: usize> {
    buf: [u8; N],
    head: usize,
    len: usize,
}

impl<const N: usize> Default for ByteRing<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> ByteRing<N> {
    pub const fn new() -> Self {
        Self {
            buf: [0; N],
            head: 0,
            len: 0,
        }
    }

    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Append one byte, dropping the oldest byte when the ring is full.
    /// Returns `true` when a byte was dropped.
    pub fn push_drop_oldest(&mut self, byte: u8) -> bool {
        if N == 0 {
            return true;
        }
        let mut dropped = false;
        if self.len == N {
            self.head = (self.head + 1) % N;
            self.len -= 1;
            dropped = true;
        }
        let tail = (self.head + self.len) % N;
        self.buf[tail] = byte;
        self.len += 1;
        dropped
    }

    /// Append one byte, dropping the new byte when full (returns false).
    pub fn push_drop_newest(&mut self, byte: u8) -> bool {
        if self.len == N {
            return false;
        }
        let tail = (self.head + self.len) % N;
        self.buf[tail] = byte;
        self.len += 1;
        true
    }

    pub fn pop(&mut self) -> Option<u8> {
        if self.len == 0 {
            return None;
        }
        let byte = self.buf[self.head];
        self.head = (self.head + 1) % N;
        self.len -= 1;
        Some(byte)
    }

    pub fn take_into(&mut self, n: usize, out: &mut [u8]) -> usize {
        let count = n.min(self.len).min(out.len());
        for slot in out.iter_mut().take(count) {
            if let Some(byte) = self.pop() {
                *slot = byte;
            }
        }
        count
    }
}
