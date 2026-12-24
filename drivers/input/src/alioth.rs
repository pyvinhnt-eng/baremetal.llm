//! Xiaomi POCO F3 (`alioth`) touch wiring: FT3658U over GENI SPI and TLMM.
//!
//! This module glues the platform-independent controller driver to the
//! SM8250 GENI SPI master and TLMM GPIO driver. It deliberately does **not**
//! enable QUP clocks, interconnect votes, or the PM8150A L1/L10 regulators;
//! those are platform bring-up responsibilities (GCC + RPMh drivers, not yet
//! implemented). Without them the physical touch path cannot be brought out
//! of reset even though every register sequence here is implemented.
//!
//! The interrupt line (TLMM GPIO 39) is configured as a pulled-up input but
//! is not used: this driver polls the controller from the UI event loop.
//! `AliothTouch::new` also relies on `GeniSpi::new`'s read-only
//! `GENI_SER_M_CLK_CFG.SER_CLK_EN` check (H-H4): it refuses to start with
//! `AliothError::Geni(GeniError::ClockDisabled)` if the SE clock appears
//! disabled.

use sm8250::geni_spi::{
    Deadline, GeniError, GeniSpi, GeniSpiConfig, ALIOTH_QUPV3_0_WRAPPER_BASE, ALIOTH_SE4_BASE,
};
use sm8250::tlmm::TlmmPin;
use sm8250::tlmm::{GpioError, Pull, Tlmm, TLMM_BASE};

use crate::ft3658u::{BusError, ChipInfo, Delay, Ft3658u, ResetPin, SpiBus, TouchPoint};
use crate::virtio_input::alioth_transform;
use touch_transform::TouchTransform;

/// TLMM GPIO driving the touchscreen reset line (vendor DTB).
pub const RESET_GPIO: u32 = 33;
/// TLMM GPIO carrying the touchscreen interrupt (unused by polling).
pub const IRQ_GPIO: u32 = 39;
/// Controller resolution reported by the panel: 8640 x 19200.
pub const CONTROLLER_WIDTH: u32 = 8640;
pub const CONTROLLER_HEIGHT: u32 = 19200;
/// SPI signal pins (MISO/MOSI/CLK) on TLMM function `qup4`.
pub const SPI_PINS: [u32; 3] = [8, 9, 10];
/// SPI chip-select pin (function `qup4`, pull-up, 16 mA).
pub const CS_PIN: u32 = 11;
const TLMM_FUNC_QUP4: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliothError {
    Geni(GeniError),
    Gpio(GpioError),
}

impl From<GeniError> for AliothError {
    fn from(e: GeniError) -> Self {
        Self::Geni(e)
    }
}

impl From<GpioError> for AliothError {
    fn from(e: GpioError) -> Self {
        Self::Gpio(e)
    }
}

impl SpiBus for GeniSpi {
    fn transfer(&mut self, tx: &[u8], rx: &mut [u8]) -> Result<(), BusError> {
        GeniSpi::transfer(self, tx, rx).map_err(|e| match e {
            GeniError::Timeout => BusError::Timeout,
            _ => BusError::Io,
        })
    }
}

impl ResetPin for TlmmPin {
    fn set_reset(&mut self, high: bool) -> Result<(), BusError> {
        // SAFETY: the pin was configured as an output by `AliothTouch::new`
        // and is owned by this driver.
        unsafe { self.set_high(high) }.map_err(|_| BusError::Io)
    }
}

/// Polled alioth touch device.
pub struct AliothTouch {
    ft: Ft3658u,
    bus: GeniSpi,
    reset: TlmmPin,
    irq: TlmmPin,
    transform: TouchTransform,
    slot: u8,
}

impl core::fmt::Debug for AliothTouch {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("AliothTouch")
            .field("transform", &self.transform)
            .field("slot", &self.slot)
            .finish_non_exhaustive()
    }
}

impl AliothTouch {
    /// Creates the driver and configures the reset/IRQ pins. The controller
    /// is reset only by [`AliothTouch::init`].
    ///
    /// # Safety
    ///
    /// All three MMIO windows (SE4, QUPv3 wrapper, TLMM) must be identity
    /// mapped as device memory, and the QUP clocks/interconnect votes and the
    /// PM8150A L1 (1.8 V) and L10 (3.0 V) supplies must be enabled.
    /// `ser_clk_hz` is the actual serial-engine parent clock (pass 0 to leave
    /// the clock registers untouched).
    pub unsafe fn new(
        display_width: u32,
        display_height: u32,
        ser_clk_hz: u32,
    ) -> Result<Self, AliothError> {
        // SAFETY: forwarded caller contract.
        let bus = unsafe {
            GeniSpi::new(
                ALIOTH_SE4_BASE,
                ALIOTH_QUPV3_0_WRAPPER_BASE,
                GeniSpiConfig::alioth_fts(ser_clk_hz),
            )
        }?;
        // SAFETY: forwarded caller contract.
        let tlmm = unsafe { Tlmm::new(TLMM_BASE) };
        let reset = tlmm.pin(RESET_GPIO);
        let irq = tlmm.pin(IRQ_GPIO);
        // SAFETY: these pins are dedicated to SE4 SPI/touchscreen on alioth
        // (vendor DTB pinctrl: qup4 for GPIO 8/9/10/11, reset on 33).
        unsafe {
            for pin in SPI_PINS {
                let p = tlmm.pin(pin);
                p.configure(Pull::None, 2)?;
                p.set_function(TLMM_FUNC_QUP4)?;
            }
            let cs = tlmm.pin(CS_PIN);
            cs.configure(Pull::Up, 7)?;
            cs.set_function(TLMM_FUNC_QUP4)?;
            reset.configure(Pull::Up, 3)?;
            reset.set_output(true)?;
            irq.configure(Pull::Up, 3)?;
            irq.set_input()?;
            // FTS signals a report with a falling edge (DT flags 0x2008);
            // latch it so a short pulse is not missed by polling.
            irq.configure_edge_latch(sm8250::tlmm::IrqTrigger::Falling)?;
        }
        Ok(Self {
            ft: Ft3658u::new(),
            bus,
            reset,
            irq,
            transform: alioth_transform(display_width, display_height),
            slot: 0,
        })
    }

    /// First bytes of the most recent SPI frame received.
    pub fn last_rx(&self) -> [u8; 16] {
        self.ft.last_rx()
    }

    /// Chip-id reads from the last [`Self::init`].
    pub const fn id_trace(&self) -> &crate::ft3658u::IdTrace {
        self.ft.id_trace()
    }

    /// Runs the bounded FTS reset/chip-id init sequence.
    pub fn init<D: Delay>(&mut self, delay: &mut D) -> Result<ChipInfo, BusError> {
        self.ft.init(&mut self.bus, &mut self.reset, delay)
    }

    /// Reads one report and emits primary-slot touch events.
    pub fn poll(
        &mut self,
        t_ns: u64,
        sink: &mut dyn FnMut(platform_api::InputEvent),
    ) -> Result<usize, BusError> {
        self.ft
            .poll(&mut self.bus, &self.transform, self.slot, t_ns, sink)
    }

    /// Time limit for the following transfers (see
    /// [`GeniSpi::set_deadline`]).
    pub fn set_deadline(&mut self, deadline: Option<Deadline>) {
        self.bus.set_deadline(deadline);
    }

    /// Reads and decodes one raw report without emitting events.
    pub fn read_report(&mut self) -> Result<crate::ft3658u::Report, BusError> {
        self.ft.read_report(&mut self.bus)
    }

    /// Updates the framebuffer dimensions/rotation after a display change.
    pub fn set_transform(
        &mut self,
        display_width: u32,
        display_height: u32,
        rotation: platform_api::Rotation,
    ) {
        self.transform = alioth_transform(display_width, display_height).with_rotation(rotation);
    }

    /// Sets the `platform_api` slot number used for the primary contact.
    pub fn set_slot(&mut self, slot: u8) {
        self.slot = slot;
    }

    pub fn primary_down(&self) -> bool {
        self.ft.primary_down()
    }

    /// The configured IRQ pin, exposed for platforms that later switch from
    /// polling to interrupt-driven reads.
    pub fn irq_pin(&self) -> TlmmPin {
        self.irq
    }

    /// Decodes a report without hardware (diagnostics/tests).
    pub fn decode_report(data: &[u8]) -> Result<crate::ft3658u::Report, BusError> {
        crate::ft3658u::parse_report(data)
    }

    /// Primary contact of a decoded report (diagnostics).
    pub fn primary_of(report: &crate::ft3658u::Report) -> Option<TouchPoint> {
        report.primary()
    }
}
