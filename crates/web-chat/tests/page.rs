//! The server against a whole client stack, over a wire that can lose frames.
//! HOST TESTED.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use smoltcp::iface::{Config, Interface, SocketHandle, SocketSet};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::socket::{dhcpv4, tcp};
use smoltcp::time::{Duration, Instant};
use smoltcp::wire::{EthernetAddress, IpCidr};
use web_chat::{Ask, Link, Media, Picture, Server, HOST_IP, PHONE_IP};

type Frames = Rc<RefCell<VecDeque<Vec<u8>>>>;

/// One end of the wire. Every `lose`-th frame it sends is lost (0: none).
#[derive(Clone, Default)]
struct End {
    input: Frames,
    output: Frames,
    lose: usize,
    sent: usize,
}

impl Link for End {
    fn receive(&mut self, frame: &mut [u8]) -> Option<usize> {
        let f = self.input.borrow_mut().pop_front()?;
        frame[..f.len()].copy_from_slice(&f);
        Some(f.len())
    }
    fn room(&mut self) -> bool {
        self.output.borrow().len() < 16
    }
    fn send(&mut self, frame: &[u8]) {
        self.sent += 1;
        if self.lose == 0 || !self.sent.is_multiple_of(self.lose) {
            self.output.borrow_mut().push_back(frame.to_vec());
        }
    }
}

struct Rx(Vec<u8>);
impl RxToken for Rx {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(&self.0)
    }
}
struct Tx<'a>(&'a mut End);
impl TxToken for Tx<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        let mut b = vec![0; len];
        let r = f(&mut b);
        self.0.send(&b);
        r
    }
}
impl Device for End {
    type RxToken<'a> = Rx;
    type TxToken<'a> = Tx<'a>;
    fn receive(&mut self, _: Instant) -> Option<(Rx, Tx<'_>)> {
        let f = self.input.borrow_mut().pop_front()?;
        Some((Rx(f), Tx(self)))
    }
    fn transmit(&mut self, _: Instant) -> Option<Tx<'_>> {
        Some(Tx(self))
    }
    fn capabilities(&self) -> DeviceCapabilities {
        let mut c = DeviceCapabilities::default();
        c.medium = Medium::Ethernet;
        c.max_transmission_unit = 1514;
        c
    }
}

const CODE: &str = "314159";

struct Pair {
    server: Server<End>,
    wire: End,
    iface: Interface,
    sockets: SocketSet<'static>,
    now: u64,
    port: u16,
}

impl Pair {
    fn new(lose: usize) -> Pair {
        let (a, b) = (Frames::default(), Frames::default());
        let end = |input: &Frames, output: &Frames| End {
            input: input.clone(),
            output: output.clone(),
            lose,
            sent: 0,
        };
        let mut wire = end(&b, &a);
        let mac = EthernetAddress([2, 0x42, 0x4d, 0x4c, 0x4c, 1]);
        let mut iface = Interface::new(Config::new(mac.into()), &mut wire, Instant::ZERO);
        iface.update_ip_addrs(|x| x.push(IpCidr::new(HOST_IP.into(), 24)).unwrap());
        Pair {
            server: Server::new(end(&a, &b), CODE.into(), 7),
            wire,
            iface,
            sockets: SocketSet::new(vec![]),
            now: 1000,
            port: 50_000,
        }
    }

    fn step(&mut self) {
        self.now += 10;
        let t = Instant::from_millis(self.now as i64);
        self.iface.poll(t, &mut self.wire, &mut self.sockets);
        self.server.poll(self.now);
    }

    /// Open a connection and send `bytes` on it.
    fn send(&mut self, bytes: &[u8]) -> SocketHandle {
        let buffer = |n| tcp::SocketBuffer::new(vec![0; n]);
        let mut s = tcp::Socket::new(buffer(64 << 10), buffer(64 << 10));
        s.set_timeout(Some(Duration::from_secs(60)));
        self.port += 1;
        s.connect(self.iface.context(), (PHONE_IP, 80), self.port)
            .unwrap();
        let h = self.sockets.add(s);
        for _ in 0..3000 {
            if self.sockets.get_mut::<tcp::Socket>(h).can_send() {
                break;
            }
            self.step();
        }
        let s = self.sockets.get_mut::<tcp::Socket>(h);
        assert_eq!(s.send_slice(bytes), Ok(bytes.len()));
        h
    }

    /// The whole answer, once the server closed the connection.
    fn finish(&mut self, h: SocketHandle) -> Option<(u16, String)> {
        let mut got = Vec::new();
        for _ in 0..4000 {
            self.step();
            let s = self.sockets.get_mut::<tcp::Socket>(h);
            while s.can_recv() {
                s.recv(|b| (b.len(), got.extend_from_slice(b))).unwrap();
            }
            if !s.may_recv() {
                s.close();
                for _ in 0..20 {
                    self.step();
                }
                self.sockets.remove(h);
                let text = String::from_utf8(got).ok()?;
                let (head, body) = text.split_once("\r\n\r\n")?;
                assert!(head.contains(&format!("Content-Length: {}\r\n", body.len())));
                return Some((head[9..12].parse().unwrap(), body.into()));
            }
        }
        panic!("no answer");
    }

    fn ask(&mut self, bytes: &str) -> (u16, String) {
        let h = self.send(bytes.as_bytes());
        self.finish(h).expect("an answer")
    }
}

fn get(path: &str, code: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: 192.168.77.1\r\nX-Code: {code}\r\n\r\n")
}

fn post(path: &str, body: &str) -> String {
    format!(
        "POST {path} HTTP/1.1\r\nHost: 192.168.77.1\r\nX-Code: {CODE}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

#[test]
fn the_computer_gets_an_address_and_no_route() {
    let mut p = Pair::new(0);
    p.iface.update_ip_addrs(|a| a.clear());
    let h = p.sockets.add(dhcpv4::Socket::new());
    let mut got = None;
    for _ in 0..1000 {
        p.step();
        if let Some(dhcpv4::Event::Configured(c)) = p.sockets.get_mut::<dhcpv4::Socket>(h).poll() {
            got = Some((c.address, c.router, c.dns_servers.len()));
            break;
        }
    }
    let (address, router, names) = got.expect("an address");
    assert_eq!(address.address(), HOST_IP);
    // Either would take the computer's internet traffic to the phone.
    assert_eq!((address.prefix_len(), router, names), (24, None, 0));
}

#[test]
fn the_page_is_open_and_the_chat_needs_the_code() {
    let mut p = Pair::new(0);
    let (status, page) = p.ask("GET / HTTP/1.1\r\nHost: 192.168.77.1\r\n\r\n");
    assert_eq!(status, 200);
    assert!(page.starts_with("<!doctype html>"));
    // What the page shows and plays is what its policy lets a browser load.
    let head = String::from_utf8(web_chat::http::answer(200, "text/html", b"")).unwrap();
    for (used, allowed) in [
        ("toDataURL", "img-src blob: data:"),
        ("createObjectURL", "media-src blob:"),
    ] {
        assert!(page.contains(used) && head.contains(allowed), "{used}");
    }
    let plain = |path: &str| format!("GET {path} HTTP/1.1\r\nHost: 192.168.77.1\r\n\r\n");
    assert_eq!(p.ask(&plain("/api/models")).0, 401);
    assert_eq!(p.ask(&plain("/other")).0, 404);
    // A name that someone else's page points here.
    let other = "GET / HTTP/1.1\r\nHost: evil.example\r\n\r\n";
    assert_eq!(p.ask(other).0, 421);
    assert_eq!(p.ask("GET / HTTP/1.1\r\n\r\n").0, 421);
    assert_eq!(p.ask("OPTIONS /api/send HTTP/1.1\r\n\r\n").0, 405);
    assert!(p.server.take().is_none());
}

#[test]
fn guessing_the_code_is_slow() {
    let mut p = Pair::new(0);
    for guess in 0..5 {
        assert_eq!(p.ask(&get("/api/models", &format!("00000{guess}"))).0, 401);
    }
    assert_eq!(p.ask(&get("/api/models", CODE)).0, 429, "the right one too");
    p.now += 60_000;
    let h = p.send(get("/api/models", CODE).as_bytes());
    for _ in 0..20 {
        p.step();
    }
    let (ticket, ask) = p.server.take().expect("let in");
    assert_eq!(ask, Ask::Models);
    p.server.answer(ticket, 200, "[]", p.now);
    // A second answer to the same ticket goes nowhere.
    p.server.answer(ticket, 200, "[1]", p.now);
    assert_eq!(p.finish(h), Some((200, "[]".into())));
}

#[test]
fn requests_reach_the_chat_and_news_reaches_the_page() {
    for lose in [0, 5] {
        let mut p = Pair::new(lose);
        let waiting = p.send(get("/api/chat?v=4&n=2&h=18446744073709551615", CODE).as_bytes());
        let h = p.send(post("/api/send", "Grüße").as_bytes());
        let mut ask = None;
        for _ in 0..3000 {
            p.step();
            p.server.news(4, p.now, |_, _| panic!("nothing is new"));
            ask = p.server.take();
            if ask.is_some() {
                break;
            }
        }
        let (ticket, ask) = ask.expect("the prompt");
        assert_eq!(ask, Ask::Send("Grüße".into(), None));
        p.server.answer(ticket, 200, "{}", p.now);
        assert_eq!(p.finish(h), Some((200, "{}".into())));
        // Long enough to need many segments and more than one buffer.
        let long = "x".repeat(60_000);
        p.server
            .news(5, p.now, |have, keep| format!("{have}{keep}{long}"));
        let (status, body) = p.finish(waiting).unwrap();
        assert_eq!(
            (status, body.len()),
            (200, 60_021),
            "every {lose}th frame lost"
        );
        assert!(body.starts_with(&format!("2{}x", u64::MAX)));
    }
}

fn piece(path: &str, body: &[u8]) -> Vec<u8> {
    let length = format!("Content-Length: {}", body.len());
    let mut b = post(path, "")
        .replace("Content-Length: 0", &length)
        .into_bytes();
    b.extend_from_slice(body);
    b
}

#[test]
fn a_sound_comes_in_pieces_and_goes_with_one_message() {
    let mut p = Pair::new(8);
    let sound: Vec<i16> = (0..3000).map(|i| i * 10 - 15000).collect();
    let bytes: Vec<u8> = sound.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut put = |path: &str, body: &[u8]| {
        let h = p.send(&piece(path, body));
        p.finish(h).unwrap().0
    };
    assert_eq!(put("/api/sound?n=3000&at=0", &bytes[..4001]), 200);
    // Not a picture halfway, nor another length.
    assert_eq!(put("/api/picture?w=40&h=50&at=4001", &bytes[4001..]), 409);
    assert_eq!(put("/api/sound?n=3001&at=4001", &bytes[4001..]), 409);
    assert_eq!(put("/api/sound?n=3000&at=4001", &bytes[4001..]), 200);
    for (path, status) in [
        ("/api/sound?at=0", 400),
        ("/api/sound?n=5", 400),
        ("/api/sound?n=0&at=0", 413),
        ("/api/sound?n=960001&at=0", 413),
        ("/api/sound?n=18446744073709551615&at=0", 413),
    ] {
        assert_eq!(put(path, b""), status, "{path}");
    }
    p.send(post("/api/send?with=1", "What?").as_bytes());
    let ask = (0..500).find_map(|_| {
        p.step();
        p.server.take()
    });
    assert_eq!(
        ask.unwrap().1,
        Ask::Send("What?".into(), Some(Media::Sound(sound)))
    );
}

#[test]
fn a_picture_comes_in_pieces_and_goes_with_one_message() {
    let mut p = Pair::new(7);
    let rgb: Vec<u8> = (0..40 * 30 * 3).map(|i| (i % 251) as u8).collect();
    let piece = |at: usize, body: &[u8]| piece(&format!("/api/picture?w=40&h=30&at={at}"), body);
    let put = |p: &mut Pair, at: usize, body: &[u8]| {
        let h = p.send(&piece(at, body));
        p.finish(h).unwrap().0
    };
    // Not from the middle, and not sent before it is whole.
    assert_eq!(put(&mut p, 2000, &rgb[2000..]), 409);
    assert_eq!(put(&mut p, 0, &rgb[..2000]), 200);
    assert_eq!(p.ask(&post("/api/send?with=1", "What?")).0, 400);
    assert_eq!(put(&mut p, 0, &rgb[..2000]), 200);
    assert_eq!(put(&mut p, 2000, &rgb), 409);
    assert_eq!(put(&mut p, 2000, &rgb[2000..]), 200);
    let h = p.send(post("/api/send?with=1", "What?").as_bytes());
    let ask = (0..500).find_map(|_| {
        p.step();
        p.server.take()
    });
    let (ticket, ask) = ask.unwrap();
    let want = Picture {
        width: 40,
        height: 30,
        rgb,
    };
    assert_eq!(ask, Ask::Send("What?".into(), Some(Media::Picture(want))));
    p.server.answer(ticket, 200, "{}", p.now);
    assert_eq!(p.finish(h).unwrap().0, 200);
    // It went with that one.
    assert_eq!(p.ask(&post("/api/send?with=1", "What?")).0, 400);
    // Sizes that do not fit, or overflow.
    for (w, h) in [
        ("99999", "99999"),
        ("0", "5"),
        ("18446744073709551615", "2"),
        ("x", "1"),
    ] {
        let path = format!("/api/picture?w={w}&h={h}&at=0");
        assert!(matches!(p.ask(&post(&path, "")).0, 400 | 413), "{w} {h}");
    }
}

#[test]
fn stop_needs_no_answer_from_the_chat() {
    let mut p = Pair::new(0);
    assert!(!p.server.stop_asked());
    assert_eq!(p.ask(&post("/api/stop", "")).0, 200);
    assert!(p.server.stop_asked() && p.server.take_stop() && !p.server.stop_asked());
    for (request, status) in [
        (post("/api/open", "x"), 400),
        (post("/api/send", " \n"), 400),
        (post("/api/none", ""), 404),
        (get("/api/send", CODE), 404),
        (
            post("/api/send", "a").replace("\r\n\r\na", "\r\n\r\n\u{0}"),
            200,
        ),
    ] {
        if status == 200 {
            continue;
        }
        assert_eq!(p.ask(&request).0, status, "{request:?}");
    }
    assert!(p.server.take().is_none());
}

#[test]
fn stalled_connections_make_room_again() {
    let mut p = Pair::new(0);
    // Every connection there is, each with half a request.
    let all: Vec<_> = (0..8).map(|_| p.send(b"GET / HT")).collect();
    let start = p.now;
    while p.now < start + 11_000 {
        p.step();
    }
    for h in all {
        p.sockets.remove(h);
    }
    assert_eq!(p.ask("GET / HTTP/1.1\r\nHost: 192.168.77.1\r\n\r\n").0, 200);
}

#[test]
fn a_page_that_went_away_frees_its_place() {
    let mut p = Pair::new(0);
    for _ in 0..40 {
        let h = p.send(get("/api/chat?v=1&n=0", CODE).as_bytes());
        for _ in 0..5 {
            p.step();
        }
        // As a browser tab that is closed.
        p.sockets.get_mut::<tcp::Socket>(h).abort();
        for _ in 0..5 {
            p.step();
        }
        p.sockets.remove(h);
        p.server.news(1, p.now, |_, _| panic!("nothing is new"));
    }
    assert_eq!(p.ask("GET / HTTP/1.1\r\nHost: 192.168.77.1\r\n\r\n").0, 200);
}

#[test]
fn junk_on_the_wire_does_no_harm() {
    let mut p = Pair::new(0);
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    // Real frames, to be damaged.
    let mut seen: Vec<Vec<u8>> = Vec::new();
    let h = p.send(get("/api/models", CODE).as_bytes());
    p.iface.poll(
        Instant::from_millis(p.now as i64),
        &mut p.wire,
        &mut p.sockets,
    );
    seen.extend(p.wire.output.borrow().iter().cloned());
    p.sockets.remove(h);
    assert!(!seen.is_empty());
    seen.push(vec![0xff; 342]);
    for i in 0..60_000 {
        let mut f = seen[next() as usize % seen.len()].clone();
        for _ in 0..=next() % 8 {
            let at = next() as usize % f.len();
            f[at] = next() as u8;
        }
        f.truncate(1 + next() as usize % f.len());
        p.wire.output.borrow_mut().push_back(f);
        if i % 8 == 0 {
            p.now += 1;
            p.server.poll(p.now);
            assert!(p.wire.output.borrow().is_empty());
            p.wire.input.borrow_mut().clear();
        }
    }
    while p.server.take().is_some() {}
    // Whatever half-open connections that made have timed out.
    p.now += 16_000;
    for _ in 0..50 {
        p.step();
    }
    assert_eq!(p.ask("GET / HTTP/1.1\r\nHost: 192.168.77.1\r\n\r\n").0, 200);
}

#[test]
fn the_spoken_reply_is_asked_for_and_fetched_whole() {
    let mut p = Pair::new(7);
    // Two seconds of sound, sent over a wire that loses frames.
    let wav: String = (0..96_044u32)
        .map(|i| char::from(b'a' + (i % 23) as u8))
        .collect();
    for (request, wanted) in [
        (post("/api/speak", ""), Ask::Speak),
        (get("/api/said", CODE), Ask::Said),
    ] {
        let h = p.send(request.as_bytes());
        let asked = (0..500).find_map(|_| {
            p.step();
            p.server.take()
        });
        let (ticket, ask) = asked.unwrap();
        assert_eq!(ask, wanted);
        p.server.answer_wav(ticket, wav.as_bytes(), p.now);
        // A second answer to the same request goes nowhere.
        p.server.answer_wav(ticket, b"other", p.now);
        assert_eq!(p.finish(h).unwrap(), (200, wav.clone()));
    }
    assert_eq!(p.ask(&get("/api/said", "000000")).0, 401);
    assert!(p.server.take().is_none());
}
