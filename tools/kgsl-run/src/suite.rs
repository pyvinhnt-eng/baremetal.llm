//! `kgsl-run suite`: every row of the table against its expected words, in
//! order, stopping at the first failure. `kgsl-run probe`: the probes and the
//! `DP2ACC` rows, continuing after wrong words and keeping every output word.

use adreno::pm4::Stream;
use adreno_package::{Element, Param};

use crate::gpu::{load, Device, Loaded, Pool, Runner};
use crate::json::Value;
use crate::reference::{classify, Class, Math, IEEE};
use crate::sha256;
use crate::table::{Entry, Source};
use crate::vectors;

/// Words after every buffer that must stay untouched.
pub const GUARD: usize = 64;
const SENTINEL: u32 = 0xa5a5_a5a5;
const EXAMPLES: usize = 8;

/// What a buffer holds before the dispatch and what it must hold after.
struct Arg {
    len: usize,
    input: Option<Vec<u32>>,
    expected: Option<Expected>,
}

struct Expected {
    words: Vec<u32>,
    /// What each model that flushes denormals gives instead.
    flushed: Vec<Vec<u32>>,
}

struct Case {
    scalars: Vec<u32>,
    groups: [u32; 3],
    data: &'static str,
    args: Vec<Arg>,
}

/// Without a reference only a flushed *result* can be recognised: a denormal
/// expected word read back as zero.
fn flushed_results(words: &[u32]) -> Vec<Vec<u32>> {
    let flush = |keep_sign: bool| {
        words
            .iter()
            .map(|&w| {
                if f32::from_bits(w).is_subnormal() {
                    w & if keep_sign { 0x8000_0000 } else { 0 }
                } else {
                    w
                }
            })
            .collect()
    };
    vec![flush(true), flush(false)]
}

/// Every suite case of one row.
fn cases(entry: &Entry, pointers: &[Param]) -> Result<Vec<Case>, String> {
    let name = entry.name;
    match &entry.source {
        Source::Computed(c) => {
            let mut out = Vec::new();
            for &scalars in c.sizes {
                for &data in c.data {
                    let shape = (c.shape)(scalars)?;
                    let inputs = (c.inputs)(scalars, data)?;
                    let mut args: Vec<Arg> = inputs
                        .iter()
                        .zip(&shape.lengths)
                        .map(|(v, &len)| Arg {
                            len,
                            input: Some(v.clone()),
                            expected: None,
                        })
                        .collect();
                    if let Some(&len) = shape.lengths.get(args.len()) {
                        let run = |m: Math| (c.output)(m, scalars, &inputs);
                        let float =
                            pointers.get(args.len()).map(|p| p.element) == Some(Element::F32);
                        args.push(Arg {
                            len,
                            input: None,
                            expected: Some(Expected {
                                words: run(IEEE),
                                flushed: if float {
                                    Math::flushing().map(run).collect()
                                } else {
                                    Vec::new()
                                },
                            }),
                        });
                    }
                    out.push(Case {
                        scalars: scalars.to_vec(),
                        groups: shape.groups,
                        data: data.name(),
                        args,
                    });
                }
            }
            Ok(out)
        }
        Source::Vectors(bytes) => {
            let parsed = vectors::parse(bytes).map_err(|e| format!("{name}: vectors: {e}"))?;
            Ok(parsed
                .into_iter()
                .filter(|c| !c.bench)
                .map(|c| Case {
                    scalars: c.scalars,
                    groups: c.groups,
                    data: "vector",
                    args: c
                        .buffers
                        .into_iter()
                        .map(|b| Arg {
                            len: b.len,
                            input: b.input.map(|p| p.expand()),
                            expected: b.expected.map(|p| {
                                let words = p.expand();
                                let flushed = flushed_results(&words);
                                Expected { words, flushed }
                            }),
                        })
                        .collect(),
                })
                .collect())
        }
    }
}

/// The case's arguments must be what the package declares, so that a wrong
/// vector file is found before anything is submitted.
fn check_case(loaded: &Loaded, case: &Case) -> Result<(), String> {
    let pointers = loaded.pointers();
    let fits = case.scalars.len() == loaded.scalar_count()
        && case.args.len() == pointers.len()
        && case.args.iter().zip(pointers).all(|(a, p)| {
            a.input.is_some() == p.read
                && a.expected.is_some() == p.write
                && a.input.as_ref().is_none_or(|v| v.len() == a.len)
                && a.expected.as_ref().is_none_or(|e| e.words.len() == a.len)
        });
    if fits {
        Ok(())
    } else {
        Err(format!(
            "{} {:?}: the case does not match the package's parameters",
            loaded.name, case.scalars
        ))
    }
}

/// `CP_MEM_WRITE` of a known word: the first thing to run.
pub fn mem_write<D: Device>(run: &mut Runner<D>) -> Result<(), String> {
    const WORD: u32 = 0x600d_cafe;
    let out = run.dev.alloc(1024)?;
    run.dev.write(out, 0, &[0]);
    let mut words = [0; 16];
    let mut s = Stream::new(&mut words);
    s.mem_write(run.dev.addr(out), &[WORD])
        .and_then(|()| s.wait_mem_writes())
        .map_err(|e| format!("{e:?}"))?;
    let n = s.len();
    run.submit(&words[..n])?;
    let mut got = [0];
    run.dev.read(out, 0, &mut got);
    println!("memwrite: read {:#010x}, expected {WORD:#010x}", got[0]);
    if got[0] == WORD {
        Ok(())
    } else {
        Err(format!("memwrite read {:#010x}", got[0]))
    }
}

#[derive(Default)]
struct Tally {
    counts: [u64; 4],
    examples: Vec<Value>,
}

impl Tally {
    fn compare(&mut self, arg: usize, got: &[u32], want: &Expected, float: bool) {
        for (i, (&g, &w)) in got.iter().zip(&want.words).enumerate() {
            let models: Vec<u32> = want.flushed.iter().map(|v| v[i]).collect();
            let class = classify(g, w, &models, float);
            self.counts[class as usize] += 1;
            if class == Class::Exact {
                continue;
            }
            let example = Value::Object(vec![
                ("buffer", arg.into()),
                ("index", i.into()),
                ("class", class.name().into()),
                ("got", format!("{g:#010x}").into()),
                ("expected", format!("{w:#010x}").into()),
            ]);
            // Wrong words are always shown first.
            if class == Class::Wrong {
                self.examples.insert(0, example);
            } else {
                self.examples.push(example);
            }
            self.examples.truncate(EXAMPLES);
        }
    }
}

/// Write the buffers, dispatch once and compare everything. An error is a
/// failed or hot submission or damaged memory; wrong words are only tallied.
/// `outputs` receives every word of every output buffer.
fn execute<D: Device>(
    run: &mut Runner<D>,
    loaded: &Loaded,
    pool: &mut Pool<D>,
    case: &Case,
    tally: &mut Tally,
    time: &mut Option<u64>,
    outputs: &mut Vec<Value>,
) -> Result<(), String> {
    let words: Vec<usize> = case.args.iter().map(|a| a.len + GUARD).collect();
    let bufs = pool.reserve(run, &words)?;
    let mut before = Vec::new();
    for (arg, &buf) in case.args.iter().zip(&bufs) {
        let mut v = arg.input.clone().unwrap_or_else(|| vec![SENTINEL; arg.len]);
        v.resize(arg.len + GUARD, SENTINEL);
        run.dev.write(buf, 0, &v);
        before.push(v);
    }
    let ranges: Vec<_> = bufs
        .iter()
        .copied()
        .zip(case.args.iter().map(|a| a.len))
        .collect();
    let took = run.dispatch(loaded, &case.scalars, case.groups, &ranges)?;
    *time = Some(took.as_micros() as u64);

    let mut wrong_memory = None;
    for (i, ((arg, &buf), before)) in case.args.iter().zip(&bufs).zip(&before).enumerate() {
        let mut now = vec![0; before.len()];
        run.dev.read(buf, 0, &mut now);
        if now[arg.len..] != before[arg.len..] {
            wrong_memory = Some(format!("guard words after buffer {i} were written"));
        }
        match &arg.expected {
            Some(want) => {
                let float = loaded.pointers()[i].element == Element::F32;
                tally.compare(i, &now[..arg.len], want, float);
                outputs.push(Value::Object(vec![
                    ("buffer", i.into()),
                    ("got", now[..arg.len].to_vec().into()),
                    ("expected", want.words.clone().into()),
                ]));
            }
            None if now[..arg.len] != before[..arg.len] => {
                wrong_memory = Some(format!("input buffer {i} was written"));
            }
            None => {}
        }
    }
    wrong_memory.map_or(Ok(()), Err)
}

/// How one case went.
struct Ran {
    report: Value,
    counts: [u64; 4],
    /// A failed submission, heat or damaged memory: nothing more may run.
    stop: Option<String>,
}

impl Ran {
    /// What ends the suite.
    fn failure(&self) -> Option<String> {
        let wrong = self.counts[Class::Wrong as usize];
        let words = (wrong != 0).then(|| format!("{wrong} wrong words"));
        self.stop.clone().or(words)
    }
}

/// Run one case. `keep` puts every output word in the report.
fn run_case<D: Device>(
    run: &mut Runner<D>,
    loaded: &Loaded,
    pool: &mut Pool<D>,
    case: &Case,
    keep: bool,
) -> Ran {
    let mut tally = Tally::default();
    let mut time = None;
    let mut outputs = Vec::new();
    let done = execute(run, loaded, pool, case, &mut tally, &mut time, &mut outputs);
    let stop = done.err();
    let [exact, nan, denormal, wrong] = tally.counts;
    println!(
        "{} {:?} {}: exact {exact}, nan_bits {nan}, denormal {denormal}, wrong {wrong}{}",
        loaded.name,
        case.scalars,
        case.data,
        match &stop {
            Some(e) => format!(" FAILED: {e}"),
            None if wrong != 0 => " WRONG".to_string(),
            None => String::new(),
        }
    );
    for e in &tally.examples {
        println!("  {e}");
    }
    let mut fields = vec![
        ("scalars", case.scalars.clone().into()),
        ("data", case.data.into()),
        ("exact", exact.into()),
        ("nan_bits", nan.into()),
        ("denormal", denormal.into()),
        ("wrong", wrong.into()),
        ("us", time.into()),
        ("error", stop.clone().into()),
        ("differences", Value::Array(tally.examples)),
    ];
    if keep {
        fields.push(("outputs", Value::Array(outputs)));
    }
    Ran {
        report: Value::Object(fields),
        counts: tally.counts,
        stop,
    }
}

pub struct Outcome {
    pub report: Value,
    pub passed: bool,
}

/// Load every row and check its cases, before the GPU is used.
fn prepare<'a>(
    table: impl IntoIterator<Item = &'a Entry>,
) -> Result<Vec<(Loaded, Vec<Case>)>, String> {
    let mut rows = Vec::new();
    for entry in table {
        let loaded = load(entry)?;
        let cases = cases(entry, loaded.pointers())?;
        // A row that checks nothing must not pass.
        if cases.is_empty() {
            return Err(format!("{}: no suite cases", entry.name));
        }
        for c in &cases {
            check_case(&loaded, c)?;
        }
        rows.push((loaded, cases));
    }
    Ok(rows)
}

/// The parts of the report every command shares.
pub fn header<'a, D: Device>(
    run: &Runner<D>,
    table: impl IntoIterator<Item = &'a Entry>,
    clock_before: Option<u64>,
) -> Vec<(&'static str, Value)> {
    let packages: Vec<Value> = table
        .into_iter()
        .map(|e| {
            let vectors = match e.source {
                Source::Vectors(v) => Some(sha256::hex(v)),
                Source::Computed(_) => None,
            };
            Value::Object(vec![
                ("kernel", e.name.into()),
                ("sha256", sha256::hex(e.package).into()),
                ("vectors_sha256", vectors.into()),
            ])
        })
        .collect();
    vec![
        ("tool_commit", env!("KGSL_RUN_COMMIT").into()),
        ("chip_id", format!("{:#010x}", run.dev.chip_id()).into()),
        ("packages", Value::Array(packages)),
        ("gpu_hz_before", clock_before.into()),
        ("gpu_hz_after", run.dev.clock_hz().into()),
        ("gpu_mc_start", run.heat.start_mc.into()),
        ("gpu_mc_max", run.heat.max_mc.into()),
        ("gpu_mc_end", run.heat.last_mc.into()),
        ("submissions", run.submissions.into()),
    ]
}

pub fn print_header(header: &[(&'static str, Value)]) {
    for (k, v) in header {
        println!("{k}: {v}");
    }
}

pub fn run<D: Device>(run: &mut Runner<D>, table: &[Entry]) -> Outcome {
    let clock_before = run.dev.clock_hz();
    let mut kernels = Vec::new();
    let mut totals = [0u64; 4];
    let result = (|| {
        let rows = prepare(table)?;
        mem_write(run).map_err(|e| format!("memwrite: {e}"))?;
        let mut pool = Pool::new();
        for (loaded, cases) in &rows {
            let mut reports = Vec::new();
            let mut failed = None;
            for case in cases {
                let ran = run_case(run, loaded, &mut pool, case, false);
                let failure = ran.failure();
                reports.push(ran.report);
                if let Some(e) = failure {
                    failed = Some(format!("{} {:?}: {e}", loaded.name, case.scalars));
                    break;
                }
                for (t, c) in totals.iter_mut().zip(ran.counts) {
                    *t += c;
                }
            }
            kernels.push(Value::Object(vec![
                ("kernel", loaded.name.into()),
                ("passed", failed.is_none().into()),
                ("cases", Value::Array(reports)),
            ]));
            if let Some(e) = failed {
                return Err(e);
            }
        }
        Ok::<(), String>(())
    })();
    let passed = result.is_ok();
    let [exact, nan, denormal, wrong] = totals;
    let bit_exact = passed && nan + denormal + wrong == 0;
    let mut report = header(run, table, clock_before);
    print_header(&report);
    println!(
        "suite: {}; in passed cases exact {exact}, nan_bits {nan}, denormal {denormal}",
        match &result {
            Ok(()) if bit_exact => "PASSED, bit exact".to_string(),
            Ok(()) => "PASSED with NaN or denormal differences".to_string(),
            Err(e) => format!("FAILED at {e}"),
        }
    );
    let stream = result.is_err().then(|| {
        let hex = |w: &u32| format!("{w:08x}");
        run.last_stream.iter().map(hex).collect::<Vec<_>>()
    });
    report.extend([
        ("passed", passed.into()),
        ("bit_exact", bit_exact.into()),
        ("error", result.err().into()),
        ("nan_bits", nan.into()),
        ("denormal", denormal.into()),
        ("kernels", Value::Array(kernels)),
        ("failing_stream", stream.into()),
    ]);
    Outcome {
        report: Value::Object(report),
        passed,
    }
}

/// The rows of `probe`: every probe, then every `DP2ACC` row of the table.
pub fn probe_rows<'a>(probes: &'a [Entry], table: &'a [Entry]) -> Vec<&'a Entry> {
    let dp2 = table.iter().filter(|e| e.name.contains("_dp2"));
    probes.iter().chain(dp2).collect()
}

/// Run every row whatever its words; stop only for the device or memory.
pub fn probe<D: Device>(run: &mut Runner<D>, table: &[&Entry]) -> Outcome {
    let clock_before = run.dev.clock_hz();
    let mut kernels = Vec::new();
    let mut wrong_kernels: Vec<&str> = Vec::new();
    let result = (|| {
        let rows = prepare(table.iter().copied())?;
        mem_write(run).map_err(|e| format!("memwrite: {e}"))?;
        let mut pool = Pool::new();
        for (loaded, cases) in &rows {
            let mut reports = Vec::new();
            let mut wrong = 0;
            let mut stop = None;
            for case in cases {
                let ran = run_case(run, loaded, &mut pool, case, true);
                wrong += ran.counts[Class::Wrong as usize];
                reports.push(ran.report);
                if let Some(e) = ran.stop {
                    stop = Some(format!("{} {:?}: {e}", loaded.name, case.scalars));
                    break;
                }
            }
            let verdict = match (&stop, wrong) {
                (Some(_), _) => "STOPPED",
                (None, 0) => "right",
                (None, _) => "WRONG",
            };
            if wrong != 0 {
                wrong_kernels.push(loaded.name);
            }
            kernels.push(Value::Object(vec![
                ("kernel", loaded.name.into()),
                ("verdict", verdict.into()),
                ("wrong", wrong.into()),
                ("cases", Value::Array(reports)),
            ]));
            if let Some(e) = stop {
                return Err(e);
            }
        }
        Ok::<(), String>(())
    })();
    let passed = result.is_ok() && wrong_kernels.is_empty();
    let mut report = header(run, table.iter().copied(), clock_before);
    print_header(&report);
    println!(
        "probe: {}; rows with wrong words: {}",
        match &result {
            Ok(()) => "every row ran".to_string(),
            Err(e) => format!("STOPPED at {e}"),
        },
        if wrong_kernels.is_empty() {
            "none".to_string()
        } else {
            wrong_kernels.join(" ")
        }
    );
    let wrong: Vec<Value> = wrong_kernels.into_iter().map(Value::from).collect();
    report.extend([
        ("passed", passed.into()),
        ("error", result.err().into()),
        ("wrong_kernels", Value::Array(wrong)),
        ("kernels", Value::Array(kernels)),
    ]);
    Outcome {
        report: Value::Object(report),
        passed,
    }
}
