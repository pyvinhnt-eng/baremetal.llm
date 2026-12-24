//! What the platform and the device driver must provide.
//!
//! The crate assumes the device is **not** cache coherent and that nothing
//! reaches the point of coherency until the matching barrier returns.

use crate::{CpuVirt, FenceId, Timeout};

/// Ordering points. The AArch64 mapping is a requirement on the implementer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Barrier {
    /// Returns once all earlier cache maintenance and stores have completed
    /// for every observer, including the device and its table walker
    /// (AArch64: `dsb sy`; `dsb ish` is not enough for a non-inner-shareable
    /// observer).
    MaintenanceDone,
    /// Orders everything above before the doorbell write that follows
    /// [`crate::Pool::submit`] (AArch64: `dsb sy`).
    BeforeDeviceStart,
    /// Orders the completion observation before any later read of device
    /// output or later invalidate (AArch64: `dsb sy`).
    AfterDeviceDone,
}

/// CPU access to the pool's memory plus cache maintenance.
///
/// Contract: `clean`, `invalidate` and `clean_invalidate` act on every cache
/// line touched by `[va, va + len)`; the crate passes line-rounded ranges or
/// ranges inside memory it owns exclusively.
///
/// * `clean`: dirty lines are written to the point of coherency (`dc cvac`).
/// * `invalidate`: lines are dropped, so later reads come from memory
///   (`dc ivac`). Dirty data in those lines may be lost.
/// * `clean_invalidate`: both (`dc civac`).
///
/// None of them is complete until a [`Barrier`] returns.
pub trait PlatformMemory {
    /// Data cache line size in bytes; a power of two, at most 4096.
    fn line_size(&self) -> u64;
    fn read(&mut self, va: CpuVirt, out: &mut [u8]);
    fn write(&mut self, va: CpuVirt, data: &[u8]);
    fn clean(&mut self, va: CpuVirt, len: u64);
    fn invalidate(&mut self, va: CpuVirt, len: u64);
    fn clean_invalidate(&mut self, va: CpuVirt, len: u64);
    fn barrier(&mut self, kind: Barrier);
}

/// State of a submission as the device driver sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FenceStatus {
    Pending,
    /// The device finished and will not access the buffers of this
    /// submission again. Report this only when that is certain.
    Complete,
    Failed,
}

/// The device-side operations the pool depends on.
pub trait DeviceControl {
    /// Non-blocking.
    fn poll(&mut self, fence: FenceId) -> FenceStatus;

    /// Invalidate every TLB and walk-cache entry of this address space.
    /// `true` only when completion was confirmed within `timeout`.
    fn invalidate_tlb(&mut self, timeout: Timeout) -> bool;

    /// Stop the device. `true` only when it provably issues no further memory
    /// access until new work is submitted.
    fn stop_and_reset(&mut self, timeout: Timeout) -> bool;
}
