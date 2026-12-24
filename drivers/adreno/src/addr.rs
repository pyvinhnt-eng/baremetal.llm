//! The one address type of this crate.

/// An address in the GPU's address space (an IOVA). Never a CPU pointer.
///
/// Kept as one small newtype so it can be swapped for the IOVA type of a
/// shared device-memory crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceAddr(pub u64);

/// GPU virtual addresses are at most 49 bits: a UBO descriptor holds 17 high
/// bits.
pub const ADDR_LIMIT: u64 = 1 << 49;

impl DeviceAddr {
    /// The raw address.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Low 32 bits.
    pub const fn lo(self) -> u32 {
        self.0 as u32
    }

    /// High 32 bits.
    pub const fn hi(self) -> u32 {
        (self.0 >> 32) as u32
    }

    /// True when the range `[self, self + len)` is non-null, aligned to
    /// `align` (a power of two) and inside the 49-bit space.
    pub const fn valid(self, len: u64, align: u64) -> bool {
        self.0 != 0
            && self.0 & (align - 1) == 0
            && self.0 < ADDR_LIMIT
            && len <= ADDR_LIMIT - self.0
    }
}
