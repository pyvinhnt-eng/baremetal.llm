//! FocalTech FT3658U touchscreen (Xiaomi POCO F3 / `alioth`).
//!
//! Hardware facts (verified read-only on the physical device and from the
//! vendor DTB, see `docs/input.md`):
//!
//! * controller: FocalTech FT3658U, chip id `0x5652`, on SPI (`spi1.0`)
//! * SPI: Qualcomm GENI SE4 at `0x0099_0000`, chip select 0, mode 0, 6 MHz
//! * reset: TLMM GPIO 33 (active high pulse, driver drives low then high)
//! * interrupt: TLMM GPIO 39, level/falling (not used by this polled driver)
//! * supplies: PM8150A L10 3.0 V (`vdd`), PM8150A L1 1.8 V (`vcc_i2c`)
//! * controller resolution: 8640 x 19200, up to 10 contacts
//!
//! The FTS SPI protocol is a 4-byte command header, three dummy bytes, then
//! the payload; reads append a little-endian CRC-16/KERMIT. A status byte
//! (`rx[3]`) with bits 7 or 5 set means the transfer failed. Reads of
//! register `0x01` return a 63-byte touch report (10 contacts x 6 bytes + 3
//! header bytes). Point `i` starts at report byte `2 + 6*i`; bits are packed
//! exactly as documented in `docs/input.md`.
//!
//! Firmware: the vendor kernel queues an *optional* firmware upgrade from a
//! proprietary blob. Normal operation uses the firmware programmed in the
//! panel's flash, so this driver does not upload firmware; see
//! `docs/input.md` for what a vendor-firmware path would require.

use platform_api::{InputEvent, TouchPhase};

use touch_transform::TouchTransform;

const REG_TOUCH_REPORT: u8 = 0x01;
const REG_CHIP_ID: u8 = 0xA3;
const REG_CHIP_ID2: u8 = 0x9F;
const REG_FW_VERSION: u8 = 0xA6;
const CHIP_ID: u16 = 0x5652;

const SPI_READ: u8 = 0x80 | 0x20; // read + CRC enabled
const SPI_DUMMY: usize = 3;
const FDATA_OFFSET: usize = 4 + SPI_DUMMY;
const MAX_FRAME: usize = FDATA_OFFSET + 63 + 2;
const REPORT_LEN: usize = 63;
const RETRIES: usize = 3;
const MAX_POINTS: usize = 10;

/// SPI/I2C transport used by the controller driver.
pub trait SpiBus {
    /// Full-duplex transfer; `tx.len() == rx.len()`. The bus implementation
    /// owns chip-select handling, must be configured for SPI mode 0, and must
    /// leave chip select high for at least 150 us (the FTS inter-frame delay)
    /// before returning.
    fn transfer(&mut self, tx: &[u8], rx: &mut [u8]) -> Result<(), BusError>;
}

/// Microsecond delay source used for the reset and chip-id polling sequence.
pub trait Delay {
    fn delay_us(&mut self, us: u32);
}

/// Controller reset line.
pub trait ResetPin {
    /// `true` drives reset high (de-asserted), `false` drives it low.
    fn set_reset(&mut self, high: bool) -> Result<(), BusError>;
}

/// Bus/protocol failures. `Timeout` means the controller did not report a
/// valid chip id within the bounded init window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BusError {
    Io,
    Protocol,
    Crc,
    Timeout,
    InvalidReport,
}

/// One contact decoded from a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchPoint {
    pub id: u8,
    /// 0 = down, 1 = up, 2 = contact (move).
    pub event: u8,
    pub x: u16,
    pub y: u16,
    pub area: u8,
}

const ZERO_POINT: TouchPoint = TouchPoint {
    id: 0,
    event: 0,
    x: 0,
    y: 0,
    area: 0,
};

/// Decoded touch report. Only the first `len` entries are valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub points: [TouchPoint; MAX_POINTS],
    pub len: usize,
}

impl Report {
    pub const fn new() -> Self {
        Self {
            points: [ZERO_POINT; MAX_POINTS],
            len: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the point with tracking id 0, if present.
    pub fn primary(&self) -> Option<TouchPoint> {
        self.points[..self.len].iter().copied().find(|p| p.id == 0)
    }
}

impl Default for Report {
    fn default() -> Self {
        Self::new()
    }
}

/// Chip identity read during init.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChipInfo {
    pub chip_id: u16,
    /// Firmware version register `0xA6`; `None` if that read failed.
    pub fw_version: Option<u8>,
}

/// Polled FT3658U driver. Holds its own transfer buffers (no allocation).
#[derive(Debug)]
pub struct Ft3658u {
    tx: [u8; MAX_FRAME],
    rx: [u8; MAX_FRAME],
    primary_down: bool,
    last_x: u32,
    last_y: u32,
    id_trace: IdTrace,
}

/// Raw chip-id register results of the last [`Ft3658u::init`], for
/// bring-up diagnostics (a bus error and a wrong id look the same otherwise).
pub type IdTrace = [Option<(Result<u8, BusError>, Result<u8, BusError>)>; 5];

impl Default for Ft3658u {
    fn default() -> Self {
        Self::new()
    }
}

impl Ft3658u {
    pub const fn new() -> Self {
        Self {
            tx: [0; MAX_FRAME],
            rx: [0; MAX_FRAME],
            primary_down: false,
            last_x: 0,
            last_y: 0,
            id_trace: [None; 5],
        }
    }

    /// First bytes received in the most recent SPI frame (bring-up aid).
    pub fn last_rx(&self) -> [u8; 16] {
        let mut out = [0u8; 16];
        out.copy_from_slice(&self.rx[..16]);
        out
    }

    /// Chip-id reads from the last [`Self::init`] attempt.
    pub const fn id_trace(&self) -> &IdTrace {
        &self.id_trace
    }

    fn transfer_frame<B: SpiBus>(&mut self, bus: &mut B, len: usize) -> Result<(), BusError> {
        if len == 0 || len > MAX_FRAME {
            return Err(BusError::Io);
        }
        self.rx[..len].fill(0);
        bus.transfer(&self.tx[..len], &mut self.rx[..len])?;
        if self.rx[3] & 0xA0 != 0 {
            return Err(BusError::Protocol);
        }
        Ok(())
    }

    fn read_raw<B: SpiBus>(
        &mut self,
        bus: &mut B,
        addr: u8,
        data: &mut [u8],
    ) -> Result<(), BusError> {
        let len = data.len();
        let frame = FDATA_OFFSET + len + 2;
        if data.is_empty() || frame > MAX_FRAME {
            return Err(BusError::Io);
        }
        let mut last = BusError::Io;
        for _ in 0..RETRIES {
            self.tx[..frame].fill(0);
            self.tx[0] = addr;
            self.tx[1] = SPI_READ;
            self.tx[2] = (len >> 8) as u8;
            self.tx[3] = len as u8;
            if self.transfer_frame(bus, frame).is_err() {
                last = BusError::Protocol;
                continue;
            }
            let payload = &self.rx[FDATA_OFFSET..FDATA_OFFSET + len];
            let crc_calc = crc_kermit(payload);
            let crc_read =
                u16::from_le_bytes([self.rx[FDATA_OFFSET + len], self.rx[FDATA_OFFSET + len + 1]]);
            if crc_calc != crc_read {
                last = BusError::Crc;
                continue;
            }
            data.copy_from_slice(payload);
            return Ok(());
        }
        Err(last)
    }

    fn read_reg<B: SpiBus>(&mut self, bus: &mut B, addr: u8) -> Result<u8, BusError> {
        let mut value = [0u8; 1];
        self.read_raw(bus, addr, &mut value)?;
        Ok(value[0])
    }

    /// Bounded initialisation: reset pulse, 200 ms boot delay, then poll the
    /// chip-id registers `0xA3`/`0x9F` for up to 1 s (vendor timing).
    pub fn init<B: SpiBus, R: ResetPin, D: Delay>(
        &mut self,
        bus: &mut B,
        reset: &mut R,
        delay: &mut D,
    ) -> Result<ChipInfo, BusError> {
        reset.set_reset(false)?;
        delay.delay_us(1_000);
        reset.set_reset(true)?;
        delay.delay_us(200_000);

        let mut id = 0u16;
        self.id_trace = [None; 5];
        for attempt in 0..5 {
            let high_read = self.read_reg(bus, REG_CHIP_ID);
            let low_read = self.read_reg(bus, REG_CHIP_ID2);
            self.id_trace[attempt] = Some((high_read, low_read));
            let high = high_read.unwrap_or(0);
            let low = low_read.unwrap_or(0);
            id = ((high as u16) << 8) | low as u16;
            if id == CHIP_ID {
                break;
            }
            delay.delay_us(200_000);
        }
        if id != CHIP_ID {
            return Err(BusError::Timeout);
        }
        let fw_version = self.read_reg(bus, REG_FW_VERSION).ok();
        Ok(ChipInfo {
            chip_id: id,
            fw_version,
        })
    }

    /// Reads and decodes one 63-byte touch report.
    pub fn read_report<B: SpiBus>(&mut self, bus: &mut B) -> Result<Report, BusError> {
        let mut raw = [0u8; REPORT_LEN];
        self.read_raw(bus, REG_TOUCH_REPORT, &mut raw)?;
        parse_report(&raw)
    }

    /// Reads one report and emits primary-slot `InputEvent`s.
    ///
    /// Slot 0 only: the point with tracking id 0 drives Down/Move/Up. If the
    /// id-0 point disappears while pressed, an Up is synthesised, matching the
    /// vendor protocol-B slot release. Other contact ids are decoded but not
    /// reported to the UI.
    pub fn poll<B: SpiBus>(
        &mut self,
        bus: &mut B,
        transform: &TouchTransform,
        slot: u8,
        t_ns: u64,
        sink: &mut dyn FnMut(InputEvent),
    ) -> Result<usize, BusError> {
        let report = self.read_report(bus)?;
        match report.primary() {
            Some(p) if p.event == 1 => {
                if self.primary_down {
                    self.primary_down = false;
                    sink(InputEvent::Touch {
                        slot,
                        phase: TouchPhase::Up,
                        x: self.last_x,
                        y: self.last_y,
                        t_ns,
                    });
                    return Ok(1);
                }
                Ok(0)
            }
            Some(p) => {
                let (x, y) = transform.map_u32(p.x as u32, p.y as u32);
                if !self.primary_down {
                    self.primary_down = true;
                    self.last_x = x;
                    self.last_y = y;
                    sink(InputEvent::Touch {
                        slot,
                        phase: TouchPhase::Down,
                        x,
                        y,
                        t_ns,
                    });
                    Ok(1)
                } else if x != self.last_x || y != self.last_y {
                    self.last_x = x;
                    self.last_y = y;
                    sink(InputEvent::Touch {
                        slot,
                        phase: TouchPhase::Move,
                        x,
                        y,
                        t_ns,
                    });
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            None => {
                if self.primary_down {
                    self.primary_down = false;
                    sink(InputEvent::Touch {
                        slot,
                        phase: TouchPhase::Up,
                        x: self.last_x,
                        y: self.last_y,
                        t_ns,
                    });
                    return Ok(1);
                }
                Ok(0)
            }
        }
    }

    /// True while the primary contact is pressed.
    pub fn primary_down(&self) -> bool {
        self.primary_down
    }
}

/// CRC-16/KERMIT (poly 0x8408 reflected, init 0xFFFF) used by FTS reads.
pub fn crc_kermit(data: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    for &byte in data {
        crc ^= byte as u16;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0x8408;
            } else {
                crc >>= 1;
            }
        }
    }
    crc
}

/// Decodes the 63-byte report layout (point `i` at byte `2 + 6*i`).
pub fn parse_report(data: &[u8]) -> Result<Report, BusError> {
    if data.len() < REPORT_LEN {
        return Err(BusError::InvalidReport);
    }
    let count = (data[1] & 0x0F) as usize;
    if count == 0 {
        return Ok(Report::new());
    }
    if count == 0x0F
        && data[1] == 0xFF
        && data[2] == 0xFF
        && data[3] == 0xFF
        && data[4] == 0xFF
        && data[5] == 0xFF
        && data[6] == 0xFF
    {
        // Vendor recovery sentinel (panel lost its state).
        return Err(BusError::Protocol);
    }
    if count > MAX_POINTS {
        return Err(BusError::InvalidReport);
    }
    let mut report = Report::new();
    for i in 0..count {
        let base = 2 + 6 * i;
        if base + 6 > data.len() {
            return Err(BusError::InvalidReport);
        }
        let p = &data[base..base + 6];
        let id = p[2] >> 4;
        if id as usize >= MAX_POINTS {
            break;
        }
        let x = ((p[0] & 0x0F) as u16) << 11 | (p[1] as u16) << 3 | ((p[4] & 0xE0) as u16) >> 5;
        let y = ((p[2] & 0x0F) as u16) << 11 | (p[3] as u16) << 3 | ((p[4] & 0x1C) as u16) >> 2;
        report.points[report.len] = TouchPoint {
            id,
            event: p[0] >> 6,
            x,
            y,
            area: p[5] >> 4,
        };
        report.len += 1;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::*;
    use crate::virtio_input::alioth_transform;

    struct MockBus {
        chip_high: u8,
        chip_low: u8,
        fw: u8,
        report: [u8; REPORT_LEN],
        written: Vec<(u8, u8)>,
        fail_crc_once: bool,
    }

    impl Default for MockBus {
        fn default() -> Self {
            Self {
                chip_high: 0,
                chip_low: 0,
                fw: 0,
                report: [0; REPORT_LEN],
                written: Vec::new(),
                fail_crc_once: false,
            }
        }
    }

    impl SpiBus for MockBus {
        fn transfer(&mut self, tx: &[u8], rx: &mut [u8]) -> Result<(), BusError> {
            for b in rx.iter_mut() {
                *b = 0;
            }
            let addr = tx[0];
            let read = tx[1] & 0x80 != 0;
            let len = ((tx[2] as usize) << 8) | tx[3] as usize;
            if read {
                let mut payload = std::vec![0u8; len];
                match addr {
                    REG_CHIP_ID => payload[0] = self.chip_high,
                    REG_CHIP_ID2 => payload[0] = self.chip_low,
                    REG_FW_VERSION => payload[0] = self.fw,
                    REG_TOUCH_REPORT => payload.copy_from_slice(&self.report[..len]),
                    _ => {}
                }
                rx[FDATA_OFFSET..FDATA_OFFSET + len].copy_from_slice(&payload);
                let mut crc = crc_kermit(&payload);
                if self.fail_crc_once {
                    crc ^= 0xFFFF;
                    self.fail_crc_once = false;
                }
                rx[FDATA_OFFSET + len..FDATA_OFFSET + len + 2].copy_from_slice(&crc.to_le_bytes());
            } else {
                let data = &tx[FDATA_OFFSET..FDATA_OFFSET + len];
                self.written.push((addr, data[0]));
            }
            Ok(())
        }
    }

    #[derive(Default)]
    struct MockDelay {
        total_us: u32,
    }

    impl Delay for MockDelay {
        fn delay_us(&mut self, us: u32) {
            self.total_us = self.total_us.saturating_add(us);
        }
    }

    #[derive(Default)]
    struct MockReset {
        high: bool,
        transitions: u32,
    }

    impl ResetPin for MockReset {
        fn set_reset(&mut self, high: bool) -> Result<(), BusError> {
            self.high = high;
            self.transitions += 1;
            Ok(())
        }
    }

    fn report(count: u8, points: &[(u8, u8, u16, u16)]) -> [u8; REPORT_LEN] {
        let mut d = [0u8; REPORT_LEN];
        d[1] = count & 0x0F;
        for (i, &(id, event, x, y)) in points.iter().enumerate() {
            let base = 2 + 6 * i;
            d[base] = (event << 6) | (((x >> 11) & 0x0F) as u8);
            d[base + 1] = (x >> 3) as u8;
            d[base + 2] = (id << 4) | (((y >> 11) & 0x0F) as u8);
            d[base + 3] = (y >> 3) as u8;
            d[base + 4] = (((x & 7) as u8) << 5) | (((y & 7) as u8) << 2) | 3;
            d[base + 5] = 0x90;
        }
        d
    }

    fn good_bus() -> MockBus {
        MockBus {
            chip_high: 0x56,
            chip_low: 0x52,
            fw: 0x42,
            ..MockBus::default()
        }
    }

    #[test]
    fn init_pulses_reset_and_reads_chip_id() {
        let mut bus = good_bus();
        let mut reset = MockReset::default();
        let mut ft = Ft3658u::new();
        let mut delay = MockDelay::default();
        let info = ft.init(&mut bus, &mut reset, &mut delay).unwrap();
        assert_eq!(info.chip_id, 0x5652);
        assert_eq!(info.fw_version, Some(0x42));
        assert_eq!(reset.transitions, 2);
        assert!(reset.high);
        assert!(delay.total_us >= 201_000);
    }

    #[test]
    fn init_times_out_on_wrong_chip() {
        let mut bus = goodness_bad();
        let mut reset = MockReset::default();
        let mut ft = Ft3658u::new();
        let mut delay = MockDelay::default();
        assert_eq!(
            ft.init(&mut bus, &mut reset, &mut delay),
            Err(BusError::Timeout)
        );
        assert_eq!(bus.written.len(), 0);
    }

    fn goodness_bad() -> MockBus {
        MockBus {
            chip_high: 0x00,
            chip_low: 0x00,
            ..MockBus::default()
        }
    }

    #[test]
    fn read_report_decodes_coordinates_and_events() {
        let mut bus = good_bus();
        bus.report = report(1, &[(0, 0, 4320, 9600)]);
        let mut ft = Ft3658u::new();
        let r = ft.read_report(&mut bus).unwrap();
        assert_eq!(r.len, 1);
        assert_eq!(
            r.points[0],
            TouchPoint {
                id: 0,
                event: 0,
                x: 4320,
                y: 9600,
                area: 9
            }
        );
    }

    #[test]
    fn poll_emits_down_move_up_for_primary_only() {
        let mut bus = good_bus();
        let transform = alioth_transform(1080, 2400);
        let mut ft = Ft3658u::new();
        let mut out: Vec<InputEvent> = Vec::new();
        let mut sink = |ev| out.push(ev);

        bus.report = report(2, &[(0, 0, 4320, 9600), (1, 0, 100, 200)]);
        assert_eq!(ft.poll(&mut bus, &transform, 0, 10, &mut sink), Ok(1));
        bus.report = report(2, &[(0, 2, 4400, 9700), (1, 2, 100, 200)]);
        assert_eq!(ft.poll(&mut bus, &transform, 0, 20, &mut sink), Ok(1));
        bus.report = report(1, &[(1, 2, 100, 200)]);
        assert_eq!(ft.poll(&mut bus, &transform, 0, 30, &mut sink), Ok(1));
        bus.report = report(1, &[(0, 1, 4400, 9700)]);
        assert_eq!(ft.poll(&mut bus, &transform, 0, 40, &mut sink), Ok(0));
        assert!(!ft.primary_down());

        assert_eq!(out.len(), 3);
        assert!(matches!(
            out[0],
            InputEvent::Touch {
                phase: TouchPhase::Down,
                x: 540,
                y: 1200,
                ..
            }
        ));
        assert!(matches!(
            out[1],
            InputEvent::Touch {
                phase: TouchPhase::Move,
                x: 550,
                y: 1212,
                ..
            }
        ));
        assert!(matches!(
            out[2],
            InputEvent::Touch {
                phase: TouchPhase::Up,
                x: 550,
                y: 1212,
                ..
            }
        ));
    }

    #[test]
    fn crc_failure_is_retried() {
        let mut bus = good_bus();
        bus.report = report(1, &[(0, 0, 1, 1)]);
        bus.fail_crc_once = true;
        let mut ft = Ft3658u::new();
        assert_eq!(ft.read_report(&mut bus).unwrap().len, 1);
    }

    #[test]
    fn empty_and_invalid_reports() {
        let mut bus = good_bus();
        bus.report = report(0, &[]);
        let mut ft = Ft3658u::new();
        assert!(ft.read_report(&mut bus).unwrap().is_empty());
        assert!(parse_report(&[0; 63]).is_ok());
        assert_eq!(
            parse_report(&[0; REPORT_LEN - 1]),
            Err(BusError::InvalidReport)
        );
        let mut bad = [0u8; REPORT_LEN];
        bad[1] = 0xFF;
        bad[2..7].fill(0xFF);
        assert_eq!(parse_report(&bad), Err(BusError::Protocol));
        let mut too_many = [0u8; REPORT_LEN];
        too_many[1] = 0x0C;
        assert_eq!(parse_report(&too_many), Err(BusError::InvalidReport));
    }

    #[test]
    fn crc_kermit_matches_reference_vector() {
        // Vendor FTS CRC (KERMIT polynomial, init 0xFFFF) of "123456789".
        assert_eq!(crc_kermit(b"123456789"), 0x6f91);
    }
    #[test]
    fn parse_multi_finger_report_keeps_all_points_and_ids() {
        let d = report(3, &[(0, 0, 100, 200), (1, 2, 8639, 19199), (4, 0, 0, 0)]);
        let r = parse_report(&d).unwrap();
        assert_eq!(r.len, 3);
        assert_eq!((r.points[1].id, r.points[1].event), (1, 2));
        assert_eq!((r.points[1].x, r.points[1].y), (8639, 19199));
        assert_eq!(r.points[2].id, 4);
        assert_eq!(r.primary().unwrap().id, 0);
    }

    #[test]
    fn parse_release_event_and_primary_missing() {
        let d = report(1, &[(0, 1, 50, 60)]);
        let r = parse_report(&d).unwrap();
        assert_eq!(r.primary().unwrap().event, 1);
        let d = report(1, &[(2, 0, 50, 60)]);
        assert!(parse_report(&d).unwrap().primary().is_none());
    }

    #[test]
    fn parse_malformed_reports_never_panic() {
        for len in 0..REPORT_LEN {
            assert_eq!(
                parse_report(&std::vec![0xA5u8; len]),
                Err(BusError::InvalidReport)
            );
        }
        // Every possible count nibble with garbage payload: Ok or Err, no panic.
        for count in 0..=0x0Fu8 {
            let mut d = [0x5Au8; REPORT_LEN];
            d[1] = count;
            let _ = parse_report(&d);
        }
        // Too many contacts.
        let mut d = [0u8; REPORT_LEN];
        d[1] = 0x0B;
        assert_eq!(parse_report(&d), Err(BusError::InvalidReport));
        // Out-of-range contact id stops decoding instead of indexing past it.
        let mut d = report(2, &[(0, 0, 1, 1), (0, 0, 2, 2)]);
        d[2 + 6 + 2] = 0xF0;
        assert_eq!(parse_report(&d).unwrap().len, 1);
    }

    #[test]
    fn persistent_crc_failure_is_an_error() {
        struct AlwaysBad;
        impl SpiBus for AlwaysBad {
            fn transfer(&mut self, _tx: &[u8], rx: &mut [u8]) -> Result<(), BusError> {
                rx.fill(0x11);
                Ok(())
            }
        }
        let mut ft = Ft3658u::new();
        assert!(ft.read_report(&mut AlwaysBad).is_err());
    }

    #[test]
    fn portrait_transform_edges_corners_and_clamping() {
        let t = alioth_transform(1080, 2400);
        assert_eq!(t.map_u32(0, 0), (0, 0));
        assert_eq!(t.map_u32(8639, 0), (1079, 0));
        assert_eq!(t.map_u32(0, 19199), (0, 2399));
        assert_eq!(t.map_u32(8639, 19199), (1079, 2399));
        // Centre and out-of-range inputs stay inside the framebuffer.
        assert_eq!(t.map_u32(4320, 9600), (540, 1200));
        assert_eq!(t.map_u32(u32::MAX, u32::MAX), (1079, 2399));
        // 12-bit-wide field maximum from the report decoder (65535 >> ...).
        let (x, y) = t.map_u32(0xFFFF, 0xFFFF);
        assert!(x < 1080 && y < 2400);
    }

    #[test]
    fn end_to_end_mock_spi_to_queue_to_tui_tap() {
        use tui::input::{EventQueue, Gesture, GestureConfig, GestureRecognizer};

        let mut bus = good_bus();
        let transform = alioth_transform(1080, 2400);
        let mut ft = Ft3658u::new();
        let mut q: EventQueue<16> = EventQueue::new();
        let mut rec = GestureRecognizer::new(GestureConfig::DEFAULT);

        // Finger down at the panel centre, then release 50 ms later.
        let frames: [(u64, [u8; REPORT_LEN]); 3] = [
            (1_000_000, report(1, &[(0, 0, 4320, 9600)])),
            (30_000_000, report(1, &[(0, 2, 4320, 9600)])),
            (50_000_000, report(0, &[])),
        ];
        for (t, frame) in frames {
            bus.report = frame;
            let mut sink = |ev| {
                q.push(ev);
            };
            ft.poll(&mut bus, &transform, 0, t, &mut sink).unwrap();
        }
        let mut gestures: Vec<Gesture> = Vec::new();
        while let Some(ev) = q.pop() {
            if let Some(g) = rec.handle(ev) {
                gestures.push(g);
            }
        }
        assert_eq!(gestures, std::vec![Gesture::Tap { x: 540, y: 1200 }]);
    }

    #[test]
    fn end_to_end_drag_with_second_finger_ignored() {
        use tui::input::{EventQueue, Gesture, GestureConfig, GestureRecognizer};

        let mut bus = good_bus();
        let transform = alioth_transform(1080, 2400);
        let mut ft = Ft3658u::new();
        let mut q: EventQueue<16> = EventQueue::new();
        let mut rec = GestureRecognizer::new(GestureConfig::DEFAULT);
        let step = 10_000_000u64;
        let mut t = 0;
        for y in [9600u16, 10400, 11200, 12000] {
            t += step;
            bus.report = report(2, &[(0, 2, 4320, y), (1, 2, 100, 100)]);
            ft.poll(&mut bus, &transform, 0, t, &mut |ev| {
                q.push(ev);
            })
            .unwrap();
        }
        bus.report = report(0, &[]);
        ft.poll(&mut bus, &transform, 0, t + step, &mut |ev| {
            q.push(ev);
        })
        .unwrap();
        let mut got_drag = false;
        let mut ended = false;
        while let Some(ev) = q.pop() {
            match rec.handle(ev) {
                Some(Gesture::Drag { dy, .. }) => {
                    assert!(dy > 0);
                    got_drag = true;
                }
                Some(Gesture::DragEnd) => ended = true,
                _ => {}
            }
        }
        assert!(got_drag && ended);
    }
}
