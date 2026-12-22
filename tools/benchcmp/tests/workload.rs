//! Phase 18G workload-compatibility refusal tests: the compare tool refuses
//! runs whose model sha256, quantization, prompt token ids, context length or
//! generated token count differ (in strict and historical modes).

use benchcmp::{analyze, analyze_historical, Record};
use serde_json::Value;
use std::path::PathBuf;

fn fixture_text(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(path).expect("read fixture")
}

fn record_from(value: &Value) -> Record {
    Record::from_json_str("synthetic.json", &value.to_string()).expect("parse")
}

fn assert_refused(android: &Value, baremetal: &Value, needle: &str) {
    let records = vec![record_from(android), record_from(baremetal)];
    let strict = analyze(&records);
    let all_reasons: String = strict
        .refusals
        .iter()
        .map(|r| r.reason.clone())
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(
        strict.refusals.iter().any(|r| r.reason.contains(needle)),
        "strict mode should refuse `{needle}`, got: {all_reasons}"
    );
    let hist = analyze_historical(&records);
    let hist_reasons: String = hist
        .refusals
        .iter()
        .map(|r| r.reason.clone())
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(
        hist.refusals.iter().any(|r| r.reason.contains(needle)),
        "historical mode should still refuse `{needle}`, got: {hist_reasons}"
    );
}

#[test]
fn refuses_model_sha_quant_prompt_tokens_context_and_gen_mismatches() {
    let android: Value = serde_json::from_str(&fixture_text("synthetic_android.json")).unwrap();
    let baremetal: Value = serde_json::from_str(&fixture_text("synthetic_baremetal.json")).unwrap();
    // Sanity: the fixture pair itself is comparable.
    let records = vec![record_from(&android), record_from(&baremetal)];
    let ok = analyze(&records);
    assert!(ok.refusals.is_empty(), "{:?}", ok.refusals);

    type Mutation = Box<dyn Fn(&mut Value)>;
    let cases: Vec<(&str, Mutation)> = vec![
        (
            "model_sha256 differs",
            Box::new(|v| {
                v["model_sha256"] = Value::String("f".repeat(64));
            }),
        ),
        (
            "quantization differs",
            Box::new(|v| {
                v["quantization"] = Value::String("q8_0".into());
            }),
        ),
        (
            "prompt token IDs differ",
            Box::new(|v| {
                let tokens = v["config"]["prompt_tokens"].as_array_mut().unwrap();
                tokens[0] = Value::from(tokens[0].as_u64().unwrap() + 1);
            }),
        ),
        (
            "prompt token count differs",
            Box::new(|v| {
                let tokens = v["config"]["prompt_tokens"].as_array_mut().unwrap();
                tokens.push(Value::from(1));
            }),
        ),
        (
            "context length differs",
            Box::new(|v| {
                let c = v["config"]["context_len"].as_u64().unwrap();
                v["config"]["context_len"] = Value::from(c + 1);
            }),
        ),
        (
            "generation length differs",
            Box::new(|v| {
                let g = v["config"]["output_tokens"].as_u64().unwrap();
                v["config"]["output_tokens"] = Value::from(g + 1);
            }),
        ),
    ];
    for (needle, mutate) in cases {
        let mut changed = baremetal.clone();
        mutate(&mut changed);
        assert_refused(&android, &changed, needle);
    }
}

#[test]
fn refuses_cold_vs_warm_and_affinity_workload_mismatch() {
    let android: Value = serde_json::from_str(&fixture_text("synthetic_android.json")).unwrap();
    let mut baremetal: Value =
        serde_json::from_str(&fixture_text("synthetic_baremetal.json")).unwrap();
    // Legacy fixtures have no workload block; add compatible blocks first.
    let w = serde_json::json!({
        "name": "smollm2-135m-q4_0",
        "runner": "baremetal-llm-cpu",
        "variant": "cpu",
        "affinity": "platform-default",
        "load_mode": "warm",
        "thermal_precondition": "cool to touch",
        "battery_precondition": ">= 50%"
    });
    let mut a = android.clone();
    a["workload"] = w.clone();
    baremetal["workload"] = w.clone();
    let records = vec![record_from(&a), record_from(&baremetal)];
    let analysis = analyze(&records);
    assert!(
        analysis
            .refusals
            .iter()
            .all(|r| !r.reason.contains("cold/warm") && !r.reason.contains("affinity")),
        "{:?}",
        analysis.refusals
    );

    let mut cold = baremetal.clone();
    cold["workload"]["load_mode"] = Value::String("cold".into());
    assert_refused(&a, &cold, "cold/warm load mode differs");

    let mut affinity = baremetal.clone();
    affinity["workload"]["affinity"] = Value::String("main=7,pool=f0".into());
    assert_refused(&a, &affinity, "workload affinity differs");
}
