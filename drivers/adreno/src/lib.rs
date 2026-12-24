//! Adreno 650 compute command building for a kernel without Linux.
//!
//! Pure logic: no MMIO, no allocation, no `unsafe`. Nothing here touches a
//! GPU; callers own every buffer and every register write.
//!
//! Packet layouts, register offsets and the dispatch order come from Mesa
//! (MIT), commit `fec8830e9c94b1d67f3d8469467d5529fb2978cd`. See
//! `MESA-NOTICE.md` in this crate and `docs/phase26/NATIVE-GPU.md`.
#![no_std]
#![forbid(unsafe_code)]

pub mod a650;
pub mod addr;
pub mod bringup;
pub mod bus;
pub mod descriptor;
pub mod dispatch;
pub mod gmu_fw;
pub mod hfi;
pub mod pas;
pub mod pm4;
pub mod registers;
pub mod ring;
pub mod rpmh;
pub mod smmu;
pub mod state;
pub mod zap;

#[cfg(any(test, feature = "decode"))]
pub mod decode;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_parts;

pub use addr::DeviceAddr;
