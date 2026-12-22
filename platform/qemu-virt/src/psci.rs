//! PSCI conduit (HVC or SMC as described by the device tree).

/// SMCCC conduit used for PSCI calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conduit {
    Hvc,
    Smc,
}

/// PSCI 0.2/1.0 client. Function IDs come from `/psci` or use the standard
/// values when the device tree omits them.
#[derive(Debug, Clone, Copy)]
pub struct Psci {
    conduit: Conduit,
    cpu_on: u32,
    cpu_off: u32,
    migrate: u32,
    system_off: u32,
}

impl Psci {
    pub const fn new(
        conduit: Conduit,
        cpu_on: u32,
        cpu_off: u32,
        migrate: u32,
        system_off: u32,
    ) -> Self {
        Self {
            conduit,
            cpu_on,
            cpu_off,
            migrate,
            system_off,
        }
    }

    #[inline]
    fn call(&self, function: u32, a1: u64, a2: u64, a3: u64) -> i64 {
        let mut x0 = u64::from(function);
        let x1 = a1;
        let x2 = a2;
        let x3 = a3;
        match self.conduit {
            Conduit::Hvc => {
                // SAFETY: HVC is the PSCI conduit selected by the device tree;
                // the SMCCC ABI passes the function ID in w0 and args in x1-x3,
                // returns the result in x0, and may clobber x4-x18 (declared by
                // clobber_abi("C")).
                unsafe {
                    core::arch::asm!(
                        "isb",
                        "hvc #0",
                        inout("x0") x0,
                        inout("x1") x1 => _,
                        inout("x2") x2 => _,
                        inout("x3") x3 => _,
                        options(nostack),
                        clobber_abi("C"),
                    );
                }
            }
            Conduit::Smc => {
                // SAFETY: SMC is the PSCI conduit selected by the device tree;
                // registers follow the SMCCC ABI as above (clobber_abi("C")
                // covers x4-x18 clobbers).
                unsafe {
                    core::arch::asm!(
                        "isb",
                        "smc #0",
                        inout("x0") x0,
                        inout("x1") x1 => _,
                        inout("x2") x2 => _,
                        inout("x3") x3 => _,
                        options(nostack),
                        clobber_abi("C"),
                    );
                }
            }
        }
        x0 as i64
    }

    /// PSCI CPU_ON: returns 0 on success or a negative PSCI status.
    pub fn cpu_on(&self, target_mpidr: u64, entry_addr: u64, context_id: u64) -> i64 {
        self.call(self.cpu_on, target_mpidr, entry_addr, context_id)
    }

    pub fn cpu_off(&self) -> i64 {
        self.call(self.cpu_off, 0, 0, 0)
    }

    pub fn migrate(&self, target_mpidr: u64) -> i64 {
        self.call(self.migrate, target_mpidr, 0, 0)
    }

    /// PSCI SYSTEM_RESET (PSCI 0.2+ fixed function ID 0x8400_0009). Does
    /// not return on success.
    pub fn system_reset(&self) -> i64 {
        self.call(0x8400_0009, 0, 0, 0)
    }

    /// PSCI SYSTEM_OFF. Does not return on success.
    pub fn system_off(&self) -> i64 {
        self.call(self.system_off, 0, 0, 0)
    }
}
