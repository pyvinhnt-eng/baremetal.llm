//! Running offline-compiled Adreno packages: the [`gpu::Device`] trait a
//! platform implements, package loading, batching, limits and heat. No
//! operating system, no MMIO and no `unsafe`; a bare-metal device implements
//! the same trait as Android's KGSL one (`crates/kgsl`).
#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]

pub mod gpu;
pub mod heat;
pub mod store;
#[cfg(feature = "vectors")]
pub mod vectors;
