#![no_main]

use block_device::MemBlockDevice;
use fs_fat32::Fat32;
use libfuzzer_sys::fuzz_target;
use storage_api::FileStore;

const BLOCK_SIZE: u32 = 512;
/// A valid FAT32 volume needs at least 65,525 clusters (FAT32 minimum), so
/// the in-memory device is padded to 34 MiB and the fuzz input fills its
/// prefix. Trailing clusters stay zero, matching a sparse image.
const VOLUME_BYTES: usize = 34 * 1024 * 1024;

fuzz_target!(|data: &[u8]| {
    // Only this in-memory copy is ever mutated by recovery writes.
    let mut storage = vec![0u8; VOLUME_BYTES];
    let n = data.len().min(VOLUME_BYTES);
    storage[..n].copy_from_slice(&data[..n]);
    let device = MemBlockDevice::new(&mut storage, BLOCK_SIZE);
    let Ok(mut fs) = Fat32::mount(device) else {
        return;
    };
    // Exercise directory traversal and bounded reads so corrupt cluster
    // chains reach the same paths a caller would use.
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
