//! `kgsl-run variants`: each way of loading the weights, timed on the matrix
//! shapes of SmolLM2 and TinyLlama (`Q4_0`, `Q8_0`) and Loyal (ternary), at 1,
//! 4, 16 and 64 tokens. Rates are G weight-tokens/s, each weight counted once,
//! from the GPU's counter. Synthetic weights; sampled output words are checked
//! against a reference computed here.
//! `docs/phase26/GPU-KERNEL-OPTIMIZATION.md`.

use std::time::{Duration, Instant};

use kgsl::gpu::{Job, Memory, MAX_WORDS};

use crate::gpu::{load, Device, Loaded, Runner};
use crate::shapes;
use crate::table::{Entry, Rng, TABLE};

/// Fibers of one workgroup, unless a variant says otherwise.
const LOCAL: usize = 64;
/// Weights x tokens of one dispatch, as `gpu-offload` splits.
const DISPATCH_WORK: u64 = 1 << 27;
/// Dispatches of one submission.
const PER_IB: usize = 4;
/// The GPU's counter rate (Mesa `tu_device.cc`, MIT).
const TICK_HZ: f64 = 19_200_000.0;
/// Output words checked per measurement.
const SAMPLES: usize = 8;
/// Distinct weight blocks; a matrix repeats them.
const DISTINCT: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Q4,
    Q8,
    /// `TQ1_0` weights: 13 words a block, or the 2-bit layout.
    Ternary,
}

impl Format {
    pub(crate) fn block(self) -> usize {
        match self {
            Format::Ternary => 256,
            _ => 32,
        }
    }

    fn block_bytes(self) -> usize {
        match self {
            Format::Q4 => compute::Q4_0_BLOCK_BYTES,
            Format::Q8 => compute::Q8_0_BLOCK_BYTES,
            Format::Ternary => compute::TQ1_0_BLOCK_BYTES,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Matrix {
    pub name: &'static str,
    pub format: Format,
    pub rows: usize,
    pub cols: usize,
}

const fn matrix(name: &'static str, format: Format, rows: usize, cols: usize) -> Matrix {
    Matrix {
        name,
        format,
        rows,
        cols,
    }
}

/// `ffn_down` of SmolLM2 135M and TinyLlama 1.1B, and `ffn_down` and
/// `ffn_gate` of Loyal.
pub const PHONE: [Matrix; 6] = [
    matrix("smol-ffn_down", Format::Q4, 576, 1536),
    matrix("tiny-ffn_down", Format::Q4, 2048, 5632),
    matrix("smol-ffn_down", Format::Q8, 576, 1536),
    matrix("tiny-ffn_down", Format::Q8, 2048, 5632),
    matrix("loyal-ffn_down", Format::Ternary, 5120, 17408),
    matrix("loyal-ffn_gate", Format::Ternary, 17408, 5120),
];

/// One kernel: what it reads and how much one invocation computes.
#[derive(Debug, Clone, Copy)]
pub struct Variant {
    pub kernel: &'static str,
    pub format: Format,
    /// Rows of one invocation, from a row-interleaved layout.
    pub r: usize,
    pub two_bit: bool,
    /// Tokens one invocation of a batch kernel computes; 0: one token only.
    pub per: usize,
    /// The kernel only loads: an xor of every word it read.
    pub load: bool,
    /// Fibers of one workgroup.
    pub local: usize,
}

const fn v(kernel: &'static str, format: Format, r: usize, per: usize) -> Variant {
    Variant {
        kernel,
        format,
        r,
        two_bit: false,
        per,
        load: false,
        local: LOCAL,
    }
}

const fn wide(base: Variant) -> Variant {
    Variant { local: 128, ..base }
}

const fn t2(kernel: &'static str, r: usize, per: usize) -> Variant {
    Variant {
        two_bit: true,
        ..v(kernel, Format::Ternary, r, per)
    }
}

const fn loads(base: Variant) -> Variant {
    Variant { load: true, ..base }
}

/// In the order they are run: for each format, the current kernel first.
/// Dropped after GPU session 9: four-row `Q8_0`, one-row 2-bit, the
/// `TQ1_0` load-only kernel and `gemv_t2r4_load` (its loads run one by one).
pub const VARIANTS: [Variant; 30] = [
    v("gemv_q4_0_dp2", Format::Q4, 1, 0),
    v("gemv_q4r1_tex_dp2", Format::Q4, 1, 0),
    v("gemv_q4r4_dp2", Format::Q4, 4, 0),
    v("gemv_q4r4s_dp2", Format::Q4, 4, 0),
    v("gemv_q4r4s_tex_dp2", Format::Q4, 4, 0),
    loads(v("gemv_q4_load", Format::Q4, 1, 0)),
    loads(v("gemv_q4r4_load", Format::Q4, 4, 0)),
    v("gemm_q4_0_dp2", Format::Q4, 1, 4),
    v("gemm_q4r4_dp2", Format::Q4, 4, 2),
    v("gemv_q8_0_dp2", Format::Q8, 1, 0),
    v("gemm_q8_0_dp2", Format::Q8, 1, 4),
    // Ternary, in the phone's order: the current kernels as reference, then
    // texel loads, then global loads.
    v("gemv_tq1_0_dp2", Format::Ternary, 1, 0),
    v("gemm_tq1_0_dp2", Format::Ternary, 1, 2),
    t2("gemv_t2r4s_tex_dp2", 4, 0),
    t2("gemv_t2r4_tex_dp2", 4, 0),
    wide(t2("gemv_t2r4sw_tex_dp2", 4, 0)),
    loads(t2("gemv_t2r4_tex_load", 4, 0)),
    t2("gemm_t2r4_tex_dp2", 4, 2),
    t2("gemm_t2r4t4_tex_dp2", 4, 4),
    t2("gemm_t2r4t4s_tex_dp2", 4, 4),
    wide(t2("gemm_t2r4t4sw_tex_dp2", 4, 4)),
    t2("gemv_t2r4_dp2", 4, 0),
    t2("gemv_t2r4s_dp2", 4, 0),
    t2("gemm_t2r4_dp2", 4, 2),
    t2("gemm_t2r4t4_dp2", 4, 4),
    t2("gemm_t2r4t4s_dp2", 4, 4),
    // Not in the phone plan: other row counts.
    t2("gemv_t2r2_dp2", 2, 0),
    t2("gemm_t2r2_dp2", 2, 4),
    t2("gemm_t2r2_tex_dp2", 2, 4),
    // Again: a change of clock or heat during the run shows here.
    v("gemv_tq1_0_dp2", Format::Ternary, 1, 0),
];

/// Repeats of one measurement; the slowest and the median are printed.
const REPEATS: usize = 3;
/// Four-row `Q4_0` loses on matrices with fewer rows than this (session 9).
const FOUR_ROW_MIN: usize = 1024;

pub struct Plan {
    pub matrices: Vec<Matrix>,
    pub variants: Vec<Variant>,
    pub tokens: Vec<usize>,
    /// Run a repeat until the GPU has been busy this long.
    pub busy: Duration,
    pub reps: usize,
    /// No measurement is started after this.
    pub limit: Duration,
}

/// Ternary only since GPU session 10 (the CPU is faster for `Q4_0` and
/// `Q8_0`), and only layouts with four rows side by side, so that one copy of
/// the weights serves prefill and decode.
pub fn phone_plan() -> Plan {
    let ternary = |m: &&Matrix| m.format == Format::Ternary;
    let by_four = |v: &&Variant| v.format == Format::Ternary && (!v.two_bit || v.r == 4);
    Plan {
        matrices: PHONE.iter().filter(ternary).copied().collect(),
        variants: VARIANTS.iter().filter(by_four).copied().collect(),
        tokens: vec![1, 4, 16, 64],
        busy: Duration::from_millis(25),
        reps: 15,
        limit: Duration::from_secs(50),
    }
}

/// Weights of one matrix as file blocks; block `b` of row `r` is number
/// `(r * blocks + b) % distinct`.
pub struct Weights {
    pub file: Vec<u8>,
    pub distinct: usize,
}

impl Weights {
    pub fn new(format: Format, blocks: usize, rng: &mut Rng) -> Weights {
        let distinct = blocks.min(DISTINCT);
        let size = format.block_bytes();
        let mut file = Vec::with_capacity(distinct * size);
        for _ in 0..distinct {
            // A binary16 in [2^-7, 2^-6).
            let d = (0x2000u16 | (rng.next() as u16 & 0x3ff)).to_le_bytes();
            let at = file.len();
            if format != Format::Ternary {
                file.extend_from_slice(&d);
            }
            let data = at + size - if format == Format::Ternary { 2 } else { 0 };
            while file.len() < data {
                file.extend_from_slice(&rng.next().to_le_bytes());
            }
            file.truncate(data);
            if format == Format::Ternary {
                file.extend_from_slice(&d);
            }
        }
        Weights { file, distinct }
    }

    fn block(&self, format: Format, at: usize) -> &[u8] {
        let size = format.block_bytes();
        &self.file[at % self.distinct * size..][..size]
    }

    /// The scale and data buffers of a `rows` x `blocks` matrix in the
    /// variant's layout.
    pub fn buffers(
        &self,
        v: Variant,
        rows: usize,
        blocks: usize,
    ) -> Result<(Vec<u32>, Vec<u32>), String> {
        let err = |e| format!("{}: repack: {e:?}", v.kernel);
        let n = self.distinct;
        let words = match (v.format, v.two_bit) {
            (Format::Q4, _) => adreno_repack::Q4_0_DATA_WORDS,
            (Format::Q8, _) => adreno_repack::Q8_0_DATA_WORDS,
            (Format::Ternary, true) => adreno_repack::T2_DATA_WORDS,
            (Format::Ternary, false) => adreno_repack::TQ1_0_DATA_WORDS,
        };
        let (mut scale, mut data) = (vec![0; n], vec![0; n * words]);
        match (v.format, v.two_bit) {
            (Format::Q4, _) => adreno_repack::q4_0(&self.file, &mut scale, &mut data),
            (Format::Q8, _) => adreno_repack::q8_0(&self.file, &mut scale, &mut data),
            (Format::Ternary, true) => adreno_repack::t2(&self.file, &mut scale, &mut data),
            (Format::Ternary, false) => adreno_repack::tq1_0(&self.file, &mut scale, &mut data),
        }
        .map_err(err)?;
        let all = rows * blocks;
        let repeat = |from: &[u32], len: usize| -> Vec<u32> {
            from.iter().copied().cycle().take(len).collect()
        };
        let (scale, data) = (repeat(&scale, all), repeat(&data, all * words));
        // The 13-word blocks are only ever used with one row.
        let unit = if words == adreno_repack::TQ1_0_DATA_WORDS {
            words
        } else {
            4
        };
        let per_row = blocks * (words / unit);
        let len = |unit, per_row| adreno_repack::interleaved_len(unit, rows, per_row, v.r);
        let mut s = vec![0; len(1, blocks).map_err(err)?];
        adreno_repack::interleave_rows(&scale, 1, rows, blocks, v.r, &mut s).map_err(err)?;
        let mut d = vec![0; len(unit, per_row).map_err(err)?];
        adreno_repack::interleave_rows(&data, unit, rows, per_row, v.r, &mut d).map_err(err)?;
        Ok((s, d))
    }
}

/// Words of one activation block in each activation buffer.
fn activation_words(format: Format) -> &'static [usize] {
    if format == Format::Ternary {
        &[adreno_repack::Q8_K_WORDS]
    } else {
        &[adreno_repack::Q8_0_META_WORDS, adreno_repack::Q8_0_X_WORDS]
    }
}

/// The activations of `tokens` tokens: the buffers after the weights, in the
/// kernels' parameter order.
pub fn activations(format: Format, tokens: usize, blocks: usize, rng: &mut Rng) -> Vec<Vec<u32>> {
    let n = tokens * blocks;
    let d = |rng: &mut Rng| (0.5 + (rng.next() % 1000) as f32 / 2000.0).to_bits();
    if format == Format::Ternary {
        let k = adreno_repack::Q8_K_WORDS;
        let mut x: Vec<u32> = (0..n * k)
            .map(|i| {
                if i % k == 0 {
                    d(rng)
                } else {
                    rng.next() & 0x7f7f_7f7f
                }
            })
            .collect();
        shapes::fill_sums(&mut x);
        return vec![x];
    }
    let data: Vec<u32> = (0..n * adreno_repack::Q8_0_X_WORDS)
        .map(|_| rng.next())
        .collect();
    let meta = data
        .chunks_exact(adreno_repack::Q8_0_X_WORDS)
        .flat_map(|block| {
            let sum: i32 = block
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .map(|b| i32::from(b as i8))
                .sum();
            [d(rng), sum as u32]
        })
        .collect();
    vec![meta, data]
}

/// `y[t][r]`: what `backends/scalar` computes, or for a load-only kernel the
/// xor of every word it reads.
pub fn expected(
    v: Variant,
    w: &Weights,
    x: &[Vec<u32>],
    buffers: (&[u32], &[u32]),
    blocks: usize,
    t: usize,
    r: usize,
) -> u32 {
    if v.load {
        let (scale, data) = buffers;
        // The block's place in the row-interleaved buffers.
        let chunk = |b: usize| (r / v.r * blocks + b) * v.r + r % v.r;
        let mut acc = 0;
        for b in 0..blocks {
            acc ^= scale[chunk(b)];
            if v.format == Format::Ternary && !v.two_bit {
                let n = adreno_repack::TQ1_0_DATA_WORDS;
                acc = data[chunk(b) * n..][..n].iter().fold(acc, |a, &w| a ^ w);
            } else {
                let chunks = if v.two_bit {
                    4
                } else if v.format == Format::Q8 {
                    2
                } else {
                    1
                };
                for c in 0..chunks {
                    let at = ((r / v.r * blocks * chunks) + b * chunks + c) * v.r + r % v.r;
                    acc = data[at * 4..][..4].iter().fold(acc, |a, &w| a ^ w);
                }
            }
            // Token 0's activations: the block in each buffer.
            for (words, &per) in x.iter().zip(activation_words(v.format)) {
                acc = words[b * per..][..per].iter().fold(acc, |a, &w| a ^ w);
            }
        }
        return acc;
    }
    if v.format == Format::Ternary {
        return shapes::tq1_reference(&w.file, &x[0], blocks, t, r);
    }
    let (meta, data) = (&x[0], &x[1]);
    let mut acc = 0.0f32;
    for b in 0..blocks {
        let block = w.block(v.format, r * blocks + b);
        let d_w = compute::f16::f16_to_f32(u16::from_le_bytes([block[0], block[1]]));
        let at = t * blocks + b;
        let xs = &data[at * 8..][..8];
        let sum: i32 = (0..32)
            .map(|i| {
                let q = if v.format == Format::Q4 {
                    // Weights 0..16 are the low nibbles, 16..32 the high ones.
                    let byte = block[2 + i % 16];
                    i32::from(if i < 16 { byte & 15 } else { byte >> 4 }) - 8
                } else {
                    i32::from(block[2 + i] as i8)
                };
                q * i32::from((xs[i / 4] >> (8 * (i % 4))) as i8)
            })
            .sum();
        acc += sum as f32 * (d_w * f32::from_bits(meta[at * 2]));
    }
    acc.to_bits()
}

/// Scalars, groups and first row of one dispatch.
type Part = (Vec<u32>, [u32; 3]);

/// The dispatches of `tokens` tokens: rows split at multiples of a workgroup.
pub fn dispatches(v: Variant, m: &Matrix, tokens: usize) -> Vec<Part> {
    let blocks = m.cols / m.format.block();
    let step_rows = v.local * v.r;
    let row_work = (m.cols * tokens) as u64;
    let step = ((DISPATCH_WORK / row_work) as usize / step_rows * step_rows).max(step_rows);
    (0..m.rows)
        .step_by(step)
        .map(|first| {
            let count = step.min(m.rows - first);
            let mut scalars = vec![blocks as u32, first as u32, count as u32];
            let mut groups = [count.div_ceil(v.r).div_ceil(v.local) as u32, 1, 1];
            if tokens > 1 {
                scalars.extend([tokens as u32, m.rows as u32]);
                groups[1] = tokens.div_ceil(v.per) as u32;
            }
            (scalars, groups)
        })
        .collect()
}

/// Whether the variant runs this shape and token count.
pub fn runs(v: Variant, m: &Matrix, tokens: usize) -> bool {
    let narrow = v.format == Format::Q4 && v.r == 4 && m.rows < FOUR_ROW_MIN;
    v.format == m.format && !narrow && (v.per == 0) == (tokens == 1)
}

fn kernel(name: &str) -> Result<Loaded, String> {
    let entry: &Entry = TABLE
        .iter()
        .find(|e| e.name == name)
        .ok_or_else(|| format!("{name} is not in the table"))?;
    load(entry)
}

/// The sampled `(token, row)` pairs, first and last of each included.
fn samples(tokens: usize, rows: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..SAMPLES).map(move |s| {
        (
            (tokens - 1) * s / (SAMPLES - 1),
            (rows - 1) * (SAMPLES - 1 - s) / (SAMPLES - 1),
        )
    })
}

/// Run the plan, one printed line per measurement. `Ok(false)` when a sampled
/// word was wrong, `Err` on a GPU failure.
pub fn run<D: Device>(run: &mut Runner<D>, plan: &Plan) -> Result<bool, String> {
    run.time_jobs = true;
    let started = Instant::now();
    let wc = Memory {
        cached: false,
        align_log2: 0,
    };
    let cached = Memory {
        cached: true,
        align_log2: 0,
    };
    // Every kernel is loaded before the GPU is used.
    let kernels = plan
        .variants
        .iter()
        .map(|v| kernel(v.kernel))
        .collect::<Result<Vec<_>, _>>()?;
    // Buffers are never freed, so each role keeps one of the largest size.
    let tokens = plan.tokens.iter().copied().max().unwrap_or(1);
    let largest = |f: &dyn Fn(&Matrix, usize) -> usize| {
        plan.matrices
            .iter()
            .map(|m| f(m, m.cols / m.format.block()))
            .max()
            .unwrap_or(0)
    };
    let most = largest(&|m, blocks| m.rows.next_multiple_of(4) * blocks);
    let data_words = most * adreno_repack::T2_DATA_WORDS;
    if most == 0 || data_words > MAX_WORDS {
        return Err("a matrix does not fit a buffer".into());
    }
    // The first activation buffer holds Q8_K blocks or the Q8_0 meta words.
    let first_words = largest(&|m, blocks| tokens * blocks * activation_words(m.format)[0]);
    let second_words = largest(&|_, blocks| tokens * blocks * adreno_repack::Q8_0_X_WORDS);
    let y_words = largest(&|m, _| tokens * m.rows);
    let scale_buf = run.dev.alloc_with(most, wc)?;
    let data_buf = run.dev.alloc_with(data_words, wc)?;
    let x_bufs = [
        run.dev.alloc_with(first_words, cached)?,
        run.dev.alloc_with(second_words, cached)?,
    ];
    let y_buf = run.dev.alloc_with(y_words, cached)?;

    println!("matrix format rows cols kernel tokens | Gwt_s(gpu busy) min median, Gwt_s(wall) median, wrong");
    let mut all_right = true;
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    'matrices: for m in &plan.matrices {
        let blocks = m.cols / m.format.block();
        let w = Weights::new(m.format, m.rows.saturating_mul(blocks), &mut rng);
        let x = activations(m.format, tokens, blocks, &mut rng);
        for (words, &buf) in x.iter().zip(&x_bufs) {
            run.dev.write(buf, 0, words);
        }
        // The layout now on the device.
        let mut on_device = None;
        for (v, loaded) in plan.variants.iter().zip(&kernels) {
            let layout = (v.r, v.two_bit);
            for &t in &plan.tokens {
                if !runs(*v, m, t) {
                    continue;
                }
                if started.elapsed() > plan.limit {
                    println!("time limit: the remaining measurements are not run");
                    break 'matrices;
                }
                if on_device.as_ref().map(|o: &(_, _, _)| o.0) != Some(layout) {
                    let (scale, data) = w.buffers(*v, m.rows, blocks)?;
                    run.dev.write(scale_buf, 0, &scale);
                    run.dev.write(data_buf, 0, &data);
                    on_device = Some((layout, scale, data));
                }
                let (scale, data) = on_device
                    .as_ref()
                    .map(|o| (&o.1, &o.2))
                    .ok_or("no weights")?;
                let mut buffers = vec![(scale_buf, scale.len()), (data_buf, data.len())];
                let used = x.iter().zip(&x_bufs);
                buffers.extend(used.map(|(words, &buf)| (buf, words.len() / tokens * t)));
                buffers.push((y_buf, t * m.rows));
                // A stale result must not pass the check.
                run.dev.write(y_buf, 0, &vec![0xa5a5_a5a5; t * m.rows]);
                let parts = dispatches(*v, m, t);
                // Weight-tokens/s of each repeat, by the GPU's counter and by
                // the wall clock. The first pass warms up and is not counted.
                let (mut rates, mut walls) = ([0.0f64; REPEATS], [0.0f64; REPEATS]);
                let weights = (m.rows * m.cols * t) as f64;
                for repeat in 0..=REPEATS {
                    let (mut busy, mut wall) = (0u64, Duration::ZERO);
                    let mut passes = 0usize;
                    while passes == 0
                        || (repeat > 0
                            && passes < plan.reps
                            && (busy as f64) < plan.busy.as_secs_f64() * TICK_HZ
                            && started.elapsed() <= plan.limit)
                    {
                        for chunk in parts.chunks(PER_IB) {
                            let jobs: Vec<Job<'_, D::Buf>> = chunk
                                .iter()
                                .map(|(scalars, groups)| Job {
                                    loaded,
                                    scalars,
                                    groups: *groups,
                                    buffers: &buffers,
                                })
                                .collect();
                            wall += run.batch(&jobs)?;
                            busy += run.job_ticks.iter().sum::<u64>();
                        }
                        passes += 1;
                    }
                    if let Some(at) = repeat.checked_sub(1) {
                        let done = weights * passes as f64 / 1e9;
                        let per = |seconds: f64| if seconds > 0.0 { done / seconds } else { 0.0 };
                        rates[at] = per(busy as f64 / TICK_HZ);
                        walls[at] = per(wall.as_secs_f64());
                    }
                }
                rates.sort_by(f64::total_cmp);
                walls.sort_by(f64::total_cmp);
                let mut wrong = 0;
                for (token, row) in samples(t, m.rows) {
                    let mut got = [0];
                    run.dev.read(y_buf, token * m.rows + row, &mut got);
                    let want = expected(*v, &w, &x, (scale, data), blocks, token, row);
                    wrong += usize::from(got[0] != want);
                }
                all_right &= wrong == 0;
                println!(
                    "{} {:?} {} {} {} {t} | {:.1} {:.1} {:.1} {wrong}{}",
                    m.name,
                    m.format,
                    m.rows,
                    m.cols,
                    v.kernel,
                    rates[0],
                    rates[REPEATS / 2],
                    walls[REPEATS / 2],
                    if wrong == 0 { "" } else { " WRONG" },
                );
            }
        }
    }
    println!(
        "variants: {} in {:.1} s, hottest {:?} mC",
        if all_right {
            "all sampled words right"
        } else {
            "WRONG words"
        },
        started.elapsed().as_secs_f64(),
        run.heat.max_mc
    );
    Ok(all_right)
}

#[cfg(test)]
pub(crate) mod tests;
