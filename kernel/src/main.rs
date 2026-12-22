//! Default baremetal.llm desktop/kernel image binary.
//!
//! All kernel code and the image entry live in library crate `bmllm_kernel`;
//! this binary only links that library and supplies the default link-time
//! accelerator factory returning no backend. An excluded integration image
//! can define the same symbol to supply an accelerator adapter without the
//! default kernel manifest or lock ever naming OUNPU (C21-2).

#![no_std]
#![no_main]

extern crate bmllm_kernel as _;

#[no_mangle]
pub extern "Rust" fn bmllm_accelerator_factory(
    _workers: &'static dyn platform_api::WorkerPool,
) -> bmllm_kernel::AcceleratorFactoryResult {
    None
}
