//! OUNPU-enabled bare-metal kernel image variant binary (K4).
//!
//! Links the shared `bmllm_kernel` library and supplies the link-time
//! accelerator factory returning the OUNPU f32 CPU-kernel adapter. The
//! default `kernel/` manifest and lock never name OUNPU or this crate.

#![no_std]
#![no_main]

extern crate alloc;
extern crate bmllm_kernel as _;

use alloc::boxed::Box;

use bmllm_kernel::{AcceleratorFactoryResult, AcceleratorHook};
use ounpu_kernel_adapter::{OunpuCpuBackend, WorkerPoolTaskPool, KERNEL_MATMUL_F32_PREPARED};

#[no_mangle]
pub extern "Rust" fn bmllm_accelerator_factory(
    workers: &'static dyn platform_api::WorkerPool,
) -> AcceleratorFactoryResult {
    let backend = OunpuCpuBackend::new(WorkerPoolTaskPool::new(workers));
    Some(AcceleratorHook {
        backend: Box::new(backend),
        kernel_id: KERNEL_MATMUL_F32_PREPARED,
    })
}
