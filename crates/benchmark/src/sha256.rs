//! Dependency-free SHA-256 (FIPS 180-4) for `no_std` builds.
//!
//! Used for model files (streaming) and prompt token lists (little-endian
//! `u32` ids). Same implementation on every platform.

use alloc::string::String;
use core::fmt::Write;

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

fn compress(state: &mut [u32; 8], block: &[u8]) {
    let mut w = [0u32; 64];
    for (i, chunk) in block.chunks_exact(4).enumerate() {
        w[i] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    for i in 16..64 {
        w[i] = small_sigma1(w[i - 2])
            .wrapping_add(w[i - 7])
            .wrapping_add(small_sigma0(w[i - 15]))
            .wrapping_add(w[i - 16]);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..64 {
        let t1 = h
            .wrapping_add(big_sigma1(e))
            .wrapping_add(ch(e, f, g))
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let t2 = big_sigma0(a).wrapping_add(maj(a, b, c));
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

/// FEAT_SHA256, which every 64-bit core of the supported phones has.
#[cfg(target_arch = "aarch64")]
mod instructions {
    use super::K;
    use core::arch::aarch64::*;

    /// Known at build time, or read from the CPU where the kernel can.
    pub fn available() -> bool {
        #[cfg(all(target_os = "none", not(target_feature = "sha2")))]
        {
            use core::sync::atomic::{AtomicU8, Ordering};
            /// 0: not read yet, 1: no, 2: yes.
            static KNOWN: AtomicU8 = AtomicU8::new(0);
            let mut known = KNOWN.load(Ordering::Relaxed);
            if known == 0 {
                let isar0: u64;
                // SAFETY: reads an ID register, which EL1 may do.
                unsafe {
                    core::arch::asm!("mrs {}, id_aa64isar0_el1", out(reg) isar0,
                        options(nomem, nostack, preserves_flags));
                }
                known = 1 + u8::from((isar0 >> 12) & 0xf != 0);
                KNOWN.store(known, Ordering::Relaxed);
            }
            known == 2
        }
        #[cfg(not(all(target_os = "none", not(target_feature = "sha2"))))]
        {
            cfg!(target_feature = "sha2")
        }
    }

    /// Absorb the whole 64-byte blocks of `data`.
    ///
    /// # Safety
    /// The CPU must have FEAT_SHA256.
    #[target_feature(enable = "neon,sha2")]
    pub unsafe fn compress(state: &mut [u32; 8], data: &[u8]) {
        // SAFETY: every load and store is of 16 bytes inside `state` (32
        // bytes), `K` (256) or a 64-byte block; none needs alignment.
        unsafe {
            let mut abcd = vld1q_u32(state.as_ptr());
            let mut efgh = vld1q_u32(state.as_ptr().add(4));
            for block in data.chunks_exact(64) {
                let (abcd0, efgh0) = (abcd, efgh);
                let mut w = [vdupq_n_u32(0); 4];
                for (i, w) in w.iter_mut().enumerate() {
                    *w = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(block.as_ptr().add(16 * i))));
                }
                for i in 0..16 {
                    if i >= 4 {
                        // `w[i % 4]` holds the words 16 before the new ones.
                        let next = vsha256su0q_u32(w[i % 4], w[(i + 1) % 4]);
                        w[i % 4] = vsha256su1q_u32(next, w[(i + 2) % 4], w[(i + 3) % 4]);
                    }
                    let wk = vaddq_u32(w[i % 4], vld1q_u32(K.as_ptr().add(4 * i)));
                    let before = abcd;
                    abcd = vsha256hq_u32(abcd, efgh, wk);
                    efgh = vsha256h2q_u32(efgh, before, wk);
                }
                abcd = vaddq_u32(abcd, abcd0);
                efgh = vaddq_u32(efgh, efgh0);
            }
            vst1q_u32(state.as_mut_ptr(), abcd);
            vst1q_u32(state.as_mut_ptr().add(4), efgh);
        }
    }
}

/// Streaming SHA-256 hasher.
#[derive(Clone)]
pub struct Sha256 {
    state: [u32; 8],
    block: [u8; 64],
    block_len: usize,
    total_bytes: u64,
}

impl core::fmt::Debug for Sha256 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Sha256")
            .field("total_bytes", &self.total_bytes)
            .finish()
    }
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn ch(x: u32, y: u32, z: u32) -> u32 {
    (x & y) ^ (!x & z)
}
#[inline]
fn maj(x: u32, y: u32, z: u32) -> u32 {
    (x & y) ^ (x & z) ^ (y & z)
}
#[inline]
fn big_sigma0(x: u32) -> u32 {
    x.rotate_right(2) ^ x.rotate_right(13) ^ x.rotate_right(22)
}
#[inline]
fn big_sigma1(x: u32) -> u32 {
    x.rotate_right(6) ^ x.rotate_right(11) ^ x.rotate_right(25)
}
#[inline]
fn small_sigma0(x: u32) -> u32 {
    x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3)
}
#[inline]
fn small_sigma1(x: u32) -> u32 {
    x.rotate_right(17) ^ x.rotate_right(19) ^ (x >> 10)
}

impl Sha256 {
    pub const fn new() -> Self {
        Self {
            state: H0,
            block: [0u8; 64],
            block_len: 0,
            total_bytes: 0,
        }
    }

    /// Absorbs whole blocks.
    fn blocks(&mut self, data: &[u8]) {
        #[cfg(target_arch = "aarch64")]
        if instructions::available() {
            // SAFETY: the CPU has FEAT_SHA256.
            unsafe { instructions::compress(&mut self.state, data) };
            return;
        }
        for block in data.chunks_exact(64) {
            compress(&mut self.state, block);
        }
    }

    /// Absorbs `data`.
    pub fn update(&mut self, mut data: &[u8]) {
        self.total_bytes = self.total_bytes.wrapping_add(data.len() as u64);
        if self.block_len > 0 {
            let take = core::cmp::min(64 - self.block_len, data.len());
            self.block[self.block_len..self.block_len + take].copy_from_slice(&data[..take]);
            self.block_len += take;
            data = &data[take..];
            if self.block_len == 64 {
                let block = self.block;
                self.blocks(&block);
                self.block_len = 0;
            }
        }
        let (whole, data) = data.split_at(data.len() / 64 * 64);
        self.blocks(whole);
        if !data.is_empty() {
            self.block[..data.len()].copy_from_slice(data);
            self.block_len = data.len();
        }
    }

    /// Finishes the hash and returns the 32-byte digest.
    pub fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_bytes.wrapping_mul(8);
        self.block[self.block_len] = 0x80;
        self.block_len += 1;
        if self.block_len > 56 {
            for b in &mut self.block[self.block_len..64] {
                *b = 0;
            }
            let block = self.block;
            self.blocks(&block);
            self.block_len = 0;
        }
        for b in &mut self.block[self.block_len..56] {
            *b = 0;
        }
        self.block[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.block;
        self.blocks(&block);
        let mut out = [0u8; 32];
        for (chunk, word) in out.chunks_exact_mut(4).zip(self.state) {
            chunk.copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}

/// One-shot SHA-256.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize()
}

/// Lowercase hexadecimal encoding of a 32-byte digest.
pub fn hex(bytes: &[u8; 32]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(64);
    for &b in bytes {
        s.push(DIGITS[(b >> 4) as usize] as char);
        s.push(DIGITS[(b & 0x0f) as usize] as char);
    }
    s
}

/// Formats a digest as a display string (helper for diagnostics).
pub fn digest_string(bytes: &[u8; 32]) -> String {
    let mut s = String::new();
    let _ = write!(s, "{}", hex(bytes));
    s
}

/// SHA-256 of a token list encoded as little-endian `u32` values.
pub fn prompt_digest(tokens: &[u32]) -> [u8; 32] {
    let mut h = Sha256::new();
    for &t in tokens {
        h.update(&t.to_le_bytes());
    }
    h.finalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(data: &[u8], want: &str) {
        assert_eq!(hex(&sha256(data)), want);
    }

    #[test]
    fn fips_180_4_vectors() {
        // Empty message.
        check(
            b"",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        );
        // "abc"
        check(
            b"abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        );
        // Two-block message.
        check(
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        );
        // One million 'a'.
        let mut h = Sha256::new();
        for _ in 0..1000 {
            h.update(&[b'a'; 1000]);
        }
        assert_eq!(
            hex(&h.finalize()),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    #[cfg(target_arch = "aarch64")]
    fn instructions_match_the_plain_rounds() {
        if !instructions::available() {
            return;
        }
        let data: alloc::vec::Vec<u8> = (0..64 * 9u32).map(|i| (i * 167 + 13) as u8).collect();
        let (mut fast, mut plain) = (H0, H0);
        // SAFETY: checked above.
        unsafe { instructions::compress(&mut fast, &data) };
        for block in data.chunks_exact(64) {
            compress(&mut plain, block);
        }
        assert_eq!(fast, plain);
    }

    #[test]
    fn streaming_matches_one_shot() {
        let data: alloc::vec::Vec<u8> = (0..300u32).map(|i| (i * 17) as u8).collect();
        let one = sha256(&data);
        for chunk in [1usize, 5, 64, 65] {
            let mut h = Sha256::new();
            for part in data.chunks(chunk) {
                h.update(part);
            }
            assert_eq!(h.finalize(), one);
        }
    }

    #[test]
    fn prompt_digest_is_le_u32() {
        let tokens = [1u32, 2, 0x01020304];
        let mut bytes = alloc::vec::Vec::new();
        for t in tokens {
            bytes.extend_from_slice(&t.to_le_bytes());
        }
        assert_eq!(prompt_digest(&tokens), sha256(&bytes));
        assert_eq!(hex(&prompt_digest(&tokens)).len(), 64);
    }
}
