//! Buffer descriptors. Addresses are [`DeviceAddr`], never pointers.
//!
//! UBO: Mesa `registers/adreno/a6xx_descriptors.xml` `A6XX_UBO`. UAV: Mesa
//! `fdl/fd6_view.cc` `fdl6_buffer_view_init` with `R32_UINT`, linear. Texel
//! buffer: the same function with `R32G32B32A32_UINT`.

use crate::addr::DeviceAddr;
use crate::pm4::Pm4Error;

/// Dwords of one storage buffer descriptor.
pub const UAV_DWORDS: usize = 16;
/// Largest storage buffer (`max_storage_buffer_range_bytes`).
pub const UAV_MAX_BYTES: u32 = 1 << 27;
/// Alignment this crate asks of a storage buffer and a descriptor table.
pub const UAV_ALIGN: u64 = 64;
/// Alignment this crate asks of a uniform buffer. Our choice (a cache line),
/// not a documented hardware minimum.
pub const UBO_ALIGN: u64 = 64;

/// Dwords of one texture descriptor, and of one sampler.
pub const TEX_DWORDS: usize = 16;
pub const SAMPLER_DWORDS: usize = 4;
/// Largest texel buffer: `1 << 27` texels (Turnip's
/// `maxTexelBufferElements`) of 16 bytes does not fit a `u32` of bytes, so
/// this is the limit of this crate.
pub const TEX_MAX_BYTES: u32 = 1 << 30;

/// Sixteen-dword descriptor of a texel buffer of `size_bytes / 16` `uint4`.
pub fn texel(addr: DeviceAddr, size_bytes: u32) -> Result<[u32; TEX_DWORDS], Pm4Error> {
    if size_bytes == 0 || !size_bytes.is_multiple_of(16) || size_bytes > TEX_MAX_BYTES {
        return Err(Pm4Error::Range);
    }
    if !addr.valid(u64::from(size_bytes), UAV_ALIGN) {
        return Err(Pm4Error::Address);
    }
    let elements = size_bytes / 16;
    // Tile mode linear, swap WZYX, swizzle X, Y, Z, W, format
    // 32_32_32_32_UINT (0x83).
    const DW0: u32 = (1 << 7) | (2 << 10) | (3 << 13) | (0x83 << 22);
    let mut d = [0u32; TEX_DWORDS];
    d[0] = DW0;
    d[1] = (elements & 0x7fff) | ((elements >> 15) << 15);
    // STRUCTSIZETEXELS 1, TYPE buffer (4).
    d[2] = (1 << 4) | (4 << 29);
    d[4] = addr.lo();
    d[5] = addr.hi();
    Ok(d)
}

/// Two-dword uniform buffer descriptor. The size is rounded up to vec4.
pub fn ubo(addr: DeviceAddr, size_bytes: u32) -> Result<[u32; 2], Pm4Error> {
    let vec4s = size_bytes.div_ceil(16);
    if vec4s == 0 || vec4s > 0x7fff {
        return Err(Pm4Error::Range);
    }
    if !addr.valid(u64::from(vec4s) * 16, UBO_ALIGN) {
        return Err(Pm4Error::Address);
    }
    Ok([addr.lo(), addr.hi() | (vec4s << 17)])
}

/// Sixteen-dword storage buffer descriptor of `size_bytes / 4` `u32` elements.
pub fn uav(addr: DeviceAddr, size_bytes: u32) -> Result<[u32; UAV_DWORDS], Pm4Error> {
    if size_bytes == 0 || !size_bytes.is_multiple_of(4) || size_bytes > UAV_MAX_BYTES {
        return Err(Pm4Error::Range);
    }
    if !addr.valid(u64::from(size_bytes), UAV_ALIGN) {
        return Err(Pm4Error::Address);
    }
    let elements = size_bytes / 4;
    // Tile mode linear (0), swap WZYX (0), swizzle X, ZERO, ZERO, ONE (what
    // R32_UINT composed with the identity gives), format 32_UINT (0x4b).
    const DW0: u32 = (4 << 7) | (4 << 10) | (5 << 13) | (0x4b << 22);
    let mut d = [0u32; UAV_DWORDS];
    d[0] = DW0;
    d[1] = (elements & 0x7fff) | ((elements >> 15) << 15);
    // STRUCTSIZETEXELS 1, TYPE buffer (4).
    d[2] = (1 << 4) | (4 << 29);
    d[4] = addr.lo();
    d[5] = addr.hi();
    Ok(d)
}
