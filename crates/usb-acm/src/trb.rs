//! DWC3 Transfer Request Block (TRB) encode/decode.
//!
//! A TRB is 16 bytes little-endian: `bpl`, `bph`, `size`, `ctrl`. Bit layouts
//! follow the public DWC3 databook fields (`DWC3_TRB_SIZE_*`,
//! `DWC3_TRB_CTRL_*` in Linux/U-Boot as documentation, see
//! `docs/provenance.md`).

/// `size` bits [23:0]: transfer length (request) or residual (completion).
pub const TRB_SIZE_LENGTH_MASK: u32 = 0x00ff_ffff;
/// `size` bits [31:28]: TRB completion status.
pub const TRB_SIZE_STATUS_SHIFT: u32 = 28;
pub const TRB_STATUS_OK: u8 = 0;
pub const TRB_STATUS_MISSED_ISOC: u8 = 1;
pub const TRB_STATUS_SETUP_PENDING: u8 = 2;
pub const TRB_STATUS_XFER_IN_PROGRESS: u8 = 4;

/// `ctrl` bits.
pub const TRB_CTRL_HWO: u32 = 1 << 0;
pub const TRB_CTRL_LST: u32 = 1 << 1;
pub const TRB_CTRL_CHN: u32 = 1 << 2;
pub const TRB_CTRL_CSP: u32 = 1 << 3;
pub const TRB_CTRL_TRBCTL_SHIFT: u32 = 4;
pub const TRB_CTRL_ISP_IMI: u32 = 1 << 10;
pub const TRB_CTRL_IOC: u32 = 1 << 11;

/// TRB type field values (`ctrl` bits [9:4]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TrbType {
    Normal = 1,
    ControlSetup = 2,
    ControlStatus2 = 3,
    ControlStatus3 = 4,
    ControlData = 5,
    IsochFirst = 6,
    Isoch = 7,
    Link = 8,
}

impl TrbType {
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Normal),
            2 => Some(Self::ControlSetup),
            3 => Some(Self::ControlStatus2),
            4 => Some(Self::ControlStatus3),
            5 => Some(Self::ControlData),
            6 => Some(Self::IsochFirst),
            7 => Some(Self::Isoch),
            8 => Some(Self::Link),
            _ => None,
        }
    }

    pub const fn code(self) -> u8 {
        self as u8
    }

    pub const fn ctrl_bits(self) -> u32 {
        (self as u32) << TRB_CTRL_TRBCTL_SHIFT
    }
}

/// Hardware TRB in host byte-order fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Trb {
    pub bpl: u32,
    pub bph: u32,
    pub size: u32,
    pub ctrl: u32,
}

impl Trb {
    /// Build a ready-to-start single TRB (`HWO | LST | ISP_IMI | IOC` plus
    /// the TRB type) for `buffer` and `length` bytes.
    pub const fn new(buffer: u64, length: u32, trb_type: TrbType) -> Self {
        Self {
            bpl: buffer as u32,
            bph: (buffer >> 32) as u32,
            size: length & TRB_SIZE_LENGTH_MASK,
            ctrl: trb_type.ctrl_bits()
                | TRB_CTRL_HWO
                | TRB_CTRL_LST
                | TRB_CTRL_ISP_IMI
                | TRB_CTRL_IOC,
        }
    }

    /// Decode 16 bytes from DMA memory (little-endian).
    pub fn decode(bytes: &[u8; 16]) -> Self {
        Self {
            bpl: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            bph: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            size: u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
            ctrl: u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
        }
    }

    /// Encode to 16 DMA bytes (little-endian).
    pub fn encode(&self) -> [u8; 16] {
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&self.bpl.to_le_bytes());
        out[4..8].copy_from_slice(&self.bph.to_le_bytes());
        out[8..12].copy_from_slice(&self.size.to_le_bytes());
        out[12..16].copy_from_slice(&self.ctrl.to_le_bytes());
        out
    }

    /// 64-bit buffer physical address.
    pub const fn buffer(&self) -> u64 {
        (self.bpl as u64) | ((self.bph as u64) << 32)
    }

    /// Host-owned bit: hardware clears it when the TRB completes.
    pub const fn hwo(&self) -> bool {
        self.ctrl & TRB_CTRL_HWO != 0
    }

    /// Completion status from `size[31:28]`.
    pub const fn status(&self) -> u8 {
        (self.size >> TRB_SIZE_STATUS_SHIFT) as u8
    }

    /// Residual byte count from `size[23:0]` after completion.
    pub const fn residual(&self) -> u32 {
        self.size & TRB_SIZE_LENGTH_MASK
    }

    /// TRB type field (`ctrl[9:4]`), decoded if known.
    pub const fn trb_type(&self) -> Option<TrbType> {
        TrbType::from_code(((self.ctrl >> TRB_CTRL_TRBCTL_SHIFT) & 0x3f) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_round_trip_and_fields() {
        let trb = Trb::new(0x1_2345_6789, 512, TrbType::Normal);
        assert_eq!(trb.bpl, 0x2345_6789);
        assert_eq!(trb.bph, 1);
        assert_eq!(trb.buffer(), 0x1_2345_6789);
        assert_eq!(trb.residual(), 512);
        assert_eq!(trb.status(), TRB_STATUS_OK);
        assert_eq!(trb.trb_type(), Some(TrbType::Normal));
        assert!(trb.hwo());
        assert_eq!(
            trb.ctrl & (TRB_CTRL_LST | TRB_CTRL_IOC),
            TRB_CTRL_LST | TRB_CTRL_IOC
        );
        assert_eq!(trb.ctrl & TRB_CTRL_ISP_IMI, TRB_CTRL_ISP_IMI);
        let bytes = trb.encode();
        assert_eq!(&bytes[0..4], &[0x89, 0x67, 0x45, 0x23]);
        assert_eq!(&bytes[4..8], &[0x01, 0x00, 0x00, 0x00]);
        assert_eq!(&bytes[8..12], &[0x00, 0x02, 0x00, 0x00]);
        assert_eq!(Trb::decode(&bytes), trb);
    }

    #[test]
    fn setup_and_control_types() {
        for (ty, bits) in [
            (TrbType::ControlSetup, 2 << 4),
            (TrbType::ControlStatus2, 3 << 4),
            (TrbType::ControlStatus3, 4 << 4),
            (TrbType::ControlData, 5 << 4),
            (TrbType::Link, 8 << 4),
        ] {
            let trb = Trb::new(0x1000, 8, ty);
            assert_eq!(trb.ctrl & 0x3f0, bits);
            assert_eq!(trb.trb_type(), Some(ty));
        }
        assert_eq!(TrbType::from_code(0), None);
        assert_eq!(TrbType::from_code(9), None);
    }

    #[test]
    fn completion_status_and_residual_decode() {
        let mut trb = Trb::new(0x9000_0000, 64, TrbType::ControlData);
        trb.ctrl &= !TRB_CTRL_HWO;
        trb.size = (u32::from(TRB_STATUS_SETUP_PENDING) << 28) | 57;
        let decoded = Trb::decode(&trb.encode());
        assert!(!decoded.hwo());
        assert_eq!(decoded.status(), TRB_STATUS_SETUP_PENDING);
        assert_eq!(decoded.residual(), 57);
    }
}
