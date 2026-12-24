//! Platform handle shared with the kernel's mode code (`infer`, `tui`,
//! `bench`, self-tests). Mirrors the QEMU-virt `KernelPlatform` surface so the
//! kernel can select boards with a cfg alias instead of hard-coding one.

use core::fmt;

use platform_api::{
    BootEnvironment, CoreInfo, CpuFrequency, CpuTopology, ModelStore, PlatformInfo, ThermalSensor,
};
use platform_qemu_virt::fdt::FramebufferRegion;
use platform_qemu_virt::fdt::{FixedStr, FwCfgInfo, MemoryRegion};
use platform_qemu_virt::memory::QemuMemorySource;
use platform_qemu_virt::psci::Psci;
use platform_qemu_virt::timer::GenericTimer;
use platform_qemu_virt::worker::{core_midr, WorkerPool, MAX_WORKERS};

/// CPU topology discovered from the alioth DTB (8 Kryo cores, MPIDR Aff0).
#[derive(Clone, Copy, Debug)]
pub struct AliothCpuTopology {
    mpidrs: [u64; MAX_WORKERS],
    count: usize,
}

impl AliothCpuTopology {
    #[allow(dead_code)]
    pub(crate) fn new(mpidrs: &[u64]) -> Self {
        let mut stored = [0u64; MAX_WORKERS];
        let count = mpidrs.len().min(MAX_WORKERS);
        stored[..count].copy_from_slice(&mpidrs[..count]);
        Self {
            mpidrs: stored,
            count,
        }
    }
}

impl CpuTopology for AliothCpuTopology {
    fn cores(&self, out: &mut [CoreInfo]) -> usize {
        let written = out.len().min(self.count);
        for (i, slot) in out.iter_mut().enumerate().take(written) {
            let mpidr = self.mpidrs[i];
            let cpu = crate::alioth_core_id(mpidr) as u16;
            let part = core_midr(usize::from(cpu)).and_then(telemetry::topology::decode_midr_part);
            *slot = CoreInfo {
                cpu,
                mpidr: Some(mpidr),
                cluster: None,
                part,
                max_khz: None,
            };
        }
        written
    }
}

/// Console sink type for alioth (screen console in stage 2; no UART).
#[derive(Clone, Copy, Debug, Default)]
pub struct AliothConsole;

impl platform_api::Console for AliothConsole {
    fn write_str(&mut self, s: &str) {
        crate::uart::write_str(s);
    }
}

/// Platform handle passed to the kernel's mode functions.
pub struct KernelPlatform {
    pub clock: GenericTimer,
    pub console: AliothConsole,
    pub workers: WorkerPool,
    pub info: PlatformInfo,
    pub framebuffer: Option<FramebufferRegion>,
    pub thermal: Option<&'static dyn ThermalSensor>,
    pub frequency: Option<&'static dyn CpuFrequency>,
    pub topology: AliothCpuTopology,
    pub memory: QemuMemorySource,
    bootargs: Option<FixedStr<{ platform_qemu_virt::fdt::MAX_BOOTARGS }>>,
    dtb_base: u64,
    dtb_size: u32,
    psci: Psci,
}

impl fmt::Debug for KernelPlatform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KernelPlatform")
            .field("info", &self.info)
            .field("framebuffer", &self.framebuffer)
            .finish_non_exhaustive()
    }
}

impl KernelPlatform {
    pub fn model_store(&self) -> Option<&'static dyn ModelStore> {
        platform_qemu_virt::model_store::model_store()
    }

    pub fn thermal_sensor(&self) -> Option<&dyn ThermalSensor> {
        self.thermal
    }

    pub fn cpu_frequency(&self) -> Option<&dyn CpuFrequency> {
        self.frequency
    }

    pub fn cpu_topology(&self) -> &dyn CpuTopology {
        &self.topology
    }

    pub fn memory_source(&self) -> &dyn telemetry::MemorySource {
        &self.memory
    }

    pub fn memory_breakdown(&self) -> telemetry::MemoryBreakdown {
        let mut out = telemetry::MemoryBreakdown::default();
        telemetry::MemorySource::fill_memory(&self.memory, &mut out);
        out
    }

    pub fn bootargs(&self) -> Option<&str> {
        self.bootargs.as_ref().map(|s| s.as_str())
    }

    pub fn fw_cfg(&self) -> Option<FwCfgInfo> {
        None
    }

    pub fn dtb_slice(&self) -> &'static [u8] {
        // SAFETY: the DTB blob at dtb_base..dtb_base+dtb_size was validated by
        // the FDT parser, excluded from the heap and is never remapped.
        unsafe { core::slice::from_raw_parts(self.dtb_base as *const u8, self.dtb_size as usize) }
    }

    /// Holds the stage-2 screen and, when the USB CDC-ACM console is up,
    /// serves two line commands from the host:
    ///
    /// * `reboot` — PSCI SYSTEM_RESET (normal boot to Android);
    /// * `reboot bootloader` — writes the bootloader reboot reason
    ///   (0x77665500) to the IMEM `restart_reason` cell named by the alioth
    ///   DT (`qcom,msm-imem-restart_reason` @ 0x146bf65c), then resets, so
    ///   ABL can stay in fastboot for the next RAM boot.
    ///
    /// Without USB this is the old behaviour: hold until Power is held.
    /// One byte of console input (USB CDC-ACM), non-blocking. Never
    /// returns for `reboot` lines handled by [`Self::hold`]; callers pass
    /// complete lines through [`Self::serial_command`] first.
    pub fn read_byte(&self) -> Option<u8> {
        crate::usb::read_byte()
    }

    /// Handles the hold-loop serial commands (`reboot`, `reboot bootloader`)
    /// from any input loop. Returns false when `line` is not one of them.
    pub fn serial_command(&self, line: &str) -> bool {
        match line.trim() {
            "reboot" => self.reboot(false),
            "reboot bootloader" => self.reboot(true),
            _ => false,
        }
    }

    pub fn hold(&self) -> ! {
        crate::failsafe::mark_done();
        crate::cpufreq::summary();
        let usb = crate::usb::is_active();
        if usb {
            crate::uart::print(format_args!(
                "BMLLM: holding; serial commands: 'reboot' | 'reboot bootloader'\n"
            ));
        }
        let mut line = [0u8; 32];
        let mut len = 0usize;
        loop {
            if !usb {
                // SAFETY: WFE only waits for an event; harmless to repeat.
                unsafe { core::arch::asm!("wfe", options(nomem, nostack)) };
                continue;
            }
            let Some(byte) = crate::usb::read_byte() else {
                core::hint::spin_loop();
                continue;
            };
            match byte {
                b'\r' | b'\n' => {
                    let cmd = core::str::from_utf8(&line[..len]).unwrap_or("").trim();
                    len = 0;
                    match cmd {
                        "reboot" => self.reboot(false),
                        "reboot bootloader" => self.reboot(true),
                        "" => {}
                        other => crate::uart::print(format_args!(
                            "BMLLM: unknown command {:?}; use 'reboot' | 'reboot bootloader'\n",
                            other
                        )),
                    }
                }
                usb_acm::link::CANCEL_LINE => len = 0,
                b => {
                    if len < line.len() {
                        line[len] = b;
                        len += 1;
                    }
                }
            }
        }
    }

    fn reboot(&self, bootloader: bool) -> ! {
        const IMEM_RESTART_REASON: usize = 0x146b_f65c;
        const REASON_BOOTLOADER: u32 = 0x7766_5500;
        crate::uart::print(format_args!(
            "BMLLM: rebooting{} via PSCI SYSTEM_RESET\n",
            if bootloader { " to bootloader" } else { "" }
        ));
        if bootloader {
            // SAFETY: 0x146bf65c is the `qcom,msm-imem-restart_reason` cell of
            // the alioth DT (`qcom,msm-imem@146bf000` + 0x65c), in the default
            // Device-nGnRE map; one aligned 32-bit write consumed by the boot
            // chain on the next boot.
            unsafe { (IMEM_RESTART_REASON as *mut u32).write_volatile(REASON_BOOTLOADER) };
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        }
        // Let the last line drain to the host before the reset.
        let start = crate::timer::counter_value();
        while crate::timer::counter_value().wrapping_sub(start) < crate::board::TIMER_FREQ_HZ / 5 {
            crate::usb::poll();
        }
        let ret = self.psci.system_reset();
        crate::uart::print(format_args!("BMLLM: PSCI SYSTEM_RESET returned {}\n", ret));
        self.hold_without_usb()
    }

    fn hold_without_usb(&self) -> ! {
        loop {
            // SAFETY: WFE only waits for an event.
            unsafe { core::arch::asm!("wfe", options(nomem, nostack)) };
        }
    }

    pub fn power_off(&self) -> ! {
        let _ = self.psci.system_off();
        loop {
            // SAFETY: WFI is safe to execute with interrupts masked and simply
            // parks the core if PSCI SYSTEM_OFF is unavailable.
            unsafe { core::arch::asm!("wfi", options(nomem, nostack)) };
        }
    }

    #[allow(clippy::too_many_arguments, dead_code)]
    pub(crate) fn new(
        clock: GenericTimer,
        workers: WorkerPool,
        info: PlatformInfo,
        framebuffer: Option<FramebufferRegion>,
        thermal: Option<&'static dyn ThermalSensor>,
        frequency: Option<&'static dyn CpuFrequency>,
        topology: AliothCpuTopology,
        memory: QemuMemorySource,
        bootargs: Option<FixedStr<{ platform_qemu_virt::fdt::MAX_BOOTARGS }>>,
        dtb_base: u64,
        dtb_size: u32,
        psci: Psci,
    ) -> Self {
        Self {
            clock,
            console: AliothConsole,
            workers,
            info,
            framebuffer,
            thermal,
            frequency,
            topology,
            memory,
            bootargs,
            dtb_base,
            dtb_size,
            psci,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn memory_regions_dummy() -> MemoryRegion {
        MemoryRegion::default()
    }

    #[allow(dead_code)]
    pub(crate) fn boot_env() -> BootEnvironment {
        BootEnvironment::PhysicalBareMetal
    }
}
