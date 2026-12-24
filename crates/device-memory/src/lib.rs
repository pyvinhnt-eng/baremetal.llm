//! Phase 26E: device-memory layer shared by the GPU and the DSP.
//!
//! `no_std`, no `alloc`, no `unsafe`, no register access. Hardware is reached
//! only through [`PlatformMemory`] (CPU access, cache maintenance, barriers)
//! and [`DeviceControl`] (completion, TLB invalidation, reset).
//!
//! See `docs/phase26/DMA-MEMORY.md` for the transfer table. Nothing here has
//! run on hardware.
//!
//! Buffer tokens are move-only, so the common mistakes do not compile.
//!
//! Double free:
//! ```compile_fail
//! # use device_memory::*;
//! fn f<M: PlatformMemory, D: DeviceControl>(p: &mut Pool<M, D, 4, 2, 4>, b: CpuBuffer) {
//!     let _ = p.free(b);
//!     let _ = p.free(b);
//! }
//! ```
//!
//! CPU write while the device owns the buffer:
//! ```compile_fail
//! # use device_memory::*;
//! fn f<M: PlatformMemory, D: DeviceControl>(p: &mut Pool<M, D, 4, 2, 4>, b: CpuBuffer) {
//!     let _d = p.to_device(b, Direction::ToDevice);
//!     let _ = p.write(&b, 0, &[0]);
//! }
//! ```
//!
//! The same shapes without the mistake compile:
//! ```
//! # use device_memory::*;
//! fn f<M: PlatformMemory, D: DeviceControl>(p: &mut Pool<M, D, 4, 2, 4>, b: CpuBuffer) {
//!     let _ = p.write(&b, 0, &[0]);
//!     let _ = p.free(b);
//! }
//! ```
#![no_std]
#![forbid(unsafe_code)]

mod addr;
mod error;
pub mod pagetable;
mod platform;
mod pool;
mod range;

pub use addr::{line_span, CpuVirt, Iova, PhysAddr, PhysSpan};
pub use error::MemError;
pub use pagetable::{MapAttrs, PageTables, Shareability, TableArea};
pub use platform::{Barrier, DeviceControl, FenceStatus, PlatformMemory};
pub use pool::{
    Accounting, CpuBuffer, DeviceBuffer, Direction, Pool, PoolConfig, Refused, Region,
    MAX_FENCE_REFS, MAX_STALLED_POLLS,
};
pub use range::RangeAllocator;

// Shared vocabulary with the accelerator backend contract.
pub use backend_api::{Alignment, BackendError, FenceId, TickClock, Timeout};

/// Translation granule and allocation unit.
pub const PAGE_SIZE: u64 = 4096;
/// Level-2 block size.
pub const BLOCK_SIZE: u64 = 2 * 1024 * 1024;
