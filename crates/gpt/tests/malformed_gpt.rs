//! Deterministic malformed-input tests for `gpt` (Phase 23F, deliverable 2).
//!
//! Images are built in memory over `MemBlockDevice`. Every case asserts a
//! typed error, never a panic, and header/entry-count checks reject absurd
//! entry arrays before any read or allocation.

use block_device::{BlockError, MemBlockDevice};
use gpt::{crc32, Gpt, GptError, HeaderProblem, Partition};

const BS: usize = 512;
const BLOCKS: u64 = 256;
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
            name: "extra",
            first: 100,
            last: 100,
        },
    ]
}

fn encode_entry(spec: &Spec) -> Vec<u8> {
    let mut e = vec![0u8; 128];
    e[..16].copy_from_slice(&ESP);
    e[16] = 1;
    put64(&mut e, 32, spec.first);
    put64(&mut e, 40, spec.last);
    for (k, unit) in spec.name.encode_utf16().enumerate() {
        e[56 + 2 * k..58 + 2 * k].copy_from_slice(&unit.to_le_bytes());
    }
    e
}

/// Standard GPT layout with 128 x 128-byte entries on a 256-block disk.
fn build(bs: usize, blocks: u64, parts: &[Spec]) -> Vec<u8> {
    let mut img = vec![0u8; bs * blocks as usize];
    img[446 + 4] = 0xEE;
    put32(&mut img, 446 + 8, 1);
    put32(&mut img, 446 + 12, (blocks - 1) as u32);
    img[510] = 0x55;
    img[511] = 0xAA;
    let n = 128u32;
    let es = 128u32;
    let array_len = n as usize * es as usize;
    let array_blocks = (array_len as u64).div_ceil(bs as u64);
    let mut array = vec![0u8; array_len];
    for (i, p) in parts.iter().enumerate() {
        array[i * 128..(i + 1) * 128].copy_from_slice(&encode_entry(p));
    }
    let last = blocks - 1;
    let first_usable = 2 + array_blocks;
    let last_usable = last - 1 - array_blocks;
    let array_crc = crc32(&array);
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
        put32(&mut h, 88, array_crc);
        let crc = crc32(&h[..92]);
        put32(&mut h, 16, crc);
        h
    };
    img[bs..2 * bs].copy_from_slice(&header(1, last, 2));
    img[2 * bs..2 * bs + array_len].copy_from_slice(&array);
    let backup_array = last - array_blocks;
    let off = backup_array as usize * bs;
    img[off..off + array_len].copy_from_slice(&array);
    let off = last as usize * bs;
    img[off..off + bs].copy_from_slice(&header(last, 1, backup_array));
    img
}

fn rewrite_header(img: &mut [u8], offset: usize, f: impl FnOnce(&mut [u8])) {
    let h = &mut img[offset..offset + 92];
    f(h);
    put32(h, 16, 0);
    put32(h, 16, crc32(h));
}

/// Replace both partition arrays and update both array CRC fields.
fn replace_array(img: &mut [u8], array: &[u8]) {
    let acrc = crc32(array);
    let last = BLOCKS - 1;
    let array_blocks = (array.len() as u64).div_ceil(BS as u64);
    img[2 * BS..2 * BS + array.len()].copy_from_slice(array);
    let backup = (last - array_blocks) as usize * BS;
    img[backup..backup + array.len()].copy_from_slice(array);
    rewrite_header(img, BS, |h| put32(h, 88, acrc));
    rewrite_header(img, last as usize * BS, |h| put32(h, 88, acrc));
}

fn open(img: &mut [u8]) -> Result<Gpt, GptError> {
    let mut dev = MemBlockDevice::new(img, BS as u32);
    Gpt::open_checked(&mut dev)
}

#[test]
fn zeroed_and_truncated_headers_are_rejected() {
    // Protective MBR present, both headers zeroed.
    let mut img = build(BS, BLOCKS, &parts());
    img[BS..2 * BS].fill(0);
    let last = (BLOCKS as usize - 1) * BS;
    img[last..last + BS].fill(0);
    let mut dev = MemBlockDevice::new(&mut img, BS as u32);
    assert_eq!(
        Gpt::open(&mut dev),
        Err(GptError::NoValidGpt {
            primary: HeaderProblem::BadSignature,
            backup: HeaderProblem::BadSignature,
        })
    );

    // Truncated devices smaller than the three-block minimum.
    for blocks in [0usize, 1, 2] {
        let mut tiny = vec![0u8; BS * blocks];
        let mut dev = MemBlockDevice::new(&mut tiny, BS as u32);
        assert_eq!(Gpt::open(&mut dev), Err(GptError::TooSmall));
    }

    // Header present but the device is cut before the backup header.
    let img = build(BS, BLOCKS, &parts());
    let mut cut = img[..100 * BS].to_vec();
    let mut dev = MemBlockDevice::new(&mut cut, BS as u32);
    assert!(matches!(
        Gpt::open(&mut dev),
        Err(GptError::NoValidGpt {
            primary: HeaderProblem::BadLocation,
            ..
        })
    ));
}

#[test]
fn bad_header_crc_is_rejected_but_backup_still_works() {
    // Primary header CRC mismatch: fallback to backup is reported.
    let mut img = build(BS, BLOCKS, &parts());
    img[BS + 40] ^= 0xFF;
    let mut dev = MemBlockDevice::new(&mut img, BS as u32);
    let g = Gpt::open(&mut dev).unwrap();
    assert_eq!(g.primary_problem, Some(HeaderProblem::BadHeaderCrc));

    // Both headers have a bad stored CRC (header fields left unchanged).
    let mut img = build(BS, BLOCKS, &parts());
    put32(&mut img, BS + 16, 0x1234_5678);
    put32(&mut img, (BLOCKS as usize - 1) * BS + 16, 0x1234_5678);
    let mut dev = MemBlockDevice::new(&mut img, BS as u32);
    assert_eq!(
        Gpt::open(&mut dev),
        Err(GptError::NoValidGpt {
            primary: HeaderProblem::BadHeaderCrc,
            backup: HeaderProblem::BadHeaderCrc,
        })
    );
}

#[test]
fn entry_array_crc_mismatch_is_rejected() {
    // Corrupt one byte in each array copy; both headers stay otherwise valid.
    let mut img = build(BS, BLOCKS, &parts());
    img[2 * BS + 3] ^= 1;
    let backup = (BLOCKS as usize - 1 - 32) * BS;
    img[backup + 3] ^= 1;
    let mut dev = MemBlockDevice::new(&mut img, BS as u32);
    assert_eq!(
        Gpt::open(&mut dev),
        Err(GptError::NoValidGpt {
            primary: HeaderProblem::BadArrayCrc,
            backup: HeaderProblem::BadArrayCrc,
        })
    );

    // Header stores the wrong array CRC (header CRC itself is valid) and
    // the backup header is marked as a bad revision so the primary verdict
    // is surfaced.
    let mut img = build(BS, BLOCKS, &parts());
    rewrite_header(&mut img, BS, |h| put32(h, 88, 0));
    img[(BLOCKS as usize - 1) * BS + 8] ^= 1;
    let mut dev = MemBlockDevice::new(&mut img, BS as u32);
    assert_eq!(
        Gpt::open(&mut dev),
        Err(GptError::NoValidGpt {
            primary: HeaderProblem::BadArrayCrc,
            backup: HeaderProblem::BadRevision,
        })
    );
}

#[test]
fn entry_count_times_entry_size_overflow_is_rejected() {
    for (n, es) in [
        (u32::MAX, u32::MAX),
        (u32::MAX, 128),
        (1024, 4096),
        (0, 128),
        (128, 0),
        (128, 0x8000_0000),
        (128, 192),
    ] {
        let mut img = build(BS, BLOCKS, &parts());
        rewrite_header(&mut img, BS, |h| {
            put32(h, 80, n);
            put32(h, 84, es);
        });
        // Mark the backup as a bad revision so the primary verdict is visible.
        img[(BLOCKS as usize - 1) * BS + 8] ^= 1;
        let mut dev = MemBlockDevice::new(&mut img, BS as u32);
        assert_eq!(
            Gpt::open(&mut dev),
            Err(GptError::NoValidGpt {
                primary: HeaderProblem::BadEntryLayout,
                backup: HeaderProblem::BadRevision,
            }),
            "num_entries={n} entry_size={es}"
        );
    }
}

#[test]
fn entry_lba_ranges_outside_disk_or_inverted_are_rejected() {
    let base = build(BS, BLOCKS, &parts());
    let array_len = 128 * 128;
    let base_array = base[2 * BS..2 * BS + array_len].to_vec();
    let bad_ranges: &[(u64, u64)] = &[
        (60, 40),             // first_lba > last_lba
        (40, 20),             // inverted
        (0, 10),              // before first usable LBA
        (1, 10),              // before first usable LBA
        (40, 224),            // last_lba past last usable / disk end
        (40, BLOCKS),         // past the disk
        (u64::MAX, u64::MAX), // far outside the disk
        (40, u64::MAX),       // end overflows a naive range calculation
        (u64::MAX - 1, u64::MAX),
    ];
    for &(first, last) in bad_ranges {
        let mut array = base_array.clone();
        put64(&mut array[0..128], 32, first);
        put64(&mut array[0..128], 40, last);
        let mut img = base.clone();
        replace_array(&mut img, &array);
        let mut dev = MemBlockDevice::new(&mut img, BS as u32);
        let g = Gpt::open(&mut dev).unwrap();
        assert_eq!(
            g.entry(&mut dev, 0),
            Err(GptError::BadEntry),
            "{first}..{last}"
        );
        assert_eq!(g.validate_entries(&mut dev), Err(GptError::BadEntry));
        assert_eq!(g.find_by_name(&mut dev, "boot_a"), Ok(None));
        let mut img2 = img.clone();
        let mut dev2 = MemBlockDevice::new(&mut img2, BS as u32);
        assert_eq!(
            Gpt::open_checked(&mut dev2),
            Err(GptError::BadEntry),
            "{first}..{last}"
        );
    }

    // Partition::new rejects a view whose range escapes the device.
    let mut img = build(BS, BLOCKS, &parts());
    let mut dev = MemBlockDevice::new(&mut img, BS as u32);
    let g = Gpt::open(&mut dev).unwrap();
    let mut entry = g.entry(&mut dev, 0).unwrap().unwrap();
    entry.last_lba = BLOCKS;
    assert_eq!(
        Partition::new(&mut dev, &entry).unwrap_err(),
        BlockError::OutOfRange
    );
    entry.first_lba = 60;
    entry.last_lba = 40;
    assert_eq!(
        Partition::new(&mut dev, &entry).unwrap_err(),
        BlockError::OutOfRange
    );
}

#[test]
fn overlapping_entries_are_rejected() {
    let cases: [&[Spec]; 3] = [
        &[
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
        ],
        &[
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
        ],
        &[
            Spec {
                name: "same1",
                first: 40,
                last: 59,
            },
            Spec {
                name: "same2",
                first: 40,
                last: 59,
            },
        ],
    ];
    for specs in cases {
        let mut img = build(BS, BLOCKS, specs);
        assert_eq!(open(&mut img), Err(GptError::OverlappingEntries));
        let mut dev = MemBlockDevice::new(&mut img, BS as u32);
        let g = Gpt::open(&mut dev).unwrap();
        assert_eq!(
            g.validate_entries(&mut dev),
            Err(GptError::OverlappingEntries)
        );
        assert_eq!(
            g.find_by_name(&mut dev, "a"),
            Err(GptError::OverlappingEntries)
        );
    }
}
