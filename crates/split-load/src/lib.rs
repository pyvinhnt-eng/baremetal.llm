//! A model split between CPU memory and GPU buffers, loaded from a GGUF file a
//! piece at a time. `docs/phase26/SPLIT-LOAD.md`.
//!
//! [`layout`] is the one definition of which rows of a matrix the GPU takes and
//! how they are laid out; `crates/gpu-offload` uses the same functions.
//! [`plan`] places every buffer in the memory banks before the weights are
//! read, [`load`] fills them ([`pipeline::load`] on several cores), and
//! [`load::reread`] reads back the rows only the GPU had. No MMIO, no storage writes; the file is read through
//! [`model_store::ReadAt`].
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod layout;
pub mod load;
pub mod pipeline;
pub mod plan;
