//! Android adapter from baremetal.llm's `backend_api::AcceleratorBackend`
//! contract to OpenUnifiedNPU's Rust runtime and `Prepared` API.
//!
//! This crate lives in its own excluded Cargo workspace
//! (`integrations/ounpu-android`), depends on OUNPU only through a pinned git
//! `rev` (full SHA, C21-2), and is `std` because OUNPU's runtime and the
//! Android JNI variant are host/Android code. The default backend is OUNPU's
//! CPU backend (`MatMulQ8_0F32`, f32 activations, never SDOT); the optional
//! `vulkan` Cargo feature enables OUNPU's Vulkan backend and its bound device.
//!
//! The adapter advertises only the prepared `MatMul` contract with `Q8_0`
//! weights and f32 activations (`q8_0_f32_activation = true`). Weight
//! preparation and execution delegate to `openunifiednpu::Runtime::prepare`
//! and `Prepared::execute`, carrying the OUNPU backend name and kernel id from
//! its `ExecutionReport` as provenance. Device/Vulkan execution is NOT TESTED
//! in this step (no device); host tests cover the CPU OUNPU backend.

#![deny(unsafe_op_in_unsafe_fn)]

pub mod adapter;

#[cfg(test)]
mod host_tests;
#[cfg(all(test, feature = "ternary"))]
mod ternary_tests;

pub use adapter::{
    OunpuAndroidAdapter, OunpuAndroidConfig, OunpuBackend, Provenance, BACKEND_NAME, CPU_BACKEND,
    KERNEL_OP, VULKAN_BACKEND,
};
