//! Platform-independent input drivers for baremetal.llm.
//!
//! * [`fdt`] - bounded flattened-device-tree scan for `virtio,mmio` slots.
//! * [`virtio_input`] - QEMU `virt` virtio-mmio v2 input driver (keyboard and
//!   absolute tablet/touch emulation), polled event queue, event decoding.
//! * [`ft3658u`] - FocalTech FT3658U touchscreen driver (Xiaomi POCO F3),
//!   report-read path behind an SPI bus trait, bounded init sequence.
//! * [`ring`] / [`sampler`] - interrupt-side touch sampling into a lock-free
//!   ring.
//! * [`alioth`] - wiring of the FT3658U to the SM8250 GENI SPI/TLMM drivers.
//!
//! This crate is `no_std`, performs no allocation, and contains only the
//! `unsafe` documented in `docs/unsafe-inventory.md`. MMIO `unsafe` blocks
//! assume an identity-mapped, device-mapped window supplied by the caller;
//! DMA memory must be physically contiguous and identity-mapped.

#![no_std]

#[cfg(test)]
extern crate std;

pub mod alioth;
pub mod fdt;
pub mod ft3658u;
pub mod ring;
pub mod sampler;
pub mod touch_init;
pub mod virtio_input;
