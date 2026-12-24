//! The chat for a web page: what it shows as JSON, and what the page may do.
//! Everything goes through the functions a finger uses.

use super::{App, ChatRole, Screen};
use crate::engine::{BenchStatus, EngineError, EngineStep, Media};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write;
use inference_core::speech::RATE;

/// Why a request was not done, for the page to show.
pub type Refusal = &'static str;

const BUSY: Refusal = "The model is answering. Stop it first.";

fn quote(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// FNV-1a.
struct Hash(u64);

impl Hash {
    fn add(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        // Two texts are not the same as one that is both.
        self.0 = (self.0 ^ 0x1ff).wrapping_mul(0x100_0000_01b3);
    }
}

impl App {
    fn web_lines(&self, n: usize) -> Hash {
        let mut h = Hash(0xcbf2_9ce4_8422_2325);
        for l in &self.chat.lines[..n] {
            h.add(&[l.role as u8, u8::from(l.struck)]);
            h.add(l.text.as_bytes());
        }
        h
    }

    fn web_note(&self) -> Option<String> {
        self.wait_line_now()
            .map(|(text, _)| text)
            .or_else(|| self.thermal_warning.clone())
            .or_else(|| self.model_failed_reason().map(String::from))
    }

    /// The page's address and code, shown on the System page; `None`: no page.
    pub fn set_web_line(&mut self, line: Option<String>) {
        self.web_line = line;
        self.dirty_full = true;
    }

    /// Changes when anything [`Self::web_chat`] tells changes.
    pub fn web_version(&self) -> u64 {
        let mut h = self.web_lines(self.chat.lines.len());
        h.add(&[
            u8::from(self.engine_active),
            u8::from(self.is_model_ready()),
            u8::from(self.speaking),
        ]);
        h.add(&self.said_count.to_le_bytes());
        h.add(self.model_name().as_bytes());
        h.add(self.web_note().unwrap_or_default().as_bytes());
        h.0
    }

    /// The chat, without the first `have` lines if their hash is `hash`: what
    /// `keep` was in an earlier answer. The last line may still grow, so it is
    /// not counted in `keep`.
    pub fn web_chat(&self, version: u64, have: usize, hash: u64) -> String {
        let lines = &self.chat.lines;
        let from = match have <= lines.len() && self.web_lines(have).0 == hash {
            true => have,
            false => 0,
        };
        let settled = lines.len().saturating_sub(1);
        let mut out = format!(
            "{{\"v\":\"{version}\",\"from\":{from},\"have\":{settled},\"keep\":\"{}\",\"busy\":{},\"ready\":{},\"model\":",
            self.web_lines(settled).0,
            self.engine_active,
            self.is_model_ready(),
        );
        quote(&mut out, self.model_name());
        out.push_str(",\"note\":");
        quote(&mut out, &self.web_note().unwrap_or_default());
        let stats = self.stats();
        let _ = write!(
            out,
            ",\"used\":{},\"room\":{},\"sees\":{}",
            stats.context_used,
            stats.context_limit,
            self.cfg.engine().is_some_and(|e| e.sees().is_some())
        );
        let _ = write!(
            out,
            ",\"speaking\":{},\"said\":{}",
            self.speaking,
            self.said.as_ref().map_or(0, |_| self.said_count)
        );
        if let Some(rate) = stats.decode_tok_s.filter(|r| r.is_finite()) {
            let _ = write!(out, ",\"rate\":{rate:.1}");
        }
        if let Some(ns) = self.cfg.engine().and_then(|e| e.picture_ns()) {
            let _ = write!(out, ",\"looked_ms\":{}", ns / 1_000_000);
        }
        out.push_str(",\"lines\":[");
        for (i, l) in lines[from..].iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let (role, text) = match l.role {
                ChatRole::User => ("user", l.text.strip_prefix("> ").unwrap_or(&l.text)),
                ChatRole::Assistant => ("reply", l.text.as_str()),
                ChatRole::Meta => ("note", l.text.as_str()),
                ChatRole::Warning | ChatRole::Error => ("error", l.text.as_str()),
            };
            let _ = write!(
                out,
                "{{\"role\":\"{role}\",\"struck\":{},\"text\":",
                l.struck
            );
            quote(&mut out, text);
            out.push('}');
        }
        out.push_str("]}");
        out
    }

    fn web_idle(&self) -> Result<(), Refusal> {
        match self.engine_active || matches!(self.bench_status, BenchStatus::Running { .. }) {
            true => Err(BUSY),
            false => Ok(()),
        }
    }

    /// Send a message. What was being typed on the phone stays there.
    pub fn web_send(&mut self, text: &str, media: Option<Media>) -> Result<(), Refusal> {
        self.web_idle()?;
        let text = text.trim();
        if text.starts_with('/') {
            return Err("Commands work on the phone only.");
        }
        if !self.is_model_ready() {
            return Err("No model is loaded.");
        }
        if self.read_only_reason().is_some() {
            return Err("This chat is read only. Start a new one.");
        }
        if self.thermal_prompt_queued {
            return Err("A message is already waiting.");
        }
        if media.is_some() {
            self.load_media_file()?;
        }
        self.media = media;
        let typed = core::mem::take(&mut self.chat.prompt);
        let cursor = core::mem::replace(&mut self.chat.cursor, 0);
        self.chat.prompt = text.chars().collect();
        self.navigate(Screen::Chat);
        self.submit_prompt();
        // One that waits for the phone to cool is sent from the prompt.
        if !self.thermal_prompt_queued {
            self.chat.prompt = typed;
            self.chat.cursor = cursor;
        }
        self.mark_prompt();
        Ok(())
    }

    /// Say the last reply. The sound is [`Self::web_said`] when it is over.
    pub fn web_speak(&mut self) -> Result<(), Refusal> {
        self.web_idle()?;
        if !self.is_model_ready() {
            return Err("No model is loaded.");
        }
        if self.thermal_prompt_queued || self.thermal_cooldown_remaining_ns(self.now_ns) > 0 {
            return Err("The phone is cooling down. Try again in a moment.");
        }
        let mut lines = self.chat.lines.iter().rev();
        let reply = lines.find(|l| l.role == ChatRole::Assistant && !l.struck);
        let text = reply.map(|l| l.text.clone()).unwrap_or_default();
        self.load_media_file()?;
        let begun = match self.cfg.engine_mut() {
            Some(engine) => engine.speak(&text),
            None => return Err("No model is loaded."),
        };
        if let Err(error) = begun {
            self.push_log(&format!("speech: {}", error.message()));
            return Err(match error {
                EngineError::EmptyInput => "There is no reply to say.",
                _ => "This reply cannot be said. The phone's log says why.",
            });
        }
        self.said = None;
        self.speaking = true;
        self.engine_active = true;
        self.sent_ns = self.now_ns;
        self.push_log("speech: started");
        self.mark_prompt();
        Ok(())
    }

    /// The last speech as a WAV file.
    pub fn web_said(&self) -> Option<&[u8]> {
        self.said.as_deref()
    }

    pub(super) fn handle_speech_step(&mut self, step: EngineStep) {
        let line = match step {
            EngineStep::Progress | EngineStep::Token(_) => return,
            EngineStep::Done => {
                let said = self.cfg.engine_mut().and_then(|e| e.take_speech());
                let samples = said.as_ref().map_or(0, Vec::len);
                self.said = said.and_then(|s| wav(&s));
                self.said_count = self.said_count.wrapping_add(1).max(1);
                let ms = samples * 1000 / RATE;
                format!("speech: {}.{} s of sound", ms / 1000, ms % 1000 / 100)
            }
            EngineStep::Error(error) => format!("speech: {}", error.message()),
            EngineStep::Idle => String::from("speech: ended"),
        };
        self.engine_active = false;
        self.speaking = false;
        self.push_log(&line);
        self.mark_prompt();
    }

    /// Gives the model its encoders, once.
    fn load_media_file(&mut self) -> Result<(), Refusal> {
        match self.cfg.engine().and_then(|e| e.sees()) {
            Some(true) => return Ok(()),
            Some(false) => {}
            None => return Err("This model takes text only. LFM3 takes pictures and sounds."),
        }
        let file = match self.cfg.model_host.as_mut() {
            Some(host) => host.media_file(),
            None => return Err("The encoders are not on this phone."),
        };
        let given = match (file, self.cfg.engine_mut()) {
            (Ok(file), Some(engine)) => {
                let given = engine.give_media_file(file);
                given.map_err(|e| String::from(e.message()))
            }
            (Err(error), _) => Err(error.ui_message()),
            (_, None) => Err(String::from("no model")),
        };
        given.map_err(|why| {
            self.push_log(&format!("pictures: {why}"));
            "The encoders could not be loaded. The phone's log says why."
        })
    }

    pub fn web_new(&mut self) -> Result<(), Refusal> {
        self.web_idle()?;
        self.new_conversation();
        Ok(())
    }

    /// The saved chats, newest first.
    pub fn web_chats(&mut self) -> String {
        self.refresh_history();
        let mut out = String::from("[");
        for (i, c) in self.chats().iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let open = self.current_conversation_id() == Some(c.id);
            let _ = write!(
                out,
                "{{\"id\":{},\"messages\":{},\"open\":{open},\"title\":",
                c.id, c.messages
            );
            quote(&mut out, &c.title);
            out.push('}');
        }
        out.push(']');
        out
    }

    pub fn web_open(&mut self, id: u32) -> Result<(), Refusal> {
        self.web_idle()?;
        self.open_chat(id);
        match self.current_conversation_id() == Some(id) {
            true => Ok(()),
            false => Err("That chat could not be read."),
        }
    }

    pub fn web_models(&mut self) -> String {
        if self.models_listing.is_none() {
            self.refresh_models();
        }
        let mut out = String::from("[");
        let entries = self.models_listing.iter().flat_map(|l| &l.entries);
        for (i, e) in entries.enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"size\":{},\"supported\":{},\"current\":{},\"id\":",
                e.size,
                e.supported,
                e.model_id == self.selected_model_id()
            );
            quote(&mut out, &e.model_id);
            out.push_str(",\"name\":");
            quote(&mut out, &e.name);
            out.push('}');
        }
        out.push(']');
        out
    }

    /// Whether the model could be asked for: [`Self::web_model`] takes long,
    /// and the page is answered before it.
    pub fn web_may_load(&self, id: &str) -> Result<(), Refusal> {
        self.web_idle()?;
        let mut entries = self.models_listing.iter().flat_map(|l| &l.entries);
        match entries.find(|e| e.model_id == id) {
            Some(e) if e.supported => Ok(()),
            Some(_) => Err("This phone cannot run that model."),
            None => Err("There is no such model."),
        }
    }

    /// Load another model. Returns when it is there, or was refused.
    pub fn web_model(&mut self, id: &str) {
        if self.web_may_load(id).is_err() {
            return;
        }
        let entries = self.models_listing.as_ref().map(|l| &l.entries);
        if let Some(at) = entries.and_then(|e| e.iter().position(|e| e.model_id == id)) {
            self.model_selected = at;
            self.confirm_model_select();
        }
    }
}

/// Samples as a WAV file: 16 bits, mono. `None`: no memory.
fn wav(samples: &[i16]) -> Option<Vec<u8>> {
    let len = samples.len() * 2;
    let mut out = Vec::new();
    out.try_reserve_exact(44 + len).ok()?;
    let rate = RATE as u32;
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + len as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(2 * rate).to_le_bytes());
    out.extend_from_slice(b"\x02\0\x10\0data");
    out.extend_from_slice(&(len as u32).to_le_bytes());
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    Some(out)
}
