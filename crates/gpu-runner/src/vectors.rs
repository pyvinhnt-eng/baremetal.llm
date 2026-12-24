//! Test vector files: inputs and expected bits for one package, so a new
//! kernel needs a file and one table row, no code.
//!
//! All fields are little-endian `u32`:
//!
//! ```text
//! "BMTV", version 1, case_count
//! per case:
//!   flags (1 = bench case), scalar_count, buffer_count, groups[3],
//!   data_bytes lo, hi, ops lo, hi
//!   scalar_count scalars, in the package's scalar parameter order
//!   per buffer, in the package's pointer parameter order:
//!     role (1 input, 2 output, 3 both), len, stored
//!     stored input words      (role 1 or 3)
//!     stored expected words   (role 2 or 3)
//! ```
//!
//! `len` is the buffer length in 32-bit words; its contents are the `stored`
//! words repeated cyclically, so a large periodic case stays a small file.
//! Narrower elements are simply packed into the words.

extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;

/// Why a file was refused.
pub type Refused = &'static str;

/// Largest length of one buffer (128 MiB).
pub const MAX_WORDS: usize = 1 << 25;
/// Most groups of one dispatch.
pub const MAX_GROUPS: u64 = 1 << 24;
const MAX_CASES: u32 = 1000;
const MAX_SLOTS: u32 = 32;

/// A buffer's words, stored once and repeated to `len`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Periodic {
    pub stored: Vec<u32>,
    pub len: usize,
}

impl Periodic {
    pub fn get(&self, i: usize) -> u32 {
        self.stored[i % self.stored.len()]
    }

    pub fn expand(&self) -> Vec<u32> {
        (0..self.len).map(|i| self.get(i)).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buffer {
    pub len: usize,
    pub input: Option<Periodic>,
    pub expected: Option<Periodic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub bench: bool,
    pub scalars: Vec<u32>,
    pub groups: [u32; 3],
    pub data_bytes: u64,
    pub ops: u64,
    pub buffers: Vec<Buffer>,
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn word(&mut self) -> Result<u32, Refused> {
        let (head, rest) = self.0.split_first_chunk().ok_or("truncated")?;
        self.0 = rest;
        Ok(u32::from_le_bytes(*head))
    }

    fn words(&mut self, n: usize) -> Result<Vec<u32>, Refused> {
        // Checked before allocating.
        if n > self.0.len() / 4 {
            return Err("truncated");
        }
        (0..n).map(|_| self.word()).collect()
    }

    fn wide(&mut self) -> Result<u64, Refused> {
        Ok(u64::from(self.word()?) | (u64::from(self.word()?) << 32))
    }
}

fn case(r: &mut Reader<'_>) -> Result<Case, Refused> {
    let flags = r.word()?;
    let (scalar_count, buffer_count) = (r.word()?, r.word()?);
    if flags > 1 || scalar_count > MAX_SLOTS || buffer_count > MAX_SLOTS {
        return Err("bad case header");
    }
    let groups = [r.word()?, r.word()?, r.word()?];
    let total = groups
        .iter()
        .try_fold(1u64, |n, &g| n.checked_mul(u64::from(g)));
    if !matches!(total, Some(1..=MAX_GROUPS)) {
        return Err("bad group counts");
    }
    let data_bytes = r.wide()?;
    let ops = r.wide()?;
    let scalars = r.words(scalar_count as usize)?;
    let mut buffers = Vec::new();
    for _ in 0..buffer_count {
        let role = r.word()?;
        let len = r.word()? as usize;
        let stored = r.word()? as usize;
        if !(1..=3).contains(&role) || len == 0 || len > MAX_WORDS || stored == 0 || stored > len {
            return Err("bad buffer header");
        }
        let mut side = |present: bool| {
            present
                .then(|| r.words(stored).map(|stored| Periodic { stored, len }))
                .transpose()
        };
        buffers.push(Buffer {
            len,
            input: side(role & 1 != 0)?,
            expected: side(role & 2 != 0)?,
        });
    }
    Ok(Case {
        bench: flags == 1,
        scalars,
        groups,
        data_bytes,
        ops,
        buffers,
    })
}

pub fn parse(bytes: &[u8]) -> Result<Vec<Case>, Refused> {
    let mut r = Reader(bytes);
    if r.word()? != u32::from_le_bytes(*b"BMTV") || r.word()? != 1 {
        return Err("not a version 1 vector file");
    }
    let count = r.word()?;
    if count == 0 || count > MAX_CASES {
        return Err("bad case count");
    }
    let cases = (0..count)
        .map(|_| case(&mut r))
        .collect::<Result<Vec<_>, _>>()?;
    if !r.0.is_empty() {
        return Err("trailing bytes");
    }
    Ok(cases)
}

/// The writer, for tests and as a reference for generators.
pub fn write(cases: &[Case]) -> Vec<u8> {
    let mut w = vec![u32::from_le_bytes(*b"BMTV"), 1, cases.len() as u32];
    for c in cases {
        w.extend([u32::from(c.bench), c.scalars.len() as u32]);
        w.push(c.buffers.len() as u32);
        w.extend(c.groups);
        for v in [c.data_bytes, c.ops] {
            w.extend([v as u32, (v >> 32) as u32]);
        }
        w.extend(&c.scalars);
        for b in &c.buffers {
            let role = u32::from(b.input.is_some()) | (u32::from(b.expected.is_some()) << 1);
            let sides = [&b.input, &b.expected];
            let stored = sides
                .iter()
                .find_map(|s| s.as_ref())
                .map_or(0, |p| p.stored.len());
            w.extend([role, b.len as u32, stored as u32]);
            for side in sides.into_iter().flatten() {
                w.extend(&side.stored);
            }
        }
    }
    w.iter().flat_map(|w| w.to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Case> {
        let p = |stored: &[u32], len| Periodic {
            stored: stored.to_vec(),
            len,
        };
        vec![Case {
            bench: true,
            scalars: vec![5],
            groups: [1, 1, 1],
            data_bytes: 1 << 40,
            ops: 7,
            buffers: vec![
                Buffer {
                    len: 5,
                    input: Some(p(&[1, 2], 5)),
                    expected: None,
                },
                Buffer {
                    len: 3,
                    input: Some(p(&[3], 3)),
                    expected: Some(p(&[4], 3)),
                },
            ],
        }]
    }

    #[test]
    fn round_trip_and_refusals() {
        let cases = sample();
        let bytes = write(&cases);
        assert_eq!(parse(&bytes).unwrap(), cases);
        assert_eq!(
            cases[0].buffers[0].input.as_ref().unwrap().expand(),
            [1, 2, 1, 2, 1]
        );
        for n in 0..bytes.len() {
            assert!(parse(&bytes[..n]).is_err(), "{n}");
        }
        let mut long = bytes.clone();
        long.extend([0; 4]);
        assert!(parse(&long).is_err());
        // Every header word set to the largest value: refused, never a panic.
        for at in (0..bytes.len()).step_by(4) {
            let mut bad = bytes.clone();
            bad[at..at + 4].fill(0xff);
            let _ = parse(&bad);
        }
        let mut c = sample();
        c[0].groups = [0, 1, 1];
        assert!(parse(&write(&c)).is_err());
        c[0].groups = [u32::MAX; 3];
        assert!(parse(&write(&c)).is_err());
        c = sample();
        c[0].buffers[0].len = MAX_WORDS + 1;
        assert!(parse(&write(&c)).is_err());
    }
}
