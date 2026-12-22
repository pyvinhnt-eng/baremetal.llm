//! USB setup-packet parsing and request classification (USB 2.0 §9.3).

/// Standard 8-byte setup packet (little-endian fields).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetupPacket {
    pub bm_request_type: u8,
    pub b_request: u8,
    pub w_value: u16,
    pub w_index: u16,
    pub w_length: u16,
}

/// `wIndex` recipients / `bRequestType` bits.
pub const RECIPIENT_DEVICE: u8 = 0;
pub const RECIPIENT_INTERFACE: u8 = 1;
pub const RECIPIENT_ENDPOINT: u8 = 2;

/// `bRequestType` type field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestType {
    Standard,
    Class,
    Vendor,
    Reserved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recipient {
    Device,
    Interface,
    Endpoint,
    Other,
}

impl SetupPacket {
    /// Parse the 8-byte setup packet delivered on EP0.
    pub const fn parse(bytes: &[u8; 8]) -> Self {
        Self {
            bm_request_type: bytes[0],
            b_request: bytes[1],
            w_value: u16::from_le_bytes([bytes[2], bytes[3]]),
            w_index: u16::from_le_bytes([bytes[4], bytes[5]]),
            w_length: u16::from_le_bytes([bytes[6], bytes[7]]),
        }
    }

    /// Serialize back to the 8-byte wire form.
    pub const fn to_bytes(&self) -> [u8; 8] {
        let v = self.w_value.to_le_bytes();
        let i = self.w_index.to_le_bytes();
        let l = self.w_length.to_le_bytes();
        [
            self.bm_request_type,
            self.b_request,
            v[0],
            v[1],
            i[0],
            i[1],
            l[0],
            l[1],
        ]
    }

    /// DATA phase direction: `true` = device-to-host (IN).
    pub const fn is_in(&self) -> bool {
        self.bm_request_type & 0x80 != 0
    }

    /// `bRequestType` bits [6:5].
    pub const fn request_type(&self) -> RequestType {
        match (self.bm_request_type >> 5) & 0x03 {
            0 => RequestType::Standard,
            1 => RequestType::Class,
            2 => RequestType::Vendor,
            _ => RequestType::Reserved,
        }
    }

    /// `bRequestType` bits [4:0].
    pub const fn recipient(&self) -> Recipient {
        match self.bm_request_type & 0x1f {
            RECIPIENT_DEVICE => Recipient::Device,
            RECIPIENT_INTERFACE => Recipient::Interface,
            RECIPIENT_ENDPOINT => Recipient::Endpoint,
            _ => Recipient::Other,
        }
    }

    /// Descriptor type for `GET_DESCRIPTOR` (`wValue` high byte).
    pub const fn descriptor_type(&self) -> u8 {
        (self.w_value >> 8) as u8
    }

    /// Descriptor index for `GET_DESCRIPTOR` (`wValue` low byte).
    pub const fn descriptor_index(&self) -> u8 {
        (self.w_value & 0xff) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_round_trip_little_endian() {
        let raw = [0x80, 0x06, 0x00, 0x01, 0x00, 0x00, 0x12, 0x00];
        let p = SetupPacket::parse(&raw);
        assert_eq!(p.bm_request_type, 0x80);
        assert_eq!(p.b_request, 0x06);
        assert_eq!(p.w_value, 0x0100);
        assert_eq!(p.w_index, 0);
        assert_eq!(p.w_length, 18);
        assert_eq!(p.to_bytes(), raw);
        assert!(p.is_in());
        assert_eq!(p.request_type(), RequestType::Standard);
        assert_eq!(p.recipient(), Recipient::Device);
        assert_eq!(p.descriptor_type(), 1);
        assert_eq!(p.descriptor_index(), 0);
    }

    #[test]
    fn class_and_recipient_bits() {
        let p = SetupPacket::parse(&[0x21, 0x20, 0, 0, 0, 0, 7, 0]);
        assert!(!p.is_in());
        assert_eq!(p.request_type(), RequestType::Class);
        assert_eq!(p.recipient(), Recipient::Interface);
        let p = SetupPacket::parse(&[0x02, 0x01, 0, 0, 0x82, 0, 0, 0]);
        assert_eq!(p.recipient(), Recipient::Endpoint);
        let p = SetupPacket::parse(&[0x7f, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(p.request_type(), RequestType::Reserved);
        assert_eq!(p.recipient(), Recipient::Other);
    }
}
