//! Phase 20 H3 provenance run-field compatibility tests: benchcmp parses the
//! new provenance fields and refuses records whose environment class,
//! model fingerprint, prompt digest, context length, worker count, backend or
//! weight layout are not identical.

use benchcmp::{analyze, analyze_historical, Record};
use serde_json::{json, Value};
use std::path::PathBuf;

fn fixture_value(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let text = std::fs::read_to_string(path).expect("read fixture");
    serde_json::from_str(&text).expect("parse fixture JSON")
}

fn record_from(value: &Value) -> Record {
    Record::from_json_str("synthetic.json", &value.to_string()).expect("parse")
}

fn measured(value: Value) -> Value {
    json!({ "status": "measured", "value": value })
}

fn add_run_fields(v: &mut Value, environment_class: &str) {
    let model_sha = v["model_sha256"].as_str().unwrap().to_string();
    let prompt_sha = v["prompt_sha256"].as_str().unwrap().to_string();
    let backend = v["backend"].as_str().unwrap().to_string();
    let context_len = v["config"]["context_len"].as_u64().unwrap();
    let workers = v["config"]["workers"].as_u64().unwrap();
    let prov = v["provenance"].as_object_mut().unwrap();
    prov.insert(
        "environment_class".into(),
        measured(json!(environment_class)),
    );
    prov.insert("model_fingerprint".into(), measured(json!(model_sha)));
    prov.insert("prompt_token_ids".into(), measured(json!(prompt_sha)));
    prov.insert("context_len".into(), measured(json!(context_len)));
    prov.insert("workers".into(), measured(json!(workers)));
    prov.insert("backend".into(), measured(json!(backend)));
    prov.insert("backend_fallback".into(), measured(json!(false)));
    prov.insert("weight_layout".into(), measured(json!("q4_0")));
    prov.insert("cpu_affinity".into(), measured(json!("0,1")));
    prov.insert("thermal_sensor".into(), measured(json!("synthetic-sensor")));
    prov.insert(
        "thermal_boundary".into(),
        measured(json!("synthetic boundary")),
    );
}

fn baseline() -> (Value, Value) {
    let mut android = fixture_value("synthetic_android.json");
    let mut baremetal = fixture_value("synthetic_baremetal.json");
    add_run_fields(&mut android, "android_physical_userspace");
    add_run_fields(&mut baremetal, "physical_bare_metal");
    (android, baremetal)
}

fn assert_refused(android: &Value, baremetal: &Value, needle: &str) {
    let records = vec![record_from(android), record_from(baremetal)];
    let strict = analyze(&records);
    let strict_reasons: String = strict
        .refusals
        .iter()
        .map(|r| r.reason.clone())
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(
        strict.refusals.iter().any(|r| r.reason.contains(needle)),
        "strict mode should refuse `{needle}`, got: {strict_reasons}"
    );
    let historical = analyze_historical(&records);
    let historical_reasons: String = historical
        .refusals
        .iter()
        .map(|r| r.reason.clone())
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(
        historical
            .refusals
            .iter()
            .any(|r| r.reason.contains(needle)),
        "historical mode should still refuse `{needle}`, got: {historical_reasons}"
    );
}

#[test]
fn parses_new_provenance_fields_and_accepts_matching_pair() {
    let (android, baremetal) = baseline();
    let records = vec![record_from(&android), record_from(&baremetal)];
    let analysis = analyze(&records);
    assert!(analysis.refusals.is_empty(), "{:?}", analysis.refusals);
    assert!(
        analysis
            .notes
            .iter()
            .any(|n| n.contains("different environment classes")),
        "{:?}",
        analysis.notes
    );
    let a = &records[0].provenance;
    assert_eq!(
        a.environment_class.value().map(String::as_str),
        Some("android_physical_userspace")
    );
    assert_eq!(
        a.model_fingerprint.value().map(String::as_str),
        Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
    );
    assert_eq!(a.context_len.value(), Some(&64));
    assert_eq!(a.workers.value(), Some(&1));
    assert_eq!(a.backend.value().map(String::as_str), Some("scalar"));
    assert_eq!(a.backend_fallback.value(), Some(&false));
    assert_eq!(a.weight_layout.value().map(String::as_str), Some("q4_0"));
    assert_eq!(
        records[1]
            .provenance
            .environment_class
            .value()
            .map(String::as_str),
        Some("physical_bare_metal")
    );
}

#[test]
fn refuses_mismatched_run_provenance_fields() {
    let (android, base_baremetal) = baseline();
    assert!(
        analyze(&[record_from(&android), record_from(&base_baremetal)])
            .refusals
            .is_empty(),
        "baseline pair must compare"
    );

    type Mutation = (&'static str, Box<dyn Fn(&mut Value)>);
    let cases: Vec<Mutation> = vec![
        (
            "model fingerprint differs",
            Box::new(|v| {
                v["provenance"]["model_fingerprint"] =
                    measured(json!(format!("bmllm-fp-v1:{}", "f".repeat(64))));
            }),
        ),
        (
            "prompt token ids digest differs",
            Box::new(|v| {
                v["provenance"]["prompt_token_ids"] = measured(json!("c".repeat(64)));
            }),
        ),
        (
            "provenance context length differs",
            Box::new(|v| {
                let ctx = v["provenance"]["context_len"]["value"].as_u64().unwrap();
                v["provenance"]["context_len"] = measured(json!(ctx + 1));
            }),
        ),
        (
            "provenance worker count differs",
            Box::new(|v| {
                let w = v["provenance"]["workers"]["value"].as_u64().unwrap();
                v["provenance"]["workers"] = measured(json!(w + 1));
            }),
        ),
        (
            "provenance backend differs",
            Box::new(|v| {
                v["provenance"]["backend"] = measured(json!("aarch64-neon"));
            }),
        ),
        (
            "weight layout differs",
            Box::new(|v| {
                v["provenance"]["weight_layout"] = measured(json!("q4_0x4_repacked"));
            }),
        ),
        (
            "environment class inconsistent with boot_env/evidence",
            Box::new(|v| {
                v["provenance"]["environment_class"] = measured(json!("host_development"));
            }),
        ),
    ];
    for (needle, mutate) in cases {
        let mut changed = base_baremetal.clone();
        mutate(&mut changed);
        assert_refused(&android, &changed, needle);
    }
}

#[test]
fn refuses_mixed_environment_classes_on_same_platform_side() {
    let (android, _) = baseline();
    let mut emulator = android.clone();
    emulator["evidence"] = json!("emulated");
    emulator["provenance"]["evidence_classification"] = measured(json!("emulated"));
    emulator["provenance"]["environment_class"] = measured(json!("android_emulator"));
    let records = vec![record_from(&android), record_from(&emulator)];
    let analysis = analyze(&records);
    let reasons: String = analysis
        .refusals
        .iter()
        .map(|r| r.reason.clone())
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(
        analysis
            .refusals
            .iter()
            .any(|r| r.reason.contains("environment class differs")),
        "same-side emulator/userspace pooling must be refused, got: {reasons}"
    );
    let historical = analyze_historical(&records);
    assert!(
        historical
            .refusals
            .iter()
            .any(|r| r.reason.contains("environment class differs")),
        "{:?}",
        historical.refusals
    );
}
