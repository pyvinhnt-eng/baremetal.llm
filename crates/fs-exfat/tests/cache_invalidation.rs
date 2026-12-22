use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use block_device::{check_request, BlockDevice, BlockError, BlockInfo, Lba};
use fs_exfat::ExFat;
use model_store::{inspect_bytes, verify_bytes, InspectLimits, MemoryBudget, ModelCatalog};
use storage_api::FileStore;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bmllm-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn push_str(out: &mut Vec<u8>, value: &str) {
    out.extend_from_slice(&(value.len() as u64).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
}

fn push_kv_str(out: &mut Vec<u8>, key: &str, value: &str) {
    push_str(out, key);
    out.extend_from_slice(&8u32.to_le_bytes());
    push_str(out, value);
}

fn push_kv_u32(out: &mut Vec<u8>, key: &str, value: u32) {
    push_str(out, key);
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_kv_str_array(out: &mut Vec<u8>, key: &str, values: &[&str]) {
    push_str(out, key);
    out.extend_from_slice(&9u32.to_le_bytes());
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&(values.len() as u64).to_le_bytes());
    for value in values {
        push_str(out, value);
    }
}

/// Valid llama GGUF with a caller-chosen same-length name so two files have
/// identical byte length but different metadata and SHA-256.
fn tiny_gguf(name: &str) -> Vec<u8> {
    let mut meta = Vec::new();
    push_kv_str(&mut meta, "general.architecture", "llama");
    push_kv_str(&mut meta, "general.name", name);
    push_kv_str(&mut meta, "tokenizer.ggml.model", "llama");
    let tokens: Vec<String> = (0..64).map(|i| format!("t{i}")).collect();
    let token_refs: Vec<&str> = tokens.iter().map(String::as_str).collect();
    push_kv_str_array(&mut meta, "tokenizer.ggml.tokens", &token_refs);
    push_kv_u32(&mut meta, "llama.embedding_length", 8);
    push_kv_u32(&mut meta, "llama.block_count", 2);
    push_kv_u32(&mut meta, "llama.context_length", 32);
    push_kv_u32(&mut meta, "llama.attention.head_count", 2);
    let kv_count = 8u64;

    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&2u64.to_le_bytes());
    out.extend_from_slice(&kv_count.to_le_bytes());
    out.extend_from_slice(&meta);

    push_str(&mut out, "token_embd.weight");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&8u64.to_le_bytes());
    out.extend_from_slice(&64u64.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());

    push_str(&mut out, "output_norm.weight");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&8u64.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&2048u64.to_le_bytes());

    while out.len() % 32 != 0 {
        out.push(0);
    }
    out.resize(out.len() + 2080, 0);
    out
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
            read_only: true,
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

    fn write_blocks(&mut self, _lba: Lba, _buf: &[u8]) -> Result<(), BlockError> {
        Err(BlockError::ReadOnly)
    }
}

#[test]
fn same_size_replacement_invalidates_caches_and_refreshes_catalog() {
    let dir = temp_dir("fs-exfat-cache-invalidation");
    let old_gguf = tiny_gguf("model-aaa");
    let new_gguf = tiny_gguf("model-bbb");
    assert_eq!(old_gguf.len(), new_gguf.len());
    assert_ne!(old_gguf, new_gguf);

    let old_path = dir.join("old.gguf");
    let new_path = dir.join("new.gguf");
    fs::write(&old_path, &old_gguf).unwrap();
    fs::write(&new_path, &new_gguf).unwrap();
    let old_image = dir.join("old.raw");
    let new_image = dir.join("new.raw");
    let files = vec![(old_path.clone(), "models/model.gguf".to_string())];
    mkdisk::build_exfat_image(&old_image, Some(8), &files).unwrap();
    // Same name and size, but fragmented after replacement: the stale FAT
    // sector cache / validated chain / read cursor from the old contiguous
    // layout would produce the wrong bytes without the refresh.
    let files = vec![(new_path.clone(), "models/model.gguf".to_string())];
    mkdisk::build_exfat_image_with_fragmented(&new_image, Some(8), &files, &["models/model.gguf"])
        .unwrap();
    let old_bytes = fs::read(&old_image).unwrap();
    let new_bytes = fs::read(&new_image).unwrap();
    assert_eq!(old_bytes.len(), new_bytes.len());

    let (device, shared) = SharedBlockDevice::new(old_bytes);
    let mut store = ExFat::mount(device).unwrap();

    let expected_old = inspect_bytes(&old_gguf, &InspectLimits::default()).unwrap();
    let expected_new = inspect_bytes(&new_gguf, &InspectLimits::default()).unwrap();
    let old_sha = verify_bytes(&old_gguf, None).unwrap().sha256().to_string();
    let new_sha = verify_bytes(&new_gguf, None).unwrap().sha256().to_string();
    assert_ne!(old_sha, new_sha);

    let mut catalog = ModelCatalog::new();
    assert_eq!(catalog.discover(&mut store).unwrap(), 1);
    let old_size = catalog.entries()[0].size;
    assert_eq!(old_size, old_gguf.len() as u64);
    let old_info = catalog
        .inspect(0, Some(&mut store), &InspectLimits::default())
        .unwrap();
    assert_eq!(old_info.name.as_deref(), Some("model-aaa"));
    assert_eq!(
        catalog.identity(0, Some(&mut store)).unwrap().as_str(),
        old_sha
    );
    // Prime the FAT sector cache, validated chain, read cursor, bitmap and
    // free-space scan caches.
    assert_eq!(store.read_all("models/model.gguf").unwrap(), old_gguf);
    let _ = store.info();

    // Replace the model file with a different file of the SAME size on the
    // mounted volume image.
    SharedBlockDevice::replace(&shared, &new_bytes);

    assert_eq!(catalog.discover(&mut store).unwrap(), 1);
    assert_eq!(catalog.entries()[0].size, old_size);
    let new_info = catalog
        .inspect(0, Some(&mut store), &InspectLimits::default())
        .unwrap();
    assert_eq!(new_info.name.as_deref(), Some("model-bbb"));
    assert_eq!(new_info, expected_new);
    assert_ne!(new_info, expected_old);
    assert_eq!(
        catalog.identity(0, Some(&mut store)).unwrap().as_str(),
        new_sha
    );
    assert_eq!(store.read_all("models/model.gguf").unwrap(), new_gguf);
    assert!(store.info().free_bytes.is_some());

    let (loaded, integrity) = catalog
        .load(0, Some(&mut store), MemoryBudget::new(1 << 20, 0))
        .unwrap();
    assert_eq!(loaded.bytes(), new_gguf.as_slice());
    assert!(matches!(
        integrity,
        Some(model_store::Integrity::Unverified { .. })
    ));
    assert_eq!(
        catalog.verify_sha256(0, Some(&mut store)).unwrap().sha256(),
        new_sha
    );

    let _ = store.into_device();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn refresh_keeps_reads_working_on_unchanged_volume() {
    let dir = temp_dir("fs-exfat-refresh-unchanged");
    let gguf = tiny_gguf("model-aaa");
    let path = dir.join("m.gguf");
    fs::write(&path, &gguf).unwrap();
    let image = dir.join("disk.raw");
    let files = vec![(path, "models/m.gguf".to_string())];
    mkdisk::build_exfat_image(&image, Some(8), &files).unwrap();
    let bytes = fs::read(&image).unwrap();
    let (device, _shared) = SharedBlockDevice::new(bytes);
    let mut store = ExFat::mount(device).unwrap();
    assert_eq!(store.read_all("models/m.gguf").unwrap(), gguf);
    store.refresh().unwrap();
    assert_eq!(store.read_all("models/m.gguf").unwrap(), gguf);
    let _ = fs::remove_dir_all(&dir);
}
