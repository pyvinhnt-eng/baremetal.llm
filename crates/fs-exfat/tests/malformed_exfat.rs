//! Deterministic malformed-input tests for `fs_exfat` (Phase 23F,
//! deliverable 2).
//!
//! Each test builds a minimal valid in-memory exFAT volume over
//! `MemBlockDevice` and corrupts one boot field, directory entry or FAT value
//! at a time. Every case must return a typed error or terminate with one;
//! none may panic, hang, or allocate without bound.

use block_device::MemBlockDevice;
use fs_exfat::ExFat;
use storage_api::{FileStore, StorageError as Error};

const BS: usize = 512;
const SECTORS: usize = 1024;
const FAT_OFFSET: u32 = 24;
const FAT_LENGTH: u32 = 8;
const HEAP_OFFSET: u32 = 32;
const SPC_SHIFT: u8 = 1;
const CLUSTER_BYTES: usize = BS << SPC_SHIFT;
const CLUSTERS: u32 = 496;
const LAST_CLUSTER: u32 = CLUSTERS + 1;
const ROOT_CLUSTER: u32 = 2;
const EOC: u32 = 0xffff_ffff;
const BAD_CLUSTER: u32 = 0xffff_fff7;
const ENTRY_FILE: u8 = 0x85;
const ENTRY_STREAM: u8 = 0xc0;
const ENTRY_NAME: u8 = 0xc1;
const ENTRY_BITMAP: u8 = 0x81;
const ENTRY_UPCASE: u8 = 0x82;

fn put_u16(bytes: &mut [u8], at: usize, value: u16) {
    bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_u64(bytes: &mut [u8], at: usize, value: u64) {
    bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

fn boot_sector() -> [u8; BS] {
    let mut boot = [0u8; BS];
    boot[0..3].copy_from_slice(&[0xeb, 0x76, 0x90]);
    boot[3..11].copy_from_slice(b"EXFAT   ");
    put_u64(&mut boot, 72, SECTORS as u64);
    put_u32(&mut boot, 80, FAT_OFFSET);
    put_u32(&mut boot, 84, FAT_LENGTH);
    put_u32(&mut boot, 88, HEAP_OFFSET);
    put_u32(&mut boot, 92, CLUSTERS);
    put_u32(&mut boot, 96, ROOT_CLUSTER);
    put_u16(&mut boot, 104, 0x0100);
    boot[108] = 9;
    boot[109] = SPC_SHIFT;
    boot[110] = 1;
    boot[112] = 0xff;
    boot[510..512].copy_from_slice(&[0x55, 0xaa]);
    boot
}

/// Recompute the boot-region checksum over sectors 0..10 (skipping
/// VolumeFlags and PercentInUse) and copy the main region to the backup.
fn refresh_checksums(bytes: &mut [u8]) {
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
    for chunk in bytes[11 * BS..12 * BS].chunks_exact_mut(4) {
        chunk.copy_from_slice(&checksum.to_le_bytes());
    }
    let main = bytes[..12 * BS].to_vec();
    bytes[12 * BS..24 * BS].copy_from_slice(&main);
}

fn image() -> Vec<u8> {
    let mut bytes = vec![0u8; SECTORS * BS];
    bytes[..BS].copy_from_slice(&boot_sector());
    set_fat(&mut bytes, 0, 0xffff_fff8);
    set_fat(&mut bytes, 1, EOC);
    set_fat(&mut bytes, ROOT_CLUSTER, EOC);
    refresh_checksums(&mut bytes);
    bytes
}

fn set_fat(bytes: &mut [u8], cluster: u32, value: u32) {
    let at = FAT_OFFSET as usize * BS + cluster as usize * 4;
    put_u32(bytes, at, value);
}

fn mount(bytes: &mut [u8]) -> ExFat<MemBlockDevice<'_>> {
    ExFat::mount(MemBlockDevice::new(bytes, BS as u32)).unwrap()
}

fn root_offset() -> usize {
    HEAP_OFFSET as usize * BS
}

fn write_root_entry(bytes: &mut [u8], slot: usize, raw: &[u8; 32]) {
    let off = root_offset() + slot * 32;
    bytes[off..off + 32].copy_from_slice(raw);
}

fn write_root_entries(bytes: &mut [u8], start_slot: usize, entries: &[[u8; 32]]) {
    for (index, entry) in entries.iter().enumerate() {
        write_root_entry(bytes, start_slot + index, entry);
    }
}

fn upcase_ascii(unit: u16) -> u16 {
    if (u16::from(b'a')..=u16::from(b'z')).contains(&unit) {
        unit - 32
    } else {
        unit
    }
}

fn name_hash(units: &[u16]) -> u16 {
    let mut hash = 0u16;
    for &unit in units {
        let mapped = upcase_ascii(unit);
        for byte in mapped.to_le_bytes() {
            hash = ((hash & 1) << 15)
                .wrapping_add(hash >> 1)
                .wrapping_add(u16::from(byte));
        }
    }
    hash
}

fn set_checksum(entries: &[[u8; 32]]) -> u16 {
    let mut sum = 0u16;
    for (index, entry) in entries.iter().enumerate() {
        for (offset, &byte) in entry.iter().enumerate() {
            if index == 0 && matches!(offset, 2 | 3) {
                continue;
            }
            sum = ((sum & 1) << 15)
                .wrapping_add(sum >> 1)
                .wrapping_add(u16::from(byte));
        }
    }
    sum
}

/// Build a File + Stream + File Name entry set for a contiguous or FAT chain.
fn file_set(
    units: &[u16],
    first_cluster: u32,
    data_length: u64,
    no_fat_chain: bool,
) -> Vec<[u8; 32]> {
    let name_entries = units.len().div_ceil(15);
    let secondary_count = 1 + name_entries;
    let mut entries = Vec::with_capacity(1 + secondary_count);
    let mut primary = [0u8; 32];
    primary[0] = ENTRY_FILE;
    primary[1] = secondary_count as u8;
    put_u16(&mut primary, 4, 0x20);
    entries.push(primary);
    let mut stream = [0u8; 32];
    stream[0] = ENTRY_STREAM;
    stream[1] = 0x01 | if no_fat_chain { 0x02 } else { 0 };
    stream[3] = units.len() as u8;
    put_u16(&mut stream, 4, name_hash(units));
    put_u64(&mut stream, 8, data_length);
    put_u32(&mut stream, 20, first_cluster);
    put_u64(&mut stream, 24, data_length);
    entries.push(stream);
    for entry_index in 0..name_entries {
        let mut raw = [0u8; 32];
        raw[0] = ENTRY_NAME;
        for slot in 0..15 {
            let index = entry_index * 15 + slot;
            let value = if index < units.len() {
                units[index]
            } else if index == units.len() {
                0
            } else {
                0xffff
            };
            put_u16(&mut raw, 2 + slot * 2, value);
        }
        entries.push(raw);
    }
    let checksum = set_checksum(&entries);
    put_u16(&mut entries[0], 2, checksum);
    entries
}

fn ascii_units(name: &str) -> Vec<u16> {
    name.encode_utf16().collect()
}

fn install_file(
    bytes: &mut [u8],
    name: &str,
    first_cluster: u32,
    data_length: u64,
    no_fat_chain: bool,
) -> usize {
    let entries = file_set(&ascii_units(name), first_cluster, data_length, no_fat_chain);
    write_root_entries(bytes, 0, &entries);
    entries.len()
}

fn refresh_set_checksum(bytes: &mut [u8], primary_slot: usize) {
    let off = root_offset() + primary_slot * 32;
    let count = bytes[off + 1] as usize;
    let total = 1 + count;
    let mut entries = vec![[0u8; 32]; total];
    for (index, entry) in entries.iter_mut().enumerate() {
        let at = off + index * 32;
        entry.copy_from_slice(&bytes[at..at + 32]);
    }
    let checksum = set_checksum(&entries);
    put_u16(bytes, off + 2, checksum);
}

#[test]
fn zero_and_truncated_boot_regions_are_rejected() {
    let mut zero = vec![0u8; SECTORS * BS];
    assert!(matches!(
        ExFat::mount(MemBlockDevice::new(&mut zero, BS as u32)),
        Err(Error::Corrupt(_))
    ));

    let mut empty = Vec::new();
    assert!(ExFat::mount(MemBlockDevice::new(&mut empty, BS as u32)).is_err());
    let mut short = vec![0u8; 256];
    assert!(ExFat::mount(MemBlockDevice::new(&mut short, BS as u32)).is_err());

    // Valid boot sector truncated to one sector: volume length exceeds device.
    let mut cut = image();
    cut.truncate(BS);
    assert!(matches!(
        ExFat::mount(MemBlockDevice::new(&mut cut, BS as u32)),
        Err(Error::Corrupt(_))
    ));

    // Truncated device with only a zero boot sector.
    let mut zero_one = vec![0u8; BS];
    assert!(ExFat::mount(MemBlockDevice::new(&mut zero_one, BS as u32)).is_err());

    // Unsupported logical block size.
    let mut odd = vec![0u8; 520 * 64];
    assert!(matches!(
        ExFat::mount(MemBlockDevice::new(&mut odd, 520)),
        Err(Error::Unsupported)
    ));
}

#[test]
fn bad_boot_signature_and_checksum_are_rejected() {
    // Corrupt the checksum sector on both copies.
    let mut bytes = image();
    bytes[11 * BS] ^= 0xff;
    bytes[23 * BS] ^= 0xff;
    assert!(matches!(
        ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
        Err(Error::Corrupt(_))
    ));

    for (offset, value) in [(3usize, b'X'), (0, 0x00), (510, 0x00), (511, 0x00)] {
        let mut bytes = image();
        bytes[offset] = value;
        bytes[12 * BS + offset] = value;
        assert!(
            matches!(
                ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
                Err(Error::Corrupt(_))
            ),
            "offset {offset} = {value:#x}"
        );
    }

    // Main boot region corrupt, backup intact: mount falls back and succeeds.
    let mut bytes = image();
    bytes[3] = b'X';
    let mut fs = mount(&mut bytes);
    assert!(fs.info().total_bytes.is_some());
}

#[test]
fn invalid_sector_and_cluster_geometry_is_rejected() {
    // exFAT encodes bytes per sector and sectors per cluster as shifts, so
    // an accepted value is always a power of two; zero/out-of-range shifts
    // are rejected (there is no non-power-of-two encoding to test).
    for shift in [0u8, 1, 8, 13, 255] {
        let mut bytes = image();
        bytes[108] = shift;
        refresh_checksums(&mut bytes);
        assert!(
            matches!(
                ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
                Err(Error::Corrupt(_))
            ),
            "bytes_per_sector_shift={shift}"
        );
    }
    for shift in [17u8, 24, 255] {
        let mut bytes = image();
        bytes[109] = shift;
        refresh_checksums(&mut bytes);
        assert!(
            matches!(
                ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
                Err(Error::Corrupt(_))
            ),
            "sectors_per_cluster_shift={shift}"
        );
    }
    // Large but allowed shift still cannot fit a heap larger than the volume.
    let mut bytes = image();
    bytes[109] = 16;
    refresh_checksums(&mut bytes);
    assert!(matches!(
        ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
        Err(Error::Corrupt(_))
    ));
}

#[test]
fn cluster_count_and_fat_size_inconsistencies_are_rejected() {
    let u32_cases: &[(usize, u32)] = &[
        (80, 12),          // FAT overlaps boot region
        (84, 0),           // FAT length zero
        (84, 1),           // FAT too small for cluster count
        (88, 24),          // heap overlaps FAT
        (88, 2048),        // heap past volume
        (92, 0),           // zero clusters
        (92, 0xffff_fff6), // absurd cluster count
        (92, 2000),        // heap outside volume
        (96, 1),           // root cluster too low
        (96, 600),         // root cluster past heap
    ];
    for &(offset, value) in u32_cases {
        let mut bytes = image();
        put_u32(&mut bytes, offset, value);
        refresh_checksums(&mut bytes);
        assert!(
            matches!(
                ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
                Err(Error::Corrupt(_))
            ),
            "offset {offset} = {value}"
        );
    }
    for (offset, value) in [(72usize, 23u64), (72, u64::MAX)] {
        let mut bytes = image();
        put_u64(&mut bytes, offset, value);
        refresh_checksums(&mut bytes);
        assert!(
            matches!(
                ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
                Err(Error::Corrupt(_))
            ),
            "offset {offset} = {value}"
        );
    }
    // FAT count / active FAT selection inconsistencies.
    let mut bytes = image();
    bytes[110] = 3;
    refresh_checksums(&mut bytes);
    assert!(matches!(
        ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
        Err(Error::Corrupt(_))
    ));
    let mut bytes = image();
    put_u16(&mut bytes, 106, 1);
    refresh_checksums(&mut bytes);
    assert!(matches!(
        ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
        Err(Error::Corrupt(_))
    ));
}

#[test]
fn looping_and_out_of_range_fat_chains_terminate_with_an_error() {
    // A -> B -> A loop.
    let mut bytes = image();
    install_file(&mut bytes, "FILE.BIN", 5, 3 * CLUSTER_BYTES as u64, false);
    set_fat(&mut bytes, 5, 6);
    set_fat(&mut bytes, 6, 5);
    let mut fs = mount(&mut bytes);
    assert!(matches!(fs.size("FILE.BIN"), Err(Error::Corrupt(_))));
    assert!(matches!(
        fs.read_at("FILE.BIN", 0, &mut [0u8; 1]),
        Err(Error::Corrupt(_))
    ));
    assert!(matches!(
        fs.read_at("FILE.BIN", CLUSTER_BYTES as u64 + 5, &mut [0u8; 64]),
        Err(Error::Corrupt(_))
    ));
    assert!(matches!(fs.read_all("FILE.BIN"), Err(Error::Corrupt(_))));

    // Self-loop.
    let mut bytes = image();
    install_file(&mut bytes, "FILE.BIN", 5, 2 * CLUSTER_BYTES as u64, false);
    set_fat(&mut bytes, 5, 5);
    let mut fs = mount(&mut bytes);
    assert!(matches!(fs.size("FILE.BIN"), Err(Error::Corrupt(_))));

    // Chain entries pointing past the cluster heap, free, or bad.
    for next in [
        LAST_CLUSTER + 1,
        LAST_CLUSTER + 10,
        1,
        0,
        BAD_CLUSTER,
        BAD_CLUSTER - 1,
    ] {
        let mut bytes = image();
        install_file(&mut bytes, "FILE.BIN", 5, 2 * CLUSTER_BYTES as u64, false);
        set_fat(&mut bytes, 5, next);
        let mut fs = mount(&mut bytes);
        assert!(
            matches!(fs.size("FILE.BIN"), Err(Error::Corrupt(_))),
            "next={next:#x}"
        );
        assert!(matches!(
            fs.read_at("FILE.BIN", 0, &mut [0u8; 16]),
            Err(Error::Corrupt(_))
        ));
    }

    // Directory entry starting cluster outside the data region.
    for first in [0u32, 1, LAST_CLUSTER + 1, LAST_CLUSTER + 50] {
        let mut bytes = image();
        install_file(&mut bytes, "FILE.BIN", first, CLUSTER_BYTES as u64, false);
        let mut fs = mount(&mut bytes);
        assert!(
            matches!(fs.list(""), Err(Error::Corrupt(_))),
            "first={first:#x}"
        );
        assert!(matches!(fs.size("FILE.BIN"), Err(Error::Corrupt(_))));
    }
}

#[test]
fn directory_entry_size_larger_than_chain_is_rejected() {
    // 2-cluster FAT chain (5 -> 6 -> EOC) but stream claims 4 clusters.
    let mut bytes = image();
    install_file(&mut bytes, "FILE.BIN", 5, 4 * CLUSTER_BYTES as u64, false);
    set_fat(&mut bytes, 5, 6);
    set_fat(&mut bytes, 6, EOC);
    let mut fs = mount(&mut bytes);
    assert!(matches!(fs.size("FILE.BIN"), Err(Error::Corrupt(_))));
    assert!(matches!(
        fs.read_at("FILE.BIN", 0, &mut [0u8; 16]),
        Err(Error::Corrupt(_))
    ));
    assert!(matches!(fs.read_all("FILE.BIN"), Err(Error::Corrupt(_))));

    // Exact fit on the same chain is accepted.
    let mut bytes = image();
    install_file(&mut bytes, "FILE.BIN", 5, 2 * CLUSTER_BYTES as u64, false);
    set_fat(&mut bytes, 5, 6);
    set_fat(&mut bytes, 6, EOC);
    let mut fs = mount(&mut bytes);
    assert_eq!(fs.size("FILE.BIN"), Ok(2 * CLUSTER_BYTES as u64));
    assert_eq!(fs.read_all("FILE.BIN"), Ok(vec![0u8; 2 * CLUSTER_BYTES]));

    // NoFatChain contiguous stream whose extent runs past the heap.
    let mut bytes = image();
    install_file(
        &mut bytes,
        "FILE.BIN",
        LAST_CLUSTER,
        2 * CLUSTER_BYTES as u64,
        true,
    );
    let mut fs = mount(&mut bytes);
    assert!(matches!(fs.list(""), Err(Error::Corrupt(_))));
    assert!(matches!(fs.size("FILE.BIN"), Err(Error::Corrupt(_))));

    // Stream data length larger than the cluster heap.
    let mut bytes = image();
    install_file(
        &mut bytes,
        "FILE.BIN",
        5,
        u64::from(CLUSTERS + 1) * CLUSTER_BYTES as u64,
        true,
    );
    let mut fs = mount(&mut bytes);
    assert!(matches!(fs.size("FILE.BIN"), Err(Error::Corrupt(_))));
}

#[test]
fn file_name_lengths_at_limits_are_enforced() {
    // 15 units (1 name entry) and 255 units (17 name entries) both work.
    for len in [1usize, 15, 16, 255] {
        let mut bytes = image();
        let name = "a".repeat(len);
        let entries = install_file(&mut bytes, &name, 0, 0, false);
        assert!(entries <= 32);
        let mut fs = mount(&mut bytes);
        let listed = fs.list("").unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, name, "len={len}");
        assert_eq!(fs.size(&name), Ok(0), "len={len}");
    }

    // NameLength larger than the number of name entries supplied.
    for (declared, actual_units) in [(16usize, 15usize), (255, 15)] {
        let mut bytes = image();
        let name = "b".repeat(actual_units);
        install_file(&mut bytes, &name, 0, 0, false);
        // Stream entry is slot 1; overwrite NameLength and refresh checksum.
        let stream = root_offset() + 32;
        bytes[stream + 3] = declared as u8;
        refresh_set_checksum(&mut bytes, 0);
        let mut fs = mount(&mut bytes);
        assert!(
            matches!(fs.list(""), Err(Error::Corrupt(_))),
            "declared={declared} actual={actual_units}"
        );
        assert!(matches!(fs.size(&name), Err(Error::Corrupt(_))));
    }

    // NameLength zero.
    let mut bytes = image();
    install_file(&mut bytes, "abc", 0, 0, false);
    bytes[root_offset() + 32 + 3] = 0;
    refresh_set_checksum(&mut bytes, 0);
    let mut fs = mount(&mut bytes);
    assert!(matches!(fs.list(""), Err(Error::Corrupt(_))));

    // NameLength smaller than the number of name entries supplied.
    let mut bytes = image();
    let units = ascii_units("b".repeat(16).as_str());
    let entries = file_set(&units, 0, 0, false);
    write_root_entries(&mut bytes, 0, &entries);
    let stream = root_offset() + 32;
    bytes[stream + 3] = 15;
    refresh_set_checksum(&mut bytes, 0);
    let mut fs = mount(&mut bytes);
    assert!(matches!(fs.list(""), Err(Error::Corrupt(_))));

    // Secondary count 0 or past the 18-entry maximum fails at mount.
    for count in [0u8, 19] {
        let mut bytes = image();
        install_file(&mut bytes, "abc", 0, 0, false);
        bytes[root_offset() + 1] = count;
        refresh_set_checksum(&mut bytes, 0);
        assert!(matches!(
            ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
            Err(Error::Corrupt(_))
        ));
    }

    // Truncated entry set: primary claims 2 secondaries but the directory
    // ends after the primary.
    let mut bytes = image();
    let mut primary = [0u8; 32];
    primary[0] = ENTRY_FILE;
    primary[1] = 2;
    write_root_entry(&mut bytes, 0, &primary);
    let mut fs = mount(&mut bytes);
    assert!(matches!(fs.list(""), Err(Error::Corrupt(_))));
}

#[test]
fn bitmap_and_upcase_cluster_out_of_range_are_rejected() {
    let expected_bitmap_len = u64::from(CLUSTERS).div_ceil(8);
    for first_cluster in [0u32, 1, LAST_CLUSTER + 1, LAST_CLUSTER + 10, 1000] {
        let mut bytes = image();
        let mut raw = [0u8; 32];
        raw[0] = ENTRY_BITMAP;
        put_u32(&mut raw, 20, first_cluster);
        put_u64(&mut raw, 24, expected_bitmap_len);
        write_root_entry(&mut bytes, 0, &raw);
        assert!(
            matches!(
                ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
                Err(Error::Corrupt(_))
            ),
            "bitmap cluster={first_cluster}"
        );
    }

    // Bitmap data length inconsistent with the cluster count.
    for length in [0u64, expected_bitmap_len - 1, expected_bitmap_len + 1] {
        let mut bytes = image();
        let mut raw = [0u8; 32];
        raw[0] = ENTRY_BITMAP;
        put_u32(&mut raw, 20, 4);
        put_u64(&mut raw, 24, length);
        write_root_entry(&mut bytes, 0, &raw);
        assert!(matches!(
            ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
            Err(Error::Corrupt(_))
        ));
    }

    // Valid bitmap entry mounts; a valid bitmap followed by an out-of-range
    // up-case cluster fails mount.
    let bitmap = {
        let mut raw = [0u8; 32];
        raw[0] = ENTRY_BITMAP;
        put_u32(&mut raw, 20, 4);
        put_u64(&mut raw, 24, expected_bitmap_len);
        raw
    };
    let mut bytes = image();
    write_root_entry(&mut bytes, 0, &bitmap);
    let mut fs = mount(&mut bytes);
    assert_eq!(
        fs.info().total_bytes,
        Some(u64::from(CLUSTERS) * CLUSTER_BYTES as u64)
    );

    for first_cluster in [0u32, 1, LAST_CLUSTER + 1, LAST_CLUSTER + 10] {
        let mut bytes = image();
        write_root_entry(&mut bytes, 0, &bitmap);
        let mut raw = [0u8; 32];
        raw[0] = ENTRY_UPCASE;
        put_u32(&mut raw, 4, 0);
        put_u32(&mut raw, 20, first_cluster);
        put_u64(&mut raw, 24, 2);
        write_root_entry(&mut bytes, 1, &raw);
        assert!(
            matches!(
                ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
                Err(Error::Corrupt(_))
            ),
            "upcase cluster={first_cluster}"
        );
    }

    // Up-case table length zero or odd is rejected.
    for length in [0u64, 3, 2 * 65_537] {
        let mut bytes = image();
        let mut raw = [0u8; 32];
        raw[0] = ENTRY_UPCASE;
        put_u32(&mut raw, 20, 4);
        put_u64(&mut raw, 24, length);
        write_root_entry(&mut bytes, 0, &raw);
        assert!(matches!(
            ExFat::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
            Err(Error::Corrupt(_))
        ));
    }

    // Valid up-case table (two zero bytes, checksum zero) mounts.
    let mut bytes = image();
    let mut raw = [0u8; 32];
    raw[0] = ENTRY_UPCASE;
    put_u32(&mut raw, 4, 0);
    put_u32(&mut raw, 20, 4);
    put_u64(&mut raw, 24, 2);
    write_root_entry(&mut bytes, 0, &raw);
    let mut fs = mount(&mut bytes);
    assert!(fs.info().total_bytes.is_some());
}
