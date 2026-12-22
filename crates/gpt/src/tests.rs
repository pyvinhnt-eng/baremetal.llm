extern crate std;

use super::*;
use block_device::{Fault, MemBlockDevice};
use std::vec;
use std::vec::Vec;

const ESP: [u8; 16] = [
    0x28, 0x73, 0x2A, 0xC1, 0x1F, 0xF8, 0xD2, 0x11, 0xBA, 0x4B, 0x00, 0xA0, 0xC9, 0x3E, 0xC9, 0x3B,
];

struct Spec {
    name: &'static str,
    first: u64,
    last: u64,
}

fn put32(b: &mut [u8], off: usize, v: u32) {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn put64(b: &mut [u8], off: usize, v: u64) {
    b[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

/// Standard layout: MBR, primary header, 128x128 array, partitions, backup
/// array, backup header. `bs` bytes per block, `blocks` blocks.
fn build(bs: usize, blocks: u64, parts: &[Spec]) -> Vec<u8> {
    let mut img = vec![0u8; bs * blocks as usize];
    // Protective MBR.
    img[446 + 4] = 0xEE;
    put32(&mut img, 446 + 8, 1);
    put32(&mut img, 446 + 12, (blocks - 1) as u32);
    img[510] = 0x55;
    img[511] = 0xAA;
    let n = 128u32;
    let es = 128u32;
    let array_blocks = (n as usize * es as usize).div_ceil(bs) as u64;
    let mut array = vec![0u8; n as usize * es as usize];
    for (i, p) in parts.iter().enumerate() {
        let e = &mut array[i * 128..(i + 1) * 128];
        e[..16].copy_from_slice(&ESP);
        e[16] = i as u8 + 1;
        put64(e, 32, p.first);
        put64(e, 40, p.last);
        for (k, u) in p.name.encode_utf16().enumerate() {
            e[56 + 2 * k..58 + 2 * k].copy_from_slice(&u.to_le_bytes());
        }
    }
    let acrc = crc32(&array);
    let last = blocks - 1;
    let first_usable = 2 + array_blocks;
    let last_usable = last - 1 - array_blocks;
    let header = |my: u64, alt: u64, entries: u64| {
        let mut h = vec![0u8; bs];
        h[..8].copy_from_slice(b"EFI PART");
        put32(&mut h, 8, 0x0001_0000);
        put32(&mut h, 12, 92);
        put64(&mut h, 24, my);
        put64(&mut h, 32, alt);
        put64(&mut h, 40, first_usable);
        put64(&mut h, 48, last_usable);
        h[56] = 0xD1;
        put64(&mut h, 72, entries);
        put32(&mut h, 80, n);
        put32(&mut h, 84, es);
        put32(&mut h, 88, acrc);
        let c = crc32(&h[..92]);
        put32(&mut h, 16, c);
        h
    };
    img[bs..2 * bs].copy_from_slice(&header(1, last, 2));
    img[2 * bs..2 * bs + array.len()].copy_from_slice(&array);
    let backup_array = last - array_blocks;
    let off = backup_array as usize * bs;
    img[off..off + array.len()].copy_from_slice(&array);
    let off = last as usize * bs;
    img[off..off + bs].copy_from_slice(&header(last, 1, backup_array));
    img
}

fn parts() -> [Spec; 3] {
    [
        Spec {
            name: "boot_a",
            first: 40,
            last: 59,
        },
        Spec {
            name: "userdata",
            first: 60,
            last: 99,
        },
        Spec {
            name: "ünï\u{1F600}",
            first: 100,
            last: 100,
        },
    ]
}

#[test]
fn crc32_known_vector_and_guid_display() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(
        std::format!("{}", Guid(ESP)),
        "C12A7328-F81F-11D2-BA4B-00A0C93EC93B"
    );
}

#[test]
fn valid_image_512() {
    let mut img = build(512, 256, &parts());
    let mut dev = MemBlockDevice::new(&mut img, 512);
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(g.source, Source::Primary);
    assert_eq!(g.primary_problem, None);
    assert_eq!((g.num_entries, g.entry_size), (128, 128));
    let e0 = g.entry(&mut dev, 0).unwrap().unwrap();
    assert_eq!((e0.first_lba, e0.last_lba, e0.block_count()), (40, 59, 20));
    assert!(e0.name_matches("boot_a"));
    assert!(!e0.name_matches("boot"));
    assert!(!e0.name_matches("boot_a2"));
    assert_eq!(g.entry(&mut dev, 3).unwrap(), None);
    assert_eq!(g.entry(&mut dev, 128), Err(GptError::IndexOutOfRange));
    let (i, ud) = g.find_by_name(&mut dev, "userdata").unwrap().unwrap();
    assert_eq!((i, ud.first_lba), (1, 60));
    assert_eq!(g.find_by_name(&mut dev, "nope").unwrap(), None);
    // Non-ASCII + non-BMP name round-trips through UTF-8.
    let e2 = g.entry(&mut dev, 2).unwrap().unwrap();
    let mut out = [0u8; 32];
    let n = e2.name_utf8(&mut out);
    assert_eq!(core::str::from_utf8(&out[..n]).unwrap(), "ünï\u{1F600}");
    let mut small = [0u8; 4];
    let n = e2.name_utf8(&mut small); // 'ü'(2)+'n'(1) fit, 'ï'(2) does not
    assert_eq!(core::str::from_utf8(&small[..n]).unwrap(), "ün");
}

#[test]
fn valid_image_4096_blocks() {
    let mut img = build(4096, 256, &parts());
    let mut dev = MemBlockDevice::new(&mut img, 4096);
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(g.block_size, 4096);
    assert_eq!(g.source, Source::Primary);
    assert_eq!(g.first_usable, 2 + 4);
    let (_, ud) = g.find_by_name(&mut dev, "userdata").unwrap().unwrap();
    assert_eq!((ud.first_lba, ud.last_lba), (60, 99));
    // Partition view reads relative to the partition and refuses writes.
    let mut p = Partition::new(&mut dev, &ud).unwrap();
    assert_eq!(p.info().block_count, 40);
    assert!(p.info().read_only);
    let mut b = vec![0u8; 4096];
    assert!(p.read_blocks(39, &mut b).is_ok());
    assert_eq!(p.read_blocks(40, &mut b), Err(BlockError::OutOfRange));
    assert_eq!(p.write_blocks(0, &b), Err(BlockError::ReadOnly));
}

#[test]
fn corrupted_primary_header_falls_back_to_backup() {
    let mut img = build(512, 256, &parts());
    img[512 + 40] ^= 0xFF; // first_usable, covered by the header CRC
    let mut dev = MemBlockDevice::new(&mut img, 512);
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(g.source, Source::Backup);
    assert_eq!(g.primary_problem, Some(HeaderProblem::BadHeaderCrc));
    let e = g.entry(&mut dev, 1).unwrap().unwrap();
    assert!(e.name_matches("userdata"));
}

#[test]
fn zeroed_primary_and_corrupt_array_fall_back() {
    let mut img = build(512, 256, &parts());
    img[512..1024].fill(0);
    let mut dev = MemBlockDevice::new(&mut img, 512);
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(g.source, Source::Backup);
    assert_eq!(g.primary_problem, Some(HeaderProblem::BadSignature));

    let mut img = build(512, 256, &parts());
    img[2 * 512 + 3] ^= 1; // primary array byte
    let mut dev = MemBlockDevice::new(&mut img, 512);
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(g.source, Source::Backup);
    assert_eq!(g.primary_problem, Some(HeaderProblem::BadArrayCrc));
}

#[test]
fn both_bad_is_an_error() {
    let mut img = build(512, 256, &parts());
    img[512 + 40] ^= 1; // primary header CRC
    let last = 255 * 512;
    img[last + 5] ^= 1; // backup signature
    let mut dev = MemBlockDevice::new(&mut img, 512);
    assert_eq!(
        Gpt::open(&mut dev),
        Err(GptError::NoValidGpt {
            primary: HeaderProblem::BadHeaderCrc,
            backup: HeaderProblem::BadSignature
        })
    );

    // Bad array CRC on both copies.
    let mut img = build(512, 256, &parts());
    img[2 * 512 + 3] ^= 1;
    let backup_array = (255 - 32) * 512;
    img[backup_array + 3] ^= 1;
    let mut dev = MemBlockDevice::new(&mut img, 512);
    assert_eq!(
        Gpt::open(&mut dev),
        Err(GptError::NoValidGpt {
            primary: HeaderProblem::BadArrayCrc,
            backup: HeaderProblem::BadArrayCrc
        })
    );
}

fn rewrite_header(img: &mut [u8], offset: usize, f: impl FnOnce(&mut [u8])) {
    let h = &mut img[offset..offset + 92];
    f(h);
    put32(h, 16, 0);
    let c = crc32(h);
    put32(h, 16, c);
}

#[test]
fn huge_entry_counts_and_sizes_are_rejected_without_reading() {
    for (n, es) in [
        (0xFFFF_FFFFu32, 128u32),
        (MAX_ENTRIES + 1, 128),
        (0, 128),
        (128, 0x1000_0000),
        (128, 64),
        (128, 192),   // not a power of two
        (1024, 4096), // 4 MiB array
    ] {
        let mut img = build(512, 256, &parts());
        rewrite_header(&mut img, 512, |h| {
            put32(h, 80, n);
            put32(h, 84, es);
        });
        // Break the backup too so the primary verdict is visible.
        img[255 * 512 + 8] ^= 1;
        let mut dev = MemBlockDevice::new(&mut img, 512);
        let before = dev.info();
        assert_eq!(
            Gpt::open(&mut dev),
            Err(GptError::NoValidGpt {
                primary: HeaderProblem::BadEntryLayout,
                backup: HeaderProblem::BadRevision
            }),
            "n={n} es={es}"
        );
        assert_eq!(dev.info(), before);
    }
}

#[test]
fn entry_array_pointing_off_device_or_over_header_is_rejected() {
    for lba in [u64::MAX, 255, 1, 0, 254, 3, 223] {
        let mut img = build(512, 256, &parts());
        rewrite_header(&mut img, 512, |h| put64(h, 72, lba));
        img[255 * 512 + 8] ^= 1;
        let mut dev = MemBlockDevice::new(&mut img, 512);
        assert_eq!(
            Gpt::open(&mut dev),
            Err(GptError::NoValidGpt {
                primary: HeaderProblem::ArrayOutOfRange,
                backup: HeaderProblem::BadRevision
            }),
            "entries_lba={lba}"
        );
    }
}

#[test]
fn backup_cannot_point_to_primary_array() {
    let mut img = build(512, 256, &parts());
    img[512] = 0;
    rewrite_header(&mut img, 255 * 512, |h| put64(h, 72, 2));
    let dev: &mut dyn BlockDevice = &mut MemBlockDevice::new(&mut img, 512);
    assert_eq!(
        Gpt::open(dev),
        Err(GptError::NoValidGpt {
            primary: HeaderProblem::BadSignature,
            backup: HeaderProblem::ArrayOutOfRange,
        })
    );
}

#[test]
fn truncated_device() {
    // Tail cut off: the primary says the backup lives past the device end
    // and the new last LBA is not a header.
    let img = build(512, 256, &parts());
    let mut cut = img[..100 * 512].to_vec();
    let mut dev = MemBlockDevice::new(&mut cut, 512);
    assert!(matches!(
        Gpt::open(&mut dev),
        Err(GptError::NoValidGpt {
            primary: HeaderProblem::BadLocation,
            ..
        })
    ));
    // Cut inside the primary array: still unusable, no panic.
    let mut cut = img[..10 * 512].to_vec();
    let mut dev = MemBlockDevice::new(&mut cut, 512);
    assert!(Gpt::open(&mut dev).is_err());
    // Degenerate sizes.
    for blocks in [0usize, 1, 2] {
        let mut tiny = vec![0u8; 512 * blocks];
        let mut dev = MemBlockDevice::new(&mut tiny, 512);
        assert_eq!(Gpt::open(&mut dev), Err(GptError::TooSmall));
    }
    // Trailing partial block is ignored by the device, not an error here.
    let mut odd = img.clone();
    odd.extend_from_slice(&[0u8; 100]);
    let mut dev = MemBlockDevice::new(&mut odd, 512);
    assert_eq!(dev.info().block_count, 256);
    assert!(Gpt::open(&mut dev).is_ok());
}

#[test]
fn missing_protective_mbr() {
    let mut img = build(512, 256, &parts());
    img[510] = 0;
    let mut dev = MemBlockDevice::new(&mut img, 512);
    assert_eq!(Gpt::open(&mut dev), Err(GptError::NoProtectiveMbr));
    assert!(Gpt::open_with(&mut dev, false).is_ok());

    let mut img = build(512, 256, &parts());
    img[446 + 4] = 0x83; // not 0xEE
    let mut dev = MemBlockDevice::new(&mut img, 512);
    assert_eq!(Gpt::open(&mut dev), Err(GptError::NoProtectiveMbr));

    let mut img = build(512, 256, &parts());
    put32(&mut img, 446 + 8, 2);
    let mut dev = MemBlockDevice::new(&mut img, 512);
    assert_eq!(Gpt::open(&mut dev), Err(GptError::NoProtectiveMbr));
}

#[test]
fn unsupported_block_sizes() {
    for bs in [0u32, 256, 520, 8192] {
        let mut mem = vec![0u8; 8192 * 4];
        let mut dev = MemBlockDevice::new(&mut mem, bs);
        assert_eq!(Gpt::open(&mut dev), Err(GptError::UnsupportedBlockSize(bs)));
    }
}

#[test]
fn fatal_device_errors_propagate_instead_of_falling_back() {
    let mut img = build(512, 256, &parts());
    let mut dev = MemBlockDevice::new(&mut img, 512);
    dev.inject(Fault::TimeoutAfter { ops: 0 });
    assert_eq!(
        Gpt::open(&mut dev),
        Err(GptError::Device(BlockError::Timeout))
    );
    // Timeout midway (after the MBR and header) also propagates.
    dev.inject(Fault::TimeoutAfter { ops: 3 });
    assert_eq!(
        Gpt::open(&mut dev),
        Err(GptError::Device(BlockError::Timeout))
    );
}

#[test]
fn never_writes() {
    let mut img = build(512, 256, &parts());
    let snapshot = img.clone();
    {
        let mut dev = MemBlockDevice::new(&mut img, 512);
        // Read-only policy: any write would error; also compare bytes.
        dev.set_read_only(true);
        let g = Gpt::open(&mut dev).unwrap();
        for i in 0..g.num_entries {
            let _ = g.entry(&mut dev, i).unwrap();
        }
        let _ = g.find_by_name(&mut dev, "userdata").unwrap();
    }
    assert_eq!(img, snapshot);
    // Corrupt primary: fallback still writes nothing (no "repair").
    img[512 + 40] ^= 0xFF;
    let corrupted = img.clone();
    let mut dev = MemBlockDevice::new(&mut img, 512);
    Gpt::open(&mut dev).unwrap();
    assert_eq!(dev.bytes(), &corrupted[..]);
}

#[test]
fn bad_entries_are_reported_not_trusted() {
    let mut img = build(512, 256, &parts());
    // Entry 0: first > last; fix the array CRC in both headers by rebuilding.
    let mut array = img[2 * 512..2 * 512 + 128 * 128].to_vec();
    put64(&mut array[..128], 32, 59);
    put64(&mut array[..128], 40, 40);
    // Entry 1 out of usable range.
    put64(&mut array[128..256], 40, 5000);
    let acrc = crc32(&array);
    img[2 * 512..2 * 512 + array.len()].copy_from_slice(&array);
    rewrite_header(&mut img, 512, |h| put32(h, 88, acrc));
    let mut dev = MemBlockDevice::new(&mut img, 512);
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(g.entry(&mut dev, 0), Err(GptError::BadEntry));
    assert_eq!(g.entry(&mut dev, 1), Err(GptError::BadEntry));
    // find_by_name skips bad entries and still finds the good one.
    let (i, _) = g.find_by_name(&mut dev, "ünï\u{1F600}").unwrap().unwrap();
    assert_eq!(i, 2);
}

#[test]
fn overlapping_entries_are_rejected_by_validate_entries() {
    // Overlap at a single shared LBA: the table itself is well-formed, so
    // open succeeds; global validation catches the overlap.
    let overlapping = [
        Spec {
            name: "a",
            first: 40,
            last: 59,
        },
        Spec {
            name: "b",
            first: 59,
            last: 79,
        },
    ];
    let mut img = build(512, 256, &overlapping);
    let mut dev = MemBlockDevice::new(&mut img, 512);
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(g.entry(&mut dev, 0).unwrap().unwrap().last_lba, 59);
    assert_eq!(g.entry(&mut dev, 1).unwrap().unwrap().first_lba, 59);
    assert_eq!(
        g.validate_entries(&mut dev),
        Err(GptError::OverlappingEntries)
    );

    // Fully contained overlap.
    let contained = [
        Spec {
            name: "outer",
            first: 40,
            last: 100,
        },
        Spec {
            name: "inner",
            first: 60,
            last: 70,
        },
    ];
    let mut img = build(512, 256, &contained);
    let mut dev = MemBlockDevice::new(&mut img, 512);
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(
        g.validate_entries(&mut dev),
        Err(GptError::OverlappingEntries)
    );

    // Adjacent ranges (last + 1 == next first) do not overlap.
    let mut img = build(512, 256, &parts());
    let mut dev = MemBlockDevice::new(&mut img, 512);
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(g.validate_entries(&mut dev), Ok(()));

    // A malformed entry is reported even when no overlap exists.
    let mut img = build(512, 256, &parts());
    let mut array = img[2 * 512..2 * 512 + 128 * 128].to_vec();
    put64(&mut array[..128], 32, 99);
    put64(&mut array[..128], 40, 40); // first > last
    let acrc = crc32(&array);
    img[2 * 512..2 * 512 + array.len()].copy_from_slice(&array);
    rewrite_header(&mut img, 512, |h| put32(h, 88, acrc));
    let mut dev = MemBlockDevice::new(&mut img, 512);
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(g.validate_entries(&mut dev), Err(GptError::BadEntry));

    // Device errors during validation propagate instead of being skipped.
    let mut img = build(512, 256, &parts());
    let mut dev = MemBlockDevice::new(&mut img, 512);
    let g = Gpt::open(&mut dev).unwrap();
    dev.inject(Fault::TimeoutAfter { ops: 0 });
    assert_eq!(
        g.validate_entries(&mut dev),
        Err(GptError::Device(BlockError::Timeout))
    );
}

#[test]
fn checked_open_and_find_by_name_reject_overlapping_entries() {
    let overlapping = [
        Spec {
            name: "a",
            first: 40,
            last: 59,
        },
        Spec {
            name: "b",
            first: 59,
            last: 79,
        },
    ];
    let mut img = build(512, 256, &overlapping);
    let mut dev = MemBlockDevice::new(&mut img, 512);
    assert_eq!(
        Gpt::open_checked(&mut dev),
        Err(GptError::OverlappingEntries)
    );
    // Even a lenient open cannot make find_by_name trust overlapping entries.
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(
        g.find_by_name(&mut dev, "a"),
        Err(GptError::OverlappingEntries)
    );
    // Valid tables remain accepted and searchable through checked open.
    let mut img = build(512, 256, &parts());
    let mut dev = MemBlockDevice::new(&mut img, 512);
    let g = Gpt::open_checked(&mut dev).unwrap();
    assert_eq!(g.validate_entries(&mut dev), Ok(()));
    let (i, e) = g.find_by_name(&mut dev, "userdata").unwrap().unwrap();
    assert_eq!((i, e.first_lba, e.last_lba), (1, 60, 99));
}

#[test]
fn different_entry_sizes_and_block_geometries_validate() {
    // entry_size = 256 across 512-byte blocks: multiple entries per block,
    // odd entry index in the second half of a block.
    let bs = 512usize;
    let n = 8u32;
    let es = 256u32;
    let mut img = vec![0u8; bs * 64];
    img[446 + 4] = 0xEE;
    put32(&mut img, 446 + 8, 1);
    put32(&mut img, 446 + 12, 63);
    img[510] = 0x55;
    img[511] = 0xAA;
    let mut array = vec![0u8; (n * es) as usize];
    let e = &mut array[es as usize..2 * es as usize];
    e[..16].copy_from_slice(&ESP);
    e[16] = 7;
    put64(e, 32, 20);
    put64(e, 40, 30);
    for (k, u) in "disk_a".encode_utf16().enumerate() {
        e[56 + 2 * k..58 + 2 * k].copy_from_slice(&u.to_le_bytes());
    }
    let array_blocks = (array.len() as u64).div_ceil(bs as u64);
    let last = 63u64;
    let first_usable = 2 + array_blocks;
    let last_usable = last - 1 - array_blocks;
    img[2 * bs..2 * bs + array.len()].copy_from_slice(&array);
    let backup_array = last - array_blocks;
    let off = backup_array as usize * bs;
    img[off..off + array.len()].copy_from_slice(&array);
    let header = |my: u64, alt: u64, entries: u64| {
        let mut h = vec![0u8; bs];
        h[..8].copy_from_slice(b"EFI PART");
        put32(&mut h, 8, 0x0001_0000);
        put32(&mut h, 12, 92);
        put64(&mut h, 24, my);
        put64(&mut h, 32, alt);
        put64(&mut h, 40, first_usable);
        put64(&mut h, 48, last_usable);
        put64(&mut h, 72, entries);
        put32(&mut h, 80, n);
        put32(&mut h, 84, es);
        put32(&mut h, 88, crc32(&array));
        let c = crc32(&h[..92]);
        put32(&mut h, 16, c);
        h
    };
    img[bs..2 * bs].copy_from_slice(&header(1, last, 2));
    let off = last as usize * bs;
    img[off..off + bs].copy_from_slice(&header(last, 1, backup_array));
    let mut dev = MemBlockDevice::new(&mut img, bs as u32);
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(g.entry_count(), n);
    assert_eq!(g.entry(&mut dev, 0).unwrap(), None);
    let e1 = g.entry(&mut dev, 1).unwrap().unwrap();
    assert!(e1.name_matches("disk_a"));
    assert_eq!(g.validate_entries(&mut dev), Ok(()));
}

#[test]
fn utf16_edge_cases() {
    let mut e = PartitionEntry {
        type_guid: Guid(ESP),
        unique_guid: Guid::ZERO,
        first_lba: 1,
        last_lba: 1,
        attributes: 0,
        name: [0x41; NAME_UNITS], // full 36 units, no NUL
    };
    assert_eq!(e.name_utf16().len(), 36);
    let mut out = [0u8; 64];
    assert_eq!(e.name_utf8(&mut out), 36);
    e.name[0] = 0xD800; // unpaired high surrogate
    e.name[1] = 0;
    assert!(e.name_matches("\u{FFFD}"));
    assert_eq!(e.name_utf8(&mut out), 3);
    e.name = [0; NAME_UNITS];
    assert!(e.name_matches(""));
}
