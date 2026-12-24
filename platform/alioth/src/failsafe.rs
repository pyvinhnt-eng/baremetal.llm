//! Unattended-test failsafe for alioth stage 2: every way a run can end
//! brings the phone back to a state the host can drive (Android/adb), with
//! no button presses.
//!
//! Opt-in by bootargs (all default OFF):
//!
//! * `bmllm.failsafe=reset` — panic and unexpected exceptions print their
//!   report, wait [`FATAL_GRACE_SECONDS`] (screen/serial stay readable), then
//!   PSCI SYSTEM_RESET instead of halting.
//! * `bmllm.deadline=<seconds>` — if the run has not reached the final hold
//!   ([`mark_done`]) within this many seconds of stage-2 start, the timer
//!   tick prints `FAILSAFE deadline` and resets (catches infinite loops that
//!   keep interrupts running).
//! * `bmllm.wdt=on` — arms the APSS hardware watchdog (bark 11 s, bite 13 s,
//!   32.768 kHz sleep clock) and pets it from the 100 Hz timer tick, so a
//!   hang with interrupts masked (or a dead timer) is reset by hardware.
//!
//! Register offsets (`RST 0x04`, `EN 0x08`, `BARK 0x10`, `BITE 0x14`) and the
//! block address come from [`crate::watchdog`] / the alioth DT
//! (`qcom,wdt@17c10000`).
//!
//! Defaults stay OFF on purpose (audit F16-04): arming the APSS watchdog by
//! default requires unverified WDT register writes at boot, and a default
//! reset-on-fatal would turn diagnostic panics into reboot loops and hide the
//! report from an interactive session. Unattended runs must pass
//! `bmllm.failsafe=reset bmllm.wdt=on bmllm.deadline=<s` (see
//! `docs/deployment.md`). If PSCI SYSTEM_RESET unexpectedly returns and the
//! watchdog was not armed, `system_reset_now` parks in `wfe`; there is no
//! safer fallback register write to attempt without an approved hardware
//! experiment.

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use platform_qemu_virt::psci::Psci;

use crate::watchdog::APSS_WDT_BASE;

/// Seconds a fatal report stays up before the failsafe reset.
pub const FATAL_GRACE_SECONDS: u64 = 3;
const WDT_SLEEP_CLK_HZ: u32 = 32_768;
const WDT_BARK_SECONDS: u32 = 11;
const WDT_BITE_SECONDS: u32 = 13;
const WDT_RST: usize = 0x04;
const WDT_EN: usize = 0x08;
const WDT_BARK: usize = 0x10;
const WDT_BITE: usize = 0x14;

static RESET_ON_FATAL: AtomicBool = AtomicBool::new(false);
static WDT_ARMED: AtomicBool = AtomicBool::new(false);
static DONE: AtomicBool = AtomicBool::new(false);
static IN_RESET: AtomicBool = AtomicBool::new(false);
/// CNTVCT value after which the deadline fires; 0 = no deadline.
static DEADLINE: AtomicU64 = AtomicU64::new(0);
/// CNTVCT value at which a hung GPU ends the run; 0: none hung.
static HUNG_DEADLINE: AtomicU64 = AtomicU64::new(0);
/// A hung GPU this warm ends the run at once, as an unreadable one does.
const HUNG_STOP_MC: i32 = 65_000;
static PSCI_SET: AtomicBool = AtomicBool::new(false);
static mut PSCI: Option<Psci> = None;

fn has(bootargs: Option<&str>, token: &str) -> bool {
    bootargs.is_some_and(|a| a.split_whitespace().any(|t| t == token))
}

fn deadline_seconds(bootargs: Option<&str>) -> Option<u64> {
    bootargs?
        .split_whitespace()
        .find_map(|t| t.strip_prefix("bmllm.deadline="))
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&s| s > 0)
}

fn wdt_write(off: usize, value: u32) {
    // SAFETY: APSS_WDT_BASE + off (< 0x20) is the `qcom,msm-watchdog` block
    // from the alioth DT, inside the default Device-nGnRE map; aligned 32-bit
    // register write. Only reached when the boot asked for `bmllm.wdt=on`.
    unsafe { ((APSS_WDT_BASE as usize + off) as *mut u32).write_volatile(value) }
}

/// Reads the failsafe bootargs; call once after PSCI and the timer are up
/// (before interrupts can call [`on_tick`] with a deadline set).
pub fn configure(bootargs: Option<&str>, psci: Psci, counter_hz: u64) {
    // SAFETY: single-threaded boot; written once before PSCI_SET publishes it.
    unsafe {
        *core::ptr::addr_of_mut!(PSCI) = Some(psci);
    }
    PSCI_SET.store(true, Ordering::Release);

    let reset = has(bootargs, "bmllm.failsafe=reset");
    RESET_ON_FATAL.store(reset, Ordering::Release);

    let deadline = deadline_seconds(bootargs);
    if let Some(secs) = deadline {
        let now = crate::timer::counter_value();
        DEADLINE.store(
            now.saturating_add(secs.saturating_mul(counter_hz)),
            Ordering::Release,
        );
    }

    let wdt = has(bootargs, "bmllm.wdt=on");
    if wdt {
        wdt_write(WDT_EN, 0);
        wdt_write(WDT_RST, 1);
        wdt_write(WDT_BARK, WDT_BARK_SECONDS * WDT_SLEEP_CLK_HZ);
        wdt_write(WDT_BITE, WDT_BITE_SECONDS * WDT_SLEEP_CLK_HZ);
        wdt_write(WDT_EN, 1);
        wdt_write(WDT_RST, 1);
        WDT_ARMED.store(true, Ordering::Release);
    }
    crate::uart::print(format_args!(
        "BMLLM: failsafe reset_on_fatal={} deadline={}s wdt={}\n",
        reset,
        deadline.unwrap_or(0),
        if wdt {
            "armed (bite 13 s, pet 100 Hz)"
        } else {
            "off"
        }
    ));
}

/// The run reached its final hold: the deadline no longer applies (the
/// watchdog keeps being petted while the hold loop runs).
pub fn mark_done() {
    DONE.store(true, Ordering::Release);
}

/// A GPU hung and nothing but a reset stops it: reset in `seconds`, or at the
/// first tick that finds it too warm, whatever the boot arguments say.
pub fn reset_after_hang(seconds: u64) {
    let hz = crate::timer::read_frequency().max(1);
    let at = crate::timer::counter_value().saturating_add(seconds.saturating_mul(hz));
    HUNG_DEADLINE.store(at.max(1), Ordering::Release);
}

/// Called from the 100 Hz timer interrupt.
pub fn on_tick() {
    if WDT_ARMED.load(Ordering::Acquire) && !IN_RESET.load(Ordering::Acquire) {
        wdt_write(WDT_RST, 1);
    }
    let hung = HUNG_DEADLINE.load(Ordering::Acquire);
    if hung != 0
        && (crate::timer::counter_value() >= hung
            || crate::gpu::temperature().is_none_or(|t| t >= HUNG_STOP_MC))
        && !IN_RESET.swap(true, Ordering::AcqRel)
    {
        crate::uart::try_print(format_args!("BMLLM: FAILSAFE GPU hung; resetting\n"));
        system_reset_now();
    }
    let deadline = DEADLINE.load(Ordering::Acquire);
    if deadline != 0
        && !DONE.load(Ordering::Acquire)
        && crate::timer::counter_value() >= deadline
        && !IN_RESET.swap(true, Ordering::AcqRel)
    {
        crate::uart::try_print(format_args!(
            "BMLLM: FAILSAFE deadline passed before the run finished; resetting\n"
        ));
        system_reset_now();
    }
}

/// Fatal path (panic / unexpected exception). Returns only when the
/// failsafe is off, so the caller halts as before.
pub fn on_fatal() {
    if !RESET_ON_FATAL.load(Ordering::Acquire) || !PSCI_SET.load(Ordering::Acquire) {
        return;
    }
    if IN_RESET.swap(true, Ordering::AcqRel) {
        system_reset_now();
    }
    crate::uart::try_print(format_args!(
        "BMLLM: FAILSAFE fatal error; PSCI SYSTEM_RESET in {} s\n",
        FATAL_GRACE_SECONDS
    ));
    let hz = crate::timer::read_frequency().max(1);
    let start = crate::timer::counter_value();
    while crate::timer::counter_value().wrapping_sub(start) < FATAL_GRACE_SECONDS * hz {
        if WDT_ARMED.load(Ordering::Acquire) {
            wdt_write(WDT_RST, 1);
        }
        crate::usb::poll();
        core::hint::spin_loop();
    }
    system_reset_now();
}

/// PSCI SYSTEM_RESET; if it returns, park and let the watchdog (if armed)
/// bite.
pub fn system_reset_now() -> ! {
    IN_RESET.store(true, Ordering::Release);
    if PSCI_SET.load(Ordering::Acquire) {
        // SAFETY: PSCI was written once in `configure` before PSCI_SET was
        // published with Release; it is never written again.
        if let Some(psci) = unsafe { *core::ptr::addr_of!(PSCI) } {
            let _ = psci.system_reset();
        }
    }
    loop {
        // SAFETY: WFE only waits for an event.
        unsafe { core::arch::asm!("wfe", options(nomem, nostack)) };
    }
}
