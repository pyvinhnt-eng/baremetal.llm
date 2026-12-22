//! Per-core stack overflow canaries.
//!
//! Stacks are 256 KiB slots in the linker's `.stacks` section (slot `i`
//! belongs to core `i`, growing down from the slot top). `.stacks` follows
//! `.bss`, so an overflow of core 0 silently corrupts `.bss` (the heap
//! allocator state lives there): Phase 15 hit exactly this with 64 KiB
//! slots ("memory allocation of 5 bytes failed" with 2 GiB free). A canary
//! word at the bottom of every slot turns that into a named report.

/// Bytes per core stack slot; must match `kernel/linker.ld` and the boot asm.
pub const SLOT: usize = 0x40000;
const SLOTS: usize = 8;
const CANARY: u64 = 0x5354_4b5f_4755_4152; // "STK_GUAR"

unsafe extern "C" {
    static __stacks_start: u8;
    static __stacks_end: u8;
}

fn slot_bottom(i: usize) -> *mut u64 {
    let base = core::ptr::addr_of!(__stacks_start) as usize;
    (base + i * SLOT) as *mut u64
}

/// Writes the canary at the bottom of every slot. Call once on core 0
/// before any secondary core starts and before deep call chains.
pub fn paint() {
    let size =
        core::ptr::addr_of!(__stacks_end) as usize - core::ptr::addr_of!(__stacks_start) as usize;
    assert_eq!(
        size,
        SLOT * SLOTS,
        "stack_guard::SLOT out of sync with linker.ld"
    );
    for i in 0..SLOTS {
        // SAFETY: `slot_bottom(i)` is the 8-byte-aligned first word of stack
        // slot `i` inside `.stacks` (size asserted above). Core `i`'s stack
        // only reaches it on overflow, and no secondary core runs yet.
        unsafe { slot_bottom(i).write_volatile(CANARY) };
    }
}

/// Prints a line for every slot whose canary was overwritten.
pub fn report() {
    for i in 0..SLOTS {
        // SAFETY: as in `paint`; a racy read of another core's slot bottom
        // only affects this diagnostic.
        let v = unsafe { slot_bottom(i).read_volatile() };
        if v != CANARY {
            crate::println!(
                "BMLLM: STACK OVERFLOW core {} (canary 0x{:016x}, slot {} KiB)",
                i,
                v,
                SLOT / 1024
            );
        }
    }
}
