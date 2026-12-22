//! exFAT Up-case Table support and NameHash computation.
//!
//! When the root directory has no usable Up-case Table entry (0x82), the
//! spec's mandatory default mapping for ASCII is used: `a`..`z` map to
//! `A`..`Z` and every other code unit maps to itself.

use alloc::vec::Vec;

#[derive(Clone, Debug, Default)]
pub(crate) struct UpCase {
    table: Option<Vec<u16>>,
}

impl UpCase {
    pub fn ascii_default() -> Self {
        Self { table: None }
    }

    pub fn from_table(table: Vec<u16>) -> Self {
        Self { table: Some(table) }
    }

    /// Map a UTF-16 code unit through the loaded table (or the ASCII default).
    /// Code units beyond a short table map to themselves.
    pub fn map(&self, unit: u16) -> u16 {
        match &self.table {
            Some(table) => table.get(unit as usize).copied().unwrap_or(unit),
            None => default_ascii_map(unit),
        }
    }

    /// 16-bit rotate/add NameHash over the up-cased UTF-16LE name bytes.
    pub fn name_hash(&self, units: &[u16]) -> u16 {
        let mut hash = 0u16;
        for &unit in units {
            let mapped = self.map(unit);
            for byte in mapped.to_le_bytes() {
                hash = ((hash & 1) << 15)
                    .wrapping_add(hash >> 1)
                    .wrapping_add(u16::from(byte));
            }
        }
        hash
    }

    pub fn eq_ignore_case(&self, left: &[u16], right: &[u16]) -> bool {
        left.len() == right.len()
            && left
                .iter()
                .zip(right)
                .all(|(&a, &b)| self.map(a) == self.map(b))
    }
}

fn default_ascii_map(unit: u16) -> u16 {
    if (u16::from(b'a')..=u16::from(b'z')).contains(&unit) {
        unit - 32
    } else {
        unit
    }
}

/// 32-bit rotate/add checksum used by the Up-case Table entry.
pub(crate) fn table_checksum(bytes: &[u8]) -> u32 {
    let mut sum = 0u32;
    for &byte in bytes {
        sum = ((sum & 1) << 31)
            .wrapping_add(sum >> 1)
            .wrapping_add(u32::from(byte));
    }
    sum
}

/// Decode UTF-16 units into a UTF-8 `String`; rejects unpaired surrogates.
pub(crate) fn decode_name(units: &[u16]) -> Option<alloc::string::String> {
    let mut out = alloc::string::String::new();
    out.try_reserve(units.len()).ok()?;
    for ch in char::decode_utf16(units.iter().copied()) {
        let ch = ch.ok()?;
        if ch == '\0' {
            return None;
        }
        out.push(ch);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_default_and_table_mapping() {
        let upcase = UpCase::ascii_default();
        assert_eq!(upcase.map(u16::from(b'a')), u16::from(b'A'));
        assert_eq!(upcase.map(u16::from(b'z')), u16::from(b'Z'));
        assert_eq!(upcase.map(u16::from(b'A')), u16::from(b'A'));
        assert_eq!(upcase.map(0x00fc), 0x00fc);

        let table: Vec<u16> = (0..=0x00ffu16)
            .map(|c| if c == 0x00fc { 0x00dc } else { c })
            .collect();
        let upcase = UpCase::from_table(table);
        assert_eq!(upcase.map(0x00fc), 0x00dc);
        assert_eq!(upcase.map(0x0100), 0x0100);
        assert!(upcase.eq_ignore_case(&[0x00fc], &[0x00dc]));
        assert!(!upcase.eq_ignore_case(&[0x00fc], &[0x00db]));
    }

    #[test]
    fn name_hash_is_order_and_case_consistent() {
        let upcase = UpCase::ascii_default();
        let lower: Vec<u16> = "readme.txt".encode_utf16().collect();
        let upper: Vec<u16> = "README.TXT".encode_utf16().collect();
        let other: Vec<u16> = "readme.txu".encode_utf16().collect();
        assert_eq!(upcase.name_hash(&lower), upcase.name_hash(&upper));
        assert_ne!(upcase.name_hash(&lower), upcase.name_hash(&other));
        // Known exFAT example hash for the ASCII name "a": rotate(add(0, 0x61/'a')).
        let a = [u16::from(b'A')];
        let after_first = u16::from(b'A');
        let expected = ((after_first & 1) << 15) + (after_first >> 1);
        assert_eq!(upcase.name_hash(&a), expected);
    }

    #[test]
    fn table_checksum_matches_spec_rotate_add() {
        assert_eq!(table_checksum(&[]), 0);
        assert_eq!(table_checksum(&[1]), 1);
        assert_eq!(table_checksum(&[1, 2]), 0x8000_0002);
    }
}
