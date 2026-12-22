//! Read-only parser for Android logical-partition metadata (`liblp`), as used
//! by `super` and by DSU `lp_metadata` image files.
//!
//! Format facts (AOSP `fs_mgr/liblp/include/liblp/metadata_format.h`, read as
//! documentation; independent code). All integers little-endian:
//!
//! * geometry (4096-byte block): magic `0x616c4467` @0, struct_size @4,
//!   SHA-256 @8 (of `struct_size` bytes with the checksum zeroed),
//!   metadata_max_size @40, metadata_slot_count @44, logical_block_size @48.
//! * header (in an image file, right after the geometry block): magic
//!   `0x414c5030` @0, major u16 @4 (10), minor u16 @6, header_size @8,
//!   header SHA-256 @12 (checksum zeroed), tables_size @44, tables SHA-256
//!   @48, then table descriptors (offset, count, entry size) for partitions
//!   @80, extents @92, groups @104, block devices @116. Tables start at
//!   `header_size`, descriptor offsets are relative to that.
//! * partition (52 bytes): name[36], attributes, first_extent_index,
//!   num_extents, group_index.
//! * extent (24 bytes): num_sectors u64 @0, target_type u32 @8 (0 linear,
//!   1 zero), target_data u64 @12 (512-byte sector on the block device),
//!   target_source u32 @20 (block-device index).
//! * block device (64 bytes): first_logical_sector u64 @0, alignment @8,
//!   alignment_offset @12, size u64 @16, partition_name[36] @24, flags @60.

pub const GEOMETRY_MAGIC: u32 = 0x616c_4467;
pub const HEADER_MAGIC: u32 = 0x414c_5030;
pub const GEOMETRY_SIZE: usize = 4096;
const PARTITION_SIZE: u32 = 52;
const EXTENT_SIZE: u32 = 24;
const BLOCK_DEVICE_SIZE: u32 = 64;
/// Upper bound on the tables area accepted by `parse` (matches `image_len`).
const MAX_TABLES_BYTES: usize = 1 << 20;
pub const TARGET_LINEAR: u32 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpError {
    Short,
    BadGeometry,
    GeometryChecksum,
    BadHeader,
    HeaderChecksum,
    TablesChecksum,
    BadTable,
    BadExtent,
}

/// SHA-256 supplied by the caller (this crate has no dependencies).
pub type Sha256Fn = fn(&[u8]) -> [u8; 32];

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn u64_at(b: &[u8], o: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(a)
}

fn checksum_ok(region: &[u8], at: usize, sha: Sha256Fn, scratch: &mut [u8]) -> bool {
    if at.checked_add(32).is_none_or(|end| end > region.len()) || scratch.len() < region.len() {
        return false;
    }
    let s = &mut scratch[..region.len()];
    s.copy_from_slice(region);
    s[at..at + 32].fill(0);
    sha(s) == region[at..at + 32]
}

#[derive(Clone, Copy, Debug)]
struct Table {
    offset: usize,
    count: usize,
    size: usize,
}

/// Verified metadata from an `lp_metadata` image (geometry block first).
#[derive(Debug)]
pub struct LpMetadata<'a> {
    tables: &'a [u8],
    partitions: Table,
    extents: Table,
    block_devices: Table,
    pub major: u16,
    pub minor: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LpExtent {
    pub num_sectors: u64,
    pub target_type: u32,
    pub target_sector: u64,
    pub source: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct LpPartition<'a> {
    raw: &'a [u8],
    pub first_extent: u32,
    pub num_extents: u32,
}

impl LpPartition<'_> {
    /// The NUL-terminated name, or `"?"` if not ASCII.
    pub fn name(&self) -> &str {
        let n = &self.raw[..36];
        let len = n.iter().position(|&c| c == 0).unwrap_or(36);
        core::str::from_utf8(&n[..len]).unwrap_or("?")
    }
}

/// Bytes needed to parse an image whose first `GEOMETRY_SIZE + 256` bytes are
/// in `head`: geometry + header + tables. `None` if the head is not
/// plausibly LP metadata.
pub fn image_len(head: &[u8]) -> Option<usize> {
    if head.len() < GEOMETRY_SIZE + 256 || u32_at(head, 0) != GEOMETRY_MAGIC {
        return None;
    }
    let h = &head[GEOMETRY_SIZE..];
    if u32_at(h, 0) != HEADER_MAGIC {
        return None;
    }
    let header_size = u32_at(h, 8) as usize;
    let tables_size = u32_at(h, 44) as usize;
    if !(128..=256).contains(&header_size) || tables_size > MAX_TABLES_BYTES {
        return None;
    }
    GEOMETRY_SIZE
        .checked_add(header_size)?
        .checked_add(tables_size)
}

impl<'a> LpMetadata<'a> {
    /// Parses and verifies all three checksums. `scratch` must be at least
    /// as long as the tables (used to zero checksum fields).
    pub fn parse(img: &'a [u8], sha: Sha256Fn, scratch: &mut [u8]) -> Result<Self, LpError> {
        if img.len() < GEOMETRY_SIZE + 128 {
            return Err(LpError::Short);
        }
        if u32_at(img, 0) != GEOMETRY_MAGIC {
            return Err(LpError::BadGeometry);
        }
        let gsize = u32_at(img, 4) as usize;
        if !(52..=GEOMETRY_SIZE).contains(&gsize) {
            return Err(LpError::BadGeometry);
        }
        if !checksum_ok(&img[..gsize], 8, sha, scratch) {
            return Err(LpError::GeometryChecksum);
        }
        let h = &img[GEOMETRY_SIZE..];
        if u32_at(h, 0) != HEADER_MAGIC || u16_at(h, 4) != 10 {
            return Err(LpError::BadHeader);
        }
        let header_size = u32_at(h, 8) as usize;
        let tables_size = u32_at(h, 44) as usize;
        if !(128..=256).contains(&header_size) || tables_size > MAX_TABLES_BYTES {
            return Err(LpError::BadHeader);
        }
        let header_end = header_size
            .checked_add(tables_size)
            .ok_or(LpError::BadHeader)?;
        if h.len() < header_end {
            return Err(LpError::Short);
        }
        if !checksum_ok(&h[..header_size], 12, sha, scratch) {
            return Err(LpError::HeaderChecksum);
        }
        let tables = &h[header_size..header_end];
        if sha(tables) != h[48..80] {
            return Err(LpError::TablesChecksum);
        }
        let table = |at: usize, want: u32| -> Result<Table, LpError> {
            let t = Table {
                offset: u32_at(h, at) as usize,
                count: u32_at(h, at + 4) as usize,
                size: u32_at(h, at + 8) as usize,
            };
            let end = t
                .count
                .checked_mul(t.size)
                .and_then(|n| n.checked_add(t.offset));
            if t.size != want as usize || end.is_none_or(|e| e > tables.len()) {
                return Err(LpError::BadTable);
            }
            Ok(t)
        };
        let md = Self {
            partitions: table(80, PARTITION_SIZE)?,
            extents: table(92, EXTENT_SIZE)?,
            block_devices: table(116, BLOCK_DEVICE_SIZE)?,
            tables,
            major: u16_at(h, 4),
            minor: u16_at(h, 6),
        };
        md.validate_extent_ranges()?;
        Ok(md)
    }

    /// Reject partitions whose extent slice is outside the verified extent
    /// table (including `first_extent + num_extents` overflow). Bounded by the
    /// partition table count.
    fn validate_extent_ranges(&self) -> Result<(), LpError> {
        for i in 0..self.partitions.count {
            let raw = self.entry(self.partitions, i);
            let first = u32_at(raw, 40) as usize;
            let count = u32_at(raw, 44) as usize;
            let end = first.checked_add(count).ok_or(LpError::BadExtent)?;
            if end > self.extents.count {
                return Err(LpError::BadExtent);
            }
        }
        Ok(())
    }

    fn entry(&self, t: Table, i: usize) -> &'a [u8] {
        let o = t.offset + i * t.size;
        &self.tables[o..o + t.size]
    }

    pub fn partition_count(&self) -> usize {
        self.partitions.count
    }

    pub fn partition(&self, i: usize) -> Option<LpPartition<'a>> {
        (i < self.partitions.count).then(|| {
            let raw = self.entry(self.partitions, i);
            LpPartition {
                raw,
                first_extent: u32_at(raw, 40),
                num_extents: u32_at(raw, 44),
            }
        })
    }

    pub fn find(&self, name: &str) -> Option<LpPartition<'a>> {
        (0..self.partitions.count)
            .filter_map(|i| self.partition(i))
            .find(|p| p.name() == name)
    }

    /// The `k`-th extent of `p`, bounds-checked against the extent table.
    pub fn extent(&self, p: &LpPartition<'_>, k: u32) -> Option<LpExtent> {
        if k >= p.num_extents {
            return None;
        }
        let i = p.first_extent.checked_add(k)? as usize;
        if i >= self.extents.count {
            return None;
        }
        let e = self.entry(self.extents, i);
        Some(LpExtent {
            num_sectors: u64_at(e, 0),
            target_type: u32_at(e, 8),
            target_sector: u64_at(e, 12),
            source: u32_at(e, 20),
        })
    }

    /// Total sectors of `p` (saturating). Only extents present in the verified
    /// extent table are visited, so a malformed huge `num_extents` cannot
    /// cause an unbounded loop.
    pub fn sectors(&self, p: &LpPartition<'_>) -> u64 {
        let available = self.extents.count.saturating_sub(p.first_extent as usize);
        let count = (p.num_extents as usize).min(available);
        (0..count)
            .filter_map(|k| self.extent(p, k as u32))
            .fold(0u64, |a, e| a.saturating_add(e.num_sectors))
    }

    pub fn block_device_count(&self) -> usize {
        self.block_devices.count
    }

    /// Name of block device `i` (e.g. `userdata` for a DSU).
    pub fn block_device_name(&self, i: usize) -> Option<&'a str> {
        (i < self.block_devices.count).then(|| {
            let n = &self.entry(self.block_devices, i)[24..60];
            let len = n.iter().position(|&c| c == 0).unwrap_or(36);
            core::str::from_utf8(&n[..len]).unwrap_or("?")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    use std::vec;
    use std::vec::Vec;

    fn sha(d: &[u8]) -> [u8; 32] {
        benchmark::sha256::sha256(d)
    }

    fn put32(b: &mut [u8], o: usize, v: u32) {
        b[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn put64(b: &mut [u8], o: usize, v: u64) {
        b[o..o + 8].copy_from_slice(&v.to_le_bytes());
    }

    /// A DSU-like image: block device `userdata`, `system_gsi` (2 extents)
    /// and `userdata_gsi` (1 extent).
    fn image() -> Vec<u8> {
        let mut parts = vec![0u8; 2 * 52];
        parts[..10].copy_from_slice(b"system_gsi");
        put32(&mut parts, 40, 0);
        put32(&mut parts, 44, 2);
        parts[52..64].copy_from_slice(b"userdata_gsi");
        put32(&mut parts, 52 + 40, 2);
        put32(&mut parts, 52 + 44, 1);
        let mut ext = vec![0u8; 3 * 24];
        for (i, (n, s)) in [(16u64, 800u64), (8, 4000), (4096, 9000)]
            .iter()
            .enumerate()
        {
            put64(&mut ext, i * 24, *n);
            put32(&mut ext, i * 24 + 8, TARGET_LINEAR);
            put64(&mut ext, i * 24 + 12, *s);
        }
        let mut groups = vec![0u8; 48];
        groups[..7].copy_from_slice(b"default");
        let mut dev = vec![0u8; 64];
        dev[24..32].copy_from_slice(b"userdata");
        let mut tables = Vec::new();
        let offs = [
            0,
            parts.len(),
            parts.len() + ext.len(),
            parts.len() + ext.len() + 48,
        ];
        tables.extend_from_slice(&parts);
        tables.extend_from_slice(&ext);
        tables.extend_from_slice(&groups);
        tables.extend_from_slice(&dev);
        let mut h = vec![0u8; 128];
        put32(&mut h, 0, HEADER_MAGIC);
        h[4..6].copy_from_slice(&10u16.to_le_bytes());
        put32(&mut h, 8, 128);
        put32(&mut h, 44, tables.len() as u32);
        let ts = sha(&tables);
        h[48..80].copy_from_slice(&ts);
        for (k, (o, n, s)) in [
            (offs[0], 2, 52),
            (offs[1], 3, 24),
            (offs[2], 1, 48),
            (offs[3], 1, 64),
        ]
        .iter()
        .enumerate()
        {
            put32(&mut h, 80 + 12 * k, *o as u32);
            put32(&mut h, 84 + 12 * k, *n);
            put32(&mut h, 88 + 12 * k, *s);
        }
        let hs = sha(&h);
        h[12..44].copy_from_slice(&hs);
        let mut g = vec![0u8; GEOMETRY_SIZE];
        put32(&mut g, 0, GEOMETRY_MAGIC);
        put32(&mut g, 4, 52);
        put32(&mut g, 40, 65536);
        put32(&mut g, 44, 1);
        put32(&mut g, 48, 4096);
        let gs = sha(&g[..52]);
        g[8..40].copy_from_slice(&gs);
        let mut img = g;
        img.extend_from_slice(&h);
        img.extend_from_slice(&tables);
        img
    }

    #[test]
    fn parses_a_dsu_style_image() {
        let img = image();
        assert_eq!(image_len(&img[..GEOMETRY_SIZE + 256]), Some(img.len()));
        let mut scratch = vec![0u8; 8192];
        let md = LpMetadata::parse(&img, sha, &mut scratch).unwrap();
        assert_eq!(md.partition_count(), 2);
        assert_eq!(md.block_device_name(0), Some("userdata"));
        let sys = md.find("system_gsi").unwrap();
        assert_eq!(md.sectors(&sys), 24);
        let data = md.find("userdata_gsi").unwrap();
        assert_eq!(
            md.extent(&data, 0),
            Some(LpExtent {
                num_sectors: 4096,
                target_type: 0,
                target_sector: 9000,
                source: 0
            })
        );
        assert_eq!(md.extent(&data, 1), None);
        assert!(md.find("vendor").is_none());
    }

    #[test]
    fn every_checksum_is_enforced() {
        let mut scratch = vec![0u8; 8192];
        let good = image();
        let mut g = good.clone();
        g[48] ^= 1;
        assert_eq!(
            LpMetadata::parse(&g, sha, &mut scratch).unwrap_err(),
            LpError::GeometryChecksum
        );
        let mut h = good.clone();
        h[GEOMETRY_SIZE + 6] ^= 1;
        assert_eq!(
            LpMetadata::parse(&h, sha, &mut scratch).unwrap_err(),
            LpError::HeaderChecksum
        );
        let mut t = good.clone();
        let n = t.len();
        t[n - 1] ^= 1;
        assert_eq!(
            LpMetadata::parse(&t, sha, &mut scratch).unwrap_err(),
            LpError::TablesChecksum
        );
        assert_eq!(
            LpMetadata::parse(&good[..good.len() - 1], sha, &mut scratch).unwrap_err(),
            LpError::Short
        );
    }

    /// Recompute the tables digest and then the header digest after a test
    /// mutation of header or table bytes.
    fn refresh_checksums(img: &mut [u8]) {
        let h = &mut img[GEOMETRY_SIZE..];
        let header_size = u32_at(h, 8) as usize;
        let tables_size = u32_at(h, 44) as usize;
        let tables = &h[header_size..header_size + tables_size];
        let ts = sha(tables);
        h[48..80].copy_from_slice(&ts);
        h[12..44].fill(0);
        let hs = sha(&h[..header_size]);
        h[12..44].copy_from_slice(&hs);
    }

    fn tables_start(img: &[u8]) -> usize {
        let header_size = u32_at(img, GEOMETRY_SIZE + 8) as usize;
        GEOMETRY_SIZE + header_size
    }

    #[test]
    fn malformed_magic_fields_and_layout_are_rejected() {
        let mut scratch = vec![0u8; 8192];
        let good = image();
        // Geometry magic / struct_size.
        let mut b = good.clone();
        b[0] ^= 1;
        assert_eq!(
            LpMetadata::parse(&b, sha, &mut scratch).unwrap_err(),
            LpError::BadGeometry
        );
        for gsize in [0u32, 51, GEOMETRY_SIZE as u32 + 1] {
            let mut b = good.clone();
            put32(&mut b, 4, gsize);
            assert_eq!(
                LpMetadata::parse(&b, sha, &mut scratch).unwrap_err(),
                LpError::BadGeometry,
                "gsize={gsize}"
            );
        }
        // Header magic and major version.
        let mut b = good.clone();
        b[GEOMETRY_SIZE] ^= 1;
        assert_eq!(
            LpMetadata::parse(&b, sha, &mut scratch).unwrap_err(),
            LpError::BadHeader
        );
        let mut b = good.clone();
        b[GEOMETRY_SIZE + 4..GEOMETRY_SIZE + 6].copy_from_slice(&11u16.to_le_bytes());
        assert_eq!(
            LpMetadata::parse(&b, sha, &mut scratch).unwrap_err(),
            LpError::BadHeader
        );
        // Header size and tables size fields outside the accepted bounds.
        for header_size in [0u32, 127, 257] {
            let mut b = good.clone();
            put32(&mut b, GEOMETRY_SIZE + 8, header_size);
            assert_eq!(
                LpMetadata::parse(&b, sha, &mut scratch).unwrap_err(),
                LpError::BadHeader,
                "header_size={header_size}"
            );
        }
        let mut b = good.clone();
        put32(&mut b, GEOMETRY_SIZE + 44, (MAX_TABLES_BYTES + 1) as u32);
        assert_eq!(
            LpMetadata::parse(&b, sha, &mut scratch).unwrap_err(),
            LpError::BadHeader
        );
        // Truncated header and table area.
        for cut in [GEOMETRY_SIZE, GEOMETRY_SIZE + 127, good.len() - 2] {
            assert_eq!(
                LpMetadata::parse(&good[..cut], sha, &mut scratch).unwrap_err(),
                LpError::Short,
                "cut={cut}"
            );
        }
        // Scratch shorter than a checksummed region: an error, never a panic.
        for len in [0usize, 8, 52, 127] {
            let mut small = vec![0u8; len];
            assert!(
                LpMetadata::parse(&good, sha, &mut small).is_err(),
                "scratch len {len}"
            );
        }
        let mut enough = vec![0u8; 128];
        assert!(LpMetadata::parse(&good, sha, &mut enough).is_ok());
        let mut exact = vec![0u8; 4096];
        assert!(LpMetadata::parse(&good, sha, &mut exact).is_ok());
    }

    #[test]
    fn malformed_table_descriptors_and_extent_counts_are_rejected() {
        let mut scratch = vec![0u8; 8192];
        let good = image();
        // Wrong entry size in the extent descriptor.
        let mut b = good.clone();
        put32(&mut b, GEOMETRY_SIZE + 100, 25);
        refresh_checksums(&mut b);
        assert_eq!(
            LpMetadata::parse(&b, sha, &mut scratch).unwrap_err(),
            LpError::BadTable
        );
        // Huge descriptor count and offset overflowing/extending past tables.
        let mut b = good.clone();
        put32(&mut b, GEOMETRY_SIZE + 96, u32::MAX);
        refresh_checksums(&mut b);
        assert_eq!(
            LpMetadata::parse(&b, sha, &mut scratch).unwrap_err(),
            LpError::BadTable
        );
        let mut b = good.clone();
        put32(&mut b, GEOMETRY_SIZE + 92, u32::MAX);
        refresh_checksums(&mut b);
        assert_eq!(
            LpMetadata::parse(&b, sha, &mut scratch).unwrap_err(),
            LpError::BadTable
        );
        // Partition claims a huge number of extents / an extent slice past
        // the verified extent table.
        let ts = tables_start(&good);
        let mut b = good.clone();
        put32(&mut b, ts + 44, u32::MAX);
        refresh_checksums(&mut b);
        assert_eq!(
            LpMetadata::parse(&b, sha, &mut scratch).unwrap_err(),
            LpError::BadExtent
        );
        let mut b = good.clone();
        put32(&mut b, ts + 52 + 40, u32::MAX);
        refresh_checksums(&mut b);
        assert_eq!(
            LpMetadata::parse(&b, sha, &mut scratch).unwrap_err(),
            LpError::BadExtent
        );
        let mut b = good.clone();
        put32(&mut b, ts + 52 + 44, 1); // partition 1: first=2, count=1
        put32(&mut b, ts + 52 + 40, 3);
        refresh_checksums(&mut b);
        assert_eq!(
            LpMetadata::parse(&b, sha, &mut scratch).unwrap_err(),
            LpError::BadExtent
        );
    }

    #[test]
    fn image_len_rejects_bad_magic_and_bounds() {
        let good = image();
        let head = &good[..GEOMETRY_SIZE + 256];
        assert_eq!(image_len(head), Some(good.len()));
        assert_eq!(image_len(&head[..GEOMETRY_SIZE + 255]), None);
        let mut b = good.clone();
        b[0] ^= 1;
        assert_eq!(image_len(&b[..GEOMETRY_SIZE + 256]), None);
        let mut b = good.clone();
        b[GEOMETRY_SIZE] ^= 1;
        assert_eq!(image_len(&b[..GEOMETRY_SIZE + 256]), None);
        let mut b = good.clone();
        put32(&mut b, GEOMETRY_SIZE + 8, 0);
        assert_eq!(image_len(&b[..GEOMETRY_SIZE + 256]), None);
        let mut b = good.clone();
        put32(&mut b, GEOMETRY_SIZE + 44, (MAX_TABLES_BYTES + 1) as u32);
        assert_eq!(image_len(&b[..GEOMETRY_SIZE + 256]), None);
    }
}
