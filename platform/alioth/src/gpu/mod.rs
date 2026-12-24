//! The GPU without Android (`bmllm.gpu=probe|start`). Off by default.
//!
//! * `probe` only reads. The read function is all it gets, so it cannot write.
//! * `start` runs `adreno::bringup`. It exists only in a build with the
//!   `gpu-start` feature; every other build refuses it.
//!
//! * `infer` keeps what the boot found; [`start::with_device`] starts the GPU
//!   when a model asks for it. Only with the `gpu-infer` feature.
//!
//! All have run on the phone (2026-12-23). Each such boot needs the owner's approval.
//! Sources of all values: `docs/phase26/BRINGUP-VALUES.md`.

#[cfg(feature = "gpu-infer")]
pub mod compute;
pub mod map;
pub mod memory;
pub mod probe;
#[cfg(feature = "gpu-start")]
pub mod start;
#[cfg(feature = "gpu-suite")]
mod suite;

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use platform_qemu_virt::fdt::MemoryRegion;

/// `gpu-top` on TSENS0 and `gpu-bottom` on TSENS1 (`sm8250::tsens`).
const GPU_TOP: u8 = 15;
const GPU_BOTTOM: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Probe,
    Start,
    Infer,
}

/// The last `bmllm.gpu=` token; `Err` for a value that is not known.
pub fn requested(bootargs: Option<&str>) -> Result<Option<Request>, &str> {
    match bootargs.and_then(|a| {
        a.split_whitespace()
            .rev()
            .find_map(|t| t.strip_prefix("bmllm.gpu="))
    }) {
        None | Some("off") => Ok(None),
        Some("probe") => Ok(Some(Request::Probe)),
        Some("start") => Ok(Some(Request::Start)),
        Some("infer") => Ok(Some(Request::Infer)),
        Some(other) => Err(other),
    }
}

/// `bmllm.gpu_level=1..7`: the GPU speed for `gpu-suite`; 1 is 305 MHz.
#[cfg(feature = "gpu-start")]
fn level(bootargs: Option<&str>) -> u32 {
    let mut tokens = bootargs.unwrap_or("").split_whitespace().rev();
    tokens
        .find_map(|t| t.strip_prefix("bmllm.gpu_level="))
        .and_then(|v| v.parse().ok())
        .filter(|l| (1..adreno::a650::GX_LEVELS.len() as u32).contains(l))
        .unwrap_or(1)
}

/// The bytes this boot must set aside for the GPU: only for a request that
/// this build can serve. `bmllm.gpu_arena_mb=` is the memory for weights.
pub fn wants_memory(bootargs: Option<&str>) -> Option<u64> {
    let arena = match requested(bootargs) {
        Ok(Some(Request::Start)) if cfg!(feature = "gpu-suite") => 64,
        Ok(Some(Request::Start)) if cfg!(feature = "gpu-start") => 0,
        Ok(Some(Request::Infer)) if cfg!(feature = "gpu-infer") => bootargs?
            .split_whitespace()
            .rev()
            .find_map(|t| t.strip_prefix("bmllm.gpu_arena_mb="))?
            .parse()
            .ok()
            .filter(|mb| (64..=7168).contains(mb))?,
        _ => return None,
    };
    // Whole 2 MiB blocks.
    Some(memory::region_size((arena << 20) & !((2 << 20) - 1)))
}

/// Read a device register with a plain `ldr`.
///
/// The hypervisor traps accesses to the GPU's SMMU and emulates them. The CPU
/// describes only the simple forms to it: `ldr w8, [x23], #4`, which the
/// compiler made of `read_volatile` in a loop, hung the phone (2026-12-23).
///
/// # Safety
/// `at` must be a mapped, readable 32-bit register whose block has power.
unsafe fn read_register(at: usize) -> u32 {
    let value: u64;
    // SAFETY: the caller's contract. `out` is written after `at` was read, and
    // may not share its register; the upper half is cleared explicitly.
    unsafe {
        core::arch::asm!("ldr {v:w}, [{a}]", "mov {v:w}, {v:w}",
            a = in(reg) at, v = out(reg) value, options(nostack, preserves_flags));
    }
    value as u32
}

/// Write a device register with a plain `str`; see [`read_register`].
///
/// # Safety
/// `at` must be a mapped, writable 32-bit register whose block has power.
#[cfg(feature = "gpu-start")]
unsafe fn write_register(at: usize, value: u32) {
    // SAFETY: the caller's contract.
    unsafe {
        core::arch::asm!("str {v:w}, [{a}]",
            a = in(reg) at, v = in(reg) value, options(nostack, preserves_flags));
    }
}

/// Both controllers have shown the version the driver knows.
static SENSORS_CHECKED: AtomicBool = AtomicBool::new(false);
/// Calls of [`temperature`], their time in all and at most, and the samples
/// that were not there at the first look.
static SENSOR_COST: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// What [`temperature`] has cost since boot: `[calls, ns, max_ns, rereads]`.
pub fn temperature_cost() -> [u64; 4] {
    SENSOR_COST.each_ref().map(|c| c.load(Ordering::Relaxed))
}

/// The warmer of the two GPU sensors, in thousandths of a degree.
pub fn temperature() -> Option<i32> {
    use platform_qemu_virt::timer::now_ns;
    use sm8250::tsens::{self, Tsens};
    let start = now_ns();
    let (top, bottom) = if SENSORS_CHECKED.load(Ordering::Relaxed) {
        // SAFETY: as below, and `new` accepted both before the flag was set.
        unsafe {
            (
                Tsens::checked(
                    tsens::TSENS0_TM_BASE,
                    tsens::TSENS0_SROT_BASE,
                    tsens::TSENS0_SENSORS,
                ),
                Tsens::checked(
                    tsens::TSENS1_TM_BASE,
                    tsens::TSENS1_SROT_BASE,
                    tsens::TSENS1_SENSORS,
                ),
            )
        }
    } else {
        // SAFETY: both controllers are in the default device mapping and are
        // only read.
        let found = unsafe { (Tsens::alioth_tsens0(), Tsens::alioth_tsens1()) };
        let found = (found.0.ok()?, found.1.ok()?);
        SENSORS_CHECKED.store(true, Ordering::Relaxed);
        found
    };
    let (top, again) = top.read_sensor_counted(GPU_TOP);
    let (bottom, more) = bottom.read_sensor_counted(GPU_BOTTOM);
    let ns = now_ns().saturating_sub(start);
    let [calls, total, max, rereads] = &SENSOR_COST;
    calls.fetch_add(1, Ordering::Relaxed);
    total.fetch_add(ns, Ordering::Relaxed);
    max.fetch_max(ns, Ordering::Relaxed);
    rereads.fetch_add(u64::from(again + more), Ordering::Relaxed);
    Some(top?.max(bottom?))
}

/// `region` lies in one of `reserved`.
fn covered(region: (u64, u64), reserved: &[MemoryRegion]) -> bool {
    let (base, len) = region;
    reserved.iter().any(|r| {
        r.base <= base
            && r.base
                .checked_add(r.size)
                .is_some_and(|end| end >= base + len)
    })
}

/// Call last in the platform bring-up. `pool` is the memory set aside when
/// [`wants_memory`] said so, mapped non-cacheable; `reserved` is what the
/// device tree keeps out of use.
pub fn configure(bootargs: Option<&str>, pool: Option<MemoryRegion>, reserved: &[MemoryRegion]) {
    let request = match requested(bootargs) {
        Ok(None) => return,
        Ok(Some(r)) => r,
        Err(other) => {
            crate::uart::print(format_args!("BMLLM: gpu refused: unknown {other:?}\n"));
            return;
        }
    };
    // SAFETY: `probe::run` passes only addresses of clock, SMMU, GMU and
    // temperature registers that it has shown to be reachable, and CMD-DB
    // bytes. All are identity mapped and are only read.
    let found = probe::run(
        &mut |at| unsafe { read_register(at) },
        // SAFETY: as above; offsets are checked against the CMD-DB size.
        &mut |at| unsafe { ((sm8250::rpmh::ALIOTH_CMD_DB_BASE + at) as *const u8).read_volatile() },
        &mut |line| crate::uart::print(format_args!("BMLLM: gpu {line}\n")),
    );
    let zap = (
        adreno::pas::ZAP_REGION.0,
        u64::from(adreno::pas::ZAP_REGION.1),
    );
    let zap_reserved = covered(zap, reserved);
    crate::uart::print(format_args!(
        "BMLLM: gpu temperature_mc={:?} tables_ok={} zap_region_reserved={}\n",
        temperature(),
        found.tables.is_ok(),
        zap_reserved
    ));
    if request == Request::Probe {
        crate::uart::print(format_args!("BMLLM: gpu probe done, nothing written\n"));
        return;
    }
    #[cfg(feature = "gpu-infer")]
    if request == Request::Infer {
        start::keep(found, pool, zap_reserved, level(bootargs));
        return;
    }
    if request == Request::Infer {
        crate::uart::print(format_args!(
            "BMLLM: gpu infer refused: this build has no `gpu-infer`\n"
        ));
        return;
    }
    #[cfg(feature = "gpu-start")]
    start::run(found, pool, zap_reserved, level(bootargs));
    #[cfg(not(feature = "gpu-start"))]
    {
        let _ = pool;
        crate::uart::print(format_args!(
            "BMLLM: gpu start refused: this build has no `gpu-start`\n"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_requests_are_taken() {
        assert_eq!(requested(None), Ok(None));
        assert_eq!(requested(Some("bmllm.mode=tui")), Ok(None));
        assert_eq!(
            requested(Some("a bmllm.gpu=probe")),
            Ok(Some(Request::Probe))
        );
        assert_eq!(requested(Some("bmllm.gpu=start bmllm.gpu=off")), Ok(None));
        assert_eq!(requested(Some("bmllm.gpu=on")), Err("on"));
        assert_eq!(
            wants_memory(Some("bmllm.gpu=start")).is_some(),
            cfg!(feature = "gpu-start")
        );
        assert_eq!(wants_memory(Some("bmllm.gpu=probe")), None);
        // Without a size, or with a wild one, there is no GPU.
        assert_eq!(wants_memory(Some("bmllm.gpu=infer")), None);
        let wild = "bmllm.gpu=infer bmllm.gpu_arena_mb=99999";
        assert_eq!(wants_memory(Some(wild)), None);
        let size = wants_memory(Some("bmllm.gpu=infer bmllm.gpu_arena_mb=5249"));
        assert_eq!(size, cfg!(feature = "gpu-infer").then_some(5250 << 20));
    }

    #[test]
    fn a_region_must_be_wholly_reserved() {
        let r = [MemoryRegion {
            base: 0x1000,
            size: 0x2000,
        }];
        assert!(covered((0x1000, 0x2000), &r));
        assert!(!covered((0x1000, 0x2001), &r));
        assert!(!covered((0xfff, 1), &r));
        assert!(!covered((0x1000, 1), &[]));
    }
}
