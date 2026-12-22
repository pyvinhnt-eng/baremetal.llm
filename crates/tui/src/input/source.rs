//! Input-backend abstraction (Phase 16 Agent E).
//!
//! Every way of driving the app (QEMU virtio tablet/keyboard, the phone's
//! FT3658U touchscreen, USB-serial diagnostic lines) is an [`InputBackend`]
//! that pushes [`InputItem`]s. The [`InputRouter`] turns items into the
//! app's existing `Gesture` / `UiAction` calls, so the event loop is the same
//! for every board and the dispatch logic is host-testable.
//!
//! * [`SourceBackend`] adapts any `platform_api::InputSource` (virtio on
//!   QEMU; the FT3658U on alioth once Agent D's `drivers/input` backend is
//!   validated) into a backend.
//! * [`SerialInput`] parses simple text lines from a [`ByteSource`] (the USB
//!   ACM console) into synthetic touch/key events. Diagnostic only.
//! * [`UnavailableTouch`] is the placeholder for the FT3658U backend while it
//!   is not validated: it never produces events and says why.

use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;

use platform_api::{InputEvent, InputSource, Key, TouchPhase};

use super::hwkeys;
use super::{Gesture, GestureRecognizer, UiAction};

/// A request that only the platform can carry out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemRequest {
    /// PSCI SYSTEM_RESET back to Android.
    Reboot,
    /// Reset, asking the boot ROM to stay in the bootloader.
    RebootBootloader,
}

/// One unit of input produced by a backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputItem {
    /// Raw touch or key event (framebuffer pixel coordinates).
    Event(InputEvent),
    /// A direct app action (serial `cancel`, ...).
    Action(UiAction),
    /// Platform request (reboot).
    System(SystemRequest),
}

/// Where an item came from. Only a real keyboard hides the soft keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputOrigin {
    Touchscreen,
    PhysicalKeyboard,
    SerialDiagnostic,
}

/// Non-blocking input backend; `poll` must return promptly (bounded work).
pub trait InputBackend {
    fn name(&self) -> &'static str;
    fn origin(&self) -> InputOrigin;
    fn poll(&mut self, now_ns: u64, sink: &mut dyn FnMut(InputItem));
}

/// Adapts a `platform_api::InputSource` to an [`InputBackend`].
#[derive(Debug)]
pub struct SourceBackend<S: InputSource> {
    name: &'static str,
    origin: InputOrigin,
    source: S,
}

impl<S: InputSource> SourceBackend<S> {
    pub fn new(name: &'static str, origin: InputOrigin, source: S) -> Self {
        Self {
            name,
            origin,
            source,
        }
    }
}

impl<S: InputSource> InputBackend for SourceBackend<S> {
    fn name(&self) -> &'static str {
        self.name
    }
    fn origin(&self) -> InputOrigin {
        self.origin
    }
    fn poll(&mut self, _now_ns: u64, sink: &mut dyn FnMut(InputItem)) {
        self.source.poll(&mut |e| sink(InputItem::Event(e)));
    }
}

/// Placeholder for the FT3658U touchscreen backend until Agent D's driver is
/// validated on hardware. Never emits events.
#[derive(Debug)]
pub struct UnavailableTouch {
    reason: &'static str,
}

impl UnavailableTouch {
    pub const fn new(reason: &'static str) -> Self {
        Self { reason }
    }
    pub fn reason(&self) -> &'static str {
        self.reason
    }
}

impl InputBackend for UnavailableTouch {
    fn name(&self) -> &'static str {
        "ft3658u-unavailable"
    }
    fn origin(&self) -> InputOrigin {
        InputOrigin::Touchscreen
    }
    fn poll(&mut self, _now_ns: u64, _sink: &mut dyn FnMut(InputItem)) {}
}

// ------------------------------------------------------------ serial input

/// Non-blocking byte source (USB CDC-ACM console).
pub trait ByteSource {
    fn read_byte(&mut self) -> Option<u8>;
}

/// Longest accepted line (bytes); longer lines are rejected, not truncated.
pub const MAX_SERIAL_LINE: usize = 160;
/// Bytes consumed per `poll`, bounding the work done between decode steps.
pub const MAX_BYTES_PER_POLL: usize = 256;
/// Down-to-Up time of a synthetic tap.
const TAP_HOLD_NS: u64 = 30_000_000;
/// Quiet gap kept between synthetic gestures (> recognizer debounce).
const GESTURE_GAP_NS: u64 = 60_000_000;
/// Intermediate Move events in a synthetic swipe.
const SWIPE_STEPS: u32 = 8;
const SWIPE_STEP_NS: u64 = 16_000_000;

/// Why a serial line was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    TooLong,
    UnknownCommand,
    BadArguments,
    OutOfBounds,
}

impl ParseError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too-long",
            Self::UnknownCommand => "unknown-command",
            Self::BadArguments => "bad-arguments",
            Self::OutOfBounds => "out-of-bounds",
        }
    }
}

/// A parsed serial command (before expansion to events).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SerialCommand {
    Tap { x: u32, y: u32 },
    Swipe { x1: u32, y1: u32, x2: u32, y2: u32 },
    Key(String),
    Enter,
    Backspace,
    Cancel,
    Back,
    ScrollUp,
    ScrollDown,
    Status,
    Reboot,
    RebootBootloader,
}

fn parse_coord(tok: Option<&str>, limit: u32) -> Result<u32, ParseError> {
    let v: u32 = tok
        .ok_or(ParseError::BadArguments)?
        .parse()
        .map_err(|_| ParseError::BadArguments)?;
    if v >= limit {
        return Err(ParseError::OutOfBounds);
    }
    Ok(v)
}

/// Parses one line. `width`/`height` bound coordinates (`tap`, `swipe`).
pub fn parse_line(line: &str, width: u32, height: u32) -> Result<SerialCommand, ParseError> {
    if line.len() > MAX_SERIAL_LINE {
        return Err(ParseError::TooLong);
    }
    let line = line.trim_start();
    if line.is_empty() {
        return Err(ParseError::Empty);
    }
    let (word, rest) = match line.split_once(char::is_whitespace) {
        Some((w, r)) => (w, r),
        None => (line, ""),
    };
    let no_args = |c: SerialCommand| {
        if rest.trim().is_empty() {
            Ok(c)
        } else {
            Err(ParseError::BadArguments)
        }
    };
    match word.to_ascii_lowercase().as_str() {
        "tap" => {
            let mut t = rest.split_whitespace();
            let x = parse_coord(t.next(), width)?;
            let y = parse_coord(t.next(), height)?;
            if t.next().is_some() {
                return Err(ParseError::BadArguments);
            }
            Ok(SerialCommand::Tap { x, y })
        }
        "swipe" => {
            let mut t = rest.split_whitespace();
            let x1 = parse_coord(t.next(), width)?;
            let y1 = parse_coord(t.next(), height)?;
            let x2 = parse_coord(t.next(), width)?;
            let y2 = parse_coord(t.next(), height)?;
            if t.next().is_some() {
                return Err(ParseError::BadArguments);
            }
            Ok(SerialCommand::Swipe { x1, y1, x2, y2 })
        }
        "key" => {
            // Everything after the first separator is literal text (spaces
            // kept, printable ASCII only).
            let text = line[word.len()..].strip_prefix(' ').unwrap_or("");
            if text.is_empty() || !text.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
                return Err(ParseError::BadArguments);
            }
            Ok(SerialCommand::Key(String::from(text)))
        }
        "enter" => no_args(SerialCommand::Enter),
        "backspace" => no_args(SerialCommand::Backspace),
        "cancel" => no_args(SerialCommand::Cancel),
        "back" => no_args(SerialCommand::Back),
        "up" => no_args(SerialCommand::ScrollUp),
        "down" => no_args(SerialCommand::ScrollDown),
        "status" => no_args(SerialCommand::Status),
        "reboot" => match rest.trim() {
            "" => Ok(SerialCommand::Reboot),
            "bootloader" => Ok(SerialCommand::RebootBootloader),
            _ => Err(ParseError::BadArguments),
        },
        _ => Err(ParseError::UnknownCommand),
    }
}

fn touch_ev(phase: TouchPhase, x: u32, y: u32, t_ns: u64) -> InputItem {
    InputItem::Event(InputEvent::Touch {
        slot: 0,
        phase,
        x,
        y,
        t_ns,
    })
}

/// Expands a command into items. `start_ns` is the first event time; returns
/// the time at which the gesture ends (the next one must start after it).
pub fn expand(cmd: &SerialCommand, start_ns: u64, out: &mut Vec<InputItem>) -> u64 {
    match cmd {
        SerialCommand::Tap { x, y } => {
            out.push(touch_ev(TouchPhase::Down, *x, *y, start_ns));
            let up = start_ns + TAP_HOLD_NS;
            out.push(touch_ev(TouchPhase::Up, *x, *y, up));
            up
        }
        SerialCommand::Swipe { x1, y1, x2, y2 } => {
            out.push(touch_ev(TouchPhase::Down, *x1, *y1, start_ns));
            let mut t = start_ns;
            for i in 1..=SWIPE_STEPS {
                t += SWIPE_STEP_NS;
                let lerp = |a: u32, b: u32| {
                    (a as i64 + (b as i64 - a as i64) * i as i64 / SWIPE_STEPS as i64) as u32
                };
                out.push(touch_ev(
                    TouchPhase::Move,
                    lerp(*x1, *x2),
                    lerp(*y1, *y2),
                    t,
                ));
            }
            t += SWIPE_STEP_NS;
            out.push(touch_ev(TouchPhase::Up, *x2, *y2, t));
            t
        }
        SerialCommand::Key(text) => {
            for ch in text.chars() {
                for pressed in [true, false] {
                    out.push(InputItem::Event(InputEvent::Key {
                        key: Key::Char(ch),
                        pressed,
                        t_ns: start_ns,
                    }));
                }
            }
            start_ns
        }
        SerialCommand::Enter => {
            for pressed in [true, false] {
                out.push(InputItem::Event(InputEvent::Key {
                    key: Key::Enter,
                    pressed,
                    t_ns: start_ns,
                }));
            }
            start_ns
        }
        SerialCommand::Backspace => {
            for pressed in [true, false] {
                out.push(InputItem::Event(InputEvent::Key {
                    key: Key::Backspace,
                    pressed,
                    t_ns: start_ns,
                }));
            }
            start_ns
        }
        SerialCommand::Cancel => {
            out.push(InputItem::Action(UiAction::Cancel));
            start_ns
        }
        SerialCommand::Back => {
            out.push(InputItem::Action(UiAction::Back));
            start_ns
        }
        SerialCommand::ScrollUp => {
            out.push(InputItem::Action(UiAction::ScrollUp));
            start_ns
        }
        SerialCommand::ScrollDown => {
            out.push(InputItem::Action(UiAction::ScrollDown));
            start_ns
        }
        SerialCommand::Status => start_ns,
        SerialCommand::Reboot => {
            out.push(InputItem::System(SystemRequest::Reboot));
            start_ns
        }
        SerialCommand::RebootBootloader => {
            out.push(InputItem::System(SystemRequest::RebootBootloader));
            start_ns
        }
    }
}

/// USB-serial diagnostic backend: lines in, synthetic events out.
#[derive(Debug)]
pub struct SerialInput<B: ByteSource> {
    bytes: B,
    width: u32,
    height: u32,
    line: Vec<u8>,
    overflow: bool,
    pending: VecDeque<InputItem>,
    next_free_ns: u64,
    accepted: u32,
    rejected: u32,
    status_requested: bool,
    last_error: Option<(String, ParseError)>,
}

impl<B: ByteSource> SerialInput<B> {
    pub fn new(bytes: B, width: u32, height: u32) -> Self {
        Self {
            bytes,
            width,
            height,
            line: Vec::new(),
            overflow: false,
            pending: VecDeque::new(),
            next_free_ns: 0,
            accepted: 0,
            rejected: 0,
            status_requested: false,
            last_error: None,
        }
    }

    /// Mutable access to the byte source (tests and loop diagnostics).
    pub fn bytes_mut(&mut self) -> &mut B {
        &mut self.bytes
    }

    pub fn accepted(&self) -> u32 {
        self.accepted
    }

    pub fn rejected(&self) -> u32 {
        self.rejected
    }

    /// Status is a transport diagnostic and does not enter the app router.
    pub fn take_status_request(&mut self) -> bool {
        core::mem::take(&mut self.status_requested)
    }

    /// Most recent rejected line and why (cleared by `take_error`).
    pub fn take_error(&mut self) -> Option<(String, ParseError)> {
        self.last_error.take()
    }

    fn finish_line(&mut self, now_ns: u64) {
        let overflow = core::mem::take(&mut self.overflow);
        let raw = core::mem::take(&mut self.line);
        let text = String::from_utf8_lossy(&raw).into_owned();
        let result = if overflow {
            Err(ParseError::TooLong)
        } else {
            parse_line(&text, self.width, self.height)
        };
        match result {
            Ok(SerialCommand::Status) => {
                self.accepted += 1;
                self.status_requested = true;
            }
            Ok(cmd) => {
                self.accepted += 1;
                let start = now_ns.max(self.next_free_ns);
                let mut items = Vec::new();
                let end = expand(&cmd, start, &mut items);
                self.next_free_ns = end + GESTURE_GAP_NS;
                self.pending.extend(items);
            }
            Err(ParseError::Empty) => {}
            Err(e) => {
                self.rejected += 1;
                self.last_error = Some((text, e));
            }
        }
    }
}

impl<B: ByteSource> InputBackend for SerialInput<B> {
    fn name(&self) -> &'static str {
        "usb-serial-diagnostic"
    }
    fn origin(&self) -> InputOrigin {
        InputOrigin::SerialDiagnostic
    }
    fn poll(&mut self, now_ns: u64, sink: &mut dyn FnMut(InputItem)) {
        for _ in 0..MAX_BYTES_PER_POLL {
            let Some(b) = self.bytes.read_byte() else {
                break;
            };
            match b {
                b'\r' | b'\n' => self.finish_line(now_ns),
                _ if self.line.len() >= MAX_SERIAL_LINE => self.overflow = true,
                _ => self.line.push(b),
            }
        }
        while let Some(item) = self.pending.pop_front() {
            sink(item);
        }
    }
}

// ------------------------------------------------------------------ router

/// Turns [`InputItem`]s into app calls. One instance per event loop.
#[derive(Debug, Default)]
pub struct InputRouter {
    recognizer: GestureRecognizer,
    serial_recognizer: GestureRecognizer,
    dispatched: u64,
}

impl InputRouter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Items dispatched so far (for loop instrumentation).
    pub fn dispatched(&self) -> u64 {
        self.dispatched
    }

    /// Applies one item to `app`. Returns a platform request, if any.
    pub fn dispatch(
        &mut self,
        app: &mut crate::app::App,
        origin: InputOrigin,
        item: InputItem,
        now_ns: u64,
    ) -> Option<SystemRequest> {
        self.dispatched += 1;
        match item {
            InputItem::Event(event @ InputEvent::Touch { .. }) => {
                let recognizer = if origin == InputOrigin::SerialDiagnostic {
                    &mut self.serial_recognizer
                } else {
                    &mut self.recognizer
                };
                if let Some(g) = recognizer.handle(event) {
                    app.on_gesture(g);
                }
            }
            InputItem::Event(InputEvent::Key { key, pressed, .. }) => {
                if origin == InputOrigin::PhysicalKeyboard {
                    app.record_physical_key(key, pressed, now_ns);
                }
                if let Some(action) =
                    hwkeys::map_key_with_context(key, pressed, app.is_generating())
                {
                    app.on_action(action);
                }
            }
            InputItem::Action(a) => app.on_action(a),
            InputItem::System(r) => return Some(r),
        }
        None
    }

    /// Time-driven gestures (long press / key repeat); call once per loop.
    pub fn tick(&mut self, app: &mut crate::app::App, now_ns: u64) {
        if let Some(g) = self.recognizer.tick(now_ns) {
            app.on_gesture(g);
        }
    }

    /// Gesture the recognizer would emit for `event` (test helper).
    pub fn recognize(&mut self, event: InputEvent) -> Option<Gesture> {
        self.recognizer.handle(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    struct Bytes(VecDeque<u8>);
    impl Bytes {
        fn new(s: &str) -> Self {
            Self(s.bytes().collect())
        }
    }
    impl ByteSource for Bytes {
        fn read_byte(&mut self) -> Option<u8> {
            self.0.pop_front()
        }
    }

    fn p(s: &str) -> Result<SerialCommand, ParseError> {
        parse_line(s, 1080, 2400)
    }

    #[test]
    fn parses_every_command() {
        assert_eq!(p("tap 10 20"), Ok(SerialCommand::Tap { x: 10, y: 20 }));
        assert_eq!(
            p("swipe 1 2 3 4"),
            Ok(SerialCommand::Swipe {
                x1: 1,
                y1: 2,
                x2: 3,
                y2: 4
            })
        );
        assert_eq!(
            p("key hello world"),
            Ok(SerialCommand::Key("hello world".into()))
        );
        assert_eq!(p("ENTER"), Ok(SerialCommand::Enter));
        assert_eq!(p("cancel"), Ok(SerialCommand::Cancel));
        assert_eq!(p("backspace"), Ok(SerialCommand::Backspace));
        assert_eq!(p("back"), Ok(SerialCommand::Back));
        assert_eq!(p("up"), Ok(SerialCommand::ScrollUp));
        assert_eq!(p("down"), Ok(SerialCommand::ScrollDown));
        assert_eq!(p("reboot"), Ok(SerialCommand::Reboot));
        assert_eq!(p("reboot bootloader"), Ok(SerialCommand::RebootBootloader));
        assert_eq!(p("  tap   5   6  "), Ok(SerialCommand::Tap { x: 5, y: 6 }));
    }

    #[test]
    fn rejects_malformed_lines() {
        assert_eq!(p(""), Err(ParseError::Empty));
        assert_eq!(p("   "), Err(ParseError::Empty));
        assert_eq!(p("tap 1"), Err(ParseError::BadArguments));
        assert_eq!(p("tap 1 2 3"), Err(ParseError::BadArguments));
        assert_eq!(p("tap a b"), Err(ParseError::BadArguments));
        assert_eq!(p("tap -1 5"), Err(ParseError::BadArguments));
        assert_eq!(p("tap 1080 0"), Err(ParseError::OutOfBounds));
        assert_eq!(p("tap 0 2400"), Err(ParseError::OutOfBounds));
        assert_eq!(p("swipe 1 2 3"), Err(ParseError::BadArguments));
        assert_eq!(p("key"), Err(ParseError::BadArguments));
        assert_eq!(p("key \u{e9}"), Err(ParseError::BadArguments));
        assert_eq!(p("enter now"), Err(ParseError::BadArguments));
        assert_eq!(p("reboot fast"), Err(ParseError::BadArguments));
        assert_eq!(p("dance"), Err(ParseError::UnknownCommand));
        let long = alloc::format!("key {}", "a".repeat(MAX_SERIAL_LINE));
        assert_eq!(p(&long), Err(ParseError::TooLong));
    }

    fn drain<B: ByteSource>(s: &mut SerialInput<B>, now: u64) -> Vec<InputItem> {
        let mut v = Vec::new();
        s.poll(now, &mut |i| v.push(i));
        v
    }

    #[test]
    fn tap_expands_to_down_up_inside_tap_window() {
        let mut s = SerialInput::new(Bytes::new("tap 100 200\n"), 1080, 2400);
        let items = drain(&mut s, 1_000);
        assert_eq!(
            items,
            vec![
                touch_ev(TouchPhase::Down, 100, 200, 1_000),
                touch_ev(TouchPhase::Up, 100, 200, 1_000 + TAP_HOLD_NS),
            ]
        );
        assert_eq!(s.accepted(), 1);
    }

    #[test]
    fn consecutive_taps_are_spaced_past_debounce() {
        let mut s = SerialInput::new(Bytes::new("tap 1 1\ntap 2 2\n"), 1080, 2400);
        let items = drain(&mut s, 0);
        let times: Vec<u64> = items
            .iter()
            .map(|i| match i {
                InputItem::Event(InputEvent::Touch { t_ns, .. }) => *t_ns,
                _ => panic!(),
            })
            .collect();
        assert_eq!(times.len(), 4);
        // Second Down is after first Up by more than the debounce window.
        assert!(times[2] - times[1] > 40_000_000);
    }

    #[test]
    fn swipe_interpolates_and_ends_on_target() {
        let mut s = SerialInput::new(Bytes::new("swipe 100 1000 100 200\n"), 1080, 2400);
        let items = drain(&mut s, 0);
        assert_eq!(items.len(), 2 + SWIPE_STEPS as usize);
        assert_eq!(items[0], touch_ev(TouchPhase::Down, 100, 1000, 0));
        match items[items.len() - 1] {
            InputItem::Event(InputEvent::Touch { phase, x, y, .. }) => {
                assert_eq!((phase, x, y), (TouchPhase::Up, 100, 200));
            }
            _ => panic!(),
        }
        // Monotonic y decrease.
        let ys: Vec<u32> = items
            .iter()
            .filter_map(|i| match i {
                InputItem::Event(InputEvent::Touch { y, .. }) => Some(*y),
                _ => None,
            })
            .collect();
        assert!(ys.windows(2).all(|w| w[0] >= w[1]));
    }

    #[test]
    fn key_text_becomes_char_presses_and_partial_lines_wait() {
        let mut s = SerialInput::new(Bytes::new("key h"), 1080, 2400);
        assert!(drain(&mut s, 0).is_empty(), "no newline yet");
        s.bytes.0.extend(b"i\r\n".iter().copied());
        let items = drain(&mut s, 5);
        let chars: Vec<(char, bool)> = items
            .iter()
            .filter_map(|i| match i {
                InputItem::Event(InputEvent::Key {
                    key: Key::Char(c),
                    pressed,
                    ..
                }) => Some((*c, *pressed)),
                _ => None,
            })
            .collect();
        assert_eq!(
            chars,
            vec![('h', true), ('h', false), ('i', true), ('i', false)]
        );
    }

    #[test]
    fn rejected_lines_are_counted_and_reported_without_events() {
        let mut s = SerialInput::new(Bytes::new("bogus\ntap 99999 0\n\n"), 1080, 2400);
        assert!(drain(&mut s, 0).is_empty());
        assert_eq!(s.rejected(), 2);
        assert_eq!(s.accepted(), 0);
        let (line, err) = s.take_error().unwrap();
        assert_eq!(line, "tap 99999 0");
        assert_eq!(err, ParseError::OutOfBounds);
        assert!(s.take_error().is_none());
    }

    #[test]
    fn status_requests_a_snapshot_without_app_input() {
        let mut serial = SerialInput::new(Bytes::new("status\n"), 1080, 2400);
        assert!(drain(&mut serial, 0).is_empty());
        assert_eq!(serial.accepted(), 1);
        assert!(serial.take_status_request());
        assert!(!serial.take_status_request());
    }

    #[test]
    fn overlong_line_is_rejected_whole_and_recovers() {
        let long = "a".repeat(MAX_SERIAL_LINE * 3);
        let input = alloc::format!("{long}\nenter\n");
        // Two polls: bytes per poll are bounded.
        let mut s = SerialInput::new(Bytes::new(&input), 1080, 2400);
        let mut all = Vec::new();
        for _ in 0..4 {
            all.extend(drain(&mut s, 0));
        }
        assert_eq!(s.rejected(), 1);
        assert_eq!(s.accepted(), 1);
        assert!(all.iter().any(|i| matches!(
            i,
            InputItem::Event(InputEvent::Key {
                key: Key::Enter,
                ..
            })
        )));
    }

    #[test]
    fn poll_is_bounded_per_call() {
        let input = "a".repeat(MAX_BYTES_PER_POLL * 2);
        let mut s = SerialInput::new(Bytes::new(&input), 1080, 2400);
        drain(&mut s, 0);
        assert_eq!(s.bytes.0.len(), MAX_BYTES_PER_POLL);
    }

    #[test]
    fn cancel_and_reboot_map_to_action_and_system_items() {
        let mut s = SerialInput::new(Bytes::new("cancel\nreboot bootloader\n"), 1080, 2400);
        assert_eq!(
            drain(&mut s, 0),
            vec![
                InputItem::Action(UiAction::Cancel),
                InputItem::System(SystemRequest::RebootBootloader)
            ]
        );
    }

    #[test]
    fn unavailable_touch_is_silent() {
        let mut t = UnavailableTouch::new("clocks not brought up");
        let mut n = 0;
        t.poll(0, &mut |_| n += 1);
        assert_eq!(n, 0);
        assert_eq!(t.origin(), InputOrigin::Touchscreen);
        assert!(!t.reason().is_empty());
    }

    struct Fake(Vec<InputEvent>);
    impl InputSource for Fake {
        fn poll(&mut self, sink: &mut dyn FnMut(InputEvent)) {
            for e in self.0.drain(..) {
                sink(e);
            }
        }
    }

    #[test]
    fn source_backend_wraps_input_source() {
        let ev = InputEvent::Key {
            key: Key::Enter,
            pressed: true,
            t_ns: 1,
        };
        let mut b = SourceBackend::new("virtio", InputOrigin::PhysicalKeyboard, Fake(vec![ev]));
        let mut got = Vec::new();
        b.poll(0, &mut |i| got.push(i));
        assert_eq!(got, vec![InputItem::Event(ev)]);
        assert_eq!(b.name(), "virtio");
    }
}
