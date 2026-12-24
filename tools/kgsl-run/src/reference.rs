//! CPU references with the shaders' exact operation order, and the
//! classification of differences. No tolerance anywhere.

/// What happens to a denormal value in the models used to explain differences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flush {
    Keep,
    /// To zero of the same sign.
    Signed,
    /// To +0.
    Positive,
}

/// IEEE binary32 round-to-nearest-even arithmetic, optionally flushing
/// denormal operands and results.
#[derive(Debug, Clone, Copy)]
pub struct Math {
    pub input: Flush,
    pub output: Flush,
}

pub const IEEE: Math = Math {
    input: Flush::Keep,
    output: Flush::Keep,
};

impl Math {
    /// Every flushing model other than IEEE itself.
    pub fn flushing() -> impl Iterator<Item = Math> {
        let all = [Flush::Keep, Flush::Signed, Flush::Positive];
        all.into_iter()
            .flat_map(move |input| all.map(|output| Math { input, output }))
            .filter(|m| (m.input, m.output) != (Flush::Keep, Flush::Keep))
    }

    fn flush(x: f32, how: Flush) -> f32 {
        match how {
            _ if !x.is_subnormal() => x,
            Flush::Keep => x,
            Flush::Signed => 0f32.copysign(x),
            Flush::Positive => 0.0,
        }
    }

    pub fn add(self, a: f32, b: f32) -> f32 {
        Self::flush(
            Self::flush(a, self.input) + Self::flush(b, self.input),
            self.output,
        )
    }

    pub fn mul(self, a: f32, b: f32) -> f32 {
        Self::flush(
            Self::flush(a, self.input) * Self::flush(b, self.input),
            self.output,
        )
    }
}

fn f(w: u32) -> f32 {
    f32::from_bits(w)
}

pub fn add_i32(a: &[u32], b: &[u32]) -> Vec<u32> {
    a.iter().zip(b).map(|(a, b)| a.wrapping_add(*b)).collect()
}

pub fn add_f32(m: Math, a: &[u32], b: &[u32]) -> Vec<u32> {
    let op = |(a, b): (&u32, &u32)| m.add(f(*a), f(*b)).to_bits();
    a.iter().zip(b).map(op).collect()
}

pub fn mul_f32(m: Math, a: &[u32], b: &[u32]) -> Vec<u32> {
    let op = |(a, b): (&u32, &u32)| m.mul(f(*a), f(*b)).to_bits();
    a.iter().zip(b).map(op).collect()
}

/// One partial per group of 64: a pairwise tree with stride 1, 2, .. 32;
/// lanes past the end contribute +0.
pub fn dot_f32(m: Math, a: &[u32], b: &[u32]) -> Vec<u32> {
    a.chunks(64)
        .zip(b.chunks(64))
        .map(|(a, b)| {
            let mut s = [0f32; 64];
            for (s, (a, b)) in s.iter_mut().zip(a.iter().zip(b)) {
                *s = m.mul(f(*a), f(*b));
            }
            let mut step = 1;
            while step < 64 {
                for l in (0..64).step_by(2 * step) {
                    s[l] = m.add(s[l], s[l + step]);
                }
                step *= 2;
            }
            s[0].to_bits()
        })
        .collect()
}

/// Sum of products in index order from +0, each step rounded.
fn accumulate(m: Math, pairs: impl Iterator<Item = (u32, u32)>) -> u32 {
    pairs
        .fold(0f32, |acc, (a, b)| m.add(acc, m.mul(f(a), f(b))))
        .to_bits()
}

pub fn gemv_row(m: Math, a: &[u32], x: &[u32], row: usize) -> u32 {
    let cols = x.len();
    let line = &a[row * cols..(row + 1) * cols];
    accumulate(m, line.iter().copied().zip(x.iter().copied()))
}

pub fn gemm_element(
    math: Math,
    a: &[u32],
    b: &[u32],
    n: usize,
    k: usize,
    at: (usize, usize),
) -> u32 {
    let (r, c) = at;
    accumulate(math, (0..k).map(|i| (a[r * k + i], b[i * n + c])))
}

pub fn gemv_f32(m: Math, a: &[u32], x: &[u32], rows: usize) -> Vec<u32> {
    (0..rows).map(|r| gemv_row(m, a, x, r)).collect()
}

pub fn gemm_f32(math: Math, a: &[u32], b: &[u32], dims: [usize; 3]) -> Vec<u32> {
    let [m, n, k] = dims;
    (0..m)
        .flat_map(|r| (0..n).map(move |c| (r, c)))
        .map(|at| gemm_element(math, a, b, n, k, at))
        .collect()
}

fn is_nan(w: u32) -> bool {
    f(w).is_nan()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Exact,
    /// Both are NaN, with different bits.
    Nan,
    /// Differs from IEEE, equals a model that flushes denormals.
    Denormal,
    Wrong,
}

impl Class {
    pub const fn name(self) -> &'static str {
        match self {
            Class::Exact => "exact",
            Class::Nan => "nan_bits",
            Class::Denormal => "denormal",
            Class::Wrong => "wrong",
        }
    }
}

/// `flushed` holds what each flushing model gives for this element.
pub fn classify(got: u32, ieee: u32, flushed: &[u32], float: bool) -> Class {
    if got == ieee {
        Class::Exact
    } else if !float {
        Class::Wrong
    } else if is_nan(got) && is_nan(ieee) {
        Class::Nan
    } else if flushed
        .iter()
        .any(|&v| got == v || (is_nan(got) && is_nan(v)))
    {
        Class::Denormal
    } else {
        Class::Wrong
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes() {
        let min = 1u32; // smallest denormal
        let flushed = |a, b| -> Vec<u32> {
            Math::flushing()
                .map(|m| add_f32(m, &[a], &[b])[0])
                .collect()
        };
        assert_eq!(Math::flushing().count(), 8);
        assert_eq!(classify(min, min, &flushed(min, 0), true), Class::Exact);
        assert_eq!(classify(0, min, &flushed(min, 0), true), Class::Denormal);
        assert_eq!(classify(2, min, &flushed(min, 0), true), Class::Wrong);
        assert_eq!(classify(0, min, &[], false), Class::Wrong);
        assert_eq!(classify(0x7fc0_0001, 0x7fc0_0000, &[], true), Class::Nan);
        assert_eq!(classify(0, 0x7fc0_0000, &[0x7fc0_0000], true), Class::Wrong);
        // A wrong sign of zero is not explained by flushing.
        let z = 0x8000_0000u32;
        assert_eq!(classify(0, z, &flushed(z, z), true), Class::Wrong);
    }

    #[test]
    fn orders_are_the_shaders() {
        let w = |v: &[f32]| v.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
        // Pairwise: (1e8 + 1) + (-1e8 + 1) = 0, in index order it is 1.
        let a = w(&[1e8, 1.0, -1e8, 1.0]);
        let one = w(&[1.0; 4]);
        assert_eq!(dot_f32(IEEE, &a, &one), w(&[0.0]));
        assert_eq!(gemv_f32(IEEE, &a, &one, 1), w(&[1.0]));
        assert_eq!(gemm_f32(IEEE, &a, &one, [1, 1, 4]), w(&[1.0]));
        // Rows and columns of GEMM.
        let a = w(&[1.0, 2.0, 3.0, 4.0]);
        let b = w(&[5.0, 6.0, 7.0, 8.0]);
        assert_eq!(
            gemm_f32(IEEE, &a, &b, [2, 2, 2]),
            w(&[19.0, 22.0, 43.0, 50.0])
        );
        // -0 products summed from +0 give +0.
        assert_eq!(gemv_f32(IEEE, &w(&[-0.0]), &w(&[1.0]), 1), [0]);
        // Unfused: the product is rounded before the addition.
        let x = 1.0 + f32::EPSILON;
        let a = w(&[-1.0, x]);
        let b = w(&[1.0 + 2.0 * f32::EPSILON, x]);
        assert_eq!(gemv_f32(IEEE, &a, &b, 1), w(&[0.0]));
    }
}
