//! KGSL ioctls. Struct layouts are our own Rust definitions of those in the
//! UAPI header `include/uapi/linux/msm_kgsl.h` (GPL-2.0 WITH
//! Linux-syscall-note), LineageOS `android_kernel_xiaomi_sm8250` commit
//! `71b13e62f057a649b77fe4062feb73ee72ad609c`. The phone's own kernel source
//! is unknown; a layout mismatch shows as a failing ioctl.
//!
//! The power constraint is from the copy of the same header in Mesa 26.3.3,
//! `src/freedreno/vulkan/msm_kgsl.h`: the property (line 336), the set ioctl
//! (883), the two structs and constraint types (1226-1236, 1254) and the level
//! "max" (1245). The header does not say which struct the property takes, so
//! that pairing is read from the names, and it does not say that the context
//! needs `KGSL_CONTEXT_PWR_CONSTRAINT`; without it the phone ignored the request.

use std::ffi::{c_int, c_void};
use std::fs::{File, OpenOptions};
use std::io;
use std::mem::size_of;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use adreno::registers::A650_CHIP_ID;
use adreno::DeviceAddr;

use crate::{gpu, heat};

macro_rules! uapi {
    ($($name:ident: $size:literal { $($field:ident: $ty:ty),+ $(,)? })+) => {$(
        #[repr(C)]
        #[derive(Clone, Copy, Default)]
        struct $name { $($field: $ty),+ }
        const _: () = assert!(size_of::<$name>() == $size);
    )+};
}

// Sizes are those of the LP64 layout on aarch64.
uapi! {
    DevInfo: 40 {
        device_id: u32, chip_id: u32, mmu_enabled: u32, gmem_gpubaseaddr: u64,
        gpu_id: u32, gmem_sizebytes: u64,
    }
    GetProperty: 24 { kind: u32, value: u64, sizebytes: u64 }
    DrawctxtCreate: 8 { flags: u32, drawctxt_id: u32 }
    GpuobjAlloc: 48 {
        size: u64, flags: u64, va_len: u64, mmapsize: u64, id: u32,
        metadata_len: u32, metadata: u64,
    }
    GpuobjInfo: 48 {
        gpuaddr: u64, flags: u64, size: u64, va_len: u64, va_addr: u64, id: u32,
    }
    CommandObject: 32 { offset: u64, gpuaddr: u64, size: u64, flags: u32, id: u32 }
    GpuCommand: 64 {
        flags: u64, cmdlist: u64, cmdsize: u32, numcmds: u32, objlist: u64,
        objsize: u32, numobjs: u32, synclist: u64, syncsize: u32, numsyncs: u32,
        context_id: u32, timestamp: u32,
    }
    WaitTimestamp: 12 { context_id: u32, timestamp: u32, timeout: u32 }
    GpuobjFree: 32 { flags: u64, private: u64, id: u32, kind: u32, len: u32 }
    Constraint: 24 { kind: u32, context_id: u32, data: u64, size: u64 }
    PwrLevel: 4 { level: u32 }
}

const WRITE: u32 = 1;
const READ_WRITE: u32 = 3;

/// `_IOC(dir, KGSL_IOC_TYPE, nr, size)` of the generic ioctl encoding.
const fn ioc(dir: u32, nr: u32, size: usize) -> u32 {
    (dir << 30) | ((size as u32) << 16) | (0x09 << 8) | nr
}

/// Cache mode and I/O coherency of an allocation (Mesa's copy of the header,
/// lines 147-158; how Mesa asks for them: `tu_knl_kgsl.cc` lines 310-318 and
/// 1997, MIT, commit fec8830e9c94b1d67f3d8469467d5529fb2978cd).
const KGSL_CACHEMODE_WRITEBACK: u64 = 3 << 26;
const KGSL_MEMFLAGS_IOCOHERENT: u64 = 1 << 31;
/// Buffers the CPU reads or writes on every call. Without the coherency bit a
/// write-back mapping would need sync ioctls, so both are asked for and
/// anything less than both is not used.
const CACHED: u64 = KGSL_CACHEMODE_WRITEBACK | KGSL_MEMFLAGS_IOCOHERENT;
/// `KGSL_MEMALIGN_SHIFT` (the same header, line 195).
const MEMALIGN_SHIFT: u32 = 16;

const KGSL_PROP_DEVICE_INFO: u32 = 1;
const KGSL_PROP_PWR_CONSTRAINT: u32 = 0x12;
const KGSL_CONSTRAINT_NONE: u32 = 0;
const KGSL_CONSTRAINT_PWRLEVEL: u32 = 1;
const KGSL_CONSTRAINT_PWR_MAX: u32 = 1;
const KGSL_CONTEXT_NO_GMEM_ALLOC: u32 = 0x2;
const KGSL_CONTEXT_PREAMBLE: u32 = 0x10;
const KGSL_CONTEXT_PWR_CONSTRAINT: u32 = 0x800;
const KGSL_CMDBATCH_SUBMIT_IB_LIST: u64 = 0x4;
const KGSL_CMDLIST_IB: u32 = 0x1;

const PROT_READ_WRITE: c_int = 0x1 | 0x2;
const MAP_SHARED: c_int = 0x1;

extern "C" {
    fn ioctl(fd: c_int, request: c_int, ...) -> c_int;
    fn mmap(
        addr: *mut c_void,
        len: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        offset: i64,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, len: usize) -> c_int;
}

/// Run one ioctl whose argument is `T`.
fn call<T>(dev: &File, dir: u32, nr: u32, arg: &mut T) -> Result<(), String> {
    let request = ioc(dir, nr, size_of::<T>()) as c_int;
    // SAFETY: `arg` is a live, exclusive `#[repr(C)]` value whose size is the
    // one encoded in `request`; pointers inside it outlive this call.
    let r = unsafe { ioctl(dev.as_raw_fd(), request, std::ptr::from_mut(arg)) };
    if r < 0 {
        Err(format!("ioctl {nr:#x}: {}", io::Error::last_os_error()))
    } else {
        Ok(())
    }
}

/// A GPU buffer mapped here. Unmapped and freed only by [`gpu::Device::free`],
/// which refuses while a submission may be running; else the process exit
/// releases it, also when one still is.
struct Bo {
    id: u32,
    addr: DeviceAddr,
    ptr: *mut u32,
    len: usize,
    /// The flags KGSL reports for the object.
    flags: u64,
}

impl Bo {
    /// `flags` 0 is write-combined; no cache maintenance ioctl is needed for
    /// that or for [`CACHED`].
    fn new(dev: &File, bytes: usize, flags: u64) -> Result<Bo, String> {
        let mut a = GpuobjAlloc {
            size: bytes.next_multiple_of(4096) as u64,
            flags,
            ..Default::default()
        };
        call(dev, READ_WRITE, 0x45, &mut a)?;
        let mut info = GpuobjInfo {
            id: a.id,
            ..Default::default()
        };
        call(dev, READ_WRITE, 0x47, &mut info)?;
        let len = a.mmapsize as usize;
        // SAFETY: a new shared mapping of the object the driver just made; the
        // kernel picks the address and the result is checked below.
        let p = unsafe {
            mmap(
                null_mut(),
                len,
                PROT_READ_WRITE,
                MAP_SHARED,
                dev.as_raw_fd(),
                i64::from(a.id) << 12,
            )
        };
        if p as isize == -1 {
            return Err(format!("mmap: {}", io::Error::last_os_error()));
        }
        Ok(Bo {
            id: a.id,
            addr: DeviceAddr(info.gpuaddr),
            ptr: p.cast::<u32>(),
            len: len / 4,
            flags: info.flags,
        })
    }

    /// The mapping. Only for use while no submission that touches it runs.
    fn words(&mut self) -> &mut [u32] {
        // SAFETY: `ptr` is a page-aligned mapping of `len` words that is never
        // unmapped, `&mut self` makes this the only reference, and callers
        // drop it before submitting.
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }

    /// Copy `len` words at `at` to `out`. Only after the submission that
    /// wrote them has completed.
    fn copy_out(&self, at: usize, len: usize, out: *mut u32) {
        assert!(at.checked_add(len).is_some_and(|end| end <= self.len));
        // SAFETY: the source is in bounds of the mapping (checked), `out` is
        // the start of a caller's `&mut` slice of `len` words and cannot
        // overlap a mapping only this type hands out. Nothing writes these
        // words during the copy: the caller has seen the submission complete
        // (`Device` refuses reads before that). The GPU flushed its caches
        // before the completion marker, and either the mapping is uncached or
        // the memory is I/O coherent, so the CPU sees the written words. The
        // compiler cannot have kept older values: the pointer came from
        // `mmap` and an opaque ioctl or an `Acquire` load lies in between.
        unsafe { std::ptr::copy_nonoverlapping(self.ptr.add(at), out, len) }
    }

    /// Word `i`, for polling while the GPU may write it.
    fn atomic(&self, i: usize) -> &AtomicU32 {
        assert!(i < self.len);
        // SAFETY: in bounds, aligned, never unmapped; all CPU access while a
        // submission runs is atomic.
        unsafe { AtomicU32::from_ptr(self.ptr.add(i)) }
    }
}

/// An open context on `/dev/kgsl-3d0`.
#[allow(missing_debug_implementations)]
pub struct Device {
    file: File,
    context: u32,
    chip_id: u32,
    buffers: Vec<Bo>,
    /// The `temp` files of the `gpuss` thermal zones, found once: the heat is
    /// read after every submission.
    zone_temps: Vec<PathBuf>,
    /// A submission was made and its completion has not been seen.
    in_flight: bool,
    /// Whether KGSL grants [`CACHED`], once asked.
    cached: Option<bool>,
    /// What to poll for in the next submission.
    watch: Option<gpu::Watch<usize>>,
    /// The KGSL timestamp and start of the submission to wait for.
    running: Option<(u32, Instant)>,
}

impl Device {
    /// Refuses any chip but the A650 the packages were compiled for.
    /// `max_clock`: the context may carry a power constraint.
    pub fn open(max_clock: bool) -> Result<Device, String> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/kgsl-3d0")
            .map_err(|e| format!("/dev/kgsl-3d0: {e}"))?;
        let mut info = DevInfo::default();
        let mut prop = GetProperty {
            kind: KGSL_PROP_DEVICE_INFO,
            value: std::ptr::from_mut(&mut info) as u64,
            sizebytes: size_of::<DevInfo>() as u64,
        };
        call(&file, READ_WRITE, 0x2, &mut prop)?;
        // SAFETY: the kernel wrote `info` through the address; re-read it so
        // the compiler does not assume it is still zero.
        let info = unsafe { std::ptr::read_volatile(&info) };
        if info.chip_id != A650_CHIP_ID {
            return Err(format!(
                "chip_id {:#010x}, expected {A650_CHIP_ID:#010x}",
                info.chip_id
            ));
        }
        let mut ctx = DrawctxtCreate {
            flags: KGSL_CONTEXT_NO_GMEM_ALLOC
                | KGSL_CONTEXT_PREAMBLE
                | if max_clock {
                    KGSL_CONTEXT_PWR_CONSTRAINT
                } else {
                    0
                },
            drawctxt_id: 0,
        };
        call(&file, READ_WRITE, 0x13, &mut ctx)?;
        Ok(Device {
            file,
            context: ctx.drawctxt_id,
            chip_id: info.chip_id,
            buffers: Vec::new(),
            zone_temps: gpuss_temps(),
            in_flight: false,
            cached: None,
            watch: None,
            running: None,
        })
    }
}

impl Device {
    /// Whether an allocation with [`CACHED`] keeps both bits. Asked once, with
    /// one page (never freed, like every buffer).
    fn cached_granted(&mut self) -> bool {
        if let Some(c) = self.cached {
            return c;
        }
        let granted = match Bo::new(&self.file, 4096, CACHED) {
            Ok(bo) => bo.flags & CACHED == CACHED,
            Err(_) => false,
        };
        self.cached = Some(granted);
        granted
    }

    fn keep(&mut self, words: usize, flags: u64) -> Result<usize, String> {
        let bytes = words.max(1).checked_mul(4).ok_or("buffer too large")?;
        let bo = Bo::new(&self.file, bytes, flags)?;
        self.buffers.push(bo);
        Ok(self.buffers.len() - 1)
    }
}

fn gpuss_temps() -> Vec<PathBuf> {
    let Ok(dir) = std::fs::read_dir("/sys/class/thermal") else {
        return Vec::new();
    };
    dir.flatten()
        .filter(|zone| {
            std::fs::read_to_string(zone.path().join("type")).is_ok_and(|t| t.starts_with("gpuss"))
        })
        .map(|zone| zone.path().join("temp"))
        .collect()
}

// SAFETY: the raw pointer in a `Bo` is a process-wide mapping, valid on any
// thread until `Device::free` (which needs `&mut Device` and leaves the `Bo`
// empty), and it is only written through `&mut Device`.
unsafe impl Send for Bo {}

impl gpu::Device for Device {
    type Buf = usize;

    fn chip_id(&self) -> u32 {
        self.chip_id
    }

    fn alloc(&mut self, words: usize) -> Result<usize, String> {
        self.keep(words, 0)
    }

    fn alloc_with(&mut self, words: usize, memory: gpu::Memory) -> Result<usize, String> {
        let cache = if memory.cached { CACHED } else { 0 };
        self.keep(
            words,
            cache | (u64::from(memory.align_log2) << MEMALIGN_SHIFT),
        )
    }

    fn free(&mut self, buf: usize) -> bool {
        if self.in_flight {
            return false;
        }
        let bo = &mut self.buffers[buf];
        if bo.len == 0 {
            return true;
        }
        // SAFETY: exactly the mapping made in `Bo::new`; `&mut self` means no
        // slice of it is borrowed, nothing is running, and the `Bo` is
        // emptied below so that no access to it can follow.
        if unsafe { munmap(bo.ptr.cast(), bo.len * 4) } != 0 {
            return false;
        }
        let mut arg = GpuobjFree {
            id: bo.id,
            ..Default::default()
        };
        bo.ptr = std::ptr::NonNull::dangling().as_ptr();
        bo.len = 0;
        // `_IOW`, from the same header. If it fails the object stays until
        // the process exits.
        call(&self.file, WRITE, 0x46, &mut arg).is_ok()
    }

    fn flags(&self, buf: usize) -> u64 {
        self.buffers[buf].flags
    }

    fn alloc_scratch(&mut self, words: usize) -> Result<usize, String> {
        let flags = if self.cached_granted() { CACHED } else { 0 };
        self.keep(words, flags)
    }

    fn scratch_memory(&mut self) -> &'static str {
        if self.cached_granted() {
            "cached, I/O coherent"
        } else {
            "write-combined (KGSL did not grant cached coherent memory)"
        }
    }

    fn watch(&mut self, watch: gpu::Watch<usize>) {
        self.watch = Some(watch);
    }

    fn addr(&self, buf: usize) -> DeviceAddr {
        self.buffers[buf].addr
    }

    fn words(&self, buf: usize) -> usize {
        self.buffers[buf].len
    }

    fn write(&mut self, buf: usize, at: usize, data: &[u32]) {
        assert!(!self.in_flight, "write while a submission may be running");
        self.buffers[buf].words()[at..at + data.len()].copy_from_slice(data);
    }

    fn read(&self, buf: usize, at: usize, data: &mut [u32]) {
        assert!(!self.in_flight, "read while a submission may be running");
        self.buffers[buf].copy_out(at, data.len(), data.as_mut_ptr());
    }

    fn read_f32(&mut self, buf: usize, at: usize, data: &mut [f32]) {
        assert!(!self.in_flight, "read while a submission may be running");
        // Any bit pattern is an `f32`, with the size and alignment of `u32`.
        self.buffers[buf].copy_out(at, data.len(), data.as_mut_ptr().cast());
    }

    /// After a failure nothing more is submitted and nothing is retried.
    fn begin(&mut self, ib: usize, dwords: usize) -> Result<(), String> {
        if self.in_flight {
            return Err("an earlier submission has not completed".into());
        }
        let ib = &self.buffers[ib];
        assert!(dwords <= ib.len);
        let obj = CommandObject {
            gpuaddr: ib.addr.get(),
            size: dwords as u64 * 4,
            flags: KGSL_CMDLIST_IB,
            id: ib.id,
            offset: 0,
        };
        let mut cmd = GpuCommand {
            flags: KGSL_CMDBATCH_SUBMIT_IB_LIST,
            cmdlist: std::ptr::from_ref(&obj) as u64,
            cmdsize: size_of::<CommandObject>() as u32,
            numcmds: 1,
            context_id: self.context,
            ..Default::default()
        };
        std::sync::atomic::fence(Ordering::SeqCst);
        // Set first: a failing submit ioctl leaves the outcome unknown.
        self.in_flight = true;
        let start = Instant::now();
        call(&self.file, READ_WRITE, 0x4a, &mut cmd)?;
        self.running = Some((cmd.timestamp, start));
        Ok(())
    }

    /// Waits at most a second from this call.
    fn end(&mut self) -> Result<Duration, String> {
        let (timestamp, start) = self.running.take().ok_or("nothing was submitted")?;
        let waiting = Instant::now();
        // Poll the marker for a short time, then sleep in the wait ioctl; the
        // two together wait at most a second.
        let mut seen = false;
        let mut spun = Duration::ZERO;
        if let Some(w) = self.watch.take() {
            let word = self.buffers[w.buf].atomic(w.at);
            // Whatever was asked, a hung GPU is given up after a second.
            let spin = w.spin.min(Duration::from_secs(1));
            while !seen && spun < spin {
                seen = word.load(Ordering::Acquire) == w.value;
                std::hint::spin_loop();
                spun = waiting.elapsed();
            }
        }
        if !seen {
            let mut wait = WaitTimestamp {
                context_id: self.context,
                timestamp,
                timeout: 1000u32.saturating_sub(spun.as_millis() as u32).max(1),
            };
            call(&self.file, WRITE, 0x7, &mut wait)
                .map_err(|e| format!("no completion, do not retry blindly: {e}"))?;
        }
        let time = start.elapsed();
        std::sync::atomic::fence(Ordering::SeqCst);
        self.in_flight = false;
        Ok(time)
    }

    fn zones(&mut self) -> Vec<Option<i64>> {
        self.zone_temps
            .iter()
            .map(|path| heat::parse(&std::fs::read_to_string(path).unwrap_or_default()))
            .collect()
    }

    /// A request about our context only, through `IOCTL_KGSL_SETPROPERTY`; no
    /// sysfs, governor or clock register is written.
    fn max_clock(&mut self, on: bool) -> Result<(), String> {
        let level = PwrLevel {
            level: KGSL_CONSTRAINT_PWR_MAX,
        };
        let constraint = Constraint {
            kind: if on {
                KGSL_CONSTRAINT_PWRLEVEL
            } else {
                KGSL_CONSTRAINT_NONE
            },
            context_id: self.context,
            data: std::ptr::from_ref(&level) as u64,
            size: size_of::<PwrLevel>() as u64,
        };
        let mut prop = GetProperty {
            kind: KGSL_PROP_PWR_CONSTRAINT,
            value: std::ptr::from_ref(&constraint) as u64,
            sizebytes: size_of::<Constraint>() as u64,
        };
        call(&self.file, WRITE, 0x32, &mut prop)
    }

    fn clock_hz(&self) -> Option<u64> {
        ["gpuclk", "devfreq/cur_freq"].iter().find_map(|f| {
            let path = format!("/sys/class/kgsl/kgsl-3d0/{f}");
            std::fs::read_to_string(path).ok()?.trim().parse().ok()
        })
    }
}
