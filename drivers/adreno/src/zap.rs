//! The signed ZAP shader file (`a650_zap.mdt`, `a650_zap.b02` or both joined
//! as `a650_zap.elf`). It is untrusted input: this only finds the parts that
//! the secure world wants and checks that they fit. The secure world checks
//! the signature.
//!
//! Layout: a 32-bit little-endian ELF. Program header flags carry Qualcomm's
//! segment type in bits 24 to 26 (2 is the hash segment) and "relocatable" in
//! bit 27, as read from this phone's file.

use crate::pas::ZAP_REGION;

const PT_LOAD: u32 = 1;
const TYPE_MASK: u32 = 7 << 24;
const TYPE_HASH: u32 = 2 << 24;
const RELOCATABLE: u32 = 1 << 27;
const PAGE: u32 = 4096;
/// Most program headers accepted (our limit; this phone's file has 3).
const MAX_HEADERS: u16 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZapError {
    /// Not a 32-bit little-endian ELF with a usable header table.
    Header,
    /// A part lies outside the file.
    Truncated,
    /// Not exactly one hash segment and one loadable segment.
    Segments,
    /// The segment does not fit the reserved region.
    Size,
}

/// The parts of a ZAP file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zap<'a> {
    /// ELF and program headers, then the hash segment, are given to
    /// `INIT_IMAGE` as one block: these two, joined.
    pub headers: &'a [u8],
    pub hashes: &'a [u8],
    /// Copied to the start of the reserved region; the rest is zero.
    pub segment: &'a [u8],
    /// Memory the image occupies, in whole pages.
    pub load_size: u32,
    pub relocatable: bool,
}

fn half(d: &[u8], at: usize) -> Option<u16> {
    let b = d.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn word(d: &[u8], at: usize) -> Option<u32> {
    let b = d.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn part(d: &[u8], at: u32, len: u32) -> Result<&[u8], ZapError> {
    let end = at.checked_add(len).ok_or(ZapError::Truncated)?;
    d.get(at as usize..end as usize).ok_or(ZapError::Truncated)
}

/// Parse the joined file (`a650_zap.elf`).
pub fn parse(file: &[u8]) -> Result<Zap<'_>, ZapError> {
    if file.get(..6) != Some(&[0x7f, b'E', b'L', b'F', 1, 1]) {
        return Err(ZapError::Header);
    }
    let get = |at| word(file, at).ok_or(ZapError::Header);
    let table = get(28)? as usize;
    let size = half(file, 42).ok_or(ZapError::Header)?;
    let count = half(file, 44).ok_or(ZapError::Header)?;
    if table != 52 || size != 32 || count == 0 || count > MAX_HEADERS {
        return Err(ZapError::Header);
    }
    let headers = part(file, 0, 52 + u32::from(count) * 32)?;
    let mut hashes = None;
    let mut load = None;
    for i in 0..usize::from(count) {
        let at = table + i * 32;
        let (kind, flags) = (get(at)?, get(at + 24)?);
        if flags & TYPE_MASK == TYPE_HASH {
            if hashes.replace(at).is_some() {
                return Err(ZapError::Segments);
            }
        } else if kind == PT_LOAD && get(at + 20)? != 0 && load.replace((at, flags)).is_some() {
            return Err(ZapError::Segments);
        }
    }
    let (Some(hash), Some((load, flags))) = (hashes, load) else {
        return Err(ZapError::Segments);
    };
    let hashes = part(file, get(hash + 4)?, get(hash + 16)?)?;
    let segment = part(file, get(load + 4)?, get(load + 16)?)?;
    let memory = get(load + 20)?;
    if hashes.is_empty()
        || segment.is_empty()
        || segment.len() % 4 != 0
        || segment.len() as u64 > u64::from(memory)
        || memory > ZAP_REGION.1
    {
        return Err(ZapError::Size);
    }
    Ok(Zap {
        headers,
        hashes,
        segment,
        load_size: memory.next_multiple_of(PAGE),
        relocatable: flags & RELOCATABLE != 0,
    })
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    /// The three headers of this phone's file; made-up contents.
    const PHONE: [[u32; 8]; 3] = [
        [0, 0, 0, 0, 0x94, 0, 0x0700_0000, 0],
        [
            0,
            0x1000,
            0x6000,
            0x6000,
            0x1a38,
            0x2000,
            0x0220_0000,
            0x1000,
        ],
        [
            1,
            0x3000,
            0x5000,
            0x5000,
            0x68c,
            0x68c,
            0x0800_0007,
            0x10_0000,
        ],
    ];

    fn file(headers: &[[u32; 8]]) -> Vec<u8> {
        let mut f = Vec::from([0x7f, b'E', b'L', b'F', 1, 1, 1]);
        f.resize(28, 0);
        f.extend(52u32.to_le_bytes());
        f.resize(42, 0);
        f.extend(32u16.to_le_bytes());
        f.extend((headers.len() as u16).to_le_bytes());
        f.resize(52, 0);
        f.extend(headers.iter().flatten().flat_map(|w| w.to_le_bytes()));
        f.resize(0x1000, 0);
        f.resize(0x3000, 0x11);
        f.resize(0x3000 + 0x68c, 0x22);
        f
    }

    #[test]
    fn the_phone_file_is_understood() {
        let f = file(&PHONE);
        assert_eq!(f.len(), 13_964);
        let z = parse(&f).unwrap();
        assert_eq!((z.headers.len(), z.hashes.len()), (0x94, 0x1a38));
        assert_eq!(z.segment, &[0x22; 0x68c][..]);
        assert_eq!((z.load_size, z.relocatable), (0x1000, true));
    }

    #[test]
    fn bad_files_are_refused() {
        let bad = |change: fn(&mut Vec<[u32; 8]>)| {
            let mut h = PHONE.to_vec();
            change(&mut h);
            parse(&file(&h)).err()
        };
        assert_eq!(bad(|h| h.truncate(2)), Some(ZapError::Segments));
        assert_eq!(bad(|h| h.push(PHONE[2])), Some(ZapError::Segments));
        assert_eq!(bad(|h| h.push(PHONE[1])), Some(ZapError::Segments));
        assert_eq!(bad(|h| h[2][1] = 0x3004), Some(ZapError::Truncated));
        assert_eq!(bad(|h| h[2][1] = u32::MAX), Some(ZapError::Truncated));
        assert_eq!(bad(|h| h[2][5] = 0x2004), Some(ZapError::Size));
        assert_eq!(bad(|h| h[2][5] = 0x100), Some(ZapError::Size));
        assert_eq!(bad(|h| h[2][4] = 0x68a), Some(ZapError::Size));
        assert_eq!(bad(|h| h[1][4] = 0), Some(ZapError::Size));
        let good = file(&PHONE);
        for cut in 0..good.len() {
            assert!(parse(&good[..cut]).is_err(), "{cut}");
        }
        let mut elf64 = good.clone();
        elf64[4] = 2;
        assert_eq!(parse(&elf64), Err(ZapError::Header));
    }
}
