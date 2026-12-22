//! Step 1: model/session lifecycle. Load + drop 20 times in one process;
//! live heap must return to the post-warm-up baseline and greedy output must
//! be identical every time. Own test binary: the counting allocator is global.

use backend_aarch64::Aarch64;
use benchmark::alloc_counter::CountingAlloc;
use inference_core::{Model, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_hosted::{detect_cpu_features, ThreadPool};
use std::alloc::System;

#[global_allocator]
static ALLOC: CountingAlloc<System> = CountingAlloc::new(System);

fn one_cycle(path: &std::path::Path) -> Vec<u32> {
    let bytes = std::fs::read(path).unwrap();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let ctx = model.config.max_seq_len.min(128);
    let mut session = Session::new(
        &model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: ctx,
            max_bytes: u64::MAX,
        },
    )
    .unwrap();
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(2);
    reliability::greedy_tokens(&mut session, &backend, &pool, &[1, 5, 9, 14], 8)
}

#[test]
fn load_drop_20_times_no_leak_identical_output() {
    let name = reliability::engine_model();
    let Some(path) = reliability::model_path(name) else {
        return;
    };
    let cycles = if reliability::long() { 100 } else { 20 };
    // Warm-up: lazily initialised std/thread/TLS state must not count as a leak.
    let reference = one_cycle(&path);
    let baseline = ALLOC.live_bytes();
    let mut peak_seen = baseline;
    for i in 0..cycles {
        let out = one_cycle(&path);
        assert_eq!(out, reference, "{name}: cycle {i} greedy output differs");
        drop(out);
        let live = ALLOC.live_bytes();
        peak_seen = peak_seen.max(live);
        assert_eq!(live, baseline, "{name}: live heap after cycle {i}");
    }
    println!(
        "lifecycle {name}: {cycles} cycles, baseline live={baseline} B, max live after drop={peak_seen} B"
    );
}
