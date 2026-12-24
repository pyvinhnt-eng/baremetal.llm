//! `kgsl-run limit`: what bounds one ternary token. Probes on Loyal's shapes:
//! pure read kernels (the memory rate the GPU gets, one front or many
//! streams), the one-token kernel with its weights confined to a window that
//! fits a cache, the same kernel over fewer rows and more dispatches, and the
//! access-pattern variants of the kernel.
//! `docs/phase26/GPU-KERNEL-OPTIMIZATION.md`.

use std::time::{Duration, Instant};

use kgsl::gpu::{Job, Memory};

use crate::gpu::{load, Device, Loaded, Runner};
use crate::table::{Entry, Rng, TABLE};
use crate::variants::{self, Format, Matrix, Variant, Weights};

/// Bytes of weights and scales per weight in the 2-bit layout.
const BYTES_PER_WEIGHT: f64 = 68.0 / 256.0;
/// The GPU's counter rate (Mesa `tu_device.cc`, MIT).
const TICK_HZ: f64 = 19_200_000.0;
/// Repeats of one measurement; the slowest and the median are printed.
const REPEATS: usize = 3;
/// Output words checked per measurement.
const SAMPLES: usize = 8;

/// The one-token kernel and the variants of its access pattern.
pub const PATTERNS: [&str; 5] = [
    "gemv_t2r4s_tex_dp2",
    "gemv_t2r4p16_tex_dp2",
    "gemv_t2r4p32_tex_dp2",
    "gemv_t2r4g_tex_dp2",
    "gemv_t2r4gp_tex_dp2",
];

/// One stream dispatch: fiber `i` reads the `per` vec4s at `i * pitch +
/// t * step`, wrapped by `mask`.
#[derive(Clone, Copy)]
pub struct Stream {
    pub pattern: &'static str,
    pub fibers: usize,
    pub per: usize,
    pub mask: usize,
    pub pitch: usize,
    pub step: usize,
}

/// All fibers sweep one front through a window of `window` vec4s, reading
/// `total` in all.
fn front(total: usize, window: usize, fibers: usize) -> Stream {
    Stream {
        pattern: "front",
        fibers,
        per: total / fibers,
        mask: window - 1,
        pitch: 1,
        step: fibers,
    }
}

/// Every fiber reads its own run of `total / fibers`: as many streams as
/// fibers, which is what a row-a-fiber kernel does.
fn runs(total: usize, fibers: usize) -> Stream {
    Stream {
        pattern: "runs",
        fibers,
        per: total / fibers,
        mask: total - 1,
        pitch: total / fibers,
        step: 1,
    }
}

pub struct Plan {
    /// vec4s one stream dispatch reads; also the size of its buffer.
    pub stream_vec4s: usize,
    pub streams: Vec<Stream>,
    pub patterns: Vec<&'static str>,
    pub matrices: Vec<Matrix>,
    /// `mask` of the window kernel: row groups read, less one.
    pub masks: Vec<u32>,
    /// Rows of the dispatch-size probe; the matrix's own count is added.
    pub rows: Vec<usize>,
    /// Dispatches the whole matrix is split into.
    pub splits: Vec<usize>,
    pub busy: Duration,
    pub reps: usize,
    pub limit: Duration,
}

pub fn phone_plan() -> Plan {
    let (all, kib16, mib1) = (1 << 22, 1 << 10, 1 << 16);
    Plan {
        stream_vec4s: all,
        streams: vec![
            front(all, all, 1 << 10),
            front(all, all, 1 << 12),
            front(all, all, 1 << 14),
            front(all, kib16, 1 << 14),
            front(all, mib1, 1 << 14),
            runs(all, 1 << 6),
            runs(all, 1 << 8),
            runs(all, 1 << 10),
            runs(all, 1 << 12),
        ],
        // The reference again at the end: a change of clock shows there.
        patterns: PATTERNS.iter().chain(&PATTERNS[..1]).copied().collect(),
        matrices: variants::PHONE
            .iter()
            .filter(|m| m.format == Format::Ternary)
            .copied()
            .collect(),
        masks: vec![0, 15, 255, u32::MAX],
        rows: vec![256, 1024, 4096],
        splits: vec![1, 4, 16],
        busy: Duration::from_millis(25),
        reps: 20,
        limit: Duration::from_secs(50),
    }
}

/// What fiber `i` of a stream kernel writes.
pub fn stream_word(data: &[u32], i: usize, s: Stream) -> u32 {
    (0..s.per)
        .flat_map(|t| &data[((i * s.pitch + t * s.step) & s.mask) * 4..][..4])
        .fold(0, |a, &w| a ^ w)
}

fn kernel(name: &str) -> Result<Loaded, String> {
    let entry: &Entry = TABLE
        .iter()
        .find(|e| e.name == name)
        .ok_or_else(|| format!("{name} is not in the table"))?;
    load(entry)
}

/// The slowest and the median of `REPEATS` rates, in units of `work` per
/// second of GPU time. The first pass warms up.
fn rate<D: Device>(
    run: &mut Runner<D>,
    plan: &Plan,
    jobs: &[Job<'_, D::Buf>],
    work: f64,
) -> Result<(f64, f64), String> {
    let mut rates = [0.0f64; REPEATS];
    for repeat in 0..=REPEATS {
        let mut busy = 0u64;
        let mut passes = 0usize;
        while passes == 0
            || (repeat > 0
                && passes < plan.reps
                && (busy as f64) < plan.busy.as_secs_f64() * TICK_HZ)
        {
            run.batch(jobs)?;
            busy += run.job_ticks.iter().sum::<u64>();
            passes += 1;
        }
        if let (Some(at), true) = (repeat.checked_sub(1), busy > 0) {
            rates[at] = work * passes as f64 / (busy as f64 / TICK_HZ);
        }
    }
    rates.sort_by(f64::total_cmp);
    Ok((rates[0], rates[REPEATS / 2]))
}

fn samples(n: usize) -> impl Iterator<Item = usize> {
    (0..SAMPLES).map(move |s| (n - 1) * s / (SAMPLES - 1))
}

/// Run the plan. `Ok(false)` when a sampled word was wrong.
pub fn run<D: Device>(run: &mut Runner<D>, plan: &Plan) -> Result<bool, String> {
    run.time_jobs = true;
    let started = Instant::now();
    let plain = Memory {
        cached: false,
        align_log2: 0,
    };
    let cached = Memory {
        cached: true,
        align_log2: 0,
    };
    let streams = [kernel("stream_ldg")?, kernel("stream_tex")?];
    let window = kernel("gemv_t2r4m_tex_dp2")?;
    let gemv = kernel("gemv_t2r4s_tex_dp2")?;
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut all_right = true;
    let late = |started: Instant| {
        let late = started.elapsed() > plan.limit;
        if late {
            println!("time limit: the remaining measurements are not run");
        }
        late
    };

    // One buffer holds the stream's data, then each matrix's weights.
    let most_blocks = plan
        .matrices
        .iter()
        .map(|m| m.rows.next_multiple_of(4) * (m.cols / m.format.block()))
        .max()
        .unwrap_or(0);
    let data_words = (plan.stream_vec4s * 4).max(most_blocks * adreno_repack::T2_DATA_WORDS);
    let data_buf = run.dev.alloc_with(data_words, plain)?;
    let most_fibers = plan.streams.iter().map(|s| s.fibers).max().unwrap_or(64);
    let out_buf = run.dev.alloc_with(most_fibers, cached)?;

    let data: Vec<u32> = (0..plan.stream_vec4s * 4).map(|_| rng.next()).collect();
    run.dev.write(data_buf, 0, &data);
    println!("stream kernel pattern window_bytes fibers | GB_s_min GB_s_median wrong");
    for loaded in &streams {
        for &s in &plan.streams {
            if late(started) {
                return Ok(all_right);
            }
            let scalars = [s.per, s.mask, s.pitch, s.step].map(|v| v as u32);
            let buffers = [(data_buf, data.len()), (out_buf, s.fibers)];
            run.dev.write(out_buf, 0, &vec![0xa5a5_a5a5; s.fibers]);
            let jobs = [Job {
                loaded,
                scalars: &scalars,
                groups: [(s.fibers / 64) as u32, 1, 1],
                buffers: &buffers,
            }];
            let work = (s.per * s.fibers) as f64 * 16.0 / 1e9;
            let (low, mid) = rate(run, plan, &jobs, work)?;
            let mut wrong = 0;
            for i in samples(s.fibers) {
                let mut got = [0];
                run.dev.read(out_buf, i, &mut got);
                wrong += usize::from(got[0] != stream_word(&data, i, s));
            }
            all_right &= wrong == 0;
            println!(
                "stream {} {} {} {} | {low:.1} {mid:.1} {wrong}",
                loaded.name,
                s.pattern,
                (s.mask + 1) * 16,
                s.fibers
            );
        }
    }

    let four = |kernel| Variant {
        kernel,
        format: Format::Ternary,
        r: 4,
        two_bit: true,
        per: 0,
        load: false,
        local: 64,
    };
    let shape = four("gemv_t2r4s_tex_dp2");
    for m in &plan.matrices {
        if late(started) {
            break;
        }
        let blocks = m.cols / m.format.block();
        let w = Weights::new(m.format, m.rows * blocks, &mut rng);
        let x = variants::activations(m.format, 1, blocks, &mut rng);
        let (scale, packed) = w.buffers(shape, m.rows, blocks)?;
        let scale_buf = run.dev.alloc_with(scale.len(), plain)?;
        let x_buf = run.dev.alloc_with(x[0].len(), cached)?;
        let y_buf = run.dev.alloc_with(m.rows, cached)?;
        run.dev.write(scale_buf, 0, &scale);
        run.dev.write(data_buf, 0, &packed);
        run.dev.write(x_buf, 0, &x[0]);
        let buffers = [
            (scale_buf, scale.len()),
            (data_buf, packed.len()),
            (x_buf, x[0].len()),
            (y_buf, m.rows),
        ];
        // The expected word of row `r` when it reads row `from`'s weights.
        let want =
            |from: usize| variants::expected(shape, &w, &x, (&scale, &packed), blocks, 0, from);

        println!("pattern kernel matrix | Gwt_s_min Gwt_s_median wrong");
        for &name in &plan.patterns {
            if late(started) {
                break;
            }
            let loaded = kernel(name)?;
            let scalars = [blocks as u32, 0, m.rows as u32];
            run.dev.write(y_buf, 0, &vec![0xa5a5_a5a5; m.rows]);
            let jobs = [Job {
                loaded: &loaded,
                scalars: &scalars,
                groups: [m.rows.div_ceil(4).div_ceil(64) as u32, 1, 1],
                buffers: &buffers,
            }];
            let (low, mid) = rate(run, plan, &jobs, (m.rows * m.cols) as f64 / 1e9)?;
            let mut wrong = 0;
            // Every row: an order-of-addition mistake need not show in eight.
            let mut got = vec![0; m.rows];
            run.dev.read(y_buf, 0, &mut got);
            for (r, &word) in got.iter().enumerate() {
                wrong += usize::from(word != want(r));
            }
            all_right &= wrong == 0;
            println!("pattern {name} {} | {low:.1} {mid:.1} {wrong}", m.name);
        }

        println!("window matrix rows mask window_bytes | Gwt_s weight_GB_s wrong");
        for &mask in &plan.masks {
            if late(started) {
                break;
            }
            let groups = m.rows.div_ceil(4);
            let scalars = [blocks as u32, 0, m.rows as u32, mask];
            run.dev.write(y_buf, 0, &vec![0xa5a5_a5a5; m.rows]);
            let jobs = [Job {
                loaded: &window,
                scalars: &scalars,
                groups: [groups.div_ceil(64) as u32, 1, 1],
                buffers: &buffers,
            }];
            let g = rate(run, plan, &jobs, (m.rows * m.cols) as f64 / 1e9)?.1;
            let mut wrong = 0;
            for r in samples(m.rows) {
                let mut got = [0];
                run.dev.read(y_buf, r, &mut got);
                let from = (((r / 4) as u32 & mask) as usize) * 4 + r % 4;
                wrong += usize::from(got[0] != want(from));
            }
            all_right &= wrong == 0;
            let read = (mask as usize).saturating_add(1).min(groups);
            println!(
                "window {} {} {mask} {} | {g:.1} {:.1} {wrong}",
                m.name,
                m.rows,
                (read as f64 * 4.0 * m.cols as f64 * BYTES_PER_WEIGHT) as u64,
                g * BYTES_PER_WEIGHT
            );
        }

        println!("size matrix rows dispatches | Gwt_s weight_GB_s wrong");
        let mut sizes: Vec<(usize, usize)> = plan
            .rows
            .iter()
            .filter(|&&n| n < m.rows)
            .map(|&n| (n, 1))
            .collect();
        sizes.extend(plan.splits.iter().map(|&s| (m.rows, s)));
        for (rows, split) in sizes {
            if late(started) {
                break;
            }
            // Parts start at multiples of a workgroup's rows.
            let step = rows.div_ceil(split).next_multiple_of(4 * 64);
            let parts: Vec<[u32; 3]> = (0..rows)
                .step_by(step)
                .map(|first| {
                    let count = step.min(rows - first);
                    [blocks as u32, first as u32, count as u32]
                })
                .collect();
            let jobs: Vec<Job<'_, D::Buf>> = parts
                .iter()
                .map(|scalars| Job {
                    loaded: &gemv,
                    scalars,
                    groups: [(scalars[2] as usize).div_ceil(4).div_ceil(64) as u32, 1, 1],
                    buffers: &buffers,
                })
                .collect();
            run.dev.write(y_buf, 0, &vec![0xa5a5_a5a5; m.rows]);
            let g = rate(run, plan, &jobs, (rows * m.cols) as f64 / 1e9)?.1;
            let mut wrong = 0;
            for r in samples(rows) {
                let mut got = [0];
                run.dev.read(y_buf, r, &mut got);
                wrong += usize::from(got[0] != want(r));
            }
            all_right &= wrong == 0;
            println!(
                "size {} {rows} {} | {g:.1} {:.1} {wrong}",
                m.name,
                parts.len(),
                g * BYTES_PER_WEIGHT
            );
        }
    }
    println!(
        "limit: {} in {:.1} s, hottest {:?} mC",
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
mod tests {
    use super::*;
    use crate::variants::tests::Idle;
    use crate::vectors;

    /// The tool's stream reference is the committed vectors'.
    #[test]
    fn stream_words_match_the_vectors() {
        let cases = vectors::parse(include_bytes!("../vectors/stream_tex.bmtv")).unwrap();
        for c in cases {
            let [per, mask, pitch, step] = [0, 1, 2, 3].map(|i| c.scalars[i] as usize);
            let s = Stream {
                pattern: "vector",
                fibers: c.groups[0] as usize * 64,
                per,
                mask,
                pitch,
                step,
            };
            let data = c.buffers[0].input.as_ref().unwrap();
            let data: Vec<u32> = (0..data.len).map(|i| data.get(i)).collect();
            let want = c.buffers[1].expected.as_ref().unwrap();
            for i in 0..s.fibers {
                assert_eq!(stream_word(&data, i, s), want.get(i));
            }
        }
    }

    #[test]
    fn the_phone_plan_is_what_the_kernels_take() {
        let plan = phone_plan();
        for s in &plan.streams {
            assert!((s.mask + 1).is_power_of_two() && s.mask < plan.stream_vec4s);
            assert_eq!((s.fibers % 64, s.per % 8), (0, 0));
            assert_eq!(s.per * s.fibers, plan.stream_vec4s);
        }
        assert!(plan.masks.iter().all(|m| m.wrapping_add(1) & m == 0));
        assert_eq!(plan.matrices.len(), 2);
    }

    /// Every probe fits its buffers and is submitted, and words the device
    /// never wrote are reported as wrong.
    #[test]
    fn the_probes_are_submitted_and_unwritten_words_are_wrong() {
        let plan = Plan {
            stream_vec4s: 4096,
            streams: vec![front(4096, 1024, 64), runs(4096, 128)],
            patterns: PATTERNS.to_vec(),
            matrices: vec![Matrix {
                name: "ternary",
                format: Format::Ternary,
                rows: 1100,
                cols: 512,
            }],
            masks: vec![0, u32::MAX],
            rows: vec![256],
            splits: vec![1, 4],
            busy: Duration::ZERO,
            reps: 1,
            limit: Duration::from_secs(60),
        };
        let mut runner = Runner::new(Idle::default()).unwrap();
        assert_eq!(run(&mut runner, &plan), Ok(false));
    }
}
