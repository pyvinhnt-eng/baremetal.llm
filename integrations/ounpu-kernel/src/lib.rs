//! Bare-metal adapter from baremetal.llm's `AcceleratorBackend` contract to the
//! portable OpenUnifiedNPU CPU kernels ([`ounpu-cpu-kernels`]).
//!
//! This crate lives in its own excluded Cargo workspace
//! (`integrations/ounpu-kernel`), depends on OUNPU only through a pinned git
//! `rev`, and builds for `aarch64-unknown-none` with only the C21-3 portable
//! OUNPU subset (`ounpu-core` with `alloc`, `ounpu-cpu-kernels`). It is
//! `no_std` (+ `alloc`), contains no `unsafe`, and never names
//! `ounpu-backend-cpu` or `openunifiednpu`.
//!
//! The adapter exposes exactly one accelerator operation: `MatMul` with
//! `F32` weights and `F32` activations through the prepared-weight contract
//! ([`backend_api::GraphOp::MatMulPrepared`]). It borrows a
//! [`ounpu_core::platform_services::TaskPool`] for parallel splits; use
//! [`WorkerPoolTaskPool`] over baremetal.llm's `platform_api::WorkerPool` or
//! OUNPU's [`SerialTaskPool`]. Fences are synchronous.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod adapter;

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod host_tests;

pub use adapter::{
    OunpuCpuBackend, OunpuCpuConfig, Provenance, SerialTaskPool, WorkerPoolTaskPool, BACKEND_NAME,
    FENCE_LOG_CAPACITY, KERNEL_MATMUL_F32_PREPARED, KERNEL_PREPARE_WEIGHTS,
};
