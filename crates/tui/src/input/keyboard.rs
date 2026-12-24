//! Virtual keyboard computed for any keyboard rectangle.
//!
//! Layout
//! ------
//! Four rows of keys are laid out to fit the supplied `Rect` (computed in
//! pixels from the rect only; no font metrics are assumed). Three layers are
//! available:
//!
//! * **Letters** (`qwertyuiop` / `asdfghjkl` / Shift + `zxcvbnm` + DEL /
//!   `?123` + cursor-left + SPACE + cursor-right + HIDE + ENTER).
//! * **Numbers** (`1234567890` / common punctuation / HOME, END and more
//!   punctuation / `#+=` + ABC + DEL + cursor keys + HIDE + ENTER).
//! * **Symbols** (every printable ASCII punctuation character split across
//!   three rows / `123` + ABC + DEL + cursor keys + HIDE + ENTER).
//!
//! Every printable ASCII character (U+0020..=U+007E) is reachable: letters
//! directly, uppercase through Shift, digits on the Numbers layer, and all
//! punctuation on the Symbols layer (common punctuation is also duplicated on
//! Numbers). Shift is one-shot: it uppercases exactly one letter and then
//! reverts. Tapping Shift twice within `DOUBLE_TAP_NS` latches Caps Lock
//! (labels stay uppercase until Shift is tapped again).
//!
//! Touch targets
//! -------------
//! `min_touch_target_px` derives the minimum comfortable target height:
//!
//! * DPI known: `max(ceil(7 mm), ceil(48 dp))`.
//! * DPI unknown: `max(shorter_side / 10, 32)`. This yields 108 px on the
//!   1080x2400 portrait POCO F3 panel (~7 mm at its ~395 dpi pixel density),
//!   76 px on 1024x768 and 32 px on 320x480.
//!
//! `KeyboardConfig::for_font` ties a large-target option to the font size:
//! large font cells (>= 32 px) automatically request large targets, and an
//! explicit large-targets option adds 25 % to the base target. The layout
//! honours `min_target_px` whenever four rows can fit in the rect with the
//! requested minimum height; on tiny rects gaps shrink and then keys degrade
//! gracefully (still positive-sized and inside the supplied rect while any
//! space remains).
//!
//! Pressed-key feedback and repeat
//! -------------------------------
//! `press_start(x, y, now_ns)` captures a key, `press_move(x, y)` cancels the
//! press as soon as the finger leaves the captured key (moving back does not
//! reactivate it), `press_end(x, y, now_ns)` emits the `UiAction` only if the
//! release is still on the captured key, and `press_cancel()` cancels
//! explicitly (e.g. when a scroll drag wins). While pressed, the key's
//! `KeyCap::active` flag is true so rendering can show high-contrast inverted
//! feedback. `tick(now_ns)` implements Backspace auto-repeat with a
//! configurable initial delay and a bounded maximum rate; it emits at most one
//! action per call and never busy-loops. `press_at(x, y, now_ns)` preserves
//! the tap convenience path.
//!
//! Hit testing is `hit(x, y)`: exact key rectangle first (the same rectangle
//! that is drawn), then the nearest key within a tolerance of
//! `max(key_height / 3, 4)` pixels so fat-finger taps in the gaps still land
//! on a key. Out-of-range coordinates never panic.

use platform_api::Rect;

use super::{KeyCap, UiAction};

/// Window in which a second Shift tap latches Caps Lock.
pub const DOUBLE_TAP_NS: u64 = 300_000_000;
/// Maximum number of keys in any layer (the Symbols layer is the largest: 40).
pub const MAX_KEYS: usize = 48;
/// Hard upper bound on key auto-repeat rate.
pub const MAX_REPEAT_HZ: u32 = 20;
/// Large-font threshold at which large touch targets are enabled by default.
pub const LARGE_FONT_H: u32 = 32;

/// Minimum comfortable touch target height in framebuffer pixels.
///
/// With a known DPI, targets cover at least 7 mm and at least 48 density
/// independent pixels (`48 * dpi / 160`). Without DPI, use one tenth of the
/// shorter framebuffer side, clamped to at least 32 px; on a 1080x2400
/// portrait panel that is 108 px (~7 mm at ~395 dpi).
pub fn min_touch_target_px(fb_w: u32, fb_h: u32, dpi: Option<u32>) -> u32 {
    match dpi {
        Some(d) if d > 0 => {
            let d = d as u64;
            // ceil(d * 7 / 25.4) = ceil(d * 35 / 127)
            let seven_mm = (d * 35).div_ceil(127) as u32;
            // ceil(d * 48 / 160)
            let dp48 = (d * 48).div_ceil(160) as u32;
            seven_mm.max(dp48).max(1)
        }
        _ => {
            let short = fb_w.min(fb_h);
            (short / 10).max(32)
        }
    }
}

/// Whether large touch targets are active for a font cell height.
///
/// Large cells (Spleen 16x32, `font_h >= 32`) imply the large-target mode;
/// callers may also enable it explicitly through the accessibility setting.
pub fn large_targets_for_font(font_h: u32, large_targets_enabled: bool) -> bool {
    large_targets_enabled || font_h >= LARGE_FONT_H
}

/// Effective keyboard minimum target height for a display and font choice.
///
/// The base is `max(min_touch_target_px(..), font_h)` so labels never need a
/// cell taller than a key; when large targets are active (explicitly or because
/// `font_h >= 32`) the result grows by 25 % (rounded down).
pub fn keyboard_min_target_px(
    font_h: u32,
    fb_w: u32,
    fb_h: u32,
    dpi: Option<u32>,
    large_targets_enabled: bool,
) -> u32 {
    let base = min_touch_target_px(fb_w, fb_h, dpi).max(font_h);
    if large_targets_for_font(font_h, large_targets_enabled) {
        base.saturating_add(base / 4)
    } else {
        base
    }
}

/// Keyboard layout and repeat timing configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyboardConfig {
    /// Minimum key height in pixels when the keyboard rect can fit it.
    /// Zero disables the minimum (the rect is filled naturally).
    pub min_target_px: u32,
    /// Delay from `press_start` before the first repeat action.
    pub repeat_initial_ns: u64,
    /// Requested interval between repeat actions.
    pub repeat_interval_ns: u64,
    /// Hard rate cap for repeats (clamped to `MAX_REPEAT_HZ`).
    pub max_repeat_hz: u32,
}

impl KeyboardConfig {
    pub const DEFAULT: Self = Self {
        min_target_px: 0,
        repeat_initial_ns: 400_000_000,
        repeat_interval_ns: 60_000_000,
        max_repeat_hz: MAX_REPEAT_HZ,
    };

    /// Configuration derived from font size, framebuffer size and DPI.
    pub fn for_font(
        font_h: u32,
        fb_w: u32,
        fb_h: u32,
        dpi: Option<u32>,
        large_targets: bool,
    ) -> Self {
        Self {
            min_target_px: keyboard_min_target_px(font_h, fb_w, fb_h, dpi, large_targets),
            ..Self::DEFAULT
        }
    }

    /// Configuration requesting a specific minimum key height.
    pub fn with_min_target(min_target_px: u32) -> Self {
        Self {
            min_target_px,
            ..Self::DEFAULT
        }
    }

    /// Effective repeat interval after applying the bounded maximum rate.
    pub fn effective_repeat_interval_ns(&self) -> u64 {
        let hz = self.max_repeat_hz.clamp(1, MAX_REPEAT_HZ) as u64;
        let rate_floor = 1_000_000_000u64.div_ceil(hz);
        self.repeat_interval_ns.max(rate_floor).max(1)
    }
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Logical keyboard layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardLayer {
    Letters,
    Numbers,
    Symbols,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Ch(char),
    Shift,
    Backspace,
    Layer(KeyboardLayer),
    Space,
    Enter,
    Left,
    Right,
    Home,
    End,
    Hide,
}

use Key::{Backspace, Ch, End, Enter, Hide as HideKey, Home, Left, Right, Shift, Space};

const LETTER_ROW0: &[Key] = &[
    Ch('q'),
    Ch('w'),
    Ch('e'),
    Ch('r'),
    Ch('t'),
    Ch('y'),
    Ch('u'),
    Ch('i'),
    Ch('o'),
    Ch('p'),
];
const LETTER_ROW1: &[Key] = &[
    Ch('a'),
    Ch('s'),
    Ch('d'),
    Ch('f'),
    Ch('g'),
    Ch('h'),
    Ch('j'),
    Ch('k'),
    Ch('l'),
];
const LETTER_ROW2: &[Key] = &[
    Shift,
    Ch('z'),
    Ch('x'),
    Ch('c'),
    Ch('v'),
    Ch('b'),
    Ch('n'),
    Ch('m'),
    Backspace,
];
const LETTER_ROW3: &[Key] = &[
    Key::Layer(KeyboardLayer::Numbers),
    Left,
    Space,
    Right,
    HideKey,
    Enter,
];

const NUMBER_ROW0: &[Key] = &[
    Ch('1'),
    Ch('2'),
    Ch('3'),
    Ch('4'),
    Ch('5'),
    Ch('6'),
    Ch('7'),
    Ch('8'),
    Ch('9'),
    Ch('0'),
];
const NUMBER_ROW1: &[Key] = &[
    Ch('-'),
    Ch('_'),
    Ch('+'),
    Ch('='),
    Ch('/'),
    Ch('\\'),
    Ch(':'),
    Ch(';'),
    Ch(','),
    Ch('.'),
];
const NUMBER_ROW2: &[Key] = &[
    Home,
    End,
    Ch('('),
    Ch(')'),
    Ch('['),
    Ch(']'),
    Ch('@'),
    Ch('#'),
];
const NUMBER_ROW3: &[Key] = &[
    Key::Layer(KeyboardLayer::Symbols),
    Key::Layer(KeyboardLayer::Letters),
    Backspace,
    Left,
    Space,
    Right,
    HideKey,
    Enter,
];

const SYMBOL_ROW0: &[Key] = &[
    Ch('!'),
    Ch('@'),
    Ch('#'),
    Ch('$'),
    Ch('%'),
    Ch('^'),
    Ch('&'),
    Ch('*'),
    Ch('('),
    Ch(')'),
    Ch('['),
    Ch(']'),
];
const SYMBOL_ROW1: &[Key] = &[
    Ch('{'),
    Ch('}'),
    Ch(';'),
    Ch(':'),
    Ch('\''),
    Ch('"'),
    Ch(','),
    Ch('.'),
    Ch('/'),
    Ch('\\'),
    Ch('<'),
    Ch('>'),
];
const SYMBOL_ROW2: &[Key] = &[
    Ch('`'),
    Ch('~'),
    Ch('-'),
    Ch('_'),
    Ch('='),
    Ch('+'),
    Ch('|'),
    Ch('?'),
];
const SYMBOL_ROW3: &[Key] = &[
    Key::Layer(KeyboardLayer::Numbers),
    Key::Layer(KeyboardLayer::Letters),
    Backspace,
    Left,
    Space,
    Right,
    HideKey,
    Enter,
];

const LETTER_ROWS: &[&[Key]] = &[LETTER_ROW0, LETTER_ROW1, LETTER_ROW2, LETTER_ROW3];
const NUMBER_ROWS: &[&[Key]] = &[NUMBER_ROW0, NUMBER_ROW1, NUMBER_ROW2, NUMBER_ROW3];
const SYMBOL_ROWS: &[&[Key]] = &[SYMBOL_ROW0, SYMBOL_ROW1, SYMBOL_ROW2, SYMBOL_ROW3];

/// Single-character labels for printable ASCII U+0020..=U+007E.
const ASCII_LABELS: [&str; 95] = [
    " ", "!", "\"", "#", "$", "%", "&", "'", "(", ")", "*", "+", ",", "-", ".", "/", "0", "1", "2",
    "3", "4", "5", "6", "7", "8", "9", ":", ";", "<", "=", ">", "?", "@", "A", "B", "C", "D", "E",
    "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X",
    "Y", "Z", "[", "\\", "]", "^", "_", "`", "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k",
    "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z", "{", "|", "}", "~",
];

fn ascii_label(c: char) -> &'static str {
    let code = c as usize;
    if (0x20..=0x7e).contains(&code) {
        ASCII_LABELS[code - 0x20]
    } else {
        "?"
    }
}

fn weight(k: Key) -> u32 {
    match k {
        Space => 10,
        Shift | Backspace | Left | Right | Key::Layer(_) => 3,
        Home | End | HideKey | Enter => 4,
        Ch(_) => 2,
    }
}

/// Stateful virtual keyboard bound to a keyboard rectangle.
#[derive(Clone, Debug)]
pub struct VirtualKeyboard {
    rect: Rect,
    cfg: KeyboardConfig,
    keys: [Key; MAX_KEYS],
    len: usize,
    caps: [KeyCap; MAX_KEYS],
    cap_count: usize,
    layer: KeyboardLayer,
    hidden: bool,
    one_shot_shift: bool,
    caps_lock: bool,
    last_shift_tap_ns: Option<u64>,
    key_h: u32,
    pressed: Option<usize>,
    repeat_next_ns: Option<u64>,
    repeat_fired: bool,
}

impl VirtualKeyboard {
    pub fn new(rect: Rect) -> Self {
        Self::with_config(rect, KeyboardConfig::DEFAULT)
    }

    pub fn with_config(rect: Rect, cfg: KeyboardConfig) -> Self {
        let mut kb = Self {
            rect,
            cfg,
            keys: [Ch(' '); MAX_KEYS],
            len: 0,
            caps: [KeyCap {
                rect: Rect::default(),
                label: "",
                active: false,
            }; MAX_KEYS],
            cap_count: 0,
            layer: KeyboardLayer::Letters,
            hidden: false,
            one_shot_shift: false,
            caps_lock: false,
            last_shift_tap_ns: None,
            key_h: 1,
            pressed: None,
            repeat_next_ns: None,
            repeat_fired: false,
        };
        kb.rebuild();
        kb
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn config(&self) -> KeyboardConfig {
        self.cfg
    }

    /// Updates layout/repeat configuration. Cancels any active press.
    pub fn set_config(&mut self, cfg: KeyboardConfig) {
        if self.cfg != cfg {
            self.cfg = cfg;
            self.pressed = None;
            self.repeat_next_ns = None;
            self.repeat_fired = false;
            self.rebuild();
        }
    }

    /// Rebinds the keyboard to a new rectangle (e.g. rotation or font size
    /// change) and recomputes every key rectangle.
    pub fn set_rect(&mut self, rect: Rect) {
        if self.rect != rect {
            self.rect = rect;
            self.pressed = None;
            self.repeat_next_ns = None;
            self.repeat_fired = false;
            self.rebuild();
        }
    }

    /// Current key caps for rendering, in row-major order. `active` is true
    /// for engaged Shift/Caps Lock and for the currently pressed key.
    pub fn keycaps(&self) -> &[KeyCap] {
        &self.caps[..self.cap_count]
    }

    pub fn layer(&self) -> KeyboardLayer {
        self.layer
    }

    /// True when the Symbols layer is active.
    pub fn symbols_layer(&self) -> bool {
        self.layer == KeyboardLayer::Symbols
    }

    /// True when the Numbers layer is active.
    pub fn numbers_layer(&self) -> bool {
        self.layer == KeyboardLayer::Numbers
    }

    /// True when the on-screen keyboard is hidden (only a SHOW key remains).
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        if self.hidden != hidden {
            self.hidden = hidden;
            self.pressed = None;
            self.repeat_next_ns = None;
            self.repeat_fired = false;
            self.rebuild();
        }
    }

    /// True when Shift is armed (one-shot or caps lock).
    pub fn shift_active(&self) -> bool {
        self.one_shot_shift || self.caps_lock
    }

    /// True when Caps Lock is latched.
    pub fn caps_locked(&self) -> bool {
        self.caps_lock
    }

    /// Index of the key currently held down, if any.
    pub fn pressed_index(&self) -> Option<usize> {
        self.pressed
    }

    /// Label of the key currently held down, if any.
    pub fn pressed_label(&self) -> Option<&'static str> {
        let idx = self.pressed?;
        self.caps.get(idx).map(|c| c.label)
    }

    pub fn is_pressed(&self) -> bool {
        self.pressed.is_some()
    }

    fn tolerance(&self) -> i128 {
        ((self.key_h / 3).max(4)) as i128
    }

    /// Hit tests `(x, y)`: an exact key rectangle wins, otherwise the nearest
    /// key within a tolerance of `max(key_height / 3, 4)` pixels. Uses
    /// widened arithmetic so out-of-range `u32` coordinates never overflow.
    pub fn hit(&self, x: u32, y: u32) -> Option<usize> {
        for (i, cap) in self.caps[..self.cap_count].iter().enumerate() {
            let r = cap.rect;
            if r.w > 0
                && r.h > 0
                && x >= r.x
                && x < r.x.saturating_add(r.w)
                && y >= r.y
                && y < r.y.saturating_add(r.h)
            {
                return Some(i);
            }
        }
        let tol = self.tolerance();
        let tol2 = tol * tol;
        let px = x as i128;
        let py = y as i128;
        let mut best: Option<(i128, usize)> = None;
        for (i, cap) in self.caps[..self.cap_count].iter().enumerate() {
            let r = cap.rect;
            if r.w == 0 || r.h == 0 {
                continue;
            }
            let rx = r.x as i128;
            let ry = r.y as i128;
            let rw = r.w as i128;
            let rh = r.h as i128;
            let dx = if px < rx {
                rx - px
            } else if px >= rx + rw {
                px - (rx + rw) + 1
            } else {
                0
            };
            let dy = if py < ry {
                ry - py
            } else if py >= ry + rh {
                py - (ry + rh) + 1
            } else {
                0
            };
            let dist2 = dx * dx + dy * dy;
            if dist2 <= tol2 && best.is_none_or(|(d, _)| dist2 < d) {
                best = Some((dist2, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// Key cap under `(x, y)`, including nearest-key tolerance.
    pub fn hit_keycap(&self, x: u32, y: u32) -> Option<&KeyCap> {
        self.hit(x, y).map(|i| &self.caps[i])
    }

    fn label_for(&self, key: Key) -> &'static str {
        match key {
            Ch(c) => {
                let upper = self.layer == KeyboardLayer::Letters
                    && c.is_ascii_lowercase()
                    && self.shift_active();
                if upper {
                    ascii_label(c.to_ascii_uppercase())
                } else {
                    ascii_label(c)
                }
            }
            Shift => "SHIFT",
            Backspace => "DEL",
            Key::Layer(target) => match (self.layer, target) {
                (KeyboardLayer::Letters, _) => "?123",
                (KeyboardLayer::Numbers, KeyboardLayer::Symbols) => "#+=",
                (KeyboardLayer::Symbols, KeyboardLayer::Numbers) => "123",
                _ => "ABC",
            },
            Space => "SPACE",
            Enter => "ENTER",
            Left => "<",
            Right => ">",
            Home => "HOME",
            End => "END",
            HideKey => {
                if self.hidden {
                    "SHOW"
                } else {
                    "HIDE"
                }
            }
        }
    }

    fn key_active(&self, key: Key) -> bool {
        match key {
            Shift => self.shift_active(),
            _ => false,
        }
    }

    fn rows_for(layer: KeyboardLayer) -> &'static [&'static [Key]] {
        match layer {
            KeyboardLayer::Letters => LETTER_ROWS,
            KeyboardLayer::Numbers => NUMBER_ROWS,
            KeyboardLayer::Symbols => SYMBOL_ROWS,
        }
    }

    fn rebuild(&mut self) {
        self.len = 0;
        self.cap_count = 0;
        if self.rect.w == 0 || self.rect.h == 0 {
            self.key_h = 0;
            return;
        }
        if self.hidden {
            self.key_h = self.rect.h;
            self.keys[0] = HideKey;
            self.caps[0] = KeyCap {
                rect: self.rect,
                label: self.label_for(HideKey),
                active: self.pressed == Some(0),
            };
            self.len = 1;
            self.cap_count = 1;
            return;
        }
        let rows = Self::rows_for(self.layer);
        let row_count = rows.len() as u32;
        let w = self.rect.w;
        let h = self.rect.h;
        let preferred_gap = (h / 64).max(2);
        let mut gap = preferred_gap;
        let min_target = self.cfg.min_target_px;
        if min_target > 0 && h >= min_target.saturating_mul(row_count) {
            let max_gap = (h - min_target * row_count) / (row_count + 1);
            gap = gap.min(max_gap);
        } else if gap.saturating_mul(row_count + 1).saturating_add(row_count) > h {
            gap = h.saturating_sub(row_count) / (row_count + 1);
        }
        let usable_h = h.saturating_sub(gap.saturating_mul(row_count + 1));
        let key_h = (usable_h / row_count.max(1)).max(1).min(h);
        self.key_h = key_h;
        let bottom = self.rect.y.saturating_add(h);

        for (row_idx, row) in rows.iter().enumerate() {
            if row.is_empty() {
                continue;
            }
            let y = self
                .rect
                .y
                .saturating_add(gap)
                .saturating_add((row_idx as u32).saturating_mul(key_h.saturating_add(gap)));
            if y >= bottom || y.saturating_add(key_h) > bottom {
                // Degrade gracefully on unusually short rects: skip rows that
                // cannot be drawn inside the rect.
                continue;
            }
            let n = row.len() as u32;
            let margin = gap;
            let row_gap = if w
                <= margin
                    .saturating_mul(2)
                    .saturating_add(gap.saturating_mul(n.saturating_sub(1)))
            {
                0
            } else {
                gap
            };
            let row_margin = if row_gap == 0 && w <= margin.saturating_mul(2) {
                0
            } else {
                margin
            };
            let avail = w.saturating_sub(
                row_margin
                    .saturating_mul(2)
                    .saturating_add(row_gap.saturating_mul(n.saturating_sub(1))),
            );
            let total_weight: u32 = row.iter().map(|k| weight(*k)).sum();
            let mut x = self.rect.x.saturating_add(row_margin);
            let mut remaining = avail;
            for (i, &key) in row.iter().enumerate() {
                let is_last = i + 1 == row.len();
                let kw = if is_last {
                    remaining
                } else {
                    let computed =
                        ((avail as u64 * weight(key) as u64) / total_weight.max(1) as u64) as u32;
                    computed.min(remaining)
                };
                remaining = remaining.saturating_sub(kw);
                if self.len < MAX_KEYS {
                    let idx = self.len;
                    let label = self.label_for(key);
                    let active = self.key_active(key) || self.pressed == Some(idx);
                    self.keys[idx] = key;
                    self.caps[idx] = KeyCap {
                        rect: Rect {
                            x,
                            y,
                            w: kw,
                            h: key_h,
                        },
                        label,
                        active,
                    };
                    self.len += 1;
                    self.cap_count = self.len;
                }
                x = x.saturating_add(kw).saturating_add(row_gap);
            }
        }
    }

    fn repeatable(key: Key) -> bool {
        matches!(key, Backspace)
    }

    fn apply_key(&mut self, idx: usize, now_ns: u64) -> Option<UiAction> {
        let key = *self.keys.get(idx)?;
        let action = match key {
            Ch(c) => {
                let out = if self.layer == KeyboardLayer::Letters
                    && c.is_ascii_lowercase()
                    && self.shift_active()
                {
                    c.to_ascii_uppercase()
                } else {
                    c
                };
                if self.one_shot_shift {
                    self.one_shot_shift = false;
                }
                Some(UiAction::Insert(out))
            }
            Shift => {
                if self.caps_lock {
                    self.caps_lock = false;
                    self.one_shot_shift = false;
                    self.last_shift_tap_ns = None;
                } else if self.one_shot_shift {
                    let double = self
                        .last_shift_tap_ns
                        .is_some_and(|t| now_ns >= t && now_ns.saturating_sub(t) <= DOUBLE_TAP_NS);
                    if double {
                        self.caps_lock = true;
                        self.one_shot_shift = false;
                        self.last_shift_tap_ns = None;
                    } else {
                        self.one_shot_shift = false;
                        self.last_shift_tap_ns = Some(now_ns);
                    }
                } else {
                    self.one_shot_shift = true;
                    self.last_shift_tap_ns = Some(now_ns);
                }
                None
            }
            Key::Layer(target) => {
                self.layer = target;
                self.one_shot_shift = false;
                self.last_shift_tap_ns = None;
                None
            }
            Backspace => Some(UiAction::Backspace),
            Space => {
                if self.one_shot_shift {
                    self.one_shot_shift = false;
                }
                Some(UiAction::Insert(' '))
            }
            Enter => Some(UiAction::Submit),
            Left => Some(UiAction::CursorLeft),
            Right => Some(UiAction::CursorRight),
            Home => Some(UiAction::CursorHome),
            End => Some(UiAction::CursorEnd),
            HideKey => {
                self.hidden = !self.hidden;
                Some(UiAction::ToggleKeyboard)
            }
        };
        self.rebuild();
        action
    }

    /// Starts a press on the key under `(x, y)`. Returns `true` if a key was
    /// captured for pressed feedback and possible release. `now_ns` schedules
    /// Backspace auto-repeat for repeatable keys.
    pub fn press_start(&mut self, x: u32, y: u32, now_ns: u64) -> bool {
        if self.pressed.is_some() {
            return false;
        }
        let Some(idx) = self.hit(x, y) else {
            return false;
        };
        let Some(&key) = self.keys.get(idx) else {
            return false;
        };
        self.pressed = Some(idx);
        self.repeat_fired = false;
        self.repeat_next_ns = if Self::repeatable(key) {
            Some(now_ns.saturating_add(self.cfg.repeat_initial_ns))
        } else {
            None
        };
        self.rebuild();
        true
    }

    /// True if `(x, y)` is on key `idx` or has only slid slightly off it.
    fn stays_on(&self, idx: usize, x: u32, y: u32) -> bool {
        let r = self.caps[idx].rect;
        let tol = self.tolerance();
        let (px, py) = (x as i128, y as i128);
        px >= r.x as i128 - tol
            && px < r.x as i128 + r.w as i128 + tol
            && py >= r.y as i128 - tol
            && py < r.y as i128 + r.h as i128 + tol
    }

    /// Moves the held finger to `(x, y)`. Sliding further than the key
    /// tolerance cancels the press; moving back does not reactivate it. Returns whether the
    /// press is still active.
    pub fn press_move(&mut self, x: u32, y: u32) -> bool {
        let Some(idx) = self.pressed else {
            return false;
        };
        if !self.stays_on(idx, x, y) {
            self.cancel_press();
            return false;
        }
        true
    }

    /// Explicitly cancels the current press (e.g. a scroll drag won).
    pub fn press_cancel(&mut self) -> bool {
        if self.pressed.is_none() {
            return false;
        }
        self.cancel_press();
        true
    }

    fn cancel_press(&mut self) {
        self.pressed = None;
        self.repeat_next_ns = None;
        self.repeat_fired = false;
        self.rebuild();
    }

    /// Completes the held press at `(x, y)`. Emits the key's `UiAction` only
    /// if the release is still on the captured key; otherwise it cancels.
    pub fn press_end(&mut self, x: u32, y: u32, now_ns: u64) -> Option<UiAction> {
        let idx = self.pressed?;
        let repeat_fired = self.repeat_fired;
        self.pressed = None;
        self.repeat_next_ns = None;
        self.repeat_fired = false;
        if repeat_fired || !self.stays_on(idx, x, y) {
            // Auto-repeat already emitted the action while held, or the
            // release is outside the key: no extra action on release.
            self.rebuild();
            return None;
        }
        self.apply_key(idx, now_ns)
    }

    /// Releases the held key where it is: a second finger went down
    /// (rollover). Emits its action unless auto-repeat already did.
    pub fn press_commit(&mut self, now_ns: u64) -> Option<UiAction> {
        let idx = self.pressed.take()?;
        let repeat_fired = core::mem::take(&mut self.repeat_fired);
        self.repeat_next_ns = None;
        if repeat_fired {
            self.rebuild();
            return None;
        }
        self.apply_key(idx, now_ns)
    }

    /// Advances key auto-repeat for the held key (Backspace). Emits at most
    /// one action per call, only after the configured initial delay and no
    /// faster than `KeyboardConfig::effective_repeat_interval_ns`. The caller
    /// supplies the monotonic platform clock; no busy-waiting occurs here.
    pub fn tick(&mut self, now_ns: u64) -> Option<UiAction> {
        let Some(idx) = self.pressed else {
            self.repeat_next_ns = None;
            return None;
        };
        if !matches!(self.keys.get(idx), Some(Backspace)) {
            self.repeat_next_ns = None;
            return None;
        }
        let next = self.repeat_next_ns?;
        if now_ns < next {
            return None;
        }
        let interval = self.cfg.effective_repeat_interval_ns();
        self.repeat_next_ns = Some(now_ns.saturating_add(interval));
        self.repeat_fired = true;
        Some(UiAction::Backspace)
    }

    /// Convenience tap: press and release at the same point.
    pub fn press_at(&mut self, x: u32, y: u32, now_ns: u64) -> Option<UiAction> {
        if !self.press_start(x, y, now_ns) {
            return None;
        }
        self.press_end(x, y, now_ns)
    }

    /// Convenience wrapper with timestamp 0 (double-tap Shift needs
    /// `press_at` with real timestamps).
    pub fn press(&mut self, x: u32, y: u32) -> Option<UiAction> {
        self.press_at(x, y, 0)
    }

    /// Legacy long-press entry point: held on DEL it emits Backspace. Other
    /// keys ignore long press. (New callers should use `press_start`/`tick`.)
    pub fn long_press_at(&mut self, x: u32, y: u32) -> Option<UiAction> {
        let idx = self.hit(x, y)?;
        if matches!(self.keys.get(idx), Some(Backspace)) {
            Some(UiAction::Backspace)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    fn kb_1080() -> VirtualKeyboard {
        VirtualKeyboard::new(Rect {
            x: 0,
            y: 2112,
            w: 1080,
            h: 288,
        })
    }

    fn kb_1024() -> VirtualKeyboard {
        VirtualKeyboard::new(Rect {
            x: 0,
            y: 480,
            w: 1024,
            h: 288,
        })
    }

    fn center(cap: &KeyCap) -> (u32, u32) {
        (cap.rect.x + cap.rect.w / 2, cap.rect.y + cap.rect.h / 2)
    }

    fn find_label<'a>(kb: &'a VirtualKeyboard, label: &str) -> &'a KeyCap {
        kb.keycaps()
            .iter()
            .find(|c| c.label == label)
            .expect("label present")
    }

    fn tap_label(kb: &mut VirtualKeyboard, label: &str, now: u64) -> Option<UiAction> {
        let cap = *find_label(kb, label);
        let (x, y) = center(&cap);
        kb.press_at(x, y, now)
    }

    fn tap_label_no_action(kb: &mut VirtualKeyboard, label: &str, now: u64) {
        let cap = *find_label(kb, label);
        let (x, y) = center(&cap);
        assert_eq!(kb.press_at(x, y, now), None);
    }

    #[test]
    fn min_touch_target_px_uses_dpi_or_short_side_rule() {
        // Without DPI: short side / 10, clamped to 32.
        assert_eq!(min_touch_target_px(1080, 2400, None), 108);
        assert!(min_touch_target_px(1080, 2400, None) >= 96);
        assert_eq!(min_touch_target_px(2400, 1080, None), 108);
        assert_eq!(min_touch_target_px(1024, 768, None), 76);
        assert_eq!(min_touch_target_px(320, 480, None), 32);
        assert_eq!(min_touch_target_px(0, 0, None), 32);
        // With DPI: max(ceil(7 mm), ceil(48 dp)).
        assert_eq!(min_touch_target_px(1080, 2400, Some(400)), 120);
        assert_eq!(min_touch_target_px(1080, 2400, Some(395)), 119);
        assert_eq!(min_touch_target_px(1080, 2400, Some(160)), 48);
        // DPI 0 is unknown and falls back to the short-side rule.
        assert_eq!(min_touch_target_px(1024, 768, Some(0)), 76);
        assert!(min_touch_target_px(1080, 2400, Some(600)) >= 180);
    }

    #[test]
    fn large_target_option_is_tied_to_font_size() {
        assert!(!large_targets_for_font(16, false));
        assert!(large_targets_for_font(32, false));
        assert!(large_targets_for_font(16, true));

        // Small font, no option: base min target.
        assert_eq!(keyboard_min_target_px(16, 1080, 2400, None, false), 108);
        // Large font automatically grows the target by 25 %.
        assert_eq!(keyboard_min_target_px(32, 1080, 2400, None, false), 135);
        // Explicit option also grows, and never shrinks below the font cell.
        assert_eq!(keyboard_min_target_px(16, 1080, 2400, None, true), 135);
        assert_eq!(keyboard_min_target_px(64, 320, 480, None, false), 80);
    }

    #[test]
    fn layout_honours_min_target_height_when_rect_allows() {
        let cfg = KeyboardConfig::for_font(32, 1080, 2400, None, false);
        assert_eq!(cfg.min_target_px, 135);
        let rect = Rect {
            x: 0,
            y: 1500,
            w: 1080,
            h: 620,
        };
        let kb = VirtualKeyboard::with_config(rect, cfg);
        assert!(!kb.keycaps().is_empty());
        for cap in kb.keycaps() {
            assert!(cap.rect.h >= cfg.min_target_px, "{cap:?}");
            assert!(cap.rect.w > 0 && cap.rect.h > 0);
            assert!(cap.rect.x >= rect.x && cap.rect.y >= rect.y);
            assert!(cap.rect.x + cap.rect.w <= rect.x + rect.w);
            assert!(cap.rect.y + cap.rect.h <= rect.y + rect.h);
        }
        // Degrades gracefully when the rect is too short for the target.
        let tiny = VirtualKeyboard::with_config(
            Rect {
                x: 5,
                y: 7,
                w: 320,
                h: 64,
            },
            cfg,
        );
        assert!(!tiny.keycaps().is_empty());
        for cap in tiny.keycaps() {
            assert!(cap.rect.w > 0 && cap.rect.h > 0);
            assert!(cap.rect.x >= 5 && cap.rect.y >= 7);
            assert!(cap.rect.x + cap.rect.w <= 325);
            assert!(cap.rect.y + cap.rect.h <= 71);
        }
        // Zero-area rects produce no keys and never panic.
        for rect in [
            Rect::default(),
            Rect {
                x: 0,
                y: 0,
                w: 10,
                h: 0,
            },
            Rect {
                x: u32::MAX - 5,
                y: u32::MAX - 3,
                w: 1000,
                h: 1000,
            },
        ] {
            let mut kb = VirtualKeyboard::with_config(rect, cfg);
            assert!(kb.keycaps().is_empty() || rect.w > 0 && rect.h > 0);
            assert_eq!(kb.press_at(0, 0, 0), None);
        }
    }

    #[test]
    fn keycaps_fit_inside_keyboard_rect() {
        for kb in [kb_1080(), kb_1024()] {
            let rect = kb.rect();
            assert_eq!(kb.keycaps().len(), 34);
            for cap in kb.keycaps() {
                assert!(cap.rect.w > 0 && cap.rect.h > 0, "{cap:?}");
                assert!(cap.rect.x >= rect.x);
                assert!(cap.rect.y >= rect.y);
                assert!(cap.rect.x + cap.rect.w <= rect.x + rect.w, "{cap:?}");
                assert!(cap.rect.y + cap.rect.h <= rect.y + rect.h, "{cap:?}");
            }
        }
    }

    #[test]
    fn numbers_and_symbols_layers_fit_and_navigate() {
        let mut kb = kb_1024();
        // Letters -> Numbers.
        tap_label_no_action(&mut kb, "?123", 0);
        assert!(kb.numbers_layer());
        assert_eq!(kb.keycaps().len(), 36);
        let rect = kb.rect();
        for cap in kb.keycaps() {
            assert!(cap.rect.x >= rect.x && cap.rect.y >= rect.y);
            assert!(cap.rect.x + cap.rect.w <= rect.x + rect.w);
            assert!(cap.rect.y + cap.rect.h <= rect.y + rect.h);
        }
        // Numbers -> Symbols.
        tap_label_no_action(&mut kb, "#+=", 1);
        assert!(kb.symbols_layer());
        assert_eq!(kb.keycaps().len(), 40);
        for cap in kb.keycaps() {
            assert!(cap.rect.x >= rect.x && cap.rect.y >= rect.y);
            assert!(cap.rect.x + cap.rect.w <= rect.x + rect.w);
            assert!(cap.rect.y + cap.rect.h <= rect.y + rect.h);
        }
        // Symbols -> Numbers -> Letters.
        tap_label_no_action(&mut kb, "123", 2);
        assert!(kb.numbers_layer());
        tap_label_no_action(&mut kb, "ABC", 3);
        assert_eq!(kb.layer(), KeyboardLayer::Letters);
    }

    #[test]
    fn every_printable_ascii_char_is_reachable() {
        // Structural check: every printable ASCII char appears in a layout.
        let mut present = [false; 95];
        present[0] = true; // Space is a dedicated key.
        for rows in [LETTER_ROWS, NUMBER_ROWS, SYMBOL_ROWS] {
            for row in rows.iter() {
                for &key in row.iter() {
                    if let Ch(c) = key {
                        present[(c as usize) - 0x20] = true;
                        if c.is_ascii_lowercase() {
                            present[(c.to_ascii_uppercase() as usize) - 0x20] = true;
                        }
                    }
                }
            }
        }
        for code in 0x20..=0x7e {
            assert!(present[code - 0x20], "missing {:?}", char::from(code as u8));
        }

        // Functional check: lowercase letters directly.
        let mut kb = kb_1080();
        let mut now = 1_000;
        for c in 'a'..='z' {
            let label = ascii_label(c);
            let action = tap_label(&mut kb, label, now);
            assert_eq!(action, Some(UiAction::Insert(c)), "{c}");
            now += 1;
        }
        // Digits and numbers-layer keys.
        tap_label_no_action(&mut kb, "?123", now);
        now += 1;
        let mut produced: Vec<char> = Vec::new();
        for cap in kb.keycaps().to_vec() {
            if cap.label.chars().count() == 1 {
                let ch = cap.label.chars().next().unwrap();
                let (cx, cy) = center(&cap);
                if let Some(UiAction::Insert(out)) = kb.press_at(cx, cy, now) {
                    assert_eq!(out, ch);
                    produced.push(out);
                }
            }
        }
        for digit in '0'..='9' {
            assert!(produced.contains(&digit), "digit {digit} not produced");
        }
        // All punctuation on the Symbols layer.
        tap_label_no_action(&mut kb, "#+=", now);
        now += 1;
        let mut punctuation: Vec<char> = Vec::new();
        for cap in kb.keycaps().to_vec() {
            if cap.label.chars().count() == 1 {
                let ch = cap.label.chars().next().unwrap();
                if ch.is_ascii_alphanumeric() {
                    continue;
                }
                let (cx, cy) = center(&cap);
                if let Some(UiAction::Insert(out)) = kb.press_at(cx, cy, now) {
                    assert_eq!(out, ch);
                    punctuation.push(out);
                }
            }
        }
        let expected: Vec<char> = (0x21u8..=0x7e)
            .map(char::from)
            .filter(|c| !c.is_ascii_alphanumeric())
            .collect();
        for c in expected {
            assert!(punctuation.contains(&c), "symbol {c:?} not produced");
        }
        // Home/End prompt editing keys on the Numbers layer.
        let mut kb = kb_1080();
        tap_label_no_action(&mut kb, "?123", 10);
        assert_eq!(tap_label(&mut kb, "HOME", 11), Some(UiAction::CursorHome));
        assert_eq!(tap_label(&mut kb, "END", 12), Some(UiAction::CursorEnd));
        assert_eq!(tap_label(&mut kb, "SPACE", 13), Some(UiAction::Insert(' ')));

        // Uppercase via one-shot Shift.
        let mut kb = kb_1080();
        let shift = *find_label(&kb, "SHIFT");
        let (sx, sy) = center(&shift);
        assert_eq!(kb.press_at(sx, sy, 10), None);
        assert!(kb.shift_active());
        assert!(find_label(&kb, "SHIFT").active);
        let q = *find_label(&kb, "Q");
        let (qx, qy) = center(&q);
        assert_eq!(kb.press_at(qx, qy, 10), Some(UiAction::Insert('Q')));
        assert!(!kb.shift_active());
        // Next letter is lowercase again.
        let a = *find_label(&kb, "a");
        let (ax, ay) = center(&a);
        assert_eq!(kb.press_at(ax, ay, 10), Some(UiAction::Insert('a')));
    }

    #[test]
    fn shift_one_shot_and_double_tap_caps() {
        let mut kb = kb_1080();
        let shift = *find_label(&kb, "SHIFT");
        let (sx, sy) = center(&shift);
        let key_a = *find_label(&kb, "a");
        let (ax, ay) = center(&key_a);

        // Single shift: one uppercase then lowercase.
        assert_eq!(kb.press_at(sx, sy, 1_000), None);
        assert!(kb.shift_active());
        assert_eq!(kb.press_at(ax, ay, 2_000), Some(UiAction::Insert('A')));
        assert!(!kb.shift_active());
        assert_eq!(kb.press_at(ax, ay, 3_000), Some(UiAction::Insert('a')));

        // Double tap within window latches caps.
        assert_eq!(kb.press_at(sx, sy, 100_000_000), None);
        let shift = *find_label(&kb, "SHIFT");
        let (sx, sy) = center(&shift);
        assert_eq!(kb.press_at(sx, sy, 150_000_000), None);
        assert!(kb.caps_locked());
        assert!(kb.shift_active());
        let key_a = *find_label(&kb, "A");
        let (ax, ay) = center(&key_a);
        assert_eq!(
            kb.press_at(ax, ay, 200_000_000),
            Some(UiAction::Insert('A'))
        );
        assert!(kb.caps_locked());
        assert!(kb.press_at(ax, ay, 210_000_000).is_some());

        // Tapping shift clears caps.
        let shift = *find_label(&kb, "SHIFT");
        let (sx, sy) = center(&shift);
        assert_eq!(kb.press_at(sx, sy, 220_000_000), None);
        assert!(!kb.caps_locked());
        assert!(!kb.shift_active());
        let key_a = *find_label(&kb, "a");
        let (ax, ay) = center(&key_a);
        assert_eq!(
            kb.press_at(ax, ay, 230_000_000),
            Some(UiAction::Insert('a'))
        );

        // Slow second tap does not latch caps.
        assert_eq!(kb.press_at(sx, sy, 300_000_000), None);
        assert!(kb.shift_active());
        assert!(!kb.caps_locked());
        assert_eq!(kb.press_at(sx, sy, 300_000_000 + DOUBLE_TAP_NS + 1), None);
        assert!(!kb.shift_active());
        assert!(!kb.caps_locked());
    }

    #[test]
    fn layer_toggle_and_special_keys() {
        let mut kb = kb_1080();
        tap_label_no_action(&mut kb, "?123", 0);
        assert!(kb.numbers_layer());
        assert_eq!(tap_label(&mut kb, "7", 1), Some(UiAction::Insert('7')));
        tap_label_no_action(&mut kb, "#+=", 2);
        assert!(kb.symbols_layer());
        assert_eq!(tap_label(&mut kb, "@", 3), Some(UiAction::Insert('@')));
        tap_label_no_action(&mut kb, "ABC", 4);
        assert_eq!(kb.layer(), KeyboardLayer::Letters);
        assert_eq!(tap_label(&mut kb, "a", 5), Some(UiAction::Insert('a')));
        assert_eq!(tap_label(&mut kb, "SPACE", 6), Some(UiAction::Insert(' ')));
        assert_eq!(tap_label(&mut kb, "ENTER", 7), Some(UiAction::Submit));
        assert_eq!(tap_label(&mut kb, "DEL", 8), Some(UiAction::Backspace));
        assert_eq!(tap_label(&mut kb, "<", 9), Some(UiAction::CursorLeft));
        assert_eq!(tap_label(&mut kb, ">", 10), Some(UiAction::CursorRight));
        // Note: "<" and ">" labels are also symbol chars; letters layer has
        // cursor keys with those labels.
        let backspace = *find_label(&kb, "DEL");
        let (bx, by) = center(&backspace);
        assert_eq!(kb.long_press_at(bx, by), Some(UiAction::Backspace));
        let space = *find_label(&kb, "SPACE");
        let (sx, sy) = center(&space);
        assert_eq!(kb.long_press_at(sx, sy), None);
    }

    #[test]
    fn hide_show_key_and_toggle_action() {
        let mut kb = kb_1024();
        assert!(!kb.is_hidden());
        let hide = *find_label(&kb, "HIDE");
        let (hx, hy) = center(&hide);
        assert_eq!(kb.press_at(hx, hy, 0), Some(UiAction::ToggleKeyboard));
        assert!(kb.is_hidden());
        assert_eq!(kb.keycaps().len(), 1);
        assert_eq!(kb.keycaps()[0].label, "SHOW");
        // Tapping the collapsed SHOW key restores the letters layer.
        assert_eq!(kb.press_at(hx, hy, 1), Some(UiAction::ToggleKeyboard));
        assert!(!kb.is_hidden());
        assert_eq!(kb.layer(), KeyboardLayer::Letters);
        assert_eq!(kb.keycaps().len(), 34);
        // Programmatic hide/show round-trip.
        kb.set_hidden(true);
        assert_eq!(kb.keycaps().len(), 1);
        kb.set_hidden(false);
        assert_eq!(kb.keycaps().len(), 34);
    }

    #[test]
    fn press_lifecycle_tracks_pressed_key_and_cancels_when_moved_off() {
        let mut kb = kb_1024();
        let a = *find_label(&kb, "a");
        let (ax, ay) = center(&a);
        let a_idx = kb.keycaps().iter().position(|c| c.label == "a").expect("a");
        assert!(kb.press_start(ax, ay, 1_000));
        assert_eq!(kb.pressed_index(), Some(a_idx));
        assert_eq!(kb.pressed_label(), Some("a"));
        assert!(
            kb.keycaps()[a_idx].active,
            "pressed key must be highlighted"
        );
        assert!(kb.press_move(ax + 1, ay + 1));
        assert_eq!(kb.press_end(ax, ay, 2_000), Some(UiAction::Insert('a')));
        assert!(!kb.is_pressed());
        assert!(!kb.keycaps()[a_idx].active);

        // Moving off the key cancels the press; moving back does not revive it.
        let b = *find_label(&kb, "b");
        let (bx, by) = center(&b);
        assert!(kb.press_start(bx, by, 10_000));
        assert_eq!(kb.pressed_label(), Some("b"));
        assert!(!kb.press_move(bx + 200, by));
        assert!(!kb.is_pressed());
        assert!(!kb.keycaps().iter().any(|c| c.active));
        assert!(!kb.press_move(bx, by));
        assert_eq!(kb.press_end(bx, by, 20_000), None);

        // Explicit cancel (used when a scroll gesture wins).
        let c = *find_label(&kb, "c");
        let (cx, cy) = center(&c);
        assert!(kb.press_start(cx, cy, 30_000));
        assert!(kb.press_cancel());
        assert!(!kb.press_cancel());
        assert_eq!(kb.press_end(cx, cy, 40_000), None);

        // A second press while one is active is rejected (primary finger).
        let d = *find_label(&kb, "d");
        let (dx, dy) = center(&d);
        assert!(kb.press_start(ax, ay, 50_000));
        assert!(!kb.press_start(dx, dy, 50_000));
        assert!(kb.press_cancel());
        // Out-of-range points never panic and never capture a key.
        assert!(!kb.press_start(u32::MAX, u32::MAX, 0));
        assert_eq!(kb.press_end(u32::MAX, u32::MAX, 0), None);
    }

    #[test]
    fn backspace_auto_repeat_is_bounded_and_cancelled() {
        let cfg = KeyboardConfig {
            min_target_px: 0,
            repeat_initial_ns: 100_000_000,
            repeat_interval_ns: 80_000_000,
            max_repeat_hz: MAX_REPEAT_HZ,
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
        let del = *find_label(&kb, "DEL");
        let (dx, dy) = center(&del);
        assert!(kb.press_start(dx, dy, 1_000_000_000));
        assert!(kb.keycaps().iter().any(|c| c.label == "DEL" && c.active));
        // No repeat before the initial delay.
        assert_eq!(kb.tick(1_099_999_999), None);
        assert_eq!(kb.tick(1_100_000_000), Some(UiAction::Backspace));
        // Calling tick repeatedly at the same instant emits nothing more.
        for _ in 0..100 {
            assert_eq!(kb.tick(1_100_000_000), None);
        }
        assert_eq!(kb.tick(1_179_999_999), None);
        assert_eq!(kb.tick(1_180_000_000), Some(UiAction::Backspace));

        // Moving off cancels the press and stops repeat; release does nothing.
        assert!(!kb.press_move(dx + 300, dy));
        assert_eq!(kb.tick(1_500_000_000), None);
        assert_eq!(kb.press_end(dx, dy, 1_500_000_000), None);

        // Requested interval below the max-rate floor is clamped to 20 Hz
        // (50 ms); the first repeat still waits for the initial delay.
        let fast_cfg = KeyboardConfig {
            repeat_initial_ns: 10_000_000,
            repeat_interval_ns: 1_000_000,
            max_repeat_hz: 10_000,
            ..KeyboardConfig::DEFAULT
        };
        assert_eq!(fast_cfg.effective_repeat_interval_ns(), 50_000_000);
        let mut kb = VirtualKeyboard::with_config(
            Rect {
                x: 0,
                y: 480,
                w: 1024,
                h: 288,
            },
            fast_cfg,
        );
        let del = *find_label(&kb, "DEL");
        let (dx, dy) = center(&del);
        assert!(kb.press_start(dx, dy, 0));
        assert_eq!(kb.tick(9_999_999), None);
        assert_eq!(kb.tick(10_000_000), Some(UiAction::Backspace));
        assert_eq!(kb.tick(59_999_999), None);
        assert_eq!(kb.tick(60_000_000), Some(UiAction::Backspace));
        // Release after repeat fired does not emit an extra action.
        assert_eq!(kb.press_end(dx, dy, 61_000_000), None);
        assert_eq!(kb.tick(1_000_000_000), None);
        // A quick tap (released before the initial delay) still emits once.
        assert!(kb.press_start(dx, dy, 2_000_000_000));
        assert_eq!(kb.tick(2_005_000_000), None);
        assert_eq!(
            kb.press_end(dx, dy, 2_006_000_000),
            Some(UiAction::Backspace)
        );
    }

    #[test]
    fn hit_tests_centres_edges_and_tolerance() {
        let kb = kb_1080();
        for (i, cap) in kb.keycaps().iter().enumerate() {
            let r = cap.rect;
            let cx = r.x + r.w / 2;
            let cy = r.y + r.h / 2;
            assert_eq!(kb.hit(cx, cy), Some(i), "center {cap:?}");
            assert_eq!(kb.hit(r.x, r.y), Some(i), "top-left {cap:?}");
            assert_eq!(
                kb.hit(r.x + r.w - 1, r.y + r.h - 1),
                Some(i),
                "bottom-right {cap:?}"
            );
            assert_eq!(kb.hit(r.x + r.w - 1, r.y), Some(i), "top-right {cap:?}");
            assert_eq!(kb.hit(r.x, r.y + r.h - 1), Some(i), "bottom-left {cap:?}");
        }
        // Tolerance equals max(key_h / 3, 4): one pixel beyond it misses.
        let cap = kb.keycaps()[0];
        let tol = (cap.rect.h / 3).max(4);
        assert_eq!(kb.hit(cap.rect.x, cap.rect.y.saturating_sub(tol)), Some(0));
        assert_eq!(kb.hit(cap.rect.x, cap.rect.y.saturating_sub(tol + 1)), None);
        // Just below the whole keyboard within tolerance maps to nearest key.
        let rect = kb.rect();
        let nearest = kb.hit(10, rect.y + rect.h);
        assert!(nearest.is_some());
        // Far away returns None.
        assert_eq!(kb.hit(rect.x + rect.w + 500, rect.y + rect.h + 500), None);
        assert_eq!(kb.hit(0, 0), None);
        // Extreme coordinates do not overflow.
        assert_eq!(kb.hit(u32::MAX, u32::MAX), None);
        assert_eq!(kb.hit(u32::MAX, 0), None);
        assert_eq!(kb.hit(0, u32::MAX), None);
        // Hit keycap helper agrees with hit().
        let cap = *kb.keycaps().last().unwrap();
        let (cx, cy) = center(&cap);
        assert_eq!(kb.hit_keycap(cx, cy), Some(&cap));
        assert_eq!(kb.hit_keycap(0, 0), None);
    }

    #[test]
    fn layout_scales_for_other_rects() {
        for (w, h) in [(1080u32, 288u32), (1024, 288), (320, 64), (800, 240)] {
            let kb = VirtualKeyboard::new(Rect { x: 5, y: 10, w, h });
            assert_eq!(kb.keycaps().len(), 34);
            for cap in kb.keycaps() {
                assert!(cap.rect.w > 0 && cap.rect.h > 0, "{w}x{h} {cap:?}");
                assert!(cap.rect.x >= 5 && cap.rect.y >= 10);
                assert!(cap.rect.x + cap.rect.w <= 5 + w, "{w}x{h} {cap:?}");
                assert!(cap.rect.y + cap.rect.h <= 10 + h, "{w}x{h} {cap:?}");
            }
        }
    }

    #[test]
    fn set_rect_recomputes_layout() {
        let mut kb = kb_1080();
        let old = *kb.keycaps().first().unwrap();
        kb.set_rect(Rect {
            x: 0,
            y: 0,
            w: 1024,
            h: 288,
        });
        let new_first = *kb.keycaps().first().unwrap();
        assert_ne!(old.rect, new_first.rect);
        assert_eq!(kb.rect().w, 1024);
    }

    #[test]
    fn press_outside_returns_none() {
        let mut kb = kb_1080();
        assert_eq!(kb.press(0, 0), None);
        assert_eq!(kb.long_press_at(0, 0), None);
    }
}
