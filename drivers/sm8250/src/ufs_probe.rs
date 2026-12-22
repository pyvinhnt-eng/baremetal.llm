//! One read-only UFSHCI snapshot for the alioth RAM-boot path.

// Vendor DT `ufs_mem` and /proc/iomem, recorded in docs/hardware/raw/.
pub const ALIOTH_UFSHCI_BASE: usize = 0x01D8_4000;

// JESD223 UFSHCI offsets, cross-checked with Linux v6.12 include/ufs/ufshci.h.
const CAP: usize = 0x00;
const VER: usize = 0x08;
const HCS: usize = 0x30;
const HCE: usize = 0x34;

#[derive(Debug)]
pub struct Snapshot {
    pub cap: u32,
    pub ver: u32,
    pub hcs: u32,
    pub hce: u32,
}

/// The probe is opt-in through an exact boot-argument token.
pub fn requested(bootargs: Option<&str>) -> bool {
    bootargs.is_some_and(|args| args.split_whitespace().any(|arg| arg == "bmllm.ufs=probe"))
}

/// Reads CAP, VER, HCS and HCE once each.
///
/// # Safety
/// The caller must be on alioth with the vendor UFSHCI window mapped as
/// device memory and must explicitly opt in during an owner-approved test.
/// A firmware-gated or inaccessible controller can abort or stall an MMIO
/// read. Four accesses bound the read count, while bus response time depends
/// on the hardware.
pub unsafe fn snapshot() -> Snapshot {
    let read = |offset| {
        let address = (ALIOTH_UFSHCI_BASE + offset) as *const u32;
        // SAFETY: The caller provides the device mapping. All offsets below
        // are aligned 32-bit registers inside its 0x3000-byte window.
        u32::from_le(unsafe { address.read_volatile() })
    };
    Snapshot {
        cap: read(CAP),
        ver: read(VER),
        hcs: read(HCS),
        hce: read(HCE),
    }
}

#[cfg(test)]
mod tests {
    use super::requested;

    #[test]
    fn requires_explicit_probe_token() {
        assert!(requested(Some("bmllm.stage=2\tbmllm.ufs=probe quiet")));
        for args in [
            None,
            Some("bmllm.stage=2 quiet"),
            Some("bmllm.ufs=off"),
            Some("bmllm.ufs=probe-extra"),
            Some("other=bmllm.ufs=probe"),
        ] {
            assert!(!requested(args));
        }
    }
}
