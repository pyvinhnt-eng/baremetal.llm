//! `kgsl-run shapes`: why is `gemm_tq1_0_dp2` slower on a real model than in
//! `bench`? Synthetic weights in the exact shapes of Loyal's layers, one
//! factor changed at a time, GPU counter times of every dispatch. Sampled
//! outputs are checked against a reference computed here.
//! `docs/phase26/GPU-SHAPES.md`.

use std::time::{Duration, Instant};

use kgsl::gpu::{Job, Memory, MAX_WORDS};

use crate::gpu::{load, Device, Loaded, Runner};
use crate::table::{Entry, Rng, TABLE};

/// Rows of one workgroup.
const LOCAL: usize = 64;
/// `gpu-offload`'s `DISPATCH_WORK`: weights x tokens of one dispatch.
pub const DISPATCH_WORK: u64 = 1 << 27;
/// Columns of one `TQ1_0` block.
const BLOCK: usize = 256;
/// Words of one `Q8_K` activation block: `d`, 256 bytes, 32 bytes of sums.
const X_WORDS: usize = adreno_repack::Q8_K_WORDS;
const DATA_WORDS: usize = adreno_repack::TQ1_0_DATA_WORDS;
/// The GPU's counter rate (Mesa `tu_device.cc`, MIT).
const TICK_HZ: f64 = 19_200_000.0;
/// What the outputs hold before a case.
const POISON: u32 = 0xa5a5_a5a5;
/// Output words checked per case.
const SAMPLES: usize = 4;

/// One case: what is dispatched, and from where.
#[derive(Debug, Clone, Copy)]
pub struct Case {
    pub name: &'static str,
    pub rows: usize,
    pub cols: usize,
    pub tokens: usize,
    /// Weights x tokens of one dispatch; 0: the whole matrix in one.
    pub split: u64,
    pub per_ib: usize,
    /// Each repeat takes the next of [`Plan::buffers`] copies of the weights.
    pub cycle: bool,
    pub weights: Memory,
    /// Cached activations and outputs, as `bmllm` has them.
    pub cached_io: bool,
}

const WC: Memory = Memory {
    cached: false,
    align_log2: 0,
};

pub struct Plan {
    pub cases: Vec<Case>,
    /// Copies of the weights to cycle through, for plain write-combined ones.
    pub buffers: usize,
    /// The same for the other kinds of memory.
    pub other_buffers: usize,
    /// Repeat a case until the GPU has been busy this long, or [`Self::reps`].
    pub busy: Duration,
    pub reps: usize,
    /// No case is started after this.
    pub limit: Duration,
}

/// What `bmllm` does in a Loyal prefill, on `ffn_down`.
const REAL: Case = Case {
    name: "real",
    rows: 5120,
    cols: 17408,
    tokens: 64,
    split: DISPATCH_WORK,
    per_ib: 4,
    cycle: true,
    weights: WC,
    cached_io: true,
};

/// What `bench` does.
const BENCH: Case = Case {
    name: "bench",
    rows: 4096,
    cols: 2048,
    tokens: 16,
    split: 0,
    per_ib: 1,
    cycle: false,
    weights: WC,
    cached_io: false,
};

/// The cases of the phone run.
pub fn phone_plan() -> Plan {
    let mut cases = vec![
        BENCH,
        Case {
            name: "bench-gemv",
            rows: 8192,
            tokens: 1,
            ..BENCH
        },
    ];
    // Loyal's matrices (rows, columns), otherwise as `bench`.
    for (name, rows, cols) in [
        ("ffn_gate", 17408, 5120),
        ("ffn_down", 5120, 17408),
        ("attn_qkv", 10240, 5120),
        ("ssm_out", 5120, 6144),
        ("attn_k", 1024, 5120),
    ] {
        for tokens in [1, 16, 32, 64] {
            cases.push(Case {
                name,
                rows,
                cols,
                tokens,
                ..BENCH
            });
        }
    }
    let aligned = |cached, align_log2| Memory { cached, align_log2 };
    // One change at a time from the model run...
    cases.extend([
        REAL,
        Case {
            name: "real,same-buffer",
            cycle: false,
            ..REAL
        },
        Case {
            name: "real,wc-activations",
            cached_io: false,
            ..REAL
        },
        Case {
            name: "real,no-split",
            split: 0,
            ..REAL
        },
        Case {
            name: "real,split-x4",
            split: DISPATCH_WORK * 4,
            ..REAL
        },
        Case {
            name: "real,1-per-ib",
            per_ib: 1,
            ..REAL
        },
        Case {
            name: "real,8-per-ib",
            per_ib: 8,
            ..REAL
        },
        Case {
            name: "real,32-tokens",
            tokens: 32,
            ..REAL
        },
        Case {
            name: "real,16-tokens",
            tokens: 16,
            ..REAL
        },
        Case {
            name: "real,align-64k",
            weights: aligned(false, 16),
            ..REAL
        },
        Case {
            name: "real,align-1m",
            weights: aligned(false, 20),
            ..REAL
        },
        Case {
            name: "real,cached-weights",
            weights: aligned(true, 0),
            ..REAL
        },
        Case {
            name: "real,cached-1m",
            weights: aligned(true, 20),
            ..REAL
        },
        // ... and from the bench run.
        Case {
            name: "bench,cycle",
            cycle: true,
            ..BENCH
        },
        Case {
            name: "bench,cached-activations",
            cached_io: true,
            ..BENCH
        },
        Case {
            name: "bench,split",
            split: DISPATCH_WORK / 16,
            ..BENCH
        },
    ]);
    Plan {
        cases,
        buffers: 40,
        other_buffers: 8,
        busy: Duration::from_millis(150),
        reps: 40,
        limit: Duration::from_secs(75),
    }
}

/// `(first row, rows)` of each dispatch.
fn dispatches(c: &Case) -> Vec<(usize, usize)> {
    let per = if c.tokens == 1 { 1 } else { 2 };
    let row_work = (c.cols * c.tokens.div_ceil(per) * per) as u64;
    let step = match c.split {
        0 => c.rows,
        s => ((s / row_work) as usize / LOCAL * LOCAL).max(LOCAL),
    };
    (0..c.rows)
        .step_by(step)
        .map(|at| (at, step.min(c.rows - at)))
        .collect()
}

/// A block of random file bytes repacked once, so `reference` knows it.
struct Weights {
    scale: Vec<u32>,
    data: Vec<u32>,
    file: Vec<u8>,
}

fn weights(rng: &mut Rng, blocks: usize) -> Result<Weights, String> {
    // 4096 distinct blocks, repeated: enough to check, quick to make.
    let distinct = blocks.min(4096);
    let mut file = Vec::with_capacity(distinct * compute::TQ1_0_BLOCK_BYTES);
    for _ in 0..distinct {
        let at = file.len();
        while file.len() - at < compute::TQ1_0_BLOCK_BYTES - 2 {
            file.extend_from_slice(&rng.next().to_le_bytes());
        }
        file.truncate(at + compute::TQ1_0_BLOCK_BYTES - 2);
        // `d`: a binary16 in [2^-7, 2^-6).
        file.extend_from_slice(&(0x2000u16 | (rng.next() as u16 & 0x3ff)).to_le_bytes());
    }
    let mut scale = vec![0; distinct];
    let mut data = vec![0; distinct * DATA_WORDS];
    adreno_repack::tq1_0(&file, &mut scale, &mut data).map_err(|e| format!("repack: {e:?}"))?;
    Ok(Weights { scale, data, file })
}

/// The sums of each 16 bytes after a block's 256, as two `i16` a word: the
/// kernels subtract them, so random ones give wrong outputs.
pub(crate) fn fill_sums(x: &mut [u32]) {
    for block in x.chunks_exact_mut(X_WORDS) {
        for i in 0..8 {
            let sum = |from: usize| -> i32 {
                block[from..from + 4]
                    .iter()
                    .flat_map(|w| w.to_le_bytes())
                    .map(|b| i32::from(b as i8))
                    .sum()
            };
            let (lo, hi) = (sum(1 + 8 * i), sum(5 + 8 * i));
            block[65 + i] = (lo as u32 & 0xffff) | ((hi as u32) << 16);
        }
    }
}

fn repeat(words: &[u32], len: usize) -> Vec<u32> {
    words.iter().copied().cycle().take(len).collect()
}

/// `y[t][r]`, as `backends/scalar` computes it, for `TQ1_0` file blocks
/// repeated to the matrix.
pub(crate) fn tq1_reference(file: &[u8], x: &[u32], blocks: usize, t: usize, r: usize) -> u32 {
    let size = compute::TQ1_0_BLOCK_BYTES;
    let distinct = file.len() / size;
    let mut acc = 0.0f32;
    for b in 0..blocks {
        let block = &file[(r * blocks + b) % distinct * size..][..size];
        let trits = compute::tq1_0_trits(block);
        let xb = &x[(t * blocks + b) * X_WORDS..][..X_WORDS];
        let sum: i32 = trits
            .iter()
            .enumerate()
            .map(|(i, &q)| i32::from(q) * i32::from((xb[1 + i / 4] >> (8 * (i % 4))) as i8))
            .sum();
        let d = u16::from_le_bytes([block[size - 2], block[size - 1]]);
        acc += sum as f32 * (compute::f16::f16_to_f32(d) * f32::from_bits(xb[0]));
    }
    acc.to_bits()
}

fn kernel(name: &str) -> Result<Loaded, String> {
    let entry: &Entry = TABLE
        .iter()
        .find(|e| e.name == name)
        .ok_or("kernel is not in the table")?;
    load(entry)
}

struct Matrix<B> {
    scale: B,
    data: B,
}

struct Io<B> {
    x: B,
    y: B,
}

/// Run the plan, one printed line per case. `Err` on the first wrong word or
/// GPU failure.
pub fn run<D: Device>(run: &mut Runner<D>, plan: &Plan) -> Result<(), String> {
    let gemv = kernel("gemv_tq1_0_dp2")?;
    let gemm = kernel("gemm_tq1_0_dp2")?;
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);

    let blocks_of = |c: &Case| c.rows * (c.cols / BLOCK);
    let max = |f: &dyn Fn(&Case) -> usize| plan.cases.iter().map(f).max().unwrap_or(0);
    let max_blocks = max(&blocks_of);
    let x_words = max(&|c| c.tokens * (c.cols / BLOCK)) * X_WORDS;
    let y_words = max(&|c| c.tokens * c.rows);
    if x_words == 0 || max_blocks * DATA_WORDS > MAX_WORDS || y_words > MAX_WORDS {
        return Err("a case does not fit a buffer".into());
    }
    let w = weights(&mut rng, max_blocks)?;
    // Random quantized bytes, not -128; `d` in [0.5, 1).
    let mut x: Vec<u32> = (0..x_words)
        .map(|i| {
            if i % X_WORDS == 0 {
                (0.5 + (rng.next() % 1000) as f32 / 2000.0).to_bits()
            } else {
                rng.next() & 0x7f7f_7f7f
            }
        })
        .collect();
    fill_sums(&mut x);
    let io: Vec<Io<D::Buf>> = [false, true]
        .into_iter()
        .map(|cached| {
            let m = Memory {
                cached,
                align_log2: 0,
            };
            let io = Io {
                x: run.dev.alloc_with(x_words, m)?,
                y: run.dev.alloc_with(y_words, m)?,
            };
            run.dev.write(io.x, 0, &x);
            Ok(io)
        })
        .collect::<Result<_, String>>()?;

    // Weight copies of each kind of memory, made when first needed.
    let scale = repeat(&w.scale, max_blocks);
    let data = repeat(&w.data, max_blocks * DATA_WORDS);
    let mut pools: Vec<(Memory, Vec<Matrix<D::Buf>>)> = Vec::new();

    run.time_jobs = true;
    let started = Instant::now();
    println!(
        "case rows cols tokens dispatches per_ib buffers weights io | \
         busy_Gws wall_Gws dispatch_us(min median max) reps wrong"
    );
    for c in &plan.cases {
        if started.elapsed() > plan.limit {
            println!("time limit: the remaining cases are not run");
            break;
        }
        if !pools.iter().any(|p| p.0 == c.weights) {
            let count = if c.weights == WC {
                plan.buffers
            } else {
                plan.other_buffers
            };
            let mut list = Vec::new();
            for _ in 0..count.max(1) {
                let m = Matrix {
                    scale: run.dev.alloc_with(scale.len(), c.weights)?,
                    data: run.dev.alloc_with(data.len(), c.weights)?,
                };
                run.dev.write(m.scale, 0, &scale);
                run.dev.write(m.data, 0, &data);
                list.push(m);
            }
            println!(
                "memory cached={} align_log2={}: {} buffers of {} MB, flags {:#x}, \
                 gpu address {:#x}",
                c.weights.cached,
                c.weights.align_log2,
                list.len(),
                (data.len() + scale.len()) * 4 / 1_000_000,
                run.dev.flags(list[0].data),
                run.dev.addr(list[0].data).get(),
            );
            pools.push((c.weights, list));
        }
        let pool = &pools.iter().find(|p| p.0 == c.weights).ok_or("no pool")?.1;
        let io = &io[usize::from(c.cached_io)];
        let blocks = c.cols / BLOCK;
        let loaded = if c.tokens == 1 { &gemv } else { &gemm };
        let parts: Vec<(Vec<u32>, [u32; 3], usize)> = dispatches(c)
            .into_iter()
            .map(|(first, count)| {
                let mut scalars = vec![blocks as u32, first as u32, count as u32];
                let mut groups = [count.div_ceil(LOCAL) as u32, 1, 1];
                if c.tokens > 1 {
                    scalars.extend([c.tokens as u32, c.rows as u32]);
                    groups[1] = c.tokens.div_ceil(2) as u32;
                }
                (scalars, groups, count)
            })
            .collect();

        // An earlier case's words must not pass this one's check.
        run.dev.write(io.y, 0, &vec![POISON; c.tokens * c.rows]);
        let mut ticks: Vec<u64> = Vec::new();
        let (mut busy, mut wall) = (0u64, Duration::ZERO);
        let mut reps = 0;
        // The first pass warms up and is not counted.
        let mut pass = 0;
        while pass == 0 || (reps < plan.reps && (busy as f64) < plan.busy.as_secs_f64() * TICK_HZ) {
            let m = &pool[if c.cycle { pass % pool.len() } else { 0 }];
            let buffers = [
                (m.scale, c.rows * blocks),
                (m.data, c.rows * blocks * DATA_WORDS),
                (io.x, c.tokens * blocks * X_WORDS),
                (io.y, c.tokens * c.rows),
            ];
            for chunk in parts.chunks(c.per_ib.max(1)) {
                let jobs: Vec<Job<'_, D::Buf>> = chunk
                    .iter()
                    .map(|(scalars, groups, _)| Job {
                        loaded,
                        scalars,
                        groups: *groups,
                        buffers: &buffers,
                    })
                    .collect();
                let time = run.batch(&jobs)?;
                if pass > 0 {
                    wall += time;
                    busy += run.job_ticks.iter().sum::<u64>();
                    ticks.extend_from_slice(&run.job_ticks);
                }
            }
            reps += usize::from(pass > 0);
            pass += 1;
            if started.elapsed() > plan.limit {
                break;
            }
        }
        let mut wrong = 0;
        for s in 0..SAMPLES {
            let r = (c.rows - 1) * s / (SAMPLES - 1);
            let t = (c.tokens - 1) * s / (SAMPLES - 1);
            let mut got = [0];
            run.dev.read(io.y, t * c.rows + r, &mut got);
            wrong += usize::from(got[0] != tq1_reference(&w.file, &x, blocks, t, r));
        }
        ticks.sort_unstable();
        let us = |t: Option<&u64>| t.map_or(0.0, |&t| t as f64 / TICK_HZ * 1e6);
        let total = (c.rows * c.cols * c.tokens) as f64 * reps as f64;
        let rate = |seconds: f64| {
            if seconds > 0.0 {
                total / seconds / 1e9
            } else {
                0.0
            }
        };
        println!(
            "{} {} {} {} {} {} {} {}{} {} | {:.1} {:.1} {:.0} {:.0} {:.0} {reps} {wrong}",
            c.name,
            c.rows,
            c.cols,
            c.tokens,
            parts.len(),
            c.per_ib,
            if c.cycle { pool.len() } else { 1 },
            if c.weights.cached { "cached" } else { "wc" },
            match c.weights.align_log2 {
                0 => "",
                16 => "-64k",
                _ => "-1m",
            },
            if c.cached_io { "cached" } else { "wc" },
            rate(busy as f64 / TICK_HZ),
            rate(wall.as_secs_f64()),
            us(ticks.first()),
            us(ticks.get(ticks.len() / 2)),
            us(ticks.last()),
        );
        if wrong != 0 {
            return Err(format!(
                "{}: {wrong} of {SAMPLES} samples are wrong",
                c.name
            ));
        }
    }
    println!(
        "shapes: done in {:.1} s, hottest {:?} mC",
        started.elapsed().as_secs_f64(),
        run.heat.max_mc
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offload_sim::{Fault, Sim};

    #[test]
    fn small_cases_check_out_on_the_simulated_device() {
        let small = Case {
            rows: 130,
            cols: 512,
            tokens: 5,
            split: 512 * 6 * 64,
            per_ib: 2,
            ..REAL
        };
        let plan = Plan {
            cases: vec![
                small,
                Case {
                    tokens: 1,
                    split: 0,
                    cycle: false,
                    cached_io: false,
                    ..small
                },
            ],
            buffers: 2,
            other_buffers: 1,
            busy: Duration::ZERO,
            reps: 2,
            limit: Duration::from_secs(60),
        };
        assert_eq!(dispatches(&small), [(0, 64), (64, 64), (128, 2)]);
        let mut runner = Runner::new(Sim::new(Fault::None)).unwrap();
        run(&mut runner, &plan).unwrap();
        // A wrong word is noticed.
        let mut runner = Runner::new(Sim::new(Fault::WrongWord(1))).unwrap();
        assert!(run(&mut runner, &plan).is_err());
    }

    #[test]
    fn the_phone_plan_fits_the_buffers() {
        let plan = phone_plan();
        for c in &plan.cases {
            assert!(c.cols % BLOCK == 0 && c.rows * (c.cols / BLOCK) * DATA_WORDS <= MAX_WORDS);
            let n: usize = dispatches(c).iter().map(|d| d.1).sum();
            assert_eq!(n, c.rows, "{}", c.name);
        }
    }
}
