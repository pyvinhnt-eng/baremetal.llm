//! Kernel-side memory breakdown source: image/stacks/page tables (all inside
//! the loaded kernel image range), FDT reserved memory, framebuffer and the
//! live heap free/total counters.

use telemetry::{MemoryBreakdown, MemorySource};

use crate::heap;

/// Measured boot-time kernel memory facts plus live heap stats.
#[derive(Clone, Copy, Debug, Default)]
pub struct QemuMemorySource {
    /// Loaded image `kernel_end - kernel_start` (includes BSS, page tables
    /// and the 8 x 64 KiB exception stacks).
    pub kernel_runtime_bytes: u64,
    /// Sum of DTB `memreserve` and `/reserved-memory` regions.
    pub firmware_reserved_bytes: Option<u64>,
    pub framebuffer_bytes: Option<u64>,
}

impl MemorySource for QemuMemorySource {
    fn fill_memory(&self, out: &mut MemoryBreakdown) {
        out.kernel_runtime_bytes = Some(self.kernel_runtime_bytes);
        if let Some(v) = self.firmware_reserved_bytes {
            out.firmware_reserved_bytes = Some(v);
        }
        if let Some(v) = self.framebuffer_bytes {
            out.framebuffer_bytes = Some(v);
        }
        let stats = heap::stats();
        if stats.initialized {
            out.heap_free_bytes = Some(stats.free_bytes);
            out.heap_total_bytes = Some(stats.total_bytes);
        }
    }
}
