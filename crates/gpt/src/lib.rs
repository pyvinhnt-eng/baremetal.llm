//! Read-only GUID Partition Table discovery over any [`BlockDevice`].
//!
//! `no_std`, no alloc. This crate **never writes**: it only calls
//! [`BlockDevice::read_blocks`] and its [`Partition`] view refuses writes.
//!
//! Format facts from the UEFI Specification (GUID Partition Table Disk
//! Layout): header at LBA 1 (primary) and the last LBA (backup), signature
//! `"EFI PART"`, revision `0x00010000`, header CRC32 computed with the CRC
//! field zeroed, partition-entry array CRC32 over `num_entries * entry_size`
//! bytes, 128-byte (or `128 * 2^n`) entries with UTF-16LE names, and a
//! protective MBR (type `0xEE`) in LBA 0. Power-of-two logical block sizes
//! from 512 to 4096 bytes are supported.
//!
//! Hostile-input bounds: the entry count is capped at [`MAX_ENTRIES`], the
//! entry size at [`MAX_ENTRY_SIZE`], and the whole array at
//! [`MAX_ARRAY_BYTES`]; every LBA is validated against the device before it
//! is read. Open performs at most `2 * (3 + MAX_ARRAY_BYTES / block_size)`
//! block reads.
#![no_std]

use block_device::{BlockDevice, BlockError, BlockInfo, Lba};
use core::fmt;

/// Largest supported logical block size (bytes).
pub const MAX_BLOCK_SIZE: usize = 4096;
/// Largest accepted `num_entries`.
pub const MAX_ENTRIES: u32 = 1024;
/// Largest accepted `entry_size` (bytes).
pub const MAX_ENTRY_SIZE: u32 = 4096;
/// Largest accepted partition-entry array (bytes).
pub const MAX_ARRAY_BYTES: u64 = 1 << 20;
/// UTF-16 code units in a partition name.
pub const NAME_UNITS: usize = 36;

const SIGNATURE: &[u8; 8] = b"EFI PART";
const REVISION_1_0: u32 = 0x0001_0000;
const MIN_HEADER_SIZE: usize = 92;
const MIN_ENTRY_SIZE: u32 = 128;

/// CRC-32 (IEEE 802.3, reflected, poly `0xEDB88320`) as used by GPT.
pub mod lp;

pub fn crc32(data: &[u8]) -> u32 {
    crc32_update(0xFFFF_FFFF, data) ^ 0xFFFF_FFFF
}

fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for &b in data {
        crc = CRC_TABLE[((crc ^ b as u32) & 0xff) as usize] ^ (crc >> 8);
    }
    crc
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

/// A GPT GUID in on-disk byte order. `Display` prints the standard textual
/// form (first three fields little-endian on disk).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Guid(pub [u8; 16]);

impl Guid {
    /// All-zero GUID (an unused entry's type).
    pub const ZERO: Guid = Guid([0; 16]);

    /// True for the all-zero GUID.
    pub fn is_zero(&self) -> bool {
        self.0 == [0; 16]
    }
}

impl fmt::Display for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let b = &self.0;
        write!(
            f,
            "{:02X}{:02X}{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
            b[3], b[2], b[1], b[0], b[5], b[4], b[7], b[6], b[8], b[9], b[10], b[11], b[12], b[13],
            b[14], b[15]
        )
    }
}

impl fmt::Debug for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Guid({self})")
    }
}

/// Which on-disk header supplied the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Header at LBA 1.
    Primary,
    /// Header at the last LBA (the primary was unusable).
    Backup,
}

/// Why one header (primary or backup) was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderProblem {
    /// The header or array could not be read (I/O error or out of range).
    Unreadable,
    /// Signature is not `"EFI PART"`.
    BadSignature,
    /// Revision is not 1.0.
    BadRevision,
    /// `header_size` outside `92..=block_size`.
    BadHeaderSize,
    /// Header CRC32 mismatch.
    BadHeaderCrc,
    /// `my_lba`/`alternate_lba`/usable range inconsistent with the device.
    BadLocation,
    /// Entry count or size outside the accepted bounds.
    BadEntryLayout,
    /// The entry array extends outside the metadata area for its copy.
    ArrayOutOfRange,
    /// Partition-entry array CRC32 mismatch.
    BadArrayCrc,
}

/// Errors from GPT discovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GptError {
    /// The device reported a non-recoverable error (timeout, not ready, ...).
    Device(BlockError),
    /// Block size is not a power of two in `512..=4096`.
    UnsupportedBlockSize(u32),
    /// Device has fewer than 3 blocks.
    TooSmall,
    /// LBA 0 has no `0x55AA` signature or no protective record starting at LBA 1.
    NoProtectiveMbr,
    /// Neither header produced a valid table.
    NoValidGpt {
        /// Why the primary was rejected.
        primary: HeaderProblem,
        /// Why the backup was rejected.
        backup: HeaderProblem,
    },
    /// Entry index is `>= num_entries`.
    IndexOutOfRange,
    /// An entry's LBA range is inverted or outside the usable area.
    BadEntry,
    /// Two used partition entries claim overlapping LBA ranges.
    OverlappingEntries,
}

impl fmt::Display for GptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Device(e) => write!(f, "device error: {e}"),
            Self::UnsupportedBlockSize(b) => write!(f, "unsupported block size {b}"),
            Self::TooSmall => f.write_str("device too small for GPT"),
            Self::NoProtectiveMbr => f.write_str("no protective MBR"),
            Self::NoValidGpt { primary, backup } => {
                write!(f, "no valid GPT (primary {primary:?}, backup {backup:?})")
            }
            Self::IndexOutOfRange => f.write_str("partition index out of range"),
            Self::BadEntry => f.write_str("inconsistent partition entry"),
            Self::OverlappingEntries => f.write_str("overlapping partition entries"),
        }
    }
}

impl From<BlockError> for GptError {
    fn from(e: BlockError) -> Self {
        Self::Device(e)
    }
}

/// A decoded, used partition entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartitionEntry {
    /// Partition type GUID (never zero for a returned entry).
    pub type_guid: Guid,
    /// Unique partition GUID.
    pub unique_guid: Guid,
    /// First LBA (inclusive).
    pub first_lba: Lba,
    /// Last LBA (inclusive).
    pub last_lba: Lba,
    /// Attribute flags.
    pub attributes: u64,
    /// UTF-16LE name units, NUL-padded.
    pub name: [u16; NAME_UNITS],
}

impl PartitionEntry {
    /// Length in blocks.
    pub fn block_count(&self) -> u64 {
        self.last_lba - self.first_lba + 1
    }

    /// Name units up to (not including) the first NUL.
    pub fn name_utf16(&self) -> &[u16] {
        let n = self.name.iter().position(|&u| u == 0).unwrap_or(NAME_UNITS);
        &self.name[..n]
    }

    /// Writes the name as UTF-8 into `out` (unpaired surrogates become
    /// U+FFFD); returns bytes written. Characters that do not fit whole are
    /// dropped, never split.
    pub fn name_utf8(&self, out: &mut [u8]) -> usize {
        let mut n = 0;
        for c in char::decode_utf16(self.name_utf16().iter().copied()) {
            let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
            let len = c.len_utf8();
            if n + len > out.len() {
                break;
            }
            c.encode_utf8(&mut out[n..n + len]);
            n += len;
        }
        n
    }

    /// True if the decoded name equals `name` exactly.
    pub fn name_matches(&self, name: &str) -> bool {
        let mut it = char::decode_utf16(self.name_utf16().iter().copied())
            .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER));
        for expect in name.chars() {
            if it.next() != Some(expect) {
                return false;
            }
        }
        it.next().is_none()
    }
}

/// A validated GPT: geometry facts only, entries are read on demand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gpt {
    /// Header that supplied the table.
    pub source: Source,
    /// Why the primary was rejected (`None` if it was used).
    pub primary_problem: Option<HeaderProblem>,
    /// Disk GUID.
    pub disk_guid: Guid,
    block_size: u32,
    first_usable: Lba,
    last_usable: Lba,
    entries_lba: Lba,
    num_entries: u32,
    entry_size: u32,
}

fn rd32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn rd64(b: &[u8], off: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[off..off + 8]);
    u64::from_le_bytes(a)
}

fn guid_at(b: &[u8], off: usize) -> Guid {
    let mut g = [0u8; 16];
    g.copy_from_slice(&b[off..off + 16]);
    Guid(g)
}

/// Read error classification: recoverable media problems make a header
/// "unreadable"; everything else propagates.
enum ReadFail {
    Unreadable,
    Fatal(BlockError),
}

fn read_block<D: BlockDevice + ?Sized>(
    dev: &mut D,
    lba: Lba,
    buf: &mut [u8; MAX_BLOCK_SIZE],
    bs: usize,
) -> Result<(), ReadFail> {
    match dev.read_blocks(lba, &mut buf[..bs]) {
        Ok(()) => Ok(()),
        Err(BlockError::OutOfRange | BlockError::Io) => Err(ReadFail::Unreadable),
        Err(e) => Err(ReadFail::Fatal(e)),
    }
}

impl Gpt {
    /// Discover the GPT: protective MBR required, primary header preferred,
    /// backup header as fallback. Never writes.
    ///
    /// This validates the header and entry array layout only; call
    /// [`Gpt::validate_entries`] (or use [`Gpt::open_checked`]) before trusting
    /// partition ranges so overlapping entries are never used.
    pub fn open<D: BlockDevice + ?Sized>(dev: &mut D) -> Result<Self, GptError> {
        Self::open_with(dev, true)
    }

    /// Like [`Gpt::open`], then validates every entry (bounds and distinct
    /// non-overlapping LBA ranges) before returning the table.
    pub fn open_checked<D: BlockDevice + ?Sized>(dev: &mut D) -> Result<Self, GptError> {
        let gpt = Self::open(dev)?;
        gpt.validate_entries(dev)?;
        Ok(gpt)
    }

    /// Like [`Gpt::open`], optionally not requiring the protective MBR.
    pub fn open_with<D: BlockDevice + ?Sized>(
        dev: &mut D,
        require_mbr: bool,
    ) -> Result<Self, GptError> {
        let info = dev.info();
        let bs = info.block_size;
        if !(512..=MAX_BLOCK_SIZE as u32).contains(&bs) || !bs.is_power_of_two() {
            return Err(GptError::UnsupportedBlockSize(bs));
        }
        if info.block_count < 3 {
            return Err(GptError::TooSmall);
        }
        let mut buf = [0u8; MAX_BLOCK_SIZE];
        if require_mbr {
            match read_block(dev, 0, &mut buf, bs as usize) {
                Ok(()) => {}
                Err(ReadFail::Fatal(e)) => return Err(GptError::Device(e)),
                Err(ReadFail::Unreadable) => return Err(GptError::NoProtectiveMbr),
            }
            if !has_protective_mbr(&buf[..bs as usize]) {
                return Err(GptError::NoProtectiveMbr);
            }
        }
        let primary = match try_header(dev, &info, 1, Source::Primary, &mut buf) {
            Ok(g) => return Ok(g),
            Err(HeaderFail::Fatal(e)) => return Err(GptError::Device(e)),
            Err(HeaderFail::Problem(p)) => p,
        };
        let last = info.block_count - 1;
        match try_header(dev, &info, last, Source::Backup, &mut buf) {
            Ok(mut g) => {
                g.primary_problem = Some(primary);
                Ok(g)
            }
            Err(HeaderFail::Fatal(e)) => Err(GptError::Device(e)),
            Err(HeaderFail::Problem(backup)) => Err(GptError::NoValidGpt { primary, backup }),
        }
    }

    /// Number of entry slots, including unused slots.
    pub fn entry_count(&self) -> u32 {
        self.num_entries
    }

    /// Read entry `index` from the same unchanged device given to `open`.
    /// Returns `Ok(None)` for an unused slot.
    pub fn entry<D: BlockDevice + ?Sized>(
        &self,
        dev: &mut D,
        index: u32,
    ) -> Result<Option<PartitionEntry>, GptError> {
        if index >= self.num_entries {
            return Err(GptError::IndexOutOfRange);
        }
        let bs = self.block_size as u64;
        let byte = index as u64 * self.entry_size as u64;
        let lba = self.entries_lba + byte / bs;
        let within = (byte % bs) as usize;
        let mut buf = [0u8; MAX_BLOCK_SIZE];
        dev.read_blocks(lba, &mut buf[..bs as usize])?;
        // entry_size is a power of two <= block size here or a multiple of
        // it; only the first 128 bytes carry data we decode.
        let e = &buf[within..within + MIN_ENTRY_SIZE as usize];
        let type_guid = guid_at(e, 0);
        if type_guid.is_zero() {
            return Ok(None);
        }
        let first_lba = rd64(e, 32);
        let last_lba = rd64(e, 40);
        if first_lba > last_lba || first_lba < self.first_usable || last_lba > self.last_usable {
            return Err(GptError::BadEntry);
        }
        let mut name = [0u16; NAME_UNITS];
        for (i, u) in name.iter_mut().enumerate() {
            *u = u16::from_le_bytes([e[56 + 2 * i], e[57 + 2 * i]]);
        }
        Ok(Some(PartitionEntry {
            type_guid,
            unique_guid: guid_at(e, 16),
            first_lba,
            last_lba,
            attributes: rd64(e, 48),
            name,
        }))
    }

    /// First used entry whose name equals `name` on the same unchanged device
    /// given to `open`. Individual malformed entries are skipped, but
    /// overlapping valid entries are rejected with
    /// [`GptError::OverlappingEntries`] rather than trusted.
    pub fn find_by_name<D: BlockDevice + ?Sized>(
        &self,
        dev: &mut D,
        name: &str,
    ) -> Result<Option<(u32, PartitionEntry)>, GptError> {
        let mut found = None;
        let mut used = [(0u64, 0u64); MAX_ENTRIES as usize];
        let mut used_count = 0usize;
        for i in 0..self.num_entries {
            match self.entry(dev, i) {
                Ok(Some(e)) => {
                    for &(first, last) in &used[..used_count] {
                        if e.first_lba <= last && first <= e.last_lba {
                            return Err(GptError::OverlappingEntries);
                        }
                    }
                    used[used_count] = (e.first_lba, e.last_lba);
                    used_count += 1;
                    if found.is_none() && e.name_matches(name) {
                        found = Some((i, e));
                    }
                }
                Ok(None) | Err(GptError::BadEntry) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(found)
    }

    /// Validate every entry (bounds and distinct non-overlapping ranges).
    /// Returns the first malformed entry or [`GptError::OverlappingEntries`]
    /// when two used partitions share any LBA. Read-only; bounded stack.
    pub fn validate_entries<D: BlockDevice + ?Sized>(&self, dev: &mut D) -> Result<(), GptError> {
        let mut used = [(0u64, 0u64); MAX_ENTRIES as usize];
        let mut used_count = 0usize;
        for i in 0..self.num_entries {
            let Some(entry) = self.entry(dev, i)? else {
                continue;
            };
            for &(first, last) in &used[..used_count] {
                if entry.first_lba <= last && first <= entry.last_lba {
                    return Err(GptError::OverlappingEntries);
                }
            }
            used[used_count] = (entry.first_lba, entry.last_lba);
            used_count += 1;
        }
        Ok(())
    }
}

fn has_protective_mbr(b: &[u8]) -> bool {
    if b[510] != 0x55 || b[511] != 0xAA {
        return false;
    }
    b[446..510]
        .chunks_exact(16)
        .any(|record| record[4] == 0xEE && rd32(record, 8) == 1 && rd32(record, 12) != 0)
}

enum HeaderFail {
    Problem(HeaderProblem),
    Fatal(BlockError),
}

fn try_header<D: BlockDevice + ?Sized>(
    dev: &mut D,
    info: &BlockInfo,
    lba: Lba,
    source: Source,
    buf: &mut [u8; MAX_BLOCK_SIZE],
) -> Result<Gpt, HeaderFail> {
    use HeaderProblem as P;
    let bs = info.block_size as usize;
    match read_block(dev, lba, buf, bs) {
        Ok(()) => {}
        Err(ReadFail::Unreadable) => return Err(HeaderFail::Problem(P::Unreadable)),
        Err(ReadFail::Fatal(e)) => return Err(HeaderFail::Fatal(e)),
    }
    let problem = |p| Err(HeaderFail::Problem(p));
    if &buf[0..8] != SIGNATURE {
        return problem(P::BadSignature);
    }
    if rd32(buf, 8) != REVISION_1_0 {
        return problem(P::BadRevision);
    }
    let header_size = rd32(buf, 12) as usize;
    if !(MIN_HEADER_SIZE..=bs).contains(&header_size) {
        return problem(P::BadHeaderSize);
    }
    let stored_crc = rd32(buf, 16);
    let mut crc = crc32_update(0xFFFF_FFFF, &buf[..16]);
    crc = crc32_update(crc, &[0; 4]);
    crc = crc32_update(crc, &buf[20..header_size]) ^ 0xFFFF_FFFF;
    if crc != stored_crc {
        return problem(P::BadHeaderCrc);
    }
    let my_lba = rd64(buf, 24);
    let alt_lba = rd64(buf, 32);
    let first_usable = rd64(buf, 40);
    let last_usable = rd64(buf, 48);
    let disk_guid = guid_at(buf, 56);
    let entries_lba = rd64(buf, 72);
    let num_entries = rd32(buf, 80);
    let entry_size = rd32(buf, 84);
    let array_crc = rd32(buf, 88);

    let last = info.block_count - 1;
    let expected_alt = if source == Source::Primary { last } else { 1 };
    if my_lba != lba
        || alt_lba != expected_alt
        || first_usable > last_usable
        || first_usable < 2
        || last_usable >= last
    {
        return problem(P::BadLocation);
    }
    if num_entries == 0
        || num_entries > MAX_ENTRIES
        || !(MIN_ENTRY_SIZE..=MAX_ENTRY_SIZE).contains(&entry_size)
        || !entry_size.is_power_of_two()
        || num_entries as u64 * entry_size as u64 > MAX_ARRAY_BYTES
    {
        return problem(P::BadEntryLayout);
    }
    let array_bytes = num_entries as u64 * entry_size as u64;
    let array_blocks = array_bytes.div_ceil(bs as u64);
    let array_end = match entries_lba.checked_add(array_blocks) {
        Some(e) => e,
        None => return problem(P::ArrayOutOfRange),
    };
    // Each copy's array belongs between its own header and the usable LBAs.
    let in_metadata_area = match source {
        Source::Primary => entries_lba > my_lba && array_end <= first_usable,
        Source::Backup => entries_lba > last_usable && array_end <= my_lba,
    };
    if !in_metadata_area {
        return problem(P::ArrayOutOfRange);
    }

    // Stream the array through the one scratch block, CRC-ing as we go.
    let mut crc = 0xFFFF_FFFFu32;
    let mut remaining = array_bytes;
    let mut cur = entries_lba;
    while remaining > 0 {
        match read_block(dev, cur, buf, bs) {
            Ok(()) => {}
            Err(ReadFail::Unreadable) => return problem(P::Unreadable),
            Err(ReadFail::Fatal(e)) => return Err(HeaderFail::Fatal(e)),
        }
        let take = remaining.min(bs as u64) as usize;
        crc = crc32_update(crc, &buf[..take]);
        remaining -= take as u64;
        cur += 1;
    }
    if crc ^ 0xFFFF_FFFF != array_crc {
        return problem(P::BadArrayCrc);
    }
    Ok(Gpt {
        source,
        primary_problem: None,
        block_size: info.block_size,
        disk_guid,
        first_usable,
        last_usable,
        entries_lba,
        num_entries,
        entry_size,
    })
}

/// A read-only block-device view of one partition. Offsets are relative to
/// the partition; every write returns [`BlockError::ReadOnly`].
#[derive(Debug)]
pub struct Partition<'a, D: BlockDevice + ?Sized> {
    dev: &'a mut D,
    first_lba: Lba,
    block_count: Lba,
    block_size: u32,
}

impl<'a, D: BlockDevice + ?Sized> Partition<'a, D> {
    /// View `entry` on `dev`. Fails if the entry does not fit the device.
    pub fn new(dev: &'a mut D, entry: &PartitionEntry) -> Result<Self, BlockError> {
        let info = dev.info();
        if entry.first_lba > entry.last_lba || entry.last_lba >= info.block_count {
            return Err(BlockError::OutOfRange);
        }
        Ok(Self {
            dev,
            first_lba: entry.first_lba,
            block_count: entry.block_count(),
            block_size: info.block_size,
        })
    }
}

impl<D: BlockDevice + ?Sized> BlockDevice for Partition<'_, D> {
    fn info(&self) -> BlockInfo {
        BlockInfo {
            block_size: self.block_size,
            block_count: self.block_count,
            read_only: true,
        }
    }

    fn read_blocks(&mut self, lba: Lba, buf: &mut [u8]) -> Result<(), BlockError> {
        block_device::check_request(&self.info(), lba, buf.len())?;
        self.dev.read_blocks(self.first_lba + lba, buf)
    }

    fn write_blocks(&mut self, _lba: Lba, _buf: &[u8]) -> Result<(), BlockError> {
        Err(BlockError::ReadOnly)
    }
}

#[cfg(test)]
mod tests;
