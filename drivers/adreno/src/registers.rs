//! A6xx compute registers with range-checked fields.
//!
//! Offsets and layouts: Mesa `registers/adreno/a6xx.xml`, A6XX variant. The
//! per-GPU values: Mesa `common/freedreno_devices.py`, entry `GPUId(650)`.

use crate::pm4::Pm4Error;

/// Register offsets, in dwords.
pub mod reg {
    pub const SP_CS_CNTL_0: u32 = 0xa9b0;
    pub const SP_CS_CNTL_1: u32 = 0xa9b1;
    pub const SP_CS_BASE: u32 = 0xa9b4;
    pub const SP_CS_PVT_MEM_PARAM: u32 = 0xa9b6;
    pub const SP_CS_PVT_MEM_BASE: u32 = 0xa9b7;
    pub const SP_CS_PVT_MEM_SIZE: u32 = 0xa9b9;
    pub const SP_CS_TSIZE: u32 = 0xa9ba;
    pub const SP_CS_CONFIG: u32 = 0xa9bb;
    pub const SP_CS_INSTR_SIZE: u32 = 0xa9bc;
    pub const SP_CS_PVT_MEM_STACK_OFFSET: u32 = 0xa9bd;
    pub const SP_CS_SAMPLER_BASE: u32 = 0xa9e2;
    pub const SP_CS_TEXMEMOBJ_BASE: u32 = 0xa9e6;
    pub const SP_CS_UAV_BASE: u32 = 0xa9f2;
    pub const SP_CS_USIZE: u32 = 0xaa00;
    pub const SP_MODE_CNTL: u32 = 0xab00;
    pub const SP_NC_MODE_CNTL_2: u32 = 0xae04;
    pub const SP_PERFCTR_SHADER_MASK: u32 = 0xae0f;
    pub const SP_CS_CONST_CONFIG: u32 = 0xb987;
    pub const SP_CS_NDRANGE_0: u32 = 0xb990;
    pub const SP_CS_CONST_CONFIG_0: u32 = 0xb997;
    pub const SP_CS_WGE_CNTL: u32 = 0xb998;
    pub const SP_CS_KERNEL_GROUP_X: u32 = 0xb999;
    pub const SP_UPDATE_CNTL: u32 = 0xbb08;
}

/// Chip id the values below are for.
pub const A650_CHIP_ID: u32 = 0x0605_0002;
/// Shared memory of one workgroup, bytes.
pub const A650_SHARED_MEM_BYTES: u32 = 32 * 1024;
/// Fibers per shader processor (`128 * 2 * 16`).
pub const A650_FIBERS_PER_SP: u32 = 4096;
/// Shader processors (Mesa sets this to the CCU count).
pub const A650_SP_CORES: u32 = 3;
/// Most instruction units that can be preloaded.
pub const A650_INSTR_CACHE: u32 = 127;
/// Most constants of an A6xx compute shader, vec4 (`ir3_compiler.c`).
pub const MAX_CONSTLEN: u32 = 256;
/// Largest branch stack (`ir3_compiler.c`).
pub const MAX_BRANCHSTACK: u32 = 64;
/// Register id meaning "not used" (`regid(63, 0)`).
pub const INVALID_REGID: u8 = 0xfc;

/// The registers Mesa programs on every A650 ("magic" list), in Mesa's order.
pub const A650_MAGIC: [(u32, u32); 12] = [
    (0x9804, 0x1f),        // PC_MODE_CNTL
    (0x9805, 0x2),         // PC_POWER_CNTL
    (0xa0f8, 0x2),         // VFD_POWER_CNTL
    (0xb600, 0x0100_8000), // TPL1_DBG_ECO_CNTL
    (0x8600, 0x0),         // GRAS_DBG_ECO_CNTL
    (0xae03, 0x0000_1400), // SP_CHICKEN_BITS
    (0xae00, 0x0100_0000), // SP_DBG_ECO_CNTL
    (0xbe04, 0x0),         // HLSQ_DBG_ECO_CNTL
    (0x9600, 0x0200_0000), // VPC_DBG_ECO_CNTL
    (0x0e12, 0x1),         // UCHE_UNKNOWN_0E12
    (0x8e01, 0x0),         // RB_RBP_CNTL
    (0x8e04, 0x0410_0000), // RB_DBG_ECO_CNTL
];

/// `SP_PERFCTR_SHADER_MASK` with only compute set.
pub const PERFCTR_MASK_CS: u32 = 1 << 5;
/// `SP_MODE_CNTL`: constant demotion on, ISAM mode GL.
pub const SP_MODE_CNTL_COMPUTE: u32 = 1 | (2 << 1);
/// `SP_UPDATE_CNTL` as computerator writes it: all six stages and `GFX_UAV`.
pub const SP_UPDATE_CNTL_ALL: u32 = 0x3f | (1 << 7);

fn fits(v: u32, max: u32) -> Result<u32, Pm4Error> {
    if v <= max {
        Ok(v)
    } else {
        Err(Pm4Error::Range)
    }
}

/// `SP_CS_CNTL_0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CsCntl0 {
    /// Half registers used (highest index + 1).
    pub half_regs: u32,
    /// Full registers used (highest index + 1).
    pub full_regs: u32,
    /// Compiler's branch stack; rounded up to even and capped here.
    pub branchstack: u32,
    /// Waves of 128 fibers instead of 64.
    pub thread128: bool,
    pub early_preamble: bool,
    pub merged_regs: bool,
}

impl CsCntl0 {
    pub fn encode(self) -> Result<u32, Pm4Error> {
        let half = fits(self.half_regs, 0x3f)?;
        let full = fits(self.full_regs, 0x3f)?;
        let stack = self.branchstack.min(MAX_BRANCHSTACK).next_multiple_of(2);
        Ok((half << 1)
            | (full << 7)
            | (stack << 13)
            | (u32::from(self.thread128) << 20)
            | (u32::from(self.early_preamble) << 23)
            | (u32::from(self.merged_regs) << 31))
    }
}

/// `SP_CS_CNTL_1` from the shared memory size and the constant length.
pub fn cs_cntl1(shared_bytes: u32, constlen: u32) -> Result<u32, Pm4Error> {
    fits(shared_bytes, A650_SHARED_MEM_BYTES)?;
    fits(constlen, MAX_CONSTLEN)?;
    // Mesa: MAX2((shared_size - 1) / 1024, 1) with signed division.
    let shared = (shared_bytes.saturating_sub(1) / 1024).max(1);
    let mode = match constlen {
        0..=128 => 0,
        129..=192 => 1,
        _ => 2,
    };
    Ok(fits(shared, 0x1f)? | (mode << 5))
}

/// `SP_CS_CONFIG`: enabled, with `ntex` textures, as many samplers (as Mesa
/// does for compute) and `nuav` storage buffers.
pub fn cs_config(ntex: u32, nuav: u32) -> Result<u32, Pm4Error> {
    Ok((1 << 8) | (fits(ntex, 0xff)? << 9) | (fits(ntex, 0x1f)? << 17) | (fits(nuav, 0x7f)? << 22))
}

/// `SP_CS_CONST_CONFIG`: constant length in vec4, rounded up to 4, enabled.
pub fn cs_const_config(constlen: u32) -> Result<u32, Pm4Error> {
    let c = fits(constlen, MAX_CONSTLEN)?.next_multiple_of(4);
    Ok((c >> 2) | (1 << 8))
}

/// `SP_CS_CONST_CONFIG_0`: where the workgroup id and local id arrive.
pub const fn cs_const_config0(workgroup_id: u8, local_id: u8) -> u32 {
    workgroup_id as u32
        | ((INVALID_REGID as u32) << 8)
        | ((INVALID_REGID as u32) << 16)
        | ((local_id as u32) << 24)
}

/// `SP_CS_WGE_CNTL`: no linear local id; wave size as in `CNTL_0`.
pub const fn cs_wge_cntl(thread128: bool) -> u32 {
    INVALID_REGID as u32 | ((thread128 as u32) << 9)
}

/// `SP_CS_NDRANGE_0`: dimensions and local size (each 1..=1024).
pub fn cs_ndrange0(dims: u32, local: [u32; 3]) -> Result<u32, Pm4Error> {
    if !(1..=3).contains(&dims) || local.iter().any(|&l| !(1..=1024).contains(&l)) {
        return Err(Pm4Error::Range);
    }
    let [x, y, z] = local;
    Ok(dims | ((x - 1) << 2) | ((y - 1) << 12) | ((z - 1) << 22))
}

/// Private memory register values for a shader that spills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PvtMem {
    pub param: u32,
    pub size: u32,
    pub stack_offset: u32,
    /// Bytes the buffer must hold.
    pub total_bytes: u64,
}

/// Private memory for `bytes_per_fiber` (a multiple of 512).
pub fn pvt_mem(bytes_per_fiber: u32, per_wave: bool) -> Result<PvtMem, Pm4Error> {
    if bytes_per_fiber == 0 || !bytes_per_fiber.is_multiple_of(512) {
        return Err(Pm4Error::Range);
    }
    let param = fits(bytes_per_fiber >> 9, 0xff)?;
    let per_sp = bytes_per_fiber
        .checked_mul(A650_FIBERS_PER_SP)
        .ok_or(Pm4Error::Range)?
        .next_multiple_of(4096);
    Ok(PvtMem {
        param,
        size: fits(per_sp >> 12, 0x3_ffff)? | (u32::from(per_wave) << 31),
        stack_offset: fits(per_sp >> 11, 0x7_ffff)?,
        total_bytes: u64::from(per_sp) * u64::from(A650_SP_CORES),
    })
}
