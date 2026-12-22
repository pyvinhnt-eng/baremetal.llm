//! Bounded touch init state machine.
//!
//! States:
//! `Unavailable -> Probing -> (ClockOff | PowerOff | ResetSeq) -> Ready | Failed(reason)`.
//! Every state records its entry tick and [`TouchStateMachine::step`] fails
//! with [`TouchInitFailure::Timeout`] if the configured timeout is exceeded.
//! Clock/power enabling is delegated to [`TouchPower`]; the default
//! [`RefusingPower`] refuses every enable request without writing anything.

use crate::ft3658u::{BusError, ChipInfo};

/// Touch init state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchInit {
    Unavailable,
    Probing,
    ClockOff,
    PowerOff,
    ResetSeq,
    Ready,
    Failed(TouchInitFailure),
}

impl TouchInit {
    /// Terminal states (ready, failed, or never started).
    pub const fn is_terminal(&self) -> bool {
        matches!(self, Self::Ready | Self::Failed(_) | Self::Unavailable)
    }

    pub const fn is_ready(&self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// Explicit failure reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchInitFailure {
    ProbeUnavailable,
    ClockEnableRefused,
    ClockEnableUnsupported,
    ClockEnableFailed,
    PowerEnableRefused,
    PowerEnableUnsupported,
    PowerEnableFailed,
    Timeout,
    Bus(BusError),
}

/// Failure of a clock/power enable request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerError {
    /// Implementation deliberately refuses to write (default/policy).
    Disabled,
    /// No driver exists for this resource (e.g. RPMh rails).
    Unsupported,
    /// An enable attempt was made but did not succeed.
    Failed,
}

/// Clock/power control hooked into the state machine.
pub trait TouchPower {
    fn enable_clocks(&mut self) -> Result<(), PowerError>;
    fn enable_power(&mut self) -> Result<(), PowerError>;
}

/// Default implementation: refuses all enable requests, performs no writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RefusingPower;

impl TouchPower for RefusingPower {
    fn enable_clocks(&mut self) -> Result<(), PowerError> {
        Err(PowerError::Disabled)
    }

    fn enable_power(&mut self) -> Result<(), PowerError> {
        Err(PowerError::Disabled)
    }
}

/// Read-only hardware observations used by the `Probing` state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchPresence {
    pub clocks_running: bool,
    /// `None` means the rails cannot be read (no RPMh/SPMI driver).
    pub rails_on: Option<bool>,
}

/// Hardware operations used by the state machine.
pub trait TouchHardware {
    fn probe(&mut self) -> TouchPresence;
    fn reset_and_identify(&mut self) -> Result<ChipInfo, BusError>;
}

/// Timeout/retry bounds for the state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchInitConfig {
    /// Maximum ticks allowed in one state before `Failed(Timeout)`.
    pub timeout_ticks: u64,
    /// Maximum clock/power enable attempts before an explicit failure.
    pub max_attempts: u8,
}

impl Default for TouchInitConfig {
    fn default() -> Self {
        Self {
            timeout_ticks: 10_000,
            max_attempts: 2,
        }
    }
}

/// Bounded touch init state machine.
#[derive(Clone, Copy, Debug)]
pub struct TouchStateMachine {
    state: TouchInit,
    config: TouchInitConfig,
    entered_tick: u64,
    attempts: u8,
    chip: Option<ChipInfo>,
}

impl TouchStateMachine {
    pub const fn new(config: TouchInitConfig) -> Self {
        Self {
            state: TouchInit::Unavailable,
            config,
            entered_tick: 0,
            attempts: 0,
            chip: None,
        }
    }

    pub const fn state(&self) -> TouchInit {
        self.state
    }

    pub const fn chip_info(&self) -> Option<ChipInfo> {
        self.chip
    }

    pub const fn config(&self) -> TouchInitConfig {
        self.config
    }

    fn enter(&mut self, state: TouchInit, now: u64) {
        self.state = state;
        self.entered_tick = now;
        self.attempts = 0;
    }

    fn fail(&mut self, reason: TouchInitFailure, now: u64) -> TouchInit {
        self.enter(TouchInit::Failed(reason), now);
        self.state
    }

    /// Starts probing (`Unavailable -> Probing`). Idempotent.
    pub fn start(&mut self, now: u64) -> TouchInit {
        if self.state == TouchInit::Unavailable {
            self.enter(TouchInit::Probing, now);
        }
        self.state
    }

    /// Advances at most one state transition. Callers supply a tick counter;
    /// exceeding `timeout_ticks` in the current state yields `Failed(Timeout)`.
    pub fn step(
        &mut self,
        now: u64,
        hw: &mut dyn TouchHardware,
        power: &mut dyn TouchPower,
    ) -> TouchInit {
        if self.state.is_terminal() {
            return self.state;
        }
        if now.wrapping_sub(self.entered_tick) > self.config.timeout_ticks {
            return self.fail(TouchInitFailure::Timeout, now);
        }
        match self.state {
            TouchInit::Unavailable => {
                self.enter(TouchInit::Probing, now);
            }
            TouchInit::Probing => {
                let p = hw.probe();
                if !p.clocks_running {
                    self.enter(TouchInit::ClockOff, now);
                } else if p.rails_on == Some(false) {
                    self.enter(TouchInit::PowerOff, now);
                } else {
                    self.enter(TouchInit::ResetSeq, now);
                }
            }
            TouchInit::ClockOff => {
                if self.attempts >= self.config.max_attempts {
                    return self.fail(TouchInitFailure::ClockEnableFailed, now);
                }
                self.attempts = self.attempts.saturating_add(1);
                match power.enable_clocks() {
                    Err(PowerError::Disabled) => {
                        return self.fail(TouchInitFailure::ClockEnableRefused, now)
                    }
                    Err(PowerError::Unsupported) => {
                        return self.fail(TouchInitFailure::ClockEnableUnsupported, now)
                    }
                    Err(PowerError::Failed) => {
                        if self.attempts >= self.config.max_attempts {
                            return self.fail(TouchInitFailure::ClockEnableFailed, now);
                        }
                    }
                    Ok(()) => {
                        let p = hw.probe();
                        if p.clocks_running {
                            if p.rails_on == Some(false) {
                                self.enter(TouchInit::PowerOff, now);
                            } else {
                                self.enter(TouchInit::ResetSeq, now);
                            }
                        } else if self.attempts >= self.config.max_attempts {
                            return self.fail(TouchInitFailure::ClockEnableFailed, now);
                        }
                    }
                }
            }
            TouchInit::PowerOff => {
                if self.attempts >= self.config.max_attempts {
                    return self.fail(TouchInitFailure::PowerEnableFailed, now);
                }
                self.attempts = self.attempts.saturating_add(1);
                match power.enable_power() {
                    Err(PowerError::Disabled) => {
                        return self.fail(TouchInitFailure::PowerEnableRefused, now)
                    }
                    Err(PowerError::Unsupported) => {
                        return self.fail(TouchInitFailure::PowerEnableUnsupported, now)
                    }
                    Err(PowerError::Failed) => {
                        if self.attempts >= self.config.max_attempts {
                            return self.fail(TouchInitFailure::PowerEnableFailed, now);
                        }
                    }
                    Ok(()) => {
                        if hw.probe().rails_on != Some(false) {
                            self.enter(TouchInit::ResetSeq, now);
                        } else if self.attempts >= self.config.max_attempts {
                            return self.fail(TouchInitFailure::PowerEnableFailed, now);
                        }
                    }
                }
            }
            TouchInit::ResetSeq => match hw.reset_and_identify() {
                Ok(info) => {
                    self.chip = Some(info);
                    self.enter(TouchInit::Ready, now);
                }
                Err(BusError::Timeout) => {
                    self.fail(TouchInitFailure::Timeout, now);
                }
                Err(e) => {
                    self.fail(TouchInitFailure::Bus(e), now);
                }
            },
            TouchInit::Ready | TouchInit::Failed(_) => {}
        }
        self.state
    }
}

/// Drives the machine for at most `max_steps` transitions.
///
/// Returns the final state; if the step budget is exhausted while a hardware
/// operation still does not finish, the remaining state is non-terminal and
/// callers must treat it as unavailable (never block display/USB on touch).
pub fn drive(
    sm: &mut TouchStateMachine,
    hw: &mut dyn TouchHardware,
    power: &mut dyn TouchPower,
    start_tick: u64,
    step_ticks: u64,
    max_steps: u32,
) -> TouchInit {
    sm.start(start_tick);
    let mut now = start_tick;
    let mut steps = 0u32;
    while !sm.state().is_terminal() && steps < max_steps {
        now = now.wrapping_add(step_ticks.max(1));
        sm.step(now, hw, power);
        steps += 1;
    }
    sm.state()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeHw {
        clocks_running: bool,
        rails_on: Option<bool>,
        reset_result: Result<ChipInfo, BusError>,
        probe_calls: u32,
        reset_calls: u32,
    }

    impl FakeHw {
        fn ok() -> Self {
            Self {
                clocks_running: true,
                rails_on: Some(true),
                reset_result: Ok(ChipInfo {
                    chip_id: 0x5652,
                    fw_version: Some(0x1d),
                }),
                probe_calls: 0,
                reset_calls: 0,
            }
        }
    }

    impl TouchHardware for FakeHw {
        fn probe(&mut self) -> TouchPresence {
            self.probe_calls += 1;
            TouchPresence {
                clocks_running: self.clocks_running,
                rails_on: self.rails_on,
            }
        }

        fn reset_and_identify(&mut self) -> Result<ChipInfo, BusError> {
            self.reset_calls += 1;
            self.reset_result
        }
    }

    struct FakePower {
        clocks_ok: bool,
        power_ok: bool,
        clock_writes: u32,
        power_writes: u32,
        clock_error: PowerError,
        power_error: PowerError,
    }

    impl FakePower {
        fn refusing() -> Self {
            Self {
                clocks_ok: false,
                power_ok: false,
                clock_writes: 0,
                power_writes: 0,
                clock_error: PowerError::Disabled,
                power_error: PowerError::Disabled,
            }
        }
    }

    impl TouchPower for FakePower {
        fn enable_clocks(&mut self) -> Result<(), PowerError> {
            self.clock_writes += 1;
            if self.clocks_ok {
                Ok(())
            } else {
                Err(self.clock_error)
            }
        }

        fn enable_power(&mut self) -> Result<(), PowerError> {
            self.power_writes += 1;
            if self.power_ok {
                Ok(())
            } else {
                Err(self.power_error)
            }
        }
    }

    fn cfg() -> TouchInitConfig {
        TouchInitConfig {
            timeout_ticks: 100,
            max_attempts: 2,
        }
    }

    #[test]
    fn happy_path_reaches_ready() {
        let mut sm = TouchStateMachine::new(cfg());
        let mut hw = FakeHw::ok();
        let mut power = RefusingPower;
        assert_eq!(sm.start(0), TouchInit::Probing);
        assert_eq!(sm.step(1, &mut hw, &mut power), TouchInit::ResetSeq);
        assert_eq!(sm.step(2, &mut hw, &mut power), TouchInit::Ready);
        assert!(sm.state().is_ready());
        assert_eq!(sm.chip_info().unwrap().chip_id, 0x5652);
        assert_eq!(hw.reset_calls, 1);
    }

    #[test]
    fn clock_off_with_refusing_power_fails_explicitly_without_writes() {
        let mut sm = TouchStateMachine::new(cfg());
        let mut hw = FakeHw::ok();
        hw.clocks_running = false;
        let mut power = RefusingPower;
        assert_eq!(sm.start(0), TouchInit::Probing);
        assert_eq!(sm.step(1, &mut hw, &mut power), TouchInit::ClockOff);
        assert_eq!(
            sm.step(2, &mut hw, &mut power),
            TouchInit::Failed(TouchInitFailure::ClockEnableRefused)
        );
        assert!(sm.state().is_terminal());
        assert_eq!(hw.reset_calls, 0);
    }

    #[test]
    fn power_off_with_refusing_power_fails_explicitly() {
        let mut sm = TouchStateMachine::new(cfg());
        let mut hw = FakeHw::ok();
        hw.rails_on = Some(false);
        let mut power = RefusingPower;
        sm.start(0);
        assert_eq!(sm.step(1, &mut hw, &mut power), TouchInit::PowerOff);
        assert_eq!(
            sm.step(2, &mut hw, &mut power),
            TouchInit::Failed(TouchInitFailure::PowerEnableRefused)
        );
        assert_eq!(hw.reset_calls, 0);
    }

    #[test]
    fn power_off_unsupported_reports_unsupported() {
        let mut sm = TouchStateMachine::new(cfg());
        let mut hw = FakeHw::ok();
        hw.rails_on = Some(false);
        struct Unsupported;
        impl TouchPower for Unsupported {
            fn enable_clocks(&mut self) -> Result<(), PowerError> {
                Ok(())
            }
            fn enable_power(&mut self) -> Result<(), PowerError> {
                Err(PowerError::Unsupported)
            }
        }
        sm.start(0);
        assert_eq!(sm.step(1, &mut hw, &mut Unsupported), TouchInit::PowerOff);
        assert_eq!(
            sm.step(2, &mut hw, &mut Unsupported),
            TouchInit::Failed(TouchInitFailure::PowerEnableUnsupported)
        );
    }

    #[test]
    fn clock_enable_by_power_then_ready() {
        use std::cell::Cell;
        use std::rc::Rc;

        struct SharedHw {
            clocks: Rc<Cell<bool>>,
            probes: u32,
            resets: u32,
        }
        impl TouchHardware for SharedHw {
            fn probe(&mut self) -> TouchPresence {
                self.probes += 1;
                TouchPresence {
                    clocks_running: self.clocks.get(),
                    rails_on: None,
                }
            }
            fn reset_and_identify(&mut self) -> Result<ChipInfo, BusError> {
                self.resets += 1;
                Ok(ChipInfo {
                    chip_id: 0x5652,
                    fw_version: Some(0x1d),
                })
            }
        }
        struct EnablePower {
            clocks: Rc<Cell<bool>>,
        }
        impl TouchPower for EnablePower {
            fn enable_clocks(&mut self) -> Result<(), PowerError> {
                self.clocks.set(true);
                Ok(())
            }
            fn enable_power(&mut self) -> Result<(), PowerError> {
                Ok(())
            }
        }

        let clocks = Rc::new(Cell::new(false));
        let mut hw = SharedHw {
            clocks: Rc::clone(&clocks),
            probes: 0,
            resets: 0,
        };
        let mut power = EnablePower { clocks };
        let mut sm = TouchStateMachine::new(cfg());
        sm.start(0);
        assert_eq!(sm.step(1, &mut hw, &mut power), TouchInit::ClockOff);
        assert_eq!(sm.step(2, &mut hw, &mut power), TouchInit::ResetSeq);
        assert_eq!(sm.step(3, &mut hw, &mut power), TouchInit::Ready);
        assert_eq!(hw.resets, 1);
    }

    #[test]
    fn failed_clock_enable_is_bounded_by_attempts() {
        let mut sm = TouchStateMachine::new(cfg());
        let mut hw = FakeHw::ok();
        hw.clocks_running = false;
        let mut power = FakePower {
            clock_error: PowerError::Failed,
            ..FakePower::refusing()
        };
        sm.start(0);
        assert_eq!(sm.step(1, &mut hw, &mut power), TouchInit::ClockOff);
        // attempt 1/2 fails, stays ClockOff
        assert_eq!(sm.step(2, &mut hw, &mut power), TouchInit::ClockOff);
        // attempt 2/2 fails -> explicit failure
        assert_eq!(
            sm.step(3, &mut hw, &mut power),
            TouchInit::Failed(TouchInitFailure::ClockEnableFailed)
        );
        assert_eq!(power.clock_writes, 2);
    }

    #[test]
    fn state_timeout_is_bounded() {
        let mut sm = TouchStateMachine::new(cfg());
        let mut hw = FakeHw::ok();
        hw.clocks_running = false;
        let mut power = FakePower {
            clock_error: PowerError::Failed,
            ..FakePower::refusing()
        };
        sm.start(0);
        assert_eq!(sm.step(1, &mut hw, &mut power), TouchInit::ClockOff);
        // Jump past the state timeout.
        assert_eq!(
            sm.step(200, &mut hw, &mut power),
            TouchInit::Failed(TouchInitFailure::Timeout)
        );
    }

    #[test]
    fn reset_timeout_and_bus_error_are_failed() {
        for (err, want) in [
            (BusError::Timeout, TouchInitFailure::Timeout),
            (BusError::Crc, TouchInitFailure::Bus(BusError::Crc)),
        ] {
            let mut sm = TouchStateMachine::new(cfg());
            let mut hw = FakeHw::ok();
            hw.reset_result = Err(err);
            sm.start(0);
            assert_eq!(sm.step(1, &mut hw, &mut RefusingPower), TouchInit::ResetSeq);
            assert_eq!(
                sm.step(2, &mut hw, &mut RefusingPower),
                TouchInit::Failed(want)
            );
        }
    }

    #[test]
    fn drive_is_bounded_and_non_fatal() {
        // A hardware object that never responds keeps a non-terminal state and
        // `drive` returns after the step budget without panicking.
        struct Hung;
        impl TouchHardware for Hung {
            fn probe(&mut self) -> TouchPresence {
                TouchPresence {
                    clocks_running: false,
                    rails_on: None,
                }
            }
            fn reset_and_identify(&mut self) -> Result<ChipInfo, BusError> {
                Err(BusError::Timeout)
            }
        }
        let mut sm = TouchStateMachine::new(TouchInitConfig {
            timeout_ticks: 1_000_000,
            max_attempts: 200,
        });
        let mut hw = Hung;
        let mut power = FakePower {
            clock_error: PowerError::Failed,
            ..FakePower::refusing()
        };
        let state = drive(&mut sm, &mut hw, &mut power, 0, 1, 5);
        // Still ClockOff after 5 bounded steps, never blocks or panics; the
        // kernel logs the state and continues with display/USB serial.
        assert_eq!(state, TouchInit::ClockOff);
        assert_eq!(power.clock_writes, 4);
        assert!(!state.is_ready());
    }

    #[test]
    fn refusing_power_never_writes() {
        let mut p = RefusingPower;
        assert_eq!(p.enable_clocks(), Err(PowerError::Disabled));
        assert_eq!(p.enable_power(), Err(PowerError::Disabled));
    }
}
