//! VIRTIO-MMIO (version 2, "modern") input driver for QEMU `virt`.
//!
//! QEMU's `virt` machine exposes 32 virtio-mmio transports at
//! `0x0a00_0000 + 0x200 * slot` (slot 0..31). The caller discovers the slots
//! from the device tree (`fdt::find_virtio_mmio`) and passes the base address
//! plus DMA memory to [`VirtioInput::new`].
//!
//! The driver negotiates `VIRTIO_F_VERSION_1`, sets up event queue 0 with
//! caller-provided, physically contiguous (identity-mapped) DMA memory, and
//! polls used-ring entries. It never busy-waits without a bound. A virtio
//! input device that is a keyboard (`-device virtio-keyboard-device`) and one
//! that is an absolute tablet (`-device virtio-tablet-device`) can be driven
//! by two `VirtioInput` instances; the decoder handles EV_KEY, EV_ABS and
//! EV_SYN for either.
//!
//! The tablet reports `ABS_X`/`ABS_Y` and `ABS_MT_POSITION_X/Y` in
//! 0..=32767; the shared `touch_transform::TouchTransform` (re-exported as
//! [`TabletTransform`]) maps those to framebuffer pixels with optional
//! swap/invert and the four display rotations. Events are returned
//! as `platform_api::InputEvent` with `TouchPhase::Down/Move/Up`, or as
//! `platform_api::Key` for keyboard/volume/power key codes.
//!
//! References (read as documentation, no GPL code copied):
//! The modern (v2) queue registers used here are QueueDescLow/High
//! `0x080`/`0x084`, QueueDriverLow/High `0x090`/`0x094` and
//! QueueDeviceLow/High `0x0a0`/`0x0a4` (VIRTIO 1.x §4.2.2). QEMU 11 needs
//! `-global virtio-mmio.force-legacy=false` to expose v2 transports.
//!
//! * Virtual I/O Device (VIRTIO) Version 1.2, sections 4.2 (virtio-mmio) and
//!   5.8 (input device).
//! * QEMU v9.2.0 `hw/virtio/virtio-mmio.c` and `hw/input/virtio-input*.c`.

use core::sync::atomic::{fence, Ordering};

use platform_api::{InputEvent, Key, TouchPhase};

/// Queue size cap; 64 event buffers of 8 bytes are plenty for a polled UI.
pub const MAX_QUEUE_SIZE: u16 = 64;
/// Bound for every status/handshake poll (no unbounded busy-wait).
const POLL_LIMIT: u32 = 1_000_000;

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

const VIRTIO_MMIO_MAGIC: u32 = 0x7472_6976; // "virt"
const VIRTIO_MMIO_VERSION_MODERN: u32 = 2;
const VIRTIO_DEVICE_ID_INPUT: u32 = 18;
const VIRTIO_STATUS_ACKNOWLEDGE: u32 = 1;
const VIRTIO_STATUS_DRIVER: u32 = 2;
const VIRTIO_STATUS_FEATURES_OK: u32 = 8;
const VIRTIO_STATUS_DRIVER_OK: u32 = 4;
const VIRTIO_STATUS_FAILED: u32 = 128;
const VIRTQ_DESC_F_WRITE: u16 = 2;

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const SYN_REPORT: u16 = 0;
const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const ABS_MT_POSITION_X: u16 = 0x35;
const ABS_MT_POSITION_Y: u16 = 0x36;
const BTN_TOUCH: u16 = 0x14a;

const KEY_ESC: u16 = 1;
const KEY_BACKSPACE: u16 = 14;
const KEY_TAB: u16 = 15;
const KEY_ENTER: u16 = 28;
const KEY_LEFTSHIFT: u16 = 42;
const KEY_RIGHTSHIFT: u16 = 54;
const KEY_CAPSLOCK: u16 = 58;
const KEY_DELETE: u16 = 111;
const KEY_HOME: u16 = 102;
const KEY_END: u16 = 107;
const KEY_UP: u16 = 103;
const KEY_DOWN: u16 = 108;
const KEY_PAGEUP: u16 = 104;
const KEY_PAGEDOWN: u16 = 109;
const KEY_LEFT: u16 = 105;
const KEY_RIGHT: u16 = 106;
const KEY_VOLUMEDOWN: u16 = 114;
const KEY_VOLUMEUP: u16 = 115;
const KEY_POWER: u16 = 116;

/// Virtio input event (8 bytes on the wire, little-endian).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VirtioEvent {
    pub type_: u16,
    pub code: u16,
    pub value: u32,
}

/// Errors returned while probing/setting up a virtio-mmio input device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VirtioError {
    BadMagic(u32),
    BadVersion(u32),
    NotInput(u32),
    NoVersion1,
    FeatureNegotiationFailed,
    NoQueue,
    DmaTooSmall,
    MisalignedDma,
    Timeout,
}

/// Caller-provided DMA memory for one virtqueue.
///
/// All four regions must be physically contiguous, identity-mapped
/// (`VA == PA`), and exclusively borrowed for the lifetime of the driver.
/// Required alignments: descriptors 16, available ring 2, used ring 4, event
/// buffers 8 bytes (the driver reads each 8-byte event as one volatile u64).
///
/// # DMA cache contract (H-S5)
///
/// * **QEMU `virt`** emulates coherent DMA, so ordinary Normal-WB memory is
///   sufficient and the driver's `SeqCst` fences order CPU/device visibility.
/// * **Real non-coherent DMA hardware**: the caller must map all four regions
///   as **Normal Non-Cacheable (Normal-NC)** for the device, or otherwise keep
///   CPU and device views coherent (clean descriptors/avail ring before
///   notify; invalidate used ring/event buffers after observing a new used
///   index). This driver performs **no** D-cache clean/invalidate operations
///   and exposes no cache hook; Normal-NC mapping is required on such
///   platforms. Using Normal-WB without maintenance on a non-coherent master
///   is unsupported.
#[derive(Debug)]
pub struct DmaMemory<'a> {
    pub desc: &'a mut [u8],
    pub avail: &'a mut [u8],
    pub used: &'a mut [u8],
    pub events: &'a mut [u8],
}

impl DmaMemory<'_> {
    /// Required byte lengths `(desc, avail, used, events)` for `qsize`.
    pub const fn required(qsize: u16) -> (usize, usize, usize, usize) {
        let n = qsize as usize;
        (16 * n, 4 + 2 * n, 4 + 8 * n, 8 * n)
    }
}

struct Mmio {
    base: usize,
}

impl Mmio {
    unsafe fn read32(&self, off: usize) -> u32 {
        // SAFETY: `base` is a live identity-mapped virtio-mmio window and
        // `off` is one of the 4-byte-aligned register offsets defined above.
        unsafe { ((self.base + off) as *const u32).read_volatile() }
    }

    unsafe fn write32(&self, off: usize, value: u32) {
        // SAFETY: `base` is a live identity-mapped virtio-mmio window and
        // `off` is one of the 4-byte-aligned register offsets defined above.
        unsafe { ((self.base + off) as *mut u32).write_volatile(value) }
    }

    unsafe fn write64(&self, off: usize, value: u64) {
        // SAFETY: two adjacent 32-bit registers at a 4-byte-aligned offset.
        unsafe {
            self.write32(off, value as u32);
            self.write32(off + 4, (value >> 32) as u32);
        }
    }
}

struct Queue {
    qsize: u16,
    desc: *mut u8,
    avail: *mut u8,
    used: *mut u8,
    events: *mut u8,
    last_used: u16,
    next_avail: u16,
}

fn put_u16(buf: &mut [u8], off: usize, v: u16) {
    let b = v.to_le_bytes();
    if let Some(dst) = buf.get_mut(off..off + 2) {
        dst.copy_from_slice(&b);
    }
}

fn put_u32(buf: &mut [u8], off: usize, v: u32) {
    let b = v.to_le_bytes();
    if let Some(dst) = buf.get_mut(off..off + 4) {
        dst.copy_from_slice(&b);
    }
}

fn put_u64(buf: &mut [u8], off: usize, v: u64) {
    let b = v.to_le_bytes();
    if let Some(dst) = buf.get_mut(off..off + 8) {
        dst.copy_from_slice(&b);
    }
}

/// A configured virtio-mmio input device with one event queue.
pub struct VirtioInput<'a> {
    mmio: Mmio,
    queue: Queue,
    decoder: EventDecoder,
    qsize: u16,
    _dma: DmaMemory<'a>,
}

impl core::fmt::Debug for VirtioInput<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("VirtioInput")
            .field("qsize", &self.qsize)
            .field("decoder", &self.decoder)
            .finish_non_exhaustive()
    }
}

impl<'a> VirtioInput<'a> {
    /// Probes a virtio-mmio transport and initialises an input device.
    ///
    /// # Safety
    ///
    /// `base` must be a live, identity-mapped virtio-mmio MMIO window of at
    /// least `0x100 + 0x100` bytes, and `dma` must satisfy [`DmaMemory`]'s
    /// contract for the whole lifetime of the returned driver, including its
    /// DMA cache contract (Normal-NC on non-coherent hardware; this driver
    /// does no cache maintenance). The driver writes the transport registers
    /// and the DMA rings; the caller must not access them concurrently.
    pub unsafe fn new(base: usize, dma: DmaMemory<'a>) -> Result<Self, VirtioError> {
        let mmio = Mmio { base };
        // SAFETY: the caller guarantees a live virtio-mmio window.
        let magic = unsafe { mmio.read32(REG_MAGIC) };
        if magic != VIRTIO_MMIO_MAGIC {
            return Err(VirtioError::BadMagic(magic));
        }
        // SAFETY: same window; register offsets are 4-byte aligned.
        let version = unsafe { mmio.read32(REG_VERSION) };
        if version != VIRTIO_MMIO_VERSION_MODERN {
            return Err(VirtioError::BadVersion(version));
        }
        // SAFETY: same window.
        let device_id = unsafe { mmio.read32(REG_DEVICE_ID) };
        if device_id != VIRTIO_DEVICE_ID_INPUT {
            return Err(VirtioError::NotInput(device_id));
        }
        if !base.is_multiple_of(4) {
            return Err(VirtioError::MisalignedDma);
        }

        // SAFETY: same window; queue 0 is the input event queue.
        let max = unsafe { mmio.read32(REG_QUEUE_NUM_MAX) };
        let mut qsize = 1u16;
        while qsize * 2 <= MAX_QUEUE_SIZE && (qsize * 2) as u32 <= max {
            qsize *= 2;
        }
        if max == 0 || qsize < 2 {
            return Err(VirtioError::NoQueue);
        }

        let (desc_len, avail_len, used_len, events_len) = DmaMemory::required(qsize);
        if dma.desc.len() < desc_len
            || dma.avail.len() < avail_len
            || dma.used.len() < used_len
            || dma.events.len() < events_len
        {
            return Err(VirtioError::DmaTooSmall);
        }
        if !(dma.desc.as_ptr() as usize).is_multiple_of(16)
            || !(dma.avail.as_ptr() as usize).is_multiple_of(2)
            || !(dma.used.as_ptr() as usize).is_multiple_of(4)
            || !(dma.events.as_ptr() as usize).is_multiple_of(8)
        {
            return Err(VirtioError::MisalignedDma);
        }

        let desc_ptr = dma.desc.as_mut_ptr();
        let avail_ptr = dma.avail.as_mut_ptr();
        let used_ptr = dma.used.as_mut_ptr();
        let events_ptr = dma.events.as_mut_ptr();
        dma.desc[..desc_len].fill(0);
        dma.avail[..avail_len].fill(0);
        dma.used[..used_len].fill(0);
        dma.events[..events_len].fill(0);

        for i in 0..qsize {
            let d = i as usize * 16;
            put_u64(dma.desc, d, events_ptr as u64 + i as u64 * 8);
            put_u32(dma.desc, d + 8, 8);
            put_u16(dma.desc, d + 12, VIRTQ_DESC_F_WRITE);
            put_u16(dma.desc, d + 14, 0);
            put_u16(dma.avail, 4 + i as usize * 2, i);
        }
        put_u16(dma.avail, 2, qsize);
        put_u16(dma.used, 2, 0);

        let mut dev = Self {
            mmio,
            queue: Queue {
                qsize,
                desc: desc_ptr,
                avail: avail_ptr,
                used: used_ptr,
                events: events_ptr,
                last_used: 0,
                next_avail: qsize,
            },
            decoder: EventDecoder::new(qemu_transform(1024, 768)),
            qsize,
            _dma: dma,
        };
        dev.negotiate()?;
        dev.setup_queue()?;
        // SAFETY: queue 0 was set up and the device is live.
        unsafe {
            dev.mmio.write32(REG_QUEUE_NOTIFY, 0);
        }
        fence(Ordering::SeqCst);
        Ok(dev)
    }

    /// Number of event buffers in the queue.
    pub fn queue_size(&self) -> u16 {
        self.qsize
    }

    /// Replaces the tablet coordinate transform (no effect on keyboards).
    pub fn set_transform(&mut self, transform: TabletTransform) {
        self.decoder.set_transform(transform);
    }

    /// Sets the slot number used for touch events (primary finger is 0).
    pub fn set_slot(&mut self, slot: u8) {
        self.decoder.slot = slot;
    }

    fn negotiate(&mut self) -> Result<(), VirtioError> {
        // SAFETY: the MMIO window is live for the lifetime of the driver.
        unsafe {
            self.mmio.write32(REG_STATUS, 0);
            self.mmio.write32(REG_STATUS, VIRTIO_STATUS_ACKNOWLEDGE);
            self.mmio
                .write32(REG_STATUS, VIRTIO_STATUS_ACKNOWLEDGE | VIRTIO_STATUS_DRIVER);
            self.mmio.write32(REG_DEVICE_FEATURES_SEL, 1);
            let high = self.mmio.read32(REG_DEVICE_FEATURES);
            if high & 1 == 0 {
                return Err(VirtioError::NoVersion1);
            }
            self.mmio.write32(REG_DRIVER_FEATURES_SEL, 1);
            self.mmio.write32(REG_DRIVER_FEATURES, 1);
            self.mmio.write32(REG_DRIVER_FEATURES_SEL, 0);
            self.mmio.write32(REG_DRIVER_FEATURES, 0);
            let status =
                VIRTIO_STATUS_ACKNOWLEDGE | VIRTIO_STATUS_DRIVER | VIRTIO_STATUS_FEATURES_OK;
            self.mmio.write32(REG_STATUS, status);
        }
        for _ in 0..POLL_LIMIT {
            // SAFETY: live MMIO window.
            let status = unsafe { self.mmio.read32(REG_STATUS) };
            if status & VIRTIO_STATUS_FEATURES_OK != 0 {
                return Ok(());
            }
            if status & VIRTIO_STATUS_FAILED != 0 {
                break;
            }
            core::hint::spin_loop();
        }
        Err(VirtioError::FeatureNegotiationFailed)
    }

    fn setup_queue(&mut self) -> Result<(), VirtioError> {
        let q = &self.queue;
        // SAFETY: live MMIO window; all ring addresses are identity-mapped
        // DMA memory supplied by the caller and kept alive by `_dma`.
        unsafe {
            self.mmio.write32(REG_QUEUE_SEL, 0);
            if self.mmio.read32(REG_QUEUE_NUM_MAX) == 0 {
                return Err(VirtioError::NoQueue);
            }
            self.mmio.write32(REG_QUEUE_NUM, q.qsize as u32);
            self.mmio.write64(REG_QUEUE_DESC_LOW, q.desc as u64);
            self.mmio.write64(REG_QUEUE_DRIVER_LOW, q.avail as u64);
            self.mmio.write64(REG_QUEUE_DEVICE_LOW, q.used as u64);
            self.mmio.write32(REG_QUEUE_READY, 1);
            self.mmio.write32(
                REG_STATUS,
                VIRTIO_STATUS_ACKNOWLEDGE
                    | VIRTIO_STATUS_DRIVER
                    | VIRTIO_STATUS_FEATURES_OK
                    | VIRTIO_STATUS_DRIVER_OK,
            );
        }
        Ok(())
    }

    /// Polls the used ring once and feeds decoded events to `sink`.
    ///
    /// Processes at most one queue's worth of buffers, returns the number of
    /// `InputEvent`s emitted. Never blocks.
    pub fn poll(&mut self, now_ns: u64, sink: &mut dyn FnMut(InputEvent)) -> usize {
        fence(Ordering::SeqCst);
        // SAFETY: `used` points to the used ring; index is at offset 2 and is
        // written by the device before it updates the index we are reading.
        let used_idx = unsafe { (self.queue.used.add(2) as *const u16).read_volatile() };
        let mut processed = 0u16;
        let mut emitted = 0usize;
        while self.queue.last_used != used_idx && processed < self.queue.qsize {
            let slot = (self.queue.last_used % self.queue.qsize) as usize;
            // SAFETY: used ring entry `slot` lies inside the caller-provided
            // used buffer (4 + 8*qsize bytes) and is 4-byte aligned.
            let (id, len) = unsafe {
                let entry = self.queue.used.add(4 + slot * 8);
                (
                    (entry as *const u32).read_volatile(),
                    (entry.add(4) as *const u32).read_volatile(),
                )
            };
            self.queue.last_used = self.queue.last_used.wrapping_add(1);
            processed += 1;
            if id >= self.queue.qsize as u32 || len < 8 {
                continue;
            }
            // SAFETY: buffer `id` is 8 bytes inside the caller-provided events
            // region and was handed to the device by the descriptor table.
            let raw =
                unsafe { (self.queue.events.add(id as usize * 8) as *const u64).read_volatile() };
            let ev = VirtioEvent {
                type_: (raw & 0xffff) as u16,
                code: ((raw >> 16) & 0xffff) as u16,
                value: (raw >> 32) as u32,
            };
            self.queue.push_avail(id as u16);
            emitted += self.decoder.feed(ev, now_ns, sink);
        }
        if processed > 0 {
            fence(Ordering::SeqCst);
            // SAFETY: live MMIO window; queue index 0 was configured.
            unsafe {
                self.mmio.write32(REG_INTERRUPT_ACK, u32::MAX);
                self.mmio.write32(REG_QUEUE_NOTIFY, 0);
            }
        }
        emitted
    }
}

impl Queue {
    fn push_avail(&mut self, id: u16) {
        let slot = (self.next_avail % self.qsize) as usize;
        // SAFETY: available ring entry `slot` is inside the caller-provided
        // avail buffer (4 + 2*qsize bytes), 2-byte aligned.
        unsafe {
            (self.avail.add(4 + slot * 2) as *mut u16).write_volatile(id);
        }
        self.next_avail = self.next_avail.wrapping_add(1);
        fence(Ordering::SeqCst);
        // SAFETY: the index field is at offset 2 of the same avail buffer.
        unsafe {
            (self.avail.add(2) as *mut u16).write_volatile(self.next_avail);
        }
    }
}

/// Shared controller-to-framebuffer transform (H-A4: single implementation in
/// `crates/touch-transform`, re-exported here for the driver API).
pub use touch_transform::TouchTransform as TabletTransform;

/// QEMU virtio-tablet calibration: 0..=32767 on both axes.
pub const fn qemu_transform(width: u32, height: u32) -> TabletTransform {
    TabletTransform::new(32768, 32768, width, height)
}

/// Alioth FocalTech panel calibration: controller reports 8640x19200.
pub const fn alioth_transform(width: u32, height: u32) -> TabletTransform {
    TabletTransform::new(8640, 19200, width, height)
}

/// Decodes virtio input events into `platform_api::InputEvent`s.
///
/// Touch: primary contact only, tracked as one virtual finger (the tablet's
/// single absolute pointer). Keyboard: EV_KEY code mapping with Shift and
/// Caps Lock for letters, US layout for the number row and punctuation.
#[derive(Debug)]
pub struct EventDecoder {
    transform: TabletTransform,
    /// Touch slot reported to `platform_api`.
    pub slot: u8,
    /// Raw (untransformed) controller coordinates from the latest EV_ABS
    /// events. Both axes are mapped together at SYN_REPORT (H-N5: mapping
    /// each axis independently breaks R90/R270 rotations).
    raw_x: u32,
    raw_y: u32,
    cur_x: u32,
    cur_y: u32,
    last_x: u32,
    last_y: u32,
    down: bool,
    pending_down: bool,
    pending_up: bool,
    left_shift: bool,
    right_shift: bool,
    caps_lock: bool,
}

impl EventDecoder {
    pub fn new(transform: TabletTransform) -> Self {
        Self {
            transform,
            slot: 0,
            raw_x: 0,
            raw_y: 0,
            cur_x: 0,
            cur_y: 0,
            last_x: 0,
            last_y: 0,
            down: false,
            pending_down: false,
            pending_up: false,
            left_shift: false,
            right_shift: false,
            caps_lock: false,
        }
    }

    pub fn set_transform(&mut self, transform: TabletTransform) {
        self.transform = transform;
    }

    fn shift(&self) -> bool {
        self.left_shift || self.right_shift
    }

    /// Feeds one raw event; returns how many `InputEvent`s were emitted.
    pub fn feed(&mut self, ev: VirtioEvent, t_ns: u64, sink: &mut dyn FnMut(InputEvent)) -> usize {
        match ev.type_ {
            EV_SYN => {
                if ev.code == SYN_REPORT {
                    return self.flush_touch(t_ns, sink);
                }
                0
            }
            EV_ABS => {
                match ev.code {
                    ABS_X | ABS_MT_POSITION_X => self.raw_x = ev.value,
                    ABS_Y | ABS_MT_POSITION_Y => self.raw_y = ev.value,
                    _ => {}
                }
                0
            }
            EV_KEY => {
                if ev.code == BTN_TOUCH {
                    if ev.value == 0 {
                        if self.down {
                            self.pending_up = true;
                            self.down = false;
                        }
                    } else {
                        if !self.down {
                            self.pending_down = true;
                            self.down = true;
                        }
                    }
                    return 0;
                }
                if ev.code == KEY_LEFTSHIFT {
                    self.left_shift = ev.value != 0;
                    return 0;
                }
                if ev.code == KEY_RIGHTSHIFT {
                    self.right_shift = ev.value != 0;
                    return 0;
                }
                if ev.code == KEY_CAPSLOCK {
                    if ev.value != 0 {
                        self.caps_lock = !self.caps_lock;
                    }
                    return 0;
                }
                if let Some(key) = map_keycode(ev.code, self.shift(), self.caps_lock) {
                    sink(InputEvent::Key {
                        key,
                        pressed: ev.value != 0,
                        t_ns,
                    });
                    return 1;
                }
                0
            }
            _ => 0,
        }
    }

    fn flush_touch(&mut self, t_ns: u64, sink: &mut dyn FnMut(InputEvent)) -> usize {
        let (mapped_x, mapped_y) = self.transform.map_u32(self.raw_x, self.raw_y);
        self.cur_x = mapped_x;
        self.cur_y = mapped_y;
        if self.pending_up {
            self.pending_up = false;
            sink(InputEvent::Touch {
                slot: self.slot,
                phase: TouchPhase::Up,
                x: self.last_x,
                y: self.last_y,
                t_ns,
            });
            return 1;
        }
        if self.down {
            if self.pending_down {
                self.pending_down = false;
                self.last_x = self.cur_x;
                self.last_y = self.cur_y;
                sink(InputEvent::Touch {
                    slot: self.slot,
                    phase: TouchPhase::Down,
                    x: self.cur_x,
                    y: self.cur_y,
                    t_ns,
                });
                return 1;
            }
            if self.cur_x != self.last_x || self.cur_y != self.last_y {
                self.last_x = self.cur_x;
                self.last_y = self.cur_y;
                sink(InputEvent::Touch {
                    slot: self.slot,
                    phase: TouchPhase::Move,
                    x: self.cur_x,
                    y: self.cur_y,
                    t_ns,
                });
                return 1;
            }
        }
        0
    }
}

struct KeyMap {
    code: u16,
    plain: char,
    shifted: char,
}

const LETTERS: [KeyMap; 26] = [
    KeyMap {
        code: 16,
        plain: 'q',
        shifted: 'Q',
    },
    KeyMap {
        code: 17,
        plain: 'w',
        shifted: 'W',
    },
    KeyMap {
        code: 18,
        plain: 'e',
        shifted: 'E',
    },
    KeyMap {
        code: 19,
        plain: 'r',
        shifted: 'R',
    },
    KeyMap {
        code: 20,
        plain: 't',
        shifted: 'T',
    },
    KeyMap {
        code: 21,
        plain: 'y',
        shifted: 'Y',
    },
    KeyMap {
        code: 22,
        plain: 'u',
        shifted: 'U',
    },
    KeyMap {
        code: 23,
        plain: 'i',
        shifted: 'I',
    },
    KeyMap {
        code: 24,
        plain: 'o',
        shifted: 'O',
    },
    KeyMap {
        code: 25,
        plain: 'p',
        shifted: 'P',
    },
    KeyMap {
        code: 30,
        plain: 'a',
        shifted: 'A',
    },
    KeyMap {
        code: 31,
        plain: 's',
        shifted: 'S',
    },
    KeyMap {
        code: 32,
        plain: 'd',
        shifted: 'D',
    },
    KeyMap {
        code: 33,
        plain: 'f',
        shifted: 'F',
    },
    KeyMap {
        code: 34,
        plain: 'g',
        shifted: 'G',
    },
    KeyMap {
        code: 35,
        plain: 'h',
        shifted: 'H',
    },
    KeyMap {
        code: 36,
        plain: 'j',
        shifted: 'J',
    },
    KeyMap {
        code: 37,
        plain: 'k',
        shifted: 'K',
    },
    KeyMap {
        code: 38,
        plain: 'l',
        shifted: 'L',
    },
    KeyMap {
        code: 44,
        plain: 'z',
        shifted: 'Z',
    },
    KeyMap {
        code: 45,
        plain: 'x',
        shifted: 'X',
    },
    KeyMap {
        code: 46,
        plain: 'c',
        shifted: 'C',
    },
    KeyMap {
        code: 47,
        plain: 'v',
        shifted: 'V',
    },
    KeyMap {
        code: 48,
        plain: 'b',
        shifted: 'B',
    },
    KeyMap {
        code: 49,
        plain: 'n',
        shifted: 'N',
    },
    KeyMap {
        code: 50,
        plain: 'm',
        shifted: 'M',
    },
];

const DIGITS: [KeyMap; 12] = [
    KeyMap {
        code: 2,
        plain: '1',
        shifted: '!',
    },
    KeyMap {
        code: 3,
        plain: '2',
        shifted: '@',
    },
    KeyMap {
        code: 4,
        plain: '3',
        shifted: '#',
    },
    KeyMap {
        code: 5,
        plain: '4',
        shifted: '$',
    },
    KeyMap {
        code: 6,
        plain: '5',
        shifted: '%',
    },
    KeyMap {
        code: 7,
        plain: '6',
        shifted: '^',
    },
    KeyMap {
        code: 8,
        plain: '7',
        shifted: '&',
    },
    KeyMap {
        code: 9,
        plain: '8',
        shifted: '*',
    },
    KeyMap {
        code: 10,
        plain: '9',
        shifted: '(',
    },
    KeyMap {
        code: 11,
        plain: '0',
        shifted: ')',
    },
    KeyMap {
        code: 12,
        plain: '-',
        shifted: '_',
    },
    KeyMap {
        code: 13,
        plain: '=',
        shifted: '+',
    },
];

const PUNCTUATION: [KeyMap; 10] = [
    KeyMap {
        code: 26,
        plain: '[',
        shifted: '{',
    },
    KeyMap {
        code: 27,
        plain: ']',
        shifted: '}',
    },
    KeyMap {
        code: 39,
        plain: ';',
        shifted: ':',
    },
    KeyMap {
        code: 40,
        plain: '\'',
        shifted: '"',
    },
    KeyMap {
        code: 41,
        plain: '`',
        shifted: '~',
    },
    KeyMap {
        code: 43,
        plain: '\\',
        shifted: '|',
    },
    KeyMap {
        code: 51,
        plain: ',',
        shifted: '<',
    },
    KeyMap {
        code: 52,
        plain: '.',
        shifted: '>',
    },
    KeyMap {
        code: 53,
        plain: '/',
        shifted: '?',
    },
    KeyMap {
        code: 57,
        plain: ' ',
        shifted: ' ',
    },
];

fn map_keycode(code: u16, shift: bool, caps: bool) -> Option<Key> {
    if let Some(map) = LETTERS.iter().find(|m| m.code == code) {
        let upper = shift ^ caps;
        return Some(Key::Char(if upper { map.shifted } else { map.plain }));
    }
    if let Some(map) = DIGITS.iter().find(|m| m.code == code) {
        return Some(Key::Char(if shift { map.shifted } else { map.plain }));
    }
    if let Some(map) = PUNCTUATION.iter().find(|m| m.code == code) {
        return Some(Key::Char(if shift { map.shifted } else { map.plain }));
    }
    Some(match code {
        KEY_ESC => Key::Escape,
        KEY_BACKSPACE => Key::Backspace,
        KEY_TAB => Key::Tab,
        KEY_ENTER => Key::Enter,
        KEY_DELETE => Key::Delete,
        KEY_HOME => Key::Home,
        KEY_END => Key::End,
        KEY_UP => Key::Up,
        KEY_DOWN => Key::Down,
        KEY_PAGEUP => Key::PageUp,
        KEY_PAGEDOWN => Key::PageDown,
        KEY_LEFT => Key::Left,
        KEY_RIGHT => Key::Right,
        KEY_VOLUMEDOWN => Key::VolumeDown,
        KEY_VOLUMEUP => Key::VolumeUp,
        KEY_POWER => Key::Power,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use platform_api::Rotation;

    fn ev(type_: u16, code: u16, value: u32) -> VirtioEvent {
        VirtioEvent { type_, code, value }
    }

    fn collect(
        dec: &mut EventDecoder,
        events: &[VirtioEvent],
        t_ns: u64,
    ) -> std::vec::Vec<InputEvent> {
        let mut out = std::vec::Vec::new();
        for &e in events {
            let mut sink = |ev: InputEvent| out.push(ev);
            let _ = dec.feed(e, t_ns, &mut sink);
        }
        out
    }

    #[test]
    fn virtio_mmio_v2_register_offsets_are_modern() {
        // VIRTIO 1.x §4.2 (virtio-mmio): modern QueueDesc/Driver/Device
        // address registers are at 0x080/0x090/0x0a0 (the legacy layout used
        // 0x080/0x088/0x090 for Desc/Align/PFN). H-N-follow-up regression.
        assert_eq!(REG_MAGIC, 0x000);
        assert_eq!(REG_VERSION, 0x004);
        assert_eq!(REG_DEVICE_ID, 0x008);
        assert_eq!(REG_DEVICE_FEATURES, 0x010);
        assert_eq!(REG_DEVICE_FEATURES_SEL, 0x014);
        assert_eq!(REG_DRIVER_FEATURES, 0x020);
        assert_eq!(REG_DRIVER_FEATURES_SEL, 0x024);
        assert_eq!(REG_QUEUE_SEL, 0x030);
        assert_eq!(REG_QUEUE_NUM_MAX, 0x034);
        assert_eq!(REG_QUEUE_NUM, 0x038);
        assert_eq!(REG_QUEUE_READY, 0x044);
        assert_eq!(REG_QUEUE_NOTIFY, 0x050);
        assert_eq!(REG_INTERRUPT_ACK, 0x064);
        assert_eq!(REG_STATUS, 0x070);
        assert_eq!(REG_QUEUE_DESC_LOW, 0x080);
        assert_eq!(REG_QUEUE_DRIVER_LOW, 0x090);
        assert_eq!(REG_QUEUE_DEVICE_LOW, 0x0a0);
    }

    #[test]
    fn tablet_down_move_up_sequence() {
        let mut dec = EventDecoder::new(qemu_transform(1024, 768));
        let out = collect(
            &mut dec,
            &[
                ev(EV_ABS, ABS_X, 0),
                ev(EV_ABS, ABS_Y, 0),
                ev(EV_KEY, BTN_TOUCH, 1),
                ev(EV_SYN, SYN_REPORT, 0),
                ev(EV_ABS, ABS_X, 32767),
                ev(EV_ABS, ABS_Y, 32767),
                ev(EV_SYN, SYN_REPORT, 0),
                ev(EV_KEY, BTN_TOUCH, 0),
                ev(EV_SYN, SYN_REPORT, 0),
            ],
            42,
        );
        assert_eq!(
            out,
            std::vec![
                InputEvent::Touch {
                    slot: 0,
                    phase: TouchPhase::Down,
                    x: 0,
                    y: 0,
                    t_ns: 42
                },
                InputEvent::Touch {
                    slot: 0,
                    phase: TouchPhase::Move,
                    x: 1023,
                    y: 767,
                    t_ns: 42
                },
                InputEvent::Touch {
                    slot: 0,
                    phase: TouchPhase::Up,
                    x: 1023,
                    y: 767,
                    t_ns: 42
                },
            ]
        );
    }

    #[test]
    fn duplicate_syn_and_missing_btn_touch_emit_nothing() {
        let mut dec = EventDecoder::new(qemu_transform(800, 600));
        let out = collect(
            &mut dec,
            &[
                ev(EV_ABS, ABS_X, 100),
                ev(EV_ABS, ABS_Y, 100),
                ev(EV_SYN, SYN_REPORT, 0),
                ev(EV_SYN, SYN_REPORT, 0),
            ],
            1,
        );
        assert!(out.is_empty());
    }

    #[test]
    fn mt_position_codes_are_accepted() {
        let mut dec = EventDecoder::new(qemu_transform(100, 100));
        let out = collect(
            &mut dec,
            &[
                ev(EV_KEY, BTN_TOUCH, 1),
                ev(EV_ABS, ABS_MT_POSITION_X, 16384),
                ev(EV_ABS, ABS_MT_POSITION_Y, 16384),
                ev(EV_SYN, SYN_REPORT, 0),
            ],
            7,
        );
        assert_eq!(
            out,
            std::vec![InputEvent::Touch {
                slot: 0,
                phase: TouchPhase::Down,
                x: 50,
                y: 50,
                t_ns: 7
            }]
        );
    }

    #[test]
    fn keyboard_letters_shift_and_caps() {
        let mut dec = EventDecoder::new(qemu_transform(100, 100));
        let out = collect(
            &mut dec,
            &[
                ev(EV_KEY, KEY_LEFTSHIFT, 1),
                ev(EV_KEY, 30, 1), // A
                ev(EV_KEY, 30, 0),
                ev(EV_KEY, KEY_LEFTSHIFT, 0),
                ev(EV_KEY, 30, 1),
            ],
            5,
        );
        assert_eq!(
            out,
            std::vec![
                InputEvent::Key {
                    key: Key::Char('A'),
                    pressed: true,
                    t_ns: 5
                },
                InputEvent::Key {
                    key: Key::Char('A'),
                    pressed: false,
                    t_ns: 5
                },
                InputEvent::Key {
                    key: Key::Char('a'),
                    pressed: true,
                    t_ns: 5
                },
            ]
        );

        // Caps Lock turns the next letter uppercase until toggled again.
        let out = collect(
            &mut dec,
            &[
                ev(EV_KEY, KEY_CAPSLOCK, 1),
                ev(EV_KEY, 46, 1), // C
                ev(EV_KEY, KEY_CAPSLOCK, 1),
                ev(EV_KEY, 46, 1),
            ],
            6,
        );
        assert_eq!(
            out,
            std::vec![
                InputEvent::Key {
                    key: Key::Char('C'),
                    pressed: true,
                    t_ns: 6
                },
                InputEvent::Key {
                    key: Key::Char('c'),
                    pressed: true,
                    t_ns: 6
                },
            ]
        );
    }

    #[test]
    fn shifted_number_row_and_punctuation() {
        let mut dec = EventDecoder::new(qemu_transform(100, 100));
        let out = collect(
            &mut dec,
            &[
                ev(EV_KEY, KEY_LEFTSHIFT, 1),
                ev(EV_KEY, 2, 1),  // 1 -> !
                ev(EV_KEY, 53, 1), // / -> ?
                ev(EV_KEY, 57, 1), // space
                ev(EV_KEY, KEY_LEFTSHIFT, 0),
                ev(EV_KEY, 16, 1), // q
            ],
            1,
        );
        assert_eq!(
            out,
            std::vec![
                InputEvent::Key {
                    key: Key::Char('!'),
                    pressed: true,
                    t_ns: 1
                },
                InputEvent::Key {
                    key: Key::Char('?'),
                    pressed: true,
                    t_ns: 1
                },
                InputEvent::Key {
                    key: Key::Char(' '),
                    pressed: true,
                    t_ns: 1
                },
                InputEvent::Key {
                    key: Key::Char('q'),
                    pressed: true,
                    t_ns: 1
                },
            ]
        );
    }

    #[test]
    fn editing_and_media_keycodes() {
        let mut dec = EventDecoder::new(qemu_transform(100, 100));
        let out = collect(
            &mut dec,
            &[
                ev(EV_KEY, KEY_ENTER, 1),
                ev(EV_KEY, KEY_BACKSPACE, 1),
                ev(EV_KEY, KEY_LEFT, 1),
                ev(EV_KEY, KEY_VOLUMEUP, 1),
                ev(EV_KEY, KEY_POWER, 1),
                ev(EV_KEY, 0xffff, 1),
            ],
            9,
        );
        assert_eq!(
            out,
            std::vec![
                InputEvent::Key {
                    key: Key::Enter,
                    pressed: true,
                    t_ns: 9
                },
                InputEvent::Key {
                    key: Key::Backspace,
                    pressed: true,
                    t_ns: 9
                },
                InputEvent::Key {
                    key: Key::Left,
                    pressed: true,
                    t_ns: 9
                },
                InputEvent::Key {
                    key: Key::VolumeUp,
                    pressed: true,
                    t_ns: 9
                },
                InputEvent::Key {
                    key: Key::Power,
                    pressed: true,
                    t_ns: 9
                },
            ]
        );
    }

    #[test]
    fn event_decoder_maps_both_axes_together_for_all_rotations() {
        // Controller 100x200; raw (50, 10). Display dimensions depend on the
        // rotation (R0/R180: 100x200, R90/R270: 200x100).
        let cases = [
            (Rotation::R0, 100, 200, (50u32, 10u32)),
            (Rotation::R90, 200, 100, (10, 49)),
            (Rotation::R180, 100, 200, (49, 189)),
            (Rotation::R270, 200, 100, (189, 50)),
        ];
        for (rotation, dw, dh, expected) in cases {
            let transform = TabletTransform::new(100, 200, dw, dh).with_rotation(rotation);
            // Sanity: the decoder must match the shared transform exactly.
            assert_eq!(transform.map(50, 10), expected, "{rotation:?}");
            let mut dec = EventDecoder::new(transform);
            let out = collect(
                &mut dec,
                &[
                    ev(EV_ABS, ABS_Y, 10),
                    ev(EV_ABS, ABS_X, 50),
                    ev(EV_SYN, SYN_REPORT, 0), // coordinates before touch
                    ev(EV_KEY, BTN_TOUCH, 1),
                    ev(EV_SYN, SYN_REPORT, 0),
                ],
                3,
            );
            assert_eq!(
                out,
                std::vec![InputEvent::Touch {
                    slot: 0,
                    phase: TouchPhase::Down,
                    x: expected.0,
                    y: expected.1,
                    t_ns: 3
                }],
                "{rotation:?}"
            );
            // Move in the same frame order must also map both raw axes.
            let mut dec = EventDecoder::new(transform);
            let out = collect(
                &mut dec,
                &[
                    ev(EV_KEY, BTN_TOUCH, 1),
                    ev(EV_ABS, ABS_X, 50),
                    ev(EV_ABS, ABS_Y, 10),
                    ev(EV_SYN, SYN_REPORT, 0),
                ],
                4,
            );
            assert_eq!(
                out,
                std::vec![InputEvent::Touch {
                    slot: 0,
                    phase: TouchPhase::Down,
                    x: expected.0,
                    y: expected.1,
                    t_ns: 4
                }],
                "{rotation:?} (BTN_TOUCH before ABS)"
            );
        }
    }

    #[test]
    fn tablet_transform_rotation_and_swap() {
        let t = TabletTransform::new(100, 200, 200, 100).with_rotation(Rotation::R90);
        assert_eq!(t.map(0, 0), (0, 99));
        assert_eq!(t.map(99, 199), (199, 0));
        let t = TabletTransform::new(200, 100, 100, 200).with_swap(true);
        assert_eq!(t.map(199, 99), (99, 199));
        let t = qemu_transform(1080, 2400);
        assert_eq!(t.map(32767, 32767), (1079, 2399));
        let t = TabletTransform::new(10, 10, 10, 10).with_invert(true, false);
        assert_eq!(t.map(0, 0), (9, 0));
    }
}
