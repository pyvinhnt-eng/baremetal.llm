//! `bmllm.ufs=dump-boot_a|dump-boot_b` (owner-requested, read-only): serves
//! the stock Android boot image of one slot to the host over USB serial, so
//! the owner can patch it with Magisk on the phone. Nothing is written.
//!
//! Only `boot_a` / `boot_b` (UFS LUN 4) can be named. The image length comes
//! from the Android boot image header (v3/v4: 4096-byte header page, then
//! kernel, ramdisk and the v4 signature, each padded to 4096), bounded by the
//! partition size. Protocol, one line each way (`tools/alioth-dump.py`):
//!
//! * kernel: `BMLLM: dump ready name=<p> len=<bytes>`
//! * host: `R <offset>` -> kernel: `B <offset> <len> <crc32> <base64>`
//!   (`offset` 4096-aligned, at most [`CHUNK`] bytes; CRC-32 as in GPT)
//! * host: `Q` -> kernel continues booting. 120 s without a request also ends
//!   the session.

use crate::ufs_gpt::{attach, read_capacity, Lun};
use block_device::BlockDevice;
use gpt::Gpt;

const CHUNK: usize = 48 * 1024;
const IDLE_NS: u64 = 120_000_000_000;
const LUN_BOOT: u8 = 4;

#[repr(C, align(4096))]
struct Buf([u8; CHUNK]);
static mut DATA: Buf = Buf([0; CHUNK]);
static mut B64: [u8; CHUNK / 3 * 4 + 8] = [0; CHUNK / 3 * 4 + 8];

/// The partition named by `bmllm.ufs=dump-<name>`, if it is allowed.
pub fn requested(bootargs: Option<&str>) -> Option<&'static str> {
    let arg = bootargs?
        .split_whitespace()
        .find_map(|t| t.strip_prefix("bmllm.ufs=dump-"))?;
    ["boot_a", "boot_b"].into_iter().find(|&n| n == arg)
}

fn out(s: &str) {
    crate::usb::write_str(s);
}

fn now_ns() -> u64 {
    (crate::timer::counter_value() as u128 * 625 / 12) as u64
}

fn base64(src: &[u8], dst: &mut [u8]) -> usize {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = 0;
    for c in src.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        dst[o] = T[(n >> 18) as usize & 63];
        dst[o + 1] = T[(n >> 12) as usize & 63];
        dst[o + 2] = if c.len() > 1 {
            T[(n >> 6) as usize & 63]
        } else {
            b'='
        };
        dst[o + 3] = if c.len() > 2 {
            T[n as usize & 63]
        } else {
            b'='
        };
        o += 4;
    }
    o
}

fn align4k(n: u64) -> u64 {
    (n + 4095) & !4095
}

/// Bytes to request for `remaining` unread bytes with logical block size
/// `bs`: at most [`CHUNK`] and aligned down to whole blocks. A block size that
/// does not fit in the transfer buffer is an error, never a zero-length read.
fn chunk_len(remaining: u64, bs: usize) -> Result<usize, &'static str> {
    if bs == 0 {
        return Err("unsupported block size");
    }
    let max_chunk = (CHUNK / bs) * bs;
    if max_chunk == 0 {
        return Err("unsupported block size");
    }
    let want = remaining.min(max_chunk as u64) as usize;
    if want == 0 {
        return Err("empty read");
    }
    Ok(want)
}

/// Image length from a boot image header page, or why not.
fn image_len(h: &[u8]) -> Result<u64, &'static str> {
    if h.len() < 0x30 {
        return Err("header page too short");
    }
    if &h[..8] != b"ANDROID!" {
        return Err("no ANDROID! magic");
    }
    let rd = |o: usize| u64::from(u32::from_le_bytes([h[o], h[o + 1], h[o + 2], h[o + 3]]));
    let version = rd(0x28);
    if !(3..=4).contains(&version) {
        return Err("header version is not 3 or 4");
    }
    if version == 4 && h.len() < 1584 {
        return Err("v4 boot header truncated");
    }
    let (kernel, ramdisk) = (rd(8), rd(12));
    let sig = if version == 4 { rd(1580) } else { 0 };
    Ok(4096 + align4k(kernel) + align4k(ramdisk) + align4k(sig))
}

fn read_line(buf: &mut [u8], deadline: u64) -> Option<usize> {
    let mut n = 0;
    loop {
        if now_ns() > deadline {
            return None;
        }
        match crate::usb::read_byte() {
            Some(b'\n') | Some(b'\r') if n > 0 => return Some(n),
            Some(b'\n') | Some(b'\r') => {}
            Some(b) if n < buf.len() => {
                buf[n] = b;
                n += 1;
            }
            Some(_) => n = 0,
            None => {
                if now_ns() > deadline {
                    return None;
                }
                core::hint::spin_loop();
            }
        }
    }
}

fn parse_u64(s: &[u8]) -> Option<u64> {
    core::str::from_utf8(s).ok()?.trim().parse().ok()
}

/// Serves `name` until the host quits or goes idle.
pub fn run(name: &str) {
    let msg = |args: core::fmt::Arguments<'_>| crate::uart::print(args);
    let Some((mut ufs, bounce)) = attach() else {
        return;
    };
    let cap = match read_capacity(&mut ufs, LUN_BOOT, &mut bounce[..64]) {
        Ok(c) => c,
        Err(e) => {
            msg(format_args!("BMLLM: dump: lun 4 capacity {:?}\n", e));
            return;
        }
    };
    let mut dev = Lun::new(&mut ufs, LUN_BOOT, cap, bounce);
    let gpt = match Gpt::open_checked(&mut dev) {
        Ok(g) => g,
        Err(err @ gpt::GptError::OverlappingEntries | err @ gpt::GptError::BadEntry) => {
            msg(format_args!("BMLLM: dump: invalid GPT entries {:?}\n", err));
            return;
        }
        Err(e) => {
            msg(format_args!("BMLLM: dump: lun 4 gpt {:?}\n", e));
            return;
        }
    };
    let entry = match gpt.find_by_name(&mut dev, name) {
        Ok(Some((_, e))) => e,
        other => {
            msg(format_args!(
                "BMLLM: dump: {} not found ({:?})\n",
                name,
                other.err()
            ));
            return;
        }
    };
    let bs = u64::from(cap.block_size);
    let part_bytes = entry.block_count() * bs;
    // SAFETY: single-threaded boot; these statics are used only here.
    let (data, b64) = unsafe {
        (
            &mut (*core::ptr::addr_of_mut!(DATA)).0,
            &mut *core::ptr::addr_of_mut!(B64),
        )
    };
    const HEADER_PAGE: usize = 4096;
    if part_bytes < HEADER_PAGE as u64 || !HEADER_PAGE.is_multiple_of(bs as usize) {
        msg(format_args!(
            "BMLLM: dump: partition too small for header page\n"
        ));
        return;
    }
    if dev
        .read_blocks(entry.first_lba, &mut data[..HEADER_PAGE])
        .is_err()
    {
        msg(format_args!("BMLLM: dump: header read failed\n"));
        return;
    }
    let len = match image_len(&data[..HEADER_PAGE]) {
        Ok(n) if n <= part_bytes => n,
        Ok(n) => {
            msg(format_args!(
                "BMLLM: dump: image {} > partition {}\n",
                n, part_bytes
            ));
            return;
        }
        Err(why) => {
            msg(format_args!("BMLLM: dump: {} ({})\n", name, why));
            return;
        }
    };
    msg(format_args!(
        "BMLLM: dump ready name={} len={}\n",
        name, len
    ));
    let mut line = [0u8; 64];
    let mut text = [0u8; 96];
    loop {
        let Some(n) = read_line(&mut line, now_ns() + IDLE_NS) else {
            msg(format_args!("BMLLM: dump: idle, continuing boot\n"));
            return;
        };
        let l = &line[..n];
        if l == b"Q" {
            msg(format_args!("BMLLM: dump: done, continuing boot\n"));
            return;
        }
        let Some(off) = l.strip_prefix(b"R ").and_then(parse_u64) else {
            continue;
        };
        if off % 4096 != 0 || off >= len {
            out("E bad offset\n");
            continue;
        }
        let want = match chunk_len(len - off, bs as usize) {
            Ok(want) => want,
            Err(why) => {
                let mut w = Writer(&mut text, 0);
                let _ = core::fmt::write(&mut w, format_args!("E {}\n", why));
                let k = w.1;
                out(core::str::from_utf8(&text[..k]).unwrap_or("E unsupported block size\n"));
                continue;
            }
        };
        let blocks = (want as u64).div_ceil(bs);
        let buf = &mut data[..(blocks * bs) as usize];
        if let Err(e) = dev.read_blocks(entry.first_lba + off / bs, buf) {
            let mut w = Writer(&mut text, 0);
            let _ = core::fmt::write(&mut w, format_args!("E read {:?}\n", e));
            let k = w.1;
            out(core::str::from_utf8(&text[..k]).unwrap_or("E read\n"));
            continue;
        }
        let crc = gpt::crc32(&buf[..want]);
        let k = base64(&buf[..want], b64);
        let mut w = Writer(&mut text, 0);
        let _ = core::fmt::write(&mut w, format_args!("B {} {} {:08x} ", off, want, crc));
        let h = w.1;
        out(core::str::from_utf8(&text[..h]).unwrap_or(""));
        out(core::str::from_utf8(&b64[..k]).unwrap_or(""));
        out("\n");
    }
}

/// Minimal `fmt::Write` into a byte slice (no allocation).
struct Writer<'a>(&'a mut [u8], usize);

impl core::fmt::Write for Writer<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let b = s.as_bytes();
        let end = self.1 + b.len();
        if end > self.0.len() {
            return Err(core::fmt::Error);
        }
        self.0[self.1..end].copy_from_slice(b);
        self.1 = end;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(version: u32, kernel: u32, ramdisk: u32, sig: u32) -> [u8; 4096] {
        let mut h = [0u8; 4096];
        h[..8].copy_from_slice(b"ANDROID!");
        h[8..12].copy_from_slice(&kernel.to_le_bytes());
        h[12..16].copy_from_slice(&ramdisk.to_le_bytes());
        h[0x28..0x2c].copy_from_slice(&version.to_le_bytes());
        h[1580..1584].copy_from_slice(&sig.to_le_bytes());
        h
    }

    #[test]
    fn chunk_sizing_rejects_oversized_block_size() {
        assert_eq!(chunk_len(100, 4096), Ok(100));
        assert_eq!(chunk_len(100_000, 4096), Ok(CHUNK));
        assert_eq!(chunk_len(100_000, 512), Ok(CHUNK));
        assert_eq!(chunk_len(10, 0), Err("unsupported block size"));
        // A LUN block size larger than CHUNK must fail, never size a
        // zero-length successful read.
        assert_eq!(chunk_len(4096, CHUNK + 1), Err("unsupported block size"));
        assert_eq!(chunk_len(4096, 65536), Err("unsupported block size"));
        assert_eq!(chunk_len(0, 4096), Err("empty read"));
    }

    #[test]
    fn boot_header_lengths_are_bounded() {
        assert!(image_len(&[0u8; 0]).is_err());
        assert!(image_len(&[0u8; 44]).is_err());
        let mut bad = header(3, 10, 20, 0);
        bad[0] ^= 1;
        assert!(image_len(&bad).is_err());
        assert!(image_len(&header(2, 0, 0, 0)).is_err());
        assert_eq!(image_len(&header(3, 4096, 512, 0)), Ok(4096 + 4096 + 4096));
        // v4 needs the full 1584-byte header for the signature size field.
        let v4 = header(4, 0, 0, 4096);
        assert_eq!(image_len(&v4), Ok(8192));
        assert_eq!(image_len(&v4[..1583]), Err("v4 boot header truncated"));
        assert_eq!(image_len(&v4[..512]).map_err(|_| "short"), Err("short"));
    }
}
