//! DWC3 event-buffer entry decoding.
//!
//! Each event is one little-endian 32-bit word in the event ring (4-byte
//! stride; the 12-byte vendor/device-test events are not expected in our
//! device-mode path). Bit layouts follow the public Synopsys DWC3 databook
//! fields as reflected in the Linux/U-Boot `dwc3_event_{type,devt,depevt}`
//! unions (documentation only, see `docs/provenance.md`).

/// Device event codes (`bits [11:8]` when bit 0 is set and bits [7:1] are 0).
pub const DEV_DISCONNECT: u8 = 0;
pub const DEV_USB_RESET: u8 = 1;
pub const DEV_CONNECT_DONE: u8 = 2;
pub const DEV_LINK_STATUS_CHANGE: u8 = 3;
pub const DEV_WAKEUP: u8 = 4;
pub const DEV_SUSPEND: u8 = 6;
pub const DEV_SOF: u8 = 7;
pub const DEV_ERRATIC_ERROR: u8 = 9;
pub const DEV_CMD_COMPLETE: u8 = 10;
pub const DEV_OVERFLOW: u8 = 11;
pub const DEV_VENDOR_TEST: u8 = 12;

/// Endpoint event codes (`bits [9:6]`).
pub const EP_XFER_COMPLETE: u8 = 0x01;
pub const EP_XFER_IN_PROGRESS: u8 = 0x02;
pub const EP_XFER_NOT_READY: u8 = 0x03;
pub const EP_RX_TX_FIFO: u8 = 0x04;
pub const EP_STREAM: u8 = 0x06;
pub const EP_CMD_COMPLETE: u8 = 0x07;

/// Status bits within `XferComplete`.
pub const EP_STATUS_BUS_ERROR: u8 = 1 << 0;
pub const EP_STATUS_SHORT: u8 = 1 << 1;
pub const EP_STATUS_IOC: u8 = 1 << 2;
pub const EP_STATUS_LST: u8 = 1 << 3;

/// Control-only status values within `XferNotReady`.
pub const EP_STATUS_CONTROL_DATA: u8 = 1;
pub const EP_STATUS_CONTROL_STATUS: u8 = 2;
pub const EP_STATUS_TRANSFER_ACTIVE: u8 = 1 << 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceEventKind {
    Disconnect,
    Reset,
    ConnectDone,
    LinkStatusChange,
    Wakeup,
    Suspend,
    Sof,
    ErraticError,
    CmdComplete,
    Overflow,
    VendorTest,
    Unknown(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceEvent {
    pub kind: DeviceEventKind,
    pub info: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointEventKind {
    XferComplete,
    XferInProgress,
    XferNotReady,
    RxTxFifo,
    Stream,
    EpCmdComplete,
    Unknown(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndpointEvent {
    /// Physical endpoint index 0..31.
    pub endpoint: u8,
    pub kind: EndpointEventKind,
    pub status: u8,
    pub parameters: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Device(DeviceEvent),
    Endpoint(EndpointEvent),
    /// Raw word that did not match a device or endpoint event layout.
    Unknown(u32),
}

impl Event {
    /// Decode one 32-bit event word from the event ring.
    pub fn decode(raw: u32) -> Self {
        if raw & 1 != 0 {
            // Device event: bit 0 = 1, bits [7:1] = 0, bits [11:8] = event code.
            if (raw >> 1) & 0x7f != 0 {
                return Event::Unknown(raw);
            }
            let code = ((raw >> 8) & 0x0f) as u8;
            let kind = match code {
                DEV_DISCONNECT => DeviceEventKind::Disconnect,
                DEV_USB_RESET => DeviceEventKind::Reset,
                DEV_CONNECT_DONE => DeviceEventKind::ConnectDone,
                DEV_LINK_STATUS_CHANGE => DeviceEventKind::LinkStatusChange,
                DEV_WAKEUP => DeviceEventKind::Wakeup,
                DEV_SUSPEND => DeviceEventKind::Suspend,
                DEV_SOF => DeviceEventKind::Sof,
                DEV_ERRATIC_ERROR => DeviceEventKind::ErraticError,
                DEV_CMD_COMPLETE => DeviceEventKind::CmdComplete,
                DEV_OVERFLOW => DeviceEventKind::Overflow,
                DEV_VENDOR_TEST => DeviceEventKind::VendorTest,
                other => DeviceEventKind::Unknown(other),
            };
            Event::Device(DeviceEvent {
                kind,
                info: ((raw >> 16) & 0x1ff) as u16,
            })
        } else {
            let endpoint = ((raw >> 1) & 0x1f) as u8;
            let code = ((raw >> 6) & 0x0f) as u8;
            let kind = match code {
                EP_XFER_COMPLETE => EndpointEventKind::XferComplete,
                EP_XFER_IN_PROGRESS => EndpointEventKind::XferInProgress,
                EP_XFER_NOT_READY => EndpointEventKind::XferNotReady,
                EP_RX_TX_FIFO => EndpointEventKind::RxTxFifo,
                EP_STREAM => EndpointEventKind::Stream,
                EP_CMD_COMPLETE => EndpointEventKind::EpCmdComplete,
                other => EndpointEventKind::Unknown(other),
            };
            Event::Endpoint(EndpointEvent {
                endpoint,
                kind,
                status: ((raw >> 12) & 0x0f) as u8,
                parameters: ((raw >> 16) & 0xffff) as u16,
            })
        }
    }

    /// Encode the event back into its 32-bit ring form (useful for tests and
    /// synthetic event injection).
    pub fn encode(&self) -> u32 {
        match *self {
            Event::Device(dev) => {
                let code: u8 = match dev.kind {
                    DeviceEventKind::Disconnect => DEV_DISCONNECT,
                    DeviceEventKind::Reset => DEV_USB_RESET,
                    DeviceEventKind::ConnectDone => DEV_CONNECT_DONE,
                    DeviceEventKind::LinkStatusChange => DEV_LINK_STATUS_CHANGE,
                    DeviceEventKind::Wakeup => DEV_WAKEUP,
                    DeviceEventKind::Suspend => DEV_SUSPEND,
                    DeviceEventKind::Sof => DEV_SOF,
                    DeviceEventKind::ErraticError => DEV_ERRATIC_ERROR,
                    DeviceEventKind::CmdComplete => DEV_CMD_COMPLETE,
                    DeviceEventKind::Overflow => DEV_OVERFLOW,
                    DeviceEventKind::VendorTest => DEV_VENDOR_TEST,
                    DeviceEventKind::Unknown(c) => c,
                };
                1 | (u32::from(code) << 8) | (u32::from(dev.info & 0x1ff) << 16)
            }
            Event::Endpoint(ep) => {
                let code: u8 = match ep.kind {
                    EndpointEventKind::XferComplete => EP_XFER_COMPLETE,
                    EndpointEventKind::XferInProgress => EP_XFER_IN_PROGRESS,
                    EndpointEventKind::XferNotReady => EP_XFER_NOT_READY,
                    EndpointEventKind::RxTxFifo => EP_RX_TX_FIFO,
                    EndpointEventKind::Stream => EP_STREAM,
                    EndpointEventKind::EpCmdComplete => EP_CMD_COMPLETE,
                    EndpointEventKind::Unknown(c) => c,
                };
                (u32::from(ep.endpoint & 0x1f) << 1)
                    | (u32::from(code & 0x0f) << 6)
                    | (u32::from(ep.status & 0x0f) << 12)
                    | (u32::from(ep.parameters) << 16)
            }
            Event::Unknown(raw) => raw,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_reset_word() {
        // bit0=1, bits[7:1]=0, event code 1 at bits[11:8].
        let ev = Event::decode(0x0000_0101);
        assert_eq!(
            ev,
            Event::Device(DeviceEvent {
                kind: DeviceEventKind::Reset,
                info: 0,
            })
        );
        assert_eq!(ev.encode(), 0x0000_0101);
    }

    #[test]
    fn device_connect_done_with_info() {
        let raw = 1 | (2 << 8) | (0x12 << 16);
        let ev = Event::decode(raw);
        match ev {
            Event::Device(d) => {
                assert_eq!(d.kind, DeviceEventKind::ConnectDone);
                assert_eq!(d.info, 0x12);
            }
            _ => panic!("expected device event"),
        }
        assert_eq!(ev.encode(), raw);
    }

    #[test]
    fn endpoint_xfer_complete_word() {
        // ep1 << 1 = 2; event 1 << 6 = 0x40; status 0; no params.
        let raw = 0x0000_0042;
        let ev = Event::decode(raw);
        assert_eq!(
            ev,
            Event::Endpoint(EndpointEvent {
                endpoint: 1,
                kind: EndpointEventKind::XferComplete,
                status: 0,
                parameters: 0,
            })
        );
        assert_eq!(ev.encode(), raw);
    }

    #[test]
    fn endpoint_not_ready_status_and_params() {
        // ep0, event 3, status CONTROL_DATA(1), params 0xbeef.
        let raw = (3 << 6) | (1 << 12) | (0xbeef << 16);
        let ev = Event::decode(raw);
        match ev {
            Event::Endpoint(e) => {
                assert_eq!(e.endpoint, 0);
                assert_eq!(e.kind, EndpointEventKind::XferNotReady);
                assert_eq!(e.status, EP_STATUS_CONTROL_DATA);
                assert_eq!(e.parameters, 0xbeef);
            }
            _ => panic!("expected endpoint event"),
        }
        // Device event with non-zero bits[7:1] is malformed/unknown.
        assert_eq!(Event::decode(0x0000_0003), Event::Unknown(3));
    }

    #[test]
    fn endpoint_event_fields_round_trip() {
        let ev = Event::Endpoint(EndpointEvent {
            endpoint: 5,
            kind: EndpointEventKind::XferComplete,
            status: EP_STATUS_SHORT | EP_STATUS_IOC,
            parameters: 0x1234,
        });
        assert_eq!(Event::decode(ev.encode()), ev);
        assert_eq!(
            Event::decode(dev_raw(DEV_OVERFLOW, 0)),
            Event::Device(DeviceEvent {
                kind: DeviceEventKind::Overflow,
                info: 0,
            })
        );
    }

    fn dev_raw(code: u8, info: u16) -> u32 {
        1 | (u32::from(code) << 8) | (u32::from(info) << 16)
    }
}
