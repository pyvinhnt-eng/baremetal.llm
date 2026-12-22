//! Phase 20F: resident vs paged parity on SmolLM2-135M Q4_0 (Llama) and
//! Qwen3.5-0.8B Q4_0 (hybrid Gated DeltaNet + attention). Real-model runs
//! are release-gated (like parity.rs) and skip if the model is absent; a
//! cache budget far below the model weights forces streaming.

use backend_aarch64::Aarch64;
use benchmark::alloc_counter::CountingAlloc;
use inference_core::{InferenceError, Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, GgufError, Limits};
use paged_weights::{CacheConfig, FileStoreShards, HeaderLimits, PagedWeights};
use platform_api::WorkerPool;
use platform_hosted::{detect_cpu_features, FsFileStore, ThreadPool};
use std::path::PathBuf;
use tokenizer::Tokenizer;

#[global_allocator]
static ALLOC: CountingAlloc<std::alloc::System> = CountingAlloc::new(std::alloc::System);

const GEN: usize = 64;
const BUDGET_BYTES: u64 = 4 * 1024 * 1024;
const FRAME_BYTES: u32 = 64 * 1024;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn greedy(logits: &[f32]) -> u32 {
    let mut best = 0usize;
    for (i, &v) in logits.iter().enumerate().skip(1) {
        if v > logits[best] {
            best = i;
        }
    }
    best as u32
}

#[test]
fn smollm2_q4_0_paged_matches_resident_64_tokens() {
    if cfg!(debug_assertions) {
        println!("skipping real paged parity in debug build (run with --release)");
        return;
    }
    let path = repo_root().join("models/smollm2-135m-q4_0.gguf");
    if !path.exists() {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!("missing model for paged parity: {}", path.display());
        }
        println!("skipping paged parity: {} not found", path.display());
        return;
    }
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(4);

    // Resident baseline (whole file loaded; baseline only).
    let bytes = std::fs::read(&path).expect("read smollm2");
    let gguf = Gguf::parse(&bytes, &Limits::default()).expect("gguf parse");
    let tok = Tokenizer::from_gguf(&gguf).expect("tokenizer");
    let mut prompt = Vec::new();
    tok.encode("Once upon a time", tok.add_bos, 32, &mut prompt)
        .expect("tokenize");
    drop(tok);
    assert!(!prompt.is_empty());
    let resident = Model::load(&gguf).expect("resident model");
    let weight_bytes = resident.weight_bytes();
    let opts = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len: prompt.len() + GEN + 2,
        max_bytes: u64::MAX,
    };
    let mut rs = Session::new(&resident, opts).expect("resident session");
    rs.prefill(&prompt, &backend, &pool, &mut NoHook)
        .expect("resident prefill");
    let mut r_tokens = Vec::with_capacity(GEN);
    let mut r_logits: Vec<Vec<f32>> = Vec::with_capacity(GEN);
    let mut next = greedy(rs.logits());
    r_logits.push(rs.logits().to_vec());
    r_tokens.push(next);
    for _ in 1..GEN {
        rs.decode(next, &backend, &pool, &mut NoHook)
            .expect("resident decode");
        next = greedy(rs.logits());
        r_logits.push(rs.logits().to_vec());
        r_tokens.push(next);
    }
    drop(rs);
    drop(resident);
    drop(gguf);
    drop(bytes);

    // Paged run: header-only open + bounded row-range frames; measure process
    // peak heap (counting allocator) around this phase only.
    ALLOC.reset_peak();
    let baseline_live = ALLOC.live_bytes();
    let root = path.parent().unwrap().to_path_buf();
    let filename = path.file_name().unwrap().to_str().unwrap().to_string();
    let mut fs_store = FsFileStore::new(&root);
    let t_open = std::time::Instant::now();
    let mut provider = PagedWeights::open(
        Box::new(FileStoreShards::new(&mut fs_store, vec![filename])),
        CacheConfig {
            budget_bytes: BUDGET_BYTES,
            max_frame_bytes: FRAME_BYTES,
        },
        &HeaderLimits::default(),
    )
    .expect("paged open");
    let open_ms = t_open.elapsed().as_secs_f64() * 1e3;
    let paged_model = Model::load_paged(&mut provider).expect("paged model");
    assert!(paged_model.is_paged());
    assert_eq!(paged_model.weight_bytes(), weight_bytes);
    let mut ps = Session::new(&paged_model, opts).expect("paged session");
    let t_prefill = std::time::Instant::now();
    ps.prefill_paged(&prompt, &backend, &pool, &mut NoHook, &mut provider)
        .expect("paged prefill");
    let prefill_ms = t_prefill.elapsed().as_secs_f64() * 1e3;
    let mut p_tokens = Vec::with_capacity(GEN);
    let mut max_logit_diff = 0f32;
    for (step, ref_logits) in r_logits.iter().enumerate() {
        for (a, b) in ref_logits.iter().zip(ps.logits()) {
            max_logit_diff = max_logit_diff.max((a - b).abs());
        }
        let tok = greedy(ps.logits());
        p_tokens.push(tok);
        if step + 1 < GEN {
            ps.decode_paged(tok, &backend, &pool, &mut NoHook, &mut provider)
                .expect("paged decode");
        }
    }
    let stats = provider.stats();
    let resident_bytes = provider.resident_bytes();
    let peak_heap_delta = ALLOC.peak_bytes().saturating_sub(baseline_live);
    let live_delta = ALLOC.live_bytes().saturating_sub(baseline_live);
    println!(
        "paged_parity: tokens_match={} max_logit_abs_diff={max_logit_diff:.9} prompt_tokens={} generated={} open_ms={open_ms:.3} prefill_ms={prefill_ms:.3}",
        r_tokens == p_tokens,
        prompt.len(),
        GEN
    );
    println!(
        "paged_parity_stats: hits={} misses={} evictions={} bytes_requested={} bytes_read={} reads={} max_read_bytes={} cache_live_bytes={} pinned_bytes={} pinned_peak_bytes={} frames={} metadata_bytes={} small_weight_bytes={}",
        stats.hits,
        stats.misses,
        stats.evictions,
        stats.bytes_requested,
        stats.bytes_read,
        stats.reads,
        stats.max_read_bytes,
        stats.cache_live_bytes,
        stats.pinned_bytes,
        stats.pinned_peak_bytes,
        stats.frames,
        stats.metadata_bytes,
        stats.small_weight_bytes
    );
    println!(
        "paged_parity_resident: metadata_bytes={} small_weight_bytes={} cache_unpinned_bytes={} cache_pinned_bytes={} cache_live_bytes={} pinned_peak_bytes={} peak_resident_bytes={}",
        resident_bytes.metadata_bytes,
        resident_bytes.small_weight_bytes,
        resident_bytes.cache_unpinned_bytes,
        resident_bytes.cache_pinned_bytes,
        resident_bytes.cache_live_bytes,
        resident_bytes.pinned_peak_bytes,
        resident_bytes.peak_resident_bytes
    );
    println!(
        "paged_parity_heap: counting_alloc_peak_delta={peak_heap_delta} live_delta={live_delta} model_weight_bytes={weight_bytes} budget_bytes={BUDGET_BYTES} frame_bytes={FRAME_BYTES}"
    );
    assert_eq!(r_tokens.len(), GEN);
    assert_eq!(p_tokens.len(), GEN);
    assert_eq!(r_tokens, p_tokens, "paged and resident token ids differ");
    assert!(
        max_logit_diff <= 1e-5,
        "max logit abs diff {max_logit_diff} exceeds tolerance"
    );
    assert_eq!(stats.pinned_bytes, 0);
    assert!(stats.cache_live_bytes <= BUDGET_BYTES);
    assert!(stats.misses > 0 && stats.reads > 0);
    assert!(resident_bytes.peak_resident_bytes < weight_bytes);
    assert!(peak_heap_delta < weight_bytes);
}

const QWEN_BUDGET_BYTES: u64 = 64 * 1024 * 1024;

#[test]
fn qwen35_q4_0_paged_matches_resident_64_tokens() {
    if cfg!(debug_assertions) {
        println!("skipping real qwen35 paged parity in debug build (run with --release)");
        return;
    }
    let path = repo_root().join("models/qwen3.5-0.8b-q4_0.gguf");
    if !path.exists() {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!("missing model for qwen35 paged parity: {}", path.display());
        }
        println!("skipping qwen35 paged parity: {} not found", path.display());
        return;
    }
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(4);

    // Resident baseline (whole file loaded; baseline only).
    let bytes = std::fs::read(&path).expect("read qwen35");
    let gguf = Gguf::parse(&bytes, &Limits::default()).expect("gguf parse");
    let tok = Tokenizer::from_gguf(&gguf).expect("tokenizer");
    let mut prompt = Vec::new();
    tok.encode("Once upon a time", tok.add_bos, 32, &mut prompt)
        .expect("tokenize");
    drop(tok);
    assert!(!prompt.is_empty());
    let resident = Model::load(&gguf).expect("resident qwen35 model");
    assert!(resident.is_qwen35());
    let weight_bytes = resident.weight_bytes();
    assert!(
        QWEN_BUDGET_BYTES < weight_bytes,
        "budget {QWEN_BUDGET_BYTES} must be clearly below weight bytes {weight_bytes}"
    );
    let opts = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len: prompt.len() + GEN + 2,
        max_bytes: u64::MAX,
    };
    let mut rs = Session::new(&resident, opts).expect("resident session");
    rs.prefill(&prompt, &backend, &pool, &mut NoHook)
        .expect("resident prefill");
    let mut r_tokens = Vec::with_capacity(GEN);
    let mut r_logits: Vec<Vec<f32>> = Vec::with_capacity(GEN);
    let mut next = greedy(rs.logits());
    r_logits.push(rs.logits().to_vec());
    r_tokens.push(next);
    for _ in 1..GEN {
        rs.decode(next, &backend, &pool, &mut NoHook)
            .expect("resident decode");
        next = greedy(rs.logits());
        r_logits.push(rs.logits().to_vec());
        r_tokens.push(next);
    }
    drop(rs);
    drop(resident);
    drop(gguf);
    drop(bytes);

    // Paged run: header-only open + bounded row-range frames; measure process
    // peak heap (counting allocator) around this phase only.
    ALLOC.reset_peak();
    let baseline_live = ALLOC.live_bytes();
    let root = path.parent().unwrap().to_path_buf();
    let filename = path.file_name().unwrap().to_str().unwrap().to_string();
    let mut fs_store = FsFileStore::new(&root);
    let t_open = std::time::Instant::now();
    let mut provider = PagedWeights::open(
        Box::new(FileStoreShards::new(&mut fs_store, vec![filename])),
        CacheConfig {
            budget_bytes: QWEN_BUDGET_BYTES,
            max_frame_bytes: FRAME_BYTES,
        },
        &HeaderLimits::default(),
    )
    .expect("qwen35 paged open");
    let open_ms = t_open.elapsed().as_secs_f64() * 1e3;
    let mut paged_model = Model::load_paged(&mut provider).expect("qwen35 paged model");
    assert!(paged_model.is_qwen35());
    assert!(paged_model.is_paged());
    assert_eq!(paged_model.weight_bytes(), weight_bytes);
    assert!(matches!(
        paged_model.adopt_q4_0x4(&inference_core::Q4x4Repacked::default()),
        Err(InferenceError::Model(GgufError::InvalidConfig(_)))
    ));
    let mut ps = Session::new(&paged_model, opts).expect("paged session");
    let t_prefill = std::time::Instant::now();
    ps.prefill_paged(&prompt, &backend, &pool, &mut NoHook, &mut provider)
        .expect("qwen35 paged prefill");
    let prefill_ms = t_prefill.elapsed().as_secs_f64() * 1e3;
    let mut p_tokens = Vec::with_capacity(GEN);
    let mut max_logit_diff = 0f32;
    for (step, ref_logits) in r_logits.iter().enumerate() {
        for (a, b) in ref_logits.iter().zip(ps.logits()) {
            max_logit_diff = max_logit_diff.max((a - b).abs());
        }
        let tok = greedy(ps.logits());
        p_tokens.push(tok);
        if step + 1 < GEN {
            ps.decode_paged(tok, &backend, &pool, &mut NoHook, &mut provider)
                .expect("qwen35 paged decode");
        }
    }
    let stats = provider.stats();
    let resident_bytes = provider.resident_bytes();
    let peak_heap_delta = ALLOC.peak_bytes().saturating_sub(baseline_live);
    let live_delta = ALLOC.live_bytes().saturating_sub(baseline_live);
    println!(
        "qwen35_paged_parity: tokens_match={} max_logit_abs_diff={max_logit_diff:.9} prompt_tokens={} generated={} workers={} open_ms={open_ms:.3} prefill_ms={prefill_ms:.3}",
        r_tokens == p_tokens,
        prompt.len(),
        GEN,
        pool.workers()
    );
    println!(
        "qwen35_paged_parity_stats: hits={} misses={} evictions={} bytes_requested={} bytes_read={} reads={} max_read_bytes={} cache_live_bytes={} pinned_bytes={} pinned_peak_bytes={} frames={} metadata_bytes={} small_weight_bytes={}",
        stats.hits,
        stats.misses,
        stats.evictions,
        stats.bytes_requested,
        stats.bytes_read,
        stats.reads,
        stats.max_read_bytes,
        stats.cache_live_bytes,
        stats.pinned_bytes,
        stats.pinned_peak_bytes,
        stats.frames,
        stats.metadata_bytes,
        stats.small_weight_bytes
    );
    println!(
        "qwen35_paged_parity_resident: metadata_bytes={} small_weight_bytes={} cache_unpinned_bytes={} cache_pinned_bytes={} cache_live_bytes={} pinned_peak_bytes={} peak_resident_bytes={}",
        resident_bytes.metadata_bytes,
        resident_bytes.small_weight_bytes,
        resident_bytes.cache_unpinned_bytes,
        resident_bytes.cache_pinned_bytes,
        resident_bytes.cache_live_bytes,
        resident_bytes.pinned_peak_bytes,
        resident_bytes.peak_resident_bytes
    );
    println!(
        "qwen35_paged_parity_heap: counting_alloc_peak_delta={peak_heap_delta} live_delta={live_delta} model_weight_bytes={weight_bytes} budget_bytes={QWEN_BUDGET_BYTES} frame_bytes={FRAME_BYTES}"
    );
    assert_eq!(r_tokens.len(), GEN);
    assert_eq!(p_tokens.len(), GEN);
    assert_eq!(r_tokens, p_tokens, "paged and resident token ids differ");
    assert!(
        max_logit_diff <= 1e-5,
        "max logit abs diff {max_logit_diff} exceeds tolerance"
    );
    assert_eq!(stats.pinned_bytes, 0);
    assert!(stats.cache_live_bytes <= QWEN_BUDGET_BYTES);
    assert!(stats.misses > 0 && stats.reads > 0);
    assert!(resident_bytes.peak_resident_bytes < weight_bytes);
    assert!(peak_heap_delta < weight_bytes);
}

// --- Phase 21 Q5: Qwen3.5-0.8B Q4_K_M paged parity + ledger exactness ---

#[derive(Debug, PartialEq, Eq)]
struct KQwenSnapshot {
    tokens: Vec<u32>,
    logits: Vec<Vec<u32>>,
    state_hashes: Vec<(u64, u64)>,
    final_rec: Vec<u32>,
    final_conv: Vec<u32>,
}

fn kqwen_bits_hash(bits: &[f32]) -> u64 {
    bits.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &v| {
        (h ^ u64::from(v.to_bits())).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn kqwen_state_hash(session: &Session<'_, '_>, rec: &mut [f32], conv: &mut [f32]) -> (u64, u64) {
    assert!(
        session.copy_qwen35_recurrent_state(rec, conv),
        "copy Qwen3.5 recurrent/conv state"
    );
    (kqwen_bits_hash(rec), kqwen_bits_hash(conv))
}

fn kqwen_bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn kqwen_push_snapshot(
    session: &Session<'_, '_>,
    rec: &mut [f32],
    conv: &mut [f32],
    out: &mut KQwenSnapshot,
) {
    out.logits.push(kqwen_bits(session.logits()));
    out.state_hashes.push(kqwen_state_hash(session, rec, conv));
}

fn kqwen_finish(
    session: &Session<'_, '_>,
    rec: &mut [f32],
    conv: &mut [f32],
    out: &mut KQwenSnapshot,
) {
    assert!(session.copy_qwen35_recurrent_state(rec, conv));
    out.final_rec = kqwen_bits(rec);
    out.final_conv = kqwen_bits(conv);
}

#[allow(clippy::too_many_arguments)]
fn kqwen_resident_run(
    model: &Model<'_>,
    prompt: &[u32],
    backend: &Aarch64,
    pool: &dyn WorkerPool,
    prefill_batch: usize,
    opts: SessionOptions,
    rec_len: usize,
    conv_len: usize,
) -> KQwenSnapshot {
    let mut rec = vec![0f32; rec_len];
    let mut conv = vec![0f32; conv_len];
    let mut session = Session::new_with_prefill_batch(model, opts, prefill_batch).unwrap();
    session
        .prefill(prompt, backend, pool, &mut NoHook)
        .expect("resident prefill");
    let mut out = KQwenSnapshot {
        tokens: Vec::with_capacity(GEN),
        logits: Vec::with_capacity(GEN),
        state_hashes: Vec::with_capacity(GEN),
        final_rec: Vec::new(),
        final_conv: Vec::new(),
    };
    kqwen_push_snapshot(&session, &mut rec, &mut conv, &mut out);
    let mut next = greedy(session.logits());
    for step in 0..GEN {
        out.tokens.push(next);
        if step + 1 < GEN {
            session
                .decode(next, backend, pool, &mut NoHook)
                .expect("resident decode");
            kqwen_push_snapshot(&session, &mut rec, &mut conv, &mut out);
            next = greedy(session.logits());
        }
    }
    kqwen_finish(&session, &mut rec, &mut conv, &mut out);
    out
}

#[allow(clippy::too_many_arguments)]
fn kqwen_paged_run(
    model: &Model<'_>,
    prompt: &[u32],
    backend: &Aarch64,
    pool: &dyn WorkerPool,
    prefill_batch: usize,
    opts: SessionOptions,
    provider: &mut PagedWeights<'_>,
    rec_len: usize,
    conv_len: usize,
) -> KQwenSnapshot {
    let mut rec = vec![0f32; rec_len];
    let mut conv = vec![0f32; conv_len];
    let mut session = Session::new_with_prefill_batch(model, opts, prefill_batch).unwrap();
    session
        .prefill_paged(prompt, backend, pool, &mut NoHook, provider)
        .expect("paged prefill");
    let mut out = KQwenSnapshot {
        tokens: Vec::with_capacity(GEN),
        logits: Vec::with_capacity(GEN),
        state_hashes: Vec::with_capacity(GEN),
        final_rec: Vec::new(),
        final_conv: Vec::new(),
    };
    kqwen_push_snapshot(&session, &mut rec, &mut conv, &mut out);
    let mut next = greedy(session.logits());
    for step in 0..GEN {
        out.tokens.push(next);
        if step + 1 < GEN {
            session
                .decode_paged(next, backend, pool, &mut NoHook, provider)
                .expect("paged decode");
            kqwen_push_snapshot(&session, &mut rec, &mut conv, &mut out);
            next = greedy(session.logits());
        }
    }
    kqwen_finish(&session, &mut rec, &mut conv, &mut out);
    out
}

/// Phase 21 Q5: Qwen3.5-0.8B Q4_K_M resident vs paged at prefill batches 16
/// and 64. Every greedy token, full-vocabulary logit bit, and recurrent/conv
/// state bit must match the resident reference for the same batch (all step
/// state hashes plus final full state bits). Also checks that the estimator's
/// state/scratch totals match the live session plan, memory, unified ledger,
/// and paged weight ledger byte-exactly.
#[test]
fn qwen35_q4_k_m_paged_matches_resident_64_tokens() {
    use inference_core::memory::{
        fill_model_weights, fill_paged_model_weights, fill_session_memory, CONV_HISTORY, KV_CACHE,
        LEDGER_LEN, METADATA, RECURRENT_STATE, REPACKED_WEIGHTS, SCRATCH, STORAGE_CACHE, WEIGHTS,
    };
    use model_store::{estimate, inspect_bytes, InspectLimits, RuntimeConfig};

    if cfg!(debug_assertions) {
        println!("skipping real qwen35 Q4_K_M paged parity in debug build (run --release)");
        return;
    }
    let root = repo_root();
    let name = "qwen3.5-0.8b-q4_k_m.gguf";
    let candidates = [
        root.join("models").join(name),
        root.join("tools/models/.cache/models").join(name),
    ];
    let Some(path) = candidates.into_iter().find(|p| p.exists()) else {
        if std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1") {
            panic!("missing model for Qwen3.5 Q4_K_M paged parity: {name}");
        }
        println!("skipping Qwen3.5 Q4_K_M paged parity: {name} not found");
        return;
    };
    let backend = Aarch64::new(detect_cpu_features());
    let pool = ThreadPool::new(4);

    let bytes = std::fs::read(&path).expect("read qwen35 Q4_K_M");
    let info = inspect_bytes(&bytes, &InspectLimits::default()).expect("inspect qwen35 Q4_K_M");
    assert!(info.has_k_quant, "Q4_K_M header must set has_k_quant");
    let gguf = Gguf::parse(&bytes, &Limits::default()).expect("gguf parse Q4_K_M");
    let tok = Tokenizer::from_gguf(&gguf).expect("tokenizer Q4_K_M");
    let prompt_text = "Once upon a time there was a curious little robot who loved to read books and explore the stars.";
    let mut prompt = Vec::new();
    tok.encode(prompt_text, tok.add_bos, 64, &mut prompt)
        .expect("tokenize");
    drop(tok);
    assert!(
        prompt.len() > 16,
        "prompt must cross the 16-token prefill chunk boundary (got {})",
        prompt.len()
    );
    let mut resident = Model::load(&gguf).expect("resident qwen35 Q4_K_M");
    assert!(resident.is_qwen35());
    let weight_bytes = resident.weight_bytes();
    assert!(weight_bytes > QWEN_BUDGET_BYTES);
    let opts = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len: prompt.len() + GEN + 2,
        max_bytes: u64::MAX,
    };
    let mut resident_weights_ledger = [0u64; LEDGER_LEN];
    fill_model_weights(&mut resident, &mut resident_weights_ledger);
    assert_eq!(resident_weights_ledger[REPACKED_WEIGHTS], 0);
    assert!(resident_weights_ledger[WEIGHTS] > 0);

    let batches = [16usize, 64];
    let mut resident_results = Vec::new();
    for batch in batches {
        let cfg = RuntimeConfig::new(opts.context_len, 0).with_prefill_batch(batch);
        let est = estimate(&info, &cfg).expect("model-store estimate");
        let plan =
            Session::plan_with_prefill_batch(&resident, &opts, batch).expect("resident plan");
        assert_eq!(
            est.kv_cache,
            plan.state_bytes(),
            "resident state estimate at batch {batch}"
        );
        assert_eq!(
            est.runtime_buffers,
            plan.scratch_bytes(),
            "resident scratch estimate at batch {batch}"
        );
        let rec_len = (plan.recurrent_state_bytes() / 4) as usize;
        let conv_len = (plan.conv_history_bytes() / 4) as usize;
        let session = Session::new_with_prefill_batch(&resident, opts, batch).unwrap();
        let mem = session.memory();
        assert_eq!(
            mem.kv_cache_bytes, est.kv_cache,
            "resident session state at batch {batch}"
        );
        assert_eq!(
            mem.scratch_bytes, est.runtime_buffers,
            "resident session scratch at batch {batch}"
        );
        let mut ledger = [0u64; LEDGER_LEN];
        fill_session_memory(&session, &mut ledger);
        assert_eq!(
            ledger[KV_CACHE] + ledger[RECURRENT_STATE] + ledger[CONV_HISTORY],
            est.kv_cache,
            "resident ledger state at batch {batch}"
        );
        assert_eq!(ledger[KV_CACHE], plan.kv_cache_bytes());
        assert_eq!(ledger[RECURRENT_STATE], plan.recurrent_state_bytes());
        assert_eq!(ledger[CONV_HISTORY], plan.conv_history_bytes());
        assert_eq!(
            ledger[SCRATCH], est.runtime_buffers,
            "resident ledger scratch at batch {batch}"
        );
        drop(session);
        let run = kqwen_resident_run(
            &resident, &prompt, &backend, &pool, batch, opts, rec_len, conv_len,
        );
        resident_results.push(run);
    }
    // Resident prefill chunking must itself be bit-invariant across batches.
    assert_eq!(
        resident_results[0], resident_results[1],
        "resident batch 16 vs 64 differ"
    );

    drop(resident);
    drop(gguf);
    drop(bytes);

    // Paged run: header-only open + bounded frames; measure heap stats as in
    // the existing Q4_0 paged parity test.
    ALLOC.reset_peak();
    let baseline_live = ALLOC.live_bytes();
    let root = path.parent().unwrap().to_path_buf();
    let filename = path.file_name().unwrap().to_str().unwrap().to_string();
    let mut fs_store = FsFileStore::new(&root);
    let mut provider = PagedWeights::open(
        Box::new(FileStoreShards::new(&mut fs_store, vec![filename])),
        CacheConfig {
            budget_bytes: QWEN_BUDGET_BYTES,
            max_frame_bytes: FRAME_BYTES,
        },
        &HeaderLimits::default(),
    )
    .expect("qwen35 Q4_K_M paged open");
    let mut paged_model = Model::load_paged(&mut provider).expect("qwen35 Q4_K_M paged model");
    assert!(paged_model.is_qwen35());
    assert!(paged_model.is_paged());
    assert_eq!(paged_model.weight_bytes(), weight_bytes);
    assert!(matches!(
        paged_model.adopt_q4_0x4(&inference_core::Q4x4Repacked::default()),
        Err(InferenceError::Model(GgufError::InvalidConfig(_)))
    ));

    for (idx, batch) in batches.iter().copied().enumerate() {
        let cfg = RuntimeConfig::new(opts.context_len, 0).with_prefill_batch(batch);
        let est = estimate(&info, &cfg).expect("paged model-store estimate");
        let plan =
            Session::plan_with_prefill_batch(&paged_model, &opts, batch).expect("paged plan");
        assert_eq!(
            est.kv_cache,
            plan.state_bytes(),
            "paged state estimate at batch {batch}"
        );
        assert_eq!(
            est.runtime_buffers,
            plan.scratch_bytes(),
            "paged scratch estimate at batch {batch}"
        );
        let rec_len = (plan.recurrent_state_bytes() / 4) as usize;
        let conv_len = (plan.conv_history_bytes() / 4) as usize;
        let session = Session::new_with_prefill_batch(&paged_model, opts, batch).unwrap();
        let mem = session.memory();
        assert_eq!(
            mem.kv_cache_bytes, est.kv_cache,
            "paged session state at batch {batch}"
        );
        assert_eq!(
            mem.scratch_bytes, est.runtime_buffers,
            "paged session scratch at batch {batch}"
        );
        let mut ledger = [0u64; LEDGER_LEN];
        fill_session_memory(&session, &mut ledger);
        assert_eq!(
            ledger[KV_CACHE] + ledger[RECURRENT_STATE] + ledger[CONV_HISTORY],
            est.kv_cache
        );
        assert_eq!(ledger[SCRATCH], est.runtime_buffers);
        drop(session);

        let got = kqwen_paged_run(
            &paged_model,
            &prompt,
            &backend,
            &pool,
            batch,
            opts,
            &mut provider,
            rec_len,
            conv_len,
        );
        assert_eq!(
            got, resident_results[idx],
            "Q4_K_M paged batch={batch} tokens/logits/state differ from resident"
        );
        let stats = provider.stats();
        let resident_bytes = provider.resident_bytes();
        let mut p_ledger = [0u64; LEDGER_LEN];
        fill_paged_model_weights(&stats, QWEN_BUDGET_BYTES, &mut p_ledger);
        assert_eq!(
            p_ledger[WEIGHTS],
            stats.small_weight_bytes + stats.cache_live_bytes.min(QWEN_BUDGET_BYTES)
        );
        assert_eq!(p_ledger[REPACKED_WEIGHTS], 0);
        assert_eq!(p_ledger[METADATA], stats.metadata_bytes);
        assert_eq!(p_ledger[STORAGE_CACHE], 0);
        assert_eq!(stats.pinned_bytes, 0);
        assert!(stats.cache_live_bytes <= QWEN_BUDGET_BYTES);
        assert!(stats.max_read_bytes <= FRAME_BYTES as u64);
        assert!(stats.misses > 0 && stats.reads > 0);
        assert!(resident_bytes.peak_resident_bytes < weight_bytes);
        let peak_heap_delta = ALLOC.peak_bytes().saturating_sub(baseline_live);
        let live_delta = ALLOC.live_bytes().saturating_sub(baseline_live);
        println!(
            "qwen35_q4_k_m_paged_parity: batch={batch} tokens={} logits_bits_exact=true state_bits_exact=true max_logit_abs_diff=0 prompt_tokens={} generated={} workers={}",
            got.tokens.len(),
            prompt.len(),
            GEN,
            pool.workers()
        );
        println!(
            "qwen35_q4_k_m_paged_ledger: batch={batch} est_state={} est_scratch={} weights={} repacked={} metadata={} storage_cache={} file_bytes={} cache_live={} small={} budget={} frame={} peak_heap_delta={peak_heap_delta} live_delta={live_delta}",
            est.kv_cache,
            est.runtime_buffers,
            p_ledger[WEIGHTS],
            p_ledger[REPACKED_WEIGHTS],
            p_ledger[METADATA],
            p_ledger[STORAGE_CACHE],
            weight_bytes,
            stats.cache_live_bytes,
            stats.small_weight_bytes,
            QWEN_BUDGET_BYTES,
            FRAME_BYTES,
        );
    }
}
