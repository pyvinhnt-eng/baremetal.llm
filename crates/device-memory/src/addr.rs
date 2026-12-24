//! Address domains. There are deliberately no conversions between them.

use crate::MemError;

macro_rules! address {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub struct $name(u64);

        impl $name {
            pub const fn new(value: u64) -> Self {
                Self(value)
            }

            /// Raw value, for encoding into a register or descriptor.
            pub const fn get(self) -> u64 {
                self.0
            }

            pub const fn checked_add(self, offset: u64) -> Result<Self, MemError> {
                match self.0.checked_add(offset) {
                    Some(v) => Ok(Self(v)),
                    None => Err(MemError::Overflow),
                }
            }

            pub const fn is_aligned(self, align: u64) -> bool {
                align != 0 && self.0.is_multiple_of(align)
            }
        }
    };
}

address!(CpuVirt, "Address the CPU loads and stores through.");
address!(PhysAddr, "Physical address, as seen behind the SMMU.");
address!(
    Iova,
    "Address a device issues; translated by the SMMU. Never assumed equal to a physical address."
);

/// Half-open physical range, used for memory the pool must never touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysSpan {
    pub base: PhysAddr,
    pub len: u64,
}

impl PhysSpan {
    /// True when the ranges share a byte. A range that would wrap is treated
    /// as overlapping.
    pub fn overlaps(self, other: PhysSpan) -> bool {
        if self.len == 0 || other.len == 0 {
            return false;
        }
        match (
            self.base.get().checked_add(self.len),
            other.base.get().checked_add(other.len),
        ) {
            (Some(a_end), Some(b_end)) => self.base.get() < b_end && other.base.get() < a_end,
            _ => true,
        }
    }
}

/// Rounds `[addr, addr + len)` outwards to cache lines of `line` bytes.
/// Returns `(start, byte_len)`.
pub fn line_span(addr: u64, len: u64, line: u64) -> Result<(u64, u64), MemError> {
    if !line.is_power_of_two() {
        return Err(MemError::Misaligned);
    }
    if len == 0 {
        return Ok((addr, 0));
    }
    let start = addr & !(line - 1);
    let end = addr
        .checked_add(len)
        .and_then(|e| e.checked_next_multiple_of(line))
        .ok_or(MemError::Overflow)?;
    Ok((start, end - start))
}
