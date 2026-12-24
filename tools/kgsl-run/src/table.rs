//! The kernels the tool runs, one row each. **A new package with test vectors
//! is one row here**: its name, its `.akp` and its vector file (`vectors.rs`
//! has the format). Buffers and scalars are bound from the package's own
//! parameter table. The seven kernels of the offline compiler carry computed
//! references instead, which also explain denormal differences.

use crate::reference::{self as r, Math};
use crate::vectors::MAX_WORDS;

pub struct Entry {
    pub name: &'static str,
    pub package: &'static [u8],
    pub source: Source,
}

pub enum Source {
    Computed(Computed),
    /// The bytes of a vector file.
    #[cfg_attr(not(test), allow(dead_code))]
    Vectors(&'static [u8]),
}

/// Sizes and references of a kernel whose vectors are computed here.
pub struct Computed {
    /// The scalar arguments of each suite case.
    pub sizes: &'static [&'static [u32]],
    pub data: &'static [Data],
    /// Groups and buffer lengths for the scalar arguments.
    pub shape: ShapeFn,
    pub inputs: fn(&[u32], Data) -> Inputs,
    /// The output buffer, which is the last one.
    pub output: OutputFn,
    pub bench: Option<Bench>,
}

pub type OutputFn = fn(Math, &[u32], &[Vec<u32>]) -> Vec<u32>;
pub type ShapeFn = fn(&[u32]) -> Result<Shape, String>;
/// The input buffers of one case.
pub type Inputs = Result<Vec<Vec<u32>>, String>;

pub struct Bench {
    /// Scalar arguments, growing.
    pub sizes: &'static [&'static [u32]],
    /// Bytes of input data and arithmetic operations of one dispatch.
    pub cost: fn(&[u32]) -> (u64, u64),
    /// One output word.
    pub sample: fn(&[u32], &[Vec<u32>], usize) -> u32,
}

/// Which values the inputs carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Data {
    Finite,
    Edge,
}

impl Data {
    pub const fn name(self) -> &'static str {
        match self {
            Data::Finite => "finite",
            Data::Edge => "edge",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    pub groups: [u32; 3],
    /// Words per pointer parameter.
    pub lengths: Vec<usize>,
}

macro_rules! akp {
    ($name:literal) => {
        include_bytes!(concat!("../../adreno-compiler/artifacts/", $name, ".akp"))
    };
}

const BOTH: &[Data] = &[Data::Finite, Data::Edge];
const VECTOR_SIZES: &[&[u32]] = &[&[1], &[63], &[64], &[65], &[4099]];

/// A kernel whose inputs and expected words are in `vectors/<file>.bmtv`,
/// written by `crates/adreno-repack/tests/vectors.rs`.
macro_rules! vector_row {
    ($name:literal, $file:literal) => {
        Entry {
            name: $name,
            package: akp!($name),
            source: Source::Vectors(include_bytes!(concat!("../vectors/", $file, ".bmtv"))),
        }
    };
}

/// In the order the suite runs them.
pub static TABLE: [Entry; 65] = [
    Entry {
        name: "noop",
        package: akp!("noop"),
        source: Source::Computed(Computed {
            sizes: &[&[]],
            data: &[Data::Finite],
            shape: |_| {
                Ok(Shape {
                    groups: [1, 1, 1],
                    lengths: Vec::new(),
                })
            },
            inputs: |_, _| Ok(Vec::new()),
            output: |_, _, _| Vec::new(),
            bench: None,
        }),
    },
    Entry {
        name: "add_i32",
        package: akp!("add_i32"),
        source: Source::Computed(Computed {
            sizes: VECTOR_SIZES,
            data: BOTH,
            shape: elementwise_shape,
            inputs: int_inputs,
            output: |_, _, v| r::add_i32(&v[0], &v[1]),
            bench: None,
        }),
    },
    Entry {
        name: "add_f32",
        package: akp!("add_f32"),
        source: Source::Computed(Computed {
            sizes: VECTOR_SIZES,
            data: BOTH,
            shape: elementwise_shape,
            inputs: pair_inputs,
            output: |m, _, v| r::add_f32(m, &v[0], &v[1]),
            bench: None,
        }),
    },
    Entry {
        name: "mul_f32",
        package: akp!("mul_f32"),
        source: Source::Computed(Computed {
            sizes: VECTOR_SIZES,
            data: BOTH,
            shape: elementwise_shape,
            inputs: pair_inputs,
            output: |m, _, v| r::mul_f32(m, &v[0], &v[1]),
            bench: None,
        }),
    },
    Entry {
        name: "dot_f32",
        package: akp!("dot_f32"),
        source: Source::Computed(Computed {
            sizes: VECTOR_SIZES,
            data: BOTH,
            shape: dot_shape,
            inputs: dot_inputs,
            output: |m, _, v| r::dot_f32(m, &v[0], &v[1]),
            // The read-heavy work: 8 MiB to 64 MiB of input.
            bench: Some(Bench {
                sizes: &[&[1 << 20], &[1 << 21], &[1 << 22], &[1 << 23]],
                cost: |s| (8 * u64::from(s[0]), 2 * u64::from(s[0])),
                sample: |_, v, at| {
                    let end = (at * 64 + 64).min(v[0].len());
                    r::dot_f32(r::IEEE, &v[0][at * 64..end], &v[1][at * 64..end])[0]
                },
            }),
        }),
    },
    Entry {
        name: "gemv_f32",
        package: akp!("gemv_f32"),
        source: Source::Computed(Computed {
            // rows, cols
            sizes: &[
                &[1, 1],
                &[63, 65],
                &[64, 64],
                &[65, 63],
                &[300, 257],
                &[4099, 3],
                &[3, 4099],
            ],
            data: BOTH,
            shape: gemv_shape,
            inputs: matmul_inputs_gemv,
            output: |m, s, v| r::gemv_f32(m, &v[0], &v[1], s[0] as usize),
            // 8 MiB to 64 MiB of matrix.
            bench: Some(Bench {
                sizes: &[&[512, 4096], &[1024, 4096], &[2048, 4096], &[4096, 4096]],
                cost: |s| {
                    let cells = u64::from(s[0]) * u64::from(s[1]);
                    (4 * cells, 2 * cells)
                },
                sample: |_, v, row| r::gemv_row(r::IEEE, &v[0], &v[1], row),
            }),
        }),
    },
    Entry {
        name: "gemm_f32",
        package: akp!("gemm_f32"),
        source: Source::Computed(Computed {
            // m, n, k
            sizes: &[
                &[1, 1, 1],
                &[7, 9, 5],
                &[63, 65, 64],
                &[64, 63, 65],
                &[65, 64, 63],
                &[120, 130, 40],
                &[1, 1, 4099],
            ],
            data: BOTH,
            shape: gemm_shape,
            inputs: matmul_inputs_gemm,
            output: |m, s, v| r::gemm_f32(m, &v[0], &v[1], [s[0], s[1], s[2]].map(|d| d as usize)),
            bench: Some(Bench {
                sizes: &[
                    &[128, 128, 128],
                    &[256, 256, 256],
                    &[384, 384, 384],
                    &[512, 512, 512],
                    &[768, 768, 768],
                    &[1024, 1024, 1024],
                ],
                cost: |s| {
                    let n = u64::from(s[0]);
                    (8 * n * n, 2 * n * n * n)
                },
                sample: |s, v, at| {
                    let (n, k) = (s[1] as usize, s[2] as usize);
                    r::gemm_element(r::IEEE, &v[0], &v[1], n, k, (at / n, at % n))
                },
            }),
        }),
    },
    // The integer and quantized matrix kernels. All the plain integer ones
    // come first: the DP2ACC ones are experimental until the phone agrees
    // with them, and the suite stops at the first failure.
    vector_row!("dot_ss_i32", "dot_ss"),
    vector_row!("dot_us_i32", "dot_us"),
    vector_row!("gemv_q4_0_i32", "gemv_q4_0"),
    vector_row!("gemm_q4_0_i32", "gemm_q4_0"),
    vector_row!("gemv_q8_0_i32", "gemv_q8_0"),
    vector_row!("gemm_q8_0_i32", "gemm_q8_0"),
    vector_row!("gemv_tq1_0_i32", "gemv_tq1_0"),
    vector_row!("gemm_tq1_0_i32", "gemm_tq1_0_i32"),
    vector_row!("dot_ss_dp2", "dot_ss"),
    vector_row!("dot_us_dp2", "dot_us"),
    vector_row!("gemv_q4_0_dp2", "gemv_q4_0"),
    vector_row!("gemm_q4_0_dp2", "gemm_q4_0"),
    vector_row!("gemv_q8_0_dp2", "gemv_q8_0"),
    vector_row!("gemm_q8_0_dp2", "gemm_q8_0"),
    vector_row!("gemv_tq1_0_dp2", "gemv_tq1_0"),
    vector_row!("gemm_tq1_0_dp2", "gemm_tq1_0_dp2"),
    // Other load patterns and the 2-bit ternary layout (`gen_kernels.py`
    // `VARIANTS`); the load-only ones first, as they use no DP2ACC.
    vector_row!("gemv_q4_load", "gemv_q4_load"),
    vector_row!("gemv_q4r4_load", "gemv_q4r4_load"),
    vector_row!("gemv_tq1_load", "gemv_tq1_load"),
    vector_row!("gemv_t2r4_load", "gemv_t2r4_load"),
    vector_row!("gemv_q4r4_dp2", "gemv_q4r4"),
    vector_row!("gemm_q4r4_dp2", "gemm_q4r4"),
    vector_row!("gemv_q4r4s_dp2", "gemv_q4r4s"),
    vector_row!("gemv_q8r4_dp2", "gemv_q8r4"),
    vector_row!("gemm_q8r4_dp2", "gemm_q8r4"),
    vector_row!("gemv_t2r1_dp2", "gemv_t2r1"),
    vector_row!("gemv_t2r2_dp2", "gemv_t2r2"),
    vector_row!("gemv_t2r4_dp2", "gemv_t2r4"),
    vector_row!("gemv_t2r4s_dp2", "gemv_t2r4s"),
    vector_row!("gemm_t2r1_dp2", "gemm_t2r1"),
    vector_row!("gemm_t2r2_dp2", "gemm_t2r2"),
    vector_row!("gemm_t2r4_dp2", "gemm_t2r4"),
    // Weights from a texel buffer (`isam`), the load-only one first.
    vector_row!("gemv_t2r4_tex_load", "gemv_t2r4_tex_load"),
    vector_row!("gemv_q4r1_tex_dp2", "gemv_q4r1_tex"),
    vector_row!("gemv_q4r4s_tex_dp2", "gemv_q4r4s_tex"),
    vector_row!("gemv_t2r4_tex_dp2", "gemv_t2r4_tex"),
    vector_row!("gemv_t2r4s_tex_dp2", "gemv_t2r4s_tex"),
    vector_row!("gemm_t2r2_tex_dp2", "gemm_t2r2_tex"),
    vector_row!("gemm_t2r4_tex_dp2", "gemm_t2r4_tex"),
    // Four rows and four tokens; shared activations; 128-wide workgroups.
    vector_row!("gemm_t2r4t4_dp2", "gemm_t2r4t4"),
    vector_row!("gemm_t2r4t4s_dp2", "gemm_t2r4t4s"),
    vector_row!("gemm_t2r4t4_tex_dp2", "gemm_t2r4t4_tex"),
    vector_row!("gemm_t2r4t4s_tex_dp2", "gemm_t2r4t4s_tex"),
    vector_row!("gemm_t2r4t4sw_tex_dp2", "gemm_t2r4t4sw_tex"),
    vector_row!("gemv_t2r4sw_tex_dp2", "gemv_t2r4sw_tex"),
    // The probes of `kgsl-run limit`: pure reads and a weight window.
    vector_row!("stream_ldg", "stream_ldg"),
    vector_row!("stream_tex", "stream_tex"),
    vector_row!("gemv_t2r4m_tex_dp2", "gemv_t2r4m_tex"),
    vector_row!("gemv_t2r4p16_tex_dp2", "gemv_t2r4s_tex"),
    vector_row!("gemv_t2r4p32_tex_dp2", "gemv_t2r4s_tex"),
    vector_row!("gemv_t2r4g_tex_dp2", "gemv_t2r4g_tex"),
    vector_row!("gemv_t2r4gp_tex_dp2", "gemv_t2r4g_tex"),
    // The `Q3_K` output head (docs/phase27/HEAD-KERNEL.md).
    vector_row!("gemv_q3kr4_tex_dp2", "gemv_q3kr4_tex"),
    vector_row!("gemm_q3kr4_tex_dp2", "gemm_q3kr4_tex"),
    // Accumulate wrap-around at both ends of `i32`. Last on purpose.
    vector_row!("dot_ss_i32", "dot_ss_wrap"),
    vector_row!("dot_us_i32", "dot_us_wrap"),
    vector_row!("dot_ss_dp2", "dot_ss_wrap"),
    vector_row!("dot_us_dp2", "dot_us_wrap"),
];

/// What only `kgsl-run probe` runs: the marker probe of the `dp2acc` source
/// parity rule (docs/phase26/DP2ACC-STUDY.md). Its expected words are what the
/// rule predicts.
pub static PROBES: [Entry; 1] = [vector_row!("probe_regs_mov", "probe_regs_mov")];

/// The product of `factors`, checked and within one buffer.
fn words(factors: &[u32]) -> Result<usize, String> {
    factors
        .iter()
        .try_fold(1u64, |n, &f| n.checked_mul(u64::from(f)))
        .filter(|&n| n >= 1 && n <= MAX_WORDS as u64)
        .map(|n| n as usize)
        .ok_or_else(|| format!("size {factors:?} is out of range"))
}

fn elementwise_shape(s: &[u32]) -> Result<Shape, String> {
    let &[n] = s else {
        return Err("takes n".into());
    };
    Ok(Shape {
        groups: [n.div_ceil(64), 1, 1],
        lengths: vec![words(&[n])?; 3],
    })
}

fn dot_shape(s: &[u32]) -> Result<Shape, String> {
    let mut shape = elementwise_shape(s)?;
    shape.lengths[2] = shape.lengths[2].div_ceil(64);
    Ok(shape)
}

fn gemv_shape(s: &[u32]) -> Result<Shape, String> {
    let &[rows, cols] = s else {
        return Err("takes rows and cols".into());
    };
    Ok(Shape {
        groups: [rows.div_ceil(64), 1, 1],
        lengths: vec![words(&[rows, cols])?, words(&[cols])?, words(&[rows])?],
    })
}

fn gemm_shape(s: &[u32]) -> Result<Shape, String> {
    let &[m, n, k] = s else {
        return Err("takes m, n and k".into());
    };
    Ok(Shape {
        groups: [n.div_ceil(8), m.div_ceil(8), 1],
        lengths: vec![words(&[m, k])?, words(&[k, n])?, words(&[m, n])?],
    })
}

/// Signed zeros, denormals, limits, infinities, NaNs (quiet, with payload,
/// negative, signalling), large and small magnitudes and rounding cases.
pub const SPECIALS: [u32; 19] = [
    0x0000_0000,
    0x8000_0000,
    0x0000_0001,
    0x8000_0001,
    0x007f_ffff,
    0x0080_0000,
    0x7f80_0000,
    0xff80_0000,
    0x7fc0_0000,
    0x7fc0_1234,
    0xffc0_0000,
    0x7f80_0001,
    0x7f7f_ffff,
    0xff7f_ffff,
    0x7e96_7699, // 1e38
    0x006c_e3ee, // 1e-38, a denormal
    0x3f80_0000, // 1.0
    0xbfc0_0000, // -1.5
    0x3f80_0001, // 1 + 2^-23
];

const INT_SPECIALS: [u32; 7] = [
    0,
    1,
    u32::MAX,
    0x7fff_ffff,
    0x8000_0000,
    0x5555_5555,
    0xaaaa_aaab,
];

fn special(i: usize) -> u32 {
    SPECIALS[i % SPECIALS.len()]
}

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as u32
    }

    /// A finite value in about [-4, 4] with a full mantissa.
    pub fn moderate(&mut self) -> u32 {
        let v = self.next();
        let exponent = 123 + (self.next() % 6);
        (v & 0x807f_ffff) | (exponent << 23)
    }
}

fn seed(scalars: &[u32]) -> u64 {
    scalars.iter().fold(0x9e37_79b9_7f4a_7c15u64, |s, &v| {
        s.rotate_left(17) ^ u64::from(v)
    }) | 1
}

/// Two finite input buffers of the lengths `shape` gives.
fn finite(scalars: &[u32], shape: ShapeFn) -> Inputs {
    let lengths = shape(scalars)?.lengths;
    let mut rng = Rng(seed(scalars));
    Ok(lengths[..2]
        .iter()
        .map(|&len| (0..len).map(|_| rng.moderate()).collect())
        .collect())
}

fn int_inputs(s: &[u32], data: Data) -> Inputs {
    let mut v = finite(s, elementwise_shape)?;
    let mut rng = Rng(seed(s) ^ 0xff);
    let n = INT_SPECIALS.len();
    for (j, buffer) in v.iter_mut().enumerate() {
        for (i, w) in buffer.iter_mut().enumerate() {
            *w = match data {
                Data::Finite => rng.next(),
                // All pairs: the second input steps once per cycle.
                Data::Edge => INT_SPECIALS[if j == 0 { i % n } else { i / n % n }],
            };
        }
    }
    Ok(v)
}

/// Edge data runs through all pairs of special values.
fn pair_inputs(s: &[u32], data: Data) -> Inputs {
    let mut v = finite(s, elementwise_shape)?;
    if data == Data::Edge {
        for (j, buffer) in v.iter_mut().enumerate() {
            for (i, w) in buffer.iter_mut().enumerate() {
                *w = special(if j == 0 { i } else { i / SPECIALS.len() });
            }
        }
    }
    Ok(v)
}

/// Edge data for dot: one special per group, at a moving lane.
fn dot_inputs(s: &[u32], data: Data) -> Inputs {
    let mut v = finite(s, dot_shape)?;
    if data == Data::Edge {
        for (g, chunk) in v[0].chunks_mut(64).enumerate() {
            let lane = (g * 7) % chunk.len();
            chunk[lane] = special(g);
        }
    }
    Ok(v)
}

/// Specials are sparse in the sums, so that most outputs stay finite: one in
/// every second row of A, and a negative zero and a denormal shared by all.
fn sparse(v: &mut [Vec<u32>], width: usize) {
    for (row, line) in v[0].chunks_mut(width).enumerate().step_by(2) {
        line[row % width] = special(row / 2);
    }
    let last = v[1].len() - 1;
    v[1][0] = 0x8000_0000;
    v[1][last] = 0x0000_0001;
}

fn matmul_inputs_gemv(s: &[u32], data: Data) -> Inputs {
    let mut v = finite(s, gemv_shape)?;
    if data == Data::Edge {
        sparse(&mut v, s[1] as usize);
    }
    Ok(v)
}

fn matmul_inputs_gemm(s: &[u32], data: Data) -> Inputs {
    let mut v = finite(s, gemm_shape)?;
    if data == Data::Edge {
        sparse(&mut v, s[2] as usize);
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::load;

    #[test]
    fn every_row_is_consistent_with_its_package() {
        for e in &TABLE {
            let loaded = load(e).unwrap();
            let Source::Computed(c) = &e.source else {
                continue;
            };
            let bench = c.bench.iter().flat_map(|b| b.sizes);
            for s in c.sizes.iter().chain(bench) {
                let shape = (c.shape)(s).unwrap();
                assert_eq!(s.len(), loaded.scalar_count(), "{}", e.name);
                assert_eq!(shape.lengths.len(), loaded.pointers().len(), "{}", e.name);
            }
            // The first bench size is small.
            if let Some(b) = &c.bench {
                assert!((b.cost)(b.sizes[0]).1 <= 1 << 23, "{}", e.name);
            }
        }
    }

    #[test]
    fn shapes() {
        let gemm = gemm_shape(&[9, 17, 5]).unwrap();
        assert_eq!((gemm.groups, gemm.lengths), ([3, 2, 1], vec![45, 85, 153]));
        let gemv = gemv_shape(&[65, 3]).unwrap();
        assert_eq!((gemv.groups, gemv.lengths), ([2, 1, 1], vec![195, 3, 65]));
        assert_eq!(dot_shape(&[65]).unwrap().lengths, [65, 65, 2]);
        assert!(gemv_shape(&[1, 0]).is_err());
        assert!(gemv_shape(&[1 << 16, 1 << 16]).is_err());
        assert!(gemm_shape(&[u32::MAX; 3]).is_err());
        assert!(elementwise_shape(&[u32::MAX]).is_err());
        assert!(elementwise_shape(&[1, 2]).is_err());
    }
}
