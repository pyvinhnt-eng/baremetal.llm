//! Streaming UTF-8 decoder for the render boundary.
//!
//! No allocation and no panics: malformed bytes and truncated sequences emit
//! U+FFFD (the renderer draws its replacement glyph). Independent of the
//! tokenizer's `Utf8Stream`.

use alloc::string::String;

/// Incremental UTF-8 decoder with bounded (4-byte) pending state.
#[derive(Clone, Copy, Debug, Default)]
pub struct Utf8Decoder {
    buf: [u8; 4],
    len: u8,
}

impl Utf8Decoder {
    pub const fn new() -> Self {
        Self {
            buf: [0; 4],
            len: 0,
        }
    }

    pub fn reset(&mut self) {
        self.len = 0;
    }

    pub fn pending_len(&self) -> usize {
        self.len as usize
    }

    /// Number of bytes in a sequence starting with `b`, or 0 if invalid.
    const fn lead_len(b: u8) -> u8 {
        if b < 0x80 {
            1
        } else if b >= 0xC2 && b <= 0xDF {
            2
        } else if b >= 0xE0 && b <= 0xEF {
            3
        } else if b >= 0xF0 && b <= 0xF4 {
            4
        } else {
            0
        }
    }

    fn start(&mut self, b: u8, emit: &mut dyn FnMut(char)) {
        let n = Self::lead_len(b);
        match n {
            0 => emit('\u{FFFD}'),
            1 => emit(b as char),
            _ => {
                self.buf[0] = b;
                self.len = 1;
            }
        }
    }

    /// Feeds one byte, emitting a decoded scalar or U+FFFD when a sequence
    /// completes (or is found malformed).
    pub fn push_byte(&mut self, b: u8, emit: &mut dyn FnMut(char)) {
        if self.len == 0 {
            self.start(b, emit);
            return;
        }
        let first = self.buf[0];
        let expected = Self::lead_len(first);
        if !(0x80..=0xBF).contains(&b) {
            // Truncated/invalid sequence: replace the pending prefix, then
            // reinterpret this byte as a fresh lead.
            self.len = 0;
            emit('\u{FFFD}');
            self.start(b, emit);
            return;
        }
        if self.len == 1 {
            let ok = match first {
                0xE0 => (0xA0..=0xBF).contains(&b),
                0xED => (0x80..=0x9F).contains(&b),
                0xF0 => (0x90..=0xBF).contains(&b),
                0xF4 => (0x80..=0x8F).contains(&b),
                _ => true,
            };
            if !ok {
                self.len = 0;
                emit('\u{FFFD}');
                // Re-process the offending byte on its own (it is a
                // continuation byte, so it emits one more replacement).
                self.start(b, emit);
                return;
            }
        }
        self.buf[self.len as usize] = b;
        self.len += 1;
        if self.len == expected {
            let cp = match expected {
                2 => ((self.buf[0] & 0x1F) as u32) << 6 | (self.buf[1] & 0x3F) as u32,
                3 => {
                    ((self.buf[0] & 0x0F) as u32) << 12
                        | ((self.buf[1] & 0x3F) as u32) << 6
                        | (self.buf[2] & 0x3F) as u32
                }
                4 => {
                    ((self.buf[0] & 0x07) as u32) << 18
                        | ((self.buf[1] & 0x3F) as u32) << 12
                        | ((self.buf[2] & 0x3F) as u32) << 6
                        | (self.buf[3] & 0x3F) as u32
                }
                _ => 0,
            };
            self.len = 0;
            match char::from_u32(cp) {
                Some(ch) => emit(ch),
                None => emit('\u{FFFD}'),
            }
        }
    }

    /// Decodes a chunk of bytes, leaving an incomplete trailing sequence
    /// buffered for the next chunk.
    pub fn decode(&mut self, bytes: &[u8], emit: &mut dyn FnMut(char)) {
        for &b in bytes {
            self.push_byte(b, emit);
        }
    }

    /// Finishes the stream: any buffered incomplete sequence becomes one
    /// U+FFFD replacement.
    pub fn finish(&mut self, emit: &mut dyn FnMut(char)) {
        if self.len != 0 {
            self.len = 0;
            emit('\u{FFFD}');
        }
    }
}

/// Convenience one-shot lossy decode used by tests and text helpers.
pub fn decode_lossy(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut dec = Utf8Decoder::new();
    dec.decode(bytes, &mut |ch| out.push(ch));
    dec.finish(&mut |ch| out.push(ch));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;

    fn push(dec: &mut Utf8Decoder, bytes: &[u8]) -> String {
        let mut got = String::new();
        dec.decode(bytes, &mut |ch| got.push(ch));
        got
    }

    #[test]
    fn decodes_ascii_and_multibyte_across_chunks() {
        let mut d = Utf8Decoder::new();
        assert_eq!(push(&mut d, b"hello"), "hello");
        assert_eq!(push(&mut d, &[0xC3]), "");
        assert_eq!(push(&mut d, &[0xA9]), "é");
        assert_eq!(push(&mut d, "─│┌".as_bytes()), "─│┌");
        assert_eq!(push(&mut d, &[0xF0, 0x9F, 0x99, 0x82]), "🙂");
        assert_eq!(d.pending_len(), 0);
    }

    #[test]
    fn malformed_and_truncated_sequences_become_replacement_chars() {
        let mut d = Utf8Decoder::new();
        assert_eq!(push(&mut d, b"ok\xFF!"), "ok\u{FFFD}!");
        assert_eq!(push(&mut d, &[0xC3, b'(']), "\u{FFFD}(");
        assert_eq!(push(&mut d, &[0xE2, 0x28, 0xA1]), "\u{FFFD}(\u{FFFD}");
        assert_eq!(push(&mut d, &[0xC0, 0xAF]), "\u{FFFD}\u{FFFD}");
        assert_eq!(
            push(&mut d, &[0xED, 0xA0, 0x80]),
            "\u{FFFD}\u{FFFD}\u{FFFD}"
        );
        assert_eq!(
            push(&mut d, &[0xF4, 0x90, 0x80, 0x80]),
            "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}"
        );
        // Incomplete tail produces one replacement on finish.
        assert_eq!(push(&mut d, &[0xE2, 0x96]), "");
        let mut tail = String::new();
        d.finish(&mut |ch| tail.push(ch));
        assert_eq!(tail, "\u{FFFD}");
        // Finish on an empty decoder emits nothing.
        d.finish(&mut |ch| tail.push(ch));
        assert_eq!(tail, "\u{FFFD}");
    }

    #[test]
    fn fuzz_like_random_bytes_never_panic() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..200 {
            let mut bytes = [0u8; 32];
            for b in &mut bytes {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                *b = (x >> 24) as u8;
            }
            let out = decode_lossy(&bytes);
            // Output is valid UTF-8 by construction; chunks and whole-buffer
            // decoding must agree and finish must empty the pending state.
            assert!(out.is_char_boundary(out.len()));
            let mut d = Utf8Decoder::new();
            let mut split = String::new();
            d.decode(&bytes[..13], &mut |c| split.push(c));
            d.decode(&bytes[13..], &mut |c| split.push(c));
            d.finish(&mut |c| split.push(c));
            assert_eq!(out, split);
            assert_eq!(d.pending_len(), 0);
        }
    }

    #[test]
    fn lossy_decode_matches_rust_for_representative_cases() {
        for sample in [
            &b"plain ascii"[..],
            "café — naïve • 中文".as_bytes(),
            &[0xE2, 0x96, 0x81, 0xFF, 0x41],
            &[0xE2, 0x28, 0xA1],
        ] {
            assert_eq!(decode_lossy(sample), String::from_utf8_lossy(sample));
        }
    }
}
