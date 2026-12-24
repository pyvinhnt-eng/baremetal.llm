//! The A650 through Android's KGSL driver: the ioctls behind
//! `gpu_runner::gpu::Device`. The runner, packages and heat limits are
//! `crates/gpu-runner`'s, re-exported here; used by `tools/kgsl-run` and
//! `crates/gpu-offload`.

#[cfg(all(unix, target_pointer_width = "64"))]
pub mod device;
pub use gpu_runner::{gpu, heat};
