//! Buffer layouts of the Adreno quantized matrix kernels
//! (`tools/adreno-compiler/gen_kernels.py`), and the repackers that fill them.
//!
//! The kernels load 32-bit words only, and GGUF blocks of 18, 34 and 54 bytes
//! are not word aligned. Every weight byte is kept; only the `f16` scale
//! becomes an `f32` in its own array, converted here exactly as the scalar
//! backend converts it.
//!
//! All blocks are indexed `row * blocks_per_row + block`.
//!
//! | Buffer | Words per block | Content |
//! |---|---|---|
//! | `Q4_0` scale | 1 | `f32` bits |
//! | `Q4_0` data | 4 | the 16 `qs` bytes, unchanged |
//! | `Q8_0` scale | 1 | `f32` bits |
//! | `Q8_0` data | 8 | the 32 `qs` bytes, each XOR `0x80` (value + 128) |
//! | `TQ1_0` scale | 1 | `f32` bits |
//! | `TQ1_0` data | 13 | `qs[48]` then `qh[4]`, unchanged |
//! | `Q8_0` activation meta | 2 | `f32` scale bits, `i32` sum of the 32 values |
//! | `Q8_0` activation data | 8 | the 32 `qs` bytes, unchanged |
//! | `Q8_K` activation | 73 | the block as it is: `f32 d`, `qs[256]`, `bsums[16]` |
//! | 2-bit ternary data | 16 | trit + 1 (0..2) of the 256 weights, see [`t2`] |
//!
//! | `Q3_K` scale | 1 | `f32` bits |
//! | `Q3_K` data | 27 | 16 words of 2-bit values, 8 of high bits, the 12 scale bytes, see [`q3_k`] |
//!
//! **Row-interleaved layouts** ([`interleave_rows`]) hold `R` rows side by
//! side, so that one invocation that computes `R` rows loads `R` neighbouring
//! `vec4`s. The rows are padded with zero blocks to a multiple of `R`.
//!
//! Activations of several tokens follow one another, indexed
//! `token * blocks + block`.
//!
//! Memory per 32 or 256 weights, repacked against the file: `Q4_0` 20 bytes
//! for 18 (+11.1%), `Q8_0` 36 for 34 (+5.9%), `TQ1_0` 56 for 54 (+3.7%). A
//! kernel that keeps the file copy as well holds the weights twice.
//!
//! **No integer intermediate can overflow.** Integer sums are per block; rows
//! are accumulated in `f32`. For `Q8_0`, with activations `x` in `-128..=127`
//! and stored weights `w + 128` in `0..=255`, the biased dot is at most
//! `32 * 128 * 255 = 1_044_480` in magnitude and `128 * sum(x)` at most
//! `524_288`. For `Q4_0` the unbiased dot is at most `32 * 128 * 15` and
//! `8 * sum(x)` at most `32_768`. For `TQ1_0` the biased dot is at most
//! `256 * 128 * 2 = 65_536` and `sum(x)` at most `32_768`. All are far below
//! `2^31`, and below `2^24`, so the conversion to `f32` is exact.

#![no_std]
#![forbid(unsafe_code)]

use compute::f16::f16_to_f32;
use compute::{Q3_K_BLOCK_BYTES, Q4_0_BLOCK_BYTES, Q8_0_BLOCK_BYTES, TQ1_0_BLOCK_BYTES};

/// Weight data words per block.
pub const Q4_0_DATA_WORDS: usize = 4;
pub const Q8_0_DATA_WORDS: usize = 8;
pub const TQ1_0_DATA_WORDS: usize = 13;
/// Data words per block of the 2-bit ternary layout.
pub const T2_DATA_WORDS: usize = 16;
/// Data words per block of the `Q3_K` layout ([`q3_k`]).
pub const Q3_K_DATA_WORDS: usize = 27;
/// `Q8_0` activation words per block.
pub const Q8_0_META_WORDS: usize = 2;
pub const Q8_0_X_WORDS: usize = 8;
/// Words of one `Q8_K` activation block.
pub const Q8_K_WORDS: usize = 73;
/// The kernels address a buffer with a 32-bit byte offset.
pub const MAX_BUFFER_WORDS: usize = (1 << 31) / 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepackError {
    /// The input is not a whole number of blocks.
    Input,
    /// An output does not have exactly the needed length.
    Output,
    /// A buffer would be too large for the kernels.
    TooLarge,
}

/// Block count of `input`, after checking both outputs.
fn blocks(
    input: &[u8],
    block_bytes: usize,
    first: (&[u32], usize),
    second: (&[u32], usize),
) -> Result<usize, RepackError> {
    if !input.len().is_multiple_of(block_bytes) {
        return Err(RepackError::Input);
    }
    let n = input.len() / block_bytes;
    for (out, per_block) in [first, second] {
        let need = n.checked_mul(per_block).ok_or(RepackError::TooLarge)?;
        if need > MAX_BUFFER_WORDS {
            return Err(RepackError::TooLarge);
        }
        if out.len() != need {
            return Err(RepackError::Output);
        }
    }
    Ok(n)
}

fn scale_bits(b: &[u8]) -> u32 {
    f16_to_f32(u16::from_le_bytes([b[0], b[1]])).to_bits()
}

fn pack_words(bytes: &[u8], out: &mut [u32], flip: u8) {
    for (w, c) in out.iter_mut().zip(bytes.chunks(4)) {
        let mut b = [0u8; 4];
        for (d, &s) in b.iter_mut().zip(c) {
            *d = s ^ flip;
        }
        *w = u32::from_le_bytes(b);
    }
}

/// Weight blocks whose scale is at `scale_at` and whose data is the rest.
fn weights(
    input: &[u8],
    block_bytes: usize,
    scale_at: usize,
    flip: u8,
    scale: &mut [u32],
    data: &mut [u32],
    data_words: usize,
) -> Result<(), RepackError> {
    blocks(input, block_bytes, (scale, 1), (data, data_words))?;
    for ((block, s), d) in input
        .chunks_exact(block_bytes)
        .zip(scale.iter_mut())
        .zip(data.chunks_exact_mut(data_words))
    {
        *s = scale_bits(&block[scale_at..scale_at + 2]);
        let qs = if scale_at == 0 {
            &block[2..]
        } else {
            &block[..scale_at]
        };
        pack_words(qs, d, flip);
    }
    Ok(())
}

/// GGUF `Q4_0` blocks to the scale and data buffers.
pub fn q4_0(input: &[u8], scale: &mut [u32], data: &mut [u32]) -> Result<(), RepackError> {
    let n = Q4_0_DATA_WORDS;
    weights(input, Q4_0_BLOCK_BYTES, 0, 0, scale, data, n)
}

/// GGUF `Q8_0` blocks to the scale and data buffers.
pub fn q8_0(input: &[u8], scale: &mut [u32], data: &mut [u32]) -> Result<(), RepackError> {
    let n = Q8_0_DATA_WORDS;
    weights(input, Q8_0_BLOCK_BYTES, 0, 0x80, scale, data, n)
}

/// GGUF `TQ1_0` blocks to the scale and data buffers.
pub fn tq1_0(input: &[u8], scale: &mut [u32], data: &mut [u32]) -> Result<(), RepackError> {
    let n = TQ1_0_DATA_WORDS;
    let at = TQ1_0_BLOCK_BYTES - 2;
    weights(input, TQ1_0_BLOCK_BYTES, at, 0, scale, data, n)
}

/// Bytes `p` and `p + 2` of `a` and of `b`: `a[p], b[p], a[p+2], b[p+2]`.
fn zip(a: u32, b: u32, p: usize) -> u32 {
    let m = 0x00FF_00FF;
    ((a >> (8 * p)) & m) | (((b >> (8 * p)) & m) << 8)
}

/// GGUF `Q3_K` blocks to the scale buffer and 27 words a block.
///
/// A quant is `u - 4` with `u` in `0..=7`: the two bits of `qs`, plus 4 where
/// the `hmask` bit is set. The kernel reads the 16 elements of scale group `g`
/// (elements `16 g..16 g + 15`) as four words, one for each `s = 2 h + p`,
/// whose bytes `0..4` are the elements `16 g + 4 h + p`, `+ 8`, `+ 2` and
/// `+ 10`: two pairs, each of one of the scalar reference's eight sum lanes
/// (element modulo 8).
///
/// * word `g` (`0..16`): byte `j` holds in its bit pair `s` the low two bits
///   of byte `j` of word `s`;
/// * word `16 + m` (`0..8`): byte `j` holds in bit `4 k + s` the high bit of
///   byte `j` of word `s` of group `2 m + k`;
/// * words `24..27`: the 12 packed scale bytes, as in the file.
pub fn q3_k(input: &[u8], scale: &mut [u32], data: &mut [u32]) -> Result<(), RepackError> {
    blocks(input, Q3_K_BLOCK_BYTES, (scale, 1), (data, Q3_K_DATA_WORDS))?;
    let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    for ((block, s), d) in input
        .chunks_exact(Q3_K_BLOCK_BYTES)
        .zip(scale.iter_mut())
        .zip(data.chunks_exact_mut(Q3_K_DATA_WORDS))
    {
        *s = scale_bits(&block[Q3_K_BLOCK_BYTES - 2..]);
        let (hmask, rest) = block.split_at(32);
        let (qs, scales) = rest.split_at(64);
        d.fill(0);
        for g in 0..16 {
            // Elements `16 g..` are bytes `16 (g % 2)..` of `hmask` (bit
            // `g / 2`) and of a half of `qs` (bit pair `g / 2 % 4`).
            let (row, k) = (g / 2, g % 2);
            let low = &qs[32 * (row / 4) + 16 * k..];
            let high = &hmask[16 * k..];
            let a: [u32; 4] =
                core::array::from_fn(|i| (word(&low[4 * i..]) >> (2 * (row % 4))) & 0x0303_0303);
            let h: [u32; 4] = core::array::from_fn(|i| (word(&high[4 * i..]) >> row) & 0x0101_0101);
            for n in 0..4 {
                let (half, p) = (n / 2, n % 2);
                d[g] |= zip(a[half], a[half + 2], p) << (2 * n);
                d[16 + g / 2] |= zip(h[half], h[half + 2], p) << (4 * k + n);
            }
        }
        for (w, c) in d[24..].iter_mut().zip(scales[..12].chunks_exact(4)) {
            *w = word(c);
        }
    }
    Ok(())
}

/// `Q8_0` activation blocks, as `quantize_row_q8_0` writes them, to the meta
/// and data buffers.
pub fn q8_0_activation(
    input: &[u8],
    meta: &mut [u32],
    data: &mut [u32],
) -> Result<(), RepackError> {
    blocks(
        input,
        Q8_0_BLOCK_BYTES,
        (meta, Q8_0_META_WORDS),
        (data, Q8_0_X_WORDS),
    )?;
    for ((block, m), d) in input
        .chunks_exact(Q8_0_BLOCK_BYTES)
        .zip(meta.chunks_exact_mut(Q8_0_META_WORDS))
        .zip(data.chunks_exact_mut(Q8_0_X_WORDS))
    {
        let sum: i32 = block[2..].iter().map(|&b| i32::from(b as i8)).sum();
        m[0] = scale_bits(block);
        m[1] = sum as u32;
        pack_words(&block[2..], d, 0);
    }
    Ok(())
}

/// GGUF `TQ1_0` blocks to the scale buffer and a 2-bit layout: 16 words a
/// block, each holding the 16 weights of the activation bytes `16 w..16 w + 15`.
/// Byte `i` of word `w` holds, in its bit pair `s`, the weight of activation
/// `16 w + 4 s + i`, as trit + 1 (0, 1 or 2). So `(word >> 2 s) & 0x03030303`
/// is the four weights that match the four activation bytes of lane `s` of the
/// `w`-th activation quad.
pub fn t2(input: &[u8], scale: &mut [u32], data: &mut [u32]) -> Result<(), RepackError> {
    blocks(input, TQ1_0_BLOCK_BYTES, (scale, 1), (data, T2_DATA_WORDS))?;
    for ((block, s), d) in input
        .chunks_exact(TQ1_0_BLOCK_BYTES)
        .zip(scale.iter_mut())
        .zip(data.chunks_exact_mut(T2_DATA_WORDS))
    {
        *s = scale_bits(&block[TQ1_0_BLOCK_BYTES - 2..]);
        // Bytes 0..32 hold weights 0..160, one of each 32 in turn; 32..48 hold
        // 160..240 likewise by 16, and 48..52 the last 16 by 4.
        for digit in 0..5 {
            d[2 * digit] = t2_word(&block[..16], digit);
            d[2 * digit + 1] = t2_word(&block[16..32], digit);
            d[10 + digit] = t2_word(&block[32..48], digit);
        }
        let mut last = [0; 4];
        for (i, out) in last.iter_mut().enumerate() {
            for digit in 0..4 {
                *out |= trit(block[48 + i], digit) << (2 * digit);
            }
        }
        d[15] = u32::from_le_bytes(last);
    }
    Ok(())
}

/// Trit `digit` (most significant first) of a `TQ1_0` byte, plus 1.
#[inline(always)]
fn trit(byte: u8, digit: usize) -> u8 {
    const POW3: [u8; 5] = [1, 3, 9, 27, 81];
    ((u16::from(byte.wrapping_mul(POW3[digit])) * 3) >> 8) as u8
}

/// The word of 16 weights that are trit `digit` of 16 neighbouring bytes.
#[inline(always)]
fn t2_word(bytes: &[u8], digit: usize) -> u32 {
    let mut t = [0u8; 16];
    for (t, &b) in t.iter_mut().zip(bytes) {
        *t = trit(b, digit);
    }
    let lane = |s: usize| u32::from_le_bytes([t[4 * s], t[4 * s + 1], t[4 * s + 2], t[4 * s + 3]]);
    lane(0) | lane(1) << 2 | lane(2) << 4 | lane(3) << 6
}

/// Words [`interleave_rows`] writes.
pub fn interleaved_len(
    unit: usize,
    rows: usize,
    per_row: usize,
    r: usize,
) -> Result<usize, RepackError> {
    if r == 0 || unit == 0 {
        return Err(RepackError::Input);
    }
    rows.checked_next_multiple_of(r)
        .and_then(|n| n.checked_mul(per_row))
        .and_then(|n| n.checked_mul(unit))
        .filter(|&n| n <= MAX_BUFFER_WORDS)
        .ok_or(RepackError::TooLarge)
}

/// `src` holds `rows` rows of `per_row` chunks of `unit` words. In `dst`, the
/// chunk `k` of row `row` is at chunk `((row / r) * per_row + k) * r + row % r`:
/// the same chunk of `r` neighbouring rows is contiguous. Rows are padded with
/// zeros to a multiple of `r`. With `r = 1` this is a copy.
pub fn interleave_rows(
    src: &[u32],
    unit: usize,
    rows: usize,
    per_row: usize,
    r: usize,
    dst: &mut [u32],
) -> Result<(), RepackError> {
    let need = interleaved_len(unit, rows, per_row, r)?;
    if rows.checked_mul(per_row).and_then(|n| n.checked_mul(unit)) != Some(src.len()) {
        return Err(RepackError::Input);
    }
    if dst.len() != need {
        return Err(RepackError::Output);
    }
    dst.fill(0);
    if src.is_empty() {
        return Ok(());
    }
    for (row, line) in src.chunks_exact(per_row * unit).enumerate() {
        for (k, chunk) in line.chunks_exact(unit).enumerate() {
            let at = ((row / r * per_row + k) * r + row % r) * unit;
            dst[at..at + unit].copy_from_slice(chunk);
        }
    }
    Ok(())
}
