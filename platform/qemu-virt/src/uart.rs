//! PL011 UART driver for the QEMU `virt` machine (and any arm,pl011).
//!
//! The UART is polled (TX FIFO full bit), not interrupt driven. A global
//! spinlock serialises writers because the panic/exception paths also print.

use core::fmt;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use platform_api::Console;

const UART_DR: usize = 0x00;
const UART_FR: usize = 0x18;
const UART_FR_TXFF: u32 = 1 << 5;
const DEFAULT_BASE: usize = 0x0900_0000;

static UART_BASE: AtomicUsize = AtomicUsize::new(DEFAULT_BASE);
static UART_LOCK: AtomicBool = AtomicBool::new(false);

/// Sets the MMIO base address discovered from the device tree.
pub fn set_base(base: usize) {
    UART_BASE.store(base, Ordering::Release);
}

pub fn base() -> usize {
    UART_BASE.load(Ordering::Acquire)
}

/// Enables the PL011 transmitter/receiver (CR.UARTEN | TXE | RXE).
pub fn enable() {
    let base = base();
    // SAFETY: `base` is the PL011 control register in Device-nGnRE memory.
    unsafe {
        (base as *mut u32)
            .add(0x30 / 4)
            .write_volatile((1 << 0) | (1 << 8) | (1 << 9));
    }
}

fn lock() {
    while UART_LOCK
        .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        core::hint::spin_loop();
    }
}

fn unlock() {
    UART_LOCK.store(false, Ordering::Release);
}

fn write_byte_locked(byte: u8, base: usize) {
    // SAFETY: `base` is the PL011 data register in Device-nGnRE memory mapped by
    // the kernel MMU or accessed before the MMU is enabled; the volatile MMIO
    // access is the documented way to write the TX FIFO. FR is read-only.
    unsafe {
        while (base as *const u32).add(UART_FR / 4).read_volatile() & UART_FR_TXFF != 0 {}
        (base as *mut u32)
            .add(UART_DR / 4)
            .write_volatile(u32::from(byte));
    }
}

/// Pops one received byte from the PL011 RX FIFO (non-blocking).
pub fn read_byte() -> Option<u8> {
    const UART_FR_RXFE: u32 = 1 << 4;
    let base = base();
    // SAFETY: FR and DR are PL011 registers in Device-nGnRE memory; reading
    // DR only when the RX FIFO is non-empty pops exactly one byte.
    unsafe {
        if ((base + UART_FR) as *const u32).read_volatile() & UART_FR_RXFE != 0 {
            return None;
        }
        Some(((base + UART_DR) as *const u32).read_volatile() as u8)
    }
}

/// Writes `s` to the PL011 without allocating.
pub fn write_str(s: &str) {
    lock();
    let base = base();
    for &b in s.as_bytes() {
        if b == b'\n' {
            write_byte_locked(b'\r', base);
        }
        write_byte_locked(b, base);
    }
    unlock();
}

/// Writes a formatted string to the PL011 (used for boot diagnostics).
pub fn print(args: fmt::Arguments<'_>) {
    let mut sink = Sink;
    let _ = fmt::Write::write_fmt(&mut sink, args);
}

struct Sink;

impl fmt::Write for Sink {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        write_str(s);
        Ok(())
    }
}

/// Zero-sized handle to the platform UART implementing `platform_api::Console`.
#[derive(Debug, Default, Clone, Copy)]
pub struct Pl011Uart;

impl Pl011Uart {
    pub const fn new() -> Self {
        Self
    }
}

impl Console for Pl011Uart {
    fn write_str(&mut self, s: &str) {
        write_str(s);
    }
}
