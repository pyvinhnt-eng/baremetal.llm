#![no_main]

use block_device::{BlockDevice, MemBlockDevice};
use gpt::Gpt;
use libfuzzer_sys::fuzz_target;

const BLOCK_SIZE: u32 = 512;

fuzz_target!(|data: &[u8]| {
    let mut storage = data.to_vec();
    let mut device = MemBlockDevice::new(&mut storage, BLOCK_SIZE);
    let _ = device.info();
    if let Ok(g) = Gpt::open_checked(&mut device) {
        let mut name = [0u8; 64];
        for i in 0..g.entry_count().min(128) {
            if let Ok(Some(e)) = g.entry(&mut device, i) {
                let _ = e.block_count();
                let _ = e.name_utf8(&mut name);
                let _ = e.name_matches("boot");
            }
        }
        let _ = g.find_by_name(&mut device, "boot");
    }
    // Also explore the backup-header fallback and unprotected-table path.
    if let Ok(g) = Gpt::open_with(&mut device, false) {
        let _ = g.validate_entries(&mut device);
    }
});
