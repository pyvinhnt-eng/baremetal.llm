use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use block_device::{check_request, BlockDevice, BlockError, BlockInfo, MemBlockDevice};
use fs_fat32::Fat32;
use model_store::{inspect_file, InspectLimits};
use storage_api::{FileStore, IoStats};

const MIB: usize = 1024 * 1024;
const CHUNK: usize = 64 * 1024;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bmllm-{name}-{}-{}", std::process::id(), name));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn payload(size: usize) -> Vec<u8> {
    (0..size)
        .map(|i| (i.wrapping_mul(37) ^ (i >> 8)) as u8)
        .collect()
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

/// A small valid llama GGUF (two F32 tensors, 64-token vocabulary).
fn tiny_gguf() -> Vec<u8> {
    let mut meta = Vec::new();
    push_kv_str(&mut meta, "general.architecture", "llama");
    push_kv_str(&mut meta, "general.name", "baseline-tiny");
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
    out.extend_from_slice(&2u64.to_le_bytes()); // tensors
    out.extend_from_slice(&kv_count.to_le_bytes());
    out.extend_from_slice(&meta);

    push_str(&mut out, "token_embd.weight");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&8u64.to_le_bytes());
    out.extend_from_slice(&64u64.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // F32
    out.extend_from_slice(&0u64.to_le_bytes());

    push_str(&mut out, "output_norm.weight");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&8u64.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // F32
    out.extend_from_slice(&2048u64.to_le_bytes());

    while out.len() % 32 != 0 {
        out.push(0);
    }
    out.resize(out.len() + 2080, 0);
    out
}

fn stats_diff(after: IoStats, before: IoStats) -> IoStats {
    IoStats {
        requests: after.requests.saturating_sub(before.requests),
        bytes: after.bytes.saturating_sub(before.bytes),
        read_calls: after.read_calls.saturating_sub(before.read_calls),
        max_request_bytes: after.max_request_bytes,
        cache_hits: after.cache_hits.saturating_sub(before.cache_hits),
        cache_misses: after.cache_misses.saturating_sub(before.cache_misses),
        ns: after.ns.saturating_sub(before.ns),
    }
}

fn read_sequential(store: &mut dyn FileStore, path: &str, expected: &[u8]) -> IoStats {
    let before = store.io_stats().expect("store exposes IoStats");
    let mut buf = vec![0u8; CHUNK];
    let mut offset = 0usize;
    let mut calls = 0u64;
    while offset < expected.len() {
        let want = (expected.len() - offset).min(CHUNK);
        let n = store
            .read_at(path, offset as u64, &mut buf[..want])
            .unwrap();
        assert_eq!(n, want);
        assert_eq!(&buf[..n], &expected[offset..offset + n], "offset {offset}");
        offset += n;
        calls += 1;
    }
    assert_eq!(calls, (4 * MIB / CHUNK) as u64);
    let after = store.io_stats().unwrap();
    let delta = stats_diff(after, before);
    assert_eq!(delta.read_calls, calls);
    assert!(delta.requests > 0);
    assert!(delta.bytes >= 4 * MIB as u64);
    delta
}

fn run_inspect(store: &mut dyn FileStore, gguf: &[u8]) -> (IoStats, Option<String>) {
    let before = store.io_stats().unwrap();
    let info = inspect_file(store, "models/tiny.gguf", &InspectLimits::default()).unwrap();
    let after = store.io_stats().expect("store exposes IoStats");
    let delta = stats_diff(after, before);
    assert!(delta.read_calls > 0);
    assert!(delta.requests > 0);
    let _ = gguf;
    (delta, info.arch)
}

#[test]
fn host_baseline_reads_and_gguf_inspect_print_io_stats() {
    let dir = temp_dir("fs-fat32-baseline");
    let payload_path = dir.join("payload.bin");
    let payload_bytes = payload(4 * MIB);
    fs::write(&payload_path, &payload_bytes).unwrap();
    let gguf_path = dir.join("tiny.gguf");
    let gguf = tiny_gguf();
    fs::write(&gguf_path, &gguf).unwrap();
    let image = dir.join("disk.raw");
    let files = vec![
        (payload_path.clone(), "models/contiguous.bin".to_string()),
        (payload_path.clone(), "models/fragmented.bin".to_string()),
        (gguf_path.clone(), "models/tiny.gguf".to_string()),
    ];
    mkdisk::build_image_with_fragmented(&image, Some(40), &files, &["models/fragmented.bin"])
        .unwrap();
    let mut bytes = fs::read(&image).unwrap();
    let mut store = Fat32::mount(MemBlockDevice::new(&mut bytes, 512)).unwrap();

    let mount_stats = store.io_stats().expect("store exposes IoStats");
    println!("FAT32 mount: {mount_stats:?}");
    assert!(mount_stats.requests > 0);
    assert_eq!(mount_stats.read_calls, 0);

    // Phase order keeps max_request_bytes nondecreasing so the cumulative
    // maximum printed with each delta is that phase's actual maximum.
    let (inspect_stats, arch) = run_inspect(&mut store, &gguf);
    println!(
        "FAT32 model-store inspect tiny.gguf ({} bytes, arch={arch:?}): {inspect_stats:?}",
        gguf.len()
    );
    assert_eq!(arch.as_deref(), Some("llama"));
    let fragmented = read_sequential(&mut store, "models/fragmented.bin", &payload_bytes);
    println!("FAT32 fragmented 4 MiB in 64 KiB read_at calls: {fragmented:?}");
    let contiguous = read_sequential(&mut store, "models/contiguous.bin", &payload_bytes);
    println!("FAT32 contiguous 4 MiB in 64 KiB read_at calls: {contiguous:?}");

    let _ = store.into_device();
    let _ = fs::remove_dir_all(&dir);
}

/// Read-only block device over a host file (no full-image copy in RAM).
struct FileBlockDevice {
    file: fs::File,
    size: u64,
}

impl FileBlockDevice {
    fn open(path: &Path) -> Self {
        let file = fs::File::open(path).unwrap();
        let size = file.metadata().unwrap().len();
        Self { file, size }
    }
}

impl BlockDevice for FileBlockDevice {
    fn info(&self) -> BlockInfo {
        BlockInfo {
            block_size: 512,
            block_count: self.size / 512,
            read_only: true,
        }
    }

    fn read_blocks(&mut self, lba: block_device::Lba, buf: &mut [u8]) -> Result<(), BlockError> {
        let info = self.info();
        check_request(&info, lba, buf.len())?;
        self.file
            .seek(SeekFrom::Start(lba * 512))
            .map_err(|_| BlockError::Io)?;
        self.file.read_exact(buf).map_err(|_| BlockError::Io)
    }

    fn write_blocks(&mut self, _lba: block_device::Lba, _buf: &[u8]) -> Result<(), BlockError> {
        Err(BlockError::ReadOnly)
    }
}

const FAT_SECTOR: u64 = 512;
const FAT_RESERVED_SECTORS: u32 = 32;
const FAT_NUM_FATS: u32 = 2;
const FAT_BACKUP_BOOT_SECTOR: u16 = 6;
const FAT_FSINFO_SECTOR: u16 = 1;
const FAT_ROOT_CLUSTER: u32 = 2;
const FAT_EOC: u32 = 0x0fff_ffff;
const FAT_MIN_CLUSTERS: u32 = 65_525;
const FAT_SECTORS_PER_CLUSTER: u32 = 64; // 32 KiB clusters
const FAT_CLUSTER_BYTES: usize = 32 * 1024;

/// Build a sparse FAT32 image with one root file `model.ggu` whose logical
/// size is `size`, backed by `host` only for the first [`HEADER_PREFIX`] bytes.
///
/// Inspection is bounded by `InspectLimits::max_header_bytes` (64 MiB), so
/// copying that prefix is enough to exercise the real FAT32 read path for real
/// model headers without writing multi-gigabyte weight files.
const HEADER_PREFIX: u64 = 64 * 1024 * 1024;

fn build_sparse_fat32_model_image(
    image: &Path,
    host: &Path,
    file_clusters: u32,
    size: u64,
) -> std::io::Result<()> {
    let clusters = FAT_MIN_CLUSTERS.max(file_clusters + 2);
    let mut fat_sectors = 1u32;
    loop {
        let needed = (((u64::from(clusters) + 2) * 4).div_ceil(FAT_SECTOR)) as u32;
        if needed == fat_sectors {
            break;
        }
        fat_sectors = needed;
    }
    let data_start = FAT_RESERVED_SECTORS + FAT_NUM_FATS * fat_sectors;
    let total_sectors = data_start + clusters * FAT_SECTORS_PER_CLUSTER;
    let size_bytes = u64::from(total_sectors) * FAT_SECTOR;

    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(image)?;
    file.set_len(size_bytes)?;

    let mut boot = [0u8; 512];
    boot[0..3].copy_from_slice(&[0xeb, 0x58, 0x90]);
    boot[3..11].copy_from_slice(b"BMLLMDSK");
    boot[11..13].copy_from_slice(&512u16.to_le_bytes());
    boot[13] = FAT_SECTORS_PER_CLUSTER as u8;
    boot[14..16].copy_from_slice(&(FAT_RESERVED_SECTORS as u16).to_le_bytes());
    boot[16] = FAT_NUM_FATS as u8;
    boot[21] = 0xf8;
    boot[24..26].copy_from_slice(&63u16.to_le_bytes());
    boot[26..28].copy_from_slice(&255u16.to_le_bytes());
    boot[32..36].copy_from_slice(&total_sectors.to_le_bytes());
    boot[36..40].copy_from_slice(&fat_sectors.to_le_bytes());
    boot[44..48].copy_from_slice(&FAT_ROOT_CLUSTER.to_le_bytes());
    boot[48..50].copy_from_slice(&FAT_FSINFO_SECTOR.to_le_bytes());
    boot[50..52].copy_from_slice(&FAT_BACKUP_BOOT_SECTOR.to_le_bytes());
    boot[64] = 0x80;
    boot[66] = 0x29;
    boot[71..82].copy_from_slice(b"BMLLM DISK ");
    boot[82..90].copy_from_slice(b"FAT32   ");
    boot[510..512].copy_from_slice(&[0x55, 0xaa]);
    file.seek(SeekFrom::Start(0))?;
    file.write_all(&boot)?;
    file.seek(SeekFrom::Start(
        u64::from(FAT_BACKUP_BOOT_SECTOR) * FAT_SECTOR,
    ))?;
    file.write_all(&boot)?;

    let mut fsinfo = [0u8; 512];
    fsinfo[0..4].copy_from_slice(&0x4161_5252u32.to_le_bytes());
    fsinfo[484..488].copy_from_slice(&0x6141_7272u32.to_le_bytes());
    fsinfo[488..492].copy_from_slice(&(clusters - 1 - file_clusters).to_le_bytes());
    fsinfo[492..496].copy_from_slice(&(3 + file_clusters).to_le_bytes());
    fsinfo[508..512].copy_from_slice(&0xaa55_0000u32.to_le_bytes());
    file.seek(SeekFrom::Start(u64::from(FAT_FSINFO_SECTOR) * FAT_SECTOR))?;
    file.write_all(&fsinfo)?;
    file.seek(SeekFrom::Start(
        u64::from(FAT_FSINFO_SECTOR + FAT_BACKUP_BOOT_SECTOR) * FAT_SECTOR,
    ))?;
    file.write_all(&fsinfo)?;

    let mut fat = vec![0u32; (fat_sectors as usize * 512) / 4];
    fat[0] = 0x0fff_ff00 | 0xf8;
    fat[1] = FAT_EOC;
    fat[2] = FAT_EOC;
    for index in 0..file_clusters {
        let cluster = 3 + index;
        fat[cluster as usize] = if index + 1 == file_clusters {
            FAT_EOC
        } else {
            cluster + 1
        };
    }
    let mut fat_bytes = vec![0u8; fat_sectors as usize * 512];
    for (index, value) in fat.iter().enumerate() {
        fat_bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    let fat0 = u64::from(FAT_RESERVED_SECTORS) * FAT_SECTOR;
    file.seek(SeekFrom::Start(fat0))?;
    file.write_all(&fat_bytes)?;
    file.seek(SeekFrom::Start(fat0 + u64::from(fat_sectors) * FAT_SECTOR))?;
    file.write_all(&fat_bytes)?;

    let data_offset = u64::from(data_start) * FAT_SECTOR;
    let mut entry = [0u8; 32];
    entry[..11].copy_from_slice(b"MODEL   GGU");
    entry[11] = 0x20;
    for offset in [16usize, 18, 24] {
        entry[offset..offset + 2].copy_from_slice(&0x21u16.to_le_bytes());
    }
    entry[20..22].copy_from_slice(&0u16.to_le_bytes());
    entry[26..28].copy_from_slice(&3u16.to_le_bytes());
    entry[28..32].copy_from_slice(&(size as u32).to_le_bytes());
    file.seek(SeekFrom::Start(data_offset))?;
    file.write_all(&entry)?;

    let copy_len = size.min(HEADER_PREFIX);
    let mut src = fs::File::open(host)?;
    let mut remaining = copy_len;
    file.seek(SeekFrom::Start(data_offset + FAT_CLUSTER_BYTES as u64))?;
    let mut buf = vec![0u8; 1024 * 1024];
    while remaining > 0 {
        let want = remaining.min(buf.len() as u64) as usize;
        src.read_exact(&mut buf[..want])?;
        file.write_all(&buf[..want])?;
        remaining -= want as u64;
    }
    file.flush()?;
    Ok(())
}

fn snapshot_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("host_baseline_real_models.snapshot")
}

fn snapshot_update() -> bool {
    std::env::var("BMLLM_WRITE_SNAPSHOT").is_ok_and(|v| v == "1")
}

fn load_snapshot() -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    if snapshot_update() {
        return map;
    }
    let text = fs::read_to_string(snapshot_path()).unwrap_or_default();
    for line in text.lines() {
        if let Some((name, info)) = line.split_once('\t') {
            map.insert(name.to_string(), info.to_string());
        }
    }
    map
}

fn check_snapshot(map: &mut std::collections::BTreeMap<String, String>, name: &str, info: &str) {
    if snapshot_update() {
        map.insert(name.to_string(), info.to_string());
    } else if let Some(expected) = map.get(name) {
        assert_eq!(expected, info, "metadata changed for {name}");
    } else {
        panic!("missing snapshot entry for {name}");
    }
}

fn inspect_sparse_model(
    dir: &Path,
    host: &Path,
    name: &str,
) -> (u64, model_store::ModelInfo, IoStats) {
    let size = fs::metadata(host).unwrap().len();
    let file_clusters = size.div_ceil(FAT_CLUSTER_BYTES as u64) as u32;
    let image = dir.join("real.raw");
    build_sparse_fat32_model_image(&image, host, file_clusters, size).unwrap();
    let mut store = Fat32::mount(FileBlockDevice::open(&image)).unwrap();
    let before = store.io_stats().expect("store exposes IoStats");
    let info = inspect_file(&mut store, "model.ggu", &InspectLimits::default()).unwrap();
    let after = store.io_stats().expect("store exposes IoStats");
    let delta = stats_diff(after, before);
    drop(store);
    let _ = fs::remove_file(&image);
    let _ = name;
    (size, info, delta)
}

#[test]
fn host_baseline_inspects_real_models_print_io_stats() {
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models");
    let mut names: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&models) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".gguf") {
                continue;
            }
            let path = entry.path();
            let meta = match fs::metadata(&path) {
                Ok(meta) if meta.is_file() && meta.len() > 0 => meta,
                _ => continue,
            };
            let _ = meta;
            names.push((name, path));
        }
    }
    names.sort();
    if names.is_empty() {
        eprintln!("skipping real-model baseline: no readable models/*.gguf");
        return;
    }
    let dir = temp_dir("fs-fat32-real-models");
    let mut snapshot = load_snapshot();

    // Tiny synthetic fixture (same bytes as the existing baseline test).
    let tiny_path = dir.join("tiny.gguf");
    let tiny = tiny_gguf();
    fs::write(&tiny_path, &tiny).unwrap();
    let (_, tiny_info, _) = inspect_sparse_model(&dir, &tiny_path, "fixture:tiny");
    check_snapshot(&mut snapshot, "fixture:tiny", &format!("{tiny_info:?}"));

    for (name, path) in &names {
        let (size, info, stats) = inspect_sparse_model(&dir, path, name);
        check_snapshot(&mut snapshot, name, &format!("{info:?}"));
        println!(
            "FAT32 real-model inspect {name} ({size} bytes): {stats:?} max_read={}",
            stats.max_request_bytes
        );
    }
    if snapshot_update() {
        let mut out = String::new();
        for (name, info) in &snapshot {
            out.push_str(name);
            out.push('\t');
            out.push_str(info);
            out.push('\n');
        }
        fs::write(snapshot_path(), out).unwrap();
    }
    let _ = fs::remove_dir_all(&dir);
}
