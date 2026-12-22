//! Explicit benchmark provenance (schema v2).
//!
//! Every provenance fact is either [`ProvenanceField::Measured`] or an explicit
//! [`ProvenanceField::Unavailable`] with a reason. Missing facts are never
//! filled with placeholder values; schema-v1 records load with every
//! provenance field marked unavailable.

use crate::{prompt_sha256, EnvironmentClass, EvidenceLevel, RunMeasurement};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use platform_api::{CoreInfo, CpuTopology};

/// A provenance fact: either measured or explicitly unavailable with reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProvenanceField<T> {
    Measured(T),
    Unavailable(String),
}

impl<T> ProvenanceField<T> {
    pub fn measured(value: T) -> Self {
        Self::Measured(value)
    }
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable(reason.into())
    }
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

/// One discovered CPU core.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreProvenance {
    pub cpu: u16,
    pub mpidr: Option<u64>,
    pub cluster: Option<u16>,
    pub part: Option<String>,
    pub max_khz: Option<u32>,
}

/// Affinity of the benchmark workers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerAffinity {
    /// Core running the main program/benchmark loop when known.
    pub main_core: Option<u32>,
    /// Hex/bit mask of cores participating in the worker pool when known.
    pub pool_mask: Option<u64>,
    /// Number of worker slots configured in this run (`config.workers`).
    pub workers: usize,
}

/// Frequency samples observed before/after each measured run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrequencyObservations {
    pub start_khz: Vec<Option<u32>>,
    pub end_khz: Vec<Option<u32>>,
    pub min_khz: Option<u32>,
    pub max_khz: Option<u32>,
}

/// Thermal samples observed before/after each measured run (millicelsius).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThermalObservations {
    pub start_mc: Vec<Option<i32>>,
    pub end_mc: Vec<Option<i32>>,
    pub min_mc: Option<i32>,
    pub max_mc: Option<i32>,
}

/// Full provenance block embedded in every schema-v2 record.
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
    /// Legacy evidence classification, retained for schema-v2 compatibility.
    pub evidence_classification: ProvenanceField<String>,
    /// Refined environment class (Phase 20 H3); exactly five values.
    pub environment_class: ProvenanceField<EnvironmentClass>,
    /// Phase 20 model identity: 64-hex SHA-256 or `bmllm-fp-v1:<64-hex>`.
    pub model_fingerprint: ProvenanceField<String>,
    /// SHA-256 hex of the prompt token ids encoded as little-endian `u32`
    /// (`crate::prompt_sha256`); the ids themselves stay in `config.prompt_tokens`.
    pub prompt_token_ids: ProvenanceField<String>,
    pub context_len: ProvenanceField<u64>,
    pub workers: ProvenanceField<u64>,
    pub backend: ProvenanceField<String>,
    /// `true` when the engine fell back from the requested/preferred backend.
    pub backend_fallback: ProvenanceField<bool>,
    /// `"q4_0"`, `"q4_0x4_repacked"`, or another layout name.
    pub weight_layout: ProvenanceField<String>,
    pub cpu_affinity: ProvenanceField<String>,
    pub thermal_sensor: ProvenanceField<String>,
    pub thermal_boundary: ProvenanceField<String>,
}

fn build_env_measured(name: &str, value: &str) -> ProvenanceField<String> {
    if value.is_empty() || value.eq_ignore_ascii_case("unknown") {
        ProvenanceField::unavailable(format!(
            "{name} was not captured at build time (build.rs reported \"unknown\")"
        ))
    } else {
        ProvenanceField::measured(String::from(value))
    }
}

fn sha_ok(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A model fingerprint is either a 64-hex SHA-256 (single-file identity) or
/// the frozen split-GGUF form `bmllm-fp-v1:<64-hex>`.
pub(crate) fn model_fingerprint_ok(s: &str) -> bool {
    sha_ok(s) || s.strip_prefix("bmllm-fp-v1:").is_some_and(sha_ok)
}

fn nonempty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

fn optional_text(name: &str, value: Option<&str>, missing_reason: &str) -> ProvenanceField<String> {
    match value.map(str::trim) {
        None | Some("") => ProvenanceField::unavailable(String::from(missing_reason)),
        Some(v) if v.eq_ignore_ascii_case("unknown") => {
            ProvenanceField::unavailable(format!("{name} was reported as \"unknown\""))
        }
        Some(v) => ProvenanceField::measured(String::from(v)),
    }
}

fn optional_positive_u64(
    name: &str,
    value: Option<u64>,
    missing_reason: &str,
) -> ProvenanceField<u64> {
    match value {
        Some(0) => ProvenanceField::unavailable(format!("{name} must be >= 1")),
        Some(v) => ProvenanceField::measured(v),
        None => ProvenanceField::unavailable(String::from(missing_reason)),
    }
}

fn sha_field(name: &str, value: &str) -> ProvenanceField<String> {
    if sha_ok(value) {
        ProvenanceField::measured(String::from(value))
    } else {
        ProvenanceField::unavailable(format!("{name} is missing or not a 64-hex SHA-256 digest"))
    }
}

fn frequency_observations(runs: &[RunMeasurement]) -> ProvenanceField<FrequencyObservations> {
    let mut start = Vec::with_capacity(runs.len());
    let mut end = Vec::with_capacity(runs.len());
    let mut min_khz: Option<u32> = None;
    let mut max_khz: Option<u32> = None;
    for r in runs {
        start.push(r.cpu_khz_start);
        end.push(r.cpu_khz_end);
        for v in [r.cpu_khz_start, r.cpu_khz_end, r.cpu_khz_min, r.cpu_khz_max]
            .into_iter()
            .flatten()
        {
            min_khz = Some(min_khz.map_or(v, |m| m.min(v)));
            max_khz = Some(max_khz.map_or(v, |m| m.max(v)));
        }
    }
    if min_khz.is_none() {
        return ProvenanceField::unavailable(
            "no CPU frequency samples were recorded during the measured runs",
        );
    }
    ProvenanceField::measured(FrequencyObservations {
        start_khz: start,
        end_khz: end,
        min_khz,
        max_khz,
    })
}

fn thermal_observations(runs: &[RunMeasurement]) -> ProvenanceField<ThermalObservations> {
    let mut start = Vec::with_capacity(runs.len());
    let mut end = Vec::with_capacity(runs.len());
    let mut min_mc: Option<i32> = None;
    let mut max_mc: Option<i32> = None;
    for r in runs {
        start.push(r.temperature_start_mc);
        end.push(r.temperature_end_mc);
        for v in [
            r.temperature_start_mc,
            r.temperature_end_mc,
            r.temperature_min_mc,
            r.temperature_max_mc,
        ]
        .into_iter()
        .flatten()
        {
            min_mc = Some(min_mc.map_or(v, |m| m.min(v)));
            max_mc = Some(max_mc.map_or(v, |m| m.max(v)));
        }
    }
    if min_mc.is_none() {
        return ProvenanceField::unavailable(
            "no thermal sensor readings were recorded during the measured runs",
        );
    }
    ProvenanceField::measured(ThermalObservations {
        start_mc: start,
        end_mc: end,
        min_mc,
        max_mc,
    })
}

impl Provenance {
    /// All fields explicitly unavailable (used for schema-v1 records).
    pub fn all_unavailable(reason: &str) -> Self {
        Self {
            git_revision: ProvenanceField::unavailable(reason),
            source_tree_hash: ProvenanceField::unavailable(reason),
            source_tree_dirty: ProvenanceField::unavailable(reason),
            build_profile: ProvenanceField::unavailable(reason),
            build_features: ProvenanceField::unavailable(reason),
            build_target: ProvenanceField::unavailable(reason),
            rustc_version: ProvenanceField::unavailable(reason),
            model_sha256: ProvenanceField::unavailable(reason),
            prompt_sha256: ProvenanceField::unavailable(reason),
            binary_sha256: ProvenanceField::unavailable(reason),
            boot_image_sha256: ProvenanceField::unavailable(reason),
            campaign_id: ProvenanceField::unavailable(reason),
            cpu_topology: ProvenanceField::unavailable(reason),
            worker_affinity: ProvenanceField::unavailable(reason),
            frequency_observations: ProvenanceField::unavailable(reason),
            thermal_observations: ProvenanceField::unavailable(reason),
            evidence_classification: ProvenanceField::unavailable(reason),
            environment_class: ProvenanceField::unavailable(reason),
            model_fingerprint: ProvenanceField::unavailable(reason),
            prompt_token_ids: ProvenanceField::unavailable(reason),
            context_len: ProvenanceField::unavailable(reason),
            workers: ProvenanceField::unavailable(reason),
            backend: ProvenanceField::unavailable(reason),
            backend_fallback: ProvenanceField::unavailable(reason),
            weight_layout: ProvenanceField::unavailable(reason),
            cpu_affinity: ProvenanceField::unavailable(reason),
            thermal_sensor: ProvenanceField::unavailable(reason),
            thermal_boundary: ProvenanceField::unavailable(reason),
        }
    }

    /// Fills provenance from build-time facts, caller metadata and measured runs.
    pub fn from_build_and_runs(
        model_sha256: &str,
        prompt_sha256: &str,
        evidence: EvidenceLevel,
        runs: &[RunMeasurement],
    ) -> Self {
        let features_raw = env!("BMLLM_BUILD_FEATURES");
        let build_features = if features_raw.is_empty() || features_raw == "none" {
            ProvenanceField::measured(Vec::new())
        } else {
            ProvenanceField::measured(
                features_raw
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect(),
            )
        };
        let dirty_raw = env!("BMLLM_SOURCE_TREE_DIRTY");
        let source_tree_dirty = match dirty_raw {
            "true" => ProvenanceField::measured(true),
            "false" => ProvenanceField::measured(false),
            _ => ProvenanceField::unavailable(
                "source-tree dirty flag was not captured at build time (git status unavailable)",
            ),
        };
        Self {
            git_revision: build_env_measured("git revision", env!("BMLLM_GIT_COMMIT")),
            source_tree_hash: build_env_measured(
                "source-tree hash",
                env!("BMLLM_SOURCE_TREE_HASH"),
            ),
            source_tree_dirty,
            build_profile: build_env_measured("build profile", env!("BMLLM_BUILD_PROFILE")),
            build_features,
            build_target: build_env_measured("build target", env!("BMLLM_BUILD_TARGET")),
            rustc_version: build_env_measured("rustc version", env!("BMLLM_RUSTC_VERSION")),
            model_sha256: sha_field("model_sha256", model_sha256),
            prompt_sha256: sha_field("prompt_sha256", prompt_sha256),
            binary_sha256: sha_field(
                "binary_sha256 (set BMLLM_BINARY_SHA256 or fill at runtime)",
                env!("BMLLM_BINARY_SHA256"),
            ),
            boot_image_sha256: sha_field(
                "boot_image_sha256 (set BMLLM_BOOT_IMAGE_SHA256 or fill at runtime)",
                env!("BMLLM_BOOT_IMAGE_SHA256"),
            ),
            campaign_id: ProvenanceField::unavailable(
                "campaign ID was not set by the benchmark caller",
            ),
            cpu_topology: ProvenanceField::unavailable("caller did not provide CPU topology"),
            worker_affinity: ProvenanceField::unavailable("caller did not provide worker affinity"),
            frequency_observations: frequency_observations(runs),
            thermal_observations: thermal_observations(runs),
            evidence_classification: ProvenanceField::measured(String::from(evidence.as_str())),
            environment_class: ProvenanceField::unavailable(
                "environment class was not set by the benchmark caller; \
                 evidence level alone cannot distinguish android_physical_userspace \
                 from physical_bare_metal",
            ),
            model_fingerprint: ProvenanceField::unavailable(
                "model fingerprint was not provided by the benchmark caller",
            ),
            prompt_token_ids: ProvenanceField::unavailable(
                "prompt token ids digest was not provided by the benchmark caller",
            ),
            context_len: ProvenanceField::unavailable(
                "context length was not provided by the benchmark caller",
            ),
            workers: ProvenanceField::unavailable(
                "worker count was not provided by the benchmark caller",
            ),
            backend: ProvenanceField::unavailable(
                "backend identity was not provided by the benchmark caller",
            ),
            backend_fallback: ProvenanceField::unavailable(
                "backend fallback status was not reported by the benchmark caller",
            ),
            weight_layout: ProvenanceField::unavailable(
                "weight layout was not provided by the benchmark caller",
            ),
            cpu_affinity: ProvenanceField::unavailable(
                "CPU affinity was not provided by the benchmark caller",
            ),
            thermal_sensor: ProvenanceField::unavailable(
                "thermal sensor identity was not provided by the benchmark caller",
            ),
            thermal_boundary: ProvenanceField::unavailable(
                "thermal measurement boundary was not provided by the benchmark caller",
            ),
        }
    }

    pub fn set_campaign_id(&mut self, id: Option<&str>) {
        self.campaign_id = match id {
            Some(v) if !v.trim().is_empty() => ProvenanceField::measured(String::from(v)),
            _ => ProvenanceField::unavailable("campaign ID was not set by the benchmark caller"),
        };
    }

    pub fn set_binary_sha256(&mut self, sha: Option<&str>) {
        self.binary_sha256 = match sha {
            Some(v) => sha_field("binary_sha256", v),
            None => ProvenanceField::unavailable("binary hash was not measured by this caller"),
        };
    }

    pub fn set_boot_image_sha256(&mut self, sha: Option<&str>) {
        self.boot_image_sha256 = match sha {
            Some(v) => sha_field("boot_image_sha256", v),
            None => ProvenanceField::unavailable("boot-image hash was not measured by this caller"),
        };
    }

    pub fn set_build_features<'a>(&mut self, features: impl IntoIterator<Item = &'a str>) {
        self.build_features =
            ProvenanceField::measured(features.into_iter().map(String::from).collect());
    }

    /// Records CPU topology discovered by a platform [`CpuTopology`] source.
    pub fn set_cpu_topology_from(&mut self, topology: &dyn CpuTopology) {
        let mut buf = [CoreInfo::default(); 64];
        let n = topology.cores(&mut buf);
        if n == 0 {
            self.cpu_topology =
                ProvenanceField::unavailable("CPU topology source reported no cores");
            return;
        }
        let cores: Vec<CoreProvenance> = buf[..n.min(buf.len())]
            .iter()
            .map(|c| CoreProvenance {
                cpu: c.cpu,
                mpidr: c.mpidr,
                cluster: c.cluster,
                part: c.part.map(String::from),
                max_khz: c.max_khz,
            })
            .collect();
        self.cpu_topology = ProvenanceField::measured(cores);
    }

    pub fn set_cpu_topology_cores(&mut self, cores: Vec<CoreProvenance>) {
        if cores.is_empty() {
            self.cpu_topology =
                ProvenanceField::unavailable("CPU topology source reported no cores");
        } else {
            self.cpu_topology = ProvenanceField::measured(cores);
        }
    }

    /// Records main-core / pool-mask affinity when the platform knows it.
    pub fn set_worker_affinity(
        &mut self,
        main_core: Option<u32>,
        pool_mask: Option<u64>,
        workers: usize,
    ) {
        if main_core.is_none() && pool_mask.is_none() {
            self.worker_affinity = ProvenanceField::unavailable(
                "no main-core affinity or pool mask was reported by the platform",
            );
            return;
        }
        self.worker_affinity = ProvenanceField::measured(WorkerAffinity {
            main_core,
            pool_mask,
            workers,
        });
    }

    /// Records the environment class; `None` is stored as explicitly unavailable.
    pub fn set_environment_class(&mut self, class: Option<EnvironmentClass>) {
        self.environment_class = match class {
            Some(c) => ProvenanceField::measured(c),
            None => ProvenanceField::unavailable(
                "environment class was not set by the benchmark caller",
            ),
        };
    }

    /// Records the Phase 20 model identity (SHA-256 hex or `bmllm-fp-v1:...`).
    pub fn set_model_fingerprint(&mut self, fingerprint: Option<&str>) {
        self.model_fingerprint = match nonempty(fingerprint) {
            Some(v) if model_fingerprint_ok(v) => ProvenanceField::measured(String::from(v)),
            Some(_) => ProvenanceField::unavailable(
                "model_fingerprint must be 64 hex digits or bmllm-fp-v1:<64 hex digits>",
            ),
            None => ProvenanceField::unavailable(
                "model fingerprint was not provided by the benchmark caller",
            ),
        };
    }

    /// Records the SHA-256 of the prompt token ids (little-endian `u32`).
    pub fn set_prompt_token_ids(&mut self, tokens: &[u32]) {
        self.prompt_token_ids = ProvenanceField::measured(prompt_sha256(tokens));
    }

    /// Records a precomputed prompt token ids SHA-256.
    pub fn set_prompt_token_ids_sha256(&mut self, sha: Option<&str>) {
        self.prompt_token_ids = match sha {
            Some(v) => sha_field("prompt_token_ids", v),
            None => ProvenanceField::unavailable(
                "prompt token ids digest was not provided by the benchmark caller",
            ),
        };
    }

    pub fn set_context_len(&mut self, context_len: Option<u64>) {
        self.context_len = optional_positive_u64(
            "context_len",
            context_len,
            "context length was not provided by the benchmark caller",
        );
    }

    pub fn set_workers(&mut self, workers: Option<usize>) {
        self.workers = optional_positive_u64(
            "workers",
            workers.map(|w| w as u64),
            "worker count was not provided by the benchmark caller",
        );
    }

    pub fn set_backend(&mut self, backend: Option<&str>) {
        self.backend = optional_text(
            "backend",
            backend,
            "backend identity was not provided by the benchmark caller",
        );
    }

    pub fn set_backend_fallback(&mut self, fallback: Option<bool>) {
        self.backend_fallback = match fallback {
            Some(v) => ProvenanceField::measured(v),
            None => ProvenanceField::unavailable(
                "backend fallback status was not reported by the benchmark caller",
            ),
        };
    }

    /// Records the weight layout (`"q4_0"`, `"q4_0x4_repacked"`, or another name).
    pub fn set_weight_layout(&mut self, layout: Option<&str>) {
        self.weight_layout = optional_text(
            "weight_layout",
            layout,
            "weight layout was not provided by the benchmark caller",
        );
    }

    pub fn set_cpu_affinity(&mut self, affinity: Option<&str>) {
        self.cpu_affinity = optional_text(
            "cpu_affinity",
            affinity,
            "CPU affinity was not provided by the benchmark caller",
        );
    }

    pub fn set_thermal_sensor(&mut self, sensor: Option<&str>) {
        self.thermal_sensor = optional_text(
            "thermal_sensor",
            sensor,
            "thermal sensor identity was not provided by the benchmark caller",
        );
    }

    pub fn set_thermal_boundary(&mut self, boundary: Option<&str>) {
        self.thermal_boundary = optional_text(
            "thermal_boundary",
            boundary,
            "thermal measurement boundary was not provided by the benchmark caller",
        );
    }
}
