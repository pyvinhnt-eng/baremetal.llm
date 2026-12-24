//! GMU firmware image parsing. The image is untrusted input.
//!
//! `a650_gmu.bin` is a list of blocks `{addr, size, type, value, data}`
//! (`ADRENO-HARDWARE.md` section 4). The documents do not give the field
//! widths or positions, so the caller states them in [`BlockLayout`].

/// ITCM: GMU address 0, 16 KiB.
pub const ITCM: (u32, u32) = (0, 0x4000);
/// DTCM: GMU address `0x10004000`, 16 KiB.
pub const DTCM: (u32, u32) = (0x1000_4000, 0x4000);
/// Instruction cache mapping: `0x4000` up to 16 MiB.
pub const ICACHE: (u32, u32) = (0x4000, 0x0100_0000 - 0x4000);
/// Dummy mapping, 4 KiB.
pub const DUMMY: (u32, u32) = (0x6000_0000, 0x1000);
/// Every GMU address is below this.
pub const GMU_VA_LIMIT: u32 = 0x8000_0000;
/// Most blocks accepted (our limit).
pub const MAX_BLOCKS: usize = 64;
/// Most extra windows.
pub const MAX_WINDOWS: usize = 8;

/// How a block header is laid out, in 32-bit little-endian words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockLayout {
    /// Words before the data.
    pub header_words: u32,
    pub addr_word: u32,
    pub size_word: u32,
    pub type_word: u32,
    pub value_word: u32,
    /// Whether the size field counts bytes (otherwise words).
    pub size_in_bytes: bool,
}

/// Where a block is loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Itcm,
    Dtcm,
    /// Memory mapped at the block's address.
    Memory,
}

/// A range of GMU addresses a block may be loaded into, besides the fixed
/// ones (for example the data cache, whose range the documents do not give).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub base: u32,
    pub len: u32,
}

/// One accepted block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FwBlock<'a> {
    pub addr: u32,
    pub target: Target,
    pub kind: u32,
    pub value: u32,
    /// A multiple of four bytes, not empty.
    pub data: &'a [u8],
}

impl FwBlock<'_> {
    pub fn words(&self) -> impl Iterator<Item = u32> + '_ {
        self.data
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
    }
}

/// The layout of this phone's `a650_gmu.bin`, read from its block headers.
pub const A650_LAYOUT: BlockLayout = BlockLayout {
    header_words: 4,
    addr_word: 0,
    size_word: 1,
    type_word: 2,
    value_word: 3,
    size_in_bytes: true,
};

/// Types of the headers without data that this phone's image has: memory the
/// firmware needs, and its log.
const MAP_KINDS: [u32; 2] = [1, 7];
/// Most headers without data.
pub const MAX_MAPS: usize = 16;

/// Memory the firmware needs at `addr`, given by a header without data whose
/// value is the length. The caller maps it, zeroed, before the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FwMap {
    pub addr: u32,
    pub len: u32,
    pub target: Target,
}

/// Why an image was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FwError {
    /// The layout or a window is not usable.
    Layout,
    Empty,
    /// A header or data runs past the end of the image.
    Truncated,
    /// An address or size that is zero or not a multiple of four.
    Size,
    /// A block that is not wholly inside one window.
    OutOfWindow,
    Overlap,
    TooMany,
    /// Nothing is loaded at ITCM address 0.
    NoEntry,
}

/// A parsed image.
#[derive(Clone, Copy, Debug)]
pub struct Firmware<'a> {
    blocks: [Option<FwBlock<'a>>; MAX_BLOCKS],
    maps: [Option<FwMap>; MAX_MAPS],
}

impl<'a> Firmware<'a> {
    pub fn blocks(&self) -> impl Iterator<Item = FwBlock<'a>> + '_ {
        self.blocks.iter().map_while(|b| *b)
    }

    pub fn maps(&self) -> impl Iterator<Item = FwMap> + '_ {
        self.maps.iter().map_while(|m| *m)
    }
}

/// `[a, a+al)` and `[b, b+bl)` share a byte. Both ends are below 2^33.
fn overlaps(a: u32, al: u32, b: u32, bl: u32) -> bool {
    u64::from(a) < u64::from(b) + u64::from(bl) && u64::from(b) < u64::from(a) + u64::from(al)
}

fn inside(addr: u32, len: u32, (base, size): (u32, u32)) -> bool {
    addr >= base && u64::from(addr) + u64::from(len) <= u64::from(base) + u64::from(size)
}

fn word(image: &[u8], at: usize) -> Result<u32, FwError> {
    let end = at.checked_add(4).ok_or(FwError::Truncated)?;
    let b = image.get(at..end).ok_or(FwError::Truncated)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn check_inputs(layout: &BlockLayout, extra: &[Window]) -> Result<(), FwError> {
    let fields = [
        layout.addr_word,
        layout.size_word,
        layout.type_word,
        layout.value_word,
    ];
    let header = layout.header_words;
    if !(4..=64).contains(&header)
        || fields.iter().any(|&f| f >= header)
        || fields
            .iter()
            .enumerate()
            .any(|(i, f)| fields[..i].contains(f))
        || extra.len() > MAX_WINDOWS
    {
        return Err(FwError::Layout);
    }
    for (i, w) in extra.iter().enumerate() {
        let clash = [ITCM, DTCM, ICACHE, DUMMY]
            .iter()
            .any(|&(b, l)| overlaps(w.base, w.len, b, l))
            || extra
                .iter()
                .take(i)
                .any(|o| overlaps(w.base, w.len, o.base, o.len));
        if w.len == 0 || u64::from(w.base) + u64::from(w.len) > u64::from(GMU_VA_LIMIT) || clash {
            return Err(FwError::Layout);
        }
    }
    Ok(())
}

fn target(addr: u32, bytes: u32, extra: &[Window]) -> Result<Target, FwError> {
    if inside(addr, bytes, ITCM) {
        Ok(Target::Itcm)
    } else if inside(addr, bytes, DTCM) {
        Ok(Target::Dtcm)
    } else if inside(addr, bytes, ICACHE)
        || inside(addr, bytes, DUMMY)
        || extra.iter().any(|w| inside(addr, bytes, (w.base, w.len)))
    {
        Ok(Target::Memory)
    } else {
        Err(FwError::OutOfWindow)
    }
}

/// Parse and check a whole image before any of it is used.
pub fn parse<'a>(
    image: &'a [u8],
    layout: &BlockLayout,
    extra: &[Window],
) -> Result<Firmware<'a>, FwError> {
    check_inputs(layout, extra)?;
    let mut out = Firmware {
        blocks: [None; MAX_BLOCKS],
        maps: [None; MAX_MAPS],
    };
    let mut at = 0usize;
    let mut count = 0;
    let mut maps = 0;
    let mut entry = false;
    while at < image.len() {
        let field = |f: u32| word(image, at + f as usize * 4);
        let addr = field(layout.addr_word)?;
        let size = field(layout.size_word)?;
        let kind = field(layout.type_word)?;
        let value = field(layout.value_word)?;
        let bytes = if layout.size_in_bytes {
            size
        } else {
            size.checked_mul(4).ok_or(FwError::Size)?
        };
        if bytes == 0 && MAP_KINDS.contains(&kind) {
            if value == 0 || value % 4 != 0 || addr % 4 != 0 {
                return Err(FwError::Size);
            }
            let map = FwMap {
                addr,
                len: value,
                target: target(addr, value, extra)?,
            };
            // ITCM and DTCM are always there, and this phone's image lists four
            // bytes of DTCM twice. Memory of our own must be listed once.
            if out.maps().any(|m| {
                (m.target, map.target) == (Target::Memory, Target::Memory)
                    && overlaps(addr, value, m.addr, m.len)
            }) {
                return Err(FwError::Overlap);
            }
            *out.maps.get_mut(maps).ok_or(FwError::TooMany)? = Some(map);
            maps += 1;
            at = at
                .checked_add(layout.header_words as usize * 4)
                .ok_or(FwError::Truncated)?;
            continue;
        }
        if bytes == 0 || bytes % 4 != 0 || addr % 4 != 0 {
            return Err(FwError::Size);
        }
        let start = at
            .checked_add(layout.header_words as usize * 4)
            .ok_or(FwError::Truncated)?;
        let end = start
            .checked_add(bytes as usize)
            .ok_or(FwError::Truncated)?;
        let data = image.get(start..end).ok_or(FwError::Truncated)?;
        let target = target(addr, bytes, extra)?;
        if out
            .blocks()
            .any(|b| overlaps(addr, bytes, b.addr, b.data.len() as u32))
        {
            return Err(FwError::Overlap);
        }
        entry |= addr == 0;
        *out.blocks.get_mut(count).ok_or(FwError::TooMany)? = Some(FwBlock {
            addr,
            target,
            kind,
            value,
            data,
        });
        count += 1;
        at = end;
    }
    if count == 0 {
        Err(FwError::Empty)
    } else if !entry {
        Err(FwError::NoEntry)
    } else if maps != 0
        && out.blocks().any(|b| {
            !out.maps()
                .any(|m| inside(b.addr, b.data.len() as u32, (m.addr, m.len)))
        })
    {
        // An image that lists its memory must load only into that memory.
        Err(FwError::OutOfWindow)
    } else {
        Ok(out)
    }
}
