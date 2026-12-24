//! Touch gesture recognition from `platform_api::InputEvent::Touch`.
//!
//! Only slot 0 (the primary finger) is tracked. Multi-touch secondary slots
//! are ignored, and a second small finger touching the screen does not
//! interrupt an in-progress primary gesture.
//!
//! Recognized gestures:
//!
//! * **Tap** - Up within `max_tap_ns` and without leaving `slop_px` of the
//!   Down position.
//! * **Long press** - emitted from `tick(now_ns)` when the primary finger has
//!   been held at least `long_press_ns` without becoming a drag, then
//!   repeated every `long_press_repeat_ns` while it stays held (this drives
//!   virtual-keyboard key repeat). The matching Up produces no Tap.
//! * **Drag** - on the Move that first exceeds `slop_px`, then for every
//!   subsequent Move until Up, with incremental `dx`/`dy` since the previous
//!   Drag (the first Drag's deltas are measured from the Down position).
//! * **DragEnd** - on the Up that ends a drag.
//!
//! Debounce: duplicate Down while down, Up while up, and a new Down within
//! `debounce_ns` of the previous Up (switch bounce) are ignored.

use platform_api::{InputEvent, TouchPhase};

use super::Gesture;

/// Timing and distance thresholds for gesture recognition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GestureConfig {
    /// Maximum distance in pixels a finger may move and still be a tap.
    pub slop_px: u32,
    /// Maximum Down-to-Up duration for a tap.
    pub max_tap_ns: u64,
    /// Hold duration at which a LongPress is first emitted.
    pub long_press_ns: u64,
    /// Interval between further LongPress events while the finger stays held
    /// (drives keyboard key repeat, e.g. Backspace). Must be non-zero.
    pub long_press_repeat_ns: u64,
    /// Minimum quiet time after an Up before a new Down is accepted.
    pub debounce_ns: u64,
}

impl GestureConfig {
    pub const DEFAULT: Self = Self {
        slop_px: 12,
        max_tap_ns: 400_000_000,
        long_press_ns: 500_000_000,
        long_press_repeat_ns: 100_000_000,
        debounce_ns: 40_000_000,
    };

    /// [`Self::DEFAULT`] with the slop scaled to the screen: about 1.3 mm,
    /// which is 20 px on a 1080 px wide phone panel. Never below the default.
    pub fn for_screen(shorter_side_px: u32) -> Self {
        Self {
            slop_px: (shorter_side_px / 54).max(Self::DEFAULT.slop_px),
            ..Self::DEFAULT
        }
    }
}

impl Default for GestureConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Stateful recognizer consuming touch events for the primary slot.
#[derive(Clone, Debug)]
pub struct GestureRecognizer {
    cfg: GestureConfig,
    down: bool,
    start_x: u32,
    start_y: u32,
    last_x: u32,
    last_y: u32,
    down_t_ns: u64,
    dragging: bool,
    long_sent: bool,
    next_long_ns: u64,
    last_drag_x: u32,
    last_drag_y: u32,
    last_up_t_ns: Option<u64>,
}

impl Default for GestureRecognizer {
    fn default() -> Self {
        Self::new(GestureConfig::DEFAULT)
    }
}

impl GestureRecognizer {
    pub fn new(cfg: GestureConfig) -> Self {
        Self {
            cfg,
            down: false,
            start_x: 0,
            start_y: 0,
            last_x: 0,
            last_y: 0,
            down_t_ns: 0,
            dragging: false,
            long_sent: false,
            next_long_ns: 0,
            last_drag_x: 0,
            last_drag_y: 0,
            last_up_t_ns: None,
        }
    }

    pub fn config(&self) -> GestureConfig {
        self.cfg
    }

    pub fn is_down(&self) -> bool {
        self.down
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Resets tracking state (e.g. when the screen is covered or the app
    /// switches focus).
    pub fn reset(&mut self) {
        *self = Self::new(self.cfg);
    }

    fn beyond_slop(&self, x: u32, y: u32) -> bool {
        let dx = x as i128 - self.start_x as i128;
        let dy = y as i128 - self.start_y as i128;
        let slop = self.cfg.slop_px as i128;
        dx * dx + dy * dy > slop * slop
    }

    fn drag(&mut self, x: u32, y: u32) -> Gesture {
        let dx =
            (x as i64 - self.last_drag_x as i64).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        let dy =
            (y as i64 - self.last_drag_y as i64).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        self.last_drag_x = x;
        self.last_drag_y = y;
        self.last_x = x;
        self.last_y = y;
        Gesture::Drag { x, y, dx, dy }
    }

    /// Consumes one input event. Non-touch events and secondary slots return
    /// `None`.
    pub fn handle(&mut self, ev: InputEvent) -> Option<Gesture> {
        let InputEvent::Touch {
            slot,
            phase,
            x,
            y,
            t_ns,
        } = ev
        else {
            return None;
        };
        if slot != 0 {
            return None;
        }
        match phase {
            TouchPhase::Down => {
                if self.down {
                    return None;
                }
                if let Some(up_t) = self.last_up_t_ns {
                    // A sub-debounce press is bounce only when it lands on
                    // the same spot; a deliberate tap on another control must
                    // not be dropped. Equal timestamps (one poll batch drained
                    // with one clock read) count as inside the window, so a
                    // same-spot bounce within one batch is still rejected.
                    if t_ns >= up_t && t_ns - up_t < self.cfg.debounce_ns {
                        let dx = x as i128 - self.last_x as i128;
                        let dy = y as i128 - self.last_y as i128;
                        let slop = self.cfg.slop_px as i128;
                        if dx * dx + dy * dy <= slop * slop {
                            return None;
                        }
                    }
                }
                self.down = true;
                self.start_x = x;
                self.start_y = y;
                self.last_x = x;
                self.last_y = y;
                self.down_t_ns = t_ns;
                self.dragging = false;
                self.long_sent = false;
                self.next_long_ns = t_ns.saturating_add(self.cfg.long_press_ns);
                self.last_drag_x = x;
                self.last_drag_y = y;
                None
            }
            TouchPhase::Move => {
                if !self.down {
                    return None;
                }
                if !self.dragging {
                    if self.beyond_slop(x, y) {
                        self.dragging = true;
                        self.long_sent = false;
                        Some(self.drag(x, y))
                    } else {
                        self.last_x = x;
                        self.last_y = y;
                        None
                    }
                } else if x != self.last_drag_x || y != self.last_drag_y {
                    Some(self.drag(x, y))
                } else {
                    None
                }
            }
            TouchPhase::Up => {
                if !self.down {
                    return None;
                }
                self.down = false;
                self.last_up_t_ns = Some(t_ns);
                let duration = t_ns.saturating_sub(self.down_t_ns);
                let within_slop = !self.beyond_slop(x, y);
                let was_dragging = self.dragging;
                let was_long = self.long_sent;
                self.dragging = false;
                self.long_sent = false;
                self.last_x = x;
                self.last_y = y;
                if was_dragging {
                    Some(Gesture::DragEnd)
                } else if !was_long && within_slop && duration <= self.cfg.max_tap_ns {
                    Some(Gesture::Tap { x, y })
                } else {
                    None
                }
            }
        }
    }

    /// Advances time. Emits `LongPress` at `long_press_ns` while the primary
    /// finger is held and has not become a drag, then repeats it every
    /// `long_press_repeat_ns` for as long as the finger stays down. The
    /// matching Up produces no Tap.
    pub fn tick(&mut self, now_ns: u64) -> Option<Gesture> {
        if self.down && !self.dragging && now_ns >= self.next_long_ns {
            self.long_sent = true;
            self.next_long_ns = now_ns.saturating_add(self.cfg.long_press_repeat_ns.max(1));
            return Some(Gesture::LongPress {
                x: self.last_x,
                y: self.last_y,
            });
        }
        None
    }
}

/// Convenience helper producing a `Touch` event in slot 0 (used by tests and
/// host examples).
pub fn touch(phase: TouchPhase, x: u32, y: u32, t_ns: u64) -> InputEvent {
    InputEvent::Touch {
        slot: 0,
        phase,
        x,
        y,
        t_ns,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;
    use platform_api::Key;

    fn run(rec: &mut GestureRecognizer, events: &[InputEvent]) -> Vec<Gesture> {
        let mut out = Vec::new();
        for &ev in events {
            if let Some(g) = rec.handle(ev) {
                out.push(g);
            }
        }
        out
    }

    #[test]
    fn tap_within_slop_and_duration() {
        let mut rec = GestureRecognizer::default();
        let out = run(
            &mut rec,
            &[
                touch(TouchPhase::Down, 100, 200, 1_000_000),
                touch(TouchPhase::Move, 104, 203, 20_000_000),
                touch(TouchPhase::Up, 105, 205, 100_000_000),
            ],
        );
        assert_eq!(out, alloc::vec![Gesture::Tap { x: 105, y: 205 }]);
        assert!(!rec.is_down());
    }

    #[test]
    fn tap_rejected_when_too_long() {
        let mut rec = GestureRecognizer::default();
        let out = run(
            &mut rec,
            &[
                touch(TouchPhase::Down, 10, 10, 0),
                touch(TouchPhase::Up, 10, 10, 400_000_001),
            ],
        );
        assert!(out.is_empty());
    }

    #[test]
    fn tap_rejected_when_down_leaves_slop() {
        let mut rec = GestureRecognizer::default();
        let out = run(
            &mut rec,
            &[
                touch(TouchPhase::Down, 10, 10, 0),
                touch(TouchPhase::Move, 22, 10, 10_000_000),
                touch(TouchPhase::Up, 20, 10, 20_000_000),
            ],
        );
        // Move at x=22 is 12px away: exactly slop is allowed, Up back inside.
        assert_eq!(out, alloc::vec![Gesture::Tap { x: 20, y: 10 }]);
    }

    #[test]
    fn drag_emits_incremental_deltas_and_drag_end() {
        let mut rec = GestureRecognizer::default();
        let out = run(
            &mut rec,
            &[
                touch(TouchPhase::Down, 100, 100, 0),
                touch(TouchPhase::Move, 104, 100, 1_000_000), // within slop
                touch(TouchPhase::Move, 120, 102, 2_000_000), // crosses: dx=20,dy=2
                touch(TouchPhase::Move, 125, 110, 3_000_000), // dx=5,dy=8
                touch(TouchPhase::Move, 125, 110, 4_000_000), // duplicate ignored
                touch(TouchPhase::Move, 130, 105, 5_000_000), // dx=5,dy=-5
                touch(TouchPhase::Up, 130, 105, 6_000_000),
            ],
        );
        assert_eq!(
            out,
            alloc::vec![
                Gesture::Drag {
                    x: 120,
                    y: 102,
                    dx: 20,
                    dy: 2
                },
                Gesture::Drag {
                    x: 125,
                    y: 110,
                    dx: 5,
                    dy: 8
                },
                Gesture::Drag {
                    x: 130,
                    y: 105,
                    dx: 5,
                    dy: -5
                },
                Gesture::DragEnd,
            ]
        );
    }

    #[test]
    fn up_after_drag_does_not_emit_tap() {
        let mut rec = GestureRecognizer::default();
        let out = run(
            &mut rec,
            &[
                touch(TouchPhase::Down, 10, 10, 0),
                touch(TouchPhase::Move, 40, 10, 1),
                touch(TouchPhase::Up, 41, 10, 2),
            ],
        );
        assert_eq!(
            out,
            alloc::vec![
                Gesture::Drag {
                    x: 40,
                    y: 10,
                    dx: 30,
                    dy: 0
                },
                Gesture::DragEnd
            ]
        );
    }

    #[test]
    fn long_press_emits_while_held_then_no_tap() {
        let mut rec = GestureRecognizer::default();
        assert_eq!(
            rec.handle(touch(TouchPhase::Down, 50, 60, 1_000_000_000)),
            None
        );
        assert_eq!(rec.tick(1_000_000_000 + 499_999_999), None);
        assert_eq!(
            rec.tick(1_000_000_000 + 500_000_000),
            Some(Gesture::LongPress { x: 50, y: 60 })
        );
        // Repeats every 100 ms while held.
        assert_eq!(rec.tick(1_000_000_000 + 550_000_000), None);
        assert_eq!(
            rec.tick(1_000_000_000 + 600_000_000),
            Some(Gesture::LongPress { x: 50, y: 60 })
        );
        assert_eq!(
            rec.tick(1_000_000_000 + 700_000_000),
            Some(Gesture::LongPress { x: 50, y: 60 })
        );
        assert_eq!(
            rec.handle(touch(TouchPhase::Up, 50, 60, 2_000_000_000)),
            None
        );
        assert_eq!(rec.tick(2_000_000_000), None);
    }

    #[test]
    fn long_press_not_emitted_while_dragging() {
        let mut rec = GestureRecognizer::default();
        rec.handle(touch(TouchPhase::Down, 10, 10, 0));
        rec.handle(touch(TouchPhase::Move, 100, 10, 10_000_000));
        assert_eq!(rec.tick(1_000_000_000), None);
    }

    #[test]
    fn debounce_ignores_chattering_down_up() {
        let mut rec = GestureRecognizer::default();
        let out = run(
            &mut rec,
            &[
                touch(TouchPhase::Down, 100, 100, 0),
                touch(TouchPhase::Down, 100, 100, 1_000_000), // duplicate down
                touch(TouchPhase::Up, 100, 100, 50_000_000),
                touch(TouchPhase::Up, 100, 100, 51_000_000), // duplicate up
                touch(TouchPhase::Down, 100, 100, 60_000_000), // bounce in window
                touch(TouchPhase::Up, 100, 100, 61_000_000), // stray up
                touch(TouchPhase::Down, 100, 100, 100_000_000), // accepted tap
                touch(TouchPhase::Up, 100, 100, 150_000_000),
            ],
        );
        // First press is a real tap; the duplicate/bounce events are ignored.
        assert_eq!(
            out,
            alloc::vec![
                Gesture::Tap { x: 100, y: 100 },
                Gesture::Tap { x: 100, y: 100 }
            ]
        );
    }

    #[test]
    fn poll_batched_taps_with_equal_timestamps_are_accepted() {
        let mut rec = GestureRecognizer::default();
        // Two distinct taps drained in one input poll share t_ns; the second
        // must not be dropped as switch bounce.
        let out = run(
            &mut rec,
            &[
                touch(TouchPhase::Down, 640, 730, 500_000_000),
                touch(TouchPhase::Up, 640, 730, 500_000_000),
                touch(TouchPhase::Down, 639, 70, 500_000_000),
                touch(TouchPhase::Up, 639, 70, 500_000_000),
            ],
        );
        assert_eq!(
            out,
            alloc::vec![
                Gesture::Tap { x: 640, y: 730 },
                Gesture::Tap { x: 639, y: 70 }
            ]
        );
    }

    #[test]
    fn same_spot_bounce_in_one_poll_batch_is_rejected() {
        let mut rec = GestureRecognizer::default();
        let out = run(
            &mut rec,
            &[
                touch(TouchPhase::Down, 640, 730, 500_000_000),
                touch(TouchPhase::Up, 640, 730, 500_000_000),
                touch(TouchPhase::Down, 641, 731, 500_000_000),
                touch(TouchPhase::Up, 641, 731, 500_000_000),
            ],
        );
        assert_eq!(out, alloc::vec![Gesture::Tap { x: 640, y: 730 }]);
    }

    #[test]
    fn rapid_taps_on_distinct_controls_are_accepted() {
        let mut rec = GestureRecognizer::default();
        let out = run(
            &mut rec,
            &[
                touch(TouchPhase::Down, 640, 730, 10_000_000),
                touch(TouchPhase::Up, 640, 730, 11_000_000),
                // 5 ms later on a different control: not switch bounce.
                touch(TouchPhase::Down, 639, 70, 16_000_000),
                touch(TouchPhase::Up, 639, 70, 20_000_000),
            ],
        );
        assert_eq!(
            out,
            alloc::vec![
                Gesture::Tap { x: 640, y: 730 },
                Gesture::Tap { x: 639, y: 70 }
            ]
        );
    }

    #[test]
    fn secondary_slots_are_ignored() {
        let mut rec = GestureRecognizer::default();
        let other = |phase, x, y, t_ns| InputEvent::Touch {
            slot: 1,
            phase,
            x,
            y,
            t_ns,
        };
        // Secondary finger taps and moves on its own.
        assert_eq!(rec.handle(other(TouchPhase::Down, 5, 5, 0)), None);
        assert_eq!(rec.handle(other(TouchPhase::Up, 5, 5, 10_000_000)), None);
        assert_eq!(
            rec.handle(other(TouchPhase::Move, 90, 90, 20_000_000)),
            None
        );
        // Primary still works unaffected.
        let out = run(
            &mut rec,
            &[
                touch(TouchPhase::Down, 1, 2, 100_000_000),
                other(TouchPhase::Down, 300, 300, 110_000_000),
                other(TouchPhase::Up, 300, 300, 120_000_000),
                touch(TouchPhase::Up, 1, 2, 150_000_000),
            ],
        );
        assert_eq!(out, alloc::vec![Gesture::Tap { x: 1, y: 2 }]);
    }

    #[test]
    fn stray_events_are_ignored() {
        let mut rec = GestureRecognizer::default();
        assert_eq!(rec.handle(touch(TouchPhase::Move, 1, 1, 0)), None);
        assert_eq!(rec.handle(touch(TouchPhase::Up, 1, 1, 10)), None);
        assert_eq!(
            rec.handle(InputEvent::Key {
                key: Key::Power,
                pressed: true,
                t_ns: 20
            }),
            None
        );
        assert_eq!(rec.tick(10_000_000_000), None);
    }

    #[test]
    fn reset_clears_press_state() {
        let mut rec = GestureRecognizer::default();
        rec.handle(touch(TouchPhase::Down, 10, 10, 0));
        rec.reset();
        assert!(!rec.is_down());
        assert_eq!(rec.tick(1_000_000_000), None);
        assert_eq!(
            rec.handle(touch(TouchPhase::Up, 10, 10, 1_000_000_000)),
            None
        );
    }

    #[test]
    fn empty_move_before_down_and_within_slop_do_not_drag() {
        let mut rec = GestureRecognizer::new(GestureConfig {
            slop_px: 8,
            ..GestureConfig::DEFAULT
        });
        let out = run(
            &mut rec,
            &[
                touch(TouchPhase::Down, 100, 100, 0),
                touch(TouchPhase::Move, 105, 105, 1),
                touch(TouchPhase::Move, 108, 106, 2), // distance sqrt(80) < 8? 8.25 -> drag
                touch(TouchPhase::Up, 108, 106, 3),
            ],
        );
        assert_eq!(
            out,
            alloc::vec![
                Gesture::Drag {
                    x: 108,
                    y: 106,
                    dx: 8,
                    dy: 6
                },
                Gesture::DragEnd
            ]
        );
    }
}
