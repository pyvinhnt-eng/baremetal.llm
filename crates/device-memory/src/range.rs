//! Fixed-capacity first-fit range allocator, used for physical pages and IOVA.

use crate::MemError;

/// Allocates non-overlapping sub-ranges of `[base, base + len)`; at most `N`
/// live at once. No heap.
///
/// A range may ask for a guard: two ranges are kept at least the larger of
/// their two guards apart.
#[derive(Clone, Debug)]
pub struct RangeAllocator<const N: usize> {
    base: u64,
    end: u64,
    /// Sorted by start; the first `count` are live.
    used: [Used; N],
    count: usize,
}

#[derive(Clone, Copy, Debug)]
struct Used {
    start: u64,
    len: u64,
    guard: u64,
}

impl<const N: usize> RangeAllocator<N> {
    pub fn new(base: u64, len: u64) -> Result<Self, MemError> {
        let end = base.checked_add(len).ok_or(MemError::Overflow)?;
        let none = Used {
            start: 0,
            len: 0,
            guard: 0,
        };
        Ok(Self {
            base,
            end,
            used: [none; N],
            count: 0,
        })
    }

    fn insert(&mut self, index: usize, used: Used) {
        self.used.copy_within(index..self.count, index + 1);
        self.used[index] = used;
        self.count += 1;
    }

    /// Lowest free start aligned to `align` with `size` bytes available.
    pub fn alloc(&mut self, size: u64, align: u64) -> Result<u64, MemError> {
        self.alloc_guarded(size, align, 0)
    }

    /// Like [`Self::alloc`], keeping `guard` bytes free before and after. The
    /// trailing guard must also lie inside the window.
    pub fn alloc_guarded(&mut self, size: u64, align: u64, guard: u64) -> Result<u64, MemError> {
        if size == 0 || !align.is_power_of_two() {
            return Err(MemError::Invalid);
        }
        if self.count == N {
            return Err(MemError::Exhausted);
        }
        for index in 0..=self.count {
            let low = match index.checked_sub(1) {
                Some(p) => {
                    let prev = self.used[p];
                    (prev.start + prev.len).checked_add(guard.max(prev.guard))
                }
                None => Some(self.base),
            };
            let high = if index == self.count {
                self.end.checked_sub(guard)
            } else {
                let next = self.used[index];
                next.start.checked_sub(guard.max(next.guard))
            };
            let start = low.and_then(|l| l.checked_next_multiple_of(align));
            if let (Some(start), Some(high)) = (start, high) {
                if start <= high && size <= high - start {
                    self.insert(
                        index,
                        Used {
                            start,
                            len: size,
                            guard,
                        },
                    );
                    return Ok(start);
                }
            }
        }
        Err(MemError::OutOfMemory)
    }

    /// Takes exactly `[start, start + size)`, without a guard of its own. It
    /// may touch other such ranges but not another range's guard.
    pub fn alloc_at(&mut self, start: u64, size: u64) -> Result<(), MemError> {
        if size == 0 {
            return Err(MemError::Invalid);
        }
        let end = start.checked_add(size).ok_or(MemError::Overflow)?;
        if start < self.base || end > self.end {
            return Err(MemError::OutOfBounds);
        }
        let index = self.used[..self.count]
            .iter()
            .position(|u| u.start >= start)
            .unwrap_or(self.count);
        if let Some(p) = index.checked_sub(1) {
            let prev = self.used[p];
            if (prev.start + prev.len).saturating_add(prev.guard) > start {
                return Err(MemError::Overlap);
            }
        }
        if index < self.count {
            let next = self.used[index];
            if end.saturating_add(next.guard) > next.start {
                return Err(MemError::Overlap);
            }
        }
        if self.count == N {
            return Err(MemError::Exhausted);
        }
        self.insert(
            index,
            Used {
                start,
                len: size,
                guard: 0,
            },
        );
        Ok(())
    }

    /// Releases the range that starts exactly at `start`; returns its length.
    pub fn free(&mut self, start: u64) -> Result<u64, MemError> {
        let index = self.used[..self.count]
            .iter()
            .position(|u| u.start == start)
            .ok_or(MemError::StaleHandle)?;
        let len = self.used[index].len;
        self.used.copy_within(index + 1..self.count, index);
        self.count -= 1;
        Ok(len)
    }

    pub fn live(&self) -> usize {
        self.count
    }

    pub fn used_bytes(&self) -> u64 {
        self.used[..self.count].iter().map(|u| u.len).sum()
    }
}
