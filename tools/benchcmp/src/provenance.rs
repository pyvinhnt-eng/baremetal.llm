//! Schema-v2 provenance parser (benchcmp side).
//!
//! Missing facts (including every field of a schema-v1 record) become
//! `Unavailable(reason)`; nothing is defaulted to a fabricated value.

use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProvenanceField<T> {
    Measured(T),
    Unavailable(String),
}

impl<T> ProvenanceField<T> {
    pub fn is_measured(&self) -> bool {
        matches!(self, Self::Measured(_))
    }
    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Measured(v) => Some(v),
            Self::Unavailable(_) => None,
        }
    }
    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Measured(_) => None,
            Self::Unavailable(r) => Some(r),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreProvenance {
    pub cpu: u16,
    pub mpidr: Option<u64>,
    pub cluster: Option<u16>,
    pub part: Option<String>,
    pub max_khz: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerAffinity {
    pub main_core: Option<u32>,
    pub pool_mask: Option<u64>,
    pub workers: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrequencyObservations {
    pub start_khz: Vec<Option<u32>>,
    pub end_khz: Vec<Option<u32>>,
    pub min_khz: Option<u32>,
    pub max_khz: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThermalObservations {
    pub start_mc: Vec<Option<i32>>,
    pub end_mc: Vec<Option<i32>>,
    pub min_mc: Option<i32>,
    pub max_mc: Option<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Provenance {
    pub git_revision: ProvenanceField<String>,
    pub source_tree_hash: ProvenanceField<String>,
    pub source_tree_dirty: ProvenanceField<bool>,
    pub build_profile: ProvenanceField<String>,
    pub build_features: ProvenanceField<Vec<String>>,
    pub build_target: ProvenanceField<String>,
    pub rustc_version: ProvenanceField<String>,
    pub model_sha256: ProvenanceField<String>,
    pub prompt_sha256: ProvenanceField<String>,
    pub binary_sha256: ProvenanceField<String>,
    pub boot_image_sha256: ProvenanceField<String>,
    pub campaign_id: ProvenanceField<String>,
    pub cpu_topology: ProvenanceField<Vec<CoreProvenance>>,
    pub worker_affinity: ProvenanceField<WorkerAffinity>,
    pub frequency_observations: ProvenanceField<FrequencyObservations>,
    pub thermal_observations: ProvenanceField<ThermalObservations>,
    pub evidence_classification: ProvenanceField<String>,
    pub environment_class: ProvenanceField<String>,
    pub model_fingerprint: ProvenanceField<String>,
    pub prompt_token_ids: ProvenanceField<String>,
    pub context_len: ProvenanceField<u64>,
    pub workers: ProvenanceField<u64>,
    pub backend: ProvenanceField<String>,
    pub backend_fallback: ProvenanceField<bool>,
    pub weight_layout: ProvenanceField<String>,
    pub cpu_affinity: ProvenanceField<String>,
    pub thermal_sensor: ProvenanceField<String>,
    pub thermal_boundary: ProvenanceField<String>,
}

fn unavailable_all<T>(reason: &str) -> ProvenanceField<T> {
    ProvenanceField::Unavailable(reason.to_string())
}

impl Provenance {
    pub fn all_unavailable(reason: &str) -> Self {
        Self {
            git_revision: unavailable_all(reason),
            source_tree_hash: unavailable_all(reason),
            source_tree_dirty: unavailable_all(reason),
            build_profile: unavailable_all(reason),
            build_features: unavailable_all(reason),
            build_target: unavailable_all(reason),
            rustc_version: unavailable_all(reason),
            model_sha256: unavailable_all(reason),
            prompt_sha256: unavailable_all(reason),
            binary_sha256: unavailable_all(reason),
            boot_image_sha256: unavailable_all(reason),
            campaign_id: unavailable_all(reason),
            cpu_topology: unavailable_all(reason),
            worker_affinity: unavailable_all(reason),
            frequency_observations: unavailable_all(reason),
            thermal_observations: unavailable_all(reason),
            evidence_classification: unavailable_all(reason),
            environment_class: unavailable_all(reason),
            model_fingerprint: unavailable_all(reason),
            prompt_token_ids: unavailable_all(reason),
            context_len: unavailable_all(reason),
            workers: unavailable_all(reason),
            backend: unavailable_all(reason),
            backend_fallback: unavailable_all(reason),
            weight_layout: unavailable_all(reason),
            cpu_affinity: unavailable_all(reason),
            thermal_sensor: unavailable_all(reason),
            thermal_boundary: unavailable_all(reason),
        }
    }

    /// Parses the top-level `provenance` block. A missing block (schema v1 or
    /// any record without it) yields all-unavailable fields.
    pub fn parse(provenance: Option<&Value>, schema_version: u64) -> Result<Self, String> {
        let Some(v) = provenance else {
            return Ok(Self::all_unavailable(if schema_version < 2 {
                "not recorded in schema-v1 record"
            } else {
                "provenance block missing from record"
            }));
        };
        if v.is_null() {
            return Ok(Self::all_unavailable("provenance block is null"));
        }
        if !v.is_object() {
            return Err("field `provenance` must be an object".to_string());
        }
        Ok(Self {
            git_revision: field_str(v, "git_revision")?,
            source_tree_hash: field_str(v, "source_tree_hash")?,
            source_tree_dirty: field_bool(v, "source_tree_dirty")?,
            build_profile: field_str(v, "build_profile")?,
            build_features: field_str_list(v, "build_features")?,
            build_target: field_str(v, "build_target")?,
            rustc_version: field_str(v, "rustc_version")?,
            model_sha256: field_str(v, "model_sha256")?,
            prompt_sha256: field_str(v, "prompt_sha256")?,
            binary_sha256: field_str(v, "binary_sha256")?,
            boot_image_sha256: field_str(v, "boot_image_sha256")?,
            campaign_id: field_str(v, "campaign_id")?,
            cpu_topology: field_cores(v, "cpu_topology")?,
            worker_affinity: field_affinity(v, "worker_affinity")?,
            frequency_observations: field_freq(v, "frequency_observations")?,
            thermal_observations: field_thermal(v, "thermal_observations")?,
            evidence_classification: field_str(v, "evidence_classification")?,
            environment_class: field_str(v, "environment_class")?,
            model_fingerprint: field_str(v, "model_fingerprint")?,
            prompt_token_ids: field_str(v, "prompt_token_ids")?,
            context_len: field_u64(v, "context_len")?,
            workers: field_u64(v, "workers")?,
            backend: field_str(v, "backend")?,
            backend_fallback: field_bool(v, "backend_fallback")?,
            weight_layout: field_str(v, "weight_layout")?,
            cpu_affinity: field_str(v, "cpu_affinity")?,
            thermal_sensor: field_str(v, "thermal_sensor")?,
            thermal_boundary: field_str(v, "thermal_boundary")?,
        })
    }
}

fn missing<T>(key: &str) -> ProvenanceField<T> {
    ProvenanceField::Unavailable(format!("field `{key}` missing from record"))
}

fn split_measured<'a>(v: &'a Value, key: &str) -> Result<(bool, &'a Value), String> {
    let status = v
        .get("status")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("provenance `{key}`: missing string `status`"))?;
    match status {
        "measured" => {
            let value = v
                .get("value")
                .ok_or_else(|| format!("provenance `{key}`: measured field has no `value`"))?;
            Ok((true, value))
        }
        "unavailable" => {
            let reason = v
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("unspecified reason");
            let _ = reason;
            Ok((false, v.get("reason").unwrap_or(&Value::Null)))
        }
        other => Err(format!(
            "provenance `{key}`: unsupported status `{other}` (expected measured|unavailable)"
        )),
    }
}

fn unavailable_reason(v: &Value) -> String {
    v.as_str().unwrap_or("unspecified reason").to_string()
}

fn field_str(block: &Value, key: &str) -> Result<ProvenanceField<String>, String> {
    let Some(v) = block.get(key) else {
        return Ok(missing(key));
    };
    let (measured, payload) = split_measured(v, key)?;
    if !measured {
        return Ok(ProvenanceField::Unavailable(unavailable_reason(payload)));
    }
    payload
        .as_str()
        .map(|s| ProvenanceField::Measured(s.to_string()))
        .ok_or_else(|| format!("provenance `{key}`: measured value must be a string"))
}

fn field_u64(block: &Value, key: &str) -> Result<ProvenanceField<u64>, String> {
    let Some(v) = block.get(key) else {
        return Ok(missing(key));
    };
    let (measured, payload) = split_measured(v, key)?;
    if !measured {
        return Ok(ProvenanceField::Unavailable(unavailable_reason(payload)));
    }
    payload
        .as_u64()
        .map(ProvenanceField::Measured)
        .ok_or_else(|| format!("provenance `{key}`: measured value must be a non-negative integer"))
}

fn field_bool(block: &Value, key: &str) -> Result<ProvenanceField<bool>, String> {
    let Some(v) = block.get(key) else {
        return Ok(missing(key));
    };
    let (measured, payload) = split_measured(v, key)?;
    if !measured {
        return Ok(ProvenanceField::Unavailable(unavailable_reason(payload)));
    }
    payload
        .as_bool()
        .map(ProvenanceField::Measured)
        .ok_or_else(|| format!("provenance `{key}`: measured value must be a boolean"))
}

fn field_str_list(block: &Value, key: &str) -> Result<ProvenanceField<Vec<String>>, String> {
    let Some(v) = block.get(key) else {
        return Ok(missing(key));
    };
    let (measured, payload) = split_measured(v, key)?;
    if !measured {
        return Ok(ProvenanceField::Unavailable(unavailable_reason(payload)));
    }
    let arr = payload
        .as_array()
        .ok_or_else(|| format!("provenance `{key}`: measured value must be an array"))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        out.push(
            item.as_str()
                .ok_or_else(|| format!("provenance `{key}`: entries must be strings"))?
                .to_string(),
        );
    }
    Ok(ProvenanceField::Measured(out))
}

fn opt_u64(v: Option<&Value>, key: &str) -> Result<Option<u64>, String> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(x) => x
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("provenance `{key}`: expected non-negative integer or null")),
    }
}

fn opt_u32(v: Option<&Value>, key: &str) -> Result<Option<u32>, String> {
    match opt_u64(v, key)? {
        None => Ok(None),
        Some(n) => u32::try_from(n)
            .map(Some)
            .map_err(|_| format!("provenance `{key}`: integer out of u32 range")),
    }
}

fn opt_i32(v: Option<&Value>, key: &str) -> Result<Option<i32>, String> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(x) => x
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| format!("provenance `{key}`: expected i32 or null")),
    }
}

fn field_cores(block: &Value, key: &str) -> Result<ProvenanceField<Vec<CoreProvenance>>, String> {
    let Some(v) = block.get(key) else {
        return Ok(missing(key));
    };
    let (measured, payload) = split_measured(v, key)?;
    if !measured {
        return Ok(ProvenanceField::Unavailable(unavailable_reason(payload)));
    }
    let arr = payload
        .as_array()
        .ok_or_else(|| format!("provenance `{key}`: measured value must be an array"))?;
    let mut out = Vec::with_capacity(arr.len());
    for (i, item) in arr.iter().enumerate() {
        if !item.is_object() {
            return Err(format!("provenance `{key}`[{i}]: must be an object"));
        }
        let cpu = item
            .get("cpu")
            .and_then(Value::as_u64)
            .and_then(|n| u16::try_from(n).ok())
            .ok_or_else(|| format!("provenance `{key}`[{i}]: missing u16 `cpu`"))?;
        let mpidr = opt_u64(item.get("mpidr"), key)?;
        let cluster = opt_u64(item.get("cluster"), key)?.and_then(|n| u16::try_from(n).ok());
        let part = match item.get("part") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => Some(s.clone()),
            Some(_) => {
                return Err(format!(
                    "provenance `{key}`[{i}]: `part` must be string/null"
                ))
            }
        };
        let max_khz = opt_u32(item.get("max_khz"), key)?;
        out.push(CoreProvenance {
            cpu,
            mpidr,
            cluster,
            part,
            max_khz,
        });
    }
    Ok(ProvenanceField::Measured(out))
}

fn field_affinity(block: &Value, key: &str) -> Result<ProvenanceField<WorkerAffinity>, String> {
    let Some(v) = block.get(key) else {
        return Ok(missing(key));
    };
    let (measured, payload) = split_measured(v, key)?;
    if !measured {
        return Ok(ProvenanceField::Unavailable(unavailable_reason(payload)));
    }
    let main_core = opt_u32(payload.get("main_core"), key)?;
    let pool_mask = match payload.get("pool_mask") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => {
            let t = s.trim();
            let hex = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X"));
            Some(
                u64::from_str_radix(hex.unwrap_or(t), 16)
                    .map_err(|_| format!("provenance `{key}`: invalid hex pool_mask `{s}`"))?,
            )
        }
        Some(x) => Some(
            x.as_u64()
                .ok_or_else(|| format!("provenance `{key}`: invalid pool_mask"))?,
        ),
    };
    let workers = payload
        .get("workers")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("provenance `{key}`: missing integer `workers`"))?;
    Ok(ProvenanceField::Measured(WorkerAffinity {
        main_core,
        pool_mask,
        workers,
    }))
}

fn field_freq(block: &Value, key: &str) -> Result<ProvenanceField<FrequencyObservations>, String> {
    let Some(v) = block.get(key) else {
        return Ok(missing(key));
    };
    let (measured, payload) = split_measured(v, key)?;
    if !measured {
        return Ok(ProvenanceField::Unavailable(unavailable_reason(payload)));
    }
    let parse_arr = |k: &str| -> Result<Vec<Option<u32>>, String> {
        let arr = payload
            .get(k)
            .and_then(Value::as_array)
            .ok_or_else(|| format!("provenance `{key}`: missing array `{k}`"))?;
        arr.iter().map(|x| opt_u32(Some(x), key)).collect()
    };
    Ok(ProvenanceField::Measured(FrequencyObservations {
        start_khz: parse_arr("start_khz")?,
        end_khz: parse_arr("end_khz")?,
        min_khz: opt_u32(payload.get("min_khz"), key)?,
        max_khz: opt_u32(payload.get("max_khz"), key)?,
    }))
}

fn field_thermal(block: &Value, key: &str) -> Result<ProvenanceField<ThermalObservations>, String> {
    let Some(v) = block.get(key) else {
        return Ok(missing(key));
    };
    let (measured, payload) = split_measured(v, key)?;
    if !measured {
        return Ok(ProvenanceField::Unavailable(unavailable_reason(payload)));
    }
    let parse_arr = |k: &str| -> Result<Vec<Option<i32>>, String> {
        let arr = payload
            .get(k)
            .and_then(Value::as_array)
            .ok_or_else(|| format!("provenance `{key}`: missing array `{k}`"))?;
        arr.iter().map(|x| opt_i32(Some(x), key)).collect()
    };
    Ok(ProvenanceField::Measured(ThermalObservations {
        start_mc: parse_arr("start_mc")?,
        end_mc: parse_arr("end_mc")?,
        min_mc: opt_i32(payload.get("min_mc"), key)?,
        max_mc: opt_i32(payload.get("max_mc"), key)?,
    }))
}
