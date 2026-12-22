//! Framed, checksummed result export format shared by the kernel serial
//! `ResultSink` and the host-side extraction tool
//! (`tools/qemu-extract-results.py`).
//!
//! Framing (ASCII, `\n` line endings; serial terminals may translate to
//! `\r\n`, which the extractor tolerates):
//!
//! ```text
//! BMLLM-RESULT-BEGIN name=<name> len=<bytes> crc32=0x<8 hex digits>
//! <standard base64 payload, wrapped at 76 columns>
//! BMLLM-RESULT-END name=<name> crc32=0x<8 hex digits>
//! ```
//!
//! The CRC-32 is IEEE 802.3 (same polynomial/initialisation as zlib.crc32)
//! over the raw, unencoded file bytes. The kernel can only know the frame was
//! written to the UART; the host verifies length and CRC before accepting
//! the extracted file.

use alloc::string::String;
use core::fmt::Write;

/// Maximum accepted result file name length.
pub const MAX_NAME_LEN: usize = 64;
/// Base64 payload line width (characters).
pub const BASE64_LINE_WIDTH: usize = 76;

/// Framing errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    /// Name is empty, too long, contains path separators or unsafe chars.
    InvalidName,
}

/// Returns true when `name` is a simple safe result file name (no path
/// separators, no parent-directory segments, ASCII alphanumeric plus
/// `.`, `_`, `-`).
pub fn valid_name(name: &str) -> bool {
    if name.is_empty() || name.len() > MAX_NAME_LEN || name.starts_with('.') {
        return false;
    }
    if name.contains("..") {
        return false;
    }
    name.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// CRC-32/ISO-HDLC (IEEE 802.3, `zlib.crc32`) of `data`.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn push_b64(out: &mut String, col: &mut usize, value: u8) {
    if value < 64 {
        out.push(BASE64_ALPHABET[usize::from(value)] as char);
    } else {
        out.push('=');
    }
    *col += 1;
    if *col == BASE64_LINE_WIDTH {
        out.push('\n');
        *col = 0;
    }
}

/// Standard base64 (RFC 4648 §4, with `=` padding), wrapped at
/// [`BASE64_LINE_WIDTH`] columns, always terminated by a newline when
/// non-empty.
pub fn encode_base64_wrapped(data: &[u8], out: &mut String) {
    let mut col = 0usize;
    let mut i = 0usize;
    while i < data.len() {
        let b0 = data[i];
        let b1 = data.get(i + 1).copied();
        let b2 = data.get(i + 2).copied();
        push_b64(out, &mut col, b0 >> 2);
        push_b64(out, &mut col, ((b0 & 0x03) << 4) | (b1.unwrap_or(0) >> 4));
        let c2 = match b1 {
            Some(b1) => ((b1 & 0x0f) << 2) | (b2.unwrap_or(0) >> 6),
            None => 64,
        };
        push_b64(out, &mut col, c2);
        let c3 = match b2 {
            Some(b2) => b2 & 0x3f,
            None => 64,
        };
        push_b64(out, &mut col, c3);
        i += 3;
    }
    if col != 0 {
        out.push('\n');
    }
}

/// Encodes `data` as a complete framed result string.
pub fn encode(name: &str, data: &[u8]) -> Result<String, FrameError> {
    if !valid_name(name) {
        return Err(FrameError::InvalidName);
    }
    let crc = crc32(data);
    let mut out = String::with_capacity(data.len().saturating_mul(4) / 3 + 160);
    let _ = writeln!(
        out,
        "BMLLM-RESULT-BEGIN name={} len={} crc32=0x{:08x}",
        name,
        data.len(),
        crc
    );
    encode_base64_wrapped(data, &mut out);
    let _ = writeln!(out, "BMLLM-RESULT-END name={} crc32=0x{:08x}", name, crc);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use alloc::vec::Vec;

    #[test]
    fn crc32_matches_standard_check_vector() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"hello"), 0x3610_a686);
    }

    #[test]
    fn base64_matches_known_vectors() {
        let mut s = String::new();
        encode_base64_wrapped(b"", &mut s);
        assert!(s.is_empty());
        s.clear();
        encode_base64_wrapped(b"f", &mut s);
        assert_eq!(s, "Zg==\n");
        s.clear();
        encode_base64_wrapped(b"fo", &mut s);
        assert_eq!(s, "Zm8=\n");
        s.clear();
        encode_base64_wrapped(b"foo", &mut s);
        assert_eq!(s, "Zm9v\n");
        s.clear();
        encode_base64_wrapped(b"hello", &mut s);
        assert_eq!(s, "aGVsbG8=\n");
    }

    #[test]
    fn encode_frame_has_header_payload_end_and_wrapping() {
        let data: Vec<u8> = (0..100u8).collect();
        let frame = encode("benchmark.json", &data).unwrap();
        let lines: Vec<&str> = frame.lines().collect();
        assert_eq!(
            lines[0],
            format!(
                "BMLLM-RESULT-BEGIN name=benchmark.json len=100 crc32=0x{:08x}",
                crc32(&data)
            )
        );
        assert_eq!(
            *lines.last().unwrap(),
            format!(
                "BMLLM-RESULT-END name=benchmark.json crc32=0x{:08x}",
                crc32(&data)
            )
        );
        assert!(lines[1..lines.len() - 1].len() >= 2);
        for line in &lines[1..lines.len() - 1] {
            assert!(line.len() <= BASE64_LINE_WIDTH);
            assert!(!line.is_empty());
        }
    }

    #[test]
    fn empty_payload_has_no_payload_lines() {
        let frame = encode("empty.bin", b"").unwrap();
        let lines: Vec<&str> = frame.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("len=0 crc32=0x00000000"));
    }

    #[test]
    fn invalid_names_are_rejected() {
        let too_long = "a".repeat(MAX_NAME_LEN + 1);
        for bad in [
            "",
            "../x",
            "a/b",
            "a\\b",
            ".hidden",
            "has space",
            too_long.as_str(),
        ] {
            assert_eq!(encode(bad, b"x"), Err(FrameError::InvalidName), "{bad}");
        }
        assert!(valid_name("benchmark.json"));
        assert!(valid_name("qemu-virt-1_2.json"));
    }
}
