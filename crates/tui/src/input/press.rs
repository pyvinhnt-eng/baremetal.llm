//! Rectangular press lifecycle for touchscreen buttons and gesture-conflict
//! tests.
//!
//! A button is pressed on Down inside its hit rectangle. Moving the finger off
//! that rectangle cancels the press permanently (moving back onto the button
//! does not reactivate it), and release fires only if the finger is still
//! inside the rectangle. This prevents a drag that starts on a button (for
//! example a scroll gesture passing over the prompt or keyboard) from
//! activating that button.

use platform_api::Rect;

/// State of a tracked press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PressState {
    #[default]
    Idle,
    Pressed,
    Cancelled,
}

/// Hit rectangle containment using saturating arithmetic.
pub fn rect_contains(rect: Rect, x: u32, y: u32) -> bool {
    rect.w > 0
        && rect.h > 0
        && x >= rect.x
        && x < rect.x.saturating_add(rect.w)
        && y >= rect.y
        && y < rect.y.saturating_add(rect.h)
}

/// Press tracker for one rectangular control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PressTracker {
    state: PressState,
    rect: Rect,
}

impl Default for PressTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl PressTracker {
    pub const fn new() -> Self {
        Self {
            state: PressState::Idle,
            rect: Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            },
        }
    }

    /// Starts tracking a press if `(x, y)` is inside `rect` and no press is
    /// already active. Returns `true` when captured.
    pub fn begin(&mut self, rect: Rect, x: u32, y: u32) -> bool {
        if self.state == PressState::Pressed || !rect_contains(rect, x, y) {
            return false;
        }
        self.rect = rect;
        self.state = PressState::Pressed;
        true
    }

    /// Updates the held position. Leaving the captured rectangle cancels the
    /// press; moving back does not restore it. Returns whether still pressed.
    pub fn move_to(&mut self, x: u32, y: u32) -> bool {
        if self.state == PressState::Pressed && !rect_contains(self.rect, x, y) {
            self.state = PressState::Cancelled;
        }
        self.state == PressState::Pressed
    }

    /// Releases the press at `(x, y)`. Returns `true` (fires the action) only
    /// if the press was still active and the release is inside the rectangle.
    pub fn release(&mut self, x: u32, y: u32) -> bool {
        let fire = self.state == PressState::Pressed && rect_contains(self.rect, x, y);
        self.state = PressState::Idle;
        fire
    }

    /// Explicitly cancels an active press (e.g. another gesture won).
    pub fn cancel(&mut self) {
        if self.state == PressState::Pressed {
            self.state = PressState::Cancelled;
        }
    }

    pub fn state(&self) -> PressState {
        self.state
    }

    pub fn is_pressed(&self) -> bool {
        self.state == PressState::Pressed
    }

    pub fn pressed_rect(&self) -> Option<Rect> {
        (self.state == PressState::Pressed).then_some(self.rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::gesture::touch;
    use crate::input::keyboard::KeyboardConfig;
    use crate::input::{
        Gesture, GestureConfig, GestureRecognizer, KeyCap, UiAction, VirtualKeyboard,
    };
    use platform_api::{InputEvent, TouchPhase};

    fn kb() -> VirtualKeyboard {
        VirtualKeyboard::with_config(
            Rect {
                x: 0,
                y: 480,
                w: 1024,
                h: 288,
            },
            KeyboardConfig::DEFAULT,
        )
    }

    fn find_cap<'a>(kb: &'a VirtualKeyboard, label: &str) -> &'a KeyCap {
        kb.keycaps()
            .iter()
            .find(|c| c.label == label)
            .expect("keycap present")
    }

    fn center(cap: &KeyCap) -> (u32, u32) {
        (cap.rect.x + cap.rect.w / 2, cap.rect.y + cap.rect.h / 2)
    }

    #[test]
    fn button_tap_fires_once_and_drag_off_cancels_press() {
        let button = Rect {
            x: 100,
            y: 100,
            w: 200,
            h: 80,
        };
        // Tap: down, small move inside slop, up inside -> fires.
        let mut tracker = PressTracker::new();
        let mut rec = GestureRecognizer::new(GestureConfig::DEFAULT);
        assert!(tracker.begin(button, 150, 140));
        assert_eq!(rec.handle(touch(TouchPhase::Down, 150, 140, 0)), None);
        let moved = rec.handle(touch(TouchPhase::Move, 154, 143, 1_000_000));
        assert_eq!(moved, None, "move within slop is still a tap");
        assert!(tracker.move_to(154, 143));
        assert_eq!(
            rec.handle(touch(TouchPhase::Up, 154, 143, 50_000_000)),
            Some(Gesture::Tap { x: 154, y: 143 })
        );
        assert!(tracker.release(154, 143));
        assert_eq!(tracker.state(), PressState::Idle);

        // Drag: down on button, move past slop and off the button -> the
        // recognizer emits Drag and the button press is cancelled.
        assert!(tracker.begin(button, 150, 140));
        assert_eq!(
            rec.handle(touch(TouchPhase::Down, 150, 140, 100_000_000)),
            None
        );
        let g = rec.handle(touch(TouchPhase::Move, 350, 140, 110_000_000));
        assert!(matches!(g, Some(Gesture::Drag { dx: 200, dy: 0, .. })));
        assert!(!tracker.move_to(350, 140));
        assert_eq!(tracker.state(), PressState::Cancelled);
        // Moving back onto the button does not revive the press.
        assert!(!tracker.move_to(150, 140));
        assert_eq!(
            rec.handle(touch(TouchPhase::Up, 150, 140, 120_000_000)),
            Some(Gesture::DragEnd)
        );
        assert!(!tracker.release(150, 140));

        // Drag recognized while the finger is still inside the button:
        // the caller cancels the tracker when Gesture::Drag wins.
        assert!(tracker.begin(button, 150, 140));
        assert_eq!(
            rec.handle(touch(TouchPhase::Down, 150, 140, 200_000_000)),
            None
        );
        let g = rec.handle(touch(TouchPhase::Move, 190, 140, 210_000_000));
        assert!(matches!(g, Some(Gesture::Drag { .. })));
        tracker.cancel();
        assert!(!tracker.release(190, 140));
    }

    #[test]
    fn button_release_outside_never_fires() {
        let button = Rect {
            x: 10,
            y: 10,
            w: 50,
            h: 50,
        };
        let mut tracker = PressTracker::new();
        assert!(tracker.begin(button, 20, 20));
        // Finger leaves the tracked rect without a Move (jumpy Up).
        assert!(!tracker.release(100, 100));
        assert!(!tracker.is_pressed());
        // Move within rectangle stays tracked; cancel prevents release firing.
        assert!(tracker.begin(button, 20, 20));
        assert!(tracker.move_to(55, 55));
        tracker.cancel();
        assert!(!tracker.release(55, 55));
        // Extreme coordinates are safe.
        assert!(!tracker.begin(button, u32::MAX, u32::MAX));
        assert!(!rect_contains(button, u32::MAX, u32::MAX));
    }

    #[test]
    fn gesture_conflict_scroll_drag_does_not_press_key() {
        let mut kb = kb();
        let mut rec = GestureRecognizer::default();
        let a = *find_cap(&kb, "a");
        let (ax, ay) = center(&a);
        // Down captures the key for feedback.
        assert_eq!(rec.handle(touch(TouchPhase::Down, ax, ay, 0)), None);
        assert!(kb.press_start(ax, ay, 0));
        assert_eq!(kb.pressed_label(), Some("a"));
        // Move > slop and off the key: recognizer emits Drag (scroll) and
        // the press is cancelled.
        let moved_x = a.rect.x + a.rect.w + GestureConfig::DEFAULT.slop_px + 16;
        let g = rec.handle(touch(TouchPhase::Move, moved_x, ay, 10_000_000));
        assert!(matches!(g, Some(Gesture::Drag { .. })));
        assert!(!kb.press_move(moved_x, ay));
        assert!(!kb.is_pressed());
        assert_eq!(kb.pressed_label(), None);
        // Up ends drag; no tap and no key action.
        assert_eq!(
            rec.handle(touch(TouchPhase::Up, moved_x, ay, 20_000_000)),
            Some(Gesture::DragEnd)
        );
        assert_eq!(kb.press_end(moved_x, ay, 20_000_000), None);
        assert!(!kb.keycaps().iter().any(|c| c.active));

        // Even if the finger stays inside the key rectangle, once the
        // recognizer classifies the move as Drag the app cancels the key.
        assert!(kb.press_start(ax, ay, 100_000_000));
        assert_eq!(
            rec.handle(touch(TouchPhase::Down, ax, ay, 100_000_000)),
            None
        );
        let g = rec.handle(touch(
            TouchPhase::Move,
            ax + GestureConfig::DEFAULT.slop_px + 1,
            ay,
            110_000_000,
        ));
        assert!(matches!(g, Some(Gesture::Drag { .. })));
        assert!(kb.press_cancel());
        assert_eq!(kb.press_end(ax, ay, 120_000_000), None);
    }

    #[test]
    fn gesture_conflict_key_tap_emits_one_action_with_feedback() {
        let mut kb = kb();
        let mut rec = GestureRecognizer::default();
        let a = *find_cap(&kb, "a");
        let (ax, ay) = center(&a);
        assert_eq!(rec.handle(touch(TouchPhase::Down, ax, ay, 0)), None);
        assert!(kb.press_start(ax, ay, 0));
        assert!(kb.keycaps().iter().any(|c| c.label == "a" && c.active));
        assert_eq!(
            rec.handle(touch(TouchPhase::Up, ax, ay, 60_000_000)),
            Some(Gesture::Tap { x: ax, y: ay })
        );
        let action = kb.press_end(ax, ay, 60_000_000);
        assert_eq!(action, Some(UiAction::Insert('a')));
        assert!(!kb.keycaps().iter().any(|c| c.active));
    }

    #[test]
    fn gesture_conflict_drag_from_conversation_over_keyboard_scrolls_not_types() {
        let mut kb = kb();
        let mut rec = GestureRecognizer::default();
        let a = *find_cap(&kb, "a");
        let (ax, ay) = center(&a);
        // Drag begins in the conversation area far above the keyboard.
        let start_x = 500;
        let start_y = 200;
        assert!(rec
            .handle(touch(TouchPhase::Down, start_x, start_y, 0))
            .is_none());
        let g = rec.handle(touch(TouchPhase::Move, ax, ay, 10_000_000));
        // Distance from the Down point exceeds slop -> Drag, never Tap.
        assert!(matches!(g, Some(Gesture::Drag { .. })));
        // A realistic controller only feeds press_start for Down on the
        // keyboard; no key was captured here.
        assert!(!kb.is_pressed());
        assert_eq!(
            rec.handle(touch(TouchPhase::Up, ax, ay, 20_000_000)),
            Some(Gesture::DragEnd)
        );
        assert_eq!(kb.press_end(ax, ay, 20_000_000), None);
    }

    #[test]
    fn gesture_conflict_long_press_repeat_stops_on_drag_cancel() {
        let cfg = KeyboardConfig {
            min_target_px: 0,
            repeat_initial_ns: 100_000_000,
            repeat_interval_ns: 60_000_000,
            max_repeat_hz: 20,
        };
        let mut kb = VirtualKeyboard::with_config(
            Rect {
                x: 0,
                y: 480,
                w: 1024,
                h: 288,
            },
            cfg,
        );
        let del = *find_cap(&kb, "DEL");
        let (dx, dy) = center(&del);
        assert!(kb.press_start(dx, dy, 0));
        assert_eq!(kb.tick(99_999_999), None);
        assert_eq!(kb.tick(100_000_000), Some(UiAction::Backspace));
        // Finger moves and becomes a drag: cancel stops repeat immediately.
        assert!(kb.press_cancel());
        assert_eq!(kb.tick(200_000_000), None);
        assert!(!kb.is_pressed());
    }

    #[test]
    fn gesture_config_long_press_threshold_is_configurable() {
        let cfg = GestureConfig {
            slop_px: 20,
            max_tap_ns: 200_000_000,
            long_press_ns: 120_000_000,
            long_press_repeat_ns: 40_000_000,
            debounce_ns: 10_000_000,
        };
        let mut rec = GestureRecognizer::new(cfg);
        let ev = |phase, x, y, t| InputEvent::Touch {
            slot: 0,
            phase,
            x,
            y,
            t_ns: t,
        };
        assert_eq!(rec.handle(ev(TouchPhase::Down, 5, 5, 1_000_000_000)), None);
        assert_eq!(rec.tick(1_119_999_999), None);
        assert_eq!(
            rec.tick(1_120_000_000),
            Some(Gesture::LongPress { x: 5, y: 5 })
        );
        assert_eq!(
            rec.tick(1_160_000_000),
            Some(Gesture::LongPress { x: 5, y: 5 })
        );
        // Slop 20 accepts a 20 px move, rejects 21 px.
        rec.reset();
        rec.handle(ev(TouchPhase::Down, 100, 100, 0));
        assert!(rec.handle(ev(TouchPhase::Move, 120, 100, 1)).is_none());
        assert!(matches!(
            rec.handle(ev(TouchPhase::Move, 121, 100, 2)),
            Some(Gesture::Drag { .. })
        ));
    }

    #[test]
    fn out_of_range_touch_and_gesture_coordinates_never_panic() {
        let mut rec = GestureRecognizer::default();
        assert_eq!(
            rec.handle(touch(TouchPhase::Down, u32::MAX, u32::MAX, 0)),
            None
        );
        assert_eq!(
            rec.handle(touch(TouchPhase::Move, 0, 0, 1_000_000)),
            Some(Gesture::Drag {
                x: 0,
                y: 0,
                dx: i32::MIN,
                dy: i32::MIN,
            })
        );
        assert_eq!(
            rec.handle(touch(TouchPhase::Up, u32::MAX, u32::MAX, 2_000_000)),
            Some(Gesture::DragEnd)
        );
        rec.reset();
        rec.handle(touch(TouchPhase::Down, 0, 0, 10_000_000));
        assert!(rec.tick(10_000_000 + 500_000_000).is_some());
    }
}
