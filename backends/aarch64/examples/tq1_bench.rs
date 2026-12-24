//! Host run of the `TQ1_0` kernel bench:
//! `cargo run --release -p backend-aarch64 --example tq1_bench`.

#[cfg(target_arch = "aarch64")]
fn main() {
    use backend_aarch64::tq1_bench as tb;
    use std::time::Instant;

    let start = Instant::now();
    let read = move || tb::Sample {
        ns: start.elapsed().as_nanos() as u64,
        ..tb::Sample::default()
    };
    let dotprod = std::arch::is_aarch64_feature_detected!("dotprod");
    // Single stages, per unit: see `tb::STAGES`.
    let mut w = vec![0u8; tb::weight_bytes(4)];
    let mut xq = vec![0u8; tb::XQ_BYTES];
    tb::fill(&mut w, &mut xq);
    for (i, (name, _, units)) in tb::STAGES.into_iter().enumerate() {
        const PASSES: usize = 2000;
        // SAFETY: `dotprod` was detected above.
        let best = unsafe { tb::stage(i, dotprod, &w, &xq, PASSES, 20, &read, &mut || true) };
        let total = (PASSES * tb::COLS / 256 * units) as f64;
        println!(
            "stage {name}: {:.2} per ns",
            total / best.unwrap().ns as f64
        );
    }
    // Cache-resident, then about 17 MB streamed from memory.
    for rows in [tb::HOT_ROWS, 16384] {
        let mut w = vec![0u8; tb::weight_bytes(rows)];
        let mut xq = vec![0u8; tb::XQ_BYTES];
        tb::fill(&mut w, &mut xq);
        for tokens in [1usize, 2, 4, 5, 8, 16, tb::TOKENS] {
            let mut out = vec![0f32; rows * tokens];
            let mut want = out.clone();
            let reps = if rows == tb::HOT_ROWS { 5000 } else { 9 };
            // The scalar reference over all streamed rows takes seconds; it is
            // the point of a host run.
            assert!(tb::scalar(&w, &xq, tokens, &mut want, &mut || true));
            // SAFETY: `dotprod` was detected above.
            unsafe {
                tb::run(
                    dotprod,
                    &w,
                    &xq,
                    tokens,
                    &mut out,
                    &want,
                    reps,
                    &read,
                    &mut || true,
                    &mut |c| {
                        let elements = (c.rows * c.tokens * tb::COLS) as f64;
                        println!(
                            "rows={:5} tokens={:2} {:9} us={:9.1} gmac_s={:6.2} same={}",
                            c.rows,
                            c.tokens,
                            c.kernel,
                            c.best.ns as f64 / 1e3,
                            elements / c.best.ns as f64,
                            c.same
                        );
                    },
                );
            };
        }
    }
}

#[cfg(not(target_arch = "aarch64"))]
fn main() {}
