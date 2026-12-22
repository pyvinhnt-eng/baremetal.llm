//! Deterministic malformed-input tests for `fs_fat32` (Phase 23F,
//! deliverable 2).
//!
//! FAT32 requires at least 65,525 clusters, so each test builds a minimal
//! valid in-memory volume (about 32.5 MiB) and corrupts one field or chain at
//! a time. Every case must return a typed error or terminate with one; none
//! may panic, hang, or allocate without bound.

use block_device::MemBlockDevice;
use fs_fat32::Fat32;
use storage_api::{FileStore, StorageError as Error};

const BS: usize = 512;
const FAT_OFFSET: u32 = 32;
const SPC: u8 = 1;
const FAT_SECTORS: u32 = ((65_525u32 + 2) * 4).div_ceil(BS as u32);
const DATA: u32 = FAT_OFFSET + 2 * FAT_SECTORS;
const MIN_CLUSTERS: u32 = 65_525;
const SECTORS: u32 = DATA + MIN_CLUSTERS;
const LAST_CLUSTER: u32 = MIN_CLUSTERS + 1;
const EOC: u32 = 0x0fff_ffff;
const BAD_CLUSTER: u32 = 0x0fff_fff7;

fn put_u16(bytes: &mut [u8], at: usize, value: u16) {
    bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// Minimal valid FAT32 BPB (512-byte sectors, 1 sector per cluster) with the
/// root directory at cluster 2 and both FAT copies initialized.
fn image() -> Vec<u8> {
    let mut bytes = vec![0u8; SECTORS as usize * BS];
    bytes[0] = 0xeb;
    bytes[510..512].copy_from_slice(&[0x55, 0xaa]);
    put_u16(&mut bytes, 11, BS as u16);
    bytes[13] = SPC;
    put_u16(&mut bytes, 14, FAT_OFFSET as u16);
    bytes[16] = 2;
    bytes[21] = 0xf8;
    put_u32(&mut bytes, 32, SECTORS);
    put_u32(&mut bytes, 36, FAT_SECTORS);
    put_u32(&mut bytes, 44, 2);
    put_u16(&mut bytes, 48, 1);
    put_u16(&mut bytes, 50, 6);
    for copy in 0..2 {
        let base = (FAT_OFFSET + copy * FAT_SECTORS) as usize * BS;
        put_u32(&mut bytes, base, 0x0fff_fff8);
        put_u32(&mut bytes, base + 4, EOC);
        put_u32(&mut bytes, base + 8, EOC);
    }
    bytes
}

fn mount(bytes: &mut [u8]) -> Fat32<MemBlockDevice<'_>> {
    Fat32::mount(MemBlockDevice::new(bytes, BS as u32)).unwrap()
}

fn fat_offset(cluster: u32) -> usize {
    FAT_OFFSET as usize * BS + cluster as usize * 4
}

fn set_fat(bytes: &mut [u8], cluster: u32, value: u32) {
    put_u32(bytes, fat_offset(cluster), value);
}

/// Write a short (8.3, uppercase) directory entry at `slot` of the root
/// directory cluster (cluster 2).
fn install_short_entry(bytes: &mut [u8], slot: usize, alias: &[u8; 11], cluster: u32, size: u32) {
    let root = DATA as usize * BS;
    let off = root + slot * 32;
    bytes[off..off + 11].copy_from_slice(alias);
    bytes[off + 11] = 0x20;
    for at in [16, 18, 24] {
        put_u16(bytes, off + at, 0x21);
    }
    put_u16(bytes, off + 20, (cluster >> 16) as u16);
    put_u16(bytes, off + 26, cluster as u16);
    put_u32(bytes, off + 28, size);
}

fn set_entry_cluster(bytes: &mut [u8], slot: usize, cluster: u32) {
    let off = DATA as usize * BS + slot * 32;
    put_u16(bytes, off + 20, (cluster >> 16) as u16);
    put_u16(bytes, off + 26, cluster as u16);
}

#[test]
fn zero_and_truncated_boot_sectors_are_rejected() {
    // All-zero boot sector.
    let mut bytes = image();
    bytes[..BS].fill(0);
    assert!(matches!(
        Fat32::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
        Err(Error::Corrupt(_))
    ));

    // Zero-length and sub-sector devices (no complete boot sector).
    let mut empty = Vec::new();
    assert!(Fat32::mount(MemBlockDevice::new(&mut empty, BS as u32)).is_err());
    let mut short = vec![0u8; 256];
    assert!(Fat32::mount(MemBlockDevice::new(&mut short, BS as u32)).is_err());

    // Valid boot sector but the device is cut to one sector.
    let mut cut = image();
    cut.truncate(BS);
    assert!(matches!(
        Fat32::mount(MemBlockDevice::new(&mut cut, BS as u32)),
        Err(Error::Corrupt(_))
    ));

    // Unsupported logical block size for the device.
    let mut odd = vec![0u8; 520 * 64];
    assert!(matches!(
        Fat32::mount(MemBlockDevice::new(&mut odd, 520)),
        Err(Error::Unsupported)
    ));
}

#[test]
fn bad_boot_signatures_are_rejected() {
    for (offset, value) in [(510, 0), (511, 0), (0, 0), (0, 0xe8)] {
        let mut bytes = image();
        bytes[offset] = value;
        assert!(
            matches!(
                Fat32::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
                Err(Error::Corrupt(_))
            ),
            "offset {offset} = {value:#x}"
        );
    }
}

#[test]
fn invalid_sector_and_cluster_geometry_is_rejected() {
    for bps in [0u16, 256, 768, 1024, 4096] {
        let mut bytes = image();
        put_u16(&mut bytes, 11, bps);
        assert!(
            matches!(
                Fat32::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
                Err(Error::Corrupt(_))
            ),
            "bytes_per_sector={bps}"
        );
    }
    for spc in [0u8, 3, 5, 6, 255] {
        let mut bytes = image();
        bytes[13] = spc;
        assert!(
            matches!(
                Fat32::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
                Err(Error::Corrupt(_))
            ),
            "sectors_per_cluster={spc}"
        );
    }
    // Power of two but cluster bytes exceed the 32 KiB cap.
    let mut bytes = image();
    bytes[13] = 128;
    assert!(matches!(
        Fat32::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
        Err(Error::Corrupt(_))
    ));
}

#[test]
fn cluster_count_and_fat_size_inconsistencies_are_rejected() {
    // Fewer than the 65,525 clusters required by FAT32.
    let mut bytes = image();
    put_u32(&mut bytes, 32, DATA + 100);
    assert!(matches!(
        Fat32::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
        Err(Error::Corrupt(_))
    ));

    // Volume claims more sectors than the device carries.
    let mut bytes = image();
    put_u32(&mut bytes, 32, u32::MAX);
    assert!(matches!(
        Fat32::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
        Err(Error::Corrupt(_))
    ));

    // Zero-length FAT.
    let mut bytes = image();
    put_u32(&mut bytes, 36, 0);
    assert!(matches!(
        Fat32::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
        Err(Error::Corrupt(_))
    ));

    // FAT too small to address all clusters in the volume.
    for fat_sectors in [1u32, FAT_SECTORS - 1] {
        let mut bytes = image();
        put_u32(&mut bytes, 36, fat_sectors);
        assert!(
            matches!(
                Fat32::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
                Err(Error::Corrupt(_))
            ),
            "fat_sectors={fat_sectors}"
        );
    }

    // Root cluster outside the data region.
    for root in [0u32, 1, LAST_CLUSTER + 10] {
        let mut bytes = image();
        put_u32(&mut bytes, 44, root);
        assert!(
            matches!(
                Fat32::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
                Err(Error::Corrupt(_))
            ),
            "root_cluster={root}"
        );
    }
}

#[test]
fn looping_fat_chains_terminate_with_an_error() {
    let mut bytes = image();
    install_short_entry(&mut bytes, 0, b"FILE    BIN", 10, 3 * BS as u32);
    // A -> B -> A.
    set_fat(&mut bytes, 10, 11);
    set_fat(&mut bytes, 11, 10);
    let mut fs = mount(&mut bytes);
    assert!(matches!(fs.size("FILE.BIN"), Err(Error::Corrupt(_))));
    assert!(matches!(
        fs.read_at("FILE.BIN", 0, &mut [0u8; 1]),
        Err(Error::Corrupt(_))
    ));
    assert!(matches!(
        fs.read_at("FILE.BIN", BS as u64 + 5, &mut [0u8; 64]),
        Err(Error::Corrupt(_))
    ));
    assert!(matches!(fs.read_all("FILE.BIN"), Err(Error::Corrupt(_))));

    // Self-loop A -> A.
    let mut bytes = image();
    install_short_entry(&mut bytes, 0, b"FILE    BIN", 10, 2 * BS as u32);
    set_fat(&mut bytes, 10, 10);
    let mut fs = mount(&mut bytes);
    assert!(matches!(fs.size("FILE.BIN"), Err(Error::Corrupt(_))));

    // Root directory chain loop fails cleanly at mount.
    let mut bytes = image();
    set_fat(&mut bytes, 2, 3);
    set_fat(&mut bytes, 3, 2);
    assert!(matches!(
        Fat32::mount(MemBlockDevice::new(&mut bytes, BS as u32)),
        Err(Error::Corrupt(_))
    ));
}

#[test]
fn chains_pointing_past_the_volume_are_rejected() {
    for next in [
        LAST_CLUSTER + 1,
        LAST_CLUSTER + 10,
        1,
        0,
        BAD_CLUSTER,
        0x0fff_fffe,
    ] {
        let mut bytes = image();
        install_short_entry(&mut bytes, 0, b"FILE    BIN", 10, 2 * BS as u32);
        set_fat(&mut bytes, 10, next);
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

    // Directory entry itself starts outside the data region (and chain
    // terminates normally at cluster 10, so only the entry is wrong).
    for first in [0u32, 1, LAST_CLUSTER + 1, LAST_CLUSTER + 100, BAD_CLUSTER] {
        let mut bytes = image();
        install_short_entry(&mut bytes, 0, b"FILE    BIN", 10, BS as u32);
        set_fat(&mut bytes, 10, EOC);
        set_entry_cluster(&mut bytes, 0, first);
        let mut fs = mount(&mut bytes);
        assert!(
            matches!(fs.size("FILE.BIN"), Err(Error::Corrupt(_))),
            "first={first:#x}"
        );
        assert!(matches!(fs.read_all("FILE.BIN"), Err(Error::Corrupt(_))));
    }
}

#[test]
fn directory_entry_size_larger_than_its_chain_is_rejected() {
    let mut bytes = image();
    install_short_entry(&mut bytes, 0, b"FILE    BIN", 10, 2 * BS as u32);
    set_fat(&mut bytes, 10, 11);
    set_fat(&mut bytes, 11, EOC);
    // Exact fit is accepted.
    let mut ok = bytes.clone();
    let mut fs = mount(&mut ok);
    assert_eq!(fs.size("FILE.BIN"), Ok(2 * BS as u64));
    assert_eq!(fs.read_all("FILE.BIN"), Ok(vec![0u8; 2 * BS]));

    for size in [2 * BS as u32 + 1, 3 * BS as u32, u32::MAX] {
        let mut bad = bytes.clone();
        let off = DATA as usize * BS + 28;
        put_u32(&mut bad, off, size);
        let mut fs = mount(&mut bad);
        assert_eq!(
            fs.size("FILE.BIN"),
            Err(Error::Corrupt("FAT file chain too short")),
            "size={size}"
        );
        assert_eq!(
            fs.read_all("FILE.BIN"),
            Err(Error::Corrupt("FAT file chain too short"))
        );
        assert!(matches!(
            fs.read_at("FILE.BIN", 0, &mut [0u8; 1]),
            Err(Error::Corrupt(_))
        ));
    }
}

#[test]
fn file_name_lengths_at_limits_are_enforced() {
    let mut bytes = image();
    let mut fs = mount(&mut bytes);
    // One, two and the maximum 20 long-name entries (255 bytes).
    for len in [1usize, 13, 14, 255] {
        let name = "n".repeat(len);
        let data = [len as u8; 37];
        fs.write_atomic(&name, &data).unwrap();
        assert_eq!(fs.size(&name), Ok(data.len() as u64), "len={len}");
        assert_eq!(fs.read_all(&name).unwrap(), data, "len={len}");
        assert!(fs.list("").unwrap().iter().any(|e| e.name == name));
    }
    // 256 bytes exceeds the storage-api path limit and LFN capacity.
    let too_long = "x".repeat(256);
    assert_eq!(fs.write_atomic(&too_long, b"x"), Err(Error::BadPath));
    assert_eq!(fs.read_at(&too_long, 0, &mut [0u8; 1]), Err(Error::BadPath));
    // Non-ASCII and control characters are rejected at the path contract.
    assert_eq!(
        fs.write_atomic("models/\u{00e9}.bin", b"x"),
        Err(Error::BadPath)
    );
    let _ = fs.into_device();

    // Crafted long entry claiming ordinal 21 (past the 20-entry maximum)
    // followed by a short entry: must fall back, never panic or allocate.
    let mut bytes = image();
    install_short_entry(&mut bytes, 1, b"BAD     TXT", 10, 0);
    set_fat(&mut bytes, 10, EOC);
    let root = DATA as usize * BS;
    bytes[root] = 0x40 | 21;
    bytes[root + 11] = 0x0f;
    bytes[root + 13] = 0x55;
    put_u16(&mut bytes, root + 26, 0);
    let mut fs = mount(&mut bytes);
    let listed = fs.list("").unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "BAD.TXT");
    assert_eq!(fs.size("BAD.TXT"), Ok(0));
}
