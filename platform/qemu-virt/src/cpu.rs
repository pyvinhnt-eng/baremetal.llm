//! AArch64 CPU identification and runtime feature detection.
//!
//! # Scope of feature detection (F16-08)
//!
//! [`detect_features`] reads `ID_AA64PFR0_EL1`, `ID_AA64ISAR0_EL1` and
//! `ID_AA64ISAR1_EL1` on the **calling (boot) core only**. Platforms copy that
//! single [`CpuFeatures`] value into `PlatformInfo`, and the `Aarch64`
//! backend uses it to select kernels on every worker core. This is sound
//! only while every core that may run the backend has the same feature set
//! as the boot core.
//!
//! On the current targets that holds: QEMU `virt` presents homogeneous vCPUs,
//! and alioth's SM8250 Kryo 585 cores (Silver Cortex-A55 and Gold/Prime
//! Cortex-A77) all implement NEON, FP16 and dot-product (and none implements
//! i8mm or SVE), so the boot core's reading describes the whole pool. Wiring
//! per-core detection into bring-up would require every secondary to read
//! and publish its ID registers and the platform to intersect/propagate the
//! result before constructing the backend; `worker::record_core_midr`
//! currently records only MIDR part identity, not feature bits. Until that
//! exists, do not use this function as a per-core capability check on a
//! heterogeneous platform: a core lacking a selected feature (SDOT/FP16)
//! would fault on it. New SoCs/cores must either be homogeneous with the
//! boot core or gain per-core detection/intersection before the backend is
//! enabled on them.

use platform_api::CpuFeatures;

fn read_id_aa64isar0_el1() -> u64 {
    let value: u64;
    // SAFETY: reading an AArch64 identification system register has no side
    // effects and is allowed at EL1.
    unsafe {
        core::arch::asm!("mrs {}, id_aa64isar0_el1", out(reg) value, options(nostack));
    }
    value
}

fn read_id_aa64isar1_el1() -> u64 {
    let value: u64;
    // SAFETY: reading an AArch64 identification system register has no side
    // effects and is allowed at EL1.
    unsafe {
        core::arch::asm!("mrs {}, id_aa64isar1_el1", out(reg) value, options(nostack));
    }
    value
}

fn read_id_aa64pfr0_el1() -> u64 {
    let value: u64;
    // SAFETY: reading an AArch64 identification system register has no side
    // effects and is allowed at EL1.
    unsafe {
        core::arch::asm!("mrs {}, id_aa64pfr0_el1", out(reg) value, options(nostack));
    }
    value
}

/// Current exception level (1, 2, or 3).
pub fn current_el() -> u64 {
    let value: u64;
    // SAFETY: reading CurrentEL has no side effects.
    unsafe {
        core::arch::asm!("mrs {}, currentel", out(reg) value, options(nostack));
    }
    (value >> 2) & 0x3
}

/// Reads MPIDR_EL1 (affinity of the current core).
pub fn read_mpidr() -> u64 {
    let value: u64;
    // SAFETY: reading MPIDR_EL1 has no side effects.
    unsafe {
        core::arch::asm!("mrs {}, mpidr_el1", out(reg) value, options(nostack));
    }
    value
}

/// Reads MIDR_EL1 (implementation/part identification of the current core).
pub fn read_midr() -> u64 {
    let value: u64;
    // SAFETY: reading MIDR_EL1 has no side effects and is allowed at EL1.
    unsafe {
        core::arch::asm!("mrs {}, midr_el1", out(reg) value, options(nostack));
    }
    value
}

/// Decodes ID_AA64PFR0_EL1, ID_AA64ISAR0_EL1 and ID_AA64ISAR1_EL1 into
/// `CpuFeatures` (pure, testable).
///
/// * `neon`: PFR0.AdvSIMD != 0xf (0 = implemented without FP16, 1/2 =
///   implemented; only 0xf means not implemented).
/// * `fp16`: PFR0.FP == 1 (the orchestrator-confirmed correct encoding for
///   ID_AA64PFR0_EL1.FP on this target).
/// * `dotprod`: ISAR0.DP[47:44] != 0.
/// * `i8mm`: ISAR1.I8MM[55:52] != 0 (ISAR0[55:52] is TS/FlagM).
/// * `sve`: PFR0.SVE[35:32] != 0.
pub fn decode_features(pfr0: u64, isar0: u64, isar1: u64) -> CpuFeatures {
    let fp = (pfr0 >> 16) & 0xf;
    let advsimd = (pfr0 >> 20) & 0xf;
    let sve = (pfr0 >> 32) & 0xf;
    let dotprod = (isar0 >> 44) & 0xf;
    let i8mm = (isar1 >> 52) & 0xf;
    CpuFeatures {
        neon: advsimd != 0xf,
        fp16: fp == 1,
        dotprod: dotprod != 0,
        i8mm: i8mm != 0,
        sve: sve != 0,
    }
}

/// Runtime CPU features decoded from ID_AA64PFR0_EL1, ID_AA64ISAR0_EL1 and
/// ID_AA64ISAR1_EL1 **of the current core** (see the module-level F16-08
/// note: the result is applied to every core of the worker pool, so callers
/// must only run the backend on cores with the same capabilities).
pub fn detect_features() -> (CpuFeatures, u64, u64, u64) {
    let pfr0 = read_id_aa64pfr0_el1();
    let isar0 = read_id_aa64isar0_el1();
    let isar1 = read_id_aa64isar1_el1();
    (decode_features(pfr0, isar0, isar1), pfr0, isar0, isar1)
}
