//! Console output for alioth. There is no accessible UART on this phone, so
//! stage 1 writes facts to the framebuffer/ramoops directly and stage 2
//! routes text to the on-screen console in [`crate::screen`].
//!
//! Before `screen::init` runs (stage 1) writes are a no-op, so nothing here
//! touches MMIO or the framebuffer unexpectedly.

use core::fmt;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::ramoops::RamoopsLog;

static RAMOOPS_LOCK: AtomicBool = AtomicBool::new(false);
static RAMOOPS_ON: AtomicBool = AtomicBool::new(false);
static mut RAMOOPS_SINK: Option<RamoopsLog> = None;

/// Mirrors the stage-2 console into the ramoops console zone (opt-in,
/// `bmllm.ramoops=1`). Each write is cleaned to PoC by `RamoopsLog`, so the
/// text survives a warm reset for Android's pstore. Call once, after the
/// MMU maps the ramoops region Normal-WB.
pub fn enable_ramoops(log: RamoopsLog) {
    if RAMOOPS_LOCK
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    // SAFETY: RAMOOPS_LOCK is held exclusively; no other reference exists.
    unsafe {
        *core::ptr::addr_of_mut!(RAMOOPS_SINK) = Some(log);
    }
    RAMOOPS_LOCK.store(false, Ordering::Release);
    RAMOOPS_ON.store(true, Ordering::Release);
}

fn ramoops_write(s: &str) {
    if !RAMOOPS_ON.load(Ordering::Acquire)
        || RAMOOPS_LOCK
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
    {
        return;
    }
    // SAFETY: RAMOOPS_LOCK is held exclusively (try-lock; a nested writer,
    // e.g. from an interrupt, skips instead of deadlocking).
    unsafe {
        if let Some(log) = (*core::ptr::addr_of_mut!(RAMOOPS_SINK)).as_mut() {
            log.write_str(s);
        }
    }
    RAMOOPS_LOCK.store(false, Ordering::Release);
}

/// Writes `s` to the alioth text console (screen in stage 2) and, when the
/// opt-in USB CDC-ACM console is active (`bmllm.usb=acm`), mirrors it into
/// the non-blocking USB TX ring. No-op until the stage-2 screen console is
/// initialised, so stage 1 never touches MMIO or USB.
pub fn write_str(s: &str) {
    crate::screen::write_str(s);
    ramoops_write(s);
    crate::usb::write_str(s);
}

/// Formatted print entry used by the kernel `print!`/`println!` macros.
pub fn print(args: fmt::Arguments<'_>) {
    let mut sink = Sink;
    let _ = fmt::Write::write_fmt(&mut sink, args);
}

/// Formatted print to USB and ramoops, handed to the host before this returns
/// (at most 0.1 s): for a trace that must survive a hang of the phone.
#[cfg(feature = "gpu-start")]
pub fn trace(args: fmt::Arguments<'_>) {
    struct Trace;
    impl fmt::Write for Trace {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            ramoops_write(s);
            crate::usb::write_str(s);
            Ok(())
        }
    }
    let _ = fmt::Write::write_fmt(&mut Trace, args);
    crate::usb::flush(1_920_000);
}

struct BoundedSink<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl fmt::Write for BoundedSink<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let take = (self.buf.len() - self.len).min(bytes.len());
        self.buf[self.len..self.len + take].copy_from_slice(&bytes[..take]);
        self.len += take;
        Ok(())
    }
}

/// Non-blocking formatted print for interrupt/fatal safety paths. Formats into
/// a small stack buffer and uses each console sink's try-lock path; if a sink
/// is busy the message is dropped for that sink rather than spinning on a lock
/// that the interrupted context may hold. Long output is truncated.
pub fn try_print(args: fmt::Arguments<'_>) {
    let mut buf = [0u8; 160];
    let mut sink = BoundedSink {
        buf: &mut buf,
        len: 0,
    };
    let _ = fmt::Write::write_fmt(&mut sink, args);
    let len = sink.len;
    let Ok(s) = core::str::from_utf8(&buf[..len]) else {
        return;
    };
    crate::screen::try_write_str(s);
    ramoops_write(s);
    crate::usb::try_write_str(s);
}

struct Sink;

impl fmt::Write for Sink {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        write_str(s);
        Ok(())
    }
}
