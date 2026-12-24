//! `kgsl-run bench`: submission overhead and throughput, from the table. One
//! submission in flight, the heat checked after each, every submission kept
//! well under a second by growing the size only while the prediction stays
//! short. Before it is timed, each kernel is submitted back to back for a
//! while and the durations are kept as a time series, so that a change of
//! clock is visible. No clock or governor is written; `--max-clock` asks the
//! driver to hold our own context at its highest power level and releases that
//! when the run ends. A row with wrong words stops the run.

use std::time::{Duration, Instant};

use crate::gpu::{load, Device, Loaded, Pool, Runner};
use crate::json::Value;
use crate::suite::{header, mem_write, print_header, Outcome, GUARD};
use crate::table::{Entry, Rng, Source};
use crate::vectors;

/// A size is run only if it is predicted to take less than this.
const SUBMISSION_LIMIT: Duration = Duration::from_millis(80);
/// No new submission is started after this.
const TOTAL_LIMIT: Duration = Duration::from_secs(55);
/// Width of one entry of the warm-up time series.
const BUCKET: Duration = Duration::from_millis(50);
const SAMPLES: usize = 8;
const SENTINEL: u32 = 0xa5a5_a5a5;

pub struct Plan {
    pub noop_repeats: usize,
    pub repeats: usize,
    /// The kernel is submitted back to back for this long before timing.
    pub warmup: Duration,
}

impl Plan {
    pub const PHONE: Plan = Plan {
        noop_repeats: 100,
        repeats: 20,
        warmup: Duration::from_secs(1),
    };
}

/// One size of one row's work.
struct Size {
    scalars: Vec<u32>,
    groups: [u32; 3],
    lengths: Vec<usize>,
    data_bytes: u64,
    /// Multiplies plus adds: two per weight and token.
    ops: u64,
}

/// The initial words of each buffer (`None` for a write-only one) and some
/// `(buffer, index, word)` the dispatch must produce.
struct Contents {
    inputs: Vec<Option<Vec<u32>>>,
    samples: Vec<(usize, usize, u32)>,
}

/// Evenly spread indices of a buffer, first and last included.
fn spread(len: usize) -> impl Iterator<Item = usize> {
    (0..SAMPLES).map(move |s| (len - 1) * s / (SAMPLES - 1))
}

/// The sizes of a row, small to large; empty when it has no bench work.
fn sizes(entry: &Entry) -> Result<Vec<Size>, String> {
    match &entry.source {
        Source::Computed(c) => c
            .bench
            .iter()
            .flat_map(|b| b.sizes.iter().map(move |&s| (b, s)))
            .map(|(b, scalars)| {
                let shape = (c.shape)(scalars)?;
                let (data_bytes, ops) = (b.cost)(scalars);
                Ok(Size {
                    scalars: scalars.to_vec(),
                    groups: shape.groups,
                    lengths: shape.lengths,
                    data_bytes,
                    ops,
                })
            })
            .collect(),
        Source::Vectors(bytes) => Ok(vectors::parse(bytes)
            .map_err(|e| format!("{}: vectors: {e}", entry.name))?
            .into_iter()
            .filter(|c| c.bench)
            .map(|c| Size {
                lengths: c.buffers.iter().map(|b| b.len).collect(),
                scalars: c.scalars,
                groups: c.groups,
                data_bytes: c.data_bytes,
                ops: c.ops,
            })
            .collect()),
    }
}

/// Built one size at a time: the large ones take a lot of memory.
fn contents(entry: &Entry, index: usize, size: &Size) -> Result<Contents, String> {
    match &entry.source {
        Source::Computed(c) => {
            let bench = c.bench.as_ref().ok_or("no bench work")?;
            let mut rng = Rng(0x2545_f491_4f6c_dd1d);
            // All buffers but the last are inputs.
            let (&out, input_lengths) = size.lengths.split_last().ok_or("no output buffer")?;
            let data: Vec<Vec<u32>> = input_lengths
                .iter()
                .map(|&len| (0..len).map(|_| rng.moderate()).collect())
                .collect();
            let samples = spread(out)
                .map(|at| {
                    let want = (bench.sample)(&size.scalars, &data, at);
                    (input_lengths.len(), at, want)
                })
                .collect();
            let mut inputs: Vec<_> = data.into_iter().map(Some).collect();
            inputs.push(None);
            Ok(Contents { inputs, samples })
        }
        Source::Vectors(bytes) => {
            let case = vectors::parse(bytes)?
                .into_iter()
                .filter(|c| c.bench)
                .nth(index)
                .ok_or("no bench case")?;
            let mut samples = Vec::new();
            for (i, b) in case.buffers.iter().enumerate() {
                if let Some(want) = &b.expected {
                    samples.extend(spread(b.len).map(|at| (i, at, want.get(at))));
                }
            }
            Ok(Contents {
                inputs: case
                    .buffers
                    .iter()
                    .map(|b| b.input.as_ref().map(vectors::Periodic::expand))
                    .collect(),
                samples,
            })
        }
    }
}

/// Repeats, minimum and median of the measured times.
#[derive(Clone, Copy)]
struct Times {
    repeats: usize,
    min: u64,
    median: u64,
}

impl Times {
    fn of(mut us: Vec<u64>) -> Times {
        us.sort_unstable();
        Times {
            repeats: us.len(),
            min: us.first().copied().unwrap_or(0),
            median: us.get(us.len() / 2).copied().unwrap_or(0),
        }
    }

    fn fields(self) -> Vec<(&'static str, Value)> {
        vec![
            ("repeats", self.repeats.into()),
            ("min_us", self.min.into()),
            ("median_us", self.median.into()),
        ]
    }

    fn text(self) -> String {
        format!(
            "{} runs, min {} us, median {} us",
            self.repeats, self.min, self.median
        )
    }
}

/// The warm-up in buckets of `BUCKET`: its start, the submissions that ended
/// in it, their total, shortest and median time.
fn series(warmed: &[(Duration, u64)]) -> Value {
    let bucket = |at: Duration| at.as_millis() / BUCKET.as_millis();
    Value::Array(
        warmed
            .chunk_by(|a, b| bucket(a.0) == bucket(b.0))
            .map(|run| {
                let times = Times::of(run.iter().map(|r| r.1).collect());
                let at = bucket(run[0].0) * BUCKET.as_millis();
                Value::Object(vec![
                    ("at_ms", (at as u64).into()),
                    ("runs", (run.len() as u64).into()),
                    ("busy_us", run.iter().map(|r| r.1).sum::<u64>().into()),
                    ("min_us", times.min.into()),
                    ("median_us", times.median.into()),
                ])
            })
            .collect(),
    )
}

/// Each buffer and the words of it the kernel uses.
type Ranges<D> = Vec<(<D as Device>::Buf, usize)>;

struct Section {
    ramp: Vec<Value>,
    best: Value,
    /// Set when the sampled outputs were wrong.
    wrong: Option<String>,
}

struct Bench<'a, D: Device> {
    run: &'a mut Runner<D>,
    pool: Pool<D>,
    plan: &'a Plan,
    started: Instant,
}

impl<D: Device> Bench<'_, D> {
    /// Fill the buffers. Outputs are cleared, so that an earlier size's
    /// results cannot pass the sample check.
    fn prepare(
        &mut self,
        loaded: &Loaded,
        size: &Size,
        contents: &Contents,
    ) -> Result<Ranges<D>, String> {
        let pointers = loaded.pointers();
        if contents.inputs.len() != pointers.len()
            || size.lengths.len() != pointers.len()
            || contents
                .inputs
                .iter()
                .zip(pointers)
                .any(|(v, p)| v.is_some() != p.read)
        {
            return Err(format!("{}: bench case does not match", loaded.name));
        }
        let words: Vec<usize> = size.lengths.iter().map(|&len| len + GUARD).collect();
        let bufs = self.pool.reserve(self.run, &words)?;
        for ((input, &buf), &len) in contents.inputs.iter().zip(&bufs).zip(&size.lengths) {
            match input {
                Some(v) => self.run.dev.write(buf, 0, v),
                None => self.run.dev.write(buf, 0, &vec![SENTINEL; len]),
            }
            self.run.dev.write(buf, len, &[SENTINEL; GUARD]);
        }
        Ok(bufs.into_iter().zip(size.lengths.iter().copied()).collect())
    }

    /// An empty dispatch of a kernel without buffers: the submission cost.
    fn overhead(&mut self, loaded: &Loaded) -> Result<Value, String> {
        let mut us = Vec::new();
        for _ in 0..self.plan.noop_repeats {
            if self.started.elapsed() > TOTAL_LIMIT / 4 {
                break;
            }
            let t = self.run.dispatch(loaded, &[], [1, 1, 1], &[])?;
            us.push(t.as_micros() as u64);
        }
        let times = Times::of(us);
        println!("{}: {}", loaded.name, times.text());
        Ok(Value::Object(times.fields()))
    }

    /// Grow the size while the predicted time stays short, then repeat the
    /// largest one reached.
    fn section(
        &mut self,
        entry: &Entry,
        loaded: &Loaded,
        sizes: &[Size],
        out: &mut Section,
    ) -> Result<(), String> {
        let mut chosen: Option<(&Size, Contents, Ranges<D>, Duration)> = None;
        for (index, size) in sizes.iter().enumerate() {
            if let Some((last, .., time)) = &chosen {
                let growth = size.ops.div_ceil(last.ops.max(1));
                // One spare factor of two for a slower memory system.
                let predicted = time.saturating_mul(growth.min(1 << 20) as u32 * 2);
                if predicted > SUBMISSION_LIMIT {
                    break;
                }
            }
            if self.started.elapsed() > TOTAL_LIMIT {
                break;
            }
            let contents = contents(entry, index, size)?;
            let ranges = self.prepare(loaded, size, &contents)?;
            let time = self
                .run
                .dispatch(loaded, &size.scalars, size.groups, &ranges)?;
            out.ramp.push(Value::Object(vec![
                ("scalars", size.scalars.clone().into()),
                ("us", (time.as_micros() as u64).into()),
            ]));
            chosen = Some((size, contents, ranges, time));
        }
        let (size, contents, ranges, first) = chosen.ok_or("no time left for this section")?;
        let mut time = first;
        let warming = Instant::now();
        // (since the warm-up began, duration) of each of its submissions.
        let mut warmed: Vec<(Duration, u64)> = Vec::new();
        while warming.elapsed() < self.plan.warmup
            && self.started.elapsed() <= TOTAL_LIMIT
            && time <= SUBMISSION_LIMIT * 2
        {
            time = self
                .run
                .dispatch(loaded, &size.scalars, size.groups, &ranges)?;
            warmed.push((warming.elapsed(), time.as_micros() as u64));
        }
        let warmups = warmed.len();
        let mut us = Vec::new();
        for _ in 0..self.plan.repeats {
            if self.started.elapsed() > TOTAL_LIMIT || time > SUBMISSION_LIMIT * 2 {
                break;
            }
            time = self
                .run
                .dispatch(loaded, &size.scalars, size.groups, &ranges)?;
            us.push(time.as_micros() as u64);
        }
        if us.is_empty() {
            us.push(first.as_micros() as u64);
        }
        for &(buf, len) in &ranges {
            let mut guard = [0; GUARD];
            self.run.dev.read(buf, len, &mut guard);
            if guard != [SENTINEL; GUARD] {
                return Err(format!("{}: guard words were written", loaded.name));
            }
        }
        let mut wrong = 0;
        for &(buffer, at, want) in &contents.samples {
            let mut got = [0];
            self.run.dev.read(ranges[buffer].0, at, &mut got);
            wrong += usize::from(got[0] != want);
        }
        let sampled = contents.samples.len();
        let times = Times::of(us);
        // Bytes per microsecond / 1000 is GB/s; operations likewise GOP/s.
        let rate = |amount: u64, us: u64| amount as f64 / us.max(1) as f64 / 1e3;
        let gb = [times.min, times.median].map(|t| rate(size.data_bytes, t));
        let gops = [times.min, times.median].map(|t| rate(size.ops, t));
        let mark = if wrong != 0 { "WRONG " } else { "" };
        println!(
            "{mark}{} {:?}: {warmups} warm-up runs, {}; best/median {:.2}/{:.2} GB/s of data, \
             {:.2}/{:.2} Gop/s; sampled outputs wrong {wrong} of {sampled}",
            loaded.name,
            size.scalars,
            times.text(),
            gb[0],
            gb[1],
            gops[0],
            gops[1],
        );
        let mut fields = vec![
            ("verdict", if wrong != 0 { "WRONG" } else { "right" }.into()),
            ("scalars", size.scalars.clone().into()),
            ("warmup_runs", (warmups as u64).into()),
            ("warmup_series", series(&warmed)),
        ];
        fields.extend(times.fields());
        fields.extend([
            ("data_bytes", size.data_bytes.into()),
            ("ops", size.ops.into()),
            ("gb_per_s_best", gb[0].into()),
            ("gb_per_s_median", gb[1].into()),
            ("gops_best", gops[0].into()),
            ("gops_median", gops[1].into()),
            ("sampled_outputs", sampled.into()),
            ("sampled_wrong", wrong.into()),
        ]);
        out.best = Value::Object(fields);
        out.wrong = (wrong != 0).then(|| {
            format!(
                "{}: {wrong} of {sampled} sampled outputs are wrong",
                loaded.name
            )
        });
        Ok(())
    }
}

/// `run`, with the highest GPU power level requested for our context if
/// `max_clock`. The request is released on every way out: nothing between the
/// two calls returns early, and a failed request is released too.
pub fn run_at<D: Device>(
    run_on: &mut Runner<D>,
    table: &[Entry],
    plan: &Plan,
    max_clock: bool,
) -> Result<Outcome, String> {
    if !max_clock {
        return Ok(run(run_on, table, plan));
    }
    if let Err(e) = run_on.dev.max_clock(true) {
        let _ = run_on.dev.max_clock(false);
        return Err(format!("--max-clock refused, nothing was run: {e}"));
    }
    let mut outcome = run(run_on, table, plan);
    let released = run_on.dev.max_clock(false);
    if let Err(e) = &released {
        println!("bench: releasing --max-clock failed ({e}); it ends with this process");
        outcome.passed = false;
    }
    if let Value::Object(fields) = &mut outcome.report {
        fields.push(("max_clock", true.into()));
        fields.push(("max_clock_released", released.is_ok().into()));
    }
    Ok(outcome)
}

pub fn run<D: Device>(run: &mut Runner<D>, table: &[Entry], plan: &Plan) -> Outcome {
    let started = Instant::now();
    let clock_before = run.dev.clock_hz();
    let mut sections = Vec::new();
    let mut overhead = Value::Null;
    let mut bench = Bench {
        run,
        pool: Pool::new(),
        plan,
        started,
    };
    let result = (|| {
        mem_write(bench.run).map_err(|e| format!("memwrite: {e}"))?;
        // Rows without buffers first: they time the submission itself.
        for entry in table {
            let loaded = load(entry)?;
            if loaded.pointers().is_empty() && loaded.scalar_count() == 0 {
                overhead = bench.overhead(&loaded)?;
                break;
            }
        }
        for entry in table {
            let sizes = sizes(entry)?;
            if sizes.is_empty() {
                continue;
            }
            let loaded = load(entry)?;
            let mut s = Section {
                ramp: Vec::new(),
                best: Value::Null,
                wrong: None,
            };
            let r = bench.section(entry, &loaded, &sizes, &mut s);
            sections.push(Value::Object(vec![
                ("kernel", loaded.name.into()),
                ("result", s.best),
                ("ramp", Value::Array(s.ramp)),
            ]));
            r?;
            if let Some(why) = s.wrong {
                return Err(why);
            }
        }
        Ok::<(), String>(())
    })();
    let passed = result.is_ok();
    let mut report = header(run, table, clock_before);
    print_header(&report);
    println!(
        "bench: {} in {:.1} s",
        match &result {
            Ok(()) => "completed".to_string(),
            Err(e) => format!("STOPPED: {e}"),
        },
        started.elapsed().as_secs_f64()
    );
    report.extend([
        ("passed", passed.into()),
        ("error", result.err().into()),
        ("seconds", started.elapsed().as_secs_f64().into()),
        ("noop", overhead),
        ("sections", Value::Array(sections)),
    ]);
    Outcome {
        report: Value::Object(report),
        passed,
    }
}
