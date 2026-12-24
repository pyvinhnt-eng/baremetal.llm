//! A simulated device for host tests. It decodes the real command stream,
//! takes addresses and scalars from the constants that stream loads, and runs
//! each invocation the way the GLSL does. It tests this tool's plumbing
//! (binding, sizes, guards, reports), not the GPU.
//!
//! Rows with vector files are **not computed here**: the simulator replays the
//! expected words of the case whose scalars, groups and input words it was
//! given. That proves only the plumbing, never a kernel's maths.

use std::time::Duration;

use adreno::decode::{check, Packet};
use adreno::pm4::op;
use adreno::registers::{reg, A650_CHIP_ID};
use adreno::DeviceAddr;
use adreno_package::ParamKind;

use crate::gpu::{load, Device};
use crate::reference::{Flush, Math, IEEE};
use crate::table::{Entry, Source, PROBES, TABLE};
use crate::vectors::{self, Periodic};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    None,
    /// Flush denormal inputs and outputs to signed zero.
    FlushDenormals,
    /// One wrong bit in the first output word of this kernel.
    WrongBit(&'static str),
    /// One word past the end of the output of this kernel.
    Overrun(&'static str),
    /// The power constraint request fails.
    NoMaxClock,
    /// Submissions fail from this one on.
    Timeout(u64),
    Hot(u64),
}

/// Every row the tool can dispatch.
fn rows() -> impl Iterator<Item = &'static Entry> {
    TABLE.iter().chain(PROBES.iter())
}

pub struct Sim {
    /// The result of a submission not yet waited for.
    pending: Option<Result<Duration, String>>,
    buffers: Vec<Vec<u32>>,
    pub fault: Fault,
    pub submissions: u64,
    pub dispatched: Vec<&'static str>,
    /// `SP_CS_TEXMEMOBJ_BASE` of the dispatch being run.
    textures: u64,
    /// Every `max_clock` call, in order.
    pub clock_requests: Vec<bool>,
}

const BASE: u64 = 0x10_0000_0000;
const SPAN: u64 = 1 << 32;

impl Sim {
    pub fn new(fault: Fault) -> Sim {
        Sim {
            pending: None,
            buffers: Vec::new(),
            fault,
            submissions: 0,
            dispatched: Vec::new(),
            textures: 0,
            clock_requests: Vec::new(),
        }
    }

    fn locate(&self, addr: u64) -> (usize, usize) {
        let off = addr.checked_sub(BASE).expect("address below the arena");
        ((off / SPAN) as usize, (off % SPAN) as usize / 4)
    }

    fn get(&self, addr: u64, i: usize) -> u32 {
        let (b, at) = self.locate(addr);
        self.buffers[b][at + i]
    }

    fn set(&mut self, addr: u64, i: usize, v: u32) {
        let (b, at) = self.locate(addr);
        self.buffers[b][at + i] = v;
    }

    /// For a row with a vector file: find the case that was dispatched, by
    /// its scalars, groups and every input word, and return its expected
    /// words. Nothing is computed.
    fn replay(&self, kernel: &str, constants: &[u32], groups: [u32; 3]) -> Vec<(u64, usize, u32)> {
        // A kernel may have several rows, each with its own vector file.
        let rows: Vec<&Entry> = rows().filter(|e| e.name == kernel).collect();
        let entry = *rows.first().expect("unknown kernel");
        let cases: Vec<vectors::Case> = rows
            .iter()
            .flat_map(|e| match &e.source {
                Source::Vectors(bytes) => vectors::parse(bytes).unwrap(),
                Source::Computed(_) => panic!("no simulation of {kernel}"),
            })
            .collect();
        let loaded = load(entry).unwrap();
        let base = usize::from(loaded.package.push_const_dword);
        let dword = |p: &adreno_package::Param| base + usize::from(p.offset / 4);
        let scalars: Vec<u32> = loaded
            .package
            .params()
            .filter(|p| p.kind == ParamKind::Scalar)
            .map(|p| constants[dword(&p)])
            .collect();
        let addresses: Vec<u64> = loaded
            .pointers()
            .iter()
            .map(|p| {
                if p.texel {
                    // The base address in the texel buffer's descriptor.
                    let at = self.textures + u64::from(p.offset) * 64;
                    let (b, i) = self.locate(at);
                    let d = &self.buffers[b][i..i + 16];
                    u64::from(d[4]) | (u64::from(d[5]) << 32)
                } else {
                    let d = dword(p);
                    u64::from(constants[d]) | (u64::from(constants[d + 1]) << 32)
                }
            })
            .collect();
        let given = |addr: u64, v: &Periodic| (0..v.len).all(|i| self.get(addr, i) == v.get(i));
        let case = cases
            .into_iter()
            .find(|c| {
                c.scalars == scalars
                    && c.groups == groups
                    && c.buffers.len() == addresses.len()
                    && c.buffers
                        .iter()
                        .zip(&addresses)
                        .all(|(b, &a)| b.input.as_ref().is_none_or(|v| given(a, v)))
            })
            .unwrap_or_else(|| panic!("{kernel}: no case has these scalars, groups and inputs"));
        let mut writes = Vec::new();
        for (buffer, &addr) in case.buffers.iter().zip(&addresses) {
            if let Some(want) = &buffer.expected {
                writes.extend((0..want.len).map(|i| (addr, i, want.get(i))));
            }
        }
        writes
    }

    fn execute(&mut self, kernel: &'static str, constants: &[u32], groups: [u32; 3]) {
        let ptr = |d: usize| u64::from(constants[d]) | (u64::from(constants[d + 1]) << 32);
        let math = if self.fault == Fault::FlushDenormals {
            Math {
                input: Flush::Signed,
                output: Flush::Signed,
            }
        } else {
            IEEE
        };
        let f = f32::from_bits;
        let [gx, gy, _] = groups.map(|g| g as usize);
        let mut writes: Vec<(u64, usize, u32)> = Vec::new();
        match kernel {
            "noop" => {}
            "add_i32" | "add_f32" | "mul_f32" => {
                let (a, b, c, n) = (ptr(0), ptr(2), ptr(4), constants[6] as usize);
                for i in (0..gx * 64).filter(|&i| i < n) {
                    let (x, y) = (self.get(a, i), self.get(b, i));
                    let v = match kernel {
                        "add_i32" => x.wrapping_add(y),
                        "add_f32" => math.add(f(x), f(y)).to_bits(),
                        _ => math.mul(f(x), f(y)).to_bits(),
                    };
                    writes.push((c, i, v));
                }
            }
            "dot_f32" => {
                let (a, b, out, n) = (ptr(0), ptr(2), ptr(4), constants[6] as usize);
                for g in 0..gx {
                    let mut s: Vec<f32> = (0..64)
                        .map(|l| g * 64 + l)
                        .map(|i| {
                            if i < n {
                                math.mul(f(self.get(a, i)), f(self.get(b, i)))
                            } else {
                                0.0
                            }
                        })
                        .collect();
                    // Halving the live lanes is the same tree.
                    while s.len() > 1 {
                        s = s.chunks(2).map(|p| math.add(p[0], p[1])).collect();
                    }
                    writes.push((out, g, s[0].to_bits()));
                }
            }
            "gemv_f32" => {
                let (a, x, y) = (ptr(0), ptr(2), ptr(4));
                let (rows, cols) = (constants[6] as usize, constants[7] as usize);
                for row in (0..gx * 64).filter(|&r| r < rows) {
                    let mut acc = 0f32;
                    for c in 0..cols {
                        let p = math.mul(f(self.get(a, row * cols + c)), f(self.get(x, c)));
                        acc = math.add(p, acc);
                    }
                    writes.push((y, row, acc.to_bits()));
                }
            }
            "gemm_f32" => {
                let (a, b, out) = (ptr(0), ptr(2), ptr(4));
                let [m, n, k] = [6, 7, 8].map(|d| constants[d] as usize);
                for row in (0..gy * 8).filter(|&r| r < m) {
                    for col in (0..gx * 8).filter(|&c| c < n) {
                        let mut acc = 0f32;
                        for i in 0..k {
                            let x = f(self.get(a, row * k + i));
                            let y = f(self.get(b, i * n + col));
                            acc = math.add(math.mul(x, y), acc);
                        }
                        writes.push((out, row * n + col, acc.to_bits()));
                    }
                }
            }
            other => writes = self.replay(other, constants, groups),
        }
        if let Some(&(c, i, v)) = writes.first() {
            if self.fault == Fault::WrongBit(kernel) {
                writes.push((c, i, v ^ 0x0100_0000));
            }
            if self.fault == Fault::Overrun(kernel) {
                let past = writes.iter().map(|w| w.1).max().unwrap_or(0) + 1;
                writes.push((c, past, v));
            }
        }
        for (addr, i, v) in writes {
            self.set(addr, i, v);
        }
    }
}

impl Sim {
    fn complete(&mut self, ib: usize, dwords: usize) -> Result<Duration, String> {
        self.submissions += 1;
        if matches!(self.fault, Fault::Timeout(n) if self.submissions >= n) {
            return Err("simulated timeout".into());
        }
        let stream = self.buffers[ib][..dwords].to_vec();
        let mut constants = vec![0u32; 1024];
        let mut code = 0u64;
        let mut groups = None;
        let mut textures = 0u64;
        let mut writes = Vec::new();
        check(&stream, |p| {
            let Packet::Op { opcode, payload } = p else {
                return;
            };
            match opcode {
                op::MEM_WRITE => writes.push((payload.to_vec(), groups.is_some())),
                op::EVENT_WRITE if payload.len() == 4 => {
                    writes.push((payload[1..].to_vec(), true));
                }
                op::CONTEXT_REG_BUNCH => {
                    for pair in payload.chunks(2) {
                        if pair[0] == reg::SP_CS_BASE {
                            code = (code & !0xffff_ffff) | u64::from(pair[1]);
                        } else if pair[0] == reg::SP_CS_BASE + 1 {
                            code = (code & 0xffff_ffff) | (u64::from(pair[1]) << 32);
                        } else if pair[0] == reg::SP_CS_TEXMEMOBJ_BASE {
                            textures = (textures & !0xffff_ffff) | u64::from(pair[1]);
                        } else if pair[0] == reg::SP_CS_TEXMEMOBJ_BASE + 1 {
                            textures = (textures & 0xffff_ffff) | (u64::from(pair[1]) << 32);
                        }
                    }
                }
                // Shader constants; texture state is another state block.
                op::LOAD_STATE6_FRAG
                    if (payload[0] >> 14) & 3 == 1 && (payload[0] >> 18) & 0xf == 13 =>
                {
                    let at = (payload[0] & 0x3fff) as usize * 4;
                    constants[at..at + payload.len() - 3].copy_from_slice(&payload[3..]);
                }
                op::EXEC_CS => groups = Some([payload[1], payload[2], payload[3]]),
                _ => {}
            }
        })
        .map_err(|e| format!("stream does not decode: {e:?}"))?;
        if let Some(groups) = groups {
            // Which package is at SP_CS_BASE.
            let (b, _) = self.locate(code);
            let kernel = rows()
                .find(|e| {
                    let bytes = load(e).unwrap().package.code();
                    bytes
                        .chunks(4)
                        .zip(&self.buffers[b])
                        .all(|(c, &w)| c == w.to_le_bytes())
                })
                .ok_or("unknown code")?
                .name;
            self.dispatched.push(kernel);
            self.textures = textures;
            self.execute(kernel, &constants, groups);
        }
        for (w, _) in writes {
            let addr = u64::from(w[0]) | (u64::from(w[1]) << 32);
            self.set(addr, 0, w[2]);
        }
        Ok(Duration::from_micros(100))
    }
}

impl Device for Sim {
    type Buf = usize;

    fn chip_id(&self) -> u32 {
        A650_CHIP_ID
    }

    fn alloc(&mut self, words: usize) -> Result<usize, String> {
        // Whole pages, as the real allocator.
        self.buffers
            .push(vec![0; words.max(1).next_multiple_of(1024)]);
        Ok(self.buffers.len() - 1)
    }

    fn addr(&self, buf: usize) -> DeviceAddr {
        DeviceAddr(BASE + buf as u64 * SPAN)
    }

    fn words(&self, buf: usize) -> usize {
        self.buffers[buf].len()
    }

    fn write(&mut self, buf: usize, at: usize, data: &[u32]) {
        assert!(self.pending.is_none(), "written while running");
        self.buffers[buf][at..at + data.len()].copy_from_slice(data);
    }

    fn read(&self, buf: usize, at: usize, data: &mut [u32]) {
        assert!(self.pending.is_none(), "read while running");
        data.copy_from_slice(&self.buffers[buf][at..at + data.len()]);
    }

    fn begin(&mut self, ib: usize, dwords: usize) -> Result<(), String> {
        assert!(self.pending.is_none(), "submitted while running");
        let result = self.complete(ib, dwords);
        self.pending = Some(result);
        Ok(())
    }

    fn end(&mut self) -> Result<Duration, String> {
        self.pending.take().expect("nothing was submitted")
    }

    fn zones(&mut self) -> Vec<Option<i64>> {
        let hot = matches!(self.fault, Fault::Hot(n) if self.submissions >= n);
        vec![Some(if hot { 70_000 } else { 40_000 }), Some(39_000)]
    }

    fn clock_hz(&self) -> Option<u64> {
        None
    }

    fn max_clock(&mut self, on: bool) -> Result<(), String> {
        self.clock_requests.push(on);
        if on && self.fault == Fault::NoMaxClock {
            return Err("simulated refusal".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::Runner;
    use crate::json::Value;
    use crate::table::{Bench, Computed, Entry, Source};
    use crate::vectors::{self, Case, Periodic};
    use crate::{bench, suite};

    fn run_table(fault: Fault, table: &[Entry]) -> (suite::Outcome, Runner<Sim>) {
        let mut r = Runner::new(Sim::new(fault)).unwrap();
        (suite::run(&mut r, table), r)
    }

    fn run(fault: Fault) -> (suite::Outcome, Runner<Sim>) {
        run_table(fault, &TABLE)
    }

    fn text<'a>(v: &'a Value, key: &str) -> &'a str {
        match v.get(key) {
            Some(Value::Str(s)) => s,
            other => panic!("{key}: {other:?}"),
        }
    }

    #[test]
    fn a_correct_device_passes_bit_exact() {
        let (o, r) = run(Fault::None);
        assert!(o.passed, "{:?}", o.report.get("error"));
        assert_eq!(o.report.get("bit_exact"), Some(&Value::Bool(true)));
        assert_eq!(o.report.get("failing_stream"), Some(&Value::Null));
        // Every row ran, in order.
        let mut order = r.dev.dispatched.clone();
        order.dedup();
        assert_eq!(order, TABLE.iter().map(|e| e.name).collect::<Vec<_>>());
    }

    fn vector_rows() -> impl Iterator<Item = (&'static str, [Entry; 1])> {
        rows().filter_map(|e| match e.source {
            Source::Vectors(v) => Some((
                e.name,
                [Entry {
                    name: e.name,
                    package: e.package,
                    source: Source::Vectors(v),
                }],
            )),
            Source::Computed(_) => None,
        })
    }

    /// Binding, groups, scalars, guards and comparison of every vector row.
    /// The simulator replays the expected words, so this says nothing about
    /// what the kernels compute.
    #[test]
    fn vector_rows_replay_expected_words_and_prove_only_plumbing() {
        assert_eq!(vector_rows().count(), 58 + PROBES.len());
        for (name, one) in vector_rows() {
            let (o, r) = run_table(Fault::None, &one);
            assert!(o.passed, "{name}: {:?}", o.report.get("error"));
            assert!(r.dev.dispatched.iter().all(|&k| k == name));

            // Its bench cases, where it has them, fit the package too.
            let Source::Vectors(bytes) = one[0].source else {
                unreachable!()
            };
            if vectors::parse(bytes).unwrap().iter().any(|c| c.bench) {
                let mut r = Runner::new(Sim::new(Fault::None)).unwrap();
                let o = bench::run(&mut r, &one, &small_plan());
                assert!(o.passed, "{name}: {:?}", o.report.get("error"));
            }

            // A wrong or a stray word from the device is still reported.
            for (fault, words) in [
                (Fault::WrongBit(name), "wrong words"),
                (Fault::Overrun(name), "guard words"),
            ] {
                let (o, _) = run_table(fault, &one);
                assert!(!o.passed, "{name}");
                let error = text(&o.report, "error");
                assert!(error.contains(words), "{name}: {error}");
            }
        }
    }

    #[test]
    #[should_panic(expected = "no case has these scalars, groups and inputs")]
    fn replay_refuses_arguments_no_case_has() {
        let sim = Sim::new(Fault::None);
        sim.replay("dot_ss_i32", &[0; 1024], [1, 1, 1]);
    }

    #[test]
    fn flushed_denormals_are_reported_and_do_not_stop_the_run() {
        let (o, _) = run(Fault::FlushDenormals);
        assert!(o.passed, "{:?}", o.report.get("error"));
        assert_eq!(o.report.get("bit_exact"), Some(&Value::Bool(false)));
        assert!(matches!(o.report.get("denormal"), Some(Value::Int(n)) if *n > 0));
    }

    #[test]
    fn the_first_failure_stops_the_suite() {
        for (fault, words) in [
            (Fault::WrongBit("mul_f32"), "wrong words"),
            (Fault::Overrun("mul_f32"), "guard words"),
        ] {
            let (o, r) = run(fault);
            assert!(!o.passed);
            let error = text(&o.report, "error");
            assert!(
                error.starts_with("mul_f32") && error.contains(words),
                "{error}"
            );
            assert!(!r.dev.dispatched.contains(&"dot_f32"));
            assert!(matches!(
                o.report.get("failing_stream"),
                Some(Value::Array(_))
            ));
        }
    }

    fn verdicts(o: &suite::Outcome) -> Vec<(String, String)> {
        let Some(Value::Array(kernels)) = o.report.get("kernels") else {
            panic!("no kernels");
        };
        kernels
            .iter()
            .map(|k| (text(k, "kernel").into(), text(k, "verdict").into()))
            .collect()
    }

    fn run_probe(fault: Fault) -> (suite::Outcome, Runner<Sim>) {
        let mut r = Runner::new(Sim::new(fault)).unwrap();
        let rows = suite::probe_rows(&PROBES, &TABLE);
        (suite::probe(&mut r, &rows), r)
    }

    #[test]
    fn probe_runs_every_probe_and_dp2_row_and_keeps_all_words() {
        let rows = suite::probe_rows(&PROBES, &TABLE);
        for e in &PROBES {
            assert!(rows.iter().any(|r| r.name == e.name));
        }
        for e in TABLE.iter().filter(|e| e.name.contains("_dp2")) {
            assert!(rows.iter().any(|r| r.name == e.name), "{}", e.name);
        }
        let (o, r) = run_probe(Fault::None);
        assert!(o.passed, "{:?}", o.report.get("error"));
        assert!(verdicts(&o).iter().all(|v| v.1 == "right"));
        let mut order = r.dev.dispatched.clone();
        order.dedup();
        let mut names: Vec<_> = rows.iter().map(|e| e.name).collect();
        names.dedup();
        assert_eq!(order, names);
    }

    #[test]
    fn probe_continues_after_wrong_words() {
        let (clean, clean_run) = run_probe(Fault::None);
        for name in ["probe_regs_mov", "gemv_q4_0_dp2"] {
            let (o, r) = run_probe(Fault::WrongBit(name));
            assert!(!o.passed);
            assert_eq!(o.report.get("error"), Some(&Value::Null));
            assert_eq!(r.dev.submissions, clean_run.dev.submissions);
            assert_eq!(verdicts(&o).len(), verdicts(&clean).len());
            let wrong: Vec<_> = verdicts(&o)
                .into_iter()
                .filter(|v| v.1 == "WRONG")
                .collect();
            assert_eq!(wrong, [(name.to_string(), "WRONG".to_string())]);
            // The wrong word itself is in the report.
            assert_ne!(o.report.to_string(), clean.report.to_string());
        }
        // Every output word, not only the differing ones.
        let Some(Value::Array(kernels)) = clean.report.get("kernels") else {
            panic!("no kernels");
        };
        let Some(Value::Array(cases)) = kernels[0].get("cases") else {
            panic!("no cases");
        };
        let Some(Value::Array(outputs)) = cases[0].get("outputs") else {
            panic!("no outputs");
        };
        // probe_regs_mov: 288 cases of 64 fibers.
        assert!(matches!(outputs[0].get("got"), Some(Value::Array(w)) if w.len() == 18432));
    }

    #[test]
    fn probe_stops_on_damage_timeout_and_heat() {
        let (o, r) = run_probe(Fault::Overrun("probe_regs_mov"));
        assert!(!o.passed);
        assert!(text(&o.report, "error").contains("guard words"));
        assert_eq!(r.dev.dispatched.last(), Some(&"probe_regs_mov"));
        assert_eq!(verdicts(&o).last().unwrap().1, "STOPPED");
        for fault in [Fault::Timeout(5), Fault::Hot(5)] {
            let (o, r) = run_probe(fault);
            assert!(!o.passed);
            assert_eq!(r.dev.submissions, 5);
        }
    }

    #[test]
    fn timeouts_and_heat_stop_everything() {
        for fault in [Fault::Timeout(5), Fault::Hot(5)] {
            let (o, mut r) = run(fault);
            assert!(!o.passed);
            assert_eq!(r.dev.submissions, 5);
            assert!(r.submit(&[]).unwrap_err().contains("stopped earlier"));
            assert_eq!(r.dev.submissions, 5);
        }
        assert!(Runner::new(Sim::new(Fault::Hot(0))).is_err());
    }

    /// A vector file for add_f32: a short case, a long one stored as a
    /// period, and a bench case.
    fn add_vectors(wrong: bool) -> &'static [u8] {
        let case = |n: usize, stored: usize, bench| {
            let a: Vec<u32> = (0..stored).map(|i| (i as f32 + 0.5).to_bits()).collect();
            let b: Vec<u32> = (0..stored).map(|i| (i as f32 * -3.0).to_bits()).collect();
            let mut c = crate::reference::add_f32(IEEE, &a, &b);
            if wrong {
                c[0] ^= 1;
            }
            let buffer = |input: Option<Vec<u32>>, expected: Option<Vec<u32>>| vectors::Buffer {
                len: n,
                input: input.map(|stored| Periodic { stored, len: n }),
                expected: expected.map(|stored| Periodic { stored, len: n }),
            };
            Case {
                bench,
                scalars: vec![n as u32],
                groups: [n.div_ceil(64) as u32, 1, 1],
                data_bytes: 8 * n as u64,
                ops: n as u64,
                buffers: vec![
                    buffer(Some(a), None),
                    buffer(Some(b), None),
                    buffer(None, Some(c)),
                ],
            }
        };
        let cases = [
            case(65, 65, false),
            case(5000, 7, false),
            case(3000, 11, true),
        ];
        vectors::write(&cases).leak()
    }

    fn vector_row(bytes: &'static [u8]) -> [Entry; 1] {
        [Entry {
            name: "add_f32_vectors",
            package: TABLE[2].package,
            source: Source::Vectors(bytes),
        }]
    }

    /// A new kernel is a row with a package and a vector file.
    #[test]
    fn a_vector_row_runs_in_suite_and_bench() {
        let table = vector_row(add_vectors(false));
        let (o, r) = run_table(Fault::None, &table);
        assert!(o.passed, "{:?}", o.report.get("error"));
        assert_eq!(r.dev.dispatched, ["add_f32", "add_f32"]);
        let mut r = Runner::new(Sim::new(Fault::None)).unwrap();
        let o = bench::run(&mut r, &table, &small_plan());
        assert!(o.passed, "{:?}", o.report.get("error"));
        // The ramp run and two repeats.
        assert_eq!(r.dev.dispatched.len(), 3);

        let table = vector_row(add_vectors(true));
        assert!(!run_table(Fault::None, &table).0.passed);
        let mut r = Runner::new(Sim::new(Fault::None)).unwrap();
        assert!(!bench::run(&mut r, &table, &small_plan()).passed);
    }

    #[test]
    fn vectors_that_do_not_fit_the_package_are_refused_before_the_gpu() {
        // add_f32's vectors on the gemv package: other scalar count.
        let table = [Entry {
            name: "mismatch",
            package: TABLE[5].package,
            source: Source::Vectors(add_vectors(false)),
        }];
        let (o, r) = run_table(Fault::None, &table);
        assert!(!o.passed);
        assert!(text(&o.report, "error").contains("does not match"));
        assert_eq!(r.dev.submissions, 0);
        let (o, r) = run_table(Fault::None, &vector_row(b"BMTV"));
        assert!(!o.passed && r.dev.submissions == 0);
        // Only bench cases: the suite would check nothing.
        let mut cases = vectors::parse(add_vectors(false)).unwrap();
        cases.retain(|c| c.bench);
        let (o, r) = run_table(Fault::None, &vector_row(vectors::write(&cases).leak()));
        assert!(text(&o.report, "error").contains("no suite cases"));
        assert_eq!(r.dev.submissions, 0);
    }

    fn small_plan() -> bench::Plan {
        bench::Plan {
            noop_repeats: 3,
            repeats: 2,
            warmup: std::time::Duration::ZERO,
        }
    }

    /// The table's gemv row at sizes a test can afford.
    fn small_gemv() -> [Entry; 1] {
        let Source::Computed(c) = &TABLE[5].source else {
            panic!("gemv is computed");
        };
        let bench = c.bench.as_ref().unwrap();
        [Entry {
            name: "gemv_f32",
            package: TABLE[5].package,
            source: Source::Computed(Computed {
                sizes: c.sizes,
                data: c.data,
                shape: c.shape,
                inputs: c.inputs,
                output: c.output,
                bench: Some(Bench {
                    sizes: &[&[70, 33], &[140, 33]],
                    cost: bench.cost,
                    sample: bench.sample,
                }),
            }),
        }]
    }

    #[test]
    fn the_phone_plan_repeats() {
        let plan = bench::Plan::PHONE;
        assert!(plan.repeats >= 20 && plan.noop_repeats >= plan.repeats);
        assert!(plan.warmup.as_millis() >= 300);
    }

    #[test]
    fn bench_warms_up_and_stops_at_any_wrong_row() {
        let row = |name: &str| {
            let e = TABLE.iter().find(|e| e.name == name).unwrap();
            let Source::Vectors(v) = e.source else {
                panic!("{name}")
            };
            Entry {
                name: e.name,
                package: e.package,
                source: Source::Vectors(v),
            }
        };
        let plan = bench::Plan {
            warmup: std::time::Duration::from_millis(5),
            ..small_plan()
        };
        let table = [row("gemv_q4_0_dp2"), row("gemv_q4_0_i32")];
        for (bad, ran) in [("gemv_q4_0_dp2", 1), ("gemv_q4_0_i32", 2)] {
            let mut r = Runner::new(Sim::new(Fault::WrongBit(bad))).unwrap();
            let o = bench::run(&mut r, &table, &plan);
            assert!(!o.passed, "{bad}");
            assert!(text(&o.report, "error").starts_with(bad));
            let Some(Value::Array(sections)) = o.report.get("sections") else {
                panic!("no sections");
            };
            assert_eq!(sections.len(), ran);
            let last = sections[ran - 1].get("result").unwrap();
            assert_eq!(text(last, "verdict"), "WRONG");
            assert_eq!(r.dev.dispatched.contains(&"gemv_q4_0_i32"), ran == 2);
            // The warm-up is reported over time.
            assert!(matches!(last.get("warmup_series"), Some(Value::Array(s)) if !s.is_empty()));
        }
        // Guard damage stops it too.
        let mut r = Runner::new(Sim::new(Fault::Overrun("gemv_q4_0_dp2"))).unwrap();
        let o = bench::run(&mut r, &table, &plan);
        assert!(text(&o.report, "error").contains("guard words"));
        assert!(!r.dev.dispatched.contains(&"gemv_q4_0_i32"));
    }

    #[test]
    fn max_clock_is_requested_only_when_asked_and_always_released() {
        let table = small_gemv();
        let bench = |fault, max| {
            let mut r = Runner::new(Sim::new(fault)).unwrap();
            let o = bench::run_at(&mut r, &table, &small_plan(), max);
            (o, r.dev.clock_requests.clone(), r.dev.submissions)
        };
        let (o, requests, _) = bench(Fault::None, false);
        assert!(o.unwrap().passed && requests.is_empty());
        let (o, requests, _) = bench(Fault::None, true);
        let o = o.unwrap();
        assert!(o.passed);
        assert_eq!(o.report.get("max_clock_released"), Some(&Value::Bool(true)));
        assert_eq!(requests, [true, false]);
        // A timeout or heat ends the run, not the release.
        for fault in [Fault::Timeout(3), Fault::Hot(3)] {
            let (o, requests, _) = bench(fault, true);
            assert!(!o.unwrap().passed);
            assert_eq!(requests, [true, false]);
        }
        // A refused request runs nothing.
        let (o, requests, submissions) = bench(Fault::NoMaxClock, true);
        assert!(o.is_err());
        assert_eq!((requests, submissions), (vec![true, false], 0));
    }

    #[test]
    fn bench_runs_and_samples() {
        let table = small_gemv();
        let mut r = Runner::new(Sim::new(Fault::None)).unwrap();
        let o = bench::run(&mut r, &table, &small_plan());
        assert!(o.passed, "{:?}", o.report.get("error"));
        let mut r = Runner::new(Sim::new(Fault::WrongBit("gemv_f32"))).unwrap();
        let o = bench::run(&mut r, &table, &small_plan());
        assert!(!o.passed);
        assert!(text(&o.report, "error").starts_with("gemv_f32"));
    }

    #[test]
    fn dispatch_checks_buffer_lengths_before_submitting() {
        let mut r = Runner::new(Sim::new(Fault::None)).unwrap();
        let loaded = load(&TABLE[5]).unwrap();
        let big = r.dev.alloc(4096).unwrap();
        let small = r.dev.alloc(1024).unwrap();
        let ok = [(big, 2048), (small, 32), (small, 64)];
        for bad in [
            // A buffer shorter than asked, none, or one too few.
            vec![(small, 2048), (small, 32), (small, 64)],
            vec![(big, 2048), (small, 0), (small, 64)],
            ok[..2].to_vec(),
        ] {
            assert!(r.dispatch(&loaded, &[64, 32], [1, 1, 1], &bad).is_err());
        }
        assert!(r.dispatch(&loaded, &[64], [1, 1, 1], &ok).is_err());
        assert!(r.dispatch(&loaded, &[64, 32], [0, 1, 1], &ok).is_err());
        assert_eq!(r.dev.submissions, 0);
        assert!(r.dispatch(&loaded, &[64, 32], [1, 1, 1], &ok).is_ok());
    }
}
