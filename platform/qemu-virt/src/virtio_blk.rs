//! VIRTIO-MMIO (version 2, modern) block driver for QEMU `virt`.
//!
//! Discovers `virtio,mmio` transports in the DTB, probes for device id 2
//! (`virtio-blk`), negotiates VIRTIO 1.x features, and executes synchronous
//! read/write/flush requests on queue 0 with bounded polling. Every DMA
//! buffer is supplied by [`DmaBlkMemory`] and is validated for length,
//! alignment and non-overlap before any descriptor is written; QEMU `virt`
//! maps RAM identity-mapped (VA == PA) and coherently, so kernel heap memory
//! is valid DMA.
//!
//! References (documentation only; no code copied):
//! * Virtual I/O Device (VIRTIO) Version 1.2, sections 4.2 (virtio-mmio) and
//!   5.2 (block device): register offsets, `VIRTIO_F_VERSION_1`,
//!   `VIRTIO_BLK_F_RO`, `VIRTIO_BLK_F_FLUSH`, request header type values
//!   (0 IN, 1 OUT, 4 FLUSH), the 512-byte sector unit and config-space
//!   capacity at offset 0.
//! * QEMU 11.1.4 `hw/virtio/virtio-mmio.c` and `hw/block/virtio-blk.c`
//!   behaviour observed locally (polled queue, 32 virtio-mmio transports).

use core::ptr;
use core::sync::atomic::{fence, Ordering};

use block_device::{check_request, BlockDevice, BlockError, BlockInfo, Lba};

/// Fixed queue size (power of two). Requests are issued one at a time, so a
/// small ring is sufficient.
pub const QUEUE_SIZE: u16 = 8;
/// Bytes of file data per virtio request (8 logical 512-byte blocks).
pub const MAX_DATA_BYTES: usize = 4096;
/// Monotonic wall-clock bound for handshake and request completion polls
/// (timer-backed, not an iteration count).
const POLL_TIMEOUT_NS: u64 = 5_000_000_000;
/// Monotonic wall-clock bound for a device reset status==0 confirmation.
const RESET_TIMEOUT_NS: u64 = 1_000_000_000;
/// Poll the monotonic clock every this many spin iterations.
const CLOCK_CHECK_EVERY: u32 = 1024;

const REG_MAGIC: usize = 0x000;
const REG_VERSION: usize = 0x004;
const REG_DEVICE_ID: usize = 0x008;
const REG_DEVICE_FEATURES: usize = 0x010;
const REG_DEVICE_FEATURES_SEL: usize = 0x014;
const REG_DRIVER_FEATURES: usize = 0x020;
const REG_DRIVER_FEATURES_SEL: usize = 0x024;
const REG_QUEUE_SEL: usize = 0x030;
const REG_QUEUE_NUM_MAX: usize = 0x034;
const REG_QUEUE_NUM: usize = 0x038;
const REG_QUEUE_READY: usize = 0x044;
const REG_QUEUE_NOTIFY: usize = 0x050;
const REG_INTERRUPT_ACK: usize = 0x064;
const REG_STATUS: usize = 0x070;
const REG_QUEUE_DESC_LOW: usize = 0x080;
const REG_QUEUE_DRIVER_LOW: usize = 0x090;
const REG_QUEUE_DEVICE_LOW: usize = 0x0a0;
const REG_CONFIG: usize = 0x100;

const VIRTIO_MMIO_MAGIC: u32 = 0x7472_6976; // "virt"
const VIRTIO_MMIO_VERSION_MODERN: u32 = 2;
const VIRTIO_DEVICE_ID_BLOCK: u32 = 2;

const VIRTIO_STATUS_ACKNOWLEDGE: u32 = 1;
const VIRTIO_STATUS_DRIVER: u32 = 2;
const VIRTIO_STATUS_DRIVER_OK: u32 = 4;
const VIRTIO_STATUS_FEATURES_OK: u32 = 8;
const VIRTIO_STATUS_FAILED: u32 = 128;

const VIRTIO_BLK_F_RO: u32 = 1 << 5;
const VIRTIO_BLK_F_FLUSH: u32 = 1 << 9;
const VIRTIO_F_VERSION_1_HIGH: u32 = 1;

const VIRTQ_DESC_F_NEXT: u16 = 1;
const VIRTQ_DESC_F_WRITE: u16 = 2;

const VIRTIO_BLK_T_IN: u32 = 0;
const VIRTIO_BLK_T_OUT: u32 = 1;
const VIRTIO_BLK_T_FLUSH: u32 = 4;

const DESC_BYTES: usize = 16 * QUEUE_SIZE as usize;
const AVAIL_BYTES: usize = 4 + 2 * QUEUE_SIZE as usize;
const USED_BYTES: usize = 4 + 8 * QUEUE_SIZE as usize;
const REQ_HEADER_BYTES: usize = 16;
const REQ_BYTES: usize = REQ_HEADER_BYTES + MAX_DATA_BYTES + 1;

const AVAIL_OFFSET: usize = 256;
const USED_OFFSET: usize = 512;
const REQ_OFFSET: usize = 1024;
const DMA_BLOCK_BYTES: usize = 8192;

/// Errors returned while probing or negotiating a virtio-blk device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VirtioBlkError {
    BadMagic(u32),
    BadVersion(u32),
    NotBlock(u32),
    NoVersion1,
    FeatureNegotiationFailed,
    NoQueue,
    DmaTooSmall,
    MisalignedDma,
    NoDevice,
}

/// Caller-provided DMA memory for the virtqueue and request bounce buffer.
///
/// Construct it with [`DmaBlkMemory::from_block`] over one 16-byte-aligned,
/// physically contiguous, identity-mapped (`VA == PA`) buffer of at least
/// [`DmaBlkMemory::REQUIRED_BYTES`] bytes. QEMU `virt` maps all RAM
/// identity-mapped and coherently; on non-coherent hardware the buffer must
/// be Normal-NC or kept coherent around DMA (this driver performs no cache
/// maintenance).
pub struct DmaBlkMemory<'a> {
    desc: &'a mut [u8],
    avail: &'a mut [u8],
    used: &'a mut [u8],
    req: &'a mut [u8],
}

impl core::fmt::Debug for DmaBlkMemory<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("DmaBlkMemory")
            .field("desc_len", &self.desc.len())
            .field("avail_len", &self.avail.len())
            .field("used_len", &self.used.len())
            .field("req_len", &self.req.len())
            .finish()
    }
}

impl<'a> DmaBlkMemory<'a> {
    /// Minimum backing block size.
    pub const REQUIRED_BYTES: usize = DMA_BLOCK_BYTES;

    /// Splits a block into the descriptor table, available ring, used ring
    /// and request bounce buffer, validating size and alignment.
    pub fn from_block(block: &'a mut [u8]) -> Result<Self, VirtioBlkError> {
        if block.len() < DMA_BLOCK_BYTES {
            return Err(VirtioBlkError::DmaTooSmall);
        }
        let base = block.as_ptr() as usize;
        if !base.is_multiple_of(16) {
            return Err(VirtioBlkError::MisalignedDma);
        }
        let (head, rest) = block.split_at_mut(AVAIL_OFFSET);
        let (avail_region, rest) = rest.split_at_mut(USED_OFFSET - AVAIL_OFFSET);
        let (used_region, rest) = rest.split_at_mut(REQ_OFFSET - USED_OFFSET);
        if head.len() < DESC_BYTES
            || avail_region.len() < AVAIL_BYTES
            || used_region.len() < USED_BYTES
            || rest.len() < REQ_BYTES
        {
            return Err(VirtioBlkError::DmaTooSmall);
        }
        let desc = &mut head[..DESC_BYTES];
        let avail = &mut avail_region[..AVAIL_BYTES];
        let used = &mut used_region[..USED_BYTES];
        let req = &mut rest[..REQ_BYTES];
        if !(desc.as_ptr() as usize).is_multiple_of(16)
            || !(avail.as_ptr() as usize).is_multiple_of(2)
            || !(used.as_ptr() as usize).is_multiple_of(4)
            || !(req.as_ptr() as usize).is_multiple_of(16)
        {
            return Err(VirtioBlkError::MisalignedDma);
        }
        Ok(Self {
            desc,
            avail,
            used,
            req,
        })
    }

    fn validate(&self) -> Result<(), VirtioBlkError> {
        if self.desc.len() < DESC_BYTES
            || self.avail.len() < AVAIL_BYTES
            || self.used.len() < USED_BYTES
            || self.req.len() < REQ_BYTES
        {
            return Err(VirtioBlkError::DmaTooSmall);
        }
        if !(self.desc.as_ptr() as usize).is_multiple_of(16)
            || !(self.avail.as_ptr() as usize).is_multiple_of(2)
            || !(self.used.as_ptr() as usize).is_multiple_of(4)
            || !(self.req.as_ptr() as usize).is_multiple_of(16)
        {
            return Err(VirtioBlkError::MisalignedDma);
        }
        Ok(())
    }
}

/// Transport register access used by [`VirtioBlk`]. The real implementation is
/// [`Mmio`]; tests supply a simulated device.
pub trait VirtioMmio {
    /// Read one 32-bit transport register at `off`.
    fn read32(&self, off: usize) -> u32;
    /// Write one 32-bit transport register at `off`.
    fn write32(&self, off: usize, value: u32);
    /// Write a 64-bit queue-address register pair at `off`.
    fn write64(&self, off: usize, value: u64) {
        self.write32(off, value as u32);
        self.write32(off + 4, (value >> 32) as u32);
    }
}

/// Virtio-mmio transport window. Only constructed by [`VirtioBlk::new`] /
/// [`VirtioBlk::probe`] under their safety contracts.
pub struct Mmio {
    base: usize,
}

impl core::fmt::Debug for Mmio {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Mmio")
            .field("base", &format_args!("{:#x}", self.base))
            .finish()
    }
}

impl VirtioMmio for Mmio {
    fn read32(&self, off: usize) -> u32 {
        // SAFETY: `Mmio` is only constructed under the live, identity-mapped
        // virtio-mmio window contract of `VirtioBlk::new`/`probe`, and every
        // caller passes a fixed 4-byte-aligned transport register offset.
        unsafe { ((self.base + off) as *const u32).read_volatile() }
    }

    fn write32(&self, off: usize, value: u32) {
        // SAFETY: same live-window contract; writes only documented transport
        // registers at fixed 4-byte-aligned offsets.
        unsafe { ((self.base + off) as *mut u32).write_volatile(value) }
    }

    fn write64(&self, off: usize, value: u64) {
        // SAFETY: same live-window contract; the caller passes one of the
        // 64-bit queue address register pairs at 0x080/0x090/0x0a0.
        unsafe {
            ((self.base + off) as *mut u32).write_volatile(value as u32);
            ((self.base + off + 4) as *mut u32).write_volatile((value >> 32) as u32);
        }
    }
}

fn put_u16(buf: &mut [u8], off: usize, value: u16) {
    if let Some(dst) = buf.get_mut(off..off + 2) {
        dst.copy_from_slice(&value.to_le_bytes());
    }
}

fn put_u32(buf: &mut [u8], off: usize, value: u32) {
    if let Some(dst) = buf.get_mut(off..off + 4) {
        dst.copy_from_slice(&value.to_le_bytes());
    }
}

fn put_u64(buf: &mut [u8], off: usize, value: u64) {
    if let Some(dst) = buf.get_mut(off..off + 8) {
        dst.copy_from_slice(&value.to_le_bytes());
    }
}

fn desc_set(
    desc: &mut [u8],
    index: usize,
    addr: u64,
    len: u32,
    flags: u16,
    next: u16,
) -> Result<(), BlockError> {
    let off = index * 16;
    if off + 16 > desc.len() {
        return Err(BlockError::BadBuffer);
    }
    put_u64(desc, off, addr);
    put_u32(desc, off + 8, len);
    put_u16(desc, off + 12, flags);
    put_u16(desc, off + 14, next);
    Ok(())
}

/// A configured virtio-blk device owning its DMA block.
#[derive(Debug)]
pub struct VirtioBlk<'a, B: VirtioMmio = Mmio> {
    mmio: B,
    dma: DmaBlkMemory<'a>,
    capacity: u64,
    read_only: bool,
    flush_supported: bool,
    last_used: u16,
    avail_idx: u16,
    failed: bool,
    /// True only while the device is known not to access the DMA block. A
    /// timed-out request clears this until a device reset is confirmed by
    /// reading status 0; an unconfirmed reset leaves it false forever.
    quiescent: bool,
    /// Monotonic nanosecond clock for poll deadlines (platform timer in the
    /// kernel; a fake clock in host tests).
    now_ns: fn() -> u64,
}

/// Collects the MMIO base addresses of every `virtio,mmio` node in `dtb`.
/// Malformed or truncated DTBs stop the scan safely and return the count
/// collected so far.
pub fn find_virtio_mmio(dtb: &[u8], out: &mut [u64]) -> usize {
    const FDT_MAGIC: u32 = 0xd00d_feed;
    const FDT_BEGIN_NODE: u32 = 1;
    const FDT_END_NODE: u32 = 2;
    const FDT_PROP: u32 = 3;
    const FDT_NOP: u32 = 4;
    const FDT_END: u32 = 9;
    const MAX_DEPTH: usize = 8;

    #[derive(Clone, Copy, Default)]
    struct Node<'a> {
        compatible: Option<&'a [u8]>,
        reg: Option<&'a [u8]>,
        addr_cells: u32,
        size_cells: u32,
    }

    fn be32(bytes: &[u8], off: usize) -> Option<u32> {
        let b = bytes.get(off..off.checked_add(4)?)?;
        Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn align4(n: usize) -> Option<usize> {
        n.checked_add(3).map(|v| v & !3)
    }
    fn cstr(bytes: &[u8], off: usize) -> Option<&[u8]> {
        let tail = bytes.get(off..)?;
        let end = tail.iter().position(|&b| b == 0)?;
        Some(&tail[..end])
    }
    fn reg_addr(value: &[u8], cells: u32) -> Option<u64> {
        if !(1..=2).contains(&cells) {
            return None;
        }
        let mut addr = 0u64;
        for i in 0..cells as usize {
            addr = (addr << 32) | u64::from(be32(value, i * 4)?);
        }
        Some(addr)
    }

    let Some(magic) = be32(dtb, 0) else {
        return 0;
    };
    if magic != FDT_MAGIC {
        return 0;
    }
    let Some(total) = be32(dtb, 4).map(|v| v as usize) else {
        return 0;
    };
    let Some(off_struct) = be32(dtb, 8).map(|v| v as usize) else {
        return 0;
    };
    let Some(off_strings) = be32(dtb, 12).map(|v| v as usize) else {
        return 0;
    };
    let Some(size_struct) = be32(dtb, 36).map(|v| v as usize) else {
        return 0;
    };
    let size = total.min(dtb.len());
    let struct_end = off_struct
        .checked_add(size_struct)
        .map(|e| e.min(size))
        .unwrap_or(size);
    if off_struct >= struct_end || off_strings >= size {
        return 0;
    }

    let mut stack = [Node::default(); MAX_DEPTH];
    stack[0] = Node {
        addr_cells: 2,
        size_cells: 1,
        ..Node::default()
    };
    let mut depth = 0usize;
    let mut off = off_struct;
    let mut found = 0usize;
    while off < struct_end {
        let Some(token) = be32(dtb, off) else {
            break;
        };
        off += 4;
        match token {
            FDT_BEGIN_NODE => {
                if depth + 1 >= MAX_DEPTH {
                    break;
                }
                let Some(name) = cstr(dtb, off) else {
                    break;
                };
                let Some(next) = align4(off + name.len() + 1).filter(|&n| n <= struct_end) else {
                    break;
                };
                off = next;
                let parent = stack[depth];
                depth += 1;
                stack[depth] = Node {
                    addr_cells: parent.addr_cells,
                    size_cells: parent.size_cells,
                    ..Node::default()
                };
            }
            FDT_END_NODE => {
                if depth < stack.len() {
                    let node = stack[depth];
                    if node
                        .compatible
                        .is_some_and(|c| c.split(|&b| b == 0).any(|s| s == b"virtio,mmio"))
                    {
                        if let Some(reg) = node.reg {
                            if let Some(addr) = reg_addr(reg, node.addr_cells) {
                                if found < out.len() {
                                    out[found] = addr;
                                    found += 1;
                                }
                            }
                        }
                    }
                }
                depth = depth.saturating_sub(1);
            }
            FDT_PROP => {
                let (Some(len), Some(nameoff)) = (be32(dtb, off), be32(dtb, off + 4)) else {
                    break;
                };
                let len = len as usize;
                let data_start = off + 8;
                let Some(data_end) = data_start.checked_add(len).filter(|&e| e <= struct_end)
                else {
                    break;
                };
                let Some(next) = align4(data_end).filter(|&n| n <= struct_end) else {
                    break;
                };
                off = next;
                let Some(name) = cstr(dtb, off_strings.saturating_add(nameoff as usize)) else {
                    continue;
                };
                let Some(node) = stack.get_mut(depth) else {
                    continue;
                };
                let value = &dtb[data_start..data_end];
                match name {
                    b"compatible" => node.compatible = Some(value),
                    b"reg" => node.reg = Some(value),
                    b"#address-cells" if len >= 4 => {
                        node.addr_cells = be32(value, 0).unwrap_or(2);
                    }
                    b"#size-cells" if len >= 4 => {
                        node.size_cells = be32(value, 0).unwrap_or(2);
                    }
                    _ => {}
                }
            }
            FDT_NOP => {}
            FDT_END => break,
            _ => break,
        }
    }
    found
}

impl<'a> VirtioBlk<'a> {
    /// Probes the DTB's virtio-mmio transports for a block device and
    /// initialises it.
    ///
    /// # Safety
    /// `dtb` must be a valid device-tree blob and every `virtio,mmio` window
    /// it names must be a live, identity-mapped MMIO window; `dma` must
    /// satisfy [`DmaBlkMemory`]'s identity-mapped/coherent contract for the
    /// lifetime of the driver.
    pub unsafe fn probe(dtb: &[u8], dma: DmaBlkMemory<'a>) -> Result<Self, VirtioBlkError> {
        let mut bases = [0u64; 32];
        let count = find_virtio_mmio(dtb, &mut bases);
        for &base in &bases[..count] {
            if !base.is_multiple_of(4) {
                continue;
            }
            let mmio = Mmio {
                base: base as usize,
            };
            // Every address from the DTB's virtio,mmio nodes is contractually
            // a live MMIO window; probe registers are aligned.
            let (magic, version, device_id) = (
                mmio.read32(REG_MAGIC),
                mmio.read32(REG_VERSION),
                mmio.read32(REG_DEVICE_ID),
            );
            if magic == VIRTIO_MMIO_MAGIC
                && version == VIRTIO_MMIO_VERSION_MODERN
                && device_id == VIRTIO_DEVICE_ID_BLOCK
            {
                // SAFETY: same window/device checks as above; dma contract is
                // forwarded from this function's safety contract.
                return unsafe { Self::new(base as usize, dma) };
            }
        }
        Err(VirtioBlkError::NoDevice)
    }

    /// Initialises one virtio-mmio block transport at `base`.
    ///
    /// # Safety
    /// `base` must be a live, identity-mapped virtio-mmio v2 window with
    /// device id 2, and `dma` must satisfy [`DmaBlkMemory`]'s contract for
    /// the lifetime of the returned driver.
    pub unsafe fn new(base: usize, dma: DmaBlkMemory<'a>) -> Result<Self, VirtioBlkError> {
        if !base.is_multiple_of(4) {
            return Err(VirtioBlkError::MisalignedDma);
        }
        let mmio = Mmio { base };
        // Caller guarantees `base` is a live virtio-mmio window and the
        // offsets are fixed 4-byte-aligned transport registers.
        let (magic, version, device_id) = (
            mmio.read32(REG_MAGIC),
            mmio.read32(REG_VERSION),
            mmio.read32(REG_DEVICE_ID),
        );
        if magic != VIRTIO_MMIO_MAGIC {
            return Err(VirtioBlkError::BadMagic(magic));
        }
        if version != VIRTIO_MMIO_VERSION_MODERN {
            return Err(VirtioBlkError::BadVersion(version));
        }
        if device_id != VIRTIO_DEVICE_ID_BLOCK {
            return Err(VirtioBlkError::NotBlock(device_id));
        }
        dma.validate()?;
        dma.desc.fill(0);
        dma.avail.fill(0);
        dma.used.fill(0);
        dma.req.fill(0);

        // Reset and start feature negotiation (VIRTIO 1.2 §3.1.1 / §4.2.3).
        // Live MMIO window; fixed transport register offsets.
        mmio.write32(REG_STATUS, 0);
        mmio.write32(REG_STATUS, VIRTIO_STATUS_ACKNOWLEDGE);
        mmio.write32(REG_STATUS, VIRTIO_STATUS_ACKNOWLEDGE | VIRTIO_STATUS_DRIVER);
        mmio.write32(REG_DEVICE_FEATURES_SEL, 0);
        let dev_low = mmio.read32(REG_DEVICE_FEATURES);
        mmio.write32(REG_DEVICE_FEATURES_SEL, 1);
        let dev_high = mmio.read32(REG_DEVICE_FEATURES);
        if dev_high & VIRTIO_F_VERSION_1_HIGH == 0 {
            return Err(VirtioBlkError::NoVersion1);
        }
        let read_only = dev_low & VIRTIO_BLK_F_RO != 0;
        let flush_supported = dev_low & VIRTIO_BLK_F_FLUSH != 0;
        let mut driver_low = 0u32;
        if read_only {
            driver_low |= VIRTIO_BLK_F_RO;
        }
        if flush_supported {
            driver_low |= VIRTIO_BLK_F_FLUSH;
        }
        // Negotiate only VERSION_1 plus optional RO/FLUSH bits the device
        // offered, then confirm FEATURES_OK.
        mmio.write32(REG_DRIVER_FEATURES_SEL, 0);
        mmio.write32(REG_DRIVER_FEATURES, driver_low);
        mmio.write32(REG_DRIVER_FEATURES_SEL, 1);
        mmio.write32(REG_DRIVER_FEATURES, VIRTIO_F_VERSION_1_HIGH);
        mmio.write32(
            REG_STATUS,
            VIRTIO_STATUS_ACKNOWLEDGE | VIRTIO_STATUS_DRIVER | VIRTIO_STATUS_FEATURES_OK,
        );
        let mut negotiated = false;
        let deadline = crate::timer::now_ns().saturating_add(POLL_TIMEOUT_NS);
        let mut spins = 0u32;
        loop {
            let status = mmio.read32(REG_STATUS);
            if status & VIRTIO_STATUS_FAILED != 0 {
                break;
            }
            if status & VIRTIO_STATUS_FEATURES_OK != 0 {
                negotiated = true;
                break;
            }
            spins = spins.wrapping_add(1);
            if spins.is_multiple_of(CLOCK_CHECK_EVERY) && crate::timer::now_ns() >= deadline {
                break;
            }
            core::hint::spin_loop();
        }
        if !negotiated {
            return Err(VirtioBlkError::FeatureNegotiationFailed);
        }

        let qsize = QUEUE_SIZE;
        let desc_addr = dma.desc.as_ptr() as u64;
        let avail_addr = dma.avail.as_ptr() as u64;
        let used_addr = dma.used.as_ptr() as u64;
        // Queue 0 exists (QEMU virtio-blk provides a queue with max >= 8),
        // ring addresses come from the validated, identity-mapped DMA block,
        // and queue status is published last.
        mmio.write32(REG_QUEUE_SEL, 0);
        let max = mmio.read32(REG_QUEUE_NUM_MAX);
        if max == 0 || max < u32::from(qsize) {
            return Err(VirtioBlkError::NoQueue);
        }
        mmio.write32(REG_QUEUE_NUM, u32::from(qsize));
        mmio.write64(REG_QUEUE_DESC_LOW, desc_addr);
        mmio.write64(REG_QUEUE_DRIVER_LOW, avail_addr);
        mmio.write64(REG_QUEUE_DEVICE_LOW, used_addr);
        mmio.write32(REG_QUEUE_READY, 1);
        mmio.write32(
            REG_STATUS,
            VIRTIO_STATUS_ACKNOWLEDGE
                | VIRTIO_STATUS_DRIVER
                | VIRTIO_STATUS_FEATURES_OK
                | VIRTIO_STATUS_DRIVER_OK,
        );
        // Config space: u64 capacity in 512-byte sectors at offset 0.
        let low = mmio.read32(REG_CONFIG) as u64;
        let high = mmio.read32(REG_CONFIG + 4) as u64;
        let capacity = low | (high << 32);

        Ok(Self {
            mmio,
            dma,
            capacity,
            read_only,
            flush_supported,
            last_used: 0,
            avail_idx: 0,
            failed: false,
            quiescent: true,
            now_ns: crate::timer::now_ns,
        })
    }
}

impl<'a, B: VirtioMmio> VirtioBlk<'a, B> {
    /// True while the device is known not to touch the DMA block. Callers
    /// must not free or reuse the block while this is false.
    pub fn is_quiescent(&self) -> bool {
        self.quiescent
    }

    fn req_byte(&self, offset: usize) -> u8 {
        if offset >= self.dma.req.len() {
            return 0xff;
        }
        // SAFETY: `offset < req.len()` checked above, and the device has
        // completed the request before the status byte is read.
        unsafe { ptr::read_volatile(self.dma.req.as_ptr().add(offset)) }
    }

    fn used_index(&self) -> u16 {
        // SAFETY: `used` is at least 4 bytes, 4-byte aligned, and valid DMA;
        // the device updates the index with release ordering.
        unsafe { ptr::read_volatile(self.dma.used.as_ptr().add(2) as *const u16) }
    }

    /// Resets the device (status = 0) and waits, bounded, for the status
    /// register to read back 0 (VIRTIO 1.2 §3.1.1). Returns true only when
    /// the device confirmed the reset, proving it no longer accesses the
    /// queue or DMA block.
    fn reset_device(&mut self) -> bool {
        self.mmio.write32(REG_STATUS, 0);
        let deadline = (self.now_ns)().saturating_add(RESET_TIMEOUT_NS);
        let mut spins = 0u32;
        loop {
            if self.mmio.read32(REG_STATUS) == 0 {
                return true;
            }
            spins = spins.wrapping_add(1);
            if spins.is_multiple_of(CLOCK_CHECK_EVERY) && (self.now_ns)() >= deadline {
                return false;
            }
            core::hint::spin_loop();
        }
    }

    fn submit(
        &mut self,
        request_type: u32,
        sector: u64,
        data_len: usize,
        device_writes_data: bool,
    ) -> Result<(), BlockError> {
        if self.failed {
            return Err(BlockError::NotReady);
        }
        if data_len > MAX_DATA_BYTES || !data_len.is_multiple_of(512) {
            return Err(BlockError::BadBuffer);
        }
        if request_type == VIRTIO_BLK_T_IN && (data_len == 0 || !device_writes_data) {
            return Err(BlockError::BadBuffer);
        }
        if request_type == VIRTIO_BLK_T_OUT && (data_len == 0 || device_writes_data) {
            return Err(BlockError::BadBuffer);
        }
        if request_type == VIRTIO_BLK_T_FLUSH && (data_len != 0 || device_writes_data) {
            return Err(BlockError::BadBuffer);
        }
        let status_off = REQ_HEADER_BYTES + data_len;
        if status_off >= self.dma.req.len() {
            return Err(BlockError::BadBuffer);
        }
        put_u32(self.dma.req, 0, request_type);
        put_u32(self.dma.req, 4, 0);
        put_u64(self.dma.req, 8, sector);
        let req_addr = self.dma.req.as_ptr() as u64;
        let data_addr = req_addr + REQ_HEADER_BYTES as u64;
        let status_addr = req_addr + status_off as u64;

        // Header descriptor is readable by the device; the data descriptor is
        // device-writable for IN requests, readable for OUT; status is always
        // device-writable.
        let mut status_desc = 1usize;
        desc_set(
            self.dma.desc,
            0,
            req_addr,
            REQ_HEADER_BYTES as u32,
            VIRTQ_DESC_F_NEXT,
            1,
        )?;
        if data_len != 0 {
            desc_set(
                self.dma.desc,
                1,
                data_addr,
                data_len as u32,
                VIRTQ_DESC_F_NEXT
                    | if device_writes_data {
                        VIRTQ_DESC_F_WRITE
                    } else {
                        0
                    },
                2,
            )?;
            status_desc = 2;
        }
        desc_set(
            self.dma.desc,
            status_desc,
            status_addr,
            1,
            VIRTQ_DESC_F_WRITE,
            0,
        )?;

        let slot = (self.avail_idx % QUEUE_SIZE) as usize;
        // SAFETY: `slot < QUEUE_SIZE`; avail ring has ``4 + 2*qsize`` bytes
        // and is 2-byte aligned, valid DMA memory.
        unsafe {
            ptr::write_volatile(self.dma.avail.as_mut_ptr().add(4 + slot * 2) as *mut u16, 0);
        }
        self.avail_idx = self.avail_idx.wrapping_add(1);
        fence(Ordering::SeqCst);
        // SAFETY: avail index is at offset 2 in the >=20-byte avail ring.
        unsafe {
            ptr::write_volatile(
                self.dma.avail.as_mut_ptr().add(2) as *mut u16,
                self.avail_idx,
            );
        }
        fence(Ordering::SeqCst);
        // Queue 0 is configured and ready.
        self.mmio.write32(REG_QUEUE_NOTIFY, 0);

        let mut timed_out = true;
        let deadline = (self.now_ns)().saturating_add(POLL_TIMEOUT_NS);
        let mut spins = 0u32;
        loop {
            if self.used_index() != self.last_used {
                timed_out = false;
                break;
            }
            spins = spins.wrapping_add(1);
            if spins.is_multiple_of(CLOCK_CHECK_EVERY) && (self.now_ns)() >= deadline {
                break;
            }
            core::hint::spin_loop();
        }
        if timed_out {
            // The device may still write rings/data into the DMA block. Mark
            // the driver dead and reset it (VIRTIO 1.2 §3.1.1 device reset);
            // only a confirmed status==0 proves it has stopped using the queue.
            self.failed = true;
            self.quiescent = false;
            if self.reset_device() {
                self.quiescent = true;
            }
            return Err(BlockError::Timeout);
        }
        fence(Ordering::SeqCst);
        let used_slot = (self.last_used % QUEUE_SIZE) as usize;
        // SAFETY: `used_slot < QUEUE_SIZE`, used ring holds `4 + 8*qsize`
        // bytes, and the device published this entry before the index read.
        let (id, len) = unsafe {
            let entry = self.dma.used.as_ptr().add(4 + used_slot * 8);
            (
                ptr::read_volatile(entry as *const u32),
                ptr::read_volatile(entry.add(4) as *const u32),
            )
        };
        self.last_used = self.last_used.wrapping_add(1);
        self.mmio.write32(REG_INTERRUPT_ACK, u32::MAX);
        let expected_used = if device_writes_data { 1 + data_len } else { 1 };
        if id != 0 || (len as usize) < expected_used {
            self.failed = true;
            return Err(BlockError::Io);
        }
        match self.req_byte(status_off) {
            0 => Ok(()),
            1 => Err(BlockError::Io),
            2 => Err(BlockError::Unsupported),
            _ => Err(BlockError::Io),
        }
    }
}

impl<B: VirtioMmio> BlockDevice for VirtioBlk<'_, B> {
    fn info(&self) -> BlockInfo {
        BlockInfo {
            block_size: 512,
            block_count: self.capacity,
            read_only: self.read_only,
        }
    }

    fn read_blocks(&mut self, lba: Lba, buf: &mut [u8]) -> Result<(), BlockError> {
        let info = self.info();
        let blocks = check_request(&info, lba, buf.len())?;
        if self.failed {
            return Err(BlockError::NotReady);
        }
        let mut done = 0u64;
        while done < blocks {
            let chunk_blocks = (blocks - done).min((MAX_DATA_BYTES / 512) as u64);
            let bytes = (chunk_blocks * 512) as usize;
            self.submit(VIRTIO_BLK_T_IN, lba + done, bytes, true)?;
            let src = 16..16 + bytes;
            let dst = (done * 512) as usize..(done * 512) as usize + bytes;
            buf[dst].copy_from_slice(&self.dma.req[src]);
            done += chunk_blocks;
        }
        Ok(())
    }

    fn write_blocks(&mut self, lba: Lba, buf: &[u8]) -> Result<(), BlockError> {
        let info = self.info();
        let blocks = check_request(&info, lba, buf.len())?;
        if info.read_only {
            return Err(BlockError::ReadOnly);
        }
        if self.failed {
            return Err(BlockError::NotReady);
        }
        let mut done = 0u64;
        while done < blocks {
            let chunk_blocks = (blocks - done).min((MAX_DATA_BYTES / 512) as u64);
            let bytes = (chunk_blocks * 512) as usize;
            let src = (done * 512) as usize..(done * 512) as usize + bytes;
            self.dma.req[16..16 + bytes].copy_from_slice(&buf[src]);
            self.submit(VIRTIO_BLK_T_OUT, lba + done, bytes, false)?;
            done += chunk_blocks;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), BlockError> {
        if self.read_only {
            return Ok(());
        }
        if !self.flush_supported {
            return Err(BlockError::Unsupported);
        }
        self.submit(VIRTIO_BLK_T_FLUSH, 0, 0, false)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    #[repr(align(16))]
    struct Aligned([u8; DMA_BLOCK_BYTES]);

    #[repr(align(16))]
    struct AlignedBig([u8; DMA_BLOCK_BYTES + 16]);

    #[test]
    fn dma_layout_validation() {
        let mut block = Aligned([0; DMA_BLOCK_BYTES]);
        let dma = DmaBlkMemory::from_block(&mut block.0).unwrap();
        assert_eq!(dma.desc.len(), 128);
        assert_eq!(dma.avail.len(), 20);
        assert_eq!(dma.used.len(), 68);
        assert_eq!(dma.req.len(), 16 + 4096 + 1);
        dma.validate().unwrap();
        assert_eq!(
            DmaBlkMemory::from_block(&mut [0u8; 64]).unwrap_err(),
            VirtioBlkError::DmaTooSmall
        );
        let mut unaligned = AlignedBig([0; DMA_BLOCK_BYTES + 16]);
        let slice = &mut unaligned.0[8..8 + DMA_BLOCK_BYTES];
        assert_eq!(
            DmaBlkMemory::from_block(slice).unwrap_err(),
            VirtioBlkError::MisalignedDma
        );
    }

    #[test]
    fn descriptor_and_header_encoding() {
        let mut desc = [0u8; DESC_BYTES];
        desc_set(&mut desc, 2, 0x1234_5678_9abc_def0, 512, 3, 0).unwrap();
        assert_eq!(
            u64::from_le_bytes(desc[32..40].try_into().unwrap()),
            0x1234_5678_9abc_def0
        );
        assert_eq!(u32::from_le_bytes(desc[40..44].try_into().unwrap()), 512);
        assert_eq!(u16::from_le_bytes(desc[44..46].try_into().unwrap()), 3);
        assert_eq!(
            desc_set(&mut desc, 8, 0, 1, 0, 0),
            Err(BlockError::BadBuffer)
        );

        let mut req = [0u8; REQ_BYTES];
        put_u32(&mut req, 0, VIRTIO_BLK_T_OUT);
        put_u64(&mut req, 8, 0x1122_3344_5566_7788);
        assert_eq!(&req[..4], &[1, 0, 0, 0]);
        assert_eq!(
            &req[8..16],
            &[0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11]
        );
    }

    fn word(v: u32) -> [u8; 4] {
        v.to_be_bytes()
    }
    fn begin_fdt(block: &mut Vec<u8>, name: &str) {
        block.extend_from_slice(&word(1));
        block.extend_from_slice(name.as_bytes());
        block.push(0);
        while !block.len().is_multiple_of(4) {
            block.push(0);
        }
    }
    fn end_fdt(block: &mut Vec<u8>) {
        block.extend_from_slice(&word(2));
    }
    fn prop(block: &mut Vec<u8>, nameoff: u32, data: &[u8]) {
        block.extend_from_slice(&word(3));
        block.extend_from_slice(&word(data.len() as u32));
        block.extend_from_slice(&word(nameoff));
        block.extend_from_slice(data);
        while !block.len().is_multiple_of(4) {
            block.push(0);
        }
    }

    struct FakeBus {
        status: core::cell::Cell<u32>,
        writes: std::cell::RefCell<Vec<(usize, u32)>>,
        reset_completes: bool,
    }

    impl FakeBus {
        fn new(reset_completes: bool, status: u32) -> Self {
            Self {
                status: core::cell::Cell::new(status),
                writes: std::cell::RefCell::new(Vec::new()),
                reset_completes,
            }
        }
    }

    impl VirtioMmio for FakeBus {
        fn read32(&self, off: usize) -> u32 {
            if off == REG_STATUS {
                self.status.get()
            } else {
                0
            }
        }

        fn write32(&self, off: usize, value: u32) {
            self.writes.borrow_mut().push((off, value));
            if off == REG_STATUS && value == 0 && self.reset_completes {
                self.status.set(0);
            }
        }
    }

    fn fake_clock_ns() -> u64 {
        static NOW: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
        NOW.fetch_add(250_000_000, Ordering::Relaxed)
    }

    fn test_block<'a>(block: &'a mut Aligned, bus: FakeBus) -> VirtioBlk<'a, FakeBus> {
        let dma = DmaBlkMemory::from_block(&mut block.0).unwrap();
        VirtioBlk {
            mmio: bus,
            dma,
            capacity: 16,
            read_only: false,
            flush_supported: false,
            last_used: 0,
            avail_idx: 0,
            failed: false,
            quiescent: true,
            now_ns: fake_clock_ns,
        }
    }

    fn deadline_clock_ns() -> u64 {
        static NOW: core::sync::atomic::AtomicU64 =
            core::sync::atomic::AtomicU64::new(0);
        NOW.fetch_add(1_000_000_000, Ordering::Relaxed)
    }

    #[test]
    fn poll_deadlines_use_the_monotonic_clock() {
        let mut block = Aligned([0; DMA_BLOCK_BYTES]);
        let dma = DmaBlkMemory::from_block(&mut block.0).unwrap();
        let mut blk = VirtioBlk {
            mmio: FakeBus::new(true, 0x0f),
            dma,
            capacity: 16,
            read_only: false,
            flush_supported: false,
            last_used: 0,
            avail_idx: 0,
            failed: false,
            quiescent: true,
            now_ns: deadline_clock_ns,
        };
        let mut data = [0u8; 512];
        assert_eq!(blk.read_blocks(0, &mut data), Err(BlockError::Timeout));
        // The monotonic clock advanced far enough to cross the 5 s poll
        // deadline, rather than stopping at an arbitrary iteration count.
        let elapsed = deadline_clock_ns();
        assert!(elapsed >= POLL_TIMEOUT_NS);
        assert!(blk.is_quiescent());
    }

    #[test]
    fn timeout_resets_device_before_dma_block_is_freed() {
        let mut block = Aligned([0; DMA_BLOCK_BYTES]);
        // A live odd status value shows the reset write cleared it to 0.
        let mut blk = test_block(&mut block, FakeBus::new(true, 0x0f));
        let mut data = [0u8; 512];
        assert_eq!(blk.read_blocks(0, &mut data), Err(BlockError::Timeout));
        assert!(blk.failed, "timed-out driver must be marked dead");
        assert!(blk.is_quiescent(), "confirmed reset proves DMA stopped");
        assert!(
            blk.mmio
                .writes
                .borrow()
                .iter()
                .any(|&(off, value)| off == REG_STATUS && value == 0),
            "timeout must write status = 0"
        );
        assert_eq!(blk.mmio.status.get(), 0, "status must read back 0");
        assert_eq!(
            blk.read_blocks(0, &mut data),
            Err(BlockError::NotReady),
            "dead driver refuses further requests"
        );
        assert_eq!(blk.flush(), Err(BlockError::Unsupported));
    }

    #[test]
    fn timeout_without_confirmed_reset_reports_not_quiescent() {
        let mut block = Aligned([0; DMA_BLOCK_BYTES]);
        let mut blk = test_block(&mut block, FakeBus::new(false, 0x0f));
        let mut data = [0u8; 512];
        assert_eq!(blk.read_blocks(0, &mut data), Err(BlockError::Timeout));
        assert!(blk.failed);
        assert!(
            !blk.is_quiescent(),
            "unconfirmed reset must report the DMA block unsafe to free"
        );
        assert_eq!(
            blk.read_blocks(0, &mut data),
            Err(BlockError::NotReady)
        );
    }

    #[test]
    fn dtb_scan_finds_virtio_windows_and_stops_safely() {
        let strings = b"compatible\0reg\0#address-cells\0#size-cells\0";
        let compatible = 0u32;
        let reg = 11u32;
        let addr_cells = 15u32;
        let size_cells = 30u32;
        let mut block = Vec::new();
        begin_fdt(&mut block, "");
        prop(&mut block, addr_cells, &word(2));
        prop(&mut block, size_cells, &word(2));
        begin_fdt(&mut block, "uart@9000000");
        prop(&mut block, compatible, b"arm,pl011\0");
        prop(
            &mut block,
            reg,
            &[word(0), word(0x0900_0000), word(0), word(0x1000)].concat(),
        );
        end_fdt(&mut block);
        begin_fdt(&mut block, "virtio_mmio@a000000");
        prop(&mut block, compatible, b"virtio,mmio\0");
        prop(
            &mut block,
            reg,
            &[word(0), word(0x0a00_0000), word(0), word(0x200)].concat(),
        );
        end_fdt(&mut block);
        begin_fdt(&mut block, "virtio_mmio@a000200");
        prop(&mut block, compatible, b"virtio,mmio\0");
        prop(
            &mut block,
            reg,
            &[word(0), word(0x0a00_0200), word(0), word(0x200)].concat(),
        );
        end_fdt(&mut block);
        end_fdt(&mut block);
        block.extend_from_slice(&word(9));

        let struct_size = block.len() as u32;
        let mut dtb = Vec::new();
        dtb.extend_from_slice(&word(0xd00d_feed));
        dtb.extend_from_slice(&word(0));
        dtb.extend_from_slice(&word(40));
        dtb.extend_from_slice(&word(40 + struct_size));
        dtb.extend_from_slice(&word(0));
        dtb.extend_from_slice(&word(17));
        dtb.extend_from_slice(&word(16));
        dtb.extend_from_slice(&word(0));
        dtb.extend_from_slice(&word(0));
        dtb.extend_from_slice(&word(0));
        dtb.resize(40, 0);
        let total = 40 + struct_size as usize + strings.len();
        dtb[4..8].copy_from_slice(&word(total as u32));
        dtb[32..36].copy_from_slice(&word(strings.len() as u32));
        dtb[36..40].copy_from_slice(&word(struct_size));
        dtb.extend_from_slice(&block);
        dtb.extend_from_slice(strings);

        let mut out = [0u64; 8];
        assert_eq!(find_virtio_mmio(&dtb, &mut out), 2);
        assert_eq!(out[..2], [0x0a00_0000, 0x0a00_0200]);
        assert_eq!(find_virtio_mmio(&[], &mut out), 0);
        assert_eq!(find_virtio_mmio(&[0; 3], &mut out), 0);
        assert_eq!(find_virtio_mmio(&dtb[..20], &mut out), 0);
        let partial = find_virtio_mmio(&dtb[..dtb.len() - 5], &mut out);
        assert!(partial <= 2);
    }
}
