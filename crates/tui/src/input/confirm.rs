//! Two-step confirmation helper for destructive touch actions (for example
//! Chat Clear).
//!
//! The first tap on the target arms the action; a second tap on the same
//! rectangle within the timeout confirms it. A tap on any other rectangle
//! cancels the armed state, and an expired confirmation returns to idle so the
//! next tap starts a fresh arm. Timing comes only from the caller-supplied
//! monotonic clock; there are no timers or busy-waits.

use platform_api::Rect;

/// Default window in which the second confirming tap must occur.
pub const CONFIRM_TIMEOUT_NS: u64 = 4_000_000_000;

/// Result of feeding a tap to [`ConfirmGesture`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmOutcome {
    /// First tap: the action is armed and needs one more tap to confirm.
    Armed,
    /// Second tap on the same target within the timeout: execute the action.
    Confirmed,
    /// An armed action was cancelled by a tap elsewhere.
    Cancelled,
    /// Tap after an expired arming (re-armed as a fresh first step).
    ExpiredAndArmed,
    /// No target rectangle action is pending for this tap.
    Ignored,
}

/// Armed confirmation state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArmedConfirm {
    pub rect: Rect,
    pub expires_at_ns: u64,
}

/// Two-step confirmation state machine for destructive UI actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfirmGesture {
    timeout_ns: u64,
    armed: Option<ArmedConfirm>,
}

impl Default for ConfirmGesture {
    fn default() -> Self {
        Self::new(CONFIRM_TIMEOUT_NS)
    }
}

impl ConfirmGesture {
    pub const fn new(timeout_ns: u64) -> Self {
        Self {
            timeout_ns,
            armed: None,
        }
    }

    pub fn timeout_ns(&self) -> u64 {
        self.timeout_ns
    }

    pub fn armed(&self) -> Option<ArmedConfirm> {
        self.armed
    }

    pub fn is_armed(&self) -> bool {
        self.armed.is_some()
    }

    /// True while `rect` is the armed target and `now_ns` is before expiry.
    pub fn is_armed_for(&self, rect: Rect, now_ns: u64) -> bool {
        self.armed
            .is_some_and(|a| a.rect == rect && now_ns <= a.expires_at_ns)
    }

    /// Drops an armed confirmation (e.g. screen change or any unrelated tap).
    pub fn cancel(&mut self) {
        self.armed = None;
    }

    /// Expires the armed state when the timeout has elapsed. Returns `true`
    /// if an armed confirmation was cleared by this call.
    pub fn poll(&mut self, now_ns: u64) -> bool {
        if self.armed.is_some_and(|a| now_ns > a.expires_at_ns) {
            self.armed = None;
            true
        } else {
            false
        }
    }

    /// Arms `rect` as a first step, or starts a fresh timer for `rect`.
    pub fn arm(&mut self, rect: Rect, now_ns: u64) {
        self.armed = Some(ArmedConfirm {
            rect,
            expires_at_ns: now_ns.saturating_add(self.timeout_ns),
        });
    }

    /// Handles a tap on `rect` at `now_ns`.
    ///
    /// Callers may feed every tap here so that taps elsewhere cancel an armed
    /// confirmation, or only feed taps that hit a destructive target (and
    /// call `cancel()` for other input). A tap on a different rectangle while
    /// armed cancels the confirmation and does not arm the new rectangle.
    pub fn on_tap(&mut self, rect: Rect, now_ns: u64) -> ConfirmOutcome {
        match self.armed.take() {
            None => {
                self.arm(rect, now_ns);
                ConfirmOutcome::Armed
            }
            Some(armed) => {
                if armed.rect != rect {
                    // Leave disarmed; the other tap must not start a new arm.
                    ConfirmOutcome::Cancelled
                } else if now_ns > armed.expires_at_ns
                    || now_ns < armed.expires_at_ns.saturating_sub(self.timeout_ns)
                {
                    // Expired: this tap counts as a fresh first step.
                    self.arm(rect, now_ns);
                    ConfirmOutcome::ExpiredAndArmed
                } else {
                    // Confirmed: stay disarmed so the next action needs two
                    // fresh taps.
                    ConfirmOutcome::Confirmed
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> Rect {
        Rect {
            x: 800,
            y: 0,
            w: 112,
            h: 32,
        }
    }

    #[test]
    fn two_step_tap_confirms_only_on_same_target_within_timeout() {
        let target = rect();
        let elsewhere = Rect {
            x: 0,
            y: 0,
            w: 100,
            h: 32,
        };
        let mut confirm = ConfirmGesture::default();
        assert_eq!(confirm.on_tap(target, 1_000_000_000), ConfirmOutcome::Armed);
        assert!(confirm.is_armed());
        assert!(confirm.is_armed_for(target, 1_500_000_000));
        assert!(!confirm.is_armed_for(elsewhere, 1_500_000_000));
        // Second tap on the same target confirms and disarms.
        assert_eq!(
            confirm.on_tap(target, 1_200_000_000),
            ConfirmOutcome::Confirmed
        );
        assert!(!confirm.is_armed());
        // A third tap starts a new two-step sequence, never fires directly.
        assert_eq!(confirm.on_tap(target, 1_300_000_000), ConfirmOutcome::Armed);

        // Tapping elsewhere cancels and does not arm the other target.
        assert_eq!(
            confirm.on_tap(elsewhere, 1_400_000_000),
            ConfirmOutcome::Cancelled
        );
        assert!(!confirm.is_armed());
        assert_eq!(
            confirm.on_tap(elsewhere, 1_500_000_000),
            ConfirmOutcome::Armed
        );
    }

    #[test]
    fn confirmation_expires_and_poll_is_bounded() {
        let target = rect();
        let mut confirm = ConfirmGesture::new(500_000_000);
        assert_eq!(
            confirm.on_tap(target, 10_000_000_000),
            ConfirmOutcome::Armed
        );
        // Still valid exactly at expiry.
        assert!(confirm.is_armed_for(target, 10_500_000_000));
        assert!(!confirm.poll(10_500_000_000));
        // One nanosecond after expiry it is cleared.
        assert!(confirm.poll(10_500_000_001));
        assert!(!confirm.is_armed());
        assert!(!confirm.poll(99_000_000_000));
        // A tap after arming expired re-arms rather than firing on the
        // first tap after the timeout.
        assert_eq!(
            confirm.on_tap(target, 20_000_000_000),
            ConfirmOutcome::Armed
        );
        assert_eq!(
            confirm.on_tap(target, 20_600_000_000),
            ConfirmOutcome::ExpiredAndArmed
        );
        assert!(confirm.is_armed_for(target, 20_600_000_001));
        assert_eq!(
            confirm.on_tap(target, 20_700_000_000),
            ConfirmOutcome::Confirmed
        );
    }

    #[test]
    fn cancellation_and_clock_rollback_are_safe() {
        let target = rect();
        let mut confirm = ConfirmGesture::new(1_000_000_000);
        confirm.arm(target, 5_000_000_000);
        assert!(confirm.poll(6_000_000_001));
        confirm.arm(target, 5_000_000_000);
        // A clock value before arm time does not confirm (now < armed_at).
        assert_eq!(
            confirm.on_tap(target, 4_000_000_000),
            ConfirmOutcome::ExpiredAndArmed
        );
        confirm.cancel();
        assert!(!confirm.is_armed());
        // Zero timeout still requires two separate taps on the same target.
        let mut instant = ConfirmGesture::new(0);
        assert_eq!(instant.on_tap(target, 42), ConfirmOutcome::Armed);
        assert_eq!(instant.on_tap(target, 42), ConfirmOutcome::Confirmed);
    }
}
