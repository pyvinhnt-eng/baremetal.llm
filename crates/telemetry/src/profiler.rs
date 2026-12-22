//! Lightweight, allocation-free profiling model shared by every edition.
//!
//! Compile-time toggle: the crate feature `profiling` (enabled by default)
//! compiles the recording code in. With `--no-default-features` every
//! [`Profiler`] method is an empty `#[inline]` no-op and snapshots are empty.
//!
//! Runtime toggle: an enabled `Profiler` can be switched off at runtime
//! (`Profiler::new(false)`, `set_enabled(false)`). When disabled the hot-path
//! `record_layer_ns` call only tests a bool and returns; nothing is timed by
//! the caller if it checks [`Profiler::is_enabled`] first.
//!
//! Hot-path rules:
//! * no heap allocation: per-layer aggregates live in fixed-size arrays;
//! * every counter is saturating; a value is `None`/`null` unless measured;
//! * throughputs derived from a zero nanosecond span are `None` (never
//!   infinite or invented).

/// Maximum number of transformer layers tracked individually. Layers with a
/// higher index are ignored for per-layer buckets (never panic, no allocation).
pub const MAX_PROFILED_LAYERS: usize = 64;

/// Plain snapshot of all measured profile fields (copyable, no allocation).
///
/// The coordinator can display this directly in another frontend; every
/// `Option` is `None` when the corresponding measurement did not happen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProfileSnapshot {
    /// Whether the profiler was enabled when this snapshot was taken.
    pub enabled: bool,
    /// Time from reset/boot epoch to mode entry, ns (platform timer).
    pub boot_ns: Option<u64>,
    /// Filesystem mount (or storage acquisition/mount) duration, ns.
    pub fs_mount_ns: Option<u64>,
    /// Model source discovery duration, ns.
    pub model_discovery_ns: Option<u64>,
    /// Model load (read/parse/validate) duration, ns.
    pub model_load_ns: Option<u64>,
    /// Model bytes loaded when known.
    pub model_load_bytes: Option<u64>,
    /// Storage read throughput in bytes/second, when a storage read was timed.
    pub storage_bytes_per_s: Option<f64>,
    /// Tokenization duration (prompt/corpus), ns.
    pub tokenization_ns: Option<u64>,
    /// Number of tokens produced by the timed tokenization pass.
    pub tokenization_tokens: Option<u32>,
    /// Total prompt-processing (prefill) duration, ns.
    pub prefill_ns: Option<u64>,
    /// Total prompt tokens processed.
    pub prefill_tokens: Option<u32>,
    /// Prompt-processing throughput, tokens/second.
    pub prompt_tok_s: Option<f64>,
    /// Time to first token (prefill + first sample), ns (last recorded).
    pub ttft_ns: Option<u64>,
    /// Time to first token in milliseconds.
    pub ttft_ms: Option<f64>,
    /// Total decode duration, ns.
    pub decode_ns: Option<u64>,
    /// Total decoded tokens.
    pub decode_tokens: Option<u32>,
    /// Decode throughput, tokens/second.
    pub decode_tok_s: Option<f64>,
    /// Aggregated execution duration per transformer layer index, ns.
    pub layer_ns: [u64; MAX_PROFILED_LAYERS],
    /// Number of timed executions per layer index.
    pub layer_calls: [u32; MAX_PROFILED_LAYERS],
    /// Peak heap bytes observed when the snapshot was taken.
    pub peak_heap_bytes: Option<u64>,
    /// KV-cache allocation in bytes.
    pub kv_cache_bytes: Option<u64>,
    /// KV-cache used tokens (session position).
    pub kv_cache_used_tokens: Option<u32>,
    /// KV-cache capacity in tokens.
    pub kv_cache_capacity_tokens: Option<u32>,
    /// KV-cache usage in per-mille (`0..=1000`).
    pub kv_cache_used_permille: Option<u32>,
    /// Allocation failures observed by the counting allocator.
    pub alloc_failures: u64,
}

impl Default for ProfileSnapshot {
    fn default() -> Self {
        Self {
            enabled: false,
            boot_ns: None,
            fs_mount_ns: None,
            model_discovery_ns: None,
            model_load_ns: None,
            model_load_bytes: None,
            storage_bytes_per_s: None,
            tokenization_ns: None,
            tokenization_tokens: None,
            prefill_ns: None,
            prefill_tokens: None,
            prompt_tok_s: None,
            ttft_ns: None,
            ttft_ms: None,
            decode_ns: None,
            decode_tokens: None,
            decode_tok_s: None,
            layer_ns: [0; MAX_PROFILED_LAYERS],
            layer_calls: [0; MAX_PROFILED_LAYERS],
            peak_heap_bytes: None,
            kv_cache_bytes: None,
            kv_cache_used_tokens: None,
            kv_cache_capacity_tokens: None,
            kv_cache_used_permille: None,
            alloc_failures: 0,
        }
    }
}

impl ProfileSnapshot {
    /// Number of leading layer buckets that were used (max index + 1, 0..=64).
    pub fn layer_count(&self) -> usize {
        // The last index with calls > 0; zero-duration executions still count.
        let mut n = 0usize;
        for (i, &calls) in self.layer_calls.iter().enumerate() {
            if calls > 0 {
                n = i + 1;
            }
        }
        n
    }
}

/// Internal state compiled in only with the `profiling` feature.
#[cfg(feature = "profiling")]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct State {
    enabled: bool,
    snapshot: ProfileSnapshot,
    storage_read_ns: Option<u64>,
}

/// Toggleable profiler. See module docs for compile-time/runtime semantics.
#[derive(Clone, Copy, Debug)]
pub struct Profiler {
    #[cfg(feature = "profiling")]
    state: State,
}

impl Default for Profiler {
    fn default() -> Self {
        Self::disabled()
    }
}

impl Profiler {
    /// Creates a profiler. When the `profiling` feature is off this is always
    /// disabled.
    pub fn new(enabled: bool) -> Self {
        #[cfg(feature = "profiling")]
        {
            let snapshot = ProfileSnapshot {
                enabled,
                ..ProfileSnapshot::default()
            };
            Self {
                state: State {
                    enabled,
                    snapshot,
                    storage_read_ns: None,
                },
            }
        }
        #[cfg(not(feature = "profiling"))]
        {
            let _ = enabled;
            Self {}
        }
    }

    pub fn disabled() -> Self {
        Self::new(false)
    }

    /// Whether profiling is compiled in and enabled at runtime.
    #[inline]
    pub fn is_enabled(&self) -> bool {
        #[cfg(feature = "profiling")]
        {
            self.state.enabled
        }
        #[cfg(not(feature = "profiling"))]
        {
            false
        }
    }

    /// Whether the `profiling` feature was compiled in.
    pub const fn compiled_in() -> bool {
        cfg!(feature = "profiling")
    }

    /// Runtime switch. Disabling keeps already recorded values in the
    /// snapshot; new recordings are ignored. Enabling on a disabled profiler
    /// starts recording from that point.
    pub fn set_enabled(&mut self, enabled: bool) {
        #[cfg(feature = "profiling")]
        {
            self.state.enabled = enabled;
            self.state.snapshot.enabled = enabled;
        }
        #[cfg(not(feature = "profiling"))]
        {
            let _ = enabled;
        }
    }

    /// Clears all measurements and keeps the enabled flag.
    pub fn reset(&mut self) {
        #[cfg(feature = "profiling")]
        {
            let enabled = self.state.enabled;
            *self = Self::new(enabled);
        }
    }

    /// Current snapshot (empty defaults when compiled out).
    pub fn snapshot(&self) -> ProfileSnapshot {
        #[cfg(feature = "profiling")]
        {
            self.state.snapshot
        }
        #[cfg(not(feature = "profiling"))]
        {
            ProfileSnapshot {
                enabled: false,
                boot_ns: None,
                fs_mount_ns: None,
                model_discovery_ns: None,
                model_load_ns: None,
                model_load_bytes: None,
                storage_bytes_per_s: None,
                tokenization_ns: None,
                tokenization_tokens: None,
                prefill_ns: None,
                prefill_tokens: None,
                prompt_tok_s: None,
                ttft_ns: None,
                ttft_ms: None,
                decode_ns: None,
                decode_tokens: None,
                decode_tok_s: None,
                layer_ns: [0; MAX_PROFILED_LAYERS],
                layer_calls: [0; MAX_PROFILED_LAYERS],
                peak_heap_bytes: None,
                kv_cache_bytes: None,
                kv_cache_used_tokens: None,
                kv_cache_capacity_tokens: None,
                kv_cache_used_permille: None,
                alloc_failures: 0,
            }
        }
    }

    pub fn record_boot_ns(&mut self, ns: u64) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            self.state.snapshot.boot_ns = Some(ns);
        }
        #[cfg(not(feature = "profiling"))]
        let _ = ns;
    }

    pub fn record_fs_mount_ns(&mut self, ns: u64) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            self.state.snapshot.fs_mount_ns = Some(ns);
        }
        #[cfg(not(feature = "profiling"))]
        let _ = ns;
    }

    pub fn record_model_discovery_ns(&mut self, ns: u64) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            self.state.snapshot.model_discovery_ns = Some(ns);
        }
        #[cfg(not(feature = "profiling"))]
        let _ = ns;
    }

    /// Records model load duration and size; throughput is derived only when
    /// a separate storage read was recorded via [`Self::record_storage_read`].
    pub fn record_model_load(&mut self, bytes: u64, ns: u64) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            self.state.snapshot.model_load_ns = Some(ns);
            self.state.snapshot.model_load_bytes = Some(bytes);
        }
        #[cfg(not(feature = "profiling"))]
        let _ = (bytes, ns);
    }

    /// Records how long the storage read of `bytes` took and derives
    /// throughput. Zero duration yields `None` throughput (never infinite).
    pub fn record_storage_read(&mut self, bytes: u64, ns: u64) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            self.state.storage_read_ns = Some(ns);
            self.state.snapshot.storage_bytes_per_s = rate_u64(bytes, ns);
        }
        #[cfg(not(feature = "profiling"))]
        let _ = (bytes, ns);
    }

    pub fn record_tokenization(&mut self, tokens: u32, ns: u64) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            self.state.snapshot.tokenization_ns = Some(ns);
            self.state.snapshot.tokenization_tokens = Some(tokens);
        }
        #[cfg(not(feature = "profiling"))]
        let _ = (tokens, ns);
    }

    /// Adds one prompt-processing span (`tokens` tokens in `ns` nanoseconds).
    pub fn add_prefill(&mut self, tokens: u32, ns: u64) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            let s = &mut self.state.snapshot;
            let total_tokens = s.prefill_tokens.unwrap_or(0).saturating_add(tokens);
            let total_ns = s.prefill_ns.unwrap_or(0).saturating_add(ns);
            s.prefill_tokens = Some(total_tokens);
            s.prefill_ns = Some(total_ns);
            s.prompt_tok_s = rate_u64(u64::from(total_tokens), total_ns);
        }
        #[cfg(not(feature = "profiling"))]
        let _ = (tokens, ns);
    }

    pub fn record_ttft_ns(&mut self, ns: u64) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            self.state.snapshot.ttft_ns = Some(ns);
            self.state.snapshot.ttft_ms = Some(ns as f64 / 1_000_000.0);
        }
        #[cfg(not(feature = "profiling"))]
        let _ = ns;
    }

    /// Adds one decode span (`tokens` decoded in `ns` nanoseconds).
    pub fn add_decode(&mut self, tokens: u32, ns: u64) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            let s = &mut self.state.snapshot;
            let total_tokens = s.decode_tokens.unwrap_or(0).saturating_add(tokens);
            let total_ns = s.decode_ns.unwrap_or(0).saturating_add(ns);
            s.decode_tokens = Some(total_tokens);
            s.decode_ns = Some(total_ns);
            s.decode_tok_s = rate_u64(u64::from(total_tokens), total_ns);
        }
        #[cfg(not(feature = "profiling"))]
        let _ = (tokens, ns);
    }

    /// Hot path: aggregates one layer execution into its fixed bucket.
    /// Allocation-free and a single branch when disabled or compiled out.
    #[inline]
    pub fn record_layer_ns(&mut self, layer: usize, ns: u64) {
        #[cfg(feature = "profiling")]
        if self.state.enabled && layer < MAX_PROFILED_LAYERS {
            let s = &mut self.state.snapshot;
            s.layer_ns[layer] = s.layer_ns[layer].saturating_add(ns);
            s.layer_calls[layer] = s.layer_calls[layer].saturating_add(1);
        }
        #[cfg(not(feature = "profiling"))]
        let _ = (layer, ns);
    }

    pub fn record_peak_heap(&mut self, bytes: u64) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            self.state.snapshot.peak_heap_bytes = Some(bytes);
        }
        #[cfg(not(feature = "profiling"))]
        let _ = bytes;
    }

    pub fn record_kv_cache(&mut self, bytes: u64, used_tokens: u32, capacity_tokens: u32) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            let s = &mut self.state.snapshot;
            s.kv_cache_bytes = Some(bytes);
            s.kv_cache_used_tokens = Some(used_tokens);
            s.kv_cache_capacity_tokens = Some(capacity_tokens);
            s.kv_cache_used_permille = if capacity_tokens == 0 {
                None
            } else {
                Some(
                    ((u64::from(used_tokens) * 1000) / u64::from(capacity_tokens)).min(1000) as u32,
                )
            };
        }
        #[cfg(not(feature = "profiling"))]
        let _ = (bytes, used_tokens, capacity_tokens);
    }

    pub fn record_alloc_failures(&mut self, failures: u64) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            self.state.snapshot.alloc_failures = failures;
        }
        #[cfg(not(feature = "profiling"))]
        let _ = failures;
    }

    pub fn record_alloc_failure(&mut self) {
        #[cfg(feature = "profiling")]
        if self.state.enabled {
            self.state.snapshot.alloc_failures =
                self.state.snapshot.alloc_failures.saturating_add(1);
        }
    }
}

/// `count / ns` as per-second, `None` when undefined (zero count or span).
pub fn rate_u64(count: u64, ns: u64) -> Option<f64> {
    if count == 0 || ns == 0 {
        return None;
    }
    Some(count as f64 * 1_000_000_000.0 / ns as f64)
}

/// Times the transformer layers of one forward pass from the existing
/// [`inference_core::StepHook`] callback (`between_layers` is invoked before
/// each layer). The final bucket includes the work after the last layer hook
/// (final norm and output projection), because the hook is called before the
/// layer, not after it. No allocation; disabled profilers do no clock work if
/// callers check [`Profiler::is_enabled`].
#[derive(Debug)]
pub struct LayerTimer<'a> {
    profiler: &'a mut Profiler,
    last_ns: Option<u64>,
    pending_layer: usize,
}

impl<'a> LayerTimer<'a> {
    pub fn new(profiler: &'a mut Profiler) -> Self {
        Self {
            profiler,
            last_ns: None,
            pending_layer: 0,
        }
    }

    #[inline]
    pub fn is_enabled(&self) -> bool {
        self.profiler.is_enabled()
    }

    /// Records the duration of the previously pending layer and starts timing
    /// `layer` from `now_ns`.
    #[inline]
    pub fn before_layer(&mut self, layer: usize, now_ns: u64) {
        if !self.profiler.is_enabled() {
            return;
        }
        if let Some(last) = self.last_ns {
            self.profiler
                .record_layer_ns(self.pending_layer, now_ns.saturating_sub(last));
        }
        self.last_ns = Some(now_ns);
        self.pending_layer = layer;
    }

    /// Flushes the pending layer bucket at the end of a prefill/decode call.
    #[inline]
    pub fn finish(&mut self, now_ns: u64) {
        if !self.profiler.is_enabled() {
            self.last_ns = None;
            return;
        }
        if let Some(last) = self.last_ns {
            self.profiler
                .record_layer_ns(self.pending_layer, now_ns.saturating_sub(last));
        }
        self.last_ns = None;
    }

    #[inline]
    pub fn reset(&mut self) {
        self.last_ns = None;
    }
}

fn write_opt_u64(out: &mut impl core::fmt::Write, v: Option<u64>) -> core::fmt::Result {
    match v {
        Some(n) => write!(out, "{n}"),
        None => out.write_str("null"),
    }
}

fn write_opt_u32(out: &mut impl core::fmt::Write, v: Option<u32>) -> core::fmt::Result {
    match v {
        Some(n) => write!(out, "{n}"),
        None => out.write_str("null"),
    }
}

fn write_opt_f64(out: &mut impl core::fmt::Write, v: Option<f64>) -> core::fmt::Result {
    match v {
        Some(x) if x.is_finite() => {
            if x == 0.0 {
                out.write_str("0")
            } else {
                write!(out, "{x}")
            }
        }
        _ => out.write_str("null"),
    }
}

/// Writes the profile snapshot as one deterministic JSON object (fixed field
/// order, `null` for unmeasured values). `no_std`, no allocation.
pub fn write_profile_json(
    s: &ProfileSnapshot,
    out: &mut impl core::fmt::Write,
) -> core::fmt::Result {
    out.write_str("{\"enabled\":")?;
    out.write_str(if s.enabled { "true" } else { "false" })?;
    out.write_str(",\"compiled_in\":")?;
    out.write_str(if cfg!(feature = "profiling") {
        "true"
    } else {
        "false"
    })?;
    out.write_str(",\"boot_ns\":")?;
    write_opt_u64(out, s.boot_ns)?;
    out.write_str(",\"fs_mount_ns\":")?;
    write_opt_u64(out, s.fs_mount_ns)?;
    out.write_str(",\"model_discovery_ns\":")?;
    write_opt_u64(out, s.model_discovery_ns)?;
    out.write_str(",\"model_load_ns\":")?;
    write_opt_u64(out, s.model_load_ns)?;
    out.write_str(",\"model_load_bytes\":")?;
    write_opt_u64(out, s.model_load_bytes)?;
    out.write_str(",\"storage_bytes_per_s\":")?;
    write_opt_f64(out, s.storage_bytes_per_s)?;
    out.write_str(",\"tokenization_ns\":")?;
    write_opt_u64(out, s.tokenization_ns)?;
    out.write_str(",\"tokenization_tokens\":")?;
    write_opt_u32(out, s.tokenization_tokens)?;
    out.write_str(",\"prefill_ns\":")?;
    write_opt_u64(out, s.prefill_ns)?;
    out.write_str(",\"prefill_tokens\":")?;
    write_opt_u32(out, s.prefill_tokens)?;
    out.write_str(",\"prompt_tok_s\":")?;
    write_opt_f64(out, s.prompt_tok_s)?;
    out.write_str(",\"ttft_ns\":")?;
    write_opt_u64(out, s.ttft_ns)?;
    out.write_str(",\"ttft_ms\":")?;
    write_opt_f64(out, s.ttft_ms)?;
    out.write_str(",\"decode_ns\":")?;
    write_opt_u64(out, s.decode_ns)?;
    out.write_str(",\"decode_tokens\":")?;
    write_opt_u32(out, s.decode_tokens)?;
    out.write_str(",\"decode_tok_s\":")?;
    write_opt_f64(out, s.decode_tok_s)?;
    let n = s.layer_count();
    out.write_str(",\"layer_ns\":[")?;
    for (i, &v) in s.layer_ns.iter().enumerate().take(n) {
        if i > 0 {
            out.write_str(",")?;
        }
        write!(out, "{v}")?;
    }
    out.write_str("],\"layer_calls\":[")?;
    for (i, &v) in s.layer_calls.iter().enumerate().take(n) {
        if i > 0 {
            out.write_str(",")?;
        }
        write!(out, "{v}")?;
    }
    out.write_str("],\"peak_heap_bytes\":")?;
    write_opt_u64(out, s.peak_heap_bytes)?;
    out.write_str(",\"kv_cache_bytes\":")?;
    write_opt_u64(out, s.kv_cache_bytes)?;
    out.write_str(",\"kv_cache_used_tokens\":")?;
    write_opt_u32(out, s.kv_cache_used_tokens)?;
    out.write_str(",\"kv_cache_capacity_tokens\":")?;
    write_opt_u32(out, s.kv_cache_capacity_tokens)?;
    out.write_str(",\"kv_cache_used_permille\":")?;
    write_opt_u32(out, s.kv_cache_used_permille)?;
    out.write_str(",\"alloc_failures\":")?;
    write!(out, "{}", s.alloc_failures)?;
    out.write_str("}")
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::string::String;

    fn to_string(s: &ProfileSnapshot) -> String {
        let mut out = String::new();
        write_profile_json(s, &mut out).unwrap();
        out
    }

    #[test]
    fn disabled_profiler_records_nothing() {
        let mut p = Profiler::default();
        assert!(!p.is_enabled());
        p.record_boot_ns(10);
        p.record_fs_mount_ns(20);
        p.record_model_discovery_ns(30);
        p.record_model_load(100, 40);
        p.record_storage_read(100, 40);
        p.record_tokenization(5, 50);
        p.add_prefill(10, 1_000_000_000);
        p.record_ttft_ns(2_000_000_000);
        p.add_decode(4, 2_000_000_000);
        p.record_layer_ns(0, 123);
        p.record_peak_heap(999);
        p.record_kv_cache(1024, 3, 4);
        p.record_alloc_failure();
        let s = p.snapshot();
        assert!(!s.enabled);
        assert_eq!(s.boot_ns, None);
        assert_eq!(s.layer_count(), 0);
        assert_eq!(s.prompt_tok_s, None);
        assert_eq!(s.alloc_failures, 0);
        let text = to_string(&s);
        assert!(text.contains("\"enabled\":false"));
        assert!(text.contains("\"boot_ns\":null"));
        assert!(text.contains("\"layer_ns\":[]"));
    }

    #[cfg(feature = "profiling")]
    #[test]
    fn enabled_profiler_records_all_fields_and_rates() {
        let mut p = Profiler::new(true);
        assert!(p.is_enabled());
        p.record_boot_ns(5);
        p.record_fs_mount_ns(10);
        p.record_model_discovery_ns(15);
        p.record_model_load(1_000_000, 50_000_000);
        p.record_storage_read(1_000_000, 25_000_000);
        p.record_tokenization(32, 2_000_000);
        p.add_prefill(32, 50_000_000);
        p.record_ttft_ns(60_000_000);
        p.add_decode(15, 1_500_000_000);
        p.record_layer_ns(0, 100);
        p.record_layer_ns(0, 50);
        p.record_layer_ns(3, 7);
        p.record_peak_heap(4096);
        p.record_kv_cache(8192, 1, 4);
        p.record_alloc_failure();
        p.record_alloc_failure();
        let s = p.snapshot();
        assert!(s.enabled);
        assert_eq!(s.boot_ns, Some(5));
        assert_eq!(s.fs_mount_ns, Some(10));
        assert_eq!(s.model_discovery_ns, Some(15));
        assert_eq!(s.model_load_ns, Some(50_000_000));
        assert_eq!(s.model_load_bytes, Some(1_000_000));
        assert_eq!(s.storage_bytes_per_s, Some(40_000_000.0));
        assert_eq!(s.tokenization_ns, Some(2_000_000));
        assert_eq!(s.tokenization_tokens, Some(32));
        assert_eq!(s.prefill_tokens, Some(32));
        assert_eq!(s.prompt_tok_s, Some(640.0));
        assert_eq!(s.ttft_ns, Some(60_000_000));
        assert_eq!(s.ttft_ms, Some(60.0));
        assert_eq!(s.decode_tokens, Some(15));
        assert!((s.decode_tok_s.unwrap() - 10.0).abs() < 1e-9);
        assert_eq!(s.layer_ns[0], 150);
        assert_eq!(s.layer_calls[0], 2);
        assert_eq!(s.layer_ns[3], 7);
        assert_eq!(s.layer_calls[3], 1);
        assert_eq!(s.layer_count(), 4);
        assert_eq!(s.peak_heap_bytes, Some(4096));
        assert_eq!(s.kv_cache_bytes, Some(8192));
        assert_eq!(s.kv_cache_used_tokens, Some(1));
        assert_eq!(s.kv_cache_capacity_tokens, Some(4));
        assert_eq!(s.kv_cache_used_permille, Some(250));
        assert_eq!(s.alloc_failures, 2);

        let text = to_string(&s);
        assert!(text.starts_with("{\"enabled\":true,\"compiled_in\":true"));
        assert!(text.contains("\"storage_bytes_per_s\":40000000"));
        assert!(text.contains("\"layer_ns\":[150,0,0,7]"));
        assert!(text.contains("\"layer_calls\":[2,0,0,1]"));
        assert!(text.contains("\"alloc_failures\":2"));
    }

    #[cfg(feature = "profiling")]
    #[test]
    fn zero_spans_and_zero_capacity_never_invent_values() {
        let mut p = Profiler::new(true);
        p.add_prefill(0, 100);
        assert_eq!(p.snapshot().prompt_tok_s, None);
        let mut q = Profiler::new(true);
        q.add_prefill(10, 0);
        assert_eq!(q.snapshot().prompt_tok_s, None);
        q.add_decode(5, 0);
        assert_eq!(q.snapshot().decode_tok_s, None);
        p.record_storage_read(100, 0);
        assert_eq!(p.snapshot().storage_bytes_per_s, None);
        p.record_kv_cache(0, 0, 0);
        assert_eq!(p.snapshot().kv_cache_used_permille, None);
        let text = to_string(&p.snapshot());
        assert!(text.contains("\"prompt_tok_s\":null"));
        assert!(text.contains("\"decode_tok_s\":null"));
        assert!(text.contains("\"storage_bytes_per_s\":null"));
    }

    #[cfg(feature = "profiling")]
    #[test]
    fn layer_aggregation_is_bounded_and_saturating() {
        let mut p = Profiler::new(true);
        p.record_layer_ns(MAX_PROFILED_LAYERS, 123);
        p.record_layer_ns(usize::MAX, 123);
        assert_eq!(p.snapshot().layer_count(), 0);
        p.record_layer_ns(MAX_PROFILED_LAYERS - 1, u64::MAX);
        p.record_layer_ns(MAX_PROFILED_LAYERS - 1, 5);
        let s = p.snapshot();
        assert_eq!(s.layer_ns[MAX_PROFILED_LAYERS - 1], u64::MAX);
        assert_eq!(s.layer_calls[MAX_PROFILED_LAYERS - 1], 2);
        assert_eq!(s.layer_count(), MAX_PROFILED_LAYERS);
    }

    #[cfg(feature = "profiling")]
    #[test]
    fn runtime_disable_set_enable_and_reset() {
        let mut p = Profiler::new(true);
        p.record_boot_ns(100);
        p.set_enabled(false);
        assert!(!p.is_enabled());
        p.record_boot_ns(999);
        p.record_layer_ns(0, 10);
        assert_eq!(p.snapshot().boot_ns, Some(100));
        assert_eq!(p.snapshot().layer_count(), 0);
        p.set_enabled(true);
        p.record_boot_ns(200);
        assert_eq!(p.snapshot().boot_ns, Some(200));
        p.reset();
        assert!(p.is_enabled());
        assert_eq!(p.snapshot().boot_ns, None);
    }

    #[cfg(feature = "profiling")]
    #[test]
    fn layer_timer_attributes_inter_layer_deltas() {
        let mut p = Profiler::new(true);
        {
            let mut t = LayerTimer::new(&mut p);
            t.before_layer(0, 1_000);
            t.before_layer(1, 1_300); // layer 0 = 300
            t.before_layer(2, 1_500); // layer 1 = 200
            t.finish(1_900); // layer 2 = 400 (includes tail)
                             // Second forward pass accumulates into the same buckets.
            t.before_layer(0, 2_000);
            t.finish(2_100); // layer 0 += 100
        }
        let s = p.snapshot();
        assert_eq!(s.layer_ns[0], 400);
        assert_eq!(s.layer_calls[0], 2);
        assert_eq!(s.layer_ns[1], 200);
        assert_eq!(s.layer_ns[2], 400);
        assert_eq!(s.layer_count(), 3);
    }

    #[test]
    fn layer_timer_noops_when_disabled() {
        let mut p = Profiler::disabled();
        {
            let mut t = LayerTimer::new(&mut p);
            assert!(!t.is_enabled());
            t.before_layer(0, 1_000);
            t.finish(5_000);
        }
        assert_eq!(p.snapshot().layer_count(), 0);
    }

    #[test]
    fn json_escapes_nothing_and_is_deterministic() {
        let mut p = Profiler::new(true);
        let a = to_string(&p.snapshot());
        let b = to_string(&p.snapshot());
        assert_eq!(a, b);
        assert!(a.starts_with('{') && a.ends_with('}'));
        assert!(a.contains("\"alloc_failures\":0"));
        let _ = &mut p;
    }
}
