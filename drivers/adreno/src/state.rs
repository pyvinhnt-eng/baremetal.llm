//! The start-up states of the GPU as types.
//!
//! `Gpu<S>` only moves forward by consuming observations that are checked
//! here. A failure while nothing can be running gives [`Stopped::Faulted`].
//! Once the GMU or the command processor may have been started (the
//! `command_processor` step and everything after it), every failure gives
//! [`Stopped::Quarantined`]. Both only leave through a full reset. The observations are filled in by the hardware layer; this module
//! cannot verify where they came from.
//!
//! Order (from `docs/phase26/ADRENO-HARDWARE.md`; ZAP authentication needs a
//! running command processor, so it comes after it):
//! Unavailable, Discovered, ResourcesValidated, FirmwareAvailable,
//! PowerReady, MemoryReady, CommandProcessorReady, FirmwareAuthenticated,
//! ComputeReady.

use core::marker::PhantomData;

use crate::registers::A650_CHIP_ID;

/// The GPU in state `S`. Not `Clone`: a transition consumes it.
#[derive(Debug)]
pub struct Gpu<S> {
    state: PhantomData<S>,
}

/// A start-up state.
pub trait Stage {
    /// True when the GMU or command processor may be running in this state.
    const MAY_RUN: bool;
}

macro_rules! states {
    ($($name:ident: $may_run:literal),+) => {$(
        #[derive(Debug)]
        pub enum $name {}
        impl Stage for $name {
            const MAY_RUN: bool = $may_run;
        }
    )+};
}
states!(
    Unavailable: false,
    Discovered: false,
    ResourcesValidated: false,
    FirmwareAvailable: false,
    PowerReady: false,
    MemoryReady: false,
    CommandProcessorReady: true,
    FirmwareAuthenticated: true,
    ComputeReady: true
);

/// Why the GPU stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    WrongChip(u32),
    Resources,
    Firmware,
    Power,
    Memory,
    CommandProcessor,
    Authentication(i32),
    TestSubmission,
    /// A fault reported while running.
    Fault,
    /// A timeout or an impossible fence.
    UncertainCompletion,
}

/// A stopped GPU.
#[derive(Debug, PartialEq, Eq)]
pub enum Stopped {
    /// Something failed before the GMU or command processor could have been
    /// started: nothing can be running.
    Faulted(Reason),
    /// Work may still be running: its memory must not be reused.
    Quarantined(Reason),
}

/// What a full reset has confirmed.
#[derive(Clone, Copy, Debug)]
pub struct ResetObservation {
    pub gmu_forced_off: bool,
    pub gx_collapsed: bool,
    pub cx_collapsed: bool,
    pub smmu_context_disabled: bool,
}

impl Stopped {
    pub const fn reason(&self) -> Reason {
        match *self {
            Stopped::Faulted(r) | Stopped::Quarantined(r) => r,
        }
    }

    /// Back to the beginning, only if every part of the reset is confirmed.
    pub fn full_reset(self, o: ResetObservation) -> Result<Gpu<Unavailable>, Stopped> {
        if o.gmu_forced_off && o.gx_collapsed && o.cx_collapsed && o.smmu_context_disabled {
            Ok(Gpu::new())
        } else {
            Err(self)
        }
    }
}

/// Memory and firmware prerequisites of the bring-up document.
#[derive(Clone, Copy, Debug)]
pub struct ResourceObservation {
    pub zap_region_reserved: bool,
    pub cmd_db_mapped: bool,
    pub thermal_reader_working: bool,
}

/// Firmware files in RAM.
/// The oldest SQE microcode accepted: the version Android runs on this phone
/// (`0x016d_d093`). Linux asks for `0x95`, because of fixes that matter when
/// programs that are not trusted submit commands. Here only the kernel does.
pub const SQE_VERSION_MIN: u32 = 0x93;

#[derive(Clone, Copy, Debug)]
pub struct FirmwareObservation {
    /// The word after the header word of `a650_sqe.fw`.
    pub sqe_version: u32,
    pub gmu_bytes: u32,
    pub zap_bytes: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct PowerObservation {
    pub gpu_cx_gdsc_on: bool,
    pub clocks_on: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct MemoryObservation {
    pub smmu_context_enabled: bool,
    pub smmu_fault_status: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct CpObservation {
    /// `CM3_FW_INIT_RESULT` reached the expected value.
    pub gmu_booted: bool,
    pub hfi_up: bool,
    pub me_init_idle: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct AuthObservation {
    /// Return value of the ZAP authentication call; 0 is success.
    pub scm_result: i32,
    /// Idle after `CP_SET_SECURE_MODE` 0.
    pub secure_mode_left_idle: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct TestObservation {
    /// The word the first `CP_MEM_WRITE` should have written.
    pub expected: u32,
    pub read: u32,
    pub fence_passed: bool,
}

impl<S: Stage> Gpu<S> {
    fn step<T>(self, ok: bool, reason: Reason) -> Result<Gpu<T>, Stopped> {
        if ok {
            Ok(Gpu { state: PhantomData })
        } else {
            Err(Stopped::Faulted(reason))
        }
    }

    /// A failed check of a step that may have started the GMU or command
    /// processor.
    fn step_started<T>(self, ok: bool, reason: Reason) -> Result<Gpu<T>, Stopped> {
        if ok {
            Ok(Gpu { state: PhantomData })
        } else {
            Err(Stopped::Quarantined(reason))
        }
    }

    /// A fault seen in any state. Code that has started the GMU but not yet
    /// reached `CommandProcessorReady` must use [`Gpu::uncertain`].
    pub fn fault(self) -> Stopped {
        if S::MAY_RUN {
            Stopped::Quarantined(Reason::Fault)
        } else {
            Stopped::Faulted(Reason::Fault)
        }
    }

    /// A timeout or corrupt fence in any state.
    pub fn uncertain(self) -> Stopped {
        Stopped::Quarantined(Reason::UncertainCompletion)
    }
}

impl Gpu<Unavailable> {
    pub const fn new() -> Self {
        Gpu { state: PhantomData }
    }

    /// The chip id read back from the hardware.
    pub fn discover(self, chip_id: u32) -> Result<Gpu<Discovered>, Stopped> {
        self.step(chip_id == A650_CHIP_ID, Reason::WrongChip(chip_id))
    }
}

impl Default for Gpu<Unavailable> {
    fn default() -> Self {
        Self::new()
    }
}

impl Gpu<Discovered> {
    pub fn resources(self, o: ResourceObservation) -> Result<Gpu<ResourcesValidated>, Stopped> {
        let ok = o.zap_region_reserved && o.cmd_db_mapped && o.thermal_reader_working;
        self.step(ok, Reason::Resources)
    }
}

impl Gpu<ResourcesValidated> {
    pub fn firmware(self, o: FirmwareObservation) -> Result<Gpu<FirmwareAvailable>, Stopped> {
        let ok = (o.sqe_version & 0xfff) >= SQE_VERSION_MIN && o.gmu_bytes > 0 && o.zap_bytes > 0;
        self.step(ok, Reason::Firmware)
    }
}

impl Gpu<FirmwareAvailable> {
    pub fn power(self, o: PowerObservation) -> Result<Gpu<PowerReady>, Stopped> {
        self.step(o.gpu_cx_gdsc_on && o.clocks_on, Reason::Power)
    }
}

impl Gpu<PowerReady> {
    pub fn memory(self, o: MemoryObservation) -> Result<Gpu<MemoryReady>, Stopped> {
        let ok = o.smmu_context_enabled && o.smmu_fault_status == 0;
        self.step(ok, Reason::Memory)
    }
}

impl Gpu<MemoryReady> {
    pub fn command_processor(
        self,
        o: CpObservation,
    ) -> Result<Gpu<CommandProcessorReady>, Stopped> {
        let ok = o.gmu_booted && o.hfi_up && o.me_init_idle;
        self.step_started(ok, Reason::CommandProcessor)
    }
}

impl Gpu<CommandProcessorReady> {
    pub fn authenticate(self, o: AuthObservation) -> Result<Gpu<FirmwareAuthenticated>, Stopped> {
        let ok = o.scm_result == 0 && o.secure_mode_left_idle;
        self.step_started(ok, Reason::Authentication(o.scm_result))
    }
}

impl Gpu<FirmwareAuthenticated> {
    pub fn test_submission(self, o: TestObservation) -> Result<Gpu<ComputeReady>, Stopped> {
        if !o.fence_passed {
            return Err(Stopped::Quarantined(Reason::UncertainCompletion));
        }
        self.step_started(o.read == o.expected, Reason::TestSubmission)
    }
}
