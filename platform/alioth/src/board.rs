//! Xiaomi POCO F3 (`alioth`) board facts and bring-up scaffolding.
//!
//! Facts come from `docs/hardware/*` (the Phase 0 read-only audit):
//! * continuous-splash framebuffer `cont_splash_region` at `0x9c00_0000`,
//!   35 MiB (`0x0230_0000`), 1080x2400, stride 4320 bytes, DTS format
//!   `a8r8g8b8`. Byte/channel order is **unverified** on the panel: the
//!   build-time option `fb-xbgr8888` selects the R,G,B,X byte order; default
//!   is `PixelFormat::Xrgb8888` (platform-api's B,G,R,X little-endian meaning
//!   of a8r8g8b8).
//! * The framebuffer range is exposed as Normal Non-cacheable (`Normal-NC`)
//!   so the display engine never needs CPU cache maintenance to see pixels.
//! * ramoops/pstore region `0xB000_0000` (4 MiB) for the documented console
//!   log format in [`crate::ramoops`].
//! * APSS watchdog at `0x17c1_0000`; petting is compiled out unless `wdt-pet`
//!   is enabled (see [`crate::watchdog`]).
//! * No touchscreen driver yet (Agent C).
//!
//! Nothing here has been run on physical hardware; it is build-only scaffolding
//! for the alioth boot image.

use platform_api::{CpuFrequency, FramebufferInfo, PixelFormat, ThermalSensor};
use sm8250::epss::{EpssFreq, XO_HZ};
use sm8250::tsens::AliothCpuThermal;

use crate::ramoops::{RamoopsLog, RAMOOPS_BASE, RAMOOPS_CONSOLE_SIZE, RAMOOPS_SIZE};
use crate::watchdog::{ApassWatchdog, WatchdogState, APSS_WDT_BASE};

/// ABL continuous-splash framebuffer (`cont_splash_region@9c000000`).
pub const CONT_SPLASH_BASE: u64 = 0x9c00_0000;
pub const CONT_SPLASH_SIZE: u64 = 0x0230_0000;
pub const FB_WIDTH: u32 = 1080;
pub const FB_HEIGHT: u32 = 2400;
pub const FB_STRIDE_BYTES: u32 = 4320;

/// RAM banks from the live FDT (documented for later allocator/board work).
pub const RAM_BANK0_BASE: u64 = 0x8000_0000;
pub const RAM_BANK0_SIZE: u64 = 0x3bb0_0000;
pub const RAM_BANK1_BASE: u64 = 0xc000_0000;
pub const RAM_BANK1_SIZE: u64 = 0x1c00_0000;

/// GICv3 distributor/redistributor bases from the live FDT.
pub const GICD_BASE: u64 = 0x17a0_0000;
pub const GICR_BASE: u64 = 0x17a6_0000;
/// Architected timer frequency on alioth (19.2 MHz; use the virtual timer).
pub const TIMER_FREQ_HZ: u64 = 19_200_000;

/// Pixel format selected at build time (default Xrgb8888; feature
/// `fb-xbgr8888` for the R,G,B,X byte order).
pub const fn framebuffer_format() -> PixelFormat {
    if cfg!(feature = "fb-xbgr8888") {
        PixelFormat::Xbgr8888
    } else {
        PixelFormat::Xrgb8888
    }
}

pub const fn framebuffer_info() -> FramebufferInfo {
    FramebufferInfo {
        width: FB_WIDTH,
        height: FB_HEIGHT,
        stride_bytes: FB_STRIDE_BYTES,
        format: framebuffer_format(),
    }
}

/// Framebuffer physical range that the board MMU must map **Normal-NC**
/// (never write-back without explicit cleaning); also excluded from heap.
pub const fn framebuffer_nc_region() -> (u64, u64) {
    (CONT_SPLASH_BASE, CONT_SPLASH_SIZE)
}

/// Result of the build-only alioth board init. Framebuffer and ramoops are
/// identity-mapped by the board MMU; the watchdog handle only reads state.
pub struct AliothBoard {
    pub framebuffer: FramebufferInfo,
    pub framebuffer_base: u64,
    pub framebuffer_size: u64,
    pub ramoops: RamoopsLog,
    pub watchdog: ApassWatchdog,
    pub watchdog_state: WatchdogState,
    /// Read-only TSENS CPU thermal sensor (None if TSENS is unavailable).
    pub thermal: Option<AliothCpuThermal>,
    /// Read-only EPSS CPU frequency observer (alternate clock rate unknown,
    /// so src==0 LUT rows report N/A).
    pub frequency: Option<EpssFreq>,
}

impl AliothBoard {
    /// Borrow the validated TSENS thermal sensor (None -> callers show N/A).
    pub fn thermal_sensor(&self) -> Option<&dyn ThermalSensor> {
        self.thermal.as_ref().map(|t| t as &dyn ThermalSensor)
    }

    /// Borrow the read-only EPSS CPU frequency observer.
    pub fn cpu_frequency(&self) -> Option<&dyn CpuFrequency> {
        self.frequency.as_ref().map(|f| f as &dyn CpuFrequency)
    }
}

impl core::fmt::Debug for AliothBoard {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("AliothBoard")
            .field("framebuffer", &self.framebuffer)
            .field(
                "framebuffer_base",
                &format_args!("{:#x}", self.framebuffer_base),
            )
            .field("ramoops", &self.ramoops)
            .field("watchdog_state", &self.watchdog_state)
            .field("has_thermal", &self.thermal.is_some())
            .field("has_frequency", &self.frequency.is_some())
            .finish()
    }
}

/// Initialises the alioth board pieces that do not require touch/display
/// controller programming:
/// 1. framebuffer description + Normal-NC range,
/// 2. ramoops console open/append (existing Android records are preserved),
/// 3. read-only APSS watchdog state (petting stays disabled unless built with
///    `wdt-pet`),
/// 4. read-only TSENS/EPSS observers.
///
/// # Safety
///
/// Must be called exactly once after the board MMU has identity-mapped the
/// framebuffer (Normal-NC), the whole ramoops region (Normal WB) and the
/// watchdog/TSENS/EPSS MMIO windows (Device-nGnRE). The caller must own those
/// regions exclusively; no concurrent access, heap use of ramoops, or Android
/// pstore writer may be active.
pub unsafe fn init() -> AliothBoard {
    let info = framebuffer_info();
    // SAFETY: `RAMOOPS_BASE..RAMOOPS_BASE+RAMOOPS_CONSOLE_SIZE` is the
    // reserved ramoops console zone from the hardware audit, mapped Normal WB
    // identity RAM; it is owned by this board instance and not used by the heap.
    let mut ramoops = unsafe { RamoopsLog::new(RAMOOPS_BASE as usize, RAMOOPS_CONSOLE_SIZE) }
        .expect("ramoops console zone larger than its header");
    let preserved = ramoops.open();
    let _ = writeln!(
        ramoops,
        "BMLLM alioth board init: fb=0x{:x} {}x{} stride={} fmt={:?} map=Normal-NC ramoops_preserved_existing={}",
        CONT_SPLASH_BASE,
        info.width,
        info.height,
        info.stride_bytes,
        info.format,
        preserved
    );
    // SAFETY: board init contract guarantees the APSS WDT MMIO window is
    // identity-mapped Device-nGnRE and exclusively owned; state() is read-only.
    let watchdog = unsafe { ApassWatchdog::new(APSS_WDT_BASE as usize) };
    // SAFETY: `watchdog` was created from the validated APSS WDT MMIO base
    // above; state() only reads EN/STS/BARK/BITE.
    let state = unsafe { watchdog.state() };
    let _ = writeln!(
        ramoops,
        "BMLLM alioth WDT: en=0x{:x} sts=0x{:x} bark_ticks={} bite_ticks={} pet_compiled={} pet_written=false",
        state.en_raw,
        state.status_bits,
        state.bark_ticks,
        state.bite_ticks,
        ApassWatchdog::petting_compiled_in()
    );
    // SAFETY: TSENS0 and EPSS MMIO windows are reserved device MMIO from the
    // Phase 0 audit and must be identity-mapped Device-nGnRE by the board MMU;
    // both drivers are read-only.
    let thermal = unsafe { AliothCpuThermal::new().ok() };
    // SAFETY: same MMIO mapping contract for the three EPSS domains. The
    // alternate/GPLL0 rate is not known without a clock framework, so 0 makes
    // src==0 LUT rows return None (N/A) instead of guessing.
    let frequency = Some(unsafe { EpssFreq::alioth(XO_HZ, 0) });
    let temp_mc = thermal.as_ref().and_then(|t| t.read_millicelsius());
    let khz = frequency.as_ref().and_then(|f| f.current_khz(0));
    let _ = writeln!(
        ramoops,
        "BMLLM alioth: ramoops console base=0x{:x} zone={} total_region={} format=Linux persistent_ram DBGC; touch=bmllm.touch=probe|on|off (default on with mode=tui)",
        RAMOOPS_BASE, RAMOOPS_CONSOLE_SIZE, RAMOOPS_SIZE
    );
    let _ = writeln!(
        ramoops,
        "BMLLM alioth thermal/freq: tsens_temp_mc={:?} epss_cpu0_khz={:?} (read-only; None=N/A)",
        temp_mc, khz
    );
    AliothBoard {
        framebuffer: info,
        framebuffer_base: CONT_SPLASH_BASE,
        framebuffer_size: CONT_SPLASH_SIZE,
        ramoops,
        watchdog,
        watchdog_state: state,
        thermal,
        frequency,
    }
}
