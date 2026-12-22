//! Core microbenchmarks shared by every edition (bare-metal perfprobe and
//! `bmllm kbench`), for comparing the same core under different system
//! software. Each returns the number of loop iterations executed.

use core::arch::asm;

/// Dependent store -> load round trips through a 16-byte stack slot
/// (`str q; ldr q`), the pattern of register spills: measures
/// store-to-load forwarding latency.
pub fn spill_chain(iters: u64) -> u64 {
    let mut buf = [0u8; 64];
    let p = buf.as_mut_ptr();
    let mut n = iters;
    // SAFETY: stores/loads stay inside the local 64-byte buffer; v0 is
    // declared clobbered.
    unsafe {
        asm!(
            "movi v0.16b, #1",
            "2:",
            "str q0, [{p}]",
            "ldr q0, [{p}]",
            "str q0, [{p}, #16]",
            "ldr q0, [{p}, #16]",
            "subs {n}, {n}, #1",
            "b.ne 2b",
            p = in(reg) p,
            n = inout(reg) n,
            out("v0") _,
            options(nostack),
        );
    }
    let _ = n;
    core::hint::black_box(&buf);
    iters
}

/// Independent 16-byte loads from a 4 KiB L1-resident buffer, 8 per
/// iteration: L1 load throughput.
pub fn l1_loads(iters: u64) -> u64 {
    let buf = [1u8; 4096];
    let p = buf.as_ptr();
    let mut n = iters;
    // SAFETY: loads stay inside the local 4 KiB buffer (offsets < 128).
    unsafe {
        asm!(
            "2:",
            "ldr q0, [{p}]", "ldr q1, [{p}, #16]", "ldr q2, [{p}, #32]", "ldr q3, [{p}, #48]",
            "ldr q4, [{p}, #64]", "ldr q5, [{p}, #80]", "ldr q6, [{p}, #96]", "ldr q7, [{p}, #112]",
            "subs {n}, {n}, #1",
            "b.ne 2b",
            p = in(reg) p,
            n = inout(reg) n,
            out("v0") _, out("v1") _, out("v2") _, out("v3") _,
            out("v4") _, out("v5") _, out("v6") _, out("v7") _,
            options(nostack, readonly),
        );
    }
    let _ = n;
    iters
}

/// Independent stores + loads to different lines of a 4 KiB buffer, 4 of
/// each per iteration: L1 store/load mix throughput.
pub fn l1_store_load(iters: u64) -> u64 {
    let mut buf = [0u8; 4096];
    let p = buf.as_mut_ptr();
    let mut n = iters;
    // SAFETY: accesses stay inside the local 4 KiB buffer (offsets < 2048).
    unsafe {
        asm!(
            "movi v0.16b, #1",
            "2:",
            "str q0, [{p}]", "ldr q1, [{p}, #512]",
            "str q0, [{p}, #1024]", "ldr q2, [{p}, #1536]",
            "str q0, [{p}, #64]", "ldr q3, [{p}, #576]",
            "str q0, [{p}, #1088]", "ldr q4, [{p}, #1600]",
            "subs {n}, {n}, #1",
            "b.ne 2b",
            p = in(reg) p,
            n = inout(reg) n,
            out("v0") _, out("v1") _, out("v2") _, out("v3") _, out("v4") _,
            options(nostack),
        );
    }
    let _ = n;
    core::hint::black_box(&buf);
    iters
}

/// Independent FP multiply-adds (`fmla v.4s`, 8 accumulators): FP
/// throughput. Returns iterations; 8 FMLA per iteration.
pub fn fp_fmla(iters: u64) -> u64 {
    let mut n = iters;
    // SAFETY: register-only loop; v0-v9 declared clobbered.
    unsafe {
        asm!(
            "fmov v8.4s, #1.0", "fmov v9.4s, #0.5",
            "movi v0.16b, #0", "movi v1.16b, #0", "movi v2.16b, #0", "movi v3.16b, #0",
            "movi v4.16b, #0", "movi v5.16b, #0", "movi v6.16b, #0", "movi v7.16b, #0",
            "2:",
            "fmla v0.4s, v8.4s, v9.4s", "fmla v1.4s, v8.4s, v9.4s",
            "fmla v2.4s, v8.4s, v9.4s", "fmla v3.4s, v8.4s, v9.4s",
            "fmla v4.4s, v8.4s, v9.4s", "fmla v5.4s, v8.4s, v9.4s",
            "fmla v6.4s, v8.4s, v9.4s", "fmla v7.4s, v8.4s, v9.4s",
            "subs {n}, {n}, #1",
            "b.ne 2b",
            n = inout(reg) n,
            out("v0") _, out("v1") _, out("v2") _, out("v3") _, out("v4") _,
            out("v5") _, out("v6") _, out("v7") _, out("v8") _, out("v9") _,
            options(nomem, nostack),
        );
    }
    let _ = n;
    iters
}

/// Independent int -> float conversions and FP multiplies (`scvtf` +
/// `fmul`, 4 of each per iteration), the per-block epilogue of the
/// quantized kernels.
pub fn fp_cvt_mul(iters: u64) -> u64 {
    let mut n = iters;
    // SAFETY: register-only loop; v0-v9 declared clobbered.
    unsafe {
        asm!(
            "movi v8.4s, #3", "fmov v9.4s, #0.5",
            "2:",
            "scvtf v0.4s, v8.4s", "scvtf v1.4s, v8.4s",
            "scvtf v2.4s, v8.4s", "scvtf v3.4s, v8.4s",
            "fmul v4.4s, v0.4s, v9.4s", "fmul v5.4s, v1.4s, v9.4s",
            "fmul v6.4s, v2.4s, v9.4s", "fmul v7.4s, v3.4s, v9.4s",
            "subs {n}, {n}, #1",
            "b.ne 2b",
            n = inout(reg) n,
            out("v0") _, out("v1") _, out("v2") _, out("v3") _, out("v4") _,
            out("v5") _, out("v6") _, out("v7") _, out("v8") _, out("v9") _,
            options(nomem, nostack),
        );
    }
    let _ = n;
    iters
}

/// FPCR value on the calling core.
pub fn fpcr() -> u64 {
    let v: u64;
    // SAFETY: reading FPCR has no side effects.
    unsafe { asm!("mrs {}, fpcr", out(reg) v, options(nomem, nostack)) };
    v
}

/// Streams over `bytes` with 128-byte NEON loads (whole 128-byte blocks
/// only); returns the bytes read. Same machine code on every edition.
pub fn stream_read(bytes: &[u8]) -> usize {
    let blocks = bytes.len() / 128;
    if blocks == 0 {
        return 0;
    }
    let mut p = bytes.as_ptr();
    let mut n = blocks;
    // SAFETY: reads exactly `blocks * 128 <= bytes.len()` bytes from the
    // slice; v0-v7 are declared clobbered.
    unsafe {
        asm!(
            "2:",
            "ld1 {{v0.16b, v1.16b, v2.16b, v3.16b}}, [{p}], #64",
            "ld1 {{v4.16b, v5.16b, v6.16b, v7.16b}}, [{p}], #64",
            "subs {n}, {n}, #1",
            "b.ne 2b",
            p = inout(reg) p,
            n = inout(reg) n,
            out("v0") _, out("v1") _, out("v2") _, out("v3") _,
            out("v4") _, out("v5") _, out("v6") _, out("v7") _,
            options(nostack, readonly),
        );
    }
    let _ = (p, n);
    blocks * 128
}

/// Words per 64-byte cache line.
const LINE_WORDS: usize = 8;

/// Links the cache lines of `buf` into one random cycle (Sattolo), so every
/// load of [`chase`] depends on the previous one and defeats prefetching.
fn link_lines(buf: &mut [u64]) {
    let lines = buf.len() / LINE_WORDS;
    for i in 0..lines {
        buf[i * LINE_WORDS] = i as u64;
    }
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    for i in (1..lines).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let j = (x % i as u64) as usize;
        buf.swap(i * LINE_WORDS, j * LINE_WORDS);
    }
}

fn chase(buf: &[u64], steps: usize) -> u64 {
    let mut at = 0u64;
    for _ in 0..steps {
        at = buf[at as usize * LINE_WORDS];
    }
    core::hint::black_box(at)
}

/// Memory probe shared by bare metal (`bmllm.mode=memprobe`) and Android/host
/// (`bmllm membench`): streaming read bandwidth of the calling core and of the
/// whole pool (best of 5 passes) and dependent-load latency. `buf` should be
/// much larger than the caches. Emits `(name, value)`.
pub fn mem_probe(
    buf: &mut [u64],
    pool: &dyn platform_api::WorkerPool,
    now: &(dyn Fn() -> u64 + Sync),
    keep_going: &mut dyn FnMut() -> bool,
    emit: &mut dyn FnMut(&str, f64),
) -> bool {
    link_lines(buf);
    const PASSES: usize = 5;
    {
        // SAFETY: plain-old-data view of the same memory, shared borrow.
        let bytes = unsafe {
            core::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), core::mem::size_of_val(buf))
        };
        let mut best = 0f64;
        for _ in 0..PASSES {
            if !keep_going() {
                return false;
            }
            let t0 = now();
            let n = stream_read(bytes);
            best = best.max(n as f64 / now().saturating_sub(t0).max(1) as f64);
        }
        emit("read_1core_gb_s", best);
        let part = (bytes.len() / 256) & !127;
        let mut best = 0f64;
        for _ in 0..PASSES {
            if !keep_going() {
                return false;
            }
            let t0 = now();
            pool.run(256, &|i| {
                core::hint::black_box(stream_read(&bytes[i * part..(i + 1) * part]));
            });
            best = best.max((256 * part) as f64 / now().saturating_sub(t0).max(1) as f64);
        }
        emit("read_pool_gb_s", best);
    }
    const STEPS: usize = 2_000_000;
    let mut best = f64::MAX;
    for _ in 0..3 {
        if !keep_going() {
            return false;
        }
        let t0 = now();
        chase(buf, STEPS);
        best = best.min(now().saturating_sub(t0) as f64 / STEPS as f64);
    }
    emit("latency_ns", best);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_form_one_cycle_and_stream_reads_whole_blocks() {
        let mut buf = [0u64; 1000 * LINE_WORDS];
        link_lines(&mut buf);
        let (mut at, mut steps) = (0u64, 0);
        loop {
            at = buf[at as usize * LINE_WORDS];
            steps += 1;
            if at == 0 {
                break;
            }
        }
        assert_eq!(steps, 1000);
        assert_eq!(stream_read(&[1u8; 300]), 256);
        assert_eq!(stream_read(&[1u8; 100]), 0);
    }
}
