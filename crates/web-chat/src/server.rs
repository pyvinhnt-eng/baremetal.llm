//! The phone's end of the network: one page, and requests for the chat.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use smoltcp::iface::{Config, Interface, SocketHandle, SocketSet};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::socket::{tcp, udp};
use smoltcp::time::{Duration, Instant};
use smoltcp::wire::{EthernetAddress, IpAddress, IpCidr, Ipv4Address};

use crate::http::{self, number, Request};

pub const PHONE_IP: Ipv4Address = Ipv4Address::new(192, 168, 77, 1);
/// What the computer is given.
pub const HOST_IP: Ipv4Address = Ipv4Address::new(192, 168, 77, 2);
const PHONE_MAC: EthernetAddress = EthernetAddress([0x02, 0x42, 0x4d, 0x4c, 0x4c, 0x02]);
/// `Host` headers that mean this server. Another name that a web page made to
/// point here is refused.
const NAMES: [&str; 2] = ["192.168.77.1", "192.168.77.1:80"];

const FRAME: usize = 1514;
const CONNECTIONS: usize = 8;
const RECEIVE: usize = 8 * 1024;
const SEND: usize = 16 * 1024;
/// A request must be whole, and an answer taken, within this.
const SLOW_MS: u64 = 10_000;
/// How long a page waits for news before it asks again.
const WAIT_MS: u64 = 20_000;
/// Wrong codes in a row, and the pause after them.
const WRONG_CODES: u32 = 5;
const PAUSE_MS: u64 = 60_000;

const PAGE: &[u8] = include_bytes!("page.html");

/// The network card: whole Ethernet frames.
pub trait Link {
    /// The next frame, copied to `frame`, and its length.
    fn receive(&mut self, frame: &mut [u8]) -> Option<usize>;
    /// Whether [`Link::send`] has room for a frame.
    fn room(&mut self) -> bool;
    fn send(&mut self, frame: &[u8]);
}

/// Which connection an [`Ask`] came from. It is good for one answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket {
    slot: usize,
    serial: u32,
}

/// What a page asks of the chat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Send(String, Option<Media>),
    New,
    Models,
    Model(String),
    Chats,
    Open(u32),
    /// Say the last reply, and the sound of it: a WAV file.
    Speak,
    Said,
}

/// Pixels as red, green and blue bytes, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

/// What goes with a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Media {
    Picture(Picture),
    /// 16 kHz mono.
    Sound(Vec<i16>),
}

/// The longest sound: a minute.
pub const MAX_SAMPLES: usize = 60 * 16_000;

/// What a page is sending in pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Picture { width: usize, height: usize },
    Sound { samples: usize },
}

impl Kind {
    /// Bytes of all of it. `None`: too much, or nothing.
    fn len(self) -> Option<usize> {
        let (count, max, size) = match self {
            Self::Picture { width, height } => (width.checked_mul(height)?, MAX_PIXELS, 3),
            Self::Sound { samples } => (samples, MAX_SAMPLES, 2),
        };
        (1..=max).contains(&count).then(|| count * size)
    }
}

/// The largest picture; a page makes larger ones smaller.
pub const MAX_PIXELS: usize = 2 * 1024 * 1024;

#[derive(Debug)]
enum State {
    /// The request is still coming.
    Reading(Vec<u8>),
    /// The chat has it.
    Asked,
    /// For the chat to be other than `version`; the page has `have` lines,
    /// whose hash is `keep`.
    Waiting {
        version: u64,
        have: usize,
        keep: u64,
        until: u64,
    },
    Writing {
        out: Vec<u8>,
        at: usize,
    },
}

#[derive(Debug)]
struct Connection {
    socket: SocketHandle,
    serial: u32,
    /// When the state began.
    since: u64,
    state: State,
}

#[allow(missing_debug_implementations)]
pub struct Server<L: Link> {
    card: Card<L>,
    iface: Interface,
    sockets: SocketSet<'static>,
    dhcp: SocketHandle,
    connections: Vec<Connection>,
    asks: Vec<(Ticket, Ask)>,
    stop: bool,
    /// Complete when it has all its bytes.
    upload: Option<(Kind, Vec<u8>)>,
    code: String,
    wrong: u32,
    paused_until: u64,
    served: u64,
}

impl<L: Link> Server<L> {
    /// `code` is what the page must know; `seed` should differ each boot.
    pub fn new(link: L, code: String, seed: u64) -> Self {
        let mut card = Card {
            link,
            rx: vec![0; FRAME],
            tx: vec![0; FRAME],
        };
        let mut config = Config::new(PHONE_MAC.into());
        config.random_seed = seed;
        let mut iface = Interface::new(config, &mut card, Instant::ZERO);
        iface.update_ip_addrs(|a| {
            // There is room for one.
            let _ = a.push(IpCidr::new(IpAddress::Ipv4(PHONE_IP), 24));
        });
        let mut sockets = SocketSet::new(Vec::new());
        let packets =
            |bytes| udp::PacketBuffer::new(vec![udp::PacketMetadata::EMPTY; 4], vec![0; bytes]);
        let mut dhcp = udp::Socket::new(packets(4096), packets(2048));
        let _ = dhcp.bind(67);
        let dhcp = sockets.add(dhcp);
        let connections = (0..CONNECTIONS)
            .map(|_| {
                let mut socket = tcp::Socket::new(
                    tcp::SocketBuffer::new(vec![0; RECEIVE]),
                    tcp::SocketBuffer::new(vec![0; SEND]),
                );
                // A computer that is gone frees its connections.
                socket.set_timeout(Some(Duration::from_secs(15)));
                socket.set_keep_alive(Some(Duration::from_secs(5)));
                socket.set_nagle_enabled(false);
                Connection {
                    socket: sockets.add(socket),
                    serial: 0,
                    since: 0,
                    state: State::Reading(Vec::new()),
                }
            })
            .collect();
        Server {
            card,
            iface,
            sockets,
            dhcp,
            connections,
            asks: Vec::new(),
            stop: false,
            upload: None,
            code,
            wrong: 0,
            paused_until: 0,
            served: 0,
        }
    }

    pub fn link(&mut self) -> &mut L {
        &mut self.card.link
    }

    /// Requests answered so far.
    pub fn served(&self) -> u64 {
        self.served
    }

    /// Move frames and requests on. Never waits.
    pub fn poll(&mut self, now_ms: u64) {
        let now = Instant::from_millis(now_ms.min(i64::MAX as u64) as i64);
        self.iface.poll(now, &mut self.card, &mut self.sockets);
        self.addresses();
        for slot in 0..self.connections.len() {
            self.connection(slot, now_ms);
        }
        self.iface.poll(now, &mut self.card, &mut self.sockets);
    }

    /// The page asked to stop the reply; also seen in the middle of a step.
    pub fn stop_asked(&self) -> bool {
        self.stop
    }

    pub fn take_stop(&mut self) -> bool {
        core::mem::take(&mut self.stop)
    }

    /// The oldest request the chat has to answer.
    pub fn take(&mut self) -> Option<(Ticket, Ask)> {
        (!self.asks.is_empty()).then(|| self.asks.remove(0))
    }

    /// Answer `ticket` with JSON. Nothing happens if its page has gone.
    pub fn answer(&mut self, ticket: Ticket, status: u16, json: &str, now_ms: u64) {
        let known = self.connections.get(ticket.slot);
        if known.is_some_and(|c| c.serial == ticket.serial && matches!(c.state, State::Asked)) {
            let out = http::answer(status, "application/json", json.as_bytes());
            self.write(ticket.slot, out, now_ms);
        }
    }

    /// [`Self::answer`] with a sound.
    pub fn answer_wav(&mut self, ticket: Ticket, wav: &[u8], now_ms: u64) {
        let known = self.connections.get(ticket.slot);
        if known.is_some_and(|c| c.serial == ticket.serial && matches!(c.state, State::Asked)) {
            self.write(ticket.slot, http::answer(200, "audio/wav", wav), now_ms);
        }
    }

    /// Whether a page waits for news.
    pub fn waiting(&self) -> bool {
        let waits = |c: &Connection| matches!(c.state, State::Waiting { .. });
        self.connections.iter().any(waits)
    }

    /// The chat is at `version`: tell the pages that wait for another. `make`
    /// gives the JSON for a page that has so many lines with such a hash.
    pub fn news(&mut self, version: u64, now_ms: u64, mut make: impl FnMut(usize, u64) -> String) {
        for slot in 0..self.connections.len() {
            let State::Waiting {
                version: seen,
                have,
                keep,
                until,
            } = self.connections[slot].state
            else {
                continue;
            };
            if seen != version || now_ms >= until {
                let out = http::answer(200, "application/json", make(have, keep).as_bytes());
                self.write(slot, out, now_ms);
            }
        }
    }

    fn addresses(&mut self) {
        let socket = self.sockets.get_mut::<udp::Socket<'_>>(self.dhcp);
        while let Ok((packet, _)) = socket.recv() {
            if let Some(reply) = crate::dhcp::answer(packet) {
                // The client has no address yet.
                let _ = socket.send_slice(&reply, (Ipv4Address::BROADCAST, 68));
            }
        }
    }

    fn write(&mut self, slot: usize, out: Vec<u8>, now_ms: u64) {
        self.served += 1;
        let c = &mut self.connections[slot];
        c.state = State::Writing { out, at: 0 };
        c.since = now_ms;
    }

    fn connection(&mut self, slot: usize, now_ms: u64) {
        let c = &mut self.connections[slot];
        let socket = self.sockets.get_mut::<tcp::Socket<'_>>(c.socket);
        if !socket.is_open() {
            // Whoever had it is gone: an answer on the way finds a new serial.
            c.serial = c.serial.wrapping_add(1);
            c.state = State::Reading(Vec::new());
            c.since = now_ms;
            let _ = socket.listen(80);
            return;
        }
        // Not a closed connection, though nothing can be received yet.
        if matches!(socket.state(), tcp::State::Listen | tcp::State::SynReceived) {
            c.since = now_ms;
            return;
        }
        let slow = now_ms.saturating_sub(c.since) > SLOW_MS;
        match &mut c.state {
            State::Reading(got) => {
                while socket.can_recv() && got.len() <= http::MAX_HEAD + http::MAX_BODY {
                    let _ = socket.recv(|bytes| {
                        got.extend_from_slice(bytes);
                        (bytes.len(), ())
                    });
                }
                match http::parse(got) {
                    Ok(Some(request)) => self.request(slot, request, now_ms),
                    Err(http::Refused(status)) => {
                        let out = http::answer(status, "text/plain", b"refused");
                        self.write(slot, out, now_ms);
                    }
                    // Slow, or closed in the middle.
                    Ok(None) if slow || !socket.may_recv() => socket.abort(),
                    Ok(None) => {}
                }
            }
            State::Waiting { .. } | State::Asked => {
                // The page left; a new connection must find room.
                if !socket.may_recv() {
                    socket.abort();
                }
            }
            State::Writing { .. } => {}
        }
        let c = &mut self.connections[slot];
        let socket = self.sockets.get_mut::<tcp::Socket<'_>>(c.socket);
        if let State::Writing { out, at } = &mut c.state {
            if *at < out.len() {
                if let Ok(n) = socket.send_slice(&out[*at..]) {
                    *at += n;
                    if n > 0 {
                        c.since = now_ms;
                    }
                }
                if *at == out.len() {
                    socket.close();
                }
            }
            if now_ms.saturating_sub(c.since) > SLOW_MS {
                socket.abort();
            }
        }
    }

    /// The bytes from `at` on of a picture of `w` by `h` or of `n` samples. The
    /// first piece replaces what there was.
    fn piece(&mut self, r: &Request) -> u16 {
        let size = |name| number(&r.query, name).and_then(|v| usize::try_from(v).ok());
        let kind = match (r.path.as_str(), size("w"), size("h"), size("n")) {
            ("/api/picture", Some(width), Some(height), _) => Kind::Picture { width, height },
            ("/api/sound", _, _, Some(samples)) => Kind::Sound { samples },
            _ => return 400,
        };
        let Some(at) = size("at") else { return 400 };
        let Some(len) = kind.len() else { return 413 };
        if at == 0 {
            self.upload = None;
            let mut bytes = Vec::new();
            if bytes.try_reserve_exact(len).is_err() {
                return 413;
            }
            self.upload = Some((kind, bytes));
        }
        match &mut self.upload {
            Some((k, bytes)) if (*k, bytes.len()) == (kind, at) && r.body.len() <= len - at => {
                bytes.extend_from_slice(&r.body);
                200
            }
            _ => 409,
        }
    }

    /// What was sent, if all of it is there.
    fn whole(&mut self) -> Option<Media> {
        let (kind, bytes) = self.upload.take()?;
        if kind.len() != Some(bytes.len()) {
            return None;
        }
        Some(match kind {
            Kind::Picture { width, height } => Media::Picture(Picture {
                width,
                height,
                rgb: bytes,
            }),
            Kind::Sound { samples } => {
                let mut sound = Vec::new();
                sound.try_reserve_exact(samples).ok()?;
                let pairs = bytes.chunks_exact(2);
                sound.extend(pairs.map(|b| i16::from_le_bytes([b[0], b[1]])));
                Media::Sound(sound)
            }
        })
    }

    fn request(&mut self, slot: usize, r: Request, now_ms: u64) {
        let done = |status| http::answer(status, "application/json", b"{}");
        if !NAMES.contains(&r.host.as_str()) {
            return self.write(slot, done(421), now_ms);
        }
        if !r.post && r.path == "/" {
            return self.write(slot, http::answer(200, "text/html", PAGE), now_ms);
        }
        if !r.path.starts_with("/api/") {
            return self.write(slot, done(404), now_ms);
        }
        // A web page elsewhere can make a browser send a request here, but not
        // with this header.
        if now_ms < self.paused_until {
            return self.write(slot, done(429), now_ms);
        }
        match &r.code {
            Some(code) if *code == self.code => self.wrong = 0,
            Some(_) => {
                self.wrong += 1;
                if self.wrong >= WRONG_CODES {
                    self.wrong = 0;
                    self.paused_until = now_ms + PAUSE_MS;
                }
                return self.write(slot, done(401), now_ms);
            }
            None => return self.write(slot, done(401), now_ms),
        }
        if r.post && matches!(r.path.as_str(), "/api/picture" | "/api/sound") {
            let status = self.piece(&r);
            return self.write(slot, done(status), now_ms);
        }
        let text = String::from_utf8(r.body);
        let ask = match (r.post, r.path.as_str(), text) {
            (_, _, Err(_)) => return self.write(slot, done(400), now_ms),
            (false, "/api/chat", _) => {
                let c = &mut self.connections[slot];
                c.since = now_ms;
                c.state = State::Waiting {
                    version: number(&r.query, "v").unwrap_or(u64::MAX),
                    have: number(&r.query, "n").unwrap_or(0) as usize,
                    keep: number(&r.query, "h").unwrap_or(0),
                    until: now_ms + WAIT_MS,
                };
                return;
            }
            (true, "/api/stop", _) => {
                self.stop = true;
                return self.write(slot, done(200), now_ms);
            }
            (true, "/api/send", Ok(t)) if !t.trim().is_empty() => {
                let media = match number(&r.query, "with") {
                    Some(1) => match self.whole() {
                        None => return self.write(slot, done(400), now_ms),
                        media => media,
                    },
                    _ => None,
                };
                Ask::Send(t, media)
            }
            (true, "/api/new", _) => Ask::New,
            (true, "/api/speak", _) => Ask::Speak,
            (false, "/api/said", _) => Ask::Said,
            (false, "/api/models", _) => Ask::Models,
            (true, "/api/model", Ok(t)) => Ask::Model(t),
            (false, "/api/chats", _) => Ask::Chats,
            (true, "/api/open", Ok(t)) => match t.trim().parse() {
                Ok(id) => Ask::Open(id),
                Err(_) => return self.write(slot, done(400), now_ms),
            },
            (true, "/api/send", _) => return self.write(slot, done(400), now_ms),
            _ => return self.write(slot, done(404), now_ms),
        };
        let c = &mut self.connections[slot];
        c.state = State::Asked;
        c.since = now_ms;
        let ticket = Ticket {
            slot,
            serial: c.serial,
        };
        self.asks.push((ticket, ask));
    }
}

/// [`Link`] as smoltcp wants it.
struct Card<L> {
    link: L,
    rx: Vec<u8>,
    tx: Vec<u8>,
}

struct Received<'a>(&'a [u8]);
struct Sender<'a, L>(&'a mut L, &'a mut [u8]);

impl<L: Link> Device for Card<L> {
    type RxToken<'a>
        = Received<'a>
    where
        L: 'a;
    type TxToken<'a>
        = Sender<'a, L>
    where
        L: 'a;

    fn receive(&mut self, _: Instant) -> Option<(Received<'_>, Sender<'_, L>)> {
        // An answer may be needed at once: a frame waits until it has room.
        if !self.link.room() {
            return None;
        }
        let n = self.link.receive(&mut self.rx)?;
        let frame = self.rx.get(..n)?;
        Some((Received(frame), Sender(&mut self.link, &mut self.tx)))
    }

    fn transmit(&mut self, _: Instant) -> Option<Sender<'_, L>> {
        self.link
            .room()
            .then_some(Sender(&mut self.link, &mut self.tx))
    }

    fn capabilities(&self) -> DeviceCapabilities {
        let mut c = DeviceCapabilities::default();
        c.medium = Medium::Ethernet;
        c.max_transmission_unit = FRAME;
        c.max_burst_size = Some(4);
        c
    }
}

impl RxToken for Received<'_> {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(self.0)
    }
}

impl<L: Link> TxToken for Sender<'_, L> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        let frame = &mut self.1[..len];
        let r = f(frame);
        self.0.send(frame);
        r
    }
}
