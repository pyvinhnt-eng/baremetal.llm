//! Ring buffer bookkeeping and fences. Pure logic over a caller's slice; the
//! caller writes the hardware write pointer and reads the read pointer.

use crate::addr::DeviceAddr;
use crate::pm4::{event, op, type7_header, Pm4Error, Stream};

/// Why the ring refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingError {
    /// Not enough free space now; try again after the GPU advances.
    Full,
    /// The request can never fit this ring.
    TooLarge,
    /// The read pointer or ring size is impossible: treat as a fault.
    Corrupt,
    /// Too many submissions without a fence.
    Busy,
    Pm4(Pm4Error),
}

impl From<Pm4Error> for RingError {
    fn from(e: Pm4Error) -> Self {
        RingError::Pm4(e)
    }
}

/// Dwords of one indirect submission: cache invalidate, indirect buffer,
/// fence event.
pub const SUBMIT_DWORDS: usize = 2 + 4 + 5;

/// Most submissions that may be outstanding at once.
pub const MAX_OUTSTANDING: u32 = 1 << 16;

/// Fence sequence numbers, which wrap at 2^32.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fences {
    issued: u32,
    completed: u32,
}

/// A value that no submission could have written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadFence(pub u32);

/// True when `value` has reached `target`, for numbers less than 2^31 apart.
pub const fn reached(value: u32, target: u32) -> bool {
    value.wrapping_sub(target) < 1 << 31
}

impl Fences {
    /// Start after `seq`, the value now in the fence word.
    pub const fn new(seq: u32) -> Self {
        Fences {
            issued: seq,
            completed: seq,
        }
    }

    pub const fn issued(&self) -> u32 {
        self.issued
    }

    pub const fn completed(&self) -> u32 {
        self.completed
    }

    pub const fn outstanding(&self) -> u32 {
        self.issued.wrapping_sub(self.completed)
    }

    /// The number for the next submission.
    pub fn issue(&mut self) -> Result<u32, RingError> {
        if self.outstanding() >= MAX_OUTSTANDING {
            return Err(RingError::Busy);
        }
        self.issued = self.issued.wrapping_add(1);
        Ok(self.issued)
    }

    /// Record the fence word. It must lie between the last completed and the
    /// last issued number.
    pub fn observe(&mut self, value: u32) -> Result<(), BadFence> {
        if value.wrapping_sub(self.completed) > self.outstanding() {
            return Err(BadFence(value));
        }
        self.completed = value;
        Ok(())
    }

    /// True when submission `seq` has completed.
    pub const fn passed(&self, seq: u32) -> bool {
        reached(self.completed, seq)
    }
}

/// A monotonic clock.
pub trait Clock {
    /// Microseconds since any fixed point.
    fn now_us(&mut self) -> u64;
}

/// Why a wait ended without the fence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitError {
    /// The deadline passed. The GPU may still write memory: quarantine.
    Timeout,
    /// The poll budget ran out before the deadline (a stuck clock).
    ClockStuck,
    /// The fence word holds an impossible value.
    Corrupt(u32),
}

/// Poll `read` until submission `seq` completes, for at most `timeout_us` and
/// `max_polls`.
pub fn wait(
    fences: &mut Fences,
    seq: u32,
    clock: &mut impl Clock,
    mut read: impl FnMut() -> u32,
    timeout_us: u64,
    max_polls: u64,
) -> Result<(), WaitError> {
    let start = clock.now_us();
    for _ in 0..max_polls {
        // Read the time first, so a fence that lands at the deadline is seen.
        let elapsed = clock.now_us().saturating_sub(start);
        let v = read();
        fences.observe(v).map_err(|e| WaitError::Corrupt(e.0))?;
        if fences.passed(seq) {
            return Ok(());
        }
        if elapsed >= timeout_us {
            return Err(WaitError::Timeout);
        }
    }
    Err(WaitError::ClockStuck)
}

/// Write side of the ring. Offsets are dwords. One dword is always left free,
/// so equal read and write pointers mean empty.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    size: u32,
    wptr: u32,
}

impl Ring {
    /// A ring of `size` dwords: a power of two from 16 to 2^20.
    pub const fn new(size: u32) -> Result<Self, RingError> {
        if !size.is_power_of_two() || size < 16 || size > 1 << 20 {
            return Err(RingError::Corrupt);
        }
        Ok(Ring { size, wptr: 0 })
    }

    /// The value for the hardware write pointer.
    pub const fn wptr(&self) -> u32 {
        self.wptr
    }

    pub const fn size(&self) -> u32 {
        self.size
    }

    /// Free dwords, given the hardware read pointer.
    pub const fn free(&self, rptr: u32) -> Result<u32, RingError> {
        if rptr >= self.size {
            return Err(RingError::Corrupt);
        }
        Ok(rptr.wrapping_sub(self.wptr).wrapping_sub(1) & (self.size - 1))
    }

    /// Copy `packets` into the ring. A block that would cross the end is moved
    /// to the start, and the tail is filled with a `CP_NOP`.
    pub fn push(&mut self, mem: &mut [u32], rptr: u32, packets: &[u32]) -> Result<(), RingError> {
        if mem.len() != self.size as usize {
            return Err(RingError::Corrupt);
        }
        self.push_with(rptr, packets, |at, value| {
            if let Some(w) = mem.get_mut(at as usize) {
                *w = value;
            }
        })
    }

    /// [`Ring::push`] for a ring reached through `write(dword index, value)`.
    pub fn push_with(
        &mut self,
        rptr: u32,
        packets: &[u32],
        mut write: impl FnMut(u32, u32),
    ) -> Result<(), RingError> {
        if packets.len() >= self.size as usize {
            return Err(RingError::TooLarge);
        }
        let len = packets.len() as u32;
        if len == 0 {
            return Ok(());
        }
        let tail = self.size - self.wptr;
        let pad = if len > tail { tail } else { 0 };
        if pad + len > self.free(rptr)? {
            // Larger than any state of the ring can hold from this offset.
            return Err(if pad + len >= self.size {
                RingError::TooLarge
            } else {
                RingError::Full
            });
        }
        let mut at = self.wptr;
        if pad > 0 {
            let nop = type7_header(op::NOP, pad as usize - 1)?;
            for i in 0..pad {
                write(at + i, if i == 0 { nop } else { 0 });
            }
            at = 0;
        }
        for (i, &word) in (0u32..).zip(packets) {
            write(at + i, word);
        }
        self.wptr = (at + len) & (self.size - 1);
        Ok(())
    }

    /// Submit an indirect buffer with a fence: the order of the bring-up
    /// document, section 8. Returns the fence number.
    #[allow(clippy::too_many_arguments)]
    pub fn submit(
        &mut self,
        mem: &mut [u32],
        rptr: u32,
        fences: &mut Fences,
        ib: DeviceAddr,
        ib_dwords: u32,
        fence_addr: DeviceAddr,
    ) -> Result<u32, RingError> {
        if mem.len() != self.size as usize {
            return Err(RingError::Corrupt);
        }
        self.submit_with(rptr, fences, ib, ib_dwords, fence_addr, |at, value| {
            if let Some(w) = mem.get_mut(at as usize) {
                *w = value;
            }
        })
    }

    /// [`Ring::submit`] for a ring reached through `write`.
    #[allow(clippy::too_many_arguments)]
    pub fn submit_with(
        &mut self,
        rptr: u32,
        fences: &mut Fences,
        ib: DeviceAddr,
        ib_dwords: u32,
        fence_addr: DeviceAddr,
        write: impl FnMut(u32, u32),
    ) -> Result<u32, RingError> {
        let mut next = *fences;
        let seq = next.issue()?;
        let mut words = [0u32; SUBMIT_DWORDS];
        let mut s = Stream::new(&mut words);
        s.event(event::CACHE_INVALIDATE)?;
        s.indirect_buffer(ib, ib_dwords)?;
        s.event_timestamp(event::CACHE_FLUSH_TS, fence_addr, seq, false)?;
        self.push_with(rptr, s.words(), write)?;
        *fences = next;
        Ok(seq)
    }
}
