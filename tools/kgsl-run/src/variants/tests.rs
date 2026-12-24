//! The plan's arithmetic, and the inputs and expected words the phone run
//! builds. With `VARIANTS_DUMP=dir` the second test writes small cases as
//! vector files, which `tools/adreno-compiler/tests/host_exec.py dir` runs
//! through the real shader source: that checks this file's layouts and
//! references against the kernels.

use super::*;
use crate::vectors::{self, Buffer, Case, Periodic};

#[test]
fn the_phone_plan_covers_every_variant_once_per_shape() {
    let plan = phone_plan();
    for m in &plan.matrices {
        assert_eq!(m.cols % m.format.block(), 0, "{}", m.name);
        assert!(plan.variants.iter().any(|v| v.format == m.format));
        for &v in &plan.variants {
            for &t in plan.tokens.iter().filter(|&&t| runs(v, m, t)) {
                let parts = dispatches(v, m, t);
                let mut next = 0;
                for (scalars, groups) in &parts {
                    let (first, count) = (scalars[1] as usize, scalars[2] as usize);
                    assert_eq!((first, first % v.r), (next, 0), "{}", v.kernel);
                    assert!(groups[0] as usize * v.local * v.r >= count);
                    next += count;
                }
                assert_eq!(next, m.rows);
            }
        }
    }
    for v in &plan.variants {
        kernel(v.kernel).unwrap();
    }
}

fn dumped(v: Variant, rows: usize, blocks: usize, tokens: usize) -> Case {
    let mut rng = Rng(7 + rows as u64);
    let m = Matrix {
        name: "test",
        format: v.format,
        rows,
        cols: blocks * v.format.block(),
    };
    let w = Weights::new(v.format, rows * blocks, &mut rng);
    let x = activations(v.format, tokens, blocks, &mut rng);
    let (scale, data) = w.buffers(v, rows, blocks).unwrap();
    let parts = dispatches(v, &m, tokens);
    assert_eq!(parts.len(), 1);
    let (scalars, groups) = parts[0].clone();
    let whole = |words: Vec<u32>| Periodic {
        len: words.len(),
        stored: words,
    };
    let input = |words: Vec<u32>| Buffer {
        len: words.len(),
        input: Some(whole(words)),
        expected: None,
    };
    let y: Vec<u32> = (0..tokens * rows)
        .map(|i| expected(v, &w, &x, (&scale, &data), blocks, i / rows, i % rows))
        .collect();
    let mut buffers = vec![input(scale), input(data)];
    buffers.extend(x.into_iter().map(input));
    buffers.push(Buffer {
        len: y.len(),
        input: None,
        expected: Some(whole(y)),
    });
    Case {
        bench: false,
        scalars,
        groups,
        data_bytes: 0,
        ops: 0,
        buffers,
    }
}

#[test]
fn small_cases_for_every_variant() {
    let dump = std::env::var_os("VARIANTS_DUMP").map(std::path::PathBuf::from);
    let mut done: Vec<&str> = Vec::new();
    for v in VARIANTS {
        if done.contains(&v.kernel) {
            continue;
        }
        done.push(v.kernel);
        let tokens = if v.per == 0 { 1 } else { 5 };
        let blocks = if v.format == Format::Ternary { 19 } else { 37 };
        let cases = [dumped(v, 71, blocks, tokens)];
        let bytes = vectors::write(&cases);
        assert_eq!(vectors::parse(&bytes).unwrap(), cases);
        if let Some(dir) = &dump {
            std::fs::write(dir.join(format!("{}.bmtv", v.kernel)), bytes).unwrap();
        }
    }
    assert_eq!(done.len(), VARIANTS.len() - 1);
}

/// Takes every submission and computes nothing: outputs keep their fill.
#[derive(Default)]
pub(crate) struct Idle {
    buffers: Vec<Vec<u32>>,
}

impl Device for Idle {
    type Buf = usize;

    fn chip_id(&self) -> u32 {
        adreno::registers::A650_CHIP_ID
    }

    fn alloc(&mut self, words: usize) -> Result<usize, String> {
        self.buffers
            .push(vec![0; words.max(1).next_multiple_of(1024)]);
        Ok(self.buffers.len() - 1)
    }

    fn addr(&self, buf: usize) -> adreno::DeviceAddr {
        adreno::DeviceAddr((buf as u64 + 1) << 32)
    }

    fn words(&self, buf: usize) -> usize {
        self.buffers[buf].len()
    }

    fn write(&mut self, buf: usize, at: usize, data: &[u32]) {
        self.buffers[buf][at..at + data.len()].copy_from_slice(data);
    }

    fn read(&self, buf: usize, at: usize, data: &mut [u32]) {
        data.copy_from_slice(&self.buffers[buf][at..at + data.len()]);
    }

    fn begin(&mut self, _ib: usize, _dwords: usize) -> Result<(), String> {
        Ok(())
    }

    fn end(&mut self) -> Result<Duration, String> {
        // The runner's second allocation is its fence.
        self.buffers[1][0] = adreno::dispatch::FENCE_COMPLETE;
        Ok(Duration::from_micros(1))
    }

    fn zones(&mut self) -> Vec<Option<i64>> {
        vec![Some(40_000), Some(39_000)]
    }

    fn clock_hz(&self) -> Option<u64> {
        None
    }

    fn max_clock(&mut self, _on: bool) -> Result<(), String> {
        Ok(())
    }
}

/// Every variant and token count fits its buffers and is submitted, and words
/// the device never wrote are reported as wrong.
#[test]
fn the_whole_plan_is_submitted_and_unwritten_words_are_wrong() {
    let plan = Plan {
        matrices: vec![
            Matrix {
                name: "q4",
                format: Format::Q4,
                rows: 130,
                cols: 1536,
            },
            Matrix {
                name: "q8",
                format: Format::Q8,
                rows: 130,
                cols: 1536,
            },
            Matrix {
                name: "ternary",
                format: Format::Ternary,
                rows: 131,
                cols: 5120,
            },
        ],
        variants: VARIANTS.to_vec(),
        tokens: vec![1, 4, 16, 64],
        busy: Duration::ZERO,
        reps: 1,
        limit: Duration::from_secs(60),
    };
    let mut runner = Runner::new(Idle::default()).unwrap();
    assert_eq!(run(&mut runner, &plan), Ok(false));
}
