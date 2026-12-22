//! benchcmp: host-side comparison tool for schema-v1 and schema-v2 benchmark records.
//!
//! Merges Android + bare-metal records into CSV, a Markdown report, SVG
//! charts and a parity report. Refuses incompatible comparisons and never
//! invents missing values.

pub mod hash;
pub mod metrics;
pub mod provenance;
pub mod record;
pub mod render;
pub mod svg;

pub use metrics::{
    analyze, analyze_historical, analyze_with_mode, compare, cross_platform_parity, evidence_label,
    is_hardware_claim, parity, platform_metrics, token_hash_set, Analysis, Comparison,
    ComparisonMode, CrossParityGroup, CrossParityRecord, Group, GroupKey, Parity, PlatformMetrics,
    Refusal,
};
pub use provenance::{
    CoreProvenance, FrequencyObservations, Provenance, ProvenanceField, ThermalObservations,
    WorkerAffinity,
};
pub use record::{Config, CpuFeatures, Record, Run, Sampler, Workload};
pub use render::{
    render_csv, render_markdown, render_parity_md, render_primary_comparison_csv, write_outputs,
};
