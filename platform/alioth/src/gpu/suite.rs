//! `gpu-suite`: the kernels `crates/gpu-offload` dispatches, against their
//! committed test vectors.

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use adreno_package::Element;
use gpu_runner::gpu::{self, load, Runner};
use gpu_runner::vectors;

macro_rules! row {
    ($name:literal, $file:literal) => {
        (
            $name,
            include_bytes!(concat!(
                "../../../../tools/adreno-compiler/artifacts/",
                $name,
                ".akp"
            )) as &[u8],
            include_bytes!(concat!(
                "../../../../tools/kgsl-run/vectors/",
                $file,
                ".bmtv"
            )) as &[u8],
        )
    };
}

/// Kernel, package and vectors: everything `gpu_offload::FORMATS` names.
static TABLE: [(&str, &[u8], &[u8]); 12] = [
    row!("gemv_q4_0_dp2", "gemv_q4_0"),
    row!("gemm_q4_0_dp2", "gemm_q4_0"),
    row!("gemv_q8_0_dp2", "gemv_q8_0"),
    row!("gemm_q8_0_dp2", "gemm_q8_0"),
    row!("gemv_tq1_0_dp2", "gemv_tq1_0"),
    row!("gemm_tq1_0_dp2", "gemm_tq1_0_dp2"),
    row!("gemv_q4r4s_dp2", "gemv_q4r4s"),
    row!("gemm_q4r4_dp2", "gemm_q4r4"),
    row!("gemv_t2r4s_dp2", "gemv_t2r4s"),
    row!("gemm_t2r4_dp2", "gemm_t2r4"),
    row!("gemv_t2r4g_tex_dp2", "gemv_t2r4g_tex"),
    row!("gemm_t2r4t4sw_tex_dp2", "gemm_t2r4t4sw_tex"),
];

/// Written around and into outputs before each run. The vectors expect it where
/// a kernel must write nothing.
const SENTINEL: u32 = 0xa5a5_a5a5;
const GUARD: usize = 16;

/// Equal, or a denormal float the GPU made zero.
fn same(got: u32, want: u32, float: bool) -> bool {
    got == want || (float && f32::from_bits(want).is_subnormal() && got & 0x7fff_ffff == 0)
}

/// What one case gave.
struct Outcome {
    words: usize,
    wrong: usize,
    us: u64,
    /// Runs of wrong words, each with its first word.
    first: Vec<Difference>,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)] // Read by `Debug`.
struct Difference {
    buffer: usize,
    from: usize,
    to: usize,
    got: u32,
    want: u32,
}

fn run_case<D: gpu::Device>(
    run: &mut Runner<D>,
    kernel: &gpu::Loaded,
    case: &vectors::Case,
) -> Result<Outcome, String> {
    let params = kernel.pointers();
    let matches = case.buffers.len() == params.len()
        && case
            .buffers
            .iter()
            .zip(params)
            .all(|(b, p)| b.input.is_some() == p.read && b.expected.is_some() == p.write);
    if !matches {
        return Err("the case does not match the package".into());
    }
    let mut held = Vec::new();
    for b in &case.buffers {
        let mut words = match &b.input {
            Some(p) => p.expand(),
            None => vec![SENTINEL; b.len],
        };
        words.resize(b.len + GUARD, SENTINEL);
        let buf = run.dev.alloc(words.len())?;
        run.dev.write(buf, 0, &words);
        held.push((buf, b.len));
    }
    let took = run.dispatch(kernel, &case.scalars, case.groups, &held)?;
    let mut out = Outcome {
        words: 0,
        wrong: 0,
        us: took.as_micros() as u64,
        first: Vec::new(),
    };
    for (n, ((b, &(buf, len)), p)) in case.buffers.iter().zip(&held).zip(params).enumerate() {
        let mut now = vec![0; len + GUARD];
        run.dev.read(buf, 0, &mut now);
        // Inputs and the words after every buffer must be unchanged.
        let expected = b.expected.as_ref().or(b.input.as_ref());
        let float = b.expected.is_some() && p.element == Element::F32;
        for (i, &got) in now.iter().enumerate() {
            let want = match expected {
                Some(w) if i < len => w.get(i),
                _ => SENTINEL,
            };
            if same(got, want, float && i < len) {
                continue;
            }
            out.wrong += 1;
            match out.first.last_mut() {
                Some(d) if d.buffer == n && d.to + 1 == i => d.to = i,
                _ => out.first.push(Difference {
                    buffer: n,
                    from: i,
                    to: i,
                    got,
                    want,
                }),
            }
        }
        out.words += if b.expected.is_some() { len } else { 0 };
    }
    for (buf, _) in held {
        run.dev.free(buf);
    }
    Ok(out)
}

/// Run every kernel's cases; stop at the first failed submission. `print` gets
/// one line per kernel, and the first differences.
pub fn suite<D: gpu::Device>(
    run: &mut Runner<D>,
    print: &mut dyn FnMut(core::fmt::Arguments<'_>),
) -> Result<(), String> {
    let mut bad = 0;
    for (name, package, file) in TABLE {
        let kernel = load(name, package)?;
        let cases = vectors::parse(file).map_err(String::from)?;
        let (mut words, mut wrong) = (0, 0);
        // The largest case, for its rate.
        let mut best = (0, 1);
        let count = cases.len();
        for case in &cases {
            let o = run_case(run, &kernel, case)
                .map_err(|e| format!("{name} {:?}: {e}", case.scalars))?;
            for d in o.first.iter().take(4) {
                print(format_args!("{name} {:?} {d:x?}", case.scalars));
            }
            words += o.words;
            wrong += o.wrong;
            if case.ops > best.0 {
                best = (case.ops, o.us.max(1));
            }
        }
        print(format_args!(
            "{name}: {count} cases, {words} words, {wrong} wrong, {} Mop/s, {:?} mC",
            best.0 / best.1,
            run.heat.last_mc.unwrap_or(0)
        ));
        bad += wrong;
    }
    if bad != 0 {
        return Err(format!("{bad} wrong words"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: usize = 4096;

    #[test]
    fn every_case_matches_its_package_and_fits_the_arena() {
        for (name, package, file) in TABLE {
            let kernel = load(name, package).unwrap();
            for case in vectors::parse(file).unwrap() {
                assert_eq!(case.scalars.len(), kernel.scalar_count(), "{name}");
                assert_eq!(case.buffers.len(), kernel.pointers().len(), "{name}");
                for (b, p) in case.buffers.iter().zip(kernel.pointers()) {
                    assert_eq!((b.input.is_some(), b.expected.is_some()), (p.read, p.write));
                }
                let bytes: usize = case
                    .buffers
                    .iter()
                    .map(|b| 4 * (b.len + GUARD) + PAGE)
                    .sum();
                assert!(bytes < 32 << 20, "{name}: {bytes}");
            }
        }
    }

    #[test]
    fn only_a_flushed_denormal_may_differ() {
        assert!(same(5, 5, false));
        assert!(!same(0, 5, false));
        assert!(same(0x8000_0000, 0x8000_0005, true));
        assert!(!same(0, 1.0f32.to_bits(), true));
    }
}
