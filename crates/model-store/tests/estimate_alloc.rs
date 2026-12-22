//! Compares the memory estimator against real allocations measured with the
//! shared CountingAlloc. One test in its own binary so the global allocator
//! counts only this workload.
mod support;

use backend_scalar::Scalar;
use benchmark::alloc_counter::CountingAlloc;
use compute::{Q8_K_BLOCK_BYTES, QK_K};
use inference_core::memory::{
    fill_session_memory, CONV_HISTORY, KV_CACHE, LEDGER_LEN, RECURRENT_STATE, SCRATCH,
};
use inference_core::{repack_q8_0x4, Model, Session, SessionOptions};
use model_format::{Gguf, Limits};
use model_store::{
    estimate, inspect_bytes, load_bytes, InspectLimits, MemoryBudget, RuntimeConfig,
};
use std::alloc::System;
use tokenizer::Tokenizer;

#[global_allocator]
static ALLOC: CountingAlloc<System> = CountingAlloc::new(System);

fn assert_within_tolerance(
    label: &str,
    estimated: u64,
    actual: u64,
    tolerance_pct: u64,
    floor: u64,
) {
    let diff = estimated.abs_diff(actual);
    let allowed = (actual * tolerance_pct / 100).max(floor);
    eprintln!(
        "{label}: estimated={estimated} actual={actual} diff={diff} allowed={allowed} ({tolerance_pct}% or {floor} B)"
    );
    assert!(
        diff <= allowed,
        "{label}: estimate {estimated} vs actual {actual} outside tolerance {tolerance_pct}% / {floor} B"
    );
}

fn measure(
    bytes: &[u8],
    context_len: usize,
    prefill_batch: usize,
) -> (u64, u64, u64, u64, model_store::MemoryEstimate) {
    let info = inspect_bytes(bytes, &InspectLimits::default()).unwrap();
    let est = estimate(
        &info,
        &RuntimeConfig::new(context_len, 0).with_prefill_batch(prefill_batch),
    )
    .unwrap();
    // Warm nothing: this test binary only measures this workload.
    let baseline = ALLOC.live_bytes();
    ALLOC.reset_peak();
    let loaded = load_bytes(bytes, MemoryBudget::new(u64::MAX, 0)).unwrap();
    let gguf = Gguf::parse(loaded.bytes(), &Limits::default()).unwrap();
    let tokenizer = Tokenizer::from_gguf(&gguf).unwrap();
    let model = Model::load(&gguf).unwrap();
    let session = Session::new_with_prefill_batch(
        &model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len,
            max_bytes: u64::MAX,
        },
        prefill_batch,
    )
    .unwrap();
    // The parser's metadata vectors are transient (Model borrows the loaded
    // bytes, not the Gguf tables); peak still captures them.
    drop(gguf);
    let live = ALLOC.live_bytes() - baseline;
    let peak = ALLOC.peak_bytes() - baseline;
    // Keep everything alive through the measurement.
    let usage = session.memory();
    assert_eq!(
        usage.kv_cache_bytes, est.kv_cache,
        "KV bytes formula mismatch"
    );
    assert_eq!(
        usage.scratch_bytes, est.runtime_buffers,
        "scratch bytes formula mismatch"
    );
    drop(tokenizer);
    drop(session);
    drop(model);
    drop(loaded);
    let _ = Scalar;
    (est.total, live, peak, info.file_size, est)
}

fn check_scratch_exact(bytes: &[u8], context_len: usize, prefill_batch: usize) {
    let info = inspect_bytes(bytes, &InspectLimits::default()).unwrap();
    let est = estimate(
        &info,
        &RuntimeConfig::new(context_len, 0).with_prefill_batch(prefill_batch),
    )
    .unwrap();
    let loaded = load_bytes(bytes, MemoryBudget::new(u64::MAX, 0)).unwrap();
    let gguf = Gguf::parse(loaded.bytes(), &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let session = Session::new_with_prefill_batch(
        &model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len,
            max_bytes: u64::MAX,
        },
        prefill_batch,
    )
    .unwrap();
    let usage = session.memory();
    assert_eq!(
        usage.kv_cache_bytes, est.kv_cache,
        "kv bytes mismatch at batch {prefill_batch}"
    );
    assert_eq!(
        usage.scratch_bytes, est.runtime_buffers,
        "scratch bytes mismatch at batch {prefill_batch}"
    );
}

fn check_k_ledger_and_scratch(bytes: &[u8], context_len: usize, prefill_batch: usize) {
    let info = inspect_bytes(bytes, &InspectLimits::default()).unwrap();
    assert!(info.has_k_quant, "Q4_K_M header must set has_k_quant");
    let cfg = RuntimeConfig::new(context_len, 0).with_prefill_batch(prefill_batch);
    let est = estimate(&info, &cfg).unwrap();
    // The Q8_K activation scratch is included exactly at the configured batch.
    let mut no_k = info.clone();
    no_k.has_k_quant = false;
    let base = estimate(&no_k, &cfg).unwrap();
    let max_cols = info
        .embedding
        .unwrap()
        .max(info.hidden_dim.unwrap())
        .max(info.ssm_inner.unwrap_or(0))
        .max(if info.attention_layers.unwrap_or(0) > 0 {
            info.n_heads.unwrap() * info.head_dim.unwrap()
        } else {
            0
        });
    let q8_k = prefill_batch as u64 * max_cols.div_ceil(QK_K as u64) * Q8_K_BLOCK_BYTES as u64;
    assert_eq!(est.runtime_buffers, base.runtime_buffers + q8_k);
    assert_eq!(est.kv_cache, base.kv_cache);

    let loaded = load_bytes(bytes, MemoryBudget::new(u64::MAX, 0)).unwrap();
    let gguf = Gguf::parse(loaded.bytes(), &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let opts = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len,
        max_bytes: u64::MAX,
    };
    let plan = Session::plan_with_prefill_batch(&model, &opts, prefill_batch).unwrap();
    let session = Session::new_with_prefill_batch(&model, opts, prefill_batch).unwrap();
    let mem = session.memory();
    assert_eq!(mem.kv_cache_bytes, est.kv_cache, "state bytes mismatch");
    assert_eq!(
        mem.scratch_bytes, est.runtime_buffers,
        "K scratch bytes mismatch at batch {prefill_batch}"
    );
    assert_eq!(plan.state_bytes(), est.kv_cache, "plan state mismatch");
    assert_eq!(
        plan.scratch_bytes(),
        est.runtime_buffers,
        "plan scratch mismatch"
    );
    let mut ledger = [0u64; LEDGER_LEN];
    fill_session_memory(&session, &mut ledger);
    assert_eq!(
        ledger[KV_CACHE] + ledger[RECURRENT_STATE] + ledger[CONV_HISTORY],
        est.kv_cache,
        "ledger state total mismatch"
    );
    assert_eq!(ledger[KV_CACHE], plan.kv_cache_bytes());
    assert_eq!(ledger[RECURRENT_STATE], plan.recurrent_state_bytes());
    assert_eq!(ledger[CONV_HISTORY], plan.conv_history_bytes());
    assert_eq!(
        ledger[SCRATCH], est.runtime_buffers,
        "ledger scratch mismatch"
    );
    eprintln!(
        "Q4_K_M batch={prefill_batch}: est kv={} scratch={} q8_k={} ledger state={} scratch={}",
        est.kv_cache,
        est.runtime_buffers,
        q8_k,
        ledger[KV_CACHE] + ledger[RECURRENT_STATE] + ledger[CONV_HISTORY],
        ledger[SCRATCH]
    );
}

#[test]
fn estimator_matches_counting_allocator() {
    let bytes = support::synthetic_model();
    for batch in [16usize, 32, 64, 128] {
        let (total, live, peak, _storage, est) = measure(&bytes, 32, batch);
        eprintln!("synthetic batch={batch} estimate: {est:?}");
        let resident = est.weights + est.kv_cache + est.runtime_buffers + est.tokenizer;
        eprintln!("synthetic: total={total} live={live} peak={peak} resident={resident}");
        // Resident components (everything except the transient parse/load
        // working set and caller reserve) must match measured live heap within
        // 5% or 4 KiB; scratch itself was asserted byte-exact in `measure`.
        assert_within_tolerance("synthetic resident", resident, live, 5, 4096);
        assert!(
            total >= peak,
            "estimate total {total} below measured peak {peak}"
        );
        assert_eq!(resident + est.temporary + est.platform_reserve, total);
    }

    let qwen = support::synthetic_qwen35(false);
    for batch in [16usize, 32, 64, 128] {
        check_scratch_exact(&qwen, 32, batch);
    }

    let real = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../models/smollm2-135m-instruct-q4_0.gguf");
    let Ok(real_bytes) = std::fs::read(&real) else {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!(
                "missing SmolLM2 model for allocator check: {}",
                real.display()
            );
        }
        eprintln!(
            "skipping real SmolLM2 allocator check: {} not present",
            real.display()
        );
        return;
    };
    let ctx = 512usize;
    for batch in [16usize, 64] {
        let (total, live, peak, _storage, est) = measure(&real_bytes, ctx, batch);
        eprintln!("SmolLM2 batch={batch} estimate: {est:?}");
        let resident = est.weights + est.kv_cache + est.runtime_buffers + est.tokenizer;
        assert_within_tolerance("SmolLM2 resident", resident, live, 10, 64 * 1024);
        assert!(
            total >= peak,
            "SmolLM2 estimate total {total} below measured peak {peak}"
        );
    }

    // G4: repacking Q8_0 to Q8_0x4 in place must keep the header-only
    // estimate byte-exact (same model size) and still match live allocations.
    let q8_real = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../models/smollm2-135m-q8_0.gguf");
    if let Ok(mut q8_bytes) = std::fs::read(&q8_real) {
        let ctx = 256usize;
        let plain_est = estimate(
            &inspect_bytes(&q8_bytes, &InspectLimits::default()).unwrap(),
            &RuntimeConfig::new(ctx, 0).with_prefill_batch(64),
        )
        .unwrap();
        let proof =
            repack_q8_0x4(&mut [&mut q8_bytes[..]], &Limits::default(), &mut || true).unwrap();
        assert!(proof.tensors() > 0, "Q8_0 model repacked no tensors");
        let repacked_est = estimate(
            &inspect_bytes(&q8_bytes, &InspectLimits::default()).unwrap(),
            &RuntimeConfig::new(ctx, 0).with_prefill_batch(64),
        )
        .unwrap();
        assert_eq!(plain_est, repacked_est, "in-place Q8_0x4 changed estimate");
        let (total, live, peak, _storage, est) = measure(&q8_bytes, ctx, 64);
        assert_eq!(est, plain_est);
        eprintln!("SmolLM2 Q8_0x4 batch=64 estimate: {est:?}");
        let resident = est.weights + est.kv_cache + est.runtime_buffers + est.tokenizer;
        assert_within_tolerance("SmolLM2 Q8_0x4 resident", resident, live, 10, 64 * 1024);
        assert!(
            total >= peak,
            "SmolLM2 Q8_0x4 estimate total {total} below measured peak {peak}"
        );
    } else {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!(
                "missing SmolLM2 Q8_0 model for allocator check: {}",
                q8_real.display()
            );
        }
        eprintln!(
            "skipping real SmolLM2 Q8_0 allocator check: {} not present",
            q8_real.display()
        );
    }

    let qwen_real = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../models/qwen3.5-0.8b-q4_0.gguf");
    let Ok(qwen_bytes) = std::fs::read(&qwen_real) else {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!(
                "missing Qwen3.5 model for allocator check: {}",
                qwen_real.display()
            );
        }
        eprintln!(
            "skipping real Qwen3.5 allocator check: {} not present",
            qwen_real.display()
        );
        return;
    };
    for batch in [16usize, 32, 64, 128] {
        check_scratch_exact(&qwen_bytes, 256, batch);
    }

    // K-quant model: Q8_K scratch included at batch 16 and 64 and matched
    // byte-exactly against Session::plan/memory and the unified ledger.
    let qwen_k_real = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../models/qwen3.5-0.8b-q4_k_m.gguf");
    let Ok(qwen_k_bytes) = std::fs::read(&qwen_k_real) else {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!(
                "missing Qwen3.5 Q4_K_M model for allocator check: {}",
                qwen_k_real.display()
            );
        }
        eprintln!(
            "skipping real Qwen3.5 Q4_K_M allocator check: {} not present",
            qwen_k_real.display()
        );
        return;
    };
    for batch in [16usize, 64] {
        check_k_ledger_and_scratch(&qwen_k_bytes, 256, batch);
    }
}
