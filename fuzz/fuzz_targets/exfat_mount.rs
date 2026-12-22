#![no_main]

use block_device::MemBlockDevice;
use fs_exfat::ExFat;
use libfuzzer_sys::fuzz_target;
use storage_api::FileStore;

const BLOCK_SIZE: u32 = 512;
/// Minimum exFAT volume the image builder emits is 8 MiB; pad the in-memory
/// device to that size and let the fuzz input fill its prefix.
const VOLUME_BYTES: usize = 8 * 1024 * 1024;

fuzz_target!(|data: &[u8]| {
    let mut storage = vec![0u8; VOLUME_BYTES];
    let n = data.len().min(VOLUME_BYTES);
    storage[..n].copy_from_slice(&data[..n]);
    let mut device = MemBlockDevice::new(&mut storage, BLOCK_SIZE);
    device.set_read_only(true);
    let Ok(mut fs) = ExFat::mount(device) else {
        return;
    };
    if let Ok(entries) = fs.list("") {
        for entry in entries.iter().take(16) {
            if entry.is_dir {
                if let Ok(sub) = fs.list(&entry.name) {
                    for child in sub.iter().take(16) {
                        if !child.is_dir {
                            let _ = fs.size(&format!("{}/{}", entry.name, child.name));
                        }
                    }
                }
            } else {
                let path = entry.name.clone();
                let _ = fs.size(&path);
                let mut buf = [0u8; 256];
                let _ = fs.read_at(&path, 0, &mut buf);
                let _ = fs.read_at(&path, entry.size.saturating_sub(1), &mut buf);
            }
        }
    }
    let _ = fs.info();
});
