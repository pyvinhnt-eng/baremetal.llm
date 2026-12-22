//! Shared telemetry definitions for every baremetal.llm edition.
//!
//! FROZEN CONTRACT (Phase 14, orchestrator). Agent C owns the implementation
//! behind it; additive changes only, coordinated through the orchestrator.
//!
//! Rules that apply to every field in this crate:
//! * A value is `Some` only if it was **measured** on the running platform.
//!   Anything unavailable stays `None` and is displayed as `N/A`.
//! * No value is ever estimated, interpolated or simulated for display.
//! * Engine metrics are the same definitions on bare metal, hosted and
//!   Android, so they are comparable across editions. Process RSS (Android)
//!   is *not* an engine metric and must never be put in [`MemoryBreakdown`]'s
//!   engine fields.
#![no_std]

pub mod accounting;
pub mod memory;
pub mod profiler;
pub mod ring;
pub mod sampler;
pub mod topology;

pub use accounting::{TurnAccounting, ITL_HISTORY};
pub use profiler::{
    rate_u64, write_profile_json, LayerTimer, ProfileSnapshot, Profiler, MAX_PROFILED_LAYERS,
};
pub use ring::Ring;
pub use sampler::{
    aggregate_worker_utilisation_permille, worker_utilisation, worker_utilisation_permille,
    CoreView, MemorySource, PlatformMemory, PlatformSources, Sampler,
};

/// Default history depth for sparklines (samples). Bounded, allocation-free.
pub const HISTORY_LEN: usize = 120;

/// Throughput/latency of the current or last generation.
///
/// Definitions (shared with `crates/benchmark` and `docs/benchmark-schema.md`):
/// * `prefill_tok_s`: prompt tokens / measured prefill wall time.
/// * `decode_tok_s`: engine compute throughput = decoded tokens / time spent
///   inside decode steps only.
/// * `e2e_tok_s`: user-visible throughput = decoded tokens / wall time from
///   first decoded token to last, including rendering and idle time.
/// * `ttft_ms`: start request -> first generated token available.
/// * `itl_p50_ms` / `itl_p95_ms`: inter-token latency (wall time between
///   consecutive generated tokens), nearest-rank percentiles.
/// * `render_ms_per_token`: measured time spent rendering per emitted token.
/// * `idle_ms`: measured wall time in the generation window not spent in
///   engine compute or rendering.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InferenceMetrics {
    pub prefill_tok_s: Option<f32>,
    pub decode_tok_s: Option<f32>,
    pub e2e_tok_s: Option<f32>,
    pub ttft_ms: Option<f32>,
    pub itl_p50_ms: Option<f32>,
    pub itl_p95_ms: Option<f32>,
    pub render_ms_per_token: Option<f32>,
    pub idle_ms: Option<f32>,
    pub generated_tokens: u32,
    pub context_used: u32,
    pub context_limit: u32,
    pub active_workers: u32,
}

/// Explicit memory breakdown. Every field is `None` unless measured on the
/// current platform.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MemoryBreakdown {
    /// Resident model weights (bytes the engine maps or owns).
    pub weights_bytes: Option<u64>,
    pub kv_cache_bytes: Option<u64>,
    /// Activation + scratch buffers.
    pub scratch_bytes: Option<u64>,
    /// Peak engine-managed heap allocation (CountingAlloc), the common
    /// cross-edition comparison metric.
    pub engine_peak_bytes: Option<u64>,
    pub engine_current_bytes: Option<u64>,
    pub framebuffer_bytes: Option<u64>,
    /// Kernel image + stacks + page tables (bare metal only).
    pub kernel_runtime_bytes: Option<u64>,
    /// Memory reserved by firmware / FDT `/reserved-memory`.
    pub firmware_reserved_bytes: Option<u64>,
    /// Allocatable heap still free.
    pub heap_free_bytes: Option<u64>,
    pub heap_total_bytes: Option<u64>,
    /// Future storage-backed inference; `None` until implemented AND measured.
    pub storage: StorageMetrics,
    /// Per-category engine memory ledger, when the engine maintains one.
    pub ledger: Option<memory::MemoryLedger>,
}

impl MemoryBreakdown {
    /// Populates [`Self::ledger`] from per-category byte totals indexed by
    /// [`memory::MemCategory::index`] (the layout produced by
    /// `inference_core::memory::fill_*`), together with measured heap facts.
    pub fn populate_ledger(
        &mut self,
        categories: &[u64; memory::MemCategory::COUNT],
        heap_free: Option<u64>,
        largest_free_block: Option<u64>,
        lost_bytes: Option<u64>,
        budget: Option<u64>,
        admission_refusals: u32,
    ) {
        let mut ledger = memory::MemoryLedger::new();
        for (i, category) in memory::MemCategory::ALL.into_iter().enumerate() {
            let bytes = categories[i];
            if bytes != 0 {
                ledger.add(category, bytes);
            }
        }
        ledger.heap_free = heap_free;
        ledger.largest_free_block = largest_free_block;
        ledger.lost_bytes = lost_bytes;
        ledger.budget = budget;
        ledger.admission_refusals = admission_refusals;
        self.ledger = Some(ledger);
    }
}

/// Future storage-backed inference metrics (expert offload, PLE cache, UFS
/// streaming). Shown only when a backend implements and measures them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StorageMetrics {
    pub expert_cache_resident_bytes: Option<u64>,
    pub expert_cache_hit_rate: Option<f32>,
    pub storage_bytes_read_per_token: Option<u64>,
    pub ple_cache_resident_bytes: Option<u64>,
    pub storage_read_mib_s: Option<f32>,
}

/// Thermal and frequency readings at sampling time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThermalMetrics {
    pub temp_millicelsius: Option<i32>,
    /// Whether a thermal gate is currently holding work back.
    pub cooling_down: bool,
}

/// Upper bound on cores shown by per-core views (bounded, no allocation).
pub const MAX_CORES: usize = 16;

/// One sampled telemetry frame. Producers fill what they measure.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// Monotonic time of the sample.
    pub at_ns: u64,
    pub inference: InferenceMetrics,
    pub memory: MemoryBreakdown,
    pub thermal: ThermalMetrics,
}

/// Bounded histories used by the sparklines. Values are stored in fixed
/// documented units so the renderer can use integer arithmetic.
#[derive(Clone, Debug, Default)]
pub struct History {
    /// Decode throughput, milli-tokens/s.
    pub decode_mtok_s: Ring<u32, HISTORY_LEN>,
    /// Inter-token latency, microseconds.
    pub itl_us: Ring<u32, HISTORY_LEN>,
    /// Temperature, millidegrees Celsius.
    pub temp_mc: Ring<i32, HISTORY_LEN>,
    /// Engine-managed memory in use, KiB.
    pub mem_kib: Ring<u32, HISTORY_LEN>,
}

impl History {
    /// Appends the measured parts of `s`; unmeasured metrics append nothing
    /// (a gap is never filled with an invented value).
    pub fn record(&mut self, s: &Snapshot) {
        if let Some(v) = s.inference.decode_tok_s {
            self.decode_mtok_s.push(to_u32(v * 1000.0));
        }
        if let Some(v) = s.inference.itl_p50_ms {
            self.itl_us.push(to_u32(v * 1000.0));
        }
        if let Some(t) = s.thermal.temp_millicelsius {
            self.temp_mc.push(t);
        }
        if let Some(b) = s.memory.engine_current_bytes {
            self.mem_kib
                .push(u32::try_from(b / 1024).unwrap_or(u32::MAX));
        }
    }
}

fn to_u32(v: f32) -> u32 {
    if v.is_nan() || v <= 0.0 {
        0
    } else if v >= u32::MAX as f32 {
        u32::MAX
    } else {
        v as u32
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    #[test]
    fn history_skips_unmeasured_values() {
        let mut h = History::default();
        h.record(&Snapshot::default());
        assert_eq!(h.decode_mtok_s.len(), 0);
        assert_eq!(h.temp_mc.len(), 0);
        let mut s = Snapshot::default();
        s.inference.decode_tok_s = Some(12.5);
        s.thermal.temp_millicelsius = Some(41_000);
        h.record(&s);
        assert_eq!(h.decode_mtok_s.latest(), Some(12_500));
        assert_eq!(h.temp_mc.latest(), Some(41_000));
    }

    #[test]
    fn extreme_values_saturate() {
        assert_eq!(to_u32(f32::NAN), 0);
        assert_eq!(to_u32(-5.0), 0);
        assert_eq!(to_u32(f32::INFINITY), u32::MAX);
    }

    fn push_str(out: &mut std::vec::Vec<u8>, s: &str) {
        out.extend_from_slice(&(s.len() as u64).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    fn kv_str(out: &mut std::vec::Vec<u8>, key: &str, val: &str) {
        push_str(out, key);
        out.extend_from_slice(&8u32.to_le_bytes());
        push_str(out, val);
    }
    fn kv_u32(out: &mut std::vec::Vec<u8>, key: &str, val: u32) {
        push_str(out, key);
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    }
    fn kv_f32(out: &mut std::vec::Vec<u8>, key: &str, val: f32) {
        push_str(out, key);
        out.extend_from_slice(&6u32.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    }

    /// Minimal synthetic Llama fixture (F32 weights, tiny tokenizer) so the
    /// ledger test needs no model file.
    fn tiny_llama_gguf() -> std::vec::Vec<u8> {
        const VOCAB: usize = 8;
        const DIM: usize = 8;
        const HIDDEN: usize = 8;
        const N_LAYERS: usize = 1;
        const MAX_SEQ: usize = 8;
        let mut entries: std::vec::Vec<(
            std::string::String,
            std::vec::Vec<u64>,
            std::vec::Vec<f32>,
        )> = std::vec::Vec::new();
        let mut seed = 0u64;
        let mut make = |n: usize, scale: f32| -> std::vec::Vec<f32> {
            seed = seed.wrapping_add(1);
            let mut x = seed;
            let mut v = std::vec::Vec::with_capacity(n);
            for _ in 0..n {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let u = ((x >> 33) as u32) as f32 / (u32::MAX as f32 * 0.5) - 1.0;
                v.push(u * scale);
            }
            v
        };
        fn push_mat(
            entries: &mut std::vec::Vec<(
                std::string::String,
                std::vec::Vec<u64>,
                std::vec::Vec<f32>,
            )>,
            name: std::string::String,
            rows: usize,
            cols: usize,
            make: &mut impl FnMut(usize, f32) -> std::vec::Vec<f32>,
        ) {
            entries.push((
                name,
                std::vec![cols as u64, rows as u64],
                make(rows * cols, 0.2),
            ));
        }
        push_mat(
            &mut entries,
            "token_embd.weight".into(),
            VOCAB,
            DIM,
            &mut make,
        );
        push_mat(&mut entries, "output.weight".into(), VOCAB, DIM, &mut make);
        entries.push((
            "output_norm.weight".into(),
            std::vec![DIM as u64],
            make(DIM, 0.05),
        ));
        for i in 0..N_LAYERS {
            entries.push((
                std::format!("blk.{i}.attn_norm.weight"),
                std::vec![DIM as u64],
                make(DIM, 0.05),
            ));
            entries.push((
                std::format!("blk.{i}.ffn_norm.weight"),
                std::vec![DIM as u64],
                make(DIM, 0.05),
            ));
            push_mat(
                &mut entries,
                std::format!("blk.{i}.attn_q.weight"),
                DIM,
                DIM,
                &mut make,
            );
            push_mat(
                &mut entries,
                std::format!("blk.{i}.attn_k.weight"),
                DIM,
                DIM,
                &mut make,
            );
            push_mat(
                &mut entries,
                std::format!("blk.{i}.attn_v.weight"),
                DIM,
                DIM,
                &mut make,
            );
            push_mat(
                &mut entries,
                std::format!("blk.{i}.attn_output.weight"),
                DIM,
                DIM,
                &mut make,
            );
            push_mat(
                &mut entries,
                std::format!("blk.{i}.ffn_gate.weight"),
                HIDDEN,
                DIM,
                &mut make,
            );
            push_mat(
                &mut entries,
                std::format!("blk.{i}.ffn_up.weight"),
                HIDDEN,
                DIM,
                &mut make,
            );
            push_mat(
                &mut entries,
                std::format!("blk.{i}.ffn_down.weight"),
                DIM,
                HIDDEN,
                &mut make,
            );
        }
        let mut offsets = std::vec::Vec::new();
        let mut off = 0u64;
        for (_, _, data) in &entries {
            offsets.push(off);
            off = (off + (data.len() * 4) as u64).div_ceil(32) * 32;
        }
        let mut out = std::vec::Vec::new();
        out.extend_from_slice(b"GGUF");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
        out.extend_from_slice(&12u64.to_le_bytes());
        let mut kv = std::vec::Vec::new();
        kv_str(&mut kv, "general.architecture", "llama");
        kv_str(&mut kv, "tokenizer.ggml.model", "llama");
        push_str(&mut kv, "tokenizer.ggml.tokens");
        kv.extend_from_slice(&9u32.to_le_bytes());
        kv.extend_from_slice(&8u32.to_le_bytes());
        kv.extend_from_slice(&(VOCAB as u64).to_le_bytes());
        for i in 0..VOCAB {
            push_str(&mut kv, &std::format!("t{i}"));
        }
        kv_u32(&mut kv, "llama.embedding_length", DIM as u32);
        kv_u32(&mut kv, "llama.feed_forward_length", HIDDEN as u32);
        kv_u32(&mut kv, "llama.block_count", N_LAYERS as u32);
        kv_u32(&mut kv, "llama.attention.head_count", 1);
        kv_u32(&mut kv, "llama.attention.head_count_kv", 1);
        kv_u32(&mut kv, "llama.context_length", MAX_SEQ as u32);
        kv_f32(&mut kv, "llama.rope.freq_base", 10_000.0);
        kv_f32(&mut kv, "llama.attention.layer_norm_rms_epsilon", 1e-5);
        kv_u32(&mut kv, "llama.rope.dimension_count", DIM as u32);
        out.extend_from_slice(&kv);
        for ((name, dims, _), offset) in entries.iter().zip(offsets.iter()) {
            push_str(&mut out, name);
            out.extend_from_slice(&(dims.len() as u32).to_le_bytes());
            for &d in dims {
                out.extend_from_slice(&d.to_le_bytes());
            }
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&offset.to_le_bytes());
        }
        while !out.len().is_multiple_of(32) {
            out.push(0);
        }
        let data_start = out.len();
        for ((_, _, data), offset) in entries.iter().zip(offsets.iter()) {
            let want = data_start + *offset as usize;
            if out.len() < want {
                out.resize(want, 0);
            }
            for &v in data {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out
    }

    #[test]
    fn produced_memory_breakdown_ledger_matches_inference_core_fill() {
        use inference_core::memory as ic_memory;
        use inference_core::SessionOptions;
        use model_format::{Gguf, Limits};

        let bytes = tiny_llama_gguf();
        let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
        let tokenizer = tokenizer::Tokenizer::from_gguf(&gguf).unwrap();
        let mut model = inference_core::Model::load(&gguf).unwrap();
        let mut categories = [0u64; ic_memory::LEDGER_LEN];
        ic_memory::fill_model_weights(&mut model, &mut categories);
        ic_memory::fill_tokenizer_bytes(&tokenizer, &mut categories);
        let session = inference_core::Session::new(
            &model,
            SessionOptions {
                kv_type: inference_core::KvType::F32,
                context_len: 4,
                max_bytes: u64::MAX,
            },
        )
        .unwrap();
        ic_memory::fill_session_memory(&session, &mut categories);
        assert!(categories[ic_memory::WEIGHTS] > 0);
        assert!(categories[ic_memory::TOKENIZER] > 0);
        assert!(categories[ic_memory::KV_CACHE] > 0);
        assert!(categories[ic_memory::SCRATCH] > 0);

        let mut breakdown = MemoryBreakdown::default();
        breakdown.populate_ledger(
            &categories,
            Some(64 * 1024),
            Some(32 * 1024),
            Some(1),
            Some(128 * 1024),
            2,
        );
        let ledger = breakdown.ledger.expect("produced breakdown carries ledger");
        for (i, category) in memory::MemCategory::ALL.into_iter().enumerate() {
            assert_eq!(
                ledger.category(category),
                categories[i],
                "category {} mismatch",
                category.name()
            );
        }
        assert_eq!(
            ledger.live(),
            categories
                .iter()
                .fold(0u64, |acc, &v| acc.saturating_add(v))
        );
        assert_eq!(ledger.peak_live, ledger.live());
        assert_eq!(ledger.heap_free, Some(64 * 1024));
        assert_eq!(ledger.largest_free_block, Some(32 * 1024));
        assert_eq!(ledger.lost_bytes, Some(1));
        assert_eq!(ledger.budget, Some(128 * 1024));
        assert_eq!(ledger.admission_refusals, 2);
    }
}
