extern crate std;

use super::builder::{self, BuildError, BuiltFile, BuiltImage, FileSpec};
use super::dir::set_checksum;
use super::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use block_device::{BlockDevice, BlockError, BlockInfo, Lba};
use std::collections::HashMap;
use storage_api::FileStore;

const BS: usize = 512;

fn put_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn put_u64(bytes: &mut [u8], at: usize, value: u64) {
    bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
}
fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}
fn u64_at(bytes: &[u8], at: usize) -> u64 {
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&bytes[at..at + 8]);
    u64::from_le_bytes(raw)
}

/// Dense in-memory device whose write path panics, proving the read-only
/// FileStore never calls `write_blocks`.
struct GuardedDevice {
    data: Vec<u8>,
    reads: u64,
}

impl GuardedDevice {
    fn new(data: Vec<u8>) -> Self {
        Self { data, reads: 0 }
    }
}

impl BlockDevice for GuardedDevice {
    fn info(&self) -> BlockInfo {
        BlockInfo {
            block_size: BS as u32,
            block_count: (self.data.len() / BS) as Lba,
            read_only: true,
        }
    }

    fn read_blocks(&mut self, lba: Lba, buf: &mut [u8]) -> Result<(), BlockError> {
        if buf.is_empty() || !buf.len().is_multiple_of(BS) {
            return Err(BlockError::BadBuffer);
        }
        let count = (buf.len() / BS) as u64;
        let end = lba.checked_add(count).ok_or(BlockError::OutOfRange)?;
        if end > self.info().block_count {
            return Err(BlockError::OutOfRange);
        }
        let offset = (lba as usize) * BS;
        buf.copy_from_slice(&self.data[offset..offset + buf.len()]);
        self.reads += 1;
        Ok(())
    }

    fn write_blocks(&mut self, _lba: Lba, _buf: &[u8]) -> Result<(), BlockError> {
        panic!("fs-exfat must never call BlockDevice::write_blocks");
    }
}

/// Sparse block device: only non-zero blocks are stored in a HashMap, so a
/// 5 GiB image costs only the metadata blocks plus touched data blocks.
struct SparseDevice {
    blocks: HashMap<u64, Box<[u8; BS]>>,
    block_count: u64,
    reads: u64,
}

impl SparseDevice {
    fn new(total_bytes: u64) -> Self {
        Self {
            blocks: HashMap::new(),
            block_count: total_bytes / BS as u64,
            reads: 0,
        }
    }

    fn write_at(&mut self, offset: u64, bytes: &[u8]) {
        let mut done = 0usize;
        while done < bytes.len() {
            let position = offset + done as u64;
            let block = position / BS as u64;
            let within = (position % BS as u64) as usize;
            let take = (bytes.len() - done).min(BS - within);
            let slot = self
                .blocks
                .entry(block)
                .or_insert_with(|| Box::new([0u8; BS]));
            slot[within..within + take].copy_from_slice(&bytes[done..done + take]);
            done += take;
        }
    }
}

impl BlockDevice for SparseDevice {
    fn info(&self) -> BlockInfo {
        BlockInfo {
            block_size: BS as u32,
            block_count: self.block_count,
            read_only: true,
        }
    }

    fn read_blocks(&mut self, lba: Lba, buf: &mut [u8]) -> Result<(), BlockError> {
        if buf.is_empty() || !buf.len().is_multiple_of(BS) {
            return Err(BlockError::BadBuffer);
        }
        let count = (buf.len() / BS) as u64;
        let end = lba.checked_add(count).ok_or(BlockError::OutOfRange)?;
        if end > self.block_count {
            return Err(BlockError::OutOfRange);
        }
        for block_index in 0..count {
            let block = lba + block_index;
            let dst = &mut buf[block_index as usize * BS..(block_index as usize + 1) * BS];
            if let Some(slot) = self.blocks.get(&block) {
                dst.copy_from_slice(&slot[..]);
            } else {
                dst.fill(0);
            }
        }
        self.reads += 1;
        Ok(())
    }

    fn write_blocks(&mut self, _lba: Lba, _buf: &[u8]) -> Result<(), BlockError> {
        panic!("fs-exfat must never call BlockDevice::write_blocks");
    }
}

fn build_dense(
    total_bytes: u64,
    spc_shift: Option<u8>,
    files: &[FileSpec],
) -> (Vec<u8>, BuiltImage) {
    let mut bytes = vec![0u8; total_bytes as usize];
    let built = builder::build(total_bytes, spc_shift, files, |offset, data| {
        let start = offset as usize;
        bytes[start..start + data.len()].copy_from_slice(data);
        Ok::<(), ()>(())
    })
    .unwrap();
    (bytes, built)
}

fn payload(size: usize, seed: u8) -> Vec<u8> {
    (0..size)
        .map(|i| (i as u8).wrapping_mul(37).wrapping_add(seed))
        .collect()
}

fn sample_files() -> Vec<FileSpec<'static>> {
    vec![
        FileSpec {
            path: "models/contiguous.gguf",
            size: 5000,
            fragmented: false,
        },
        FileSpec {
            path: "models/fragmented.bin",
            size: 4000,
            fragmented: true,
        },
        FileSpec {
            path: "models/模型.gguf",
            size: 1234,
            fragmented: false,
        },
        FileSpec {
            path: "models/Ünïcode.txt",
            size: 100,
            fragmented: false,
        },
        FileSpec {
            path: "models/MixedCase.TXT",
            size: 321,
            fragmented: false,
        },
        FileSpec {
            path: "models/nested/deep.txt",
            size: 77,
            fragmented: false,
        },
    ]
}

fn scatter_file(target: &mut [u8], file: &BuiltFile, data: &[u8], cluster_bytes: usize) {
    if file.clusters == 0 {
        return;
    }
    for (index, chunk) in data.chunks(cluster_bytes).enumerate() {
        let offset = file.offset as usize + index * file.cluster_stride as usize * cluster_bytes;
        target[offset..offset + chunk.len()].copy_from_slice(chunk);
    }
}

type Sample = (Vec<u8>, BuiltImage, Vec<(BuiltFile, Vec<u8>)>);

fn build_sample() -> Sample {
    let specs = sample_files();
    let (mut bytes, built) = build_dense(1024 * 1024, Some(0), &specs);
    let mut contents = Vec::new();
    for file in &built.files {
        let data = payload(file.size as usize, file.first_cluster as u8);
        scatter_file(&mut bytes, file, &data, built.cluster_bytes as usize);
        contents.push((file.clone(), data));
    }
    (bytes, built, contents)
}

fn find_set(bytes: &[u8], first_cluster: u32, size: u64) -> usize {
    let mut offset = 32usize;
    while offset + 64 <= bytes.len() {
        if bytes[offset] == 0xC0
            && u32_at(bytes, offset + 20) == first_cluster
            && u64_at(bytes, offset + 24) == size
            && bytes[offset - 32] == 0x85
        {
            return offset - 32;
        }
        offset += 32;
    }
    panic!("entry set for cluster {first_cluster} size {size} not found");
}

fn refresh_set(bytes: &mut [u8], primary_offset: usize) {
    let count = bytes[primary_offset + 1] as usize;
    let total = 1 + count;
    let mut entries = vec![[0u8; 32]; total];
    for (index, entry) in entries.iter_mut().enumerate() {
        let at = primary_offset + index * 32;
        entry.copy_from_slice(&bytes[at..at + 32]);
    }
    let checksum = set_checksum(&entries);
    bytes[primary_offset + 2..primary_offset + 4].copy_from_slice(&checksum.to_le_bytes());
}

fn mutate_stream(bytes: &mut [u8], file: &BuiltFile, edit: impl FnOnce(&mut [u8; 32])) {
    let primary = find_set(bytes, file.first_cluster, file.size);
    let mut stream = [0u8; 32];
    stream.copy_from_slice(&bytes[primary + 32..primary + 64]);
    edit(&mut stream);
    bytes[primary + 32..primary + 64].copy_from_slice(&stream);
    refresh_set(bytes, primary);
}

fn refresh_boot(bytes: &mut [u8], edit: impl FnOnce(&mut [u8; 512])) {
    let mut sector = [0u8; 512];
    sector.copy_from_slice(&bytes[..512]);
    edit(&mut sector);
    bytes[..512].copy_from_slice(&sector);
    bytes[12 * BS..13 * BS].copy_from_slice(&sector);
    let mut checksum = 0u32;
    for index in 0..11usize {
        for offset in 0..BS {
            if index == 0 && matches!(offset, 106 | 107 | 112) {
                continue;
            }
            checksum = ((checksum & 1) << 31)
                .wrapping_add(checksum >> 1)
                .wrapping_add(u32::from(bytes[index * BS + offset]));
        }
    }
    for base in [11usize, 23] {
        for chunk in bytes[base * BS..(base + 1) * BS].chunks_exact_mut(4) {
            chunk.copy_from_slice(&checksum.to_le_bytes());
        }
    }
}

#[test]
fn lists_reads_unicode_and_case_insensitive_paths() {
    let (bytes, built, contents) = build_sample();
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();

    let root = fs.list("").unwrap();
    let root_names: Vec<&str> = root.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(root_names, vec!["models"]);
    assert!(root[0].is_dir);
    assert_eq!(root[0].size, 0);

    let models = fs.list("models").unwrap();
    let names: Vec<&str> = models.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "MixedCase.TXT",
            "contiguous.gguf",
            "fragmented.bin",
            "nested",
            "Ünïcode.txt",
            "模型.gguf"
        ]
    );
    assert!(models.iter().find(|e| e.name == "nested").unwrap().is_dir);
    assert_eq!(
        models
            .iter()
            .find(|e| e.name == "contiguous.gguf")
            .unwrap()
            .size,
        5000
    );
    assert_eq!(fs.list("models/nested").unwrap()[0].name, "deep.txt");

    for (file, data) in &contents {
        if storage_api::validate_path(&file.path).is_ok() {
            assert_eq!(fs.size(&file.path), Ok(file.size), "{}", file.path);
            assert_eq!(fs.read_all(&file.path).unwrap(), *data, "{}", file.path);
            let mut got = vec![0u8; 2100];
            let offset = 123usize.min(file.size as usize);
            let n = fs.read_at(&file.path, offset as u64, &mut got).unwrap();
            let expected = &data[offset..(offset + n).min(data.len())];
            assert_eq!(&got[..n], expected, "{}", file.path);
        } else {
            // Non-ASCII names are listed but rejected as FileStore path
            // arguments under the frozen storage-api contract.
            assert_eq!(
                fs.size(&file.path),
                Err(StorageError::BadPath),
                "{}",
                file.path
            );
            assert_eq!(
                fs.read_at(&file.path, 0, &mut [0u8; 4]),
                Err(StorageError::BadPath),
                "{}",
                file.path
            );
            // The crate-local test-only accessor still reads the on-disk name.
            assert_eq!(fs.size_relaxed(&file.path), Ok(file.size), "{}", file.path);
            assert_eq!(
                fs.read_all_relaxed(&file.path).unwrap(),
                *data,
                "{}",
                file.path
            );
        }
    }

    // ASCII case-insensitive lookup via the Up-case Table.
    assert_eq!(
        fs.read_all("MODELS/CONTIGUOUS.GGUF").unwrap(),
        contents
            .iter()
            .find(|(f, _)| f.path == "models/contiguous.gguf")
            .unwrap()
            .1
    );
    assert_eq!(fs.size("models/mixedcase.txt"), Ok(321));
    assert_eq!(fs.read_all("models/模型.gguf"), Err(StorageError::BadPath));
    assert_eq!(fs.size("models/Ünïcode.txt"), Err(StorageError::BadPath));
    assert_eq!(
        fs.read_all_relaxed("models/模型.gguf").unwrap(),
        contents
            .iter()
            .find(|(f, _)| f.path == "models/模型.gguf")
            .unwrap()
            .1
    );
    assert_eq!(fs.size_relaxed("models/Ünïcode.txt"), Ok(100));
    assert_eq!(fs.size("models/UNICODE.TXT"), Err(StorageError::NotFound));
    assert_eq!(fs.size("models/missing.gguf"), Err(StorageError::NotFound));
    assert_eq!(fs.size("models/nested"), Err(StorageError::NotFound));
    assert_eq!(fs.list("models/nested").unwrap()[0].name, "deep.txt");
    assert_eq!(fs.list("models/nested").unwrap().len(), 1);
    assert_eq!(fs.list("Models").unwrap(), models);
    assert_eq!(
        fs.list("models/MixedCase.TXT").unwrap_err(),
        StorageError::NotFound
    );
    assert_eq!(fs.list("../models"), Err(StorageError::BadPath));
    assert_eq!(fs.size("models/bad name"), Err(StorageError::BadPath));
    assert_eq!(
        fs.read_at("models/contiguous.gguf", u64::MAX, &mut [0u8; 4]),
        Ok(0)
    );

    let info = fs.info();
    assert!(info.read_only);
    assert_eq!(
        info.total_bytes,
        Some(u64::from(built.total_clusters) * u64::from(built.cluster_bytes))
    );
    assert_eq!(
        info.free_bytes,
        Some(u64::from(built.free_clusters) * u64::from(built.cluster_bytes))
    );

    // Writes are refused and never reach the device (which panics on write).
    assert_eq!(
        fs.write_atomic("models/x", b"abc"),
        Err(StorageError::ReadOnly)
    );
    assert_eq!(
        fs.remove("models/contiguous.gguf"),
        Err(StorageError::ReadOnly)
    );
    assert_eq!(fs.create_dir_all("new/dir"), Err(StorageError::ReadOnly));
    let device = fs.into_device();
    assert!(device.reads > 0);
}

#[test]
fn many_entries_in_multiple_directory_clusters() {
    // Build many files under `many/` using an owned path list.
    let mut owned_paths = Vec::new();
    for i in 0..40 {
        owned_paths.push(format!("many/file{i:02}.txt"));
    }
    let specs: Vec<FileSpec> = owned_paths
        .iter()
        .map(|path| FileSpec {
            path,
            size: 10 + path.len() as u64,
            fragmented: false,
        })
        .collect();
    let (mut bytes, built) = build_dense(1024 * 1024, Some(0), &specs);
    for file in &built.files {
        let data = payload(file.size as usize, 3);
        scatter_file(&mut bytes, file, &data, built.cluster_bytes as usize);
    }
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    let listed = fs.list("many").unwrap();
    assert_eq!(listed.len(), 40);
    for (i, entry) in listed.iter().enumerate() {
        let name = format!("file{i:02}.txt");
        assert_eq!(entry.name, name);
        let path = format!("many/{name}");
        assert_eq!(entry.size, 10 + path.len() as u64);
        assert_eq!(fs.size(&path), Ok(entry.size));
        let data = payload(entry.size as usize, 3);
        assert_eq!(fs.read_all(&path).unwrap(), data);
    }
    assert!(matches!(
        fs.list("many/does-not-exist"),
        Err(StorageError::NotFound)
    ));
}

#[test]
fn valid_data_length_reads_zero_past_vdl() {
    let (mut bytes, built, contents) = build_sample();
    let file = built
        .files
        .iter()
        .find(|f| f.path == "models/contiguous.gguf")
        .unwrap()
        .clone();
    let data = &contents
        .iter()
        .find(|(f, _)| f.path == file.path)
        .unwrap()
        .1;
    let valid = file.size - 700;
    mutate_stream(&mut bytes, &file, |stream| {
        put_u64(stream, 8, valid);
    });
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert_eq!(fs.size(&file.path), Ok(file.size));
    let mut got = vec![0xAAu8; file.size as usize];
    assert_eq!(fs.read_at(&file.path, 0, &mut got), Ok(file.size as usize));
    assert_eq!(&got[..valid as usize], &data[..valid as usize]);
    assert!(got[valid as usize..].iter().all(|&b| b == 0));
    let mut tail = vec![0x55u8; 64];
    assert_eq!(fs.read_at(&file.path, valid + 10, &mut tail), Ok(64));
    assert!(tail.iter().all(|&b| b == 0));
    // Reading exactly at ValidDataLength but within DataLength returns zeros.
    let mut one = [0x77u8; 1];
    assert_eq!(fs.read_at(&file.path, valid, &mut one), Ok(1));
    assert_eq!(one, [0]);
    assert_eq!(fs.read_at(&file.path, file.size, &mut one), Ok(0));
}

#[test]
fn sparse_five_gib_file_reads_beyond_four_gib() {
    const GIB: u64 = 1024 * 1024 * 1024;
    let size = 5 * GIB + 12345;
    let total = (size + 64 * 1024 * 1024).div_ceil(512) * 512;
    let mut device = SparseDevice::new(total);
    let built = builder::build(
        total,
        Some(6), // 32 KiB clusters
        &[FileSpec {
            path: "models/big.gguf",
            size,
            fragmented: false,
        }],
        |offset, data| {
            device.write_at(offset, data);
            Ok::<(), ()>(())
        },
    )
    .unwrap();
    let file = built.files[0].clone();
    assert!(file.contiguous);
    assert_eq!(file.size, size);
    assert!(file.clusters > 150_000);

    let regions = [
        (0u64, 1024usize),
        (4 * GIB - 1000, 2000usize),
        (4 * GIB + 32768 - 37, 500usize),
        (size - 4096, 4096usize),
    ];
    for (index, &(offset, len)) in regions.iter().enumerate() {
        let chunk = payload(len, (index as u8) + 1);
        device.write_at(file.offset + offset, &chunk);
    }
    let mut fs = ExFat::mount(device).unwrap();
    assert_eq!(fs.size(&file.path), Ok(size));
    assert_eq!(fs.list("models").unwrap()[0].size, size);
    for (index, &(offset, len)) in regions.iter().enumerate() {
        let expected = payload(len, (index as u8) + 1);
        let mut got = vec![0u8; len];
        assert_eq!(fs.read_at(&file.path, offset, &mut got), Ok(len));
        assert_eq!(got, expected, "region {offset}");
    }
    // Sequential small reads across the 4 GiB boundary and pattern.
    let base = 4 * GIB - 1000;
    let expected = payload(2000, 2);
    let mut got = Vec::new();
    let mut cursor = 0u64;
    while cursor < 2000 {
        let chunk = ((2000 - cursor) as usize).min(97);
        let mut buf = vec![0u8; chunk];
        let n = fs.read_at(&file.path, base + cursor, &mut buf).unwrap();
        assert_eq!(n, chunk);
        got.extend_from_slice(&buf);
        cursor += n as u64;
    }
    assert_eq!(got, expected);
    // Random access backwards and into a zero (unstored) area.
    let mut back = vec![0u8; 1024];
    assert_eq!(fs.read_at(&file.path, 0, &mut back), Ok(1024));
    assert_eq!(back, payload(1024, 1));
    let mut zero = vec![0xAAu8; 4096];
    assert_eq!(fs.read_at(&file.path, 2 * GIB, &mut zero), Ok(4096));
    assert!(zero.iter().all(|&b| b == 0));
    let mut at_end = [0xFFu8; 8];
    assert_eq!(fs.read_at(&file.path, size - 4, &mut at_end), Ok(4));
    assert_eq!(&at_end[..4], &payload(4096, 4)[4092..]);
    assert!(fs.info().free_bytes.is_some());
}

#[test]
fn malformed_metadata_is_rejected_without_panics() {
    // Bad boot checksum (both main and backup).
    let (mut bytes, _, _) = build_sample();
    bytes[100] ^= 1;
    bytes[12 * BS + 100] ^= 1;
    assert!(ExFat::mount(GuardedDevice::new(bytes)).is_err());

    // Main boot checksum bad only -> backup boot region is used.
    let (mut bytes, _, _) = build_sample();
    bytes[11 * BS] ^= 0xff;
    assert!(ExFat::mount(GuardedDevice::new(bytes)).is_ok());

    // Absurd geometry variants with valid checksums.
    for edit in [
        (|b: &mut [u8; 512]| b[108] = 13) as fn(&mut [u8; 512]),
        |b: &mut [u8; 512]| b[109] = 17,
        |b: &mut [u8; 512]| put_u64(b, 72, u64::MAX),
        |b: &mut [u8; 512]| put_u32(b, 92, 0),
        |b: &mut [u8; 512]| put_u32(b, 96, 1),
        |b: &mut [u8; 512]| b[110] = 3,
    ] {
        let (mut bytes, _, _) = build_sample();
        refresh_boot(&mut bytes, edit);
        assert!(matches!(
            ExFat::mount(GuardedDevice::new(bytes)),
            Err(StorageError::Corrupt(_))
        ));
    }

    // Bad Up-case Table checksum fails mount.
    let (mut bytes, built, _) = build_sample();
    let upcase_entry = built.data_offset as usize + 32;
    assert_eq!(bytes[upcase_entry], 0x82);
    bytes[upcase_entry + 4] ^= 0xff;
    assert!(matches!(
        ExFat::mount(GuardedDevice::new(bytes)),
        Err(StorageError::Corrupt(_))
    ));

    // Missing Up-case Table (entry repurposed as ignored volume label) uses
    // the spec default ASCII mapping.
    let (mut bytes, _, contents) = build_sample();
    bytes[built.data_offset as usize + 32] = 0x83;
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert_eq!(
        fs.read_all("MODELS/CONTIGUOUS.GGUF").unwrap(),
        contents
            .iter()
            .find(|(f, _)| f.path == "models/contiguous.gguf")
            .unwrap()
            .1
    );

    // Missing Allocation Bitmap -> free bytes unknown, mount still readable.
    let (mut bytes, _, _) = build_sample();
    bytes[built.data_offset as usize] = 0x83;
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert_eq!(fs.info().free_bytes, None);
    assert!(fs.info().total_bytes.is_some());

    // Bad Allocation Bitmap length -> mount error.
    let (mut bytes, built, _) = build_sample();
    let bitmap_entry = built.data_offset as usize;
    assert_eq!(bytes[bitmap_entry], 0x81);
    put_u64(&mut bytes, bitmap_entry + 24, 1);
    assert!(ExFat::mount(GuardedDevice::new(bytes)).is_err());

    let (base, built, _) = build_sample();
    let contiguous = built
        .files
        .iter()
        .find(|f| f.path == "models/contiguous.gguf")
        .unwrap()
        .clone();
    let fragmented = built
        .files
        .iter()
        .find(|f| f.path == "models/fragmented.bin")
        .unwrap()
        .clone();

    // Bad SetChecksum.
    let mut bytes = base.clone();
    let primary = find_set(&bytes, contiguous.first_cluster, contiguous.size);
    bytes[primary + 2] ^= 1;
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert!(matches!(fs.list("models"), Err(StorageError::Corrupt(_))));
    assert!(matches!(
        fs.size("models/contiguous.gguf"),
        Err(StorageError::Corrupt(_))
    ));

    // Bad NameHash (with recomputed set checksum).
    let mut bytes = base.clone();
    mutate_stream(&mut bytes, &contiguous, |stream| {
        let hash = u16::from_le_bytes([stream[4], stream[5]]);
        stream[4..6].copy_from_slice(&(hash.wrapping_add(1)).to_le_bytes());
    });
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert!(matches!(fs.list("models"), Err(StorageError::Corrupt(_))));

    // NameLength 0.
    let mut bytes = base.clone();
    mutate_stream(&mut bytes, &contiguous, |stream| stream[3] = 0);
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert!(matches!(fs.list("models"), Err(StorageError::Corrupt(_))));

    // Cluster out of range.
    for bad_cluster in [1u32, built.total_clusters + 2] {
        let mut bytes = base.clone();
        mutate_stream(&mut bytes, &contiguous, |stream| {
            put_u32(stream, 20, bad_cluster)
        });
        let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
        assert!(matches!(fs.list("models"), Err(StorageError::Corrupt(_))));
    }

    // DataLength past the cluster heap.
    let mut bytes = base.clone();
    mutate_stream(&mut bytes, &contiguous, |stream| {
        put_u64(stream, 8, u64::from(u32::MAX) * 4096);
        put_u64(stream, 24, u64::from(u32::MAX) * 4096);
    });
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert!(matches!(fs.list("models"), Err(StorageError::Corrupt(_))));

    // ValidDataLength > DataLength.
    let mut bytes = base.clone();
    mutate_stream(&mut bytes, &contiguous, |stream| {
        put_u64(stream, 8, contiguous.size + 1)
    });
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert!(matches!(fs.list("models"), Err(StorageError::Corrupt(_))));

    // Truncated FAT chain: first cluster ends immediately, chain has 1 cluster
    // but the stream needs 3.
    let mut bytes = base.clone();
    let fat_at = built.fat_offset as usize * BS + fragmented.first_cluster as usize * 4;
    put_u32(&mut bytes, fat_at, 0xFFFF_FFFF);
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert!(matches!(
        fs.size("models/fragmented.bin"),
        Err(StorageError::Corrupt(_))
    ));
    let mut fs = ExFat::mount(GuardedDevice::new({
        let mut bytes = base.clone();
        let fat_at = built.fat_offset as usize * BS + fragmented.first_cluster as usize * 4;
        put_u32(&mut bytes, fat_at, 0xFFFF_FFFF);
        bytes
    }))
    .unwrap();
    assert!(matches!(
        fs.read_at("models/fragmented.bin", 0, &mut [0u8; 16]),
        Err(StorageError::Corrupt(_))
    ));

    // Cyclic FAT chain: last cluster points back at the first.
    let mut bytes = base.clone();
    let last = fragmented.first_cluster + (fragmented.clusters - 1) * 2;
    let last_fat = built.fat_offset as usize * BS + last as usize * 4;
    put_u32(&mut bytes, last_fat, fragmented.first_cluster);
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert!(matches!(
        fs.size("models/fragmented.bin"),
        Err(StorageError::Corrupt(_))
    ));
}

#[test]
fn mutation_fuzz_never_panics() {
    let specs = vec![
        FileSpec {
            path: "models/a.bin",
            size: 600,
            fragmented: false,
        },
        FileSpec {
            path: "models/b.bin",
            size: 700,
            fragmented: true,
        },
        FileSpec {
            path: "models/sub/c.txt",
            size: 90,
            fragmented: false,
        },
    ];
    let (base, _) = build_dense(512 * 1024, Some(0), &specs);
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..400 {
        let mut bytes = base.clone();
        let mutations = 1 + (next() % 6) as usize;
        for _ in 0..mutations {
            let at = (next() % bytes.len() as u64) as usize;
            bytes[at] ^= (next() as u8) | 1;
        }
        if let Ok(mut fs) = ExFat::mount(GuardedDevice::new(bytes.clone())) {
            let _ = fs.info();
            let _ = fs.list("");
            let _ = fs.list("models");
            let _ = fs.list("models/sub");
            let _ = fs.size("models/a.bin");
            let _ = fs.size("models/b.bin");
            let _ = fs.size("models/sub/c.txt");
            let mut buf = [0u8; 64];
            let _ = fs.read_at("models/a.bin", 0, &mut buf);
            let _ = fs.read_at("models/b.bin", 100, &mut buf);
            let _ = fs.read_at("models/sub/c.txt", 0, &mut buf);
            let _ = fs.write_atomic("models/a.bin", b"x");
        }
        // Also exercise direct reads on a device that failed to mount.
        let _ = ExFat::mount(GuardedDevice::new(bytes));
    }
}

#[test]
fn builder_rejects_bad_paths_and_small_images() {
    let mut out = Vec::new();
    let files = [FileSpec {
        path: "a/b",
        size: 10,
        fragmented: false,
    }];
    let result = builder::build(512 * 1024, Some(0), &files, |offset, data: &[u8]| {
        out.push((offset, data.len()));
        Ok::<(), ()>(())
    });
    assert!(result.is_ok());
    let bad = [FileSpec {
        path: "../escape",
        size: 1,
        fragmented: false,
    }];
    let result = builder::build(512 * 1024, Some(0), &bad, |_, _| Ok::<(), ()>(()));
    assert!(matches!(result, Err(BuildError::Invalid(_))));
    let result = builder::build(1024, Some(0), &files, |_, _| Ok::<(), ()>(()));
    assert!(matches!(result, Err(BuildError::Invalid(_))));
    // Write errors propagate.
    let result = builder::build(512 * 1024, Some(0), &files, |_, _: &[u8]| {
        Err::<(), &'static str>("disk full")
    });
    assert!(matches!(result, Err(BuildError::Write("disk full"))));
}

#[test]
fn builder_rejects_file_needing_more_than_u32_max_clusters() {
    // At 512-byte clusters this file needs > u32::MAX clusters; the old cast
    // would truncate the cluster count and emit inconsistent metadata.
    let huge = [FileSpec {
        path: "models/huge.bin",
        size: (u64::from(u32::MAX) + 1) * 512,
        fragmented: false,
    }];
    let result = builder::build(512 * 1024, Some(0), &huge, |_, _: &[u8]| Ok::<(), ()>(()));
    assert!(matches!(
        result,
        Err(BuildError::Invalid("image too small for files"))
    ));
}

#[test]
fn macos_generated_image_if_present() {
    // Optional cross-check against an image produced on macOS with
    // `hdiutil`/`newfs_exfat` (raw filesystem bytes in a file). Skips when
    // the environment variable is unset or the file is missing.
    let Ok(path) = std::env::var("BMLLM_EXFAT_MAC_IMAGE") else {
        return;
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    let root = fs.list("").unwrap();
    assert!(!root.is_empty());
    let info = fs.info();
    assert!(info.total_bytes.unwrap() > 0);
    if let Ok(models) = fs.list("models") {
        if models.iter().any(|e| e.name == "hello.gguf") {
            let expected: Vec<u8> = (0..256u16).map(|i| i as u8).collect::<Vec<_>>().repeat(20);
            assert_eq!(fs.read_all("models/hello.gguf").unwrap(), expected);
            assert_eq!(fs.size("MODELS/HELLO.GGUF"), Ok(5120));
        }
        if models.iter().any(|e| e.name == "模型.gguf") {
            assert_eq!(fs.read_all("models/模型.gguf"), Err(StorageError::BadPath));
            assert_eq!(
                fs.read_all_relaxed("models/模型.gguf").unwrap(),
                b"unicode payload"
            );
        }
        if let Ok(nested) = fs.list("models/nested") {
            if nested.iter().any(|e| e.name == "Ünïcode.txt") {
                assert_eq!(
                    fs.read_all("models/nested/Ünïcode.txt"),
                    Err(StorageError::BadPath)
                );
                assert_eq!(
                    fs.read_all_relaxed("models/nested/Ünïcode.txt").unwrap(),
                    b"abc"
                );
            }
        }
    }
}

#[test]
fn coalesced_read_splits_large_runs_and_copies_partial_reads() {
    let big_size = 300 * 1024 + 123;
    let specs = vec![
        FileSpec {
            path: "models/big.bin",
            size: big_size as u64,
            fragmented: false,
        },
        FileSpec {
            path: "models/fragmented.bin",
            size: 300 * 1024 + 123,
            fragmented: true,
        },
    ];
    let (mut bytes, built) = build_dense(1024 * 1024, Some(0), &specs);
    for file in &built.files {
        let data = payload(file.size as usize, 42);
        scatter_file(&mut bytes, file, &data, built.cluster_bytes as usize);
    }
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    let before = fs.io_stats().unwrap();
    let mut got = vec![0u8; big_size];
    assert_eq!(fs.read_at("models/big.bin", 0, &mut got), Ok(big_size));
    assert_eq!(got, payload(big_size, 42));
    let after = fs.io_stats().unwrap();
    assert_eq!(after.max_request_bytes, MAX_REQUEST_BYTES as u64);
    assert!(after.requests - before.requests >= 3);
    // A NoFatChain stream does not need any FAT sector miss.
    assert_eq!(after.cache_misses, before.cache_misses);

    let offset = 1234usize;
    let mut part = vec![0u8; 100 * 1024 + 77];
    assert_eq!(
        fs.read_at("models/fragmented.bin", offset as u64, &mut part),
        Ok(part.len())
    );
    let expected = payload(300 * 1024 + 123, 42);
    assert_eq!(&part[..], &expected[offset..offset + part.len()]);
}

#[test]
fn corrupt_fat_chains_return_typed_errors_on_read() {
    let (base, built, _) = build_sample();
    let fragmented = built
        .files
        .iter()
        .find(|f| f.path == "models/fragmented.bin")
        .unwrap()
        .clone();
    let fat_offset = built.fat_offset as usize * BS;
    let fat_at = |cluster: u32| fat_offset + cluster as usize * 4;
    let last = fragmented.first_cluster + (fragmented.clusters - 1) * 2;

    // Cyclic FAT chain: last cluster points back at the first.
    let mut bytes = base.clone();
    put_u32(&mut bytes, fat_at(last), fragmented.first_cluster);
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert!(matches!(
        fs.read_at("models/fragmented.bin", 0, &mut [0u8; 16]),
        Err(StorageError::Corrupt(_))
    ));

    // Cross-linked chain: tail links back into a middle cluster.
    let mut bytes = base.clone();
    put_u32(&mut bytes, fat_at(last), fragmented.first_cluster + 2);
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert!(matches!(
        fs.read_at("models/fragmented.bin", 0, &mut [0u8; 16]),
        Err(StorageError::Corrupt(_))
    ));

    // Truncated chain: first cluster ends immediately, stream needs 8.
    let mut bytes = base.clone();
    put_u32(&mut bytes, fat_at(fragmented.first_cluster), 0xFFFF_FFFF);
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert!(matches!(
        fs.read_at("models/fragmented.bin", 0, &mut [0u8; 16]),
        Err(StorageError::Corrupt(_))
    ));

    // FAT entry pointing outside the cluster heap.
    let mut bytes = base.clone();
    put_u32(
        &mut bytes,
        fat_at(fragmented.first_cluster),
        built.total_clusters + 2,
    );
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert!(matches!(
        fs.read_at("models/fragmented.bin", 0, &mut [0u8; 16]),
        Err(StorageError::Corrupt(_))
    ));

    // Stream data length larger than the chain, within the cluster heap.
    let mut bytes = base.clone();
    mutate_stream(&mut bytes, &fragmented, |stream| {
        let new_len = fragmented.size + 10 * built.cluster_bytes as u64;
        put_u64(stream, 8, new_len);
        put_u64(stream, 24, new_len);
    });
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    assert!(matches!(
        fs.read_at("models/fragmented.bin", 0, &mut [0u8; 16]),
        Err(StorageError::Corrupt(_))
    ));
}

#[test]
fn fat_sector_cache_counts_hits_and_misses_on_fragmented_chain() {
    let specs = vec![FileSpec {
        path: "models/fragmented-big.bin",
        size: 300 * 1024,
        fragmented: true,
    }];
    let (bytes, built) = build_dense(2 * 1024 * 1024, Some(0), &specs);
    assert!(built.files[0].clusters > 128);
    let mut fs = ExFat::mount(GuardedDevice::new(bytes)).unwrap();
    let before = fs.io_stats().unwrap();
    let data = fs.read_all("models/fragmented-big.bin").unwrap();
    assert_eq!(data.len(), 300 * 1024);
    let after = fs.io_stats().unwrap();
    assert!(after.cache_hits > before.cache_hits);
    assert!(after.cache_misses > before.cache_misses);
}
