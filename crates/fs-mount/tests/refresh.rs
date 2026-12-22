use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use block_device::{check_request, BlockDevice, BlockError, BlockInfo, Lba};
use fs_mount::{mount_auto, FsKind};
use storage_api::FileStore;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "bmllm-fs-mount-refresh-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct SharedBlockDevice {
    bytes: Arc<Mutex<Vec<u8>>>,
}

impl SharedBlockDevice {
    fn new(bytes: Vec<u8>) -> (Self, Arc<Mutex<Vec<u8>>>) {
        let shared = Arc::new(Mutex::new(bytes));
        (
            Self {
                bytes: Arc::clone(&shared),
            },
            shared,
        )
    }

    fn replace(shared: &Arc<Mutex<Vec<u8>>>, new_bytes: &[u8]) {
        let mut guard = shared.lock().unwrap();
        assert_eq!(guard.len(), new_bytes.len(), "image sizes must match");
        guard.copy_from_slice(new_bytes);
    }
}

impl BlockDevice for SharedBlockDevice {
    fn info(&self) -> BlockInfo {
        let len = self.bytes.lock().unwrap().len();
        BlockInfo {
            block_size: 512,
            block_count: (len / 512) as Lba,
            read_only: false,
        }
    }

    fn read_blocks(&mut self, lba: Lba, buf: &mut [u8]) -> Result<(), BlockError> {
        let info = self.info();
        check_request(&info, lba, buf.len())?;
        let data = self.bytes.lock().unwrap();
        let off = lba as usize * 512;
        buf.copy_from_slice(&data[off..off + buf.len()]);
        Ok(())
    }

    fn write_blocks(&mut self, lba: Lba, buf: &[u8]) -> Result<(), BlockError> {
        let info = self.info();
        check_request(&info, lba, buf.len())?;
        let mut data = self.bytes.lock().unwrap();
        let off = lba as usize * 512;
        data[off..off + buf.len()].copy_from_slice(buf);
        Ok(())
    }
}

fn same_size_payload(tag: u8, len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| tag.wrapping_add((i as u8).wrapping_mul(31)))
        .collect()
}

#[test]
fn anyfs_refresh_forwards_fat32_same_size_replacement() {
    let dir = temp_dir("fat32");
    let old_payload = same_size_payload(0x11, 4096);
    let new_payload = same_size_payload(0x22, 4096);
    assert_eq!(old_payload.len(), new_payload.len());
    assert_ne!(old_payload, new_payload);

    let old_path = dir.join("old.bin");
    let new_path = dir.join("new.bin");
    fs::write(&old_path, &old_payload).unwrap();
    fs::write(&new_path, &new_payload).unwrap();
    let old_image = dir.join("old.raw");
    let new_image = dir.join("new.raw");
    let files = vec![(old_path, "models/model.bin".to_string())];
    mkdisk::build_image(&old_image, Some(40), &files).unwrap();
    // The replacement is fragmented so stale FAT caches or read cursors
    // following the old chain would return the wrong bytes without refresh.
    let files = vec![(new_path, "models/model.bin".to_string())];
    mkdisk::build_image_with_fragmented(&new_image, Some(40), &files, &["models/model.bin"])
        .unwrap();
    let old_bytes = fs::read(&old_image).unwrap();
    let new_bytes = fs::read(&new_image).unwrap();
    assert_eq!(old_bytes.len(), new_bytes.len());

    let (device, shared) = SharedBlockDevice::new(old_bytes);
    let mut fs = mount_auto(device).unwrap();
    assert_eq!(fs.kind(), FsKind::Fat32);
    assert_eq!(fs.read_all("models/model.bin").unwrap(), old_payload);

    SharedBlockDevice::replace(&shared, &new_bytes);
    fs.refresh().unwrap();
    assert_eq!(fs.read_all("models/model.bin").unwrap(), new_payload);

    let _ = fs.into_device();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn anyfs_refresh_forwards_exfat_same_size_replacement() {
    let dir = temp_dir("exfat");
    let old_payload = same_size_payload(0x33, 8192);
    let new_payload = same_size_payload(0x44, 8192);
    assert_eq!(old_payload.len(), new_payload.len());
    assert_ne!(old_payload, new_payload);

    let old_path = dir.join("old.bin");
    let new_path = dir.join("new.bin");
    fs::write(&old_path, &old_payload).unwrap();
    fs::write(&new_path, &new_payload).unwrap();
    let old_image = dir.join("old.raw");
    let new_image = dir.join("new.raw");
    let files = vec![(old_path, "models/model.bin".to_string())];
    mkdisk::build_exfat_image(&old_image, Some(8), &files).unwrap();
    // The replacement is fragmented so stale FAT caches, validated chains or
    // read cursors following the old layout would return the wrong bytes.
    let files = vec![(new_path, "models/model.bin".to_string())];
    mkdisk::build_exfat_image_with_fragmented(&new_image, Some(8), &files, &["models/model.bin"])
        .unwrap();
    let old_bytes = fs::read(&old_image).unwrap();
    let new_bytes = fs::read(&new_image).unwrap();
    assert_eq!(old_bytes.len(), new_bytes.len());

    let (device, shared) = SharedBlockDevice::new(old_bytes);
    let mut fs = mount_auto(device).unwrap();
    assert_eq!(fs.kind(), FsKind::ExFat);
    assert_eq!(fs.read_all("models/model.bin").unwrap(), old_payload);

    SharedBlockDevice::replace(&shared, &new_bytes);
    fs.refresh().unwrap();
    assert_eq!(fs.read_all("models/model.bin").unwrap(), new_payload);

    let _ = fs.into_device();
    let _ = fs::remove_dir_all(&dir);
}
