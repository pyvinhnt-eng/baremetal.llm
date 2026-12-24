//! Checked parser for offline-compiled Adreno 650 compute kernel packages.
//!
//! `no_std`, no alloc, no `unsafe`. A package is written by
//! `tools/adreno-compiler` and is a **trusted build artifact**: embed it with
//! `include_bytes!`. There is deliberately no way to build one from a model
//! file or other runtime input, and no caller may add one. The checks here
//! catch corruption, version skew and requests a driver cannot honour. They do
//! not prove that the instruction words are safe to run: CRC-32 is not
//! authentication.
//!
//! All integers are little-endian. Layout (format version 1):
//!
//! ```text
//! 0    magic "BMAK", u16 version, u16 header_size (168)
//! 8    u32 total_size, u32 crc32 (IEEE, computed with this field zero)
//! 16   u32 gpu_gen, u32 gpu_id, u32 flags, u32 numeric_modes
//! 32   u32 code_offset, code_size, instr_count, entry_offset, instrlen
//! 52   u16 full_regs, half_regs, branchstack, constlen_vec4
//! 60   u16 local_size[3], u16 zero
//! 68   u32 shared_bytes, pvt_bytes_per_fiber, code_align
//! 80   u8 local_id_regid, u8 workgroup_id_regid, u16 zero
//! 84   u16 push_const_dword, push_bytes, imm_const_dword, imm_count
//! 92   u32 imm_offset, u32 param_offset, u16 param_count, u16 zero
//! 104  [u8; 32] source SHA-256, [u8; 32] compiler revision
//! 168  code, immediates (u32 each), params (8 bytes each); no gaps
//! ```
//!
//! A parameter is `u16 push_offset, u8 kind, u8 element, u8 access,
//! u8 align_log2, u16 zero`. Kernels use no descriptors: a buffer is a 64-bit
//! GPU address inside the push block, which the driver loads into the constant
//! file at `push_const_dword`. Immediates go at `imm_const_dword`.
//!
//! The one exception is a read-only texel buffer of `uint4` ([`Param::texel`]):
//! it is no member of the push block, its `push_offset` is its texture slot
//! (0, 1, .. in table order) and its alignment is 16 bytes. Only such a
//! package may hold `isam`, and only in the one plain form below.
#![no_std]
#![forbid(unsafe_code)]

/// File magic.
pub const MAGIC: [u8; 4] = *b"BMAK";
/// The only supported format version.
pub const VERSION: u16 = 1;
/// Header length in bytes.
pub const HEADER_SIZE: usize = 168;
/// The only supported GPU generation.
pub const GPU_GEN: u32 = 6;
/// The only supported GPU (Adreno 650).
pub const GPU_ID: u32 = 650;
/// "No register": `r63.x` in ir3.
pub const REGID_NONE: u8 = 0xfc;

/// Largest accepted code size in bytes.
pub const MAX_CODE_BYTES: u32 = 64 * 1024;
/// Instruction-group size: code size and alignment are multiples of this.
pub const CODE_ALIGN: u32 = 128;
/// Largest accepted full-register footprint (`r0`..`r47`).
pub const MAX_FULL_REGS: u16 = 48;
/// Largest accepted half-register footprint.
pub const MAX_HALF_REGS: u16 = 96;
/// Largest accepted branch stack (Mesa `max_branchstack`).
pub const MAX_BRANCHSTACK: u16 = 64;
/// Compute constant file in vec4 units (Mesa `max_const_compute`, a6xx).
pub const MAX_CONSTLEN_VEC4: u16 = 256;
/// Largest workgroup size, per axis and in total.
pub const MAX_WORKGROUP: u32 = 1024;
/// A650 compute shared memory (Mesa `cs_shared_mem_size`).
pub const MAX_SHARED_BYTES: u32 = 32 * 1024;
/// Largest accepted private memory per fiber.
pub const MAX_PVT_BYTES: u32 = 8 * 1024;
/// Largest push block.
pub const MAX_PUSH_BYTES: u16 = 128;
/// Most texel buffers of one kernel.
pub const MAX_TEXELS: u16 = 4;
/// Largest number of parameters.
pub const MAX_PARAMS: u16 = 16;
const PARAM_SIZE: usize = 8;

/// `flags` bits.
pub mod flags {
    /// Waves of 128 fibers instead of 64.
    pub const DOUBLE_THREADSIZE: u32 = 1;
    /// Half registers alias full registers.
    pub const MERGED_REGS: u32 = 2;
    /// The preamble may run early.
    pub const EARLY_PREAMBLE: u32 = 4;
    /// The kernel uses a workgroup barrier.
    pub const HAS_BARRIER: u32 = 8;
    /// Private memory uses the per-wave layout.
    pub const PVT_PER_WAVE: u32 = 16;
    /// All defined bits.
    pub const ALL: u32 = 31;
}

/// `numeric_modes` bits.
pub mod numeric {
    /// 32-bit integer arithmetic.
    pub const INT32: u32 = 1;
    /// 32-bit floating point.
    pub const F32: u32 = 2;
    /// Float multiply-add rounds twice (a6xx `mad.f32` is unfused).
    pub const UNFUSED_MAD: u32 = 4;
    /// All defined bits.
    pub const ALL: u32 = 7;
}

/// Why a package was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Shorter than the header, or than the size the header declares.
    Truncated,
    /// Wrong magic.
    BadMagic,
    /// Unknown format version or header size.
    BadVersion,
    /// Declared size differs from the input length (trailing bytes).
    BadSize,
    /// CRC-32 mismatch.
    Checksum,
    /// Not built for Adreno 650.
    UnsupportedGpu,
    /// Unknown flag or numeric bit, or a non-zero reserved field.
    UnsupportedFeature,
    /// A region offset is not where the layout puts it, or overflows.
    BadOffset,
    /// Code size, alignment, instruction count or entry point is wrong.
    BadCode,
    /// An instruction class these packages cannot describe.
    UnsupportedInstruction,
    /// A resource request is out of range.
    Resource,
    /// Constant-file placement of push constants or immediates is invalid.
    BadConstants,
    /// Parameter table is invalid.
    BadBinding,
}

/// What a parameter is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    /// 64-bit GPU address of a buffer.
    Pointer,
    /// 32-bit unsigned scalar.
    Scalar,
}

/// Element type of a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    /// 32-bit integer.
    I32,
    /// IEEE binary32.
    F32,
    /// Unsigned scalar.
    U32,
}

/// One member of the push block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Param {
    /// Byte offset inside the push block; the texture slot of a texel buffer.
    pub offset: u16,
    /// Pointer or scalar.
    pub kind: ParamKind,
    /// A [`ParamKind::Pointer`] that is a read-only texel buffer of four
    /// `u32`, fetched with `isam`, and no member of the push block.
    pub texel: bool,
    /// Element type.
    pub element: Element,
    /// The kernel reads through it.
    pub read: bool,
    /// The kernel writes through it.
    pub write: bool,
    /// Required buffer alignment in bytes (1 for scalars).
    pub align: u32,
}

impl Param {
    fn decode(b: &[u8]) -> Result<Self, Error> {
        let bad = Error::BadBinding;
        let offset = u16_at(b, 0).ok_or(bad)?;
        let texel = b.get(2) == Some(&3);
        let (kind, element) = match (b.get(2), b.get(3)) {
            (Some(1), Some(1)) => (ParamKind::Pointer, Element::I32),
            (Some(1), Some(2)) => (ParamKind::Pointer, Element::F32),
            (Some(2), Some(3)) => (ParamKind::Scalar, Element::U32),
            (Some(3), Some(3)) => (ParamKind::Pointer, Element::U32),
            _ => return Err(bad),
        };
        let access = *b.get(4).ok_or(bad)?;
        let align_log2 = *b.get(5).ok_or(bad)?;
        if u16_at(b, 6) != Some(0) {
            return Err(bad);
        }
        let ok = match kind {
            _ if texel => access == 1 && align_log2 == 4,
            ParamKind::Pointer => (1..=3).contains(&access) && (2..=8).contains(&align_log2),
            ParamKind::Scalar => access == 1 && align_log2 == 0,
        };
        if !ok {
            return Err(bad);
        }
        Ok(Self {
            offset,
            kind,
            texel,
            element,
            read: access & 1 != 0,
            write: access & 2 != 0,
            align: 1 << align_log2,
        })
    }

    /// Size inside the push block.
    pub fn size(&self) -> u16 {
        match self.kind {
            _ if self.texel => 0,
            ParamKind::Pointer => 8,
            ParamKind::Scalar => 4,
        }
    }
}

/// A validated package borrowing its bytes.
#[derive(Debug, Clone, Copy)]
pub struct Package<'a> {
    /// `flags` bits.
    pub flags: u32,
    /// `numeric` bits.
    pub numeric_modes: u32,
    /// Instructions, including the NOP padding Mesa counts.
    pub instr_count: u32,
    /// Instruction length in 128-byte groups.
    pub instrlen: u32,
    /// Full-register footprint.
    pub full_regs: u16,
    /// Half-register footprint.
    pub half_regs: u16,
    /// Branch stack size for the hardware.
    pub branchstack: u16,
    /// Constant file length in vec4 units.
    pub constlen_vec4: u16,
    /// Workgroup size.
    pub local_size: [u16; 3],
    /// Shared memory per workgroup.
    pub shared_bytes: u32,
    /// Private memory per fiber.
    pub pvt_bytes_per_fiber: u32,
    /// Required GPU address alignment of the code.
    pub code_align: u32,
    /// Register receiving `gl_LocalInvocationID`, or [`REGID_NONE`].
    pub local_id_regid: u8,
    /// Register receiving `gl_WorkGroupID`, or [`REGID_NONE`].
    pub workgroup_id_regid: u8,
    /// Constant-file dword of the push block.
    pub push_const_dword: u16,
    /// Push block length in bytes.
    pub push_bytes: u16,
    /// Constant-file dword of the immediates.
    pub imm_const_dword: u16,
    /// SHA-256 of the GLSL source.
    pub source_hash: &'a [u8; 32],
    /// SHA-256 over the compiler inputs.
    pub compiler_revision: &'a [u8; 32],
    code: &'a [u8],
    immediates: &'a [u8],
    params: &'a [u8],
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(*b.get(at..)?.first_chunk()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*b.get(at..)?.first_chunk()?))
}

/// CRC-32 (IEEE 802.3) of a package with its checksum field taken as zero.
pub fn checksum(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for (i, &byte) in bytes.iter().enumerate() {
        crc ^= u32::from(if (12..16).contains(&i) { 0 } else { byte });
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// Instruction category is bits 61..63; categories and `end` as encoded in
/// Mesa `src/freedreno/isa/ir3-cat0.xml` (MIT). Category 5 is the texture
/// unit: see [`texel_fetch`].
fn check_code(code: &[u8], preload: u32, textures: u16) -> Result<(), Error> {
    let mut has_end = false;
    for (n, instr) in (0u32..).zip(code.chunks_exact(8)) {
        let lo = u32_at(instr, 0).ok_or(Error::BadCode)?;
        let hi = u32_at(instr, 4).ok_or(Error::BadCode)?;
        match hi >> 29 {
            5 if !texel_fetch(lo, hi, textures) => return Err(Error::UnsupportedInstruction),
            0 => has_end |= n < preload && (hi >> 23) & 0xf == 6,
            _ => {}
        }
    }
    if has_end {
        Ok(())
    } else {
        Err(Error::BadCode)
    }
}

/// A plain `isam` of a declared texture, fields as in Mesa
/// `src/freedreno/isa/ir3-cat5.xml` (MIT): opcode 0 (bits 54..58); no `.3d`,
/// `.a`, `.v`, indirect or bindless, `.o` or immediate offset (bits 47..53);
/// sampler slot (bits 21..24) and texture slot (bits 25..31) both declared.
fn texel_fetch(lo: u32, hi: u32, textures: u16) -> bool {
    let sampler = (lo >> 21) & 0xf;
    let texture = lo >> 25;
    (hi >> 22) & 0x1f == 0
        && (hi >> 15) & 0x7f == 0
        && sampler < u32::from(textures)
        && texture < u32::from(textures)
}

impl<'a> Package<'a> {
    /// Parses and validates a whole package.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        let header: &[u8; HEADER_SIZE] = bytes.first_chunk().ok_or(Error::Truncated)?;
        // Every header offset used below is inside the fixed-size array.
        let half = |at| u16_at(header, at).ok_or(Error::Truncated);
        let word = |at| u32_at(header, at).ok_or(Error::Truncated);

        if header[..4] != MAGIC {
            return Err(Error::BadMagic);
        }
        if half(4)? != VERSION || usize::from(half(6)?) != HEADER_SIZE {
            return Err(Error::BadVersion);
        }
        let total = usize::try_from(word(8)?).map_err(|_| Error::BadSize)?;
        if total > bytes.len() {
            return Err(Error::Truncated);
        }
        if total != bytes.len() {
            return Err(Error::BadSize);
        }
        if checksum(bytes) != word(12)? {
            return Err(Error::Checksum);
        }
        if word(16)? != GPU_GEN || word(20)? != GPU_ID {
            return Err(Error::UnsupportedGpu);
        }
        let flag_bits = word(24)?;
        let numeric_modes = word(28)?;
        if flag_bits & !flags::ALL != 0
            || numeric_modes & !numeric::ALL != 0
            || half(66)? != 0
            || half(82)? != 0
            || half(102)? != 0
        {
            return Err(Error::UnsupportedFeature);
        }

        // Regions: code, immediates, params, contiguous and filling the file.
        let code_size = word(36)?;
        if code_size == 0 || code_size % CODE_ALIGN != 0 {
            return Err(Error::BadCode);
        }
        if code_size > MAX_CODE_BYTES {
            return Err(Error::Resource);
        }
        let imm_count = half(90)?;
        let param_count = half(100)?;
        if imm_count > MAX_CONSTLEN_VEC4 * 4 {
            return Err(Error::BadConstants);
        }
        if param_count > MAX_PARAMS {
            return Err(Error::BadBinding);
        }
        let region = |start: usize, len: usize, declared: u32| {
            if usize::try_from(declared) != Ok(start) {
                return Err(Error::BadOffset);
            }
            let end = start.checked_add(len).ok_or(Error::BadOffset)?;
            Ok((bytes.get(start..end).ok_or(Error::BadOffset)?, end))
        };
        let code_len = usize::try_from(code_size).map_err(|_| Error::BadCode)?;
        let (code, end) = region(HEADER_SIZE, code_len, word(32)?)?;
        let (immediates, end) = region(end, usize::from(imm_count) * 4, word(92)?)?;
        let (params, end) = region(end, usize::from(param_count) * PARAM_SIZE, word(96)?)?;
        if end != bytes.len() {
            return Err(Error::BadOffset);
        }

        let instr_count = word(40)?;
        let instrlen = word(48)?;
        let code_align = word(76)?;
        // Mesa `ir3.c` (ir3_collect_info): the program fills `instrlen` groups
        // of 16 instructions, padded with NOPs so that at least 4 follow the
        // last one; the whole is then aligned to 128 bytes.
        let preload = instrlen.checked_mul(CODE_ALIGN / 8).ok_or(Error::BadCode)?;
        if word(44)? != 0
            || code_align != CODE_ALIGN
            || instrlen == 0
            || instr_count < preload
            || instr_count - preload > 4
            || instr_count
                .checked_mul(8)
                .and_then(|n| n.checked_next_multiple_of(CODE_ALIGN))
                != Some(code_size)
        {
            return Err(Error::BadCode);
        }

        let full_regs = half(52)?;
        let half_regs = half(54)?;
        let branchstack = half(56)?;
        let constlen_vec4 = half(58)?;
        let local_size = [half(60)?, half(62)?, half(64)?];
        let shared_bytes = word(68)?;
        let pvt_bytes_per_fiber = word(72)?;
        let local_id_regid = header[80];
        let workgroup_id_regid = header[81];
        let invocations = local_size
            .iter()
            .try_fold(1u32, |n, &s| n.checked_mul(u32::from(s)));
        if full_regs > MAX_FULL_REGS
            || half_regs > MAX_HALF_REGS
            || branchstack > MAX_BRANCHSTACK
            || constlen_vec4 > MAX_CONSTLEN_VEC4
            || !matches!(invocations, Some(1..=MAX_WORKGROUP))
            || shared_bytes > MAX_SHARED_BYTES
            || pvt_bytes_per_fiber > MAX_PVT_BYTES
            || local_id_regid > REGID_NONE
            || workgroup_id_regid > REGID_NONE
        {
            return Err(Error::Resource);
        }

        let push_const_dword = half(84)?;
        let push_bytes = half(86)?;
        let imm_const_dword = half(88)?;
        let const_dwords = u32::from(constlen_vec4) * 4;
        let push_start = u32::from(push_const_dword);
        let push_end = push_start + u32::from(push_bytes) / 4;
        let imm_start = u32::from(imm_const_dword);
        let imm_end = imm_start + u32::from(imm_count);
        // Constant uploads are addressed in vec4 units.
        if push_bytes % 4 != 0
            || push_bytes > MAX_PUSH_BYTES
            || push_const_dword % 4 != 0
            || imm_const_dword % 4 != 0
            || (push_bytes != 0 && push_end > const_dwords)
            || (push_bytes == 0 && push_const_dword != 0)
            || (imm_count != 0 && imm_end > const_dwords)
            || (imm_count == 0 && imm_const_dword != 0)
            || (push_bytes != 0 && imm_count != 0 && push_start < imm_end && imm_start < push_end)
        {
            return Err(Error::BadConstants);
        }

        let mut next = 0u32;
        let mut textures = 0u16;
        for entry in params.chunks_exact(PARAM_SIZE) {
            let p = Param::decode(entry)?;
            if p.texel {
                if p.offset != textures || textures == MAX_TEXELS {
                    return Err(Error::BadBinding);
                }
                textures += 1;
                continue;
            }
            let start = u32::from(p.offset);
            let end = start + u32::from(p.size());
            if start < next || p.offset % p.size() != 0 || end > u32::from(push_bytes) {
                return Err(Error::BadBinding);
            }
            next = end;
        }
        check_code(code, preload, textures)?;

        Ok(Self {
            flags: flag_bits,
            numeric_modes,
            instr_count,
            instrlen,
            full_regs,
            half_regs,
            branchstack,
            constlen_vec4,
            local_size,
            shared_bytes,
            pvt_bytes_per_fiber,
            code_align,
            local_id_regid,
            workgroup_id_regid,
            push_const_dword,
            push_bytes,
            imm_const_dword,
            source_hash: header[104..].first_chunk().ok_or(Error::Truncated)?,
            compiler_revision: header[136..].first_chunk().ok_or(Error::Truncated)?,
            code,
            immediates,
            params,
        })
    }

    /// Instruction bytes. Entry is at offset 0.
    pub fn code(&self) -> &'a [u8] {
        self.code
    }

    /// Immediate constant values to load at `imm_const_dword`.
    pub fn immediates(&self) -> impl ExactSizeIterator<Item = u32> + 'a {
        self.immediates
            .chunks_exact(4)
            .map(|c| u32_at(c, 0).unwrap_or(0))
    }

    /// Push-block members in offset order.
    pub fn params(&self) -> impl Iterator<Item = Param> + 'a {
        // `parse` has already decoded every entry once.
        self.params
            .chunks_exact(PARAM_SIZE)
            .filter_map(|c| Param::decode(c).ok())
    }
}
