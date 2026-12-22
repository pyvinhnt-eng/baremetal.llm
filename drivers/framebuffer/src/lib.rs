//! `no_std` framebuffer drivers for the baremetal.llm targets.
//!
//! * [`Ramfb`] — QEMU `ramfb` configured through the fw_cfg MMIO DMA
//!   interface (`etc/ramfb`, big-endian `RAMFBCfg`).
//! * [`SimpleFb`] — a linear framebuffer described by a device-tree
//!   `simple-framebuffer` node (e.g. the Alioth continuous-splash buffer),
//!   with a cache-clean callback used from `present`.
//!
//! Both implement [`platform_api::Framebuffer`]. All `unsafe` blocks carry a
//! `// SAFETY:` comment and are inventoried in `docs/unsafe-inventory.md`.
//!
//! QEMU source references (documentation only, GPL-2.0, not copied):
//! `docs/specs/fw_cfg.rst`, `hw/display/ramfb.c`, `include/hw/nvram/fw_cfg.h`
//! at QEMU v9.2.0 commit `ae35f033b874c627d81d51070187fbf55f0bf1a7`.
#![no_std]

#[cfg(test)]
extern crate alloc;

use core::fmt;
use platform_api::{Framebuffer, FramebufferInfo, PixelFormat, Rect};

/// Base of the fw_cfg MMIO register window on QEMU `virt`.
pub const QEMU_VIRT_FW_CFG_BASE: usize = 0x0902_0000;

const FW_CFG_FILE_DIR: u16 = 0x0019;
const FW_CFG_DMA_CTL_ERROR: u32 = 0x0001;
const FW_CFG_DMA_CTL_WRITE: u32 = 0x0010;
const FW_CFG_DMA_CTL_SELECT: u32 = 0x0008;
/// DRM `fourcc_code('X', 'R', '2', '4')` = XRGB8888 (bytes B,G,R,X).
const DRM_FORMAT_XRGB8888: u32 = 0x3432_5258;
const RAMFB_CFG_LEN: usize = 28;
const DMA_SCRATCH_LEN: usize = 48;
const RAMFB_MAX_FILE_ENTRIES: u32 = 1024;
const DMA_POLL_LIMIT: u32 = 2_000_000;

/// Cache-maintenance callback for the byte range `[start, end)` (matching
/// `platform_qemu_virt::mmu::clean_range(start, end)`). On a write
/// (CPU -> device/display) it must clean the range; where a device writes back
/// to a cached range it must also invalidate so the CPU observes the device's
/// writes (`dc cvac` / `dc civac` on aarch64).
pub type CacheCleanFn = fn(start: usize, end: usize);

/// Cache invalidation callback for the byte range `[start, end)` (e.g.
/// `dc civac`/`dc ivac`). Used after a device writes a range that the CPU is
/// about to read, so a WB-mapped buffer cannot retain a stale cache line.
pub type CacheInvalidateFn = fn(start: usize, end: usize);

/// No-op cache hook. Only valid when every buffer it is used with is mapped
/// Normal-NC (non-cacheable) or is coherent by construction (for example QEMU
/// guest RAM under the emulated ramfb device).
pub fn noop_cache_clean(_start: usize, _end: usize) {}

/// No-op invalidation hook, valid only for Normal-NC/coherent buffers.
pub fn noop_cache_invalidate(_start: usize, _end: usize) {}

/// Errors returned while configuring a [`Ramfb`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RamfbError {
    /// Only `PixelFormat::Xrgb8888` is supported by the `XR24` ramfb config.
    UnsupportedFormat,
    /// Geometry is outside QEMU ramfb's limits or has an invalid stride.
    InvalidGeometry,
    /// The pixel buffer is smaller than `stride_bytes * height`.
    BufferTooSmall,
    /// The caller-provided DMA scratch buffer is too small or misaligned.
    InvalidDmaBuffer,
    /// No `etc/ramfb` fw_cfg item was found.
    FileNotFound,
    /// The fw_cfg device rejected the DMA write.
    FwCfgRejected,
    /// The fw_cfg DMA operation did not complete within the poll bound.
    Timeout,
}

impl fmt::Display for RamfbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnsupportedFormat => "ramfb: unsupported pixel format",
            Self::InvalidGeometry => "ramfb: invalid geometry",
            Self::BufferTooSmall => "ramfb: pixel buffer too small",
            Self::InvalidDmaBuffer => "ramfb: invalid DMA scratch buffer",
            Self::FileNotFound => "ramfb: etc/ramfb not found",
            Self::FwCfgRejected => "ramfb: fw_cfg write rejected",
            Self::Timeout => "ramfb: fw_cfg DMA timeout",
        })
    }
}

/// Errors returned while constructing a [`SimpleFb`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FbError {
    InvalidGeometry,
    BufferTooSmall,
}

impl fmt::Display for FbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidGeometry => "simple-framebuffer: invalid geometry",
            Self::BufferTooSmall => "simple-framebuffer: region too small",
        })
    }
}

/// Encodes a QEMU `RAMFBCfg` (all fields big-endian, 28 bytes packed).
pub fn encode_ramfb_cfg(addr: u64, width: u32, height: u32, stride: u32) -> [u8; RAMFB_CFG_LEN] {
    let mut out = [0u8; RAMFB_CFG_LEN];
    out[0..8].copy_from_slice(&addr.to_be_bytes());
    out[8..12].copy_from_slice(&DRM_FORMAT_XRGB8888.to_be_bytes());
    out[12..16].copy_from_slice(&0u32.to_be_bytes()); // flags
    out[16..20].copy_from_slice(&width.to_be_bytes());
    out[20..24].copy_from_slice(&height.to_be_bytes());
    out[24..28].copy_from_slice(&stride.to_be_bytes());
    out
}

/// Big-endian read at `offset` from a byte buffer.
fn be_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let b = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

#[cfg(test)]
fn be_u64(bytes: &[u8], offset: usize) -> Option<u64> {
    let b = bytes.get(offset..offset.checked_add(8)?)?;
    Some(u64::from_be_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

fn put_be_u32(bytes: &mut [u8], offset: usize, value: u32) {
    if let Some(dst) = bytes.get_mut(offset..offset + 4) {
        dst.copy_from_slice(&value.to_be_bytes());
    }
}

fn put_be_u64(bytes: &mut [u8], offset: usize, value: u64) {
    if let Some(dst) = bytes.get_mut(offset..offset + 8) {
        dst.copy_from_slice(&value.to_be_bytes());
    }
}

/// Validates geometry shared by both drivers.
fn validate_geometry(info: FramebufferInfo, buffer_len: usize) -> Result<usize, (bool, bool)> {
    let bpp = info.format.bytes_per_pixel();
    if info.width == 0 || info.height == 0 {
        return Err((true, false));
    }
    let Some(row_bytes) = (info.width as usize).checked_mul(bpp) else {
        return Err((true, false));
    };
    let Some(stride) = usize::try_from(info.stride_bytes).ok() else {
        return Err((true, false));
    };
    if stride < row_bytes {
        return Err((true, false));
    }
    let Some(required) = stride
        .checked_mul(info.height as usize)
        .filter(|&n| n <= isize::MAX as usize)
    else {
        return Err((true, false));
    };
    if required > buffer_len {
        return Err((false, true));
    }
    Ok(required)
}

// --------------------------------------------------------------------- ramfb

// MMIO helpers. The fw_cfg registers are big-endian; the target is
// little-endian (aarch64), so byte-swapping before a volatile store produces
// the required big-endian byte order in memory.

/// # Safety
/// `addr` must point at a valid, aligned 16-bit fw_cfg selector register.
unsafe fn mmio_write_selector(addr: usize, selector: u16) {
    // SAFETY: caller guarantees `addr` is a valid, aligned MMIO register; the
    // `to_be()` swap makes the little-endian volatile store emit big-endian
    // bytes as required by the fw_cfg MMIO interface.
    unsafe {
        core::ptr::write_volatile(addr as *mut u16, selector.to_be());
    }
}

/// # Safety
/// `addr` must point at a valid, aligned 32-bit fw_cfg register.
unsafe fn mmio_write_u32_be(addr: usize, value: u32) {
    // SAFETY: caller guarantees `addr` is a valid, aligned MMIO register.
    unsafe {
        core::ptr::write_volatile(addr as *mut u32, value.to_be());
    }
}

/// # Safety
/// `addr` must point at a valid 8-bit fw_cfg data register.
unsafe fn mmio_read_u8(addr: usize) -> u8 {
    // SAFETY: caller guarantees `addr` is a valid MMIO data register.
    unsafe { core::ptr::read_volatile(addr as *const u8) }
}

/// # Safety
/// `mmio_base` must be the base of a live fw_cfg MMIO region.
unsafe fn find_fw_cfg_file(mmio_base: usize, wanted: &[u8]) -> Result<u16, RamfbError> {
    // SAFETY: caller guarantees mmio_base is a valid fw_cfg MMIO region.
    unsafe {
        mmio_write_selector(mmio_base + 8, FW_CFG_FILE_DIR);
    }
    let mut count_bytes = [0u8; 4];
    for b in count_bytes.iter_mut() {
        // SAFETY: caller guarantees mmio_base is valid; each 8-bit read of the
        // data register at offset 0 advances the item offset by one.
        *b = unsafe { mmio_read_u8(mmio_base) };
    }
    let count = be_u32(&count_bytes, 0).unwrap_or(0);
    if count == 0 {
        return Err(RamfbError::FileNotFound);
    }
    let entries = count.min(RAMFB_MAX_FILE_ENTRIES);
    for _ in 0..entries {
        let mut entry = [0u8; 64];
        for b in entry.iter_mut() {
            // SAFETY: caller guarantees mmio_base is a valid fw_cfg MMIO
            // region and each 8-bit data read advances the item offset.
            *b = unsafe { mmio_read_u8(mmio_base) };
        }
        let select = u16::from_be_bytes([entry[4], entry[5]]);
        let raw_name = &entry[8..64];
        let name_len = raw_name
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(raw_name.len());
        if &raw_name[..name_len] == wanted {
            return Ok(select);
        }
    }
    Err(RamfbError::FileNotFound)
}

/// Lays out the 16-byte fw_cfg DMA descriptor and the 28-byte RAMFBCfg in
/// the caller's DMA scratch buffer, then cleans the range before the device
/// reads it. Split out so the descriptor/cache sequence is host-testable.
fn prepare_ramfb_descriptor(
    dma: &mut [u8],
    dma_addr: u64,
    select: u16,
    cfg: &[u8; RAMFB_CFG_LEN],
    clean: CacheCleanFn,
) {
    let cfg_addr = dma_addr.saturating_add(16);
    dma[..DMA_SCRATCH_LEN].fill(0);
    let control = ((select as u32) << 16) | FW_CFG_DMA_CTL_SELECT | FW_CFG_DMA_CTL_WRITE;
    put_be_u32(dma, 0, control);
    put_be_u32(dma, 4, RAMFB_CFG_LEN as u32);
    put_be_u64(dma, 8, cfg_addr);
    dma[16..16 + RAMFB_CFG_LEN].copy_from_slice(cfg);
    clean(
        dma_addr as usize,
        (dma_addr as usize).saturating_add(DMA_SCRATCH_LEN),
    );
}

/// Invalidates the fw_cfg DMA descriptor/status range before the CPU polls the
/// device-written control word. Split out so the post-trigger cache operation
/// is host-testable.
fn invalidate_ramfb_status(dma_addr: u64, invalidate: CacheInvalidateFn) {
    invalidate(dma_addr as usize, (dma_addr as usize).saturating_add(16));
}

/// QEMU ramfb framebuffer configured via fw_cfg.
///
/// `pixels_mut()` exposes the caller-provided DMA-able framebuffer memory.
/// `present(dirty)` invokes the mandatory `clean` hook for each dirty row so
/// WB-mapped pixel buffers are made visible to the display; QEMU's ramfb scans
/// guest RAM directly, so a no-op hook is sufficient only for coherent
/// memory (QEMU guest RAM or Normal-NC mappings).
pub struct Ramfb<'a> {
    dma: &'a mut [u8],
    pixels: &'a mut [u8],
    info: FramebufferInfo,
    clean: CacheCleanFn,
}

impl fmt::Debug for Ramfb<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ramfb")
            .field("info", &self.info)
            .field("pixel_len", &self.pixels.len())
            .field("has_cache_hook", &true)
            .finish_non_exhaustive()
    }
}

impl<'a> Ramfb<'a> {
    /// Configures QEMU ramfb for `pixels` through the fw_cfg MMIO DMA
    /// interface and returns a framebuffer over it.
    ///
    /// `dma` is a caller-provided DMA-able scratch buffer of at least 48
    /// bytes aligned to 8 bytes; it is only used during construction.
    /// `clean` and `invalidate` are mandatory: `clean` makes CPU writes
    /// visible before the device reads them (descriptor/config and dirty
    /// pixel rows), and `invalidate` drops stale CPU cache lines before the
    /// CPU reads the device-written DMA status word (see the cache contract).
    ///
    /// # Safety
    ///
    /// * `mmio_base` must be the physical/virtual address of a valid fw_cfg
    ///   MMIO window for the lifetime of this call (on QEMU `virt`,
    ///   [`QEMU_VIRT_FW_CFG_BASE`]).
    /// * `dma` and `pixels` must be identity-mapped (virtual address ==
    ///   physical/DMA address), physically contiguous DMA-able memory that the
    ///   device can access. `dma` must be 8-byte aligned.
    /// * **Cache contract:** `dma` is read/written by the fw_cfg DMA master
    ///   and must be mapped Normal-NC (non-cacheable) or otherwise coherent;
    ///   `pixels` must be mapped Normal-NC, or mapped Normal-WB with real
    ///   `clean`/`invalidate` hooks. The driver calls
    ///   `clean([dma_addr, dma_addr+48))` before triggering fw_cfg DMA so the
    ///   device reads the descriptor/config, calls
    ///   `invalidate([dma_addr, dma_addr+16))` after the trigger and before
    ///   polling the device-written control word, and `present(dirty)` calls
    ///   `clean([row_addr, row_addr+row_bytes))` for every dirty pixel row.
    ///   `noop_cache_clean`/`noop_cache_invalidate` are only valid for
    ///   Normal-NC or coherent buffers (e.g. QEMU guest RAM).
    /// * `pixels` must stay valid for `'a` and not be concurrently accessed by
    ///   anything else while borrowed by `Ramfb`.
    pub unsafe fn new(
        mmio_base: usize,
        dma: &'a mut [u8],
        pixels: &'a mut [u8],
        info: FramebufferInfo,
        clean: CacheCleanFn,
        invalidate: CacheInvalidateFn,
    ) -> Result<Self, RamfbError> {
        if info.format != PixelFormat::Xrgb8888 {
            return Err(RamfbError::UnsupportedFormat);
        }
        // QEMU ramfb_create_display_surface rejects width/height < 16.
        if info.width < 16 || info.height < 16 {
            return Err(RamfbError::InvalidGeometry);
        }
        match validate_geometry(info, pixels.len()) {
            Ok(_) => {}
            Err((true, _)) => return Err(RamfbError::InvalidGeometry),
            Err((false, _)) => return Err(RamfbError::BufferTooSmall),
        }
        if dma.len() < DMA_SCRATCH_LEN || !(dma.as_ptr() as usize).is_multiple_of(8) {
            return Err(RamfbError::InvalidDmaBuffer);
        }
        let pixel_addr = pixels.as_ptr() as u64;
        if pixel_addr == 0 || !pixel_addr.is_multiple_of(4) {
            return Err(RamfbError::InvalidGeometry);
        }
        let dma_addr = dma.as_ptr() as usize as u64;

        // Locate the "etc/ramfb" selector key through the MMIO data register.
        // SAFETY: the caller guarantees `mmio_base` is a valid fw_cfg MMIO
        // window; `find_fw_cfg_file` only performs volatile MMIO accesses to it.
        let select = unsafe { find_fw_cfg_file(mmio_base, b"etc/ramfb")? };

        let cfg = encode_ramfb_cfg(pixel_addr, info.width, info.height, info.stride_bytes);
        prepare_ramfb_descriptor(dma, dma_addr, select, &cfg, clean);
        // Ensure descriptor/cfg stores are ordered before the MMIO trigger.
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        // SAFETY: caller guarantees mmio_base points to the fw_cfg MMIO
        // window; writing the 64-bit big-endian DMA register as two 32-bit
        // halves (MSB then LSB) triggers the DMA transfer on the LSB write.
        unsafe {
            mmio_write_u32_be(mmio_base + 16, (dma_addr >> 32) as u32);
            mmio_write_u32_be(mmio_base + 20, dma_addr as u32);
        }
        // Invalidate the descriptor range before polling the device-written
        // control word: `dc cvac` alone would leave a stale valid cache line.
        invalidate_ramfb_status(dma_addr, invalidate);
        // Poll the descriptor control field until cleared or error.
        let control_ptr = dma.as_ptr() as *const u32;
        let mut done = false;
        for _ in 0..DMA_POLL_LIMIT {
            // SAFETY: `control_ptr` is derived from the 8-byte-aligned `dma`
            // buffer, readable for 4 bytes, and QEMU updates it via DMA.
            let raw = unsafe { core::ptr::read_volatile(control_ptr) };
            let ctrl = u32::from_be(raw);
            if ctrl == 0 {
                done = true;
                break;
            }
            if ctrl & FW_CFG_DMA_CTL_ERROR != 0 {
                return Err(RamfbError::FwCfgRejected);
            }
            core::hint::spin_loop();
        }
        if !done {
            return Err(RamfbError::Timeout);
        }
        Ok(Self {
            dma,
            pixels,
            info,
            clean,
        })
    }

    /// Scratch buffer bytes (kept alive for the lifetime of the driver).
    pub fn dma_len(&self) -> usize {
        self.dma.len()
    }
}

impl Framebuffer for Ramfb<'_> {
    fn info(&self) -> FramebufferInfo {
        self.info
    }

    fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels[..]
    }

    fn present(&mut self, dirty: Rect) {
        clean_dirty_rows(self.pixels.as_ptr() as usize, self.info, dirty, self.clean);
    }
}

// ------------------------------------------------------------------ simplefb

/// Linear framebuffer backed by a physical region (device-tree
/// `simple-framebuffer`).
pub struct SimpleFb {
    base_addr: usize,
    size_bytes: usize,
    info: FramebufferInfo,
    clean: CacheCleanFn,
}

impl fmt::Debug for SimpleFb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SimpleFb")
            .field("base_addr", &format_args!("{:#x}", self.base_addr))
            .field("size_bytes", &self.size_bytes)
            .field("info", &self.info)
            .field("has_cache_hook", &true)
            .finish()
    }
}

impl SimpleFb {
    /// Wraps a linear framebuffer region. The `clean` cache hook is mandatory
    /// and is called from `present` with `(address, length)` for each dirty
    /// row so the platform can perform `dc cvac`/`dc civac` range maintenance.
    ///
    /// # Cache contract
    ///
    /// The region must be mapped Normal-NC (non-cacheable), or mapped
    /// Normal-WB with `clean` performing clean/invalidate by range before the
    /// display engine scans out. For a Normal-NC mapping pass
    /// [`noop_cache_clean`]; for Normal-WB pass the platform's cache clean
    /// routine. The hook is never invoked with a range outside
    /// `[base_addr, base_addr + size_bytes)`.
    ///
    /// # Safety
    ///
    /// `base_addr` must be a valid, identity-mapped (or otherwise
    /// CPU-accessible) region of at least `size_bytes` readable/writable
    /// bytes that remains reserved for the framebuffer for the lifetime of
    /// the returned value.
    pub unsafe fn new(
        base_addr: usize,
        size_bytes: usize,
        info: FramebufferInfo,
        clean: CacheCleanFn,
    ) -> Result<Self, FbError> {
        if base_addr == 0 {
            return Err(FbError::InvalidGeometry);
        }
        match validate_geometry(info, size_bytes) {
            Ok(_) => {}
            Err((true, _)) => return Err(FbError::InvalidGeometry),
            Err((false, _)) => return Err(FbError::BufferTooSmall),
        }
        Ok(Self {
            base_addr,
            size_bytes,
            info,
            clean,
        })
    }

    pub fn base_addr(&self) -> usize {
        self.base_addr
    }

    pub fn size_bytes(&self) -> usize {
        self.size_bytes
    }
}

impl Framebuffer for SimpleFb {
    fn info(&self) -> FramebufferInfo {
        self.info
    }

    fn pixels_mut(&mut self) -> &mut [u8] {
        // SAFETY: constructor contract guarantees `base_addr` is valid for
        // `size_bytes` writable bytes for the lifetime of `self`; `&mut self`
        // guarantees exclusive access for the returned borrow, and
        // `size_bytes <= isize::MAX` was validated by `new`.
        unsafe { core::slice::from_raw_parts_mut(self.base_addr as *mut u8, self.size_bytes) }
    }

    fn present(&mut self, dirty: Rect) {
        clean_dirty_rows(self.base_addr, self.info, dirty, self.clean);
    }
}

/// Calls `clean(addr, len)` for each dirty row, clipped to the screen and
/// using checked arithmetic. Shared by both framebuffer drivers.
fn clean_dirty_rows(base_addr: usize, info: FramebufferInfo, dirty: Rect, clean: CacheCleanFn) {
    let screen = Rect {
        x: 0,
        y: 0,
        w: info.width,
        h: info.height,
    };
    let rect = match intersect_rect(dirty, screen) {
        Some(r) => r,
        None => return,
    };
    let bpp = info.format.bytes_per_pixel();
    let stride = info.stride_bytes as usize;
    for row in rect.y..rect.y.saturating_add(rect.h) {
        let Some(row_base) = (row as usize)
            .checked_mul(stride)
            .and_then(|off| base_addr.checked_add(off))
        else {
            continue;
        };
        let Some(addr) = row_base.checked_add((rect.x as usize).saturating_mul(bpp)) else {
            continue;
        };
        let len = (rect.w as usize).saturating_mul(bpp);
        if len == 0 {
            continue;
        }
        clean(addr, addr.saturating_add(len));
    }
}

fn intersect_rect(a: Rect, b: Rect) -> Option<Rect> {
    let ax2 = a.x.checked_add(a.w)?;
    let ay2 = a.y.checked_add(a.h)?;
    let bx2 = b.x.checked_add(b.w)?;
    let by2 = b.y.checked_add(b.h)?;
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let x2 = ax2.min(bx2);
    let y2 = ay2.min(by2);
    if x >= x2 || y >= y2 {
        None
    } else {
        Some(Rect {
            x,
            y,
            w: x2 - x,
            h: y2 - y,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicUsize, Ordering};

    static CLEAN_CALLS: AtomicUsize = AtomicUsize::new(0);
    static LAST_CLEAN_ADDR: AtomicUsize = AtomicUsize::new(0);
    static LAST_CLEAN_END: AtomicUsize = AtomicUsize::new(0);
    static INVALIDATE_CALLS: AtomicUsize = AtomicUsize::new(0);
    static LAST_INVALIDATE_ADDR: AtomicUsize = AtomicUsize::new(0);
    static LAST_INVALIDATE_END: AtomicUsize = AtomicUsize::new(0);

    fn recording_clean(start: usize, end: usize) {
        CLEAN_CALLS.fetch_add(1, Ordering::SeqCst);
        LAST_CLEAN_ADDR.store(start, Ordering::SeqCst);
        LAST_CLEAN_END.store(end, Ordering::SeqCst);
    }

    fn recording_invalidate(start: usize, end: usize) {
        INVALIDATE_CALLS.fetch_add(1, Ordering::SeqCst);
        LAST_INVALIDATE_ADDR.store(start, Ordering::SeqCst);
        LAST_INVALIDATE_END.store(end, Ordering::SeqCst);
    }

    #[test]
    fn ramfb_cfg_is_big_endian_packed() {
        let cfg = encode_ramfb_cfg(0x1122_3344_5566_7788, 1024, 768, 4096);
        assert_eq!(cfg.len(), 28);
        assert_eq!(be_u32(&cfg, 16), Some(1024));
        assert_eq!(
            &cfg[0..8],
            &[0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]
        );
        // fourcc XR24 = fourcc_code('X','R','2','4') = 0x34325258,
        // encoded big-endian in RAMFBCfg: 34 32 52 58.
        assert_eq!(&cfg[8..12], &[0x34, 0x32, 0x52, 0x58]);
        assert_eq!(&cfg[12..16], &[0, 0, 0, 0]);
        assert_eq!(&cfg[16..20], &[0, 0, 0x04, 0]);
        assert_eq!(&cfg[20..24], &[0, 0, 0x03, 0]);
        assert_eq!(&cfg[24..28], &[0, 0, 0x10, 0]);
    }

    #[test]
    fn ramfb_descriptor_is_cleaned_and_status_is_invalidated() {
        let cfg = encode_ramfb_cfg(0x2000_0000, 1024, 768, 4096);
        let mut dma = [0u8; DMA_SCRATCH_LEN];
        CLEAN_CALLS.store(0, Ordering::SeqCst);
        INVALIDATE_CALLS.store(0, Ordering::SeqCst);
        prepare_ramfb_descriptor(&mut dma, 0x1000, 7, &cfg, recording_clean);
        assert_eq!(CLEAN_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(LAST_CLEAN_ADDR.load(Ordering::SeqCst), 0x1000);
        assert_eq!(
            LAST_CLEAN_END.load(Ordering::SeqCst),
            0x1000 + DMA_SCRATCH_LEN
        );
        assert_eq!(be_u32(&dma, 0), Some((7 << 16) | 0x18));
        assert_eq!(be_u32(&dma, 4), Some(RAMFB_CFG_LEN as u32));
        assert_eq!(be_u64(&dma, 8), Some(0x1010));
        assert_eq!(&dma[16..16 + RAMFB_CFG_LEN], &cfg);

        // Post-trigger status range must be invalidated, not merely cleaned.
        invalidate_ramfb_status(0x1000, recording_invalidate);
        assert_eq!(INVALIDATE_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(LAST_INVALIDATE_ADDR.load(Ordering::SeqCst), 0x1000);
        assert_eq!(LAST_INVALIDATE_END.load(Ordering::SeqCst), 0x1010);
        assert_eq!(CLEAN_CALLS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn geometry_validation_rejects_bad_sizes() {
        for format in [
            PixelFormat::Xrgb8888,
            PixelFormat::Xbgr8888,
            PixelFormat::Rgb565,
        ] {
            let bpp = format.bytes_per_pixel() as u32;
            let info = FramebufferInfo {
                width: 10,
                height: 4,
                stride_bytes: 10 * bpp,
                format,
            };
            let required = (10 * bpp * 4) as usize;
            assert_eq!(validate_geometry(info, required), Ok(required));
            assert_eq!(validate_geometry(info, required - 1), Err((false, true)));
            let bad_stride = FramebufferInfo {
                stride_bytes: 10 * bpp - 1,
                ..info
            };
            assert_eq!(
                validate_geometry(bad_stride, required * 2),
                Err((true, false))
            );
            let zero = FramebufferInfo { width: 0, ..info };
            assert_eq!(validate_geometry(zero, required), Err((true, false)));
        }
    }

    #[test]
    fn simplefb_writes_and_calls_clean_per_dirty_row() {
        let info = FramebufferInfo {
            width: 4,
            height: 3,
            stride_bytes: 4 * 4 + 8,
            format: PixelFormat::Xrgb8888,
        };
        let size = (info.stride_bytes * info.height) as usize;
        let mut backing = alloc_vec(size);
        let base = backing.as_mut_ptr() as usize;
        // SAFETY: `backing` is a valid heap allocation of `size` bytes that
        // outlives this test's `SimpleFb`; the region is exclusively borrowed.
        let mut fb = unsafe { SimpleFb::new(base, size, info, recording_clean) }.unwrap();
        assert_eq!(fb.info(), info);
        fb.pixels_mut()[0] = 0xAB;
        fb.pixels_mut()[size - 1] = 0xCD;

        CLEAN_CALLS.store(0, Ordering::SeqCst);
        fb.present(Rect {
            x: 1,
            y: 1,
            w: 2,
            h: 2,
        });
        assert_eq!(CLEAN_CALLS.load(Ordering::SeqCst), 2);
        let expected_start = base + (info.stride_bytes as usize) * 2 + 4;
        assert_eq!(LAST_CLEAN_ADDR.load(Ordering::SeqCst), expected_start);
        assert_eq!(
            LAST_CLEAN_END.load(Ordering::SeqCst),
            expected_start + (2 * 4) as usize
        );
        // Out-of-bounds dirty rect is ignored without calling clean.
        CLEAN_CALLS.store(0, Ordering::SeqCst);
        fb.present(Rect {
            x: 10,
            y: 10,
            w: 4,
            h: 4,
        });
        assert_eq!(CLEAN_CALLS.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn simplefb_validates_constructor() {
        let info = FramebufferInfo {
            width: 16,
            height: 16,
            stride_bytes: 64,
            format: PixelFormat::Xrgb8888,
        };
        // SAFETY: no memory is accessed by the rejected constructor calls;
        // base addresses are non-zero.
        unsafe {
            assert_eq!(
                SimpleFb::new(0, 4096, info, noop_cache_clean).unwrap_err(),
                FbError::InvalidGeometry
            );
            assert_eq!(
                SimpleFb::new(0x1000, 1023, info, noop_cache_clean).unwrap_err(),
                FbError::BufferTooSmall
            );
            let bad = FramebufferInfo {
                stride_bytes: 32,
                ..info
            };
            assert_eq!(
                SimpleFb::new(0x1000, 4096, bad, noop_cache_clean).unwrap_err(),
                FbError::InvalidGeometry
            );
        }
    }

    #[test]
    fn ramfb_rejects_invalid_inputs_before_mmio_access() {
        let info = FramebufferInfo {
            width: 1024,
            height: 768,
            stride_bytes: 1024 * 4,
            format: PixelFormat::Xrgb8888,
        };
        let mut pixels = alloc_vec((info.stride_bytes * info.height) as usize);
        let mut dma = [0u8; 48];
        // SAFETY: all calls below are rejected before touching `mmio_base`
        // (0) or performing any pointer/MMIO access.
        unsafe {
            let small = FramebufferInfo { width: 8, ..info };
            assert_eq!(
                Ramfb::new(
                    0,
                    &mut dma,
                    &mut pixels,
                    small,
                    noop_cache_clean,
                    noop_cache_invalidate
                )
                .unwrap_err(),
                RamfbError::InvalidGeometry
            );
            let rgb565 = FramebufferInfo {
                format: PixelFormat::Rgb565,
                ..info
            };
            assert_eq!(
                Ramfb::new(
                    0,
                    &mut dma,
                    &mut pixels,
                    rgb565,
                    noop_cache_clean,
                    noop_cache_invalidate
                )
                .unwrap_err(),
                RamfbError::UnsupportedFormat
            );
            let mut short = [0u8; 16];
            assert_eq!(
                Ramfb::new(
                    0,
                    &mut short,
                    &mut pixels,
                    info,
                    noop_cache_clean,
                    noop_cache_invalidate
                )
                .unwrap_err(),
                RamfbError::InvalidDmaBuffer
            );
        }
    }

    use alloc::vec::Vec;

    fn alloc_vec(size: usize) -> Vec<u8> {
        alloc::vec![0u8; size]
    }
}
