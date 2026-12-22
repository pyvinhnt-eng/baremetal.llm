//! Mapping of physical/emulated keys to high-level UI actions.
//!
//! Secondary input path: USB/virtio keyboards, and the phone's volume and
//! power buttons. Touch/gesture and the virtual keyboard remain the primary
//! input. Only key-down events produce actions; releases are ignored here
//! (the input driver still forwards them to the virtual keyboard layer for
//! modifier tracking).
//!
//! * `VolumeUp` / `VolumeDown` scroll.
//! * `Power` maps to `Cancel`. A platform with no cancellable work may treat
//!   `Cancel` as Back; `power_action` implements the cancel-or-back choice.
//! * Printable characters map to `Insert`, and editing/navigation keys map
//!   to their `UiAction` equivalents.

use platform_api::Key;

use super::UiAction;

/// How long after the last physical-key activity the signal stays active.
pub const PHYSICAL_KEYBOARD_TIMEOUT_NS: u64 = 60_000_000_000;

/// True for keys that come from a hardware/emulated keyboard rather than the
/// phone's volume/power side buttons.
pub const fn is_keyboard_key(key: Key) -> bool {
    !matches!(key, Key::VolumeUp | Key::VolumeDown | Key::Power)
}

/// Tracks physical keyboard/key events so the UI can hide the on-screen
/// keyboard while a hardware keyboard is active.
///
/// Feed every `platform_api::InputEvent::Key` to `record_event`; query
/// `physical_keyboard_active(now_ns)` from the render/input loop. Side buttons
/// (volume, power) do not count as keyboard activity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhysicalKeyboardState {
    last_event_ns: Option<u64>,
}

impl PhysicalKeyboardState {
    pub const fn new() -> Self {
        Self {
            last_event_ns: None,
        }
    }

    /// Records a hardware key event. Presses of keyboard keys mark physical
    /// keyboard activity; releases and side buttons do not. Returns whether
    /// the signal was refreshed.
    pub fn record_event(&mut self, key: Key, pressed: bool, now_ns: u64) -> bool {
        if pressed && is_keyboard_key(key) {
            self.last_event_ns = Some(now_ns);
            true
        } else {
            false
        }
    }

    /// True when a hardware keyboard key was pressed within the activity
    /// timeout before `now_ns`. Uses only the supplied monotonic clock.
    pub fn physical_keyboard_active(&self, now_ns: u64) -> bool {
        self.last_event_ns
            .is_some_and(|t| now_ns.saturating_sub(t) < PHYSICAL_KEYBOARD_TIMEOUT_NS)
    }

    /// Timestamp of the last recorded activity, if any.
    pub fn last_event_ns(&self) -> Option<u64> {
        self.last_event_ns
    }

    pub fn clear(&mut self) {
        self.last_event_ns = None;
    }
}

/// Maps a key event to a `UiAction`. Returns `None` for key releases.
pub fn map_key(key: Key, pressed: bool) -> Option<UiAction> {
    if !pressed {
        return None;
    }
    Some(match key {
        Key::Char(c) => UiAction::Insert(c),
        Key::Enter => UiAction::Submit,
        Key::Backspace => UiAction::Backspace,
        Key::Delete => UiAction::Delete,
        Key::Left => UiAction::CursorLeft,
        Key::Right => UiAction::CursorRight,
        Key::Up | Key::PageUp => UiAction::ScrollUp,
        Key::Down | Key::PageDown => UiAction::ScrollDown,
        Key::Home => UiAction::CursorHome,
        Key::End => UiAction::CursorEnd,
        Key::Tab => UiAction::Submit,
        Key::Escape => UiAction::Back,
        Key::VolumeUp => UiAction::ScrollUp,
        Key::VolumeDown => UiAction::ScrollDown,
        Key::Power => UiAction::Cancel,
    })
}

/// Power-button behavior: cancel an active generation/benchmark, otherwise
/// act as Back.
pub const fn power_action(engine_active: bool) -> UiAction {
    if engine_active {
        UiAction::Cancel
    } else {
        UiAction::Back
    }
}

/// Maps a key event and applies the cancel-or-back choice for Power.
pub fn map_key_with_context(key: Key, pressed: bool, engine_active: bool) -> Option<UiAction> {
    if !pressed {
        return None;
    }
    if key == Key::Power {
        Some(power_action(engine_active))
    } else {
        map_key(key, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_and_power_buttons() {
        assert_eq!(map_key(Key::VolumeUp, true), Some(UiAction::ScrollUp));
        assert_eq!(map_key(Key::VolumeDown, true), Some(UiAction::ScrollDown));
        assert_eq!(map_key(Key::Power, true), Some(UiAction::Cancel));
        assert_eq!(map_key(Key::VolumeUp, false), None);
        assert_eq!(map_key(Key::Power, false), None);
        assert_eq!(power_action(true), UiAction::Cancel);
        assert_eq!(power_action(false), UiAction::Back);
        assert_eq!(
            map_key_with_context(Key::Power, true, false),
            Some(UiAction::Back)
        );
        assert_eq!(
            map_key_with_context(Key::Power, true, true),
            Some(UiAction::Cancel)
        );
    }

    #[test]
    fn editing_and_navigation_keys() {
        assert_eq!(map_key(Key::Char('a'), true), Some(UiAction::Insert('a')));
        assert_eq!(map_key(Key::Enter, true), Some(UiAction::Submit));
        assert_eq!(map_key(Key::Backspace, true), Some(UiAction::Backspace));
        assert_eq!(map_key(Key::Delete, true), Some(UiAction::Delete));
        assert_eq!(map_key(Key::Left, true), Some(UiAction::CursorLeft));
        assert_eq!(map_key(Key::Right, true), Some(UiAction::CursorRight));
        assert_eq!(map_key(Key::Home, true), Some(UiAction::CursorHome));
        assert_eq!(map_key(Key::End, true), Some(UiAction::CursorEnd));
        assert_eq!(map_key(Key::Up, true), Some(UiAction::ScrollUp));
        assert_eq!(map_key(Key::Down, true), Some(UiAction::ScrollDown));
        assert_eq!(map_key(Key::PageUp, true), Some(UiAction::ScrollUp));
        assert_eq!(map_key(Key::PageDown, true), Some(UiAction::ScrollDown));
        assert_eq!(map_key(Key::Escape, true), Some(UiAction::Back));
        assert_eq!(map_key(Key::Tab, true), Some(UiAction::Submit));
        assert_eq!(map_key(Key::Char('z'), false), None);
    }

    #[test]
    fn physical_keyboard_active_signal_tracks_keyboard_activity() {
        let mut state = PhysicalKeyboardState::new();
        assert!(!state.physical_keyboard_active(0));
        // Volume/power side buttons do not hide the soft keyboard.
        assert!(!state.record_event(Key::VolumeUp, true, 1_000));
        assert!(!state.record_event(Key::Power, true, 1_000));
        assert!(!state.physical_keyboard_active(1_000));
        // A hardware/emulated keyboard key activates the signal.
        assert!(state.record_event(Key::Char('a'), true, 1_000_000_000));
        assert_eq!(state.last_event_ns(), Some(1_000_000_000));
        assert!(state.physical_keyboard_active(1_000_000_000));
        assert!(state.physical_keyboard_active(1_000_000_000 + PHYSICAL_KEYBOARD_TIMEOUT_NS - 1));
        assert!(!state.physical_keyboard_active(1_000_000_000 + PHYSICAL_KEYBOARD_TIMEOUT_NS));
        // Releases do not extend activity.
        assert!(!state.record_event(Key::Enter, false, 1_000_000_000 + 30_000_000_000));
        assert_eq!(state.last_event_ns(), Some(1_000_000_000));
        // A later key press refreshes the timeout.
        assert!(state.record_event(Key::Backspace, true, 50_000_000_000));
        assert!(state.physical_keyboard_active(100_000_000_000));
        // Clock values before the recorded timestamp are safe.
        assert!(state.physical_keyboard_active(0));
        state.clear();
        assert!(!state.physical_keyboard_active(50_000_000_000));
        assert!(!is_keyboard_key(Key::VolumeDown));
        assert!(is_keyboard_key(Key::Char('x')));
    }
}
