//! The test vectors of the Adreno integer and matrix kernels, in the format of
//! `crates/gpu-runner/src/vectors.rs`. Expected words come from the scalar
//! backend (plain `i32` arithmetic for the dot kernels).
//!
//! The committed files must equal what this builds:
//! `BMTV_WRITE=1 cargo test -p adreno-repack --test vectors` rewrites them.

use adreno_repack::*;
use backend_scalar::{quantize_row_q8_0, quantize_row_q8_k, Scalar};
use compute::{Activation, Backend, GgmlType, WeightMatrix};
use std::path::PathBuf;

/// What `kgsl-run` fills an output buffer with before a dispatch.
const UNTOUCHED: u32 = 0xa5a5_a5a5;
/// Rows after which a bench matrix repeats.
const PERIOD: usize = 16;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as u32
    }

    /// A finite float in about `-4..4`.
    fn moderate(&mut self) -> f32 {
        let v = self.next();
        f32::from_bits((v & 0x807f_ffff) | ((123 + self.next() % 6) << 23))
    }

    /// A positive normal `f16` in about `2^-8..2^2`.
    fn scale(&mut self) -> u16 {
        (((7 + self.next() % 10) << 10) | (self.next() & 0x3ff)) as u16
    }
}

struct Buffer {
    len: usize,
    input: Option<Vec<u32>>,
    expected: Option<Vec<u32>>,
}

fn input(words: Vec<u32>) -> Buffer {
    Buffer {
        len: words.len(),
        input: Some(words),
        expected: None,
    }
}

fn output(words: Vec<u32>) -> Buffer {
    Buffer {
        len: words.len(),
        input: None,
        expected: Some(words),
    }
}

struct Case {
    bench: bool,
    groups: [u32; 3],
    data_bytes: u64,
    ops: u64,
    scalars: Vec<u32>,
    buffers: Vec<Buffer>,
}

fn encode(cases: &[Case]) -> Vec<u8> {
    let mut w = vec![u32::from_le_bytes(*b"BMTV"), 1, cases.len() as u32];
    for c in cases {
        w.extend([u32::from(c.bench), c.scalars.len() as u32]);
        w.push(c.buffers.len() as u32);
        w.extend(c.groups);
        for v in [c.data_bytes, c.ops] {
            w.extend([v as u32, (v >> 32) as u32]);
        }
        w.extend(&c.scalars);
        for b in &c.buffers {
            let role = u32::from(b.input.is_some()) | (u32::from(b.expected.is_some()) << 1);
            let stored = b.input.as_ref().or(b.expected.as_ref()).unwrap().len();
            w.extend([role, b.len as u32, stored as u32]);
            for side in [&b.input, &b.expected].into_iter().flatten() {
                w.extend(side);
            }
        }
    }
    w.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn check(name: &str, cases: &[Case]) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/kgsl-run/vectors")
        .join(format!("{name}.bmtv"));
    let bytes = encode(cases);
    if std::env::var_os("BMTV_WRITE").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &bytes).unwrap();
    }
    let committed = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert!(
        committed == bytes,
        "{name}.bmtv is stale: see the module doc"
    );
}

// ---- known-answer dot kernels ----------------------------------------------

const SIGNED: [i32; 6] = [-128, -127, -1, 0, 1, 127];
const UNSIGNED: [i32; 6] = [0, 1, 127, 128, 254, 255];

/// Every corner pair alone in every lane, and in all four lanes at once, then
/// random words.
fn dot_words(a_values: &[i32; 6]) -> (Vec<u32>, Vec<u32>) {
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let byte = |v: i32| v as u32 & 0xff;
    for x in a_values {
        for y in &SIGNED {
            for lane in 0..4 {
                a.push(byte(*x) << (8 * lane));
                b.push(byte(*y) << (8 * lane));
            }
            a.push(byte(*x) * 0x0101_0101);
            b.push(byte(*y) * 0x0101_0101);
        }
    }
    let mut rng = Rng(0x1234_5678_9abc_def1);
    for _ in 0..200 {
        a.push(rng.next());
        b.push(rng.next());
    }
    (a, b)
}

fn dot(a: u32, b: u32, a_signed: bool, b_signed: bool) -> i32 {
    a.to_le_bytes()
        .iter()
        .zip(b.to_le_bytes())
        .map(|(&x, y)| {
            let x = if a_signed {
                i32::from(x as i8)
            } else {
                i32::from(x)
            };
            let y = if b_signed {
                i32::from(y as i8)
            } else {
                i32::from(y)
            };
            x * y
        })
        .sum()
}

fn dot_case(a: Vec<u32>, b: Vec<u32>, acc: Vec<u32>, a_signed: bool) -> Case {
    let c: Vec<u32> = (0..a.len())
        .map(|i| (acc[i] as i32).wrapping_add(dot(a[i], b[i], a_signed, true)) as u32)
        .collect();
    let n = a.len() as u32;
    Case {
        bench: false,
        groups: [n.div_ceil(64), 1, 1],
        data_bytes: 0,
        ops: 0,
        scalars: vec![n],
        buffers: vec![input(a), input(b), input(acc), output(c)],
    }
}

fn dot_file(name: &str, a_signed: bool) {
    let values = if a_signed { &SIGNED } else { &UNSIGNED };
    let (a, b) = dot_words(values);
    let mut rng = Rng(7);
    // No sum overflows here.
    let acc: Vec<u32> = (0..a.len())
        .map(|_| ((rng.next() as i32) >> 2) as u32)
        .collect();
    // The accumulate wraps at both ends here.
    let ends = [i32::MAX, i32::MIN, i32::MAX - 1000, i32::MIN + 1000];
    let wrap: Vec<u32> = (0..a.len()).map(|i| ends[i % 4] as u32).collect();
    check(name, &[dot_case(a.clone(), b.clone(), acc, a_signed)]);
    // Its own file and table rows, run last: the matrix kernels never wrap,
    // so a saturating instruction must not stop them from being checked.
    check(&format!("{name}_wrap"), &[dot_case(a, b, wrap, a_signed)]);
}

#[test]
fn dot_vectors() {
    dot_file("dot_ss", true);
    dot_file("dot_us", false);
}

// ---- matrix kernels --------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Fmt {
    Q4,
    Q8,
    Tq1,
    Q3,
}

impl Fmt {
    fn ty(self) -> GgmlType {
        match self {
            Fmt::Q4 => GgmlType::Q4_0,
            Fmt::Q8 => GgmlType::Q8_0,
            Fmt::Tq1 => GgmlType::TQ1_0,
            Fmt::Q3 => GgmlType::Q3_K,
        }
    }

    /// Elements per block.
    /// `Q8_K` activations and the scale after the data.
    fn k(self) -> bool {
        matches!(self, Fmt::Tq1 | Fmt::Q3)
    }

    fn qk(self) -> usize {
        if self.k() {
            256
        } else {
            32
        }
    }

    fn block_bytes(self) -> usize {
        match self {
            Fmt::Q4 => 18,
            Fmt::Q8 => 34,
            Fmt::Tq1 => 54,
            Fmt::Q3 => 110,
        }
    }

    fn data_words(self) -> usize {
        match self {
            Fmt::Q4 => Q4_0_DATA_WORDS,
            Fmt::Q8 => Q8_0_DATA_WORDS,
            Fmt::Tq1 => TQ1_0_DATA_WORDS,
            Fmt::Q3 => Q3_K_DATA_WORDS,
        }
    }

    fn repack(self, file: &[u8]) -> (Vec<u32>, Vec<u32>) {
        let n = file.len() / self.block_bytes();
        let mut scale = vec![0; n];
        let mut data = vec![0; n * self.data_words()];
        match self {
            Fmt::Q4 => q4_0(file, &mut scale, &mut data),
            Fmt::Q8 => q8_0(file, &mut scale, &mut data),
            Fmt::Tq1 => tq1_0(file, &mut scale, &mut data),
            Fmt::Q3 => q3_k(file, &mut scale, &mut data),
        }
        .unwrap();
        (scale, data)
    }

    fn random_weights(self, rows: usize, blocks: usize, rng: &mut Rng) -> Vec<u8> {
        let mut file = Vec::new();
        for _ in 0..rows * blocks {
            let scale = rng.scale().to_le_bytes();
            let data: Vec<u8> = (0..self.block_bytes() - 2)
                .map(|_| rng.next() as u8)
                .collect();
            if self.k() {
                file.extend(&data);
                file.extend(scale);
            } else {
                file.extend(scale);
                file.extend(&data);
            }
        }
        file
    }

    /// The activation blocks of `tokens` rows of floats, as the scalar
    /// backend quantizes them.
    fn quantize(self, x: &[f32]) -> Vec<u8> {
        if self.k() {
            let mut out = vec![0; x.len() / 256 * 292];
            quantize_row_q8_k(x, &mut out);
            out
        } else {
            let mut out = vec![0; x.len() / 32 * 34];
            quantize_row_q8_0(x, &mut out);
            out
        }
    }

    /// The activation buffers the kernel reads.
    fn activation_buffers(self, q: &[u8]) -> Vec<Vec<u32>> {
        if self.k() {
            let words = q
                .chunks_exact(4)
                .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
                .collect();
            return vec![words];
        }
        let n = q.len() / 34;
        let mut meta = vec![0; n * Q8_0_META_WORDS];
        let mut data = vec![0; n * Q8_0_X_WORDS];
        q8_0_activation(q, &mut meta, &mut data).unwrap();
        vec![meta, data]
    }

    /// The scalar backend's `y` for one token's activation blocks.
    fn scalar(self, rows: usize, blocks: usize, file: &[u8], q: &[u8]) -> Vec<u32> {
        let cols = blocks * self.qk();
        let w = WeightMatrix::new(self.ty(), rows, cols, file).unwrap();
        let f32s = vec![0.0; cols];
        let act = Activation {
            f32: &f32s,
            q8: (!self.k()).then_some(q),
            q8_k: self.k().then_some(q),
        };
        let mut y = vec![0.0; rows];
        Scalar.matvec(&w, &act, 0..rows, &mut y);
        y.iter().map(|v| v.to_bits()).collect()
    }
}

struct Matrix {
    fmt: Fmt,
    rows: usize,
    blocks: usize,
    /// The weight file bytes.
    file: Vec<u8>,
    /// Quantized activations, one row of blocks per token.
    q: Vec<Vec<u8>>,
}

impl Matrix {
    fn random(fmt: Fmt, rows: usize, blocks: usize, tokens: usize, seed: u64) -> Matrix {
        let mut rng = Rng(seed | 1);
        let file = fmt.random_weights(rows, blocks, &mut rng);
        let q = (0..tokens)
            .map(|_| {
                let x: Vec<f32> = (0..blocks * fmt.qk()).map(|_| rng.moderate()).collect();
                fmt.quantize(&x)
            })
            .collect();
        Matrix {
            fmt,
            rows,
            blocks,
            file,
            q,
        }
    }

    /// Sign corners and extreme scales. Each row and each activation block
    /// takes the next pattern.
    fn extremes(fmt: Fmt, tokens: usize) -> Matrix {
        let (rows, blocks) = (9, 3);
        // Largest, smallest normal, a denormal, zero, negative zero, -1, 1.
        let scales: [u16; 7] = [0x7bff, 0x0400, 0x0001, 0x0000, 0x8000, 0xbc00, 0x3c00];
        // For Q4: nibbles 0 and 15. For Q8: -128, 127, -1. For TQ1: trits.
        let bytes: [u8; 6] = [0x00, 0xff, 0x80, 0x7f, 0x0f, 0xf0];
        let mut file = Vec::new();
        for i in 0..rows * blocks {
            let scale = scales[i % scales.len()].to_le_bytes();
            // Shifted by the row, so that -128 meets -128 in one token too.
            let data = vec![bytes[(i + i / blocks) % bytes.len()]; fmt.block_bytes() - 2];
            if fmt.k() {
                file.extend(&data);
                file.extend(scale);
            } else {
                file.extend(scale);
                file.extend(&data);
            }
        }
        let q = (0..tokens)
            .map(|t| {
                let mut q = Vec::new();
                for b in 0..blocks {
                    let v: i8 = [-128, 127, -1][(t + b) % 3];
                    if fmt.k() {
                        // A d that the scalar quantizer could write, and the
                        // block's matching sums.
                        q.extend([1.0f32, -0.5, 65536.0][(t + b) % 3].to_le_bytes());
                        q.extend(std::iter::repeat_n(v as u8, 256));
                        for _ in 0..16 {
                            q.extend((16 * i16::from(v)).to_le_bytes());
                        }
                    } else {
                        q.extend(scales[(t + 2 * b) % scales.len()].to_le_bytes());
                        q.extend(std::iter::repeat_n(v as u8, 32));
                    }
                }
                q
            })
            .collect();
        Matrix {
            fmt,
            rows,
            blocks,
            file,
            q,
        }
    }

    /// A dispatch over rows `first..first + count`.
    fn case(&self, first: usize, count: usize, batch: bool) -> Case {
        let tokens = self.q.len();
        assert!(batch || tokens == 1);
        let (scale, data) = self.fmt.repack(&self.file);
        let mut y = vec![UNTOUCHED; tokens * self.rows];
        for (t, q) in self.q.iter().enumerate() {
            let all = self.fmt.scalar(self.rows, self.blocks, &self.file, q);
            let at = t * self.rows;
            y[at + first..at + first + count].copy_from_slice(&all[first..first + count]);
        }
        let mut buffers = vec![input(scale), input(data)];
        buffers.extend(
            self.fmt
                .activation_buffers(&self.q.concat())
                .into_iter()
                .map(input),
        );
        buffers.push(output(y));
        let mut scalars = vec![self.blocks as u32, first as u32, count as u32];
        if batch {
            scalars.extend([tokens as u32, self.rows as u32]);
        }
        Case {
            bench: false,
            groups: [(count as u32).div_ceil(64), 1, 1],
            data_bytes: 0,
            ops: 0,
            scalars,
            buffers,
        }
    }
}

/// Tokens one invocation of the batch kernel handles (`gen_kernels.py`): the
/// group count of the second dimension depends on it.
fn batch_groups(mut case: Case, tokens: usize, per_invocation: usize) -> Case {
    case.groups[1] = (tokens as u32).div_ceil(per_invocation as u32);
    case
}

/// A large matrix whose rows repeat, so that the file stays small. `tokens`
/// all use the same activations, which makes the output repeat too.
fn bench_case(fmt: Fmt, rows: usize, batch: Option<(usize, usize)>) -> Case {
    let blocks = 2048 / fmt.qk();
    let small = Matrix::random(fmt, PERIOD, blocks, 1, 0xbeef);
    let tokens = batch.map_or(1, |b| b.0);
    let (scale, data) = fmt.repack(&small.file);
    let y = fmt.scalar(PERIOD, blocks, &small.file, &small.q[0]);
    let mut buffers = vec![
        Buffer {
            len: rows * blocks,
            ..input(scale)
        },
        Buffer {
            len: rows * blocks * fmt.data_words(),
            ..input(data)
        },
    ];
    for words in fmt.activation_buffers(&small.q[0]) {
        buffers.push(Buffer {
            len: tokens * words.len(),
            ..input(words)
        });
    }
    buffers.push(Buffer {
        len: tokens * rows,
        ..output(y)
    });
    let mut scalars = vec![blocks as u32, 0, rows as u32];
    let mut groups = [(rows as u32).div_ceil(64), 1, 1];
    if let Some((tokens, per_invocation)) = batch {
        scalars.extend([tokens as u32, rows as u32]);
        groups[1] = (tokens as u32).div_ceil(per_invocation as u32);
    }
    let cells = (rows * blocks * fmt.qk()) as u64;
    Case {
        bench: true,
        groups,
        data_bytes: (rows * blocks * (fmt.data_words() + 1) * 4) as u64,
        ops: 2 * cells * tokens as u64,
        scalars,
        buffers,
    }
}

fn decode_file(fmt: Fmt, name: &str) {
    let blocks = if fmt == Fmt::Tq1 { 2 } else { 3 };
    let finite = Matrix::random(fmt, 67, blocks, 1, 11);
    let split = Matrix::random(fmt, 130, blocks, 1, 12);
    let edge = Matrix::extremes(fmt, 1);
    let mut cases = vec![
        finite.case(0, 67, false),
        split.case(65, 64, false),
        edge.case(0, edge.rows, false),
    ];
    for rows in [512, 2048, 8192] {
        cases.push(bench_case(fmt, rows, None));
    }
    check(name, &cases);
}

/// `per` is the tokens per invocation of the kernels that read the file; the
/// plain and `DP2ACC` TQ1 kernels differ, so they have their own files.
fn batch_file(fmt: Fmt, name: &str, per: usize) {
    let blocks = if fmt == Fmt::Tq1 { 2 } else { 3 };
    let mut cases = Vec::new();
    // Six tokens: not a multiple of four.
    let finite = Matrix::random(fmt, 67, blocks, 6, 21);
    cases.push(batch_groups(finite.case(0, 67, true), 6, per));
    let one = Matrix::random(fmt, 5, blocks, 1, 22);
    cases.push(batch_groups(one.case(0, 5, true), 1, per));
    let split = Matrix::random(fmt, 130, blocks, 3, 23);
    cases.push(batch_groups(split.case(65, 64, true), 3, per));
    let edge = Matrix::extremes(fmt, 5);
    cases.push(batch_groups(edge.case(0, edge.rows, true), 5, per));
    for rows in [256, 1024, 4096] {
        cases.push(bench_case(fmt, rows, Some((16, per))));
    }
    check(name, &cases);
}

#[test]
fn q4_0_vectors() {
    decode_file(Fmt::Q4, "gemv_q4_0");
    batch_file(Fmt::Q4, "gemm_q4_0", 4);
}

#[test]
fn q8_0_vectors() {
    decode_file(Fmt::Q8, "gemv_q8_0");
    batch_file(Fmt::Q8, "gemm_q8_0", 4);
}

#[test]
fn tq1_0_vectors() {
    decode_file(Fmt::Tq1, "gemv_tq1_0");
    batch_file(Fmt::Tq1, "gemm_tq1_0_i32", 1);
    batch_file(Fmt::Tq1, "gemm_tq1_0_dp2", 2);
}

// ---- variants of the matrix kernels -----------------------------------------

/// How a variant lays out the weights (`gen_kernels.py` `VARIANTS`).
#[derive(Clone, Copy)]
struct Layout {
    /// Rows side by side.
    r: usize,
    two_bit: bool,
    /// The kernel only loads: its words are an xor of everything it read.
    load: bool,
    /// Fibers of one workgroup.
    local: usize,
}

/// Scale and data buffers in the variant's layout.
fn layout_buffers(m: &Matrix, v: Layout) -> (Vec<u32>, Vec<u32>) {
    let n = m.file.len() / m.fmt.block_bytes();
    let (scale, data, unit, per_row) = if v.two_bit {
        let (mut scale, mut data) = (vec![0; n], vec![0; n * T2_DATA_WORDS]);
        t2(&m.file, &mut scale, &mut data).unwrap();
        (scale, data, 4, m.blocks * 4)
    } else {
        let (scale, data) = m.fmt.repack(&m.file);
        let words = m.fmt.data_words();
        // TQ1 data is 13 words a block and is only used with one row.
        let unit = match m.fmt {
            Fmt::Tq1 => words,
            Fmt::Q3 => 1,
            _ => 4,
        };
        (scale, data, unit, m.blocks * (words / unit))
    };
    let mut s = vec![0; interleaved_len(1, m.rows, m.blocks, v.r).unwrap()];
    interleave_rows(&scale, 1, m.rows, m.blocks, v.r, &mut s).unwrap();
    let mut d = vec![0; interleaved_len(unit, m.rows, per_row, v.r).unwrap()];
    interleave_rows(&data, unit, m.rows, per_row, v.r, &mut d).unwrap();
    (s, d)
}

/// What a load-only kernel writes for row `row` of a one-token matrix.
fn load_word(m: &Matrix, v: Layout, row: usize) -> u32 {
    let (scale, data) = layout_buffers(m, Layout { r: 1, ..v });
    let per = data.len() / scale.len();
    let act: Vec<Vec<u32>> = m.fmt.activation_buffers(&m.q[0]);
    let mut acc = 0;
    for b in 0..m.blocks {
        let at = row * m.blocks + b;
        acc ^= scale[at];
        acc = data[at * per..(at + 1) * per]
            .iter()
            .fold(acc, |a, &w| a ^ w);
        for words in &act {
            let n = words.len() / m.blocks;
            acc = words[b * n..(b + 1) * n].iter().fold(acc, |a, &w| a ^ w);
        }
    }
    acc
}

fn variant_case(m: &Matrix, v: Layout, first: usize, count: usize, batch: Option<usize>) -> Case {
    let tokens = m.q.len();
    assert!(batch.is_some() || tokens == 1);
    assert!(first.is_multiple_of(v.r));
    let (scale, data) = layout_buffers(m, v);
    let mut y = vec![UNTOUCHED; tokens * m.rows];
    for (t, q) in m.q.iter().enumerate() {
        let all = if v.load {
            (0..m.rows).map(|r| load_word(m, v, r)).collect()
        } else {
            m.fmt.scalar(m.rows, m.blocks, &m.file, q)
        };
        let at = t * m.rows;
        y[at + first..at + first + count].copy_from_slice(&all[first..first + count]);
    }
    let mut buffers = vec![input(scale), input(data)];
    let q = m.q.concat();
    buffers.extend(m.fmt.activation_buffers(&q).into_iter().map(input));
    buffers.push(output(y));
    let mut scalars = vec![m.blocks as u32, first as u32, count as u32];
    let mut groups = [count.div_ceil(v.r).div_ceil(v.local) as u32, 1, 1];
    if let Some(per) = batch {
        scalars.extend([tokens as u32, m.rows as u32]);
        groups[1] = (tokens as u32).div_ceil(per as u32);
    }
    Case {
        bench: false,
        groups,
        data_bytes: 0,
        ops: 0,
        scalars,
        buffers,
    }
}

/// The vector file of one variant: a row count that is no multiple of `r`, a
/// range inside a matrix, sign and scale corners, and many blocks (more than a
/// tile of the shared-memory kernels).
fn variant_file(name: &str, fmt: Fmt, v: Layout, per: Option<usize>) {
    let blocks = if fmt.k() { 2 } else { 3 };
    // Past one tile of the shared-memory kernels.
    let long = if fmt.k() { 35 } else { 70 };
    let tokens = |n: usize| if per.is_some() { n } else { 1 };
    let finite = Matrix::random(fmt, 67, blocks, tokens(6), 31);
    let split = Matrix::random(fmt, 130, blocks, tokens(3), 32);
    let edge = Matrix::extremes(fmt, tokens(5));
    let tiles = Matrix::random(fmt, 5, long, tokens(2), 33);
    let cases = [
        variant_case(&finite, v, 0, 67, per),
        variant_case(&split, v, 64, 66, per),
        variant_case(&edge, v, 0, edge.rows, per),
        variant_case(&tiles, v, 0, 5, per),
    ];
    check(name, &cases);
}

#[test]
fn variant_vectors() {
    let rows = |r| Layout {
        r,
        two_bit: false,
        load: false,
        local: 64,
    };
    let two_bit = |r| Layout {
        r,
        two_bit: true,
        load: false,
        local: 64,
    };
    let wide = |v: Layout| Layout { local: 128, ..v };
    let load = |v: Layout| Layout { load: true, ..v };
    variant_file("gemv_q4r4", Fmt::Q4, rows(4), None);
    variant_file("gemm_q4r4", Fmt::Q4, rows(4), Some(2));
    variant_file("gemv_q4r4s", Fmt::Q4, rows(4), None);
    variant_file("gemv_q8r4", Fmt::Q8, rows(4), None);
    variant_file("gemm_q8r4", Fmt::Q8, rows(4), Some(2));
    for r in [1, 2, 4] {
        variant_file(&format!("gemv_t2r{r}"), Fmt::Tq1, two_bit(r), None);
    }
    variant_file("gemv_t2r4s", Fmt::Tq1, two_bit(4), None);
    for (r, per) in [(1, 4), (2, 4), (4, 2)] {
        variant_file(&format!("gemm_t2r{r}"), Fmt::Tq1, two_bit(r), Some(per));
    }
    variant_file("gemv_q4_load", Fmt::Q4, load(rows(1)), None);
    variant_file("gemv_q4r4_load", Fmt::Q4, load(rows(4)), None);
    variant_file("gemv_tq1_load", Fmt::Tq1, load(rows(1)), None);
    variant_file("gemv_t2r4_load", Fmt::Tq1, load(two_bit(4)), None);
    // The texel buffer kernels: the same layouts and words as their twins.
    variant_file("gemv_q4r1_tex", Fmt::Q4, rows(1), None);
    variant_file("gemv_q4r4s_tex", Fmt::Q4, rows(4), None);
    variant_file("gemv_t2r4_tex", Fmt::Tq1, two_bit(4), None);
    variant_file("gemv_t2r4s_tex", Fmt::Tq1, two_bit(4), None);
    variant_file("gemm_t2r2_tex", Fmt::Tq1, two_bit(2), Some(4));
    variant_file("gemm_t2r4_tex", Fmt::Tq1, two_bit(4), Some(2));
    variant_file("gemv_t2r4_tex_load", Fmt::Tq1, load(two_bit(4)), None);
    // Four rows and four tokens, shared activations, 128-wide workgroups.
    for name in [
        "gemm_t2r4t4",
        "gemm_t2r4t4s",
        "gemm_t2r4t4_tex",
        "gemm_t2r4t4s_tex",
    ] {
        variant_file(name, Fmt::Tq1, two_bit(4), Some(4));
    }
    variant_file("gemm_t2r4t4sw_tex", Fmt::Tq1, wide(two_bit(4)), Some(4));
    variant_file("gemv_t2r4sw_tex", Fmt::Tq1, wide(two_bit(4)), None);
}

/// The output head's kernels, one token and a batch: the cases of the other
/// variants, the head's 20 blocks and a large repeating matrix to time.
#[test]
fn q3_k_vectors() {
    let v = Layout {
        r: 4,
        two_bit: false,
        load: false,
        local: 64,
    };
    for (name, per) in [("gemv_q3kr4_tex", None), ("gemm_q3kr4_tex", Some(1))] {
        let tokens = |n: usize| if per.is_some() { n } else { 1 };
        let finite = Matrix::random(Fmt::Q3, 67, 2, tokens(6), 41);
        let split = Matrix::random(Fmt::Q3, 130, 2, tokens(3), 42);
        let edge = Matrix::extremes(Fmt::Q3, tokens(5));
        // Two tiles of the shared activations, and the head's own width.
        let tiles = Matrix::random(Fmt::Q3, 9, 35, tokens(2), 43);
        let head = Matrix::random(Fmt::Q3, 133, 20, 1, 44);
        let mut cases = vec![
            variant_case(&finite, v, 0, 67, per),
            variant_case(&split, v, 64, 66, per),
            variant_case(&edge, v, 0, edge.rows, per),
            variant_case(&tiles, v, 0, 9, per),
            variant_case(&head, v, 4, 129, per),
        ];
        if per.is_none() {
            for rows in [512, 4096, 16384] {
                cases.push(head_bench(v, rows));
            }
        }
        check(name, &cases);
    }
}

/// `rows` rows of the head's width that repeat every [`PERIOD`].
fn head_bench(v: Layout, rows: usize) -> Case {
    let blocks = 20;
    let small = Matrix::random(Fmt::Q3, PERIOD, blocks, 1, 0xbeef);
    let (scale, data) = layout_buffers(&small, v);
    let y = Fmt::Q3.scalar(PERIOD, blocks, &small.file, &small.q[0]);
    let mut buffers = vec![
        Buffer {
            len: rows * blocks,
            ..input(scale)
        },
        Buffer {
            len: rows * blocks * Q3_K_DATA_WORDS,
            ..input(data)
        },
    ];
    for words in Fmt::Q3.activation_buffers(&small.q[0]) {
        buffers.push(input(words));
    }
    buffers.push(Buffer {
        len: rows,
        ..output(y)
    });
    Case {
        bench: true,
        groups: [(rows as u32).div_ceil(4).div_ceil(64), 1, 1],
        data_bytes: (rows * blocks * (Q3_K_DATA_WORDS + 1) * 4) as u64,
        ops: 2 * (rows * blocks * 256) as u64,
        scalars: vec![blocks as u32, 0, rows as u32],
        buffers,
    }
}

/// `q3_k` keeps every quant and scale where its documentation says, against the
/// CPU's decoders, over all values of every byte.
#[test]
fn q3_k_layout() {
    let mut rng = Rng(7);
    for round in 0..200u32 {
        let block: Vec<u8> = (0..110)
            .map(|i| match round {
                // Every byte value, at every place over the rounds.
                0..128 => (i + round * 2) as u8,
                _ => rng.next() as u8,
            })
            .collect();
        let (mut scale, mut data) = ([0], [0; Q3_K_DATA_WORDS]);
        q3_k(&block, &mut scale, &mut data).unwrap();
        let d = u16::from_le_bytes([block[108], block[109]]);
        assert_eq!(scale[0], compute::f16::f16_to_f32(d).to_bits());
        let quants = compute::q3_k_quants(&block);
        let mut seen = [false; 256];
        for g in 0..16 {
            for s in 0..4 {
                for j in 0..4 {
                    let n = 16 * g + 4 * (s / 2) + s % 2 + 8 * (j % 2) + 2 * (j / 2);
                    let low = (data[g] >> (8 * j + 2 * s)) & 3;
                    let high = (data[16 + g / 2] >> (8 * j + 4 * (g % 2) + s)) & 1;
                    assert_eq!((low | (high << 2)) as i8 - 4, quants[n], "{round} {n}");
                    assert!(!std::mem::replace(&mut seen[n], true));
                }
            }
        }
        assert!(seen.iter().all(|&s| s));
        let bytes: Vec<u8> = data[24..].iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(bytes, block[96..108]);
    }
}

/// The 2-bit layout and the row interleaving put every word where the module
/// documentation says.
#[test]
fn two_bit_and_interleaved_layouts() {
    let mut rng = Rng(5);
    let file = Fmt::Tq1.random_weights(3, 2, &mut rng);
    let (mut scale, mut data) = (vec![0; 6], vec![0; 6 * T2_DATA_WORDS]);
    t2(&file, &mut scale, &mut data).unwrap();
    for (i, block) in file.chunks_exact(54).enumerate() {
        let trits = compute::tq1_0_trits(block);
        for (n, &t) in trits.iter().enumerate() {
            let word = data[i * T2_DATA_WORDS + n / 16];
            let pair = (word >> (8 * (n % 4) + 2 * (n / 4 % 4))) & 3;
            assert_eq!(pair as i32 - 1, i32::from(t), "block {i} weight {n}");
        }
        assert_eq!(scale[i], Fmt::Tq1.repack(&file).0[i]);
    }
    // Five rows of two chunks of two words, four side by side.
    let src: Vec<u32> = (0..20).collect();
    let mut out = vec![9; interleaved_len(2, 5, 2, 4).unwrap()];
    interleave_rows(&src, 2, 5, 2, 4, &mut out).unwrap();
    assert_eq!(out.len(), 32);
    assert_eq!(out[..8], [0, 1, 4, 5, 8, 9, 12, 13]);
    assert_eq!(out[16..24], [16, 17, 0, 0, 0, 0, 0, 0]);
    interleave_rows(&src, 2, 5, 2, 1, &mut out[..20]).unwrap();
    assert_eq!(out[..20], src[..]);
    assert!(interleave_rows(&src, 2, 5, 2, 4, &mut out[..31]).is_err());
    assert!(interleaved_len(2, 5, 2, 0).is_err());
    assert!(interleaved_len(16, usize::MAX, 1, 4).is_err());
}

/// The layouts keep every byte, and the activation sums are right.
#[test]
fn repacking_keeps_the_blocks() {
    let mut rng = Rng(99);
    for fmt in [Fmt::Q4, Fmt::Q8, Fmt::Tq1] {
        let file = fmt.random_weights(3, 5, &mut rng);
        let (scale, data) = fmt.repack(&file);
        for (i, block) in file.chunks_exact(fmt.block_bytes()).enumerate() {
            let n = fmt.data_words();
            let mut bytes: Vec<u8> = data[i * n..(i + 1) * n]
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect();
            bytes.truncate(fmt.block_bytes() - 2);
            if fmt == Fmt::Q8 {
                bytes.iter_mut().for_each(|b| *b ^= 0x80);
            }
            let (original, at) = if fmt == Fmt::Tq1 {
                (&block[..52], 52)
            } else {
                (&block[2..], 0)
            };
            assert_eq!(bytes, original);
            let f16 = u16::from_le_bytes([block[at], block[at + 1]]);
            assert_eq!(scale[i], compute::f16::f16_to_f32(f16).to_bits());
        }
    }
    let x: Vec<f32> = (0..64).map(|_| rng.moderate()).collect();
    let q = Fmt::Q8.quantize(&x);
    let buffers = Fmt::Q8.activation_buffers(&q);
    for (b, block) in q.chunks_exact(34).enumerate() {
        let sum: i32 = block[2..].iter().map(|&v| i32::from(v as i8)).sum();
        assert_eq!(buffers[0][2 * b + 1] as i32, sum);
    }
}

/// The DP2ACC forms bias one operand to unsigned and take the bias off again.
/// Over every extreme block: the same sum as plain signed arithmetic, and no
/// intermediate leaves the bound given in the crate documentation. A row adds
/// these sums as `f32`, so its length does not enter.
#[test]
fn biased_sums_match_plain_and_cannot_overflow() {
    // Terms per block, the bias, the weight values, the documented bound.
    let cases = |n: i32, bias: i32, values: &[i32], bound: i32| {
        for &w in values {
            for x in [-128, -127, -1, 0, 1, 127] {
                let stored = w + bias;
                assert!((0..=255).contains(&stored));
                // Partial sums are monotonic, so the last is the largest.
                let biased = (0..n).try_fold(0i32, |s, _| s.checked_add(x * stored));
                let correction = (0..n)
                    .try_fold(0i32, |s, _| s.checked_add(x))
                    .and_then(|sum| sum.checked_mul(bias));
                let (biased, correction) = (biased.unwrap(), correction.unwrap());
                assert!(biased.abs() <= bound && correction.abs() <= bound);
                assert_eq!(biased - correction, n * w * x, "w {w} x {x}");
            }
        }
        assert!(bound < 1 << 24);
    };
    // Q8_0, Q4_0 (nibble minus 8), TQ1_0 (trit).
    cases(32, 128, &[-128, -127, -1, 0, 1, 127], 32 * 128 * 255);
    cases(32, 8, &[-8, -1, 0, 1, 7], 32 * 128 * 15);
    cases(256, 1, &[-1, 0, 1], 256 * 128 * 2);
}

#[test]
fn bad_lengths_are_refused() {
    let (mut s, mut d) = ([0; 1], [0; 4]);
    assert_eq!(q4_0(&[0; 17], &mut s, &mut d), Err(RepackError::Input));
    assert_eq!(q4_0(&[0; 36], &mut s, &mut d), Err(RepackError::Output));
    assert_eq!(
        q4_0(&[0; 18], &mut s, &mut d[..3]),
        Err(RepackError::Output)
    );
    assert_eq!(q4_0(&[0; 18], &mut s, &mut d), Ok(()));
    assert_eq!(q8_0(&[0; 34], &mut s, &mut d), Err(RepackError::Output));
    assert_eq!(tq1_0(&[0; 54], &mut s, &mut d), Err(RepackError::Output));
    assert_eq!(
        q8_0_activation(&[0; 34], &mut [0; 2], &mut [0; 7]),
        Err(RepackError::Output)
    );
}

/// The weight-window kernel: row `r` takes the weights of row
/// `((r / 4) & mask) * 4 + r % 4`, so its word is that row's.
#[test]
fn window_vectors() {
    let v = Layout {
        r: 4,
        two_bit: true,
        load: false,
        local: 64,
    };
    let mut cases = Vec::new();
    for (seed, rows, blocks) in [(41, 67, 2), (42, 130, 35)] {
        let m = Matrix::random(Fmt::Tq1, rows, blocks, 1, seed);
        let all = m.fmt.scalar(m.rows, m.blocks, &m.file, &m.q[0]);
        for mask in [0u32, 3, u32::MAX] {
            let mut case = variant_case(&m, v, 0, rows, None);
            case.scalars.push(mask);
            let y: Vec<u32> = (0..rows)
                .map(|r| all[(((r / 4) as u32 & mask) as usize) * 4 + r % 4])
                .collect();
            *case.buffers.last_mut().expect("an output") = output(y);
            cases.push(case);
        }
    }
    check("gemv_t2r4m_tex", &cases);
}

/// The stream kernels: fiber `i` xors the `per` vec4s at `i * pitch + t *
/// step`, each wrapped by `mask`.
#[test]
fn stream_vectors() {
    let mut rng = Rng(0x7a31_55c2_9d04_1e6b);
    let data: Vec<u32> = (0..4096 * 4).map(|_| rng.next()).collect();
    let cases: Vec<Case> = [
        // One front, then a run for each fiber; the last two wrap.
        (64u32, 64u32, 4095u32, 1u32, 64u32),
        (128, 32, 255, 1, 128),
        (192, 16, 4095, 16, 1),
        (64, 8, 63, 40, 1),
    ]
    .into_iter()
    .map(|(fibers, per, mask, pitch, step)| {
        let y: Vec<u32> = (0..fibers)
            .map(|i| {
                (0..per)
                    .flat_map(|t| {
                        data[((i * pitch + t * step) & mask) as usize * 4..][..4].to_vec()
                    })
                    .fold(0, |a, w| a ^ w)
            })
            .collect();
        Case {
            bench: false,
            groups: [fibers / 64, 1, 1],
            data_bytes: 0,
            ops: 0,
            scalars: vec![per, mask, pitch, step],
            buffers: vec![input(data.clone()), output(y)],
        }
    })
    .collect();
    check("stream_ldg", &cases);
    check("stream_tex", &cases);
}

/// The group kernel: several workgroups of 64 row groups, the last one partial,
/// and more than one activation tile.
#[test]
fn group_vectors() {
    let v = Layout {
        r: 4,
        two_bit: true,
        load: false,
        local: 64,
    };
    let big = Matrix::random(Fmt::Tq1, 610, 35, 1, 43);
    let small = Matrix::random(Fmt::Tq1, 67, 2, 1, 44);
    check(
        "gemv_t2r4g_tex",
        &[
            variant_case(&big, v, 0, 610, None),
            variant_case(&big, v, 256, 100, None),
            variant_case(&small, v, 0, 67, None),
        ],
    );
}
