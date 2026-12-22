//! Phase 18 lifecycle stress: 10, 100 and 1000 load -> build -> session ->
//! short generate -> drop cycles on a deterministic synthetic GGUF, tracking
//! live and peak heap with the counting global allocator. Own test binary:
//! the allocator is process-global, so this file has a single test.

use backend_scalar::Scalar;
use benchmark::alloc_counter::CountingAlloc;
use inference_core::{Model, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::InlinePool;
use std::alloc::System;

#[global_allocator]
static ALLOC: CountingAlloc<System> = CountingAlloc::new(System);

const PROMPT: [u32; 4] = [1, 5, 9, 14];
const GENERATE: usize = 4;

fn greedy(
    session: &mut Session<'_, '_>,
    backend: &dyn compute::Backend,
    pool: &dyn platform_api::WorkerPool,
) -> [u32; GENERATE] {
    let tokens = reliability::greedy_tokens(session, backend, pool, &PROMPT, GENERATE);
    let mut out = [0u32; GENERATE];
    out.copy_from_slice(&tokens);
    out
}

fn one_cycle(
    fixture: &[u8],
    backend: &dyn compute::Backend,
    pool: &dyn platform_api::WorkerPool,
) -> ([u32; GENERATE], u64, u64, u64) {
    // Measure the load/build/session phase, then the inference phase.
    let before = ALLOC.live_bytes();
    ALLOC.reset_peak();
    let bytes = fixture.to_vec();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let mut session = Session::new(
        &model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: 32,
            max_bytes: u64::MAX,
        },
    )
    .unwrap();
    let peak_load = ALLOC.peak_bytes();
    ALLOC.reset_peak();
    let out = greedy(&mut session, backend, pool);
    let peak_infer = ALLOC.peak_bytes();
    drop(session);
    drop(model);
    drop(gguf);
    drop(bytes);
    let after = ALLOC.live_bytes();
    (out, before, peak_load, peak_infer.max(after))
}

#[test]
fn lifecycle_stress_10_100_1000_no_heap_growth() {
    let fixture = reliability::synthetic_gguf();
    let backend = Scalar;
    let pool = InlinePool;

    // Warm up lazy std/runtime state before establishing the baseline.
    let reference = one_cycle(&fixture, &backend, &pool).0;
    let baseline = ALLOC.live_bytes();
    assert!(baseline > 0, "fixture should be live on the heap");

    // Keep stdout printing out of the measured loops: the test harness capture
    // buffer lazily allocates on first print and would look like baseline drift.
    let mut rows = [(0usize, 0u64, 0u64, 0u64); 3];
    for (slot, cycles) in [10usize, 100, 1000].into_iter().enumerate() {
        let mut peak_load_max = 0u64;
        let mut peak_infer_max = 0u64;
        let mut after_max = 0u64;
        for i in 0..cycles {
            let (out, before, peak_load, peak_infer) = one_cycle(&fixture, &backend, &pool);
            assert_eq!(
                out, reference,
                "cycle {i} of {cycles}: greedy output differs"
            );
            let live = ALLOC.live_bytes();
            assert_eq!(
                live, before,
                "cycle {i} of {cycles}: live heap after unload != before load"
            );
            assert_eq!(live, baseline, "cycle {i} of {cycles}: baseline drift");
            assert!(
                peak_load > before,
                "cycle {i} of {cycles}: no allocation observed during load"
            );
            peak_load_max = peak_load_max.max(peak_load);
            peak_infer_max = peak_infer_max.max(peak_infer);
            after_max = after_max.max(live);
        }
        rows[slot] = (cycles, peak_load_max, peak_infer_max, after_max);
        assert_eq!(after_max, baseline);
    }
    for (cycles, peak_load_max, peak_infer_max, after_max) in rows {
        println!(
            "lifecycle-stress synthetic: {cycles} cycles, before={baseline} B, \
             peak_load_max={peak_load_max} B, peak_infer_max={peak_infer_max} B, \
             live_after_max={after_max} B"
        );
    }
}
