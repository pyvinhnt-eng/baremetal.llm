//! Regression tests for comparison integrity, provenance and metrics.

use benchcmp::{
    analyze, analyze_historical, compare, parity, platform_metrics, render_csv, render_markdown,
    render_primary_comparison_csv, ProvenanceField, Record,
};
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn load(names: &[&str]) -> Vec<Record> {
    names
        .iter()
        .map(|n| {
            let path = fixture(n);
            let text = std::fs::read_to_string(&path).expect("read fixture");
            Record::from_json_str(n, &text).expect("parse fixture")
        })
        .collect()
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load_real(rel: &str) -> Record {
    let path = repo_root().join(rel);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    Record::from_json_str(&path.display().to_string(), &text).expect("parse real record")
}

fn tmp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "benchcmp-integrity-{}-{}-{}",
        std::process::id(),
        tag,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

#[test]
fn mismatched_revisions_refused_in_strict_and_labelled_in_historical() {
    let mut records = load(&["synthetic_android.json", "synthetic_baremetal.json"]);
    records[1].git_commit = "different-revision-0000".into();
    records[1].provenance.git_revision =
        ProvenanceField::Measured("different-revision-0000".into());

    let strict = analyze(&records);
    assert!(
        strict
            .refusals
            .iter()
            .any(|r| r.reason.contains("git revision differs")),
        "{:?}",
        strict.refusals
    );
    let g = &strict.groups[0];
    assert!(g
        .refusal
        .as_deref()
        .unwrap()
        .contains("git revision differs"));
    let am = platform_metrics(&records, &g.android);
    let bm = platform_metrics(&records, &g.baremetal);
    let cmp = compare(g, &records, &am, &bm);
    assert!(cmp.status.starts_with("refused:"));
    assert!(cmp.speedup_decode.is_none());

    let hist = analyze_historical(&records);
    assert!(hist.refusals.is_empty(), "{:?}", hist.refusals);
    let hg = &hist.groups[0];
    assert!(hg.refusal.is_none());
    let ham = platform_metrics(&records, &hg.android);
    let hbm = platform_metrics(&records, &hg.baremetal);
    let hcmp = compare(hg, &records, &ham, &hbm);
    assert!(hcmp.status.contains("HISTORICAL"), "{}", hcmp.status);
    assert!(hcmp.speedup_decode.is_some());
    let md = render_markdown(&records, &hist, "historical test");
    assert!(md.contains("HISTORICAL MODE"));
    assert!(md.contains("HISTORICAL cross-revision optimization comparison"));
    let csv = render_csv(&records, &hist);
    assert!(csv.contains("HISTORICAL (cross-revision optimization comparison)"));

    // CLI strict prints why; --historical prints the label and writes report.
    let dir = tmp_dir("historical");
    std::fs::create_dir_all(&dir).unwrap();
    let android_copy = dir.join("a.json");
    let metal_copy = dir.join("b.json");
    std::fs::copy(fixture("synthetic_android.json"), &android_copy).unwrap();
    let metal_text = std::fs::read_to_string(fixture("synthetic_baremetal.json")).unwrap();
    let metal_text = metal_text.replace(
        "\"git_commit\": \"synthetic-fixture\"",
        "\"git_commit\": \"different-revision-0000\"",
    );
    let metal_text = metal_text.replace(
        "\"git_revision\": {\n        \"status\": \"measured\",\n        \"value\": \"synthetic-fixture\"\n      }",
        "\"git_revision\": {\n        \"status\": \"measured\",\n        \"value\": \"different-revision-0000\"\n      }",
    );
    // Fallback when pretty-printing layout differs: replace the measured value string.
    let metal_text = if metal_text.contains("different-revision-0000\"\n        }") {
        metal_text
    } else {
        metal_text.replace(
            "\"value\": \"synthetic-fixture\"",
            "\"value\": \"different-revision-0000\"",
        )
    };
    std::fs::write(&metal_copy, metal_text).unwrap();
    let strict_cli = Command::new(env!("CARGO_BIN_EXE_benchcmp"))
        .args([
            "--out",
            dir.join("strict-out").to_str().unwrap(),
            android_copy.to_str().unwrap(),
            metal_copy.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(strict_cli.status.success());
    let stdout = String::from_utf8_lossy(&strict_cli.stdout);
    assert!(stdout.contains("git revision differs"), "{stdout}");
    let hist_cli = Command::new(env!("CARGO_BIN_EXE_benchcmp"))
        .args([
            "--historical",
            "--out",
            dir.join("hist-out").to_str().unwrap(),
            android_copy.to_str().unwrap(),
            metal_copy.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(hist_cli.status.success());
    let hist_stdout = String::from_utf8_lossy(&hist_cli.stdout);
    assert!(hist_stdout.contains("HISTORICAL MODE"), "{hist_stdout}");
    let report = std::fs::read_to_string(dir.join("hist-out/report.md")).unwrap();
    assert!(report.contains("HISTORICAL MODE"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mismatched_devices_refused() {
    let mut records = load(&["synthetic_android.json", "synthetic_baremetal.json"]);
    records[1].device = "DIFFERENT PHONE (synthetic)".into();
    let analysis = analyze(&records);
    assert!(
        analysis
            .refusals
            .iter()
            .any(|r| r.reason.contains("device differs")),
        "{:?}",
        analysis.refusals
    );
    let g = &analysis.groups[0];
    assert!(g.refusal.as_deref().unwrap().contains("device differs"));
    let am = platform_metrics(&records, &g.android);
    let bm = platform_metrics(&records, &g.baremetal);
    let cmp = compare(g, &records, &am, &bm);
    assert!(cmp.status.starts_with("refused:"));
    assert!(cmp.speedup_decode.is_none());
    assert!(analyze_historical(&records).groups[0].refusal.is_some());
}

#[test]
fn strict_checks_tagged_identity_and_does_not_require_matching_platform_artifacts() {
    let baseline = load(&["synthetic_android.json", "synthetic_baremetal.json"]);
    let mut records = baseline.clone();
    records[1].provenance.binary_sha256 = ProvenanceField::Measured("c".repeat(64));
    assert!(analyze(&records).groups[0].refusal.is_none());

    records[1].provenance.model_sha256 = ProvenanceField::Measured("c".repeat(64));
    assert!(analyze(&records).groups[0]
        .refusal
        .as_deref()
        .unwrap()
        .contains("model_sha256 unavailable or inconsistent"));

    let mut records = baseline.clone();
    records[1].provenance.git_revision = ProvenanceField::Unavailable("unknown revision".into());
    assert!(analyze(&records).groups[0]
        .refusal
        .as_deref()
        .unwrap()
        .contains("git revision unavailable"));

    let mut records = baseline.clone();
    records[1].provenance.campaign_id = ProvenanceField::Measured("other test session".into());
    records[1].config.prompt_tokens[0] += 1;
    let analysis = analyze(&records);
    let reason = analysis.groups[0].refusal.as_deref().unwrap();
    assert!(reason.contains("campaign differs") && reason.contains("prompt token IDs differ"));

    let mut records = baseline;
    let mut other = records[0].clone();
    other.provenance.binary_sha256 = ProvenanceField::Measured("c".repeat(64));
    records.push(other);
    assert!(analyze(&records).groups[0]
        .refusal
        .as_deref()
        .unwrap()
        .contains("artifact hash differs"));
}

#[test]
fn different_model_hash_refused() {
    let mut records = load(&["synthetic_android.json", "synthetic_baremetal.json"]);
    let mut other = records[1].clone();
    other.source = "synthetic_baremetal_other_model.json".into();
    let new_hash = "f".repeat(64);
    other.model_sha256 = new_hash.clone();
    other.provenance.model_sha256 = ProvenanceField::Measured(new_hash);
    records.push(other);
    let analysis = analyze(&records);
    assert!(
        analysis
            .refusals
            .iter()
            .any(|r| r.reason.contains("model_sha256 differs")),
        "{:?}",
        analysis.refusals
    );
}

#[test]
fn token_divergence_is_prominent_and_blocks_speedup() {
    let records = load(&[
        "synthetic_divergent_android.json",
        "synthetic_divergent_baremetal.json",
    ]);
    let analysis = analyze(&records);
    let g = &analysis.groups[0];
    assert!(g.refusal.is_none());
    let am = platform_metrics(&records, &g.android);
    let bm = platform_metrics(&records, &g.baremetal);
    let cmp = compare(g, &records, &am, &bm);
    assert!(
        cmp.status
            .starts_with("refused: generated-token divergence"),
        "{}",
        cmp.status
    );
    assert!(cmp.speedup_decode.is_none());
    assert!(cmp.speedup_prefill.is_none());
    assert_eq!(cmp.parity.status, "diverge");
    assert_ne!(
        cmp.parity.android_token_sha256,
        cmp.parity.baremetal_token_sha256
    );
    let md = render_markdown(&records, &analysis, "divergence");
    let warn = md.find("GENERATED-TOKEN DIVERGENCE").expect("top warning");
    let primary = md.find("## Primary comparison").unwrap();
    assert!(warn < primary, "warning must be at the top of the report");
    assert!(md.contains("NOT EQUIVALENT INFERENCE"));
    assert!(
        !md.lines()
            .any(|l| l.contains("decode speedup (bare metal / android)") && l.contains('x')),
        "no numeric speedup may be printed"
    );
    let pcsv = render_primary_comparison_csv(&records, &analysis);
    assert!(pcsv.contains("refused: generated-token divergence"));
    assert!(pcsv.contains("diverge"));

    // Divergence in a later measured run (same first run) is also refused
    // because all generated-token hashes differ.
    let mut later = load(&["synthetic_android.json", "synthetic_baremetal.json"]);
    assert!(later[0].runs.len() >= 2 && later[1].runs.len() >= 2);
    let mut changed = later[1].runs[0].generated.clone();
    changed[0] = changed[0].wrapping_add(1);
    later[1].runs[1].generated = changed;
    let analysis = analyze(&later);
    let g = &analysis.groups[0];
    let am = platform_metrics(&later, &g.android);
    let bm = platform_metrics(&later, &g.baremetal);
    assert_eq!(parity(&later, &g.android, &g.baremetal).status, "match");
    let cmp = compare(g, &later, &am, &bm);
    assert!(cmp
        .status
        .starts_with("refused: generated-token divergence"));
    assert_eq!(cmp.parity.status, "diverge");

    // Identical sets of hashes are insufficient when repetitions differ.
    later[0].runs[1].generated = later[1].runs[1].generated.clone();
    later[1].device = "another synthetic device".into();
    let analysis = analyze(&later);
    let g = &analysis.groups[0];
    let cmp = compare(g, &later, &am, &bm);
    assert!(cmp.status.contains("generated-token divergence"));
    assert!(cmp.status.contains("device differs"));
    assert!(cmp.speedup_decode.is_none());
    assert!(
        render_markdown(&later, &analysis, "mixed refusal").contains("GENERATED-TOKEN DIVERGENCE")
    );

    // CLI prints divergence prominently.
    let dir = tmp_dir("diverge");
    let out = Command::new(env!("CARGO_BIN_EXE_benchcmp"))
        .args([
            "--out",
            dir.to_str().unwrap(),
            fixture("synthetic_divergent_android.json")
                .to_str()
                .unwrap(),
            fixture("synthetic_divergent_baremetal.json")
                .to_str()
                .unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("TOKEN DIVERGENCE"), "{stdout}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cancelled_or_incomplete_runs_do_not_produce_ratios() {
    let mut records = load(&["synthetic_android.json", "synthetic_baremetal.json"]);
    records[0].runs[0].cancelled = true;
    let analysis = analyze(&records);
    let g = &analysis.groups[0];
    let android = platform_metrics(&records, &g.android);
    let baremetal = platform_metrics(&records, &g.baremetal);
    let cmp = compare(g, &records, &android, &baremetal);
    assert_eq!(cmp.status, "refused: incomplete measured runs");
    assert!(cmp.speedup_decode.is_none());
    assert!(cmp.latency_reduction_ttft.is_none());
}

#[test]
fn old_schema_v1_records_load_with_unavailable_fields_and_refuse_strict() {
    let android =
        load_real("benchmarks/results/android/2026-12-16-fair/android-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json");
    let baremetal = load_real(
        "benchmarks/results/alioth-baremetal/2026-12-16-fair/baremetal-smollm2-135m-q4_0-p32-g128-w1-c8192-aarch64.json",
    );
    assert_eq!(android.schema_version, 1);
    assert_eq!(
        android.provenance.campaign_id.reason(),
        Some("not recorded in schema-v1 record")
    );
    assert_eq!(
        baremetal.provenance.source_tree_dirty.reason(),
        Some("not recorded in schema-v1 record")
    );
    let records = vec![android, baremetal];
    let strict = analyze(&records);
    assert!(
        strict
            .refusals
            .iter()
            .any(|r| r.reason.contains("campaign ID unavailable")),
        "{:?}",
        strict.refusals
    );
    let hist = analyze_historical(&records);
    assert!(hist.refusals.is_empty(), "{:?}", hist.refusals);
    let g = &hist.groups[0];
    let am = platform_metrics(&records, &g.android);
    let bm = platform_metrics(&records, &g.baremetal);
    let cmp = compare(g, &records, &am, &bm);
    assert!(cmp.status.contains("HISTORICAL"));
}

#[test]
fn metrics_include_variability_tail_and_sustained_throughput() {
    let mut records = load(&["synthetic_android.json"]);
    // Two identical measured runs: prefill 4 ms for 4 prompt tokens, decode
    // latencies [1, 2, 3, 4] ms, generated 5 tokens, TTFT 5 ms.
    for run in &mut records[0].runs {
        run.prefill_ns = 4_000_000;
        run.ttft_ns = 5_000_000;
        run.token_latencies_ns = vec![1_000_000, 2_000_000, 3_000_000, 4_000_000];
        run.generated = vec![1, 2, 3, 4, 5];
    }
    let m = platform_metrics(&records, &[0]);
    assert!((m.decode_ms.unwrap() - 2.5).abs() < 1e-9);
    assert!((m.decode_ms_p90.unwrap() - 4.0).abs() < 1e-9);
    assert!((m.decode_ms_p99.unwrap() - 4.0).abs() < 1e-9);
    assert!((m.decode_ms_iqr.unwrap() - 2.0).abs() < 1e-9);
    let sd = m.decode_ms_stdev.unwrap();
    assert!((sd - 1.118033988749895).abs() < 1e-9, "{sd}");
    assert!((m.decode_ms_cv.unwrap() - sd / 2.5).abs() < 1e-9);
    assert!((m.ttft_ms.unwrap() - 5.0).abs() < 1e-9);
    assert!((m.ttft_ms_p90.unwrap() - 5.0).abs() < 1e-9);
    assert!((m.ttft_ms_p99.unwrap() - 5.0).abs() < 1e-9);
    // 4 decode steps over 10 ms per run -> 400 tok/s sustained decode.
    assert!((m.sustained_decode_tok_s.unwrap() - 400.0).abs() < 1e-9);
    // 5 generated tokens over (5 ms TTFT + 10 ms decode) -> 333.333 tok/s.
    assert!(
        (m.sustained_end_to_end_tok_s.unwrap() - (5.0 / 0.015)).abs() < 1e-6,
        "{:?}",
        m.sustained_end_to_end_tok_s
    );

    // Absent metrics are None and render as explicit not-measured wording.
    let mut empty = load(&["synthetic_android.json"]);
    empty[0].runs.clear();
    let em = platform_metrics(&empty, &[0]);
    assert!(em.decode_ms_cv.is_none());
    assert!(em.sustained_decode_tok_s.is_none());
    let csv = render_csv(&empty, &analyze(&empty));
    assert!(csv.contains("n/a (not measured)"));
}

#[test]
fn end_to_end_throughput_handles_one_token_and_missing_ttft() {
    let mut records = load(&["synthetic_android.json"]);
    let runs = &mut records[0].runs;
    runs[0].generated = vec![1];
    runs[0].token_latencies_ns.clear();
    runs[0].ttft_ns = 10_000_000;
    runs[1].ttft_ns = 0;
    let m = platform_metrics(&records, &[0]);
    assert_eq!(m.ttft_ms, Some(10.0));
    assert_eq!(m.sustained_end_to_end_tok_s, Some(100.0));
    assert_eq!(m.sustained_decode_tok_s, Some(500.0));
}

#[test]
fn strict_refuses_model_setting_and_build_provenance_differences() {
    let baseline = load(&["synthetic_android.json", "synthetic_baremetal.json"]);
    assert!(analyze(&baseline).groups[0].refusal.is_none());

    let refusal = |records: Vec<Record>| {
        analyze(&records).groups[0]
            .refusal
            .clone()
            .unwrap_or_default()
    };

    let mut records = baseline.clone();
    records[1].config.sampler.temperature = 0.7;
    let reason = refusal(records.clone());
    assert!(reason.contains("sampler differs"), "{reason}");
    assert!(analyze_historical(&records).groups[0]
        .refusal
        .as_deref()
        .unwrap()
        .contains("sampler differs"));

    let mut records = baseline.clone();
    records[1].config.stop_at_eos = true;
    let reason = refusal(records.clone());
    assert!(reason.contains("stop_at_eos differs"), "{reason}");

    let mut records = baseline.clone();
    records[1].config.context_len += 1;
    let analysis = analyze(&records);
    assert_eq!(analysis.groups.len(), 2);
    assert!(
        analysis
            .refusals
            .iter()
            .any(|r| r.reason.contains("context length differs")),
        "{:?}",
        analysis.refusals
    );

    let mut records = baseline.clone();
    records[1].config.output_tokens += 1;
    let analysis = analyze(&records);
    assert_eq!(analysis.groups.len(), 2);
    assert!(
        analysis
            .refusals
            .iter()
            .any(|r| r.reason.contains("generation length differs")),
        "{:?}",
        analysis.refusals
    );

    let mut records = baseline.clone();
    records[1].provenance.build_features = ProvenanceField::Unavailable("missing".into());
    let reason = refusal(records);
    assert!(reason.contains("build features unavailable"), "{reason}");

    let mut records = baseline.clone();
    records[1].provenance.build_target = ProvenanceField::Unavailable("missing".into());
    let reason = refusal(records);
    assert!(reason.contains("build target unavailable"), "{reason}");

    let mut records = baseline;
    records[1].provenance.binary_sha256 = ProvenanceField::Unavailable("missing".into());
    let reason = refusal(records);
    assert!(
        reason.contains("binary or boot-image hash unavailable"),
        "{reason}"
    );
}

#[test]
fn historical_mode_relaxes_revision_checks_but_not_identity() {
    let mut records = load(&["synthetic_android.json", "synthetic_baremetal.json"]);
    records[1].git_commit = "older-revision-0000".into();
    records[1].provenance.git_revision = ProvenanceField::Measured("older-revision-0000".into());
    records[1].provenance.source_tree_hash = ProvenanceField::Measured("older-tree".into());
    records[1].provenance.source_tree_dirty = ProvenanceField::Measured(true);
    records[1].provenance.rustc_version = ProvenanceField::Measured("rustc older".into());

    let strict = analyze(&records);
    let reason = strict.groups[0].refusal.as_deref().unwrap();
    assert!(reason.contains("git revision differs"), "{reason}");
    assert!(reason.contains("source tree hash differs"), "{reason}");
    assert!(reason.contains("source tree is dirty"), "{reason}");
    assert!(reason.contains("rustc version differs"), "{reason}");

    let historical = analyze_historical(&records);
    assert!(
        historical.groups[0].refusal.is_none(),
        "{:?}",
        historical.refusals
    );
    let g = &historical.groups[0];
    let cmp = compare(
        g,
        &records,
        &platform_metrics(&records, &g.android),
        &platform_metrics(&records, &g.baremetal),
    );
    assert!(cmp.status.contains("HISTORICAL"), "{}", cmp.status);
    assert!(cmp.speedup_decode.is_some());
    let md = render_markdown(&records, &historical, "historical labels");
    assert!(md.contains("TTFT latency reduction `(android - bare metal) / android` [HISTORICAL cross-revision optimization comparison, not equivalent-build]"));
    assert!(md.contains("decode latency reduction `(android - bare metal) / android` [HISTORICAL cross-revision optimization comparison, not equivalent-build]"));

    // Model hash and device identity remain enforced in historical mode.
    let mut different_model = records.clone();
    let new_hash = "f".repeat(64);
    different_model[1].model_sha256 = new_hash.clone();
    different_model[1].provenance.model_sha256 = ProvenanceField::Measured(new_hash);
    assert!(
        analyze_historical(&different_model)
            .refusals
            .iter()
            .any(|r| r.reason.contains("model_sha256 differs")),
        "{:?}",
        analyze_historical(&different_model).refusals
    );
    let mut different_device = records;
    different_device[1].device = "different synthetic phone".into();
    assert!(analyze_historical(&different_device).groups[0]
        .refusal
        .as_deref()
        .unwrap()
        .contains("device differs"));
}
