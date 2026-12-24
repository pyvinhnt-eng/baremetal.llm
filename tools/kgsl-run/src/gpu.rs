//! The shared runner (`crates/kgsl`), loading rows of this tool's table.

pub use kgsl::gpu::{Device, Loaded, Pool, Runner};

use crate::table::Entry;

pub fn load(entry: &Entry) -> Result<Loaded, String> {
    kgsl::gpu::load(entry.name, entry.package)
}
