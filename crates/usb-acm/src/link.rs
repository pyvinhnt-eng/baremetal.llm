//! A console that goes on after the cable was out: what was printed, how far
//! the host has it, the host's requests about it, and what to do when the
//! output is stuck. Pure logic, host-testable.
//!
//! On the wire, outside the printed text:
//!
//! ```text
//! host:   1E "resume <boot> <position>" 0A
//! device: 1E "RESUME <boot> <position> <lost>" 0A   then the text from there
//! host:   1E "detach <milliseconds>" 0A             leave the bus and return
//! ```
//!
//! `boot` tells one start of the device from another. The byte 1E is never
//! printed, so the host can count positions by counting bytes.

use core::fmt::Write;

/// Starts a line of the link itself.
pub const LINK_BYTE: u8 = 0x1e;
/// Sent to a line reader: forget the unfinished line.
pub const CANCEL_LINE: u8 = 0x18;
/// Unread text a host gets that did not ask to resume.
pub const LIVE_BYTES: usize = 4096;

const LINE: usize = 72;

#[derive(Clone, Copy, Debug)]
struct Line {
    buf: [u8; LINE],
    len: usize,
}

impl Line {
    const fn new() -> Self {
        Self {
            buf: [0; LINE],
            len: 0,
        }
    }
}

impl Write for Line {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.len + s.len();
        self.buf
            .get_mut(self.len..end)
            .ok_or(core::fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flight {
    None,
    /// A line of the link.
    Mark,
    /// Text from this position.
    Text(u64),
}

/// The last printed text and how far the host has it.
#[derive(Debug)]
pub struct OutLog<'a> {
    buf: &'a mut [u8],
    boot: u32,
    /// Position after the last printed byte, and of the next one to send.
    end: u64,
    next: u64,
    /// The host counts positions, and has to hear of every jump.
    tracked: bool,
    /// Tell the position before the next text: `Some(lost)`.
    mark: Option<u64>,
    flight: Flight,
    /// A host had the port open and closed it.
    was_closed: bool,
}

impl<'a> OutLog<'a> {
    pub fn new(buf: &'a mut [u8], boot: u32) -> Self {
        Self {
            buf,
            boot,
            end: 0,
            next: 0,
            tracked: false,
            mark: None,
            flight: Flight::None,
            was_closed: false,
        }
    }

    pub fn push(&mut self, bytes: &[u8]) {
        let size = self.buf.len();
        if size == 0 {
            return;
        }
        for &b in bytes {
            let at = (self.end % size as u64) as usize;
            self.buf[at] = if b == LINK_BYTE { b'?' } else { b };
            self.end += 1;
        }
    }

    /// The first port gets everything kept, so the boot log is complete.
    fn window(&self) -> usize {
        if self.tracked || !self.was_closed {
            self.buf.len()
        } else {
            LIVE_BYTES.min(self.buf.len())
        }
    }

    /// Text the host does not have yet, at most what it can still get.
    pub fn backlog(&self) -> usize {
        (self.end - self.next).min(self.window() as u64) as usize
    }

    pub fn is_idle(&self) -> bool {
        self.mark.is_none() && self.next == self.end
    }

    /// Room before text is lost to the host.
    pub fn free(&self) -> usize {
        self.window() - self.backlog()
    }

    /// Fills `out`, which must hold a whole line of the link (72 bytes), with
    /// what to send next. It is in flight until
    /// [`Self::delivered`] or [`Self::undelivered`].
    pub fn take(&mut self, out: &mut [u8]) -> usize {
        let oldest = self.end.saturating_sub(self.window() as u64);
        if self.next < oldest {
            if self.tracked {
                self.mark = Some(self.mark.unwrap_or(0) + oldest - self.next);
            }
            self.next = oldest;
        }
        if let Some(lost) = self.mark {
            let mut line = Line::new();
            let _ = writeln!(line, "\u{1e}RESUME {:08x} {} {lost}", self.boot, self.next);
            let n = line.len.min(out.len());
            out[..n].copy_from_slice(&line.buf[..n]);
            self.mark = None;
            self.flight = Flight::Mark;
            return n;
        }
        let size = self.buf.len() as u64;
        let n = ((self.end - self.next) as usize).min(out.len());
        if n == 0 {
            return 0;
        }
        self.flight = Flight::Text(self.next);
        for slot in &mut out[..n] {
            *slot = self.buf[(self.next % size) as usize];
            self.next += 1;
        }
        n
    }

    pub fn delivered(&mut self) {
        self.flight = Flight::None;
    }

    /// What was in flight may not have arrived: it is sent again, and a host
    /// that counts is told from where.
    pub fn undelivered(&mut self) {
        match self.flight {
            Flight::None => return,
            Flight::Mark => {}
            Flight::Text(from) => self.next = from,
        }
        self.flight = Flight::None;
        if self.tracked {
            self.mark = Some(self.mark.unwrap_or(0));
        }
    }

    /// Goes on from `position`, or from the oldest text for another start.
    pub fn resume(&mut self, boot: u32, position: u64) {
        let oldest = self.end.saturating_sub(self.buf.len() as u64);
        let wanted = if boot == self.boot && position <= self.end {
            position
        } else {
            0
        };
        self.next = wanted.max(oldest);
        self.tracked = true;
        self.flight = Flight::None;
        self.mark = Some(self.next - wanted);
    }

    /// The port was closed or the cable pulled.
    pub fn closed(&mut self) {
        self.undelivered();
        self.tracked = false;
        self.mark = None;
        self.was_closed = true;
    }
}

/// A request of the host about the link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkCommand {
    Resume { boot: u32, position: u64 },
    Detach { ms: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Received {
    /// For the console.
    Byte(u8),
    Command(LinkCommand),
    Nothing,
}

/// Takes the lines of the link out of the received bytes.
#[derive(Debug)]
pub struct LinkFilter {
    line: [u8; 40],
    len: usize,
    in_line: bool,
    /// The console has an unfinished line.
    partial: bool,
}

impl Default for LinkFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl LinkFilter {
    pub const fn new() -> Self {
        Self {
            line: [0; 40],
            len: 0,
            in_line: false,
            partial: false,
        }
    }

    pub fn push(&mut self, byte: u8) -> Received {
        if byte == LINK_BYTE {
            self.in_line = true;
            self.len = 0;
            return Received::Nothing;
        }
        if !self.in_line {
            self.partial = byte != b'\n' && byte != b'\r';
            return Received::Byte(byte);
        }
        if byte == b'\n' {
            self.in_line = false;
            let line = self.line.get(..self.len);
            let command = line.and_then(parse);
            return command.map_or(Received::Nothing, Received::Command);
        }
        if let Some(slot) = self.line.get_mut(self.len) {
            *slot = byte;
        }
        // One past the end marks a line that is too long.
        self.len = (self.len + 1).min(self.line.len() + 1);
        Received::Nothing
    }

    /// The host is gone. `true` if it left an unfinished line at the console.
    pub fn closed(&mut self) -> bool {
        self.in_line = false;
        core::mem::take(&mut self.partial)
    }
}

fn parse(line: &[u8]) -> Option<LinkCommand> {
    let mut words = core::str::from_utf8(line).ok()?.split(' ');
    let command = match words.next()? {
        "resume" => LinkCommand::Resume {
            boot: u32::from_str_radix(words.next()?, 16).ok()?,
            position: words.next()?.parse().ok()?,
        },
        "detach" => LinkCommand::Detach {
            ms: words.next()?.parse().ok().filter(|ms| *ms <= 60_000)?,
        },
        _ => return None,
    };
    words.next().is_none().then_some(command)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repair {
    None,
    /// End the waiting transfer and send it again.
    RestartEndpoint,
    /// Leave the bus and set the controller up again.
    Reattach,
}

/// Decides when output that does not move is stuck. A host that has the port
/// open but does not read looks the same, so the attempts are few.
#[derive(Clone, Copy, Debug, Default)]
pub struct Recovery {
    since_ms: Option<u64>,
    restarts: u8,
    reattached: bool,
}

impl Recovery {
    const RESTART_MS: u64 = 3_000;
    const RESTARTS: u8 = 3;
    const REATTACH_MS: u64 = 30_000;

    pub const fn new() -> Self {
        Self {
            since_ms: None,
            restarts: 0,
            reattached: false,
        }
    }

    /// The host took something.
    pub fn progress(&mut self) {
        *self = Self::new();
    }

    /// `waiting`: a host with the port open has not taken what is in flight.
    pub fn check(&mut self, now_ms: u64, waiting: bool) -> Repair {
        if !waiting {
            self.since_ms = None;
            return Repair::None;
        }
        let waited = now_ms.saturating_sub(*self.since_ms.get_or_insert(now_ms));
        if self.restarts < Self::RESTARTS {
            if waited >= Self::RESTART_MS * (u64::from(self.restarts) + 1) {
                self.restarts += 1;
                return Repair::RestartEndpoint;
            }
        } else if waited >= Self::REATTACH_MS {
            return self.reattach();
        }
        Repair::None
    }

    /// The controller refuses to go on. At most once until something moves.
    pub fn reattach(&mut self) -> Repair {
        if core::mem::replace(&mut self.reattached, true) {
            return Repair::None;
        }
        self.since_ms = None;
        Repair::Reattach
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::format;
    use std::string::String;
    use std::vec::Vec;

    /// The host's side: counts positions as `tools/alioth-console.py` does.
    #[derive(Default)]
    struct Host {
        text: Vec<u8>,
        boot: u32,
        at: u64,
        lost: u64,
        /// Bytes it has already, sent again.
        skip: u64,
        line: Option<Vec<u8>>,
    }

    impl Host {
        fn read(&mut self, bytes: &[u8]) {
            for &b in bytes {
                if b == LINK_BYTE {
                    self.line = Some(Vec::new());
                } else if let Some(mut line) = self.line.take() {
                    if b != b'\n' {
                        line.push(b);
                        self.line = Some(line);
                        continue;
                    }
                    let line = String::from_utf8(line).unwrap();
                    let w: Vec<&str> = line.split(' ').collect();
                    assert_eq!(w[0], "RESUME");
                    let position: u64 = w[2].parse().unwrap();
                    self.boot = u32::from_str_radix(w[1], 16).unwrap();
                    self.lost += position.saturating_sub(self.at);
                    self.skip = self.at.saturating_sub(position);
                    self.at = self.at.max(position);
                } else if self.skip > 0 {
                    self.skip -= 1;
                } else {
                    self.text.push(b);
                    self.at += 1;
                }
            }
        }
    }

    fn drain(log: &mut OutLog<'_>, host: &mut Host) {
        let mut out = [0; 100];
        loop {
            let n = log.take(&mut out);
            if n == 0 {
                break;
            }
            host.read(&out[..n]);
            log.delivered();
        }
    }

    fn numbers(from: usize, to: usize) -> Vec<u8> {
        (from..to)
            .flat_map(|i| format!("{i}\n").into_bytes())
            .collect()
    }

    #[test]
    fn nothing_is_missing_or_double_whenever_the_cable_is_pulled() {
        for step in 0..12 {
            for arrived in [false, true] {
                let mut buf = [0; 5000];
                let mut log = OutLog::new(&mut buf, 7);
                let mut host = Host::default();
                log.push(&numbers(0, 200));
                log.resume(0, 0);
                let mut out = [0; LINE];
                for _ in 0..step {
                    let n = log.take(&mut out);
                    host.read(&out[..n]);
                    log.delivered();
                }
                // Pulled while something is on its way.
                let n = log.take(&mut out);
                if arrived {
                    host.read(&out[..n]);
                }
                log.closed();
                host.line = None;
                log.push(&numbers(200, 400));
                log.resume(host.boot, host.at);
                drain(&mut log, &mut host);
                assert_eq!(host.text, numbers(0, 400), "step {step}");
                assert_eq!(host.lost, 0);
                assert!(log.is_idle());
            }
        }
    }

    #[test]
    fn a_repeated_transfer_is_not_double() {
        for arrived in [false, true] {
            let mut buf = [0; 5000];
            let mut log = OutLog::new(&mut buf, 7);
            let mut host = Host::default();
            log.push(&numbers(0, 300));
            log.resume(0, 0);
            let mut out = [0; 50];
            for _ in 0..4 {
                let n = log.take(&mut out);
                host.read(&out[..n]);
                log.delivered();
            }
            let n = log.take(&mut out);
            if arrived {
                host.read(&out[..n]);
            }
            log.undelivered();
            log.push(&numbers(300, 400));
            drain(&mut log, &mut host);
            assert_eq!(host.text, numbers(0, 400));
        }
    }

    #[test]
    fn what_was_overwritten_is_counted() {
        let mut buf = [0; 1000];
        let mut log = OutLog::new(&mut buf, 7);
        let mut host = Host::default();
        log.push(&[b'a'; 300]);
        log.resume(0, 0);
        drain(&mut log, &mut host);
        // Away too long.
        log.closed();
        log.push(&[b'b'; 1500]);
        log.resume(7, 300);
        drain(&mut log, &mut host);
        assert_eq!((host.text.len(), host.lost), (1300, 500));
        // Reading too slowly.
        log.push(&[b'c'; 1200]);
        drain(&mut log, &mut host);
        assert_eq!((host.text.len(), host.lost, host.at), (2300, 700, 3000));
    }

    #[test]
    fn another_start_or_an_impossible_position_begins_again() {
        for (boot, position) in [(6, 50), (7, 101)] {
            let mut buf = [0; 1000];
            let mut log = OutLog::new(&mut buf, 7);
            log.push(&[b'a'; 100]);
            log.resume(boot, position);
            let mut host = Host::default();
            drain(&mut log, &mut host);
            assert_eq!((host.boot, host.text.len()), (7, 100));
        }
    }

    #[test]
    fn a_host_that_does_not_resume_gets_plain_recent_text() {
        let mut buf = [0; 10_000];
        let mut log = OutLog::new(&mut buf, 7);
        let mut out = [0; 20_000];
        // The first one gets the whole start.
        log.push(&[b'a'; 9_000]);
        assert_eq!(log.free(), 1_000);
        assert_eq!(log.take(&mut out), 9_000);
        log.delivered();
        log.closed();
        log.push(&[b'b'; 9_000]);
        assert_eq!((log.free(), log.backlog()), (0, LIVE_BYTES));
        assert_eq!(log.take(&mut out), LIVE_BYTES);
        assert!(out[..LIVE_BYTES].iter().all(|&b| b == b'b'));
        log.delivered();
        assert_eq!(log.free(), LIVE_BYTES);
        // The text cannot look like the link.
        log.push(b"x\x1ey");
        assert_eq!(log.take(&mut out), 3);
        assert_eq!(&out[..3], b"x?y");
    }

    fn feed(filter: &mut LinkFilter, bytes: &[u8]) -> (Vec<u8>, Vec<LinkCommand>) {
        let (mut text, mut commands) = (Vec::new(), Vec::new());
        for &b in bytes {
            match filter.push(b) {
                Received::Byte(b) => text.push(b),
                Received::Command(c) => commands.push(c),
                Received::Nothing => {}
            }
        }
        (text, commands)
    }

    #[test]
    fn link_lines_do_not_reach_the_console() {
        let mut f = LinkFilter::new();
        let (text, commands) = feed(
            &mut f,
            b"\x1eresume 1f 42\nstatus\r\x1edetach 500\n\x1edetach 60001\n\x1eresume 1 2 3\n\
              \x1enonsense\n\x1eresume 11111111111111111111111111111111111111111 1\nhi\n",
        );
        assert_eq!(text, b"status\rhi\n");
        assert_eq!(
            commands,
            [
                LinkCommand::Resume {
                    boot: 0x1f,
                    position: 42
                },
                LinkCommand::Detach { ms: 500 }
            ]
        );
        assert!(!f.closed());
        feed(&mut f, b"tap 10\x1eresu");
        assert!(f.closed(), "an unfinished command");
        assert!(!f.closed());
        assert_eq!(feed(&mut f, b"ok\n").0, b"ok\n");
    }

    #[test]
    fn stuck_output_is_repaired_a_few_times_only() {
        let mut r = Recovery::new();
        let mut done = Vec::new();
        for s in 0..1000 {
            match r.check(s * 100, true) {
                Repair::None => {}
                other => done.push((s * 100, other)),
            }
        }
        assert_eq!(
            done,
            [
                (3_000, Repair::RestartEndpoint),
                (6_000, Repair::RestartEndpoint),
                (9_000, Repair::RestartEndpoint),
                (30_000, Repair::Reattach)
            ]
        );
        assert_eq!(r.reattach(), Repair::None);
        r.progress();
        assert_eq!(r.check(200_000, true), Repair::None);
        // Time without a reader does not count.
        assert_eq!(r.check(202_000, false), Repair::None);
        assert_eq!(r.check(204_000, true), Repair::None);
        assert_eq!(r.check(207_000, true), Repair::RestartEndpoint);
    }
}
