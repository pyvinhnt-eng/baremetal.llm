//! Schema-v1/v2 JSON record parser (benchcmp side; std + serde_json).

use crate::provenance::Provenance;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Sampler {
    pub temperature: f64,
    pub top_k: u64,
    pub top_p: f64,
    pub seed: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub prompt_tokens: Vec<u32>,
    pub output_tokens: u64,
    pub context_len: u64,
    pub workers: u64,
    pub warmup_runs: u64,
    pub measured_runs: u64,
    pub sampler: Sampler,
    pub stop_at_eos: bool,
    pub ui_enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub prefill_ns: u64,
    pub ttft_ns: u64,
    pub token_latencies_ns: Vec<u64>,
    pub generated: Vec<u32>,
    pub temperature_start_mc: Option<i64>,
    pub temperature_end_mc: Option<i64>,
    pub cpu_khz_start: Option<u64>,
    pub cpu_khz_end: Option<u64>,
    pub cancelled: bool,
}

/// Additive Phase 18 workload descriptor (optional; absent in older records).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Workload {
    pub name: Option<String>,
    pub runner: Option<String>,
    pub variant: Option<String>,
    pub affinity: Option<String>,
    pub load_mode: Option<String>,
    pub thermal_precondition: Option<String>,
    pub battery_precondition: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub source: String,
    pub schema_version: u64,
    pub device: String,
    pub hardware_variant: Option<String>,
    pub boot_env: String,
    pub firmware: Option<String>,
    pub git_commit: String,
    pub build_id: String,
    pub compiler: String,
    pub target_features: String,
    pub cpu_features: CpuFeatures,
    pub backend: String,
    pub model_sha256: String,
    pub model_arch: String,
    pub quantization: String,
    pub prompt_sha256: String,
    pub config: Config,
    pub model_load_ns: Option<u64>,
    pub engine_init_ns: Option<u64>,
    pub weight_bytes: u64,
    pub kv_cache_bytes: u64,
    pub scratch_bytes: u64,
    pub peak_engine_alloc_bytes: Option<u64>,
    pub system_available_bytes: Option<u64>,
    pub runs: Vec<Run>,
    pub energy_method: String,
    pub energy_boundary: Option<String>,
    pub energy_joules: Option<f64>,
    pub evidence: String,
    pub failure: Option<String>,
    pub provenance: Provenance,
    pub workload: Option<Workload>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CpuFeatures {
    pub neon: bool,
    pub fp16: bool,
    pub dotprod: bool,
    pub i8mm: bool,
    pub sve: bool,
}

impl Record {
    pub fn from_json_str(source: &str, text: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("invalid JSON: {e}"))?;
        parse_record(source, &v)
    }
    pub fn is_failed(&self) -> bool {
        self.failure.is_some()
    }
}

fn obj<'a>(v: &'a Value, key: &str) -> Result<&'a Value, String> {
    v.get(key).ok_or_else(|| format!("missing field `{key}`"))
}
fn req_str(v: &Value, key: &str) -> Result<String, String> {
    obj(v, key)?
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("field `{key}` must be a string"))
}
fn opt_str(v: &Value, key: &str) -> Result<Option<String>, String> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("field `{key}` must be a string or null")),
    }
}
fn req_u64(v: &Value, key: &str) -> Result<u64, String> {
    obj(v, key)?
        .as_u64()
        .ok_or_else(|| format!("field `{key}` must be a non-negative integer"))
}
fn opt_u64(v: &Value, key: &str) -> Result<Option<u64>, String> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(x) => x
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("field `{key}` must be an integer or null")),
    }
}
fn opt_i64(v: &Value, key: &str) -> Result<Option<i64>, String> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(x) => x
            .as_i64()
            .map(Some)
            .ok_or_else(|| format!("field `{key}` must be an integer or null")),
    }
}
fn opt_f64(v: &Value, key: &str) -> Result<Option<f64>, String> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(x) => x
            .as_f64()
            .map(Some)
            .ok_or_else(|| format!("field `{key}` must be a number or null")),
    }
}
fn req_bool(v: &Value, key: &str) -> Result<bool, String> {
    obj(v, key)?
        .as_bool()
        .ok_or_else(|| format!("field `{key}` must be a boolean"))
}
fn req_f64(v: &Value, key: &str) -> Result<f64, String> {
    obj(v, key)?
        .as_f64()
        .ok_or_else(|| format!("field `{key}` must be a number"))
}
fn u64_vec(v: &Value, key: &str) -> Result<Vec<u64>, String> {
    let arr = obj(v, key)?
        .as_array()
        .ok_or_else(|| format!("field `{key}` must be an array"))?;
    arr.iter()
        .map(|x| {
            x.as_u64()
                .ok_or_else(|| format!("field `{key}` must contain integers"))
        })
        .collect()
}
fn u32_vec(v: &Value, key: &str) -> Result<Vec<u32>, String> {
    u64_vec(v, key)?
        .into_iter()
        .try_fold(Vec::new(), |mut acc, n| {
            let x =
                u32::try_from(n).map_err(|_| format!("field `{key}` token out of u32 range"))?;
            acc.push(x);
            Ok(acc)
        })
}

fn parse_record(source: &str, v: &Value) -> Result<Record, String> {
    if !v.is_object() {
        return Err("top-level value must be an object".to_string());
    }
    let schema_version = req_u64(v, "schema_version")?;
    if schema_version != 1 && schema_version != 2 {
        return Err(format!(
            "unsupported schema_version {schema_version} (this tool implements v1 and v2)"
        ));
    }
    let cpu = obj(v, "cpu_features")?;
    let cpu_features = CpuFeatures {
        neon: req_bool(cpu, "neon")?,
        fp16: req_bool(cpu, "fp16")?,
        dotprod: req_bool(cpu, "dotprod")?,
        i8mm: req_bool(cpu, "i8mm")?,
        sve: req_bool(cpu, "sve")?,
    };
    let cfg_v = obj(v, "config")?;
    let sampler_v = obj(cfg_v, "sampler")?;
    let config = Config {
        prompt_tokens: u32_vec(cfg_v, "prompt_tokens")?,
        output_tokens: req_u64(cfg_v, "output_tokens")?,
        context_len: req_u64(cfg_v, "context_len")?,
        workers: req_u64(cfg_v, "workers")?,
        warmup_runs: req_u64(cfg_v, "warmup_runs")?,
        measured_runs: req_u64(cfg_v, "measured_runs")?,
        sampler: Sampler {
            temperature: req_f64(sampler_v, "temperature")?,
            top_k: req_u64(sampler_v, "top_k")?,
            top_p: req_f64(sampler_v, "top_p")?,
            seed: req_u64(sampler_v, "seed")?,
        },
        stop_at_eos: req_bool(cfg_v, "stop_at_eos")?,
        ui_enabled: req_bool(cfg_v, "ui_enabled")?,
    };
    let runs_arr = obj(v, "runs")?
        .as_array()
        .ok_or_else(|| "field `runs` must be an array".to_string())?;
    let mut runs = Vec::with_capacity(runs_arr.len());
    for (i, r) in runs_arr.iter().enumerate() {
        runs.push(parse_run(r).map_err(|e| format!("runs[{i}]: {e}"))?);
    }
    Ok(Record {
        source: source.to_string(),
        schema_version,
        device: req_str(v, "device")?,
        hardware_variant: opt_str(v, "hardware_variant")?,
        boot_env: req_str(v, "boot_env")?,
        firmware: opt_str(v, "firmware")?,
        git_commit: req_str(v, "git_commit")?,
        build_id: req_str(v, "build_id")?,
        compiler: req_str(v, "compiler")?,
        target_features: req_str(v, "target_features")?,
        cpu_features,
        backend: req_str(v, "backend")?,
        model_sha256: req_str(v, "model_sha256")?,
        model_arch: req_str(v, "model_arch")?,
        quantization: req_str(v, "quantization")?,
        prompt_sha256: req_str(v, "prompt_sha256")?,
        config,
        model_load_ns: opt_u64(v, "model_load_ns")?,
        engine_init_ns: opt_u64(v, "engine_init_ns")?,
        weight_bytes: req_u64(v, "weight_bytes")?,
        kv_cache_bytes: req_u64(v, "kv_cache_bytes")?,
        scratch_bytes: req_u64(v, "scratch_bytes")?,
        peak_engine_alloc_bytes: opt_u64(v, "peak_engine_alloc_bytes")?,
        system_available_bytes: opt_u64(v, "system_available_bytes")?,
        runs,
        energy_method: req_str(v, "energy_method")?,
        energy_boundary: opt_str(v, "energy_boundary")?,
        energy_joules: opt_f64(v, "energy_joules")?,
        evidence: req_str(v, "evidence")?,
        failure: opt_str(v, "failure")?,
        provenance: Provenance::parse(v.get("provenance"), schema_version)?,
        workload: parse_workload(v.get("workload"))?,
    })
}

fn parse_run(v: &Value) -> Result<Run, String> {
    if !v.is_object() {
        return Err("run must be an object".to_string());
    }
    Ok(Run {
        prefill_ns: req_u64(v, "prefill_ns")?,
        ttft_ns: req_u64(v, "ttft_ns")?,
        token_latencies_ns: u64_vec(v, "token_latencies_ns")?,
        generated: u32_vec(v, "generated")?,
        temperature_start_mc: opt_i64(v, "temperature_start_mc")?,
        temperature_end_mc: opt_i64(v, "temperature_end_mc")?,
        cpu_khz_start: opt_u64(v, "cpu_khz_start")?,
        cpu_khz_end: opt_u64(v, "cpu_khz_end")?,
        cancelled: req_bool(v, "cancelled")?,
    })
}

fn parse_workload(v: Option<&Value>) -> Result<Option<Workload>, String> {
    let Some(v) = v else {
        return Ok(None);
    };
    if v.is_null() {
        return Ok(None);
    }
    if !v.is_object() {
        return Err("field `workload` must be an object or null".to_string());
    }
    Ok(Some(Workload {
        name: opt_str(v, "name")?,
        runner: opt_str(v, "runner")?,
        variant: opt_str(v, "variant")?,
        affinity: opt_str(v, "affinity")?,
        load_mode: opt_str(v, "load_mode")?,
        thermal_precondition: opt_str(v, "thermal_precondition")?,
        battery_precondition: opt_str(v, "battery_precondition")?,
    }))
}
