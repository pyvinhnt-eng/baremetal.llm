//! Phase 24 memory admission: the header-only estimate against bytes really
//! allocated on a rotated, split qwen35 model, and refusal one byte under
//! every limit. The counting allocator is process-wide, so everything that
//! runs by default is one test.
//!
//! The real-file report is ignored:
//! `LOYAL_GGUF=.. cargo test --release -p platform-hosted --test memory_admission -- --ignored --nocapture`

use benchmark::alloc_counter::CountingAlloc;
use compute::GgmlType;
use inference_core::{InferenceError, KvType, Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use model_store::{
    estimate, estimate_paged, inspect_bytes, paged_frame_budget, InspectLimits, MemoryEstimate,
    ModelError, ModelInfo, RuntimeConfig,
};
use paged_weights::{CacheConfig, FileStoreShards, HeaderLimits, PagedWeights};
use platform_hosted::{admission, FsFileStore};
use std::path::{Path, PathBuf};
use tokenizer::Tokenizer;

#[global_allocator]
static ALLOC: CountingAlloc<std::alloc::System> = CountingAlloc::new(std::alloc::System);

const DIM: u64 = 256;
const HIDDEN: u64 = 512;
const HEAD_DIM: u64 = 64;
const STATE: u64 = 64;
const GROUPS: u64 = 2;
const V_HEADS: u64 = 4;
const INNER: u64 = V_HEADS * STATE;
const VOCAB: u64 = 2048;
const BLOCK: u32 = 64;
const CTX: usize = 512;
const FRAME: u64 = 64 * 1024;

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

#[derive(Default)]
struct Kv {
    bytes: Vec<u8>,
    count: u64,
}

impl Kv {
    fn key(&mut self, key: &str, ty: u32) {
        put_str(&mut self.bytes, key);
        self.bytes.extend_from_slice(&ty.to_le_bytes());
        self.count += 1;
    }
    fn u32(&mut self, key: &str, v: u32) {
        self.key(key, 4);
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, key: &str, v: f32) {
        self.key(key, 6);
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }
    fn string(&mut self, key: &str, v: &str) {
        self.key(key, 8);
        put_str(&mut self.bytes, v);
    }
    fn array(&mut self, key: &str, elem: u32, len: usize) {
        self.key(key, 9);
        self.bytes.extend_from_slice(&elem.to_le_bytes());
        self.bytes.extend_from_slice(&(len as u64).to_le_bytes());
    }
    fn i32s(&mut self, key: &str, v: &[i32]) {
        self.array(key, 5, v.len());
        v.iter()
            .for_each(|x| self.bytes.extend_from_slice(&x.to_le_bytes()));
    }
    fn strings(&mut self, key: &str, v: &[String]) {
        self.array(key, 8, v.len());
        v.iter().for_each(|s| put_str(&mut self.bytes, s));
    }
}

/// What the file declares under `prism.hadamard.*`, and what goes wrong.
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    None,
    Version2,
    FloatRotated,
    UnsharedPair,
}

/// Layer 0 is DeltaNet with split projections, layer 1 attention. Zero data:
/// only shapes and types decide what is allocated.
fn model(fault: Fault) -> Vec<u8> {
    use GgmlType::{F16, F32, Q2_K, Q3_K, TQ1_0};
    let mut tensors: Vec<(String, Vec<u64>, GgmlType)> = Vec::new();
    let mut names: Vec<String> = vec!["output.weight".into()];
    let channels = 2 * GROUPS * STATE + INNER;
    let ffn_gate_ty = if fault == Fault::FloatRotated {
        F16
    } else {
        TQ1_0
    };
    tensors.push(("token_embd.weight".into(), vec![DIM, VOCAB], Q2_K));
    tensors.push(("output.weight".into(), vec![DIM, VOCAB], Q3_K));
    tensors.push(("output_norm.weight".into(), vec![DIM], F32));
    for layer in 0..2u64 {
        let mut add = |kind: &str, dims: Vec<u64>, ty, rotated: bool| {
            let name = format!("blk.{layer}.{kind}");
            if rotated {
                names.push(name.clone());
            }
            tensors.push((name, dims, ty));
        };
        add("attn_norm.weight", vec![DIM], F32, false);
        add("post_attention_norm.weight", vec![DIM], F32, false);
        add("ffn_gate.weight", vec![DIM, HIDDEN], ffn_gate_ty, true);
        let skip = fault == Fault::UnsharedPair;
        add("ffn_up.weight", vec![DIM, HIDDEN], TQ1_0, !skip);
        add("ffn_down.weight", vec![HIDDEN, DIM], TQ1_0, true);
        if layer == 0 {
            add("attn_qkv.weight", vec![DIM, channels], TQ1_0, true);
            add("attn_gate.weight", vec![DIM, INNER], TQ1_0, true);
            add("ssm_conv1d.weight", vec![4, channels], F32, false);
            add("ssm_a", vec![V_HEADS], F32, false);
            add("ssm_dt.bias", vec![V_HEADS], F32, false);
            add("ssm_beta.weight", vec![DIM, V_HEADS], F16, false);
            add("ssm_alpha.weight", vec![DIM, V_HEADS], F16, false);
            add("ssm_norm.weight", vec![STATE], F32, false);
            add("ssm_out.weight", vec![INNER, DIM], TQ1_0, true);
        } else {
            add("attn_q.weight", vec![DIM, 8 * HEAD_DIM], TQ1_0, true);
            add("attn_k.weight", vec![DIM, HEAD_DIM], TQ1_0, true);
            add("attn_v.weight", vec![DIM, HEAD_DIM], TQ1_0, true);
            add("attn_q_norm.weight", vec![HEAD_DIM], F32, false);
            add("attn_k_norm.weight", vec![HEAD_DIM], F32, false);
            add("attn_output.weight", vec![4 * HEAD_DIM, DIM], TQ1_0, true);
        }
    }

    let mut kv = Kv::default();
    kv.string("general.architecture", "qwen35");
    for (key, v) in [
        ("block_count", 2),
        ("nextn_predict_layers", 0),
        ("context_length", 4096),
        ("embedding_length", DIM),
        ("feed_forward_length", HIDDEN),
        ("attention.head_count", 4),
        ("attention.head_count_kv", 1),
        ("attention.key_length", HEAD_DIM),
        ("attention.value_length", HEAD_DIM),
        ("rope.dimension_count", 4),
        ("ssm.conv_kernel", 4),
        ("ssm.state_size", STATE),
        ("ssm.group_count", GROUPS),
        ("ssm.time_step_rank", V_HEADS),
        ("ssm.inner_size", INNER),
    ] {
        kv.u32(&format!("qwen35.{key}"), v as u32);
    }
    kv.f32("qwen35.attention.layer_norm_rms_epsilon", 1e-5);
    kv.f32("qwen35.rope.freq_base", 10_000.0);
    kv.i32s("qwen35.rope.dimension_sections", &[1, 1, 0, 0]);
    kv.array("qwen35.attention.recurrent_layers", 7, 2);
    kv.bytes.extend_from_slice(&[1, 0]);
    kv.string("tokenizer.ggml.model", "gpt2");
    let tokens: Vec<String> = (0..VOCAB).map(|i| format!("t{i}")).collect();
    kv.strings("tokenizer.ggml.tokens", &tokens);
    kv.strings("tokenizer.ggml.merges", &["t 0".to_string()]);
    let version = if fault == Fault::Version2 { 2 } else { 1 };
    kv.u32("prism.hadamard.version", version);
    kv.u32("prism.hadamard.block_size", BLOCK);
    kv.string(
        "prism.hadamard.transform",
        "normalized-sylvester-walsh-hadamard",
    );
    kv.string("prism.hadamard.axis", "input-last-dimension");
    kv.string("prism.hadamard.sign_mode", "explicit");
    let widths = [DIM as i32, HIDDEN as i32];
    kv.i32s("prism.hadamard.sign_widths", &widths);
    let signs: Vec<i32> = (0..widths.iter().sum::<i32>())
        .map(|i| if i % 3 == 0 { -1 } else { 1 })
        .collect();
    kv.i32s("prism.hadamard.sign_values", &signs);
    kv.strings("prism.hadamard.weight_names", &names);

    let mut out = b"GGUF".to_vec();
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    out.extend_from_slice(&kv.count.to_le_bytes());
    out.extend_from_slice(&kv.bytes);
    let mut offset = 0u64;
    for (name, dims, ty) in &tensors {
        put_str(&mut out, name);
        out.extend_from_slice(&(dims.len() as u32).to_le_bytes());
        dims.iter()
            .for_each(|d| out.extend_from_slice(&d.to_le_bytes()));
        out.extend_from_slice(&ty.id().to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        let elems: u64 = dims.iter().product();
        let bytes = elems / ty.block_elems() as u64 * ty.block_bytes() as u64;
        offset = (offset + bytes).next_multiple_of(32);
    }
    out.resize(out.len().next_multiple_of(32) + offset as usize, 0);
    out
}

struct TempModel(PathBuf);

impl TempModel {
    fn new(bytes: &[u8]) -> Self {
        let path = std::env::temp_dir().join(format!("bmai-admission-{}.gguf", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        Self(path)
    }
}

impl Drop for TempModel {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Live-byte growth and peak growth while `f` runs.
fn counted<T>(f: impl FnOnce() -> T) -> (T, u64, u64) {
    let before = ALLOC.live_bytes();
    ALLOC.reset_peak();
    let value = f();
    let live = ALLOC.live_bytes().saturating_sub(before);
    let peak = ALLOC.peak_bytes().saturating_sub(before);
    (value, live, peak)
}

fn row(class: &str, estimated: u64, allocated: u64) {
    println!("  {class:<28} estimated={estimated:>12} allocated={allocated:>12}");
}

fn options(context_len: usize, kv_type: KvType) -> SessionOptions {
    SessionOptions {
        kv_type,
        context_len,
        max_bytes: u64::MAX,
    }
}

fn open<'s>(store: &'s mut FsFileStore, path: &Path, budget: u64) -> PagedWeights<'s> {
    let name = path.file_name().unwrap().to_str().unwrap().to_string();
    PagedWeights::open(
        Box::new(FileStoreShards::new(store, vec![name])),
        CacheConfig {
            budget_bytes: budget,
            max_frame_bytes: FRAME as u32,
        },
        &HeaderLimits::default(),
    )
    .unwrap()
}

/// `Session::new` one byte under its own plan: typed, and nothing large
/// allocated (Qwen3.5 builds its fixed-size graph templates, about 23 KB,
/// before it compares the budget).
fn refuses_session_one_byte_under(model: &Model<'_>, kv: KvType) {
    let plan = Session::plan(model, &options(CTX, kv)).unwrap();
    let mut opts = options(CTX, kv);
    opts.max_bytes = plan.total_bytes() - 1;
    let (result, _, peak) = counted(|| Session::new(model, opts).map(drop));
    assert_eq!(
        result,
        Err(InferenceError::OutOfMemoryBudget {
            requested: plan.total_bytes()
        })
    );
    assert!(peak < 64 << 10, "refused session allocated {peak} bytes");
}

/// Compares every class for a resident load and a paged load of `path`,
/// running `tokens` through both. Returns the header info.
fn account(path: &Path, frame_cache: u64, tokens: &[u32]) -> ModelInfo {
    let info = inspect_bytes(&std::fs::read(path).unwrap(), &InspectLimits::default()).unwrap();
    assert!(info.supported, "{:?}", info.unsupported_reason);
    let config = RuntimeConfig::new(CTX, 0);
    let est = estimate(&info, &config).unwrap();
    let backend = backend_scalar::Scalar;
    let aarch64 = backend_aarch64::Aarch64::new(platform_hosted::detect_cpu_features());
    let backend: &dyn compute::Backend = if cfg!(target_arch = "aarch64") {
        &aarch64
    } else {
        &backend
    };
    let pool = platform_hosted::ThreadPool::new(4);

    // The resident model is dropped before the paged one is measured.
    println!("resident (context {CTX}, KV f32):");
    let logits = {
        let base = ALLOC.live_bytes();
        let (bytes, file, _) = counted(|| std::fs::read(path).unwrap());
        let (gguf, gguf_live, gguf_peak) =
            counted(|| Gguf::parse(&bytes, &Limits::default()).unwrap());
        let (_tokenizer, tok, _) = counted(|| Tokenizer::from_gguf(&gguf).unwrap());
        let (model, copies, _) = counted(|| Model::load(&gguf).unwrap());
        let mut ledger = [0u64; inference_core::memory::LEDGER_LEN];
        inference_core::memory::fill_model_metadata(&model, &mut ledger);
        let in_ledger = ledger[inference_core::memory::METADATA];
        let (session, session_bytes, _) =
            counted(|| Session::new(&model, options(CTX, KvType::F32)).unwrap());
        let mut session = session;
        ALLOC.reset_peak();
        session
            .prefill(tokens, backend, &pool, &mut NoHook)
            .unwrap();
        let resident_live = ALLOC.live_bytes() - base;
        let small = est.weights - info.file_size - 31;
        row("file (packed + header)", info.file_size + 31, file);
        row("header tables (gguf)", est.temporary, gguf_peak);
        row("copies, layers, rotation", small, copies);
        row("ledger metadata", in_ledger, copies);
        row("tokenizer", est.tokenizer, tok);
        row(
            "state + scratch + graphs",
            est.kv_cache + est.runtime_buffers,
            session_bytes,
        );
        row("total", est.total, resident_live);
        // The test harness thread may free a few bytes during a measurement.
        assert!(session_bytes.abs_diff(est.kv_cache + est.runtime_buffers) < 1024);
        assert!(file <= info.file_size + 31);
        assert!(gguf_live <= gguf_peak && gguf_peak <= est.temporary);
        assert!(
            copies <= small,
            "model heap {copies} above estimate {small}"
        );
        // The ledger counts the same heap, to within container headers.
        assert!(
            in_ledger.abs_diff(copies) <= 2048 + copies / 100,
            "{in_ledger}"
        );
        assert!(tok <= est.tokenizer);
        assert!(resident_live <= est.total);
        for kv in [KvType::F32, KvType::F16, KvType::Q8_0] {
            refuses_session_one_byte_under(&model, kv);
            let plan = Session::plan(&model, &options(CTX, kv)).unwrap();
            let by_kv = estimate(&info, &config.with_kv(admission::kv_precision(kv))).unwrap();
            assert_eq!(by_kv.kv_cache + by_kv.runtime_buffers, plan.total_bytes());
        }
        session.logits().to_vec()
    };

    println!("paged (frame cache {frame_cache}):");
    let fixed = estimate_paged(&info, &config, false).unwrap();
    let mut store = FsFileStore::new(path.parent().unwrap());
    let base = ALLOC.live_bytes();
    ALLOC.reset_peak();
    let mut provider = open(&mut store, path, frame_cache);
    let (model, copies, _) = counted(|| Model::load_paged(&mut provider).unwrap());
    let metadata = provider.resident_bytes().metadata_bytes;
    let loaded = ALLOC.live_bytes() - base;
    let mut session = Session::new(&model, options(CTX, KvType::F32)).unwrap();
    refuses_session_one_byte_under(&model, KvType::F32);
    ALLOC.reset_peak();
    session
        .prefill_paged(tokens, backend, &pool, &mut NoHook, &mut provider)
        .unwrap();
    let peak = ALLOC.peak_bytes() - base;
    row("header metadata", 0, metadata);
    row("copies, layers, rotation", 0, copies);
    row("all resident but state", fixed.weights, loaded);
    row(
        "peak, frames included",
        fixed.total + frame_cache + frame_cache / 511,
        peak,
    );
    assert!(loaded <= fixed.weights, "{loaded} above {}", fixed.weights);
    assert!(peak <= fixed.total + frame_cache + frame_cache / 511);
    assert_eq!(session.logits(), &logits[..], "paged differs from resident");
    info
}

#[test]
fn estimate_covers_allocations_and_refuses_one_byte_under() {
    let file = TempModel::new(&model(Fault::None));
    let info = account(&file.0, 4 * FRAME, &[1, 2, 3]);
    assert!(info.rotation_bytes.is_some());
    let config = RuntimeConfig::new(CTX, 0);

    // Resident: one byte under the estimate is typed and reads only the header.
    let est = estimate(&info, &config).unwrap();
    let gate = |available| admission::resident(&file.0, Some(CTX), CTX, KvType::F32, 16, available);
    assert_eq!(gate(est.total).unwrap(), est);
    let (refused, _, peak) = counted(|| gate(est.total - 1));
    assert!(matches!(
        refused,
        Err(ModelError::OutOfBudgetEstimate { estimate, available })
            if estimate == est && available == est.total - 1
    ));
    assert!(peak < est.total / 2, "refusal allocated {peak} bytes");

    // Paged: the smallest admitted budget holds exactly one frame.
    let fixed = estimate_paged(&info, &config, false).unwrap();
    let needed: MemoryEstimate = paged_frame_budget(&fixed, FRAME, 0).unwrap_err();
    assert!(paged_frame_budget(&fixed, FRAME, needed.total).unwrap() >= FRAME);
    let name = file.0.file_name().unwrap().to_str().unwrap().to_string();
    let root = file.0.parent().unwrap();
    let gate = |available| {
        admission::paged(
            root,
            std::slice::from_ref(&name),
            CTX,
            KvType::F32,
            FRAME,
            available,
        )
    };
    assert!(gate(needed.total).is_ok());
    let (refused, _, peak) = counted(|| gate(needed.total - 1));
    assert!(matches!(
        refused,
        Err(ModelError::OutOfBudgetEstimate { .. })
    ));
    assert!(peak < fixed.total, "refusal allocated {peak} bytes");

    // `inspect` marks a rotated model the engine refuses, for the same files.
    for fault in [Fault::Version2, Fault::FloatRotated, Fault::UnsharedPair] {
        let bytes = model(fault);
        let info = inspect_bytes(&bytes, &InspectLimits::default()).unwrap();
        assert!(!info.supported);
        let reason = info.unsupported_reason.unwrap();
        assert!(reason.starts_with("prism.hadamard"), "{reason}");
        let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
        assert!(Model::load(&gguf).is_err(), "{reason}");
    }
}

fn loyal() -> PathBuf {
    PathBuf::from(std::env::var("LOYAL_GGUF").expect("set LOYAL_GGUF"))
}

#[test]
#[ignore = "needs LOYAL_GGUF"]
fn real_file_allocations_by_class() {
    account(&loyal(), 256 << 20, &[760, 2250]);
}

/// The planner's table for `docs/phase24/MEMORY.md`. Loads only the header and
/// small tensors.
#[test]
#[ignore = "needs LOYAL_GGUF"]
fn real_file_planner_table() {
    let path = loyal();
    let mut store = FsFileStore::new(path.parent().unwrap());
    let mut provider = open(&mut store, &path, 1 << 20);
    let model = Model::load_paged(&mut provider).unwrap();
    println!("weights={}", model.weight_bytes());
    for context_len in [512, 2048, 8192, 262_144] {
        for kv in [KvType::F32, KvType::F16, KvType::Q8_0] {
            for batch in [16, platform_hosted::HOSTED_PREFILL_BATCH] {
                let plan =
                    Session::plan_with_prefill_batch(&model, &options(context_len, kv), batch)
                        .unwrap();
                println!(
                    "context={context_len} kv={} batch={batch} attention_kv={} recurrent={} conv={} scratch={} session={}",
                    kv.name(),
                    plan.kv_cache_bytes(),
                    plan.recurrent_state_bytes(),
                    plan.conv_history_bytes(),
                    plan.scratch_bytes(),
                    plan.total_bytes()
                );
            }
        }
    }
}
