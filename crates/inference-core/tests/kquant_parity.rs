//! Phase 21 Q2d/Q2e: real Qwen3.5-0.8B `Q4_K_M` release gate.
//!
//! The OWNER K-quant parity rule (`docs/phase21/PLAN.md`, 2026-12-19) keeps
//! the greedy next-token rule against llama.cpp unchanged and replaces the
//! old 0.35 top-5 logit limit with an accuracy check against the exact-math
//! f64 reference F on six prompts x 32 teacher-forced steps:
//!
//! * The committed vector (`tests/vectors/qwen3.5-0.8b-q4_k_m-f64.json`)
//!   stores B's top-5 token ids per step, F logits at those ids, the B and U
//!   error statistics against F, and the llama.cpp greedy reference tokens.
//! * For each configuration X, the per-step error is
//!   `max_{id in B_top5(step)} |logit_X(id) - logit_F(id)|`; overall median,
//!   95th percentile and maximum are over the 192 steps (linear interpolation
//!   between order statistics, h = (n-1)*p).
//! * PASS requires our median, 95th percentile and maximum error each to be
//!   no larger than the worse of llama.cpp batched (B) and ubatch=1 (U).
//! * The original greedy next-token rule is restored alongside the f64
//!   check: both 64-step cases of `tests/vectors/qwen3.5-0.8b-q4_k_m.json`
//!   run teacher-forced, prompt token ids must match, and each greedy argmax
//!   must match the reference token except at near ties where our own top-2
//!   gap is < 0.35 and the reference token is in our top-2, with at most 2
//!   exemptions PER CASE. The old 0.35 top-5 logit comparison stays removed.
//! * For the six 32-step prompts, greedy mismatches are reported per prompt
//!   as an additional check: each mismatch must still have our own top-2 gap
//!   < 0.35 and the reference token in our top-2; this is not the original
//!   64-step rule (no pooled allowance).
//!
//! Both our backends are covered (`scalar` and `aarch64`/NEON), with the
//! two backends and cases run in parallel scoped threads.
//! Real-model runs are skipped in debug builds unless `KQUANT_PARITY_FULL=1`
//! is set; `BMLLM_REQUIRE_MODELS=1` and `KQUANT_PARITY_CASES=...` follow the
//! existing test conventions.

#[path = "../../../tests/support/json.rs"]
mod json;

use backend_aarch64::Aarch64;
use backend_scalar::Scalar;
use compute::Backend;
use inference_core::{Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::{CpuFeatures, InlinePool};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tokenizer::Tokenizer;

const F64_VECTOR_FILE: &str = "qwen3.5-0.8b-q4_k_m-f64.json";
const ORIGINAL_VECTOR_FILE: &str = "qwen3.5-0.8b-q4_k_m.json";
const NEAR_TIE_GAP: f32 = 0.35;
const MAX_EXEMPTIONS_PER_CASE: usize = 2;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn require_models() -> bool {
    std::env::var("BMLLM_REQUIRE_MODELS").is_ok_and(|v| v == "1")
}

fn model_path(root: &Path, weights: &str) -> Option<PathBuf> {
    let name = format!("qwen3.5-0.8b-{weights}.gguf");
    let candidates = [
        root.join("models").join(&name),
        root.join("tools/models/.cache/models").join(&name),
    ];
    candidates.into_iter().find(|p| p.exists())
}

#[derive(Clone, Copy, Debug)]
struct Stats {
    median: f64,
    p95: f64,
    max: f64,
}

struct Case {
    label: String,
    prompt: String,
    prompt_tokens: Vec<u32>,
    greedy_tokens: Vec<u32>,
    top5_ids: Vec<Vec<u32>>,
    f64_logits: Vec<Vec<f64>>,
}

struct Vector {
    cases: Vec<Case>,
    b_stats: Stats,
    u_stats: Stats,
}

struct OriginalCase {
    label: String,
    prompt: String,
    prompt_tokens: Vec<u32>,
    generated: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
enum BackendKind {
    Scalar,
    Aarch64,
}

impl BackendKind {
    fn name(self) -> &'static str {
        match self {
            Self::Scalar => "scalar",
            Self::Aarch64 => "aarch64",
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum JobKind {
    Original(usize),
    F64(usize),
}

#[derive(Clone, Copy, Debug)]
struct JobSpec {
    backend: BackendKind,
    kind: JobKind,
}

struct OriginalOutcome {
    backend_name: &'static str,
    backend_display: String,
    case_idx: usize,
    steps: usize,
    exemptions: Vec<String>,
    unexpected: Vec<String>,
    first_mismatch: Option<String>,
    min_margin: (f32, Option<(usize, u32, u32, f32)>),
    elapsed: f64,
}

struct F64CaseOutcome {
    backend_name: &'static str,
    backend_display: String,
    case_idx: usize,
    steps: usize,
    errors: Vec<f64>,
    exemptions: Vec<String>,
    unexpected: Vec<String>,
    first_mismatch: Option<String>,
    min_margin: (f32, Option<(usize, u32, u32, f32)>),
    elapsed: f64,
}

enum JobResult {
    Original(OriginalOutcome),
    F64(F64CaseOutcome),
}

fn parse_stats(v: &json::Json, which: &str) -> Result<Stats, String> {
    let get = |key: &str| -> Result<f64, String> {
        v.get(key)
            .and_then(|x| x.as_f64())
            .ok_or_else(|| format!("vector error_stats.{which}.{key} missing"))
    };
    Ok(Stats {
        median: get("median")?,
        p95: get("p95")?,
        max: get("max")?,
    })
}

fn parse_vector(root: &Path) -> Result<Option<Vector>, String> {
    let path = root.join("tests/vectors").join(F64_VECTOR_FILE);
    if !path.exists() {
        if require_models() {
            return Err(format!(
                "missing qwen3.5 Q4_K_M f64 vector: {}",
                path.display()
            ));
        }
        println!(
            "skipping qwen3.5 K-quant parity: vector {} missing",
            path.display()
        );
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).expect("read qwen3.5 Q4_K_M f64 vector json");
    let doc = json::parse(&text).expect("parse qwen3.5 Q4_K_M f64 vector json");
    let stats = doc
        .get("error_stats")
        .ok_or_else(|| "vector error_stats missing".to_string())?;
    let b_stats = parse_stats(
        stats
            .get("B")
            .ok_or_else(|| "vector error_stats.B missing".to_string())?,
        "B",
    )?;
    let u_stats = parse_stats(
        stats
            .get("U")
            .ok_or_else(|| "vector error_stats.U missing".to_string())?,
        "U",
    )?;
    let cases = doc
        .get("cases")
        .and_then(|x| x.as_arr())
        .ok_or_else(|| "vector cases array missing".to_string())?;
    let mut out = Vec::with_capacity(cases.len());
    for (idx, case) in cases.iter().enumerate() {
        let label = format!("f64 case {idx}");
        let prompt = case
            .get("prompt")
            .and_then(|x| x.as_str())
            .unwrap_or("<unnamed>")
            .to_string();
        let prompt_tokens = case
            .get("prompt_tokens")
            .and_then(|x| x.as_arr())
            .ok_or_else(|| format!("{label}: prompt_tokens missing"))?
            .iter()
            .map(|x| x.as_u64().unwrap() as u32)
            .collect();
        let greedy_tokens = case
            .get("greedy_tokens")
            .and_then(|x| x.as_arr())
            .ok_or_else(|| format!("{label}: greedy_tokens missing"))?
            .iter()
            .map(|x| x.as_u64().unwrap() as u32)
            .collect::<Vec<_>>();
        let top5_ids = case
            .get("top5_ids")
            .and_then(|x| x.as_arr())
            .ok_or_else(|| format!("{label}: top5_ids missing"))?
            .iter()
            .map(|step| {
                step.as_arr()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_u64().unwrap() as u32)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let f64_logits = case
            .get("f64_logits")
            .and_then(|x| x.as_arr())
            .ok_or_else(|| format!("{label}: f64_logits missing"))?
            .iter()
            .map(|step| {
                step.as_arr()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_f64().unwrap())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        if greedy_tokens.len() != top5_ids.len() || greedy_tokens.len() != f64_logits.len() {
            return Err(format!("{label}: step array lengths differ"));
        }
        for (step, ids) in top5_ids.iter().enumerate() {
            if ids.len() != 5 || f64_logits[step].len() != 5 {
                return Err(format!("{label}: step {step} is not top-5"));
            }
        }
        out.push(Case {
            label,
            prompt,
            prompt_tokens,
            greedy_tokens,
            top5_ids,
            f64_logits,
        });
    }
    Ok(Some(Vector {
        cases: out,
        b_stats,
        u_stats,
    }))
}

fn parse_original_vector(root: &Path) -> Result<Option<Vec<OriginalCase>>, String> {
    let path = root.join("tests/vectors").join(ORIGINAL_VECTOR_FILE);
    if !path.exists() {
        if require_models() {
            return Err(format!(
                "missing qwen3.5 Q4_K_M original vector: {}",
                path.display()
            ));
        }
        println!(
            "skipping qwen3.5 K-quant parity: original vector {} missing",
            path.display()
        );
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).expect("read qwen3.5 Q4_K_M original vector json");
    let doc = json::parse(&text).expect("parse qwen3.5 Q4_K_M original vector json");
    let cases = doc
        .get("cases")
        .and_then(|x| x.as_arr())
        .ok_or_else(|| "original vector cases array missing".to_string())?;
    let mut out = Vec::with_capacity(cases.len());
    for (idx, case) in cases.iter().enumerate() {
        let label = format!("original case {idx}");
        let prompt = case
            .get("prompt")
            .and_then(|x| x.as_str())
            .unwrap_or("<unnamed>")
            .to_string();
        let prompt_tokens = case
            .get("prompt_tokens")
            .and_then(|x| x.as_arr())
            .ok_or_else(|| format!("{label}: prompt_tokens missing"))?
            .iter()
            .map(|x| x.as_u64().unwrap() as u32)
            .collect();
        let generated = case
            .get("generated")
            .and_then(|x| x.as_arr())
            .ok_or_else(|| format!("{label}: generated missing"))?
            .iter()
            .map(|x| x.as_u64().unwrap() as u32)
            .collect::<Vec<_>>();
        out.push(OriginalCase {
            label,
            prompt,
            prompt_tokens,
            generated,
        });
    }
    if out.len() != 2 {
        return Err(format!(
            "original vector: expected 2 cases, found {}",
            out.len()
        ));
    }
    for case in &out {
        if case.generated.len() != 64 {
            return Err(format!(
                "{}: expected 64 generated tokens, found {}",
                case.label,
                case.generated.len()
            ));
        }
    }
    Ok(Some(out))
}

fn check_prompt_tokens(
    label: &str,
    prompt: &str,
    expected: &[u32],
    model: &Model<'_>,
    tok: &Tokenizer,
) -> Result<(), String> {
    let mut got = Vec::new();
    tok.encode(prompt, tok.add_bos, model.config.max_seq_len, &mut got)
        .map_err(|e| format!("{label}: tokenizer error {e:?}"))?;
    if got != expected {
        return Err(format!(
            "{label}: prompt token ids differ: got {got:?}, want {expected:?}"
        ));
    }
    Ok(())
}

fn argmax(logits: &[f32]) -> u32 {
    let mut best = 0usize;
    for (i, &v) in logits.iter().enumerate().skip(1) {
        if v > logits[best] {
            best = i;
        }
    }
    best as u32
}

/// Returns `(best_id, best_logit, second_id, second_logit)`.
fn top_two(logits: &[f32]) -> (u32, f32, u32, f32) {
    assert!(logits.len() >= 2);
    let (mut b0, mut b1) = (0usize, 1usize);
    if logits[b1] > logits[b0] {
        core::mem::swap(&mut b0, &mut b1);
    }
    for (i, &v) in logits.iter().enumerate().skip(2) {
        if v > logits[b0] {
            b1 = b0;
            b0 = i;
        } else if v > logits[b1] {
            b1 = i;
        }
    }
    (b0 as u32, logits[b0], b1 as u32, logits[b1])
}

fn percentile_linear(sorted: &[f64], p: f64) -> f64 {
    assert!(!sorted.is_empty());
    let h = (sorted.len() - 1) as f64 * p;
    let lo = h.floor() as usize;
    let hi = h.ceil() as usize;
    if lo == hi {
        sorted[lo]
    } else {
        sorted[lo] + (h - lo as f64) * (sorted[hi] - sorted[lo])
    }
}

fn stats(errors: &[f64]) -> Stats {
    let mut sorted = errors.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    Stats {
        median: percentile_linear(&sorted, 0.5),
        p95: percentile_linear(&sorted, 0.95),
        max: *sorted.last().unwrap(),
    }
}

fn run_original_case(
    case: &OriginalCase,
    backend: &dyn Backend,
    model: &Model<'_>,
) -> OriginalOutcome {
    let started = Instant::now();
    let pool = InlinePool;
    let mut hook = NoHook;
    let steps = case.generated.len();
    let needed = case.prompt_tokens.len() + steps + 1;
    let mut session = Session::new(
        model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: needed,
            max_bytes: u64::MAX,
        },
    )
    .expect("qwen35 K-quant session");
    session
        .prefill(&case.prompt_tokens, backend, &pool, &mut hook)
        .expect("qwen35 K-quant prefill");

    let mut exemptions = Vec::new();
    let mut unexpected = Vec::new();
    let mut first_mismatch = None;
    let mut min_margin = (f32::INFINITY, None);
    for (step, &want) in case.generated.iter().enumerate() {
        let logits = session.logits();
        let got = argmax(logits);
        let (b0, l0, b1, l1) = top_two(logits);
        let margin = l0 - l1;
        if margin < min_margin.0 {
            min_margin = (margin, Some((step, b0, b1, margin)));
        }
        if got != want {
            let ref_in_top2 = want == b0 || want == b1;
            let msg = format!(
                "{} step {step}: argmax {got} != ref {want}, own top2 ({b0}: {l0:.6}, {b1}: {l1:.6}), margin {margin:.6}, ref_in_top2={ref_in_top2}",
                case.label
            );
            if first_mismatch.is_none() {
                first_mismatch = Some(msg.clone());
            }
            if margin < NEAR_TIE_GAP && ref_in_top2 {
                exemptions.push(msg);
            } else {
                unexpected.push(msg);
            }
        }
        if step + 1 < steps {
            // Teacher forcing: feed the llama.cpp reference greedy token.
            session
                .decode(want, backend, &pool, &mut hook)
                .expect("qwen35 K-quant decode");
        }
    }
    OriginalOutcome {
        backend_name: "",
        backend_display: backend.name().to_string(),
        case_idx: 0,
        steps,
        exemptions,
        unexpected,
        first_mismatch,
        min_margin,
        elapsed: started.elapsed().as_secs_f64(),
    }
}

fn run_f64_case(
    case: &Case,
    case_idx: usize,
    backend: &dyn Backend,
    model: &Model<'_>,
) -> F64CaseOutcome {
    let started = Instant::now();
    let pool = InlinePool;
    let mut hook = NoHook;
    let steps = case.greedy_tokens.len();
    let needed = case.prompt_tokens.len() + steps + 1;
    let mut session = Session::new(
        model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: needed,
            max_bytes: u64::MAX,
        },
    )
    .expect("qwen35 K-quant f64 session");
    session
        .prefill(&case.prompt_tokens, backend, &pool, &mut hook)
        .expect("qwen35 K-quant f64 prefill");

    let mut errors = Vec::with_capacity(steps);
    let mut exemptions = Vec::new();
    let mut unexpected = Vec::new();
    let mut first_mismatch = None;
    let mut min_margin = (f32::INFINITY, None);
    for step in 0..steps {
        let logits = session.logits();
        let mut step_err = 0f64;
        for (slot, &id) in case.top5_ids[step].iter().enumerate() {
            let got = f64::from(logits[id as usize]);
            let diff = (got - case.f64_logits[step][slot]).abs();
            if diff > step_err {
                step_err = diff;
            }
        }
        errors.push(step_err);

        let want = case.greedy_tokens[step];
        let got = argmax(logits);
        let (b0, l0, b1, l1) = top_two(logits);
        let margin = l0 - l1;
        if margin < min_margin.0 {
            min_margin = (margin, Some((step, b0, b1, margin)));
        }
        if got != want {
            let ref_in_top2 = want == b0 || want == b1;
            let msg = format!(
                "{} step {step}: argmax {got} != ref {want}, own top2 ({b0}: {l0:.6}, {b1}: {l1:.6}), margin {margin:.6}, ref_in_top2={ref_in_top2}",
                case.label
            );
            if first_mismatch.is_none() {
                first_mismatch = Some(msg.clone());
            }
            if margin < NEAR_TIE_GAP && ref_in_top2 {
                exemptions.push(msg);
            } else {
                unexpected.push(msg);
            }
        }
        if step + 1 < steps {
            // Teacher forcing: feed the llama.cpp reference greedy token.
            session
                .decode(want, backend, &pool, &mut hook)
                .expect("qwen35 K-quant f64 decode");
        }
    }
    F64CaseOutcome {
        backend_name: "",
        backend_display: backend.name().to_string(),
        case_idx,
        steps,
        errors,
        exemptions,
        unexpected,
        first_mismatch,
        min_margin,
        elapsed: started.elapsed().as_secs_f64(),
    }
}

#[test]
fn qwen35_q4_k_m_llama_cpp_parity() {
    let root = repo_root();
    let full = !cfg!(debug_assertions) || std::env::var_os("KQUANT_PARITY_FULL").is_some();
    if !full {
        println!(
            "skipping real qwen35 Q4_K_M parity in debug build (run --release or set KQUANT_PARITY_FULL=1)"
        );
        return;
    }
    let vector = match parse_vector(&root) {
        Ok(Some(v)) => v,
        Ok(None) => return,
        Err(msg) => panic!("{msg}"),
    };
    let original_cases = match parse_original_vector(&root) {
        Ok(Some(v)) => v,
        Ok(None) => return,
        Err(msg) => panic!("{msg}"),
    };
    let Some(path) = model_path(&root, "q4_k_m") else {
        if require_models() {
            panic!("missing qwen35 q4_k_m model under models/ or tools/models/.cache/models/");
        }
        println!(
            "skipping qwen35 Q4_K_M parity: model file not found under models/ or tools/models/.cache/models/"
        );
        return;
    };
    let started = Instant::now();
    let bytes = std::fs::read(&path).expect("read qwen35 Q4_K_M model");
    let gguf = Gguf::parse(&bytes, &Limits::default()).expect("parse qwen35 Q4_K_M gguf");
    let tok = Tokenizer::from_gguf(&gguf).expect("qwen35 tokenizer");
    let model = Model::load(&gguf).expect("load qwen35 Q4_K_M model");
    let load_elapsed = started.elapsed();
    let case_filter = std::env::var("KQUANT_PARITY_CASES").ok();
    let selected: Vec<usize> = vector
        .cases
        .iter()
        .enumerate()
        .filter(|(idx, _)| {
            case_filter
                .as_deref()
                .is_none_or(|f| f.split(',').any(|s| s.trim() == idx.to_string()))
        })
        .map(|(idx, _)| idx)
        .collect();
    if selected.is_empty() {
        if require_models() {
            panic!("no qwen35 Q4_K_M parity case selected");
        }
        println!("skipping qwen35 Q4_K_M parity: no cases selected");
        return;
    }

    let mut failures: Vec<String> = Vec::new();
    for (idx, case) in original_cases.iter().enumerate() {
        if let Err(msg) =
            check_prompt_tokens(&case.label, &case.prompt, &case.prompt_tokens, &model, &tok)
        {
            failures.push(format!("original case {idx}: {msg}"));
        }
    }
    for &idx in &selected {
        let case = &vector.cases[idx];
        if let Err(msg) =
            check_prompt_tokens(&case.label, &case.prompt, &case.prompt_tokens, &model, &tok)
        {
            failures.push(format!("f64 case {idx}: {msg}"));
        }
    }

    let features = CpuFeatures {
        neon: cfg!(target_arch = "aarch64"),
        fp16: cfg!(target_arch = "aarch64"),
        dotprod: cfg!(target_arch = "aarch64"),
        i8mm: false,
        sve: false,
    };
    let mut jobs = Vec::new();
    for backend in [BackendKind::Scalar, BackendKind::Aarch64] {
        for idx in 0..original_cases.len() {
            jobs.push(JobSpec {
                backend,
                kind: JobKind::Original(idx),
            });
        }
        for &idx in &selected {
            jobs.push(JobSpec {
                backend,
                kind: JobKind::F64(idx),
            });
        }
    }
    let (results, wall) = std::thread::scope(|scope| {
        let parallel_started = Instant::now();
        let handles: Vec<_> = jobs
            .iter()
            .map(|&spec| {
                let original_cases = &original_cases;
                let vector = &vector;
                let model = &model;
                scope.spawn(move || {
                    let scalar = Scalar;
                    let aarch64 = Aarch64::new(features);
                    let backend: &dyn Backend = match spec.backend {
                        BackendKind::Scalar => &scalar,
                        BackendKind::Aarch64 => &aarch64,
                    };
                    match spec.kind {
                        JobKind::Original(case_idx) => {
                            let mut result =
                                run_original_case(&original_cases[case_idx], backend, model);
                            result.backend_name = spec.backend.name();
                            result.backend_display = backend.name().to_string();
                            result.case_idx = case_idx;
                            JobResult::Original(result)
                        }
                        JobKind::F64(case_idx) => {
                            let mut result =
                                run_f64_case(&vector.cases[case_idx], case_idx, backend, model);
                            result.backend_name = spec.backend.name();
                            result.backend_display = backend.name().to_string();
                            JobResult::F64(result)
                        }
                    }
                })
            })
            .collect();
        let results = handles
            .into_iter()
            .map(|handle| handle.join().expect("parity worker thread panicked"))
            .collect::<Vec<_>>();
        (results, parallel_started.elapsed().as_secs_f64())
    });

    let mut original_results = Vec::new();
    let mut f64_results = Vec::new();
    for result in results {
        match result {
            JobResult::Original(o) => original_results.push(o),
            JobResult::F64(f) => f64_results.push(f),
        }
    }
    original_results.sort_by_key(|r| (r.backend_name, r.case_idx));
    f64_results.sort_by_key(|r| (r.backend_name, r.case_idx));

    // Restored original greedy rule: two 64-step cases, teacher-forced, at
    // most 2 near-tie exemptions PER CASE, both backends.
    for r in &original_results {
        let mut ok = true;
        if !r.unexpected.is_empty() {
            let msg = format!(
                "original greedy rule {} case {}: teacher-forced failures: {}",
                r.backend_name,
                r.case_idx,
                r.unexpected.join("; ")
            );
            failures.push(msg);
            ok = false;
        }
        if r.exemptions.len() > MAX_EXEMPTIONS_PER_CASE {
            let msg = format!(
                "original greedy rule {} case {}: {} near-tie exemptions (> {MAX_EXEMPTIONS_PER_CASE} per case): {}",
                r.backend_name,
                r.case_idx,
                r.exemptions.len(),
                r.exemptions.join("; ")
            );
            failures.push(msg);
            ok = false;
        }
        if ok {
            eprintln!(
                "PASS original greedy rule {} (case {}, {} steps, backend {}): near-tie exemptions {}/{}, no unexpected mismatch; elapsed {:.2}s",
                r.backend_name,
                r.case_idx,
                r.steps,
                r.backend_display,
                r.exemptions.len(),
                MAX_EXEMPTIONS_PER_CASE,
                r.elapsed
            );
        } else {
            eprintln!(
                "FAIL original greedy rule {} (case {}, {} steps, backend {}): exemptions {}/{}, unexpected {}, elapsed {:.2}s",
                r.backend_name,
                r.case_idx,
                r.steps,
                r.backend_display,
                r.exemptions.len(),
                MAX_EXEMPTIONS_PER_CASE,
                r.unexpected.len(),
                r.elapsed
            );
        }
        if let Some(m) = &r.first_mismatch {
            eprintln!(
                "  original {} case {} first mismatch: {m}; min top1-top2 margin = {:.6}",
                r.backend_name, r.case_idx, r.min_margin.0
            );
        }
    }

    // f64 statistics remain the gate; greedy mismatches are reported per
    // prompt as an additional check (every mismatch must be a near tie; no
    // pooled allowance is claimed or applied).
    for r in &f64_results {
        if !r.unexpected.is_empty() {
            failures.push(format!(
                "f64 {} case {}: teacher-forced greedy failures: {}",
                r.backend_name,
                r.case_idx,
                r.unexpected.join("; ")
            ));
        }
        let max_err = r.errors.iter().copied().fold(0f64, f64::max);
        eprintln!(
            "  f64 {} case {} ({}): {} steps, max top-5 error vs F = {:.6}, near-tie greedy mismatches = {}, unexpected = {}, elapsed {:.2}s",
            r.backend_name,
            r.case_idx,
            r.backend_display,
            r.steps,
            max_err,
            r.exemptions.len(),
            r.unexpected.len(),
            r.elapsed
        );
        if let Some(m) = &r.first_mismatch {
            eprintln!(
                "  f64 {} case {} first mismatch: {m}; min top1-top2 margin = {:.6} (additional check; not the original 64-step rule)",
                r.backend_name, r.case_idx, r.min_margin.0
            );
        }
    }

    let bound = Stats {
        median: vector.b_stats.median.max(vector.u_stats.median),
        p95: vector.b_stats.p95.max(vector.u_stats.p95),
        max: vector.b_stats.max.max(vector.u_stats.max),
    };
    for backend in [BackendKind::Scalar, BackendKind::Aarch64] {
        let name = backend.name();
        let cases: Vec<&F64CaseOutcome> = f64_results
            .iter()
            .filter(|r| r.backend_name == name)
            .collect();
        let expected_steps: usize = selected
            .iter()
            .map(|&idx| vector.cases[idx].greedy_tokens.len())
            .sum();
        let errors: Vec<f64> = cases
            .iter()
            .flat_map(|r| r.errors.iter().copied())
            .collect();
        if errors.len() != expected_steps {
            failures.push(format!(
                "{name}: collected {} step errors, expected {expected_steps}",
                errors.len()
            ));
            continue;
        }
        let mismatches: Vec<usize> = selected
            .iter()
            .map(|&idx| {
                cases
                    .iter()
                    .find(|r| r.case_idx == idx)
                    .map(|r| r.exemptions.len())
                    .unwrap_or(0)
            })
            .collect();
        let our = stats(&errors);
        let pass = our.median <= bound.median && our.p95 <= bound.p95 && our.max <= bound.max;
        let msg = format!(
            "{name}: median={:.6} (bound {:.6}), p95={:.6} (bound {:.6}), max={:.6} (bound {:.6}), near-tie greedy mismatches per prompt={:?} (additional check; not the original 64-step rule)",
            our.median,
            bound.median,
            our.p95,
            bound.p95,
            our.max,
            bound.max,
            mismatches
        );
        if pass {
            eprintln!("PASS exact-math criteria {msg}");
        } else {
            failures.push(format!("FAIL exact-math criteria {msg}"));
        }
    }

    if !failures.is_empty() {
        panic!("qwen35 Q4_K_M parity failures:\n{}", failures.join("\n"));
    }
    eprintln!(
        "qwen35 Q4_K_M parity checked: {} original cases x 64 steps + {} f64 cases x 32 steps, 2 backends; model load {:.2}s; parallel wall {:.2}s; total {:.2}s",
        original_cases.len(),
        selected.len(),
        load_elapsed.as_secs_f64(),
        wall,
        started.elapsed().as_secs_f64()
    );
}
