//! The chat's web page over the USB cable (`bmllm.net=usb`): the frames of the
//! phone's network card go to `web_chat`, and its requests to the App.
//!
//! [`Web::poll`] only moves frames and may run in the middle of an engine step;
//! [`Web::serve`] also answers for the App, between steps.

use alloc::format;
use alloc::string::String;

use tui::app::App;
use tui::input::UiAction;
use tui::engine::Picture;
use web_chat::{Ask, Link, Server, Ticket};

use crate::board::usb;

/// Between two looks at whether the chat changed, for pages that wait.
const NEWS_NS: u64 = 50_000_000;
/// For an answer to leave before the App loads a model and nothing else runs.
const FLUSH_NS: u64 = 100_000_000;

struct Card;

impl Link for Card {
    fn receive(&mut self, frame: &mut [u8]) -> Option<usize> {
        usb::net_receive(|got| {
            let n = got.len().min(frame.len());
            frame[..n].copy_from_slice(&got[..n]);
            n
        })
    }
    fn room(&mut self) -> bool {
        usb::net_room()
    }
    fn send(&mut self, frame: &[u8]) {
        // TCP sends a dropped one again.
        let _ = usb::net_send(frame.len(), |to| to.copy_from_slice(frame));
    }
}

pub struct Web {
    server: Server<Card>,
    next_news_ns: u64,
    up: bool,
    code: String,
}

/// Six digits and a seed. The counter runs at 19.2 MHz since the phone was
/// switched on, and a person started this boot: enough for a code that allows
/// five guesses a minute, on a cable. It is no key.
fn secrets() -> (String, u64) {
    let mut hash = benchmark::sha256::Sha256::new();
    for _ in 0..64 {
        hash.update(&crate::board::timer::now_ns().to_le_bytes());
        core::hint::spin_loop();
    }
    let digest = hash.finalize();
    let number = |at: usize| {
        let mut b = [0u8; 8];
        b.copy_from_slice(&digest[at..at + 8]);
        u64::from_le_bytes(b)
    };
    (format!("{:06}", number(0) % 1_000_000), number(8))
}

impl Web {
    /// The server, if this boot asked for it.
    pub fn new(bootargs: Option<&str>, app: &mut App) -> Option<Web> {
        if !usb::net_requested(bootargs) || !usb::is_active() {
            return None;
        }
        let (code, seed) = secrets();
        let shown = code.clone();
        println!("BMLLM: WEB url=http://{} code={}", web_chat::PHONE_IP, code);
        app.set_web_line(Some(format!(
            "web page: http://{}  code: {}",
            web_chat::PHONE_IP,
            code
        )));
        Some(Web {
            server: Server::new(Card, code, seed),
            next_news_ns: 0,
            up: false,
            code: shown,
        })
    }

    pub fn poll(&mut self, now_ns: u64) {
        self.server.poll(now_ns / 1_000_000);
    }

    /// Where the page is, for a console that came late.
    pub fn print_address(&self) {
        println!(
            "BMLLM: WEB link={} served={} url=http://{} code={}",
            self.up,
            self.server.served(),
            web_chat::PHONE_IP,
            self.code
        );
    }

    /// The page asked to stop the reply.
    pub fn stop_asked(&self) -> bool {
        self.server.stop_asked()
    }

    pub fn serve(&mut self, app: &mut App, clock: &dyn Fn() -> u64) {
        self.poll(clock());
        if self.server.take_stop() {
            app.on_action(UiAction::Cancel);
        }
        while let Some((ticket, ask)) = self.server.take() {
            self.answer(app, ticket, ask, clock);
            self.next_news_ns = 0;
        }
        let now = clock();
        if now >= self.next_news_ns {
            self.next_news_ns = now + NEWS_NS;
            if self.server.waiting() {
                let version = app.web_version();
                self.server.news(version, now / 1_000_000, |have, keep| {
                    app.web_chat(version, have, keep)
                });
            }
            let up = usb::net_up();
            if up != self.up {
                self.up = up;
                self.print_address();
            }
        }
    }

    fn answer(&mut self, app: &mut App, ticket: Ticket, ask: Ask, clock: &dyn Fn() -> u64) {
        let done = match ask {
            Ask::Models => Ok(app.web_models()),
            Ask::Chats => Ok(app.web_chats()),
            Ask::Send(text, media) => {
                let media = media.map(|media| match media {
                    web_chat::Media::Picture(p) => tui::engine::Media::Picture(Picture {
                        width: p.width,
                        height: p.height,
                        rgb: p.rgb,
                    }),
                    web_chat::Media::Sound(s) => tui::engine::Media::Sound(s),
                });
                app.web_send(&text, media).map(|()| "{}".into())
            }
            Ask::Speak => app.web_speak().map(|()| "{}".into()),
            Ask::Said => match app.web_said() {
                Some(wav) => return self.server.answer_wav(ticket, wav, clock() / 1_000_000),
                None => Err("There is no sound."),
            },
            Ask::New => app.web_new().map(|()| "{}".into()),
            Ask::Open(id) => app.web_open(id).map(|()| "{}".into()),
            Ask::Model(id) => {
                let may = app.web_may_load(&id);
                self.reply(ticket, may.map(|()| "{}".into()), clock());
                if may.is_ok() {
                    let end = clock() + FLUSH_NS;
                    while clock() < end {
                        self.poll(clock());
                    }
                    app.web_model(&id);
                }
                return;
            }
        };
        self.reply(ticket, done, clock());
    }

    fn reply(&mut self, ticket: Ticket, done: Result<String, &str>, now_ns: u64) {
        let (status, json) = match done {
            Ok(json) => (200, json),
            // The refusals are plain sentences: nothing in them needs escapes.
            Err(why) => (409, format!("{{\"error\":\"{why}\"}}")),
        };
        self.server.answer(ticket, status, &json, now_ns / 1_000_000);
    }
}
