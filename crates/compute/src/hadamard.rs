//! Activation rotation for `prism.hadamard.*` models
//! (`docs/phase24/CONTRACT.md` §2): the scalar reference.
//!
//! For a rotated weight the matmul input `x` is replaced by `H(P(x))`,
//! `H(D · P(x))` or `D · H(P(x))`, where `H` is the normalized block
//! Walsh-Hadamard transform, `D` a ±1 table as wide as the input and `P` the
//! optional tiled-to-grouped head permutation.
//!
//! Every butterfly step is one f32 add or subtract after a single multiply by
//! `1/sqrt(block)`, so a SIMD implementation must be bit-identical to this one.
//! Nothing here allocates; bad sizes return `false` and leave outputs untouched.

/// Where the ±1 table `D` is applied. Each table is as wide as the input row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signs<'a> {
    /// `identity`: `H(P(x))`.
    Identity,
    /// `explicit`: `H(D · P(x))`.
    Pre(&'a [i8]),
    /// `explicit-post`: `D · H(P(x))`.
    Post(&'a [i8]),
}

/// Geometry of `P`: a tiled `[hd, nk, rep]` row becomes grouped
/// `[hd, rep, nk]` (`hd` contiguous in both).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeadPerm {
    pub hd: usize,
    pub nk: usize,
    pub rep: usize,
}

impl HeadPerm {
    /// Row width `hd * nk * rep`; `None` on overflow or a zero factor.
    pub fn width(&self) -> Option<usize> {
        self.hd
            .checked_mul(self.nk)?
            .checked_mul(self.rep)
            .filter(|w| *w != 0)
    }
}

/// The complete rotation of one matmul input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rotation<'a> {
    /// Transform size; a non-zero power of two dividing the row width.
    pub block_size: usize,
    pub signs: Signs<'a>,
    pub perm: Option<HeadPerm>,
}

impl Rotation<'_> {
    /// Whether this rotation can be applied to a row of `width` elements.
    pub fn fits(&self, width: usize) -> bool {
        block_fits(width, self.block_size)
            && match self.signs {
                Signs::Identity => true,
                Signs::Pre(d) | Signs::Post(d) => d.len() == width,
            }
            && match self.perm {
                None => true,
                Some(p) => p.width() == Some(width),
            }
    }
}

fn block_fits(width: usize, block_size: usize) -> bool {
    block_size.is_power_of_two() && width.is_multiple_of(block_size)
}

/// `1.0f32 / sqrt(block_size as f32)` with a correctly rounded square root,
/// for a power of two (an exact even power, times `SQRT_2` when odd).
fn block_scale(block_size: usize) -> f32 {
    let log2 = block_size.trailing_zeros();
    let mut root = (1u64 << (log2 / 2)) as f32;
    if log2 % 2 == 1 {
        root *= core::f32::consts::SQRT_2;
    }
    1.0 / root
}

/// In-place normalized Sylvester-ordered FWHT of each consecutive
/// `block_size` elements. Returns `false` (data untouched) unless
/// `block_size` is a power of two dividing `data.len()`.
#[must_use]
pub fn fwht_blocks(data: &mut [f32], block_size: usize) -> bool {
    if !block_fits(data.len(), block_size) {
        return false;
    }
    let scale = block_scale(block_size);
    for block in data.chunks_exact_mut(block_size) {
        for x in block.iter_mut() {
            *x *= scale;
        }
        let mut len = 1;
        while len < block_size {
            for pair in block.chunks_exact_mut(2 * len) {
                let (lo, hi) = pair.split_at_mut(len);
                for (a, b) in lo.iter_mut().zip(hi) {
                    let (u, v) = (*a, *b);
                    *a = u + v;
                    *b = u - v;
                }
            }
            len *= 2;
        }
    }
    true
}

/// [`fwht_blocks`] with two butterfly levels per pass, in a shape the compiler
/// vectorizes from the first level on. Every element goes through the same
/// f32 operations in the same order, so the results are bit-identical.
#[must_use]
pub fn fwht_blocks_fast(data: &mut [f32], block_size: usize) -> bool {
    if !block_fits(data.len(), block_size) || block_size < 4 {
        return fwht_blocks(data, block_size);
    }
    let scale = block_scale(block_size);
    for block in data.chunks_exact_mut(block_size) {
        // Scale, then levels 1 and 2.
        for c in block.chunks_exact_mut(4) {
            let [a, b, e, f] = [c[0] * scale, c[1] * scale, c[2] * scale, c[3] * scale];
            let (s0, d0, s1, d1) = (a + b, a - b, e + f, e - f);
            c.copy_from_slice(&[s0 + s1, d0 + d1, s0 - s1, d0 - d1]);
        }
        let mut len = 4;
        while len * 4 <= block_size {
            for group in block.chunks_exact_mut(4 * len) {
                let (ab, cd) = group.split_at_mut(2 * len);
                let (a, b) = ab.split_at_mut(len);
                let (c, d) = cd.split_at_mut(len);
                for (((a, b), c), d) in a.iter_mut().zip(b).zip(c).zip(d) {
                    let (s0, d0, s1, d1) = (*a + *b, *a - *b, *c + *d, *c - *d);
                    *a = s0 + s1;
                    *b = d0 + d1;
                    *c = s0 - s1;
                    *d = d0 - d1;
                }
            }
            len *= 4;
        }
        // One level is left when the block size is an odd power of two.
        if len < block_size {
            let (lo, hi) = block.split_at_mut(len);
            for (a, b) in lo.iter_mut().zip(hi) {
                let (u, v) = (*a, *b);
                *a = u + v;
                *b = u - v;
            }
        }
    }
    true
}

/// Multiplies `data` element-wise by a ±1 table of the same length.
#[must_use]
pub fn apply_signs(data: &mut [f32], signs: &[i8]) -> bool {
    if data.len() != signs.len() {
        return false;
    }
    for (x, s) in data.iter_mut().zip(signs) {
        *x *= f32::from(*s);
    }
    true
}

/// `out[(k*rep + r)*hd + i] = in[(r*nk + k)*hd + i]`.
#[must_use]
pub fn permute_heads(src: &[f32], dst: &mut [f32], perm: HeadPerm) -> bool {
    let Some(width) = perm.width() else {
        return false;
    };
    if src.len() != width || dst.len() != width {
        return false;
    }
    for (n, out) in dst.chunks_exact_mut(perm.hd).enumerate() {
        let (k, r) = (n / perm.rep, n % perm.rep);
        let start = (r * perm.nk + k) * perm.hd;
        out.copy_from_slice(&src[start..start + perm.hd]);
    }
    true
}

/// Writes the rotated form of `src` to `dst`: `P`, then `D` (`explicit`),
/// then `H`, then `D` (`explicit-post`). Returns `false` with `dst` untouched
/// if the lengths differ or the rotation does not fit them.
#[must_use]
pub fn rotate_row(src: &[f32], dst: &mut [f32], rotation: &Rotation<'_>) -> bool {
    if src.len() != dst.len() || !rotation.fits(src.len()) {
        return false;
    }
    match rotation.perm {
        Some(perm) => {
            if !permute_heads(src, dst, perm) {
                return false;
            }
        }
        None => dst.copy_from_slice(src),
    }
    match rotation.signs {
        Signs::Identity => fwht_blocks_fast(dst, rotation.block_size),
        Signs::Pre(d) => apply_signs(dst, d) && fwht_blocks_fast(dst, rotation.block_size),
        Signs::Post(d) => fwht_blocks_fast(dst, rotation.block_size) && apply_signs(dst, d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_transform_matches_the_reference_bit_for_bit() {
        extern crate std;
        use std::vec::Vec;
        let mut s = 0x2545_F491_4F6C_DD1Du64;
        let mut next = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 16) as u32
        };
        let specials = [
            0.0f32,
            -0.0,
            f32::MIN_POSITIVE,
            1.0e-45,
            f32::MAX,
            -f32::MAX,
            f32::INFINITY,
            1.0,
        ];
        for log2 in 0..=12 {
            let n = 1usize << log2;
            for blocks in [0, 1, 3] {
                for kind in 0..3 {
                    let mut want: Vec<f32> = (0..n * blocks)
                        .map(|_| match kind {
                            // Any finite bit pattern.
                            0 => f32::from_bits(next() & 0xBFFF_FFFF),
                            1 => specials[next() as usize % specials.len()],
                            _ => (next() % 2001) as f32 / 97.0 - 10.0,
                        })
                        .collect();
                    let mut got = want.clone();
                    assert!(fwht_blocks(&mut want, n));
                    assert!(fwht_blocks_fast(&mut got, n));
                    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
                        // inf - inf yields a NaN whose payload is not specified.
                        assert!(
                            g.to_bits() == w.to_bits() || (g.is_nan() && w.is_nan()),
                            "n {n} blocks {blocks} kind {kind} at {i}: {g} != {w}"
                        );
                    }
                }
            }
        }
        let mut odd = [1.0f32; 6];
        assert!(!fwht_blocks_fast(&mut odd, 4));
        assert_eq!(odd, [1.0; 6]);
    }

    #[test]
    fn block_scale_is_correctly_rounded() {
        extern crate std;
        for log2 in 0..31 {
            let n = 1usize << log2;
            let expected = 1.0f32 / std::primitive::f32::sqrt(n as f32);
            assert_eq!(block_scale(n).to_bits(), expected.to_bits(), "{n}");
        }
    }
}
