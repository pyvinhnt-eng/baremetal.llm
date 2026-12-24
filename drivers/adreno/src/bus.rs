//! All hardware access of the bring-up logic goes through [`Bus`]. This crate
//! has no implementation that touches hardware.

/// A register block. The unit of an offset depends on the block, as in the
/// sources: see [`Reg`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Block {
    /// GCC at `0x00100000`; byte offsets.
    Gcc,
    /// GPUCC at `0x03d90000`; byte offsets.
    Gpucc,
    /// GPU SMMU at `0x03da0000`; byte offsets.
    Smmu,
    /// GPU and CP registers; dword offsets from `0x03d00000`.
    Gpu,
    /// GMU registers; dword offsets from the GPU base `0x03d00000`.
    Gmu,
    /// RSCC; dword offsets from `0x03de0000`.
    Rscc,
    /// PDC; dword offsets from `0x0b290000`.
    Pdc,
    /// PDC sequencer; dword offsets from `0x0b490000`.
    PdcSeq,
}

/// One register.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Reg {
    pub block: Block,
    pub offset: u32,
}

/// Shorthand for a [`Reg`].
pub const fn reg(block: Block, offset: u32) -> Reg {
    Reg { block, offset }
}

/// One register write of a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegWrite {
    pub reg: Reg,
    pub value: u32,
}

/// A register condition: `(value & mask) == want`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Condition {
    pub reg: Reg,
    pub mask: u32,
    pub want: u32,
}

impl Condition {
    pub const fn holds(&self, value: u32) -> bool {
        value & self.mask == self.want
    }
}

/// Which address space a memory access is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Space {
    /// An IOVA of the GMU context.
    Gmu,
    /// An IOVA of the GPU context.
    Gpu,
}

/// Hardware access.
pub trait Bus {
    fn read32(&mut self, reg: Reg) -> u32;
    fn write32(&mut self, reg: Reg, value: u32);
    /// Read a word of memory shared with the GMU or GPU. `addr` is in bytes.
    fn mem_read(&mut self, space: Space, addr: u64) -> u32;
    fn mem_write(&mut self, space: Space, addr: u64, value: u32);
    /// Data barrier: earlier memory writes are visible to the device.
    fn barrier(&mut self);
    /// Wait about `us` microseconds. Must return.
    fn delay_us(&mut self, us: u32);
    /// A monotonic clock in microseconds.
    fn now_us(&mut self) -> u64;
}

/// Call `probe` every `step_us` until it returns true. Gives up after
/// `timeout_us` by the clock, or after `timeout_us / step_us + 1` probes if the
/// clock does not move.
pub fn wait_until<B: Bus + ?Sized>(
    bus: &mut B,
    step_us: u32,
    timeout_us: u32,
    mut probe: impl FnMut(&mut B) -> bool,
) -> bool {
    let start = bus.now_us();
    for _ in 0..=timeout_us / step_us.max(1) {
        let late = bus.now_us().saturating_sub(start) >= u64::from(timeout_us);
        if probe(bus) {
            return true;
        }
        if late {
            break;
        }
        bus.delay_us(step_us);
    }
    false
}

/// [`wait_until`] on a register condition.
pub fn poll<B: Bus + ?Sized>(bus: &mut B, c: Condition, step_us: u32, timeout_us: u32) -> bool {
    wait_until(bus, step_us, timeout_us, |b| c.holds(b.read32(c.reg)))
}

/// Read, replace the bits of `mask` with `value`, write.
pub fn modify<B: Bus + ?Sized>(bus: &mut B, reg: Reg, mask: u32, value: u32) {
    let old = bus.read32(reg);
    bus.write32(reg, (old & !mask) | (value & mask));
}
