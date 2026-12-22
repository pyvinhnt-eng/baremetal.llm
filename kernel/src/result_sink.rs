//! Kernel `ResultSink` implementations.
//!
//! `SerialResultSink` emits a framed, length+CRC32-checked result over the
//! PL011 UART (QEMU `virt`). The guest can only know the frame was written
//! to the UART, never that the host saved it, so the status wording is
//! "sent via serial (...)" and the host verifies/extracts it with
//! `tools/qemu-extract-results.py`.
//!
//! Physical hardware has no verified export transport yet; the corresponding
//! sink reports unavailable and returns `false` so the UI shows a failure
//! instead of claiming a save.
//!
//! OWNER: Agent E.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use benchmark::result_frame;
use platform_api::{BootEnvironment, ResultSink};

/// Serial-framed sink (QEMU `virt` UART).
#[derive(Debug, Default)]
pub struct SerialResultSink {
    status: String,
}

impl SerialResultSink {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ResultSink for SerialResultSink {
    fn export(&mut self, name: &str, data: &[u8]) -> bool {
        match result_frame::encode(name, data) {
            Ok(frame) => {
                crate::print!("{}", frame);
                self.status = format!(
                    "sent via serial ({} bytes, crc32=0x{:08x})",
                    data.len(),
                    result_frame::crc32(data)
                );
                true
            }
            Err(_) => {
                self.status = String::from("failed: invalid result name");
                false
            }
        }
    }

    fn last_export_status(&self) -> Option<&str> {
        if self.status.is_empty() {
            None
        } else {
            Some(self.status.as_str())
        }
    }
}

/// Sink used where no verified export transport exists (physical hardware).
#[derive(Debug, Default)]
pub struct UnavailableResultSink;

impl ResultSink for UnavailableResultSink {
    fn export(&mut self, _name: &str, _data: &[u8]) -> bool {
        false
    }

    fn last_export_status(&self) -> Option<&str> {
        Some("unavailable (no verified export transport)")
    }
}

/// Selects the result sink from the actual boot environment: serial framing
/// only on QEMU `virt`; everything else (including physical bare metal)
/// reports unavailable.
pub fn for_boot_env(boot_env: BootEnvironment) -> Box<dyn ResultSink> {
    match boot_env {
        BootEnvironment::QemuVirt => Box::new(SerialResultSink::new()),
        _ => Box::new(UnavailableResultSink),
    }
}
