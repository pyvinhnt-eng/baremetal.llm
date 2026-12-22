//! Schema validation for benchmark JSON records (`no_std + alloc`).
//!
//! The JSON parser here is intentionally small and strict enough to reject
//! malformed runner output; it is not a general-purpose JSON library. Schema
//! rules mirror `docs/benchmark-schema.md` (v1 and v2 records accepted; v2
//! requires the provenance block; runner records produced by the Phase 18
//! harness are v2).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::provenance::model_fingerprint_ok;
use crate::{EnvironmentClass, SCHEMA_VERSION};

#[derive(Clone, Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(fields) => fields.iter().find_map(|(k, v)| (k == key).then_some(v)),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    fn as_u64(&self) -> Option<u64> {
        match self {
            Json::Num(n)
                if *n >= 0.0 && *n <= 9_007_199_254_740_992.0 && (*n as u64) as f64 == *n =>
            {
                Some(*n as u64)
            }
            _ => None,
        }
    }
    fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }
    fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn error(&self, msg: &str) -> String {
        format!("JSON parse error at byte {}: {msg}", self.pos)
    }
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\n' | b'\r' => self.pos += 1,
                _ => break,
            }
        }
    }
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    fn parse_value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > 64 {
            return Err(self.error("nesting too deep"));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.literal(b"null", Json::Null),
            Some(b't') => self.literal(b"true", Json::Bool(true)),
            Some(b'f') => self.literal(b"false", Json::Bool(false)),
            Some(b'"') => self.parse_string().map(Json::Str),
            Some(b'[') => {
                self.pos += 1;
                let mut items = Vec::new();
                self.skip_ws();
                if self.peek() == Some(b']') {
                    self.pos += 1;
                    return Ok(Json::Arr(items));
                }
                loop {
                    items.push(self.parse_value(depth + 1)?);
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => {
                            self.pos += 1;
                        }
                        Some(b']') => {
                            self.pos += 1;
                            break;
                        }
                        _ => return Err(self.error("expected ',' or ']'")),
                    }
                }
                Ok(Json::Arr(items))
            }
            Some(b'{') => {
                self.pos += 1;
                let mut fields = Vec::new();
                self.skip_ws();
                if self.peek() == Some(b'}') {
                    self.pos += 1;
                    return Ok(Json::Obj(fields));
                }
                loop {
                    self.skip_ws();
                    if self.peek() != Some(b'"') {
                        return Err(self.error("expected object key string"));
                    }
                    let key = self.parse_string()?;
                    self.skip_ws();
                    if self.peek() != Some(b':') {
                        return Err(self.error("expected ':'"));
                    }
                    self.pos += 1;
                    let value = self.parse_value(depth + 1)?;
                    fields.push((key, value));
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => {
                            self.pos += 1;
                        }
                        Some(b'}') => {
                            self.pos += 1;
                            break;
                        }
                        _ => return Err(self.error("expected ',' or '}'")),
                    }
                }
                Ok(Json::Obj(fields))
            }
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(other) => Err(self.error(&format!("unexpected byte 0x{other:02x}"))),
            None => Err(self.error("unexpected end of input")),
        }
    }
    fn literal(&mut self, text: &[u8], value: Json) -> Result<Json, String> {
        if self.bytes.get(self.pos..self.pos + text.len()) == Some(text) {
            self.pos += text.len();
            Ok(value)
        } else {
            Err(self.error("invalid literal"))
        }
    }
    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(self.error("expected string"));
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let Some(b) = self.peek() else {
                return Err(self.error("unterminated string"));
            };
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let Some(esc) = self.peek() else {
                        return Err(self.error("unterminated escape"));
                    };
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.read_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                    return Err(self.error("unpaired surrogate"));
                                }
                                self.pos += 2;
                                let low = self.read_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(self.error("invalid low surrogate"));
                                }
                                let cp = 0x10000
                                    + ((u32::from(code) - 0xD800) << 10)
                                    + (u32::from(low) - 0xDC00);
                                out.push(
                                    char::from_u32(cp)
                                        .ok_or_else(|| self.error("bad code point"))?,
                                );
                            } else {
                                out.push(
                                    char::from_u32(u32::from(code))
                                        .ok_or_else(|| self.error("bad code point"))?,
                                );
                            }
                        }
                        _ => return Err(self.error("invalid escape")),
                    }
                }
                c if c < 0x20 => return Err(self.error("control char in string")),
                c if c < 0x80 => out.push(c as char),
                _ => {
                    // Multi-byte UTF-8 sequence: validate and copy verbatim.
                    let start = self.pos - 1;
                    let len = if b >= 0xF0 {
                        4
                    } else if b >= 0xE0 {
                        3
                    } else if b >= 0xC0 {
                        2
                    } else {
                        return Err(self.error("invalid UTF-8 lead byte"));
                    };
                    if start + len > self.bytes.len() {
                        return Err(self.error("truncated UTF-8"));
                    }
                    let s = core::str::from_utf8(&self.bytes[start..start + len])
                        .map_err(|_| self.error("invalid UTF-8"))?;
                    out.push_str(s);
                    self.pos = start + len;
                }
            }
        }
    }
    fn read_hex4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err(self.error("truncated \\u escape"));
        }
        let mut value = 0u16;
        for i in 0..4 {
            let b = self.bytes[self.pos + i];
            let digit = match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                b'A'..=b'F' => b - b'A' + 10,
                _ => return Err(self.error("bad hex digit")),
            };
            value = (value << 4) | u16::from(digit);
        }
        self.pos += 4;
        Ok(value)
    }
    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let int_start = self.pos;
        while let Some(b'0'..=b'9') = self.peek() {
            self.pos += 1;
        }
        if self.pos == int_start {
            return Err(self.error("invalid number"));
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let frac = self.pos;
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
            if self.pos == frac {
                return Err(self.error("invalid fraction"));
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            let exp = self.pos;
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
            if self.pos == exp {
                return Err(self.error("invalid exponent"));
            }
        }
        let text = core::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| self.error("invalid number bytes"))?;
        let n: f64 = text.parse().map_err(|_| self.error("invalid number"))?;
        if !n.is_finite() {
            return Err(self.error("non-finite number"));
        }
        Ok(Json::Num(n))
    }
}

fn parse_json(text: &str) -> Result<Json, String> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    let value = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(parser.error("trailing data"));
    }
    Ok(value)
}

fn valid_sha(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn require_str(obj: &Json, key: &str, errors: &mut Vec<String>) -> Option<String> {
    match obj.get(key).and_then(Json::as_str) {
        Some(s) => Some(s.to_string()),
        None => {
            errors.push(format!("missing or non-string field `{key}`"));
            None
        }
    }
}

fn require_u64(obj: &Json, key: &str, errors: &mut Vec<String>) -> Option<u64> {
    match obj.get(key).and_then(Json::as_u64) {
        Some(n) => Some(n),
        None => {
            errors.push(format!("missing or non-integer field `{key}`"));
            None
        }
    }
}

fn require_bool(obj: &Json, key: &str, errors: &mut Vec<String>) -> Option<bool> {
    match obj.get(key).and_then(Json::as_bool) {
        Some(b) => Some(b),
        None => {
            errors.push(format!("missing or non-boolean field `{key}`"));
            None
        }
    }
}

fn opt_int(obj: &Json, key: &str, errors: &mut Vec<String>) -> bool {
    match obj.get(key) {
        None | Some(Json::Null) => true,
        Some(Json::Num(n)) if *n >= 0.0 && (*n as u64) as f64 == *n => true,
        Some(_) => {
            errors.push(format!("field `{key}` must be an integer or null"));
            false
        }
    }
}

fn opt_str(obj: &Json, key: &str, errors: &mut Vec<String>) -> bool {
    match obj.get(key) {
        None | Some(Json::Null) => true,
        Some(Json::Str(_)) => true,
        Some(_) => {
            errors.push(format!("field `{key}` must be a string or null"));
            false
        }
    }
}

fn u32_array(obj: &Json, key: &str, errors: &mut Vec<String>) -> Option<Vec<u32>> {
    let Some(arr) = obj.get(key).and_then(Json::as_arr) else {
        errors.push(format!("missing or non-array field `{key}`"));
        return None;
    };
    let mut out = Vec::with_capacity(arr.len());
    for (i, v) in arr.iter().enumerate() {
        match v.as_u64().and_then(|n| u32::try_from(n).ok()) {
            Some(n) => out.push(n),
            None => {
                errors.push(format!("`{key}[{i}]` must be a u32 token id"));
                return None;
            }
        }
    }
    Some(out)
}

fn validate_run(run: &Json, idx: usize, errors: &mut Vec<String>) {
    if !matches!(run, Json::Obj(_)) {
        errors.push(format!("runs[{idx}] must be an object"));
        return;
    }
    require_u64(run, "prefill_ns", errors);
    require_u64(run, "ttft_ns", errors);
    match run.get("token_latencies_ns").and_then(Json::as_arr) {
        Some(lat) => {
            for (j, v) in lat.iter().enumerate() {
                if v.as_u64().is_none() {
                    errors.push(format!(
                        "runs[{idx}].token_latencies_ns[{j}] must be an integer"
                    ));
                }
            }
        }
        None => errors.push(format!("runs[{idx}]: missing array `token_latencies_ns`")),
    }
    u32_array(run, "generated", errors);
    for key in [
        "temperature_start_mc",
        "temperature_end_mc",
        "temperature_min_mc",
        "temperature_max_mc",
        "cpu_khz_start",
        "cpu_khz_end",
        "cpu_khz_min",
        "cpu_khz_max",
    ] {
        opt_int(run, key, errors);
    }
    for key in ["temperature_samples", "cpu_khz_samples"] {
        if run.get(key).is_some() && run.get(key).and_then(Json::as_u64).is_none() {
            errors.push(format!("runs[{idx}]: `{key}` must be an integer"));
        }
    }
    require_bool(run, "cancelled", errors);
}

fn provenance_measured<'a>(
    prov: &'a Json,
    key: &str,
    errors: &mut Vec<String>,
) -> Option<&'a Json> {
    let field = prov.get(key)?;
    if !matches!(field, Json::Obj(_)) {
        errors.push(format!("provenance `{key}` must be an object"));
        return None;
    }
    match field.get("status").and_then(Json::as_str) {
        Some("measured") => match field.get("value") {
            Some(v) => Some(v),
            None => {
                errors.push(format!("provenance `{key}`: measured field has no `value`"));
                None
            }
        },
        Some("unavailable") => {
            if !matches!(field.get("reason"), Some(Json::Str(_))) {
                errors.push(format!(
                    "provenance `{key}`: unavailable field must have a string `reason`"
                ));
            }
            None
        }
        Some(other) => {
            errors.push(format!(
                "provenance `{key}`: unsupported status `{other}` (expected measured|unavailable)"
            ));
            None
        }
        None => {
            errors.push(format!("provenance `{key}`: missing string field `status`"));
            None
        }
    }
}

fn validate_measured_str(
    prov: &Json,
    key: &str,
    errors: &mut Vec<String>,
    check: impl FnOnce(&str) -> Result<(), String>,
) {
    if let Some(v) = provenance_measured(prov, key, errors) {
        match v.as_str() {
            Some(s) => {
                if let Err(msg) = check(s) {
                    errors.push(format!("provenance `{key}` {msg}"));
                }
            }
            None => errors.push(format!(
                "provenance `{key}`: measured value must be a string"
            )),
        }
    }
}

fn validate_positive_u64(prov: &Json, key: &str, errors: &mut Vec<String>) {
    if let Some(v) = provenance_measured(prov, key, errors) {
        match v.as_u64() {
            Some(n) if n >= 1 => {}
            Some(_) => errors.push(format!("provenance `{key}` must be >= 1")),
            None => errors.push(format!(
                "provenance `{key}`: measured value must be an integer"
            )),
        }
    }
}

fn validate_provenance(prov: &Json, errors: &mut Vec<String>) {
    if let Some(v) = provenance_measured(prov, "environment_class", errors) {
        match v.as_str() {
            Some(s) if EnvironmentClass::parse(s).is_some() => {}
            Some(s) => errors.push(format!(
                "provenance `environment_class` invalid: {s} (expected host_development, android_emulator, android_physical_userspace, qemu_bare_metal or physical_bare_metal)"
            )),
            None => errors.push(String::from(
                "provenance `environment_class`: measured value must be a string",
            )),
        }
    }
    validate_measured_str(prov, "model_fingerprint", errors, |s| {
        if model_fingerprint_ok(s) {
            Ok(())
        } else {
            Err(String::from(
                "must be 64 hex digits or bmllm-fp-v1:<64 hex digits>",
            ))
        }
    });
    validate_measured_str(prov, "prompt_token_ids", errors, |s| {
        if valid_sha(s) {
            Ok(())
        } else {
            Err(String::from(
                "must be the 64-hex SHA-256 of the prompt token ids",
            ))
        }
    });
    validate_positive_u64(prov, "context_len", errors);
    validate_positive_u64(prov, "workers", errors);
    validate_measured_str(prov, "backend", errors, |s| {
        if s.trim().is_empty() {
            Err(String::from("must not be empty"))
        } else {
            Ok(())
        }
    });
    if let Some(v) = provenance_measured(prov, "backend_fallback", errors) {
        if v.as_bool().is_none() {
            errors.push(String::from(
                "provenance `backend_fallback`: measured value must be a boolean",
            ));
        }
    }
    for key in [
        "weight_layout",
        "cpu_affinity",
        "thermal_sensor",
        "thermal_boundary",
    ] {
        validate_measured_str(prov, key, errors, |s| {
            if s.trim().is_empty() {
                Err(String::from("must not be empty"))
            } else {
                Ok(())
            }
        });
    }
}

/// Validates one benchmark JSON record against the schema (v1/v2).
/// Returns all detected violations; an empty vector means schema-valid.
pub fn validate_json(text: &str) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    let root = match parse_json(text) {
        Ok(v) => v,
        Err(e) => return Err(alloc::vec![e]),
    };
    if !matches!(root, Json::Obj(_)) {
        return Err(alloc::vec![String::from(
            "top-level value must be an object"
        )]);
    }
    let schema_version = match require_u64(&root, "schema_version", &mut errors) {
        Some(v) if v == 1 || v == u64::from(SCHEMA_VERSION) => v,
        Some(v) => {
            errors.push(format!("unsupported schema_version {v}"));
            v
        }
        None => 0,
    };
    require_str(&root, "device", &mut errors);
    require_str(&root, "boot_env", &mut errors);
    require_str(&root, "git_commit", &mut errors);
    require_str(&root, "build_id", &mut errors);
    require_str(&root, "compiler", &mut errors);
    require_str(&root, "target_features", &mut errors);
    require_str(&root, "backend", &mut errors);
    require_str(&root, "model_arch", &mut errors);
    require_str(&root, "energy_method", &mut errors);
    require_str(&root, "evidence", &mut errors);
    if let Some(evidence) = root.get("evidence").and_then(Json::as_str) {
        if !matches!(
            evidence,
            "host-development" | "emulated" | "physical-device"
        ) {
            errors.push(format!("invalid evidence `{evidence}`"));
        }
    }
    for key in ["hardware_variant", "firmware", "energy_boundary", "failure"] {
        opt_str(&root, key, &mut errors);
    }
    for key in [
        "model_load_ns",
        "engine_init_ns",
        "peak_engine_alloc_bytes",
        "system_available_bytes",
    ] {
        opt_int(&root, key, &mut errors);
    }
    if let Some(energy) = root.get("energy_joules") {
        match energy {
            Json::Null | Json::Num(_) => {}
            _ => errors.push(String::from("`energy_joules` must be a number or null")),
        }
    }
    for key in ["model_sha256", "prompt_sha256"] {
        if let Some(v) = require_str(&root, key, &mut errors) {
            if !valid_sha(&v) {
                errors.push(format!("`{key}` must be 64 hex digits"));
            }
        }
    }
    require_str(&root, "quantization", &mut errors);
    if let Some(cpu) = root.get("cpu_features") {
        if !matches!(cpu, Json::Obj(_)) {
            errors.push(String::from("`cpu_features` must be an object"));
        } else {
            for key in ["neon", "fp16", "dotprod", "i8mm", "sve"] {
                require_bool(cpu, key, &mut errors);
            }
        }
    } else {
        errors.push(String::from("missing field `cpu_features`"));
    }
    if let Some(cfg) = root.get("config") {
        if !matches!(cfg, Json::Obj(_)) {
            errors.push(String::from("`config` must be an object"));
        } else {
            let prompt_len = u32_array(cfg, "prompt_tokens", &mut errors).map(|v| v.len());
            let output_tokens = require_u64(cfg, "output_tokens", &mut errors);
            let context_len = require_u64(cfg, "context_len", &mut errors);
            let workers = require_u64(cfg, "workers", &mut errors);
            if workers == Some(0) {
                errors.push(String::from("`config.workers` must be >= 1"));
            }
            require_u64(cfg, "warmup_runs", &mut errors);
            if require_u64(cfg, "measured_runs", &mut errors) == Some(0) {
                errors.push(String::from("`config.measured_runs` must be >= 1"));
            }
            require_bool(cfg, "stop_at_eos", &mut errors);
            require_bool(cfg, "ui_enabled", &mut errors);
            if let Some(sampler) = cfg.get("sampler") {
                if !matches!(sampler, Json::Obj(_)) {
                    errors.push(String::from("`config.sampler` must be an object"));
                } else {
                    for key in ["temperature", "top_p"] {
                        if sampler
                            .get(key)
                            .and_then(|v| match v {
                                Json::Num(_) | Json::Null => Some(()),
                                _ => None,
                            })
                            .is_none()
                        {
                            errors.push(format!("`config.sampler.{key}` must be a number or null"));
                        }
                    }
                    require_u64(sampler, "top_k", &mut errors);
                    require_u64(sampler, "seed", &mut errors);
                }
            } else {
                errors.push(String::from("missing `config.sampler`"));
            }
            if let (Some(p), Some(o), Some(c)) = (prompt_len, output_tokens, context_len) {
                if p == 0 {
                    errors.push(String::from("`config.prompt_tokens` must not be empty"));
                }
                if o == 0 {
                    errors.push(String::from("`config.output_tokens` must be >= 1"));
                }
                if (p as u64).saturating_add(o) > c {
                    errors.push(String::from(
                        "`config.context_len` must be >= prompt_tokens + output_tokens",
                    ));
                }
            }
        }
    } else {
        errors.push(String::from("missing field `config`"));
    }
    for key in ["weight_bytes", "kv_cache_bytes", "scratch_bytes"] {
        require_u64(&root, key, &mut errors);
    }
    let failed = root.get("failure").and_then(Json::as_str).is_some();
    match root.get("runs").and_then(Json::as_arr) {
        Some(runs) => {
            let max_runs = root
                .get("config")
                .and_then(|c| c.get("measured_runs"))
                .and_then(Json::as_u64)
                .unwrap_or(u64::MAX);
            if runs.len() as u64 > max_runs {
                errors.push(String::from("`runs.len()` exceeds `config.measured_runs`"));
            }
            if runs.is_empty() && !failed {
                errors.push(String::from("successful record must contain measured runs"));
            }
            for (i, run) in runs.iter().enumerate() {
                // Schema-v1 records may still use `failure`-like cancellation
                // fields; runs themselves follow the frozen RunMeasurement.
                validate_run(run, i, &mut errors);
            }
        }
        None => errors.push(String::from("missing array field `runs`")),
    }
    if schema_version == u64::from(SCHEMA_VERSION) {
        match root.get("provenance") {
            Some(Json::Obj(_)) => {}
            _ => errors.push(String::from(
                "schema-v2 record requires `provenance` object",
            )),
        }
    }
    if let Some(prov @ Json::Obj(_)) = root.get("provenance") {
        validate_provenance(prov, &mut errors);
    }
    if let Some(w) = root.get("workload") {
        match w {
            Json::Null => {}
            Json::Obj(_) => {
                for key in [
                    "name",
                    "runner",
                    "variant",
                    "affinity",
                    "load_mode",
                    "thermal_precondition",
                    "battery_precondition",
                ] {
                    opt_str(w, key, &mut errors);
                }
                if let Some(mode) = w.get("load_mode").and_then(Json::as_str) {
                    if !matches!(mode, "cold" | "warm") {
                        errors.push(format!("`workload.load_mode` invalid: {mode}"));
                    }
                }
            }
            _ => errors.push(String::from("`workload` must be an object or null")),
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}
