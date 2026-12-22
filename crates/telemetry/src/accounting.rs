//! Engine compute vs end-to-end vs render vs idle accounting.
//!
//! The engine (Agent D) reports measured spans for prefill, each decode step,
//! token availability and rendering; the UI (Agent A) feeds them in. All
//! definitions follow the frozen docs on [`crate::InferenceMetrics`]:
//!
//! * engine compute: `decode_tok_s` = decode steps / decode-step wall time.
//! * end-to-end: `e2e_tok_s` = inter-token intervals / wall time between the
//!   first and last generated token (includes render and idle gaps).
//! * rendering: `render_ms_per_token` = measured render time / generated tokens.
//! * idle: total generation wall time minus measured prefill, decode and render
//!   time (saturating at zero).
//!
//! Everything is bounded and allocation-free (`no_std`).

use crate::ring::Ring;
use crate::InferenceMetrics;

/// Bounded number of inter-token latency samples kept for p50/p95. When a
/// generation exceeds this, percentiles cover the most recent `ITL_HISTORY`.
pub const ITL_HISTORY: usize = 256;

/// Per-generation timing accumulator.
#[derive(Clone, Debug, Default)]
pub struct TurnAccounting {
    start_ns: Option<u64>,
    prompt_tokens: u32,
    prefill_ns: u64,
    decode_steps: u32,
    decode_ns: u64,
    render_ns: u64,
    render_records: u32,
    generated_tokens: u32,
    first_token_ns: Option<u64>,
    last_token_ns: Option<u64>,
    intervals: u32,
    itl_ns: Ring<u64, ITL_HISTORY>,
    finish_ns: Option<u64>,
}

impl TurnAccounting {
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears every measurement (new generation or explicit reset).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Starts a generation window at the request-submit instant.
    pub fn begin(&mut self, now_ns: u64) {
        self.reset();
        self.start_ns = Some(now_ns);
    }

    /// Adds one measured prefill span (`tokens` prompt tokens processed).
    pub fn record_prefill(&mut self, tokens: u32, ns: u64) {
        self.prompt_tokens = self.prompt_tokens.saturating_add(tokens);
        self.prefill_ns = self.prefill_ns.saturating_add(ns);
    }

    /// Adds one measured decode-step span (the time inside `Session::decode`).
    pub fn record_decode(&mut self, ns: u64) {
        self.decode_steps = self.decode_steps.saturating_add(1);
        self.decode_ns = self.decode_ns.saturating_add(ns);
    }

    /// Marks one generated token becoming available at `now_ns`.
    pub fn record_token(&mut self, now_ns: u64) {
        self.generated_tokens = self.generated_tokens.saturating_add(1);
        match self.first_token_ns {
            None => self.first_token_ns = Some(now_ns),
            Some(_) => {
                if let Some(prev) = self.last_token_ns {
                    let dt = now_ns.saturating_sub(prev);
                    self.itl_ns.push(dt);
                    self.intervals = self.intervals.saturating_add(1);
                }
            }
        }
        self.last_token_ns = Some(now_ns);
    }

    /// Adds one measured rendering span (e.g. one token's dirty render).
    pub fn record_render(&mut self, ns: u64) {
        self.render_ns = self.render_ns.saturating_add(ns);
        self.render_records = self.render_records.saturating_add(1);
    }

    /// Closes the generation window (after the final render).
    pub fn finish(&mut self, now_ns: u64) {
        self.finish_ns = Some(now_ns);
    }

    /// Fills the timing-derived fields of `out`; context/worker fields that
    /// the caller owns are left untouched. Values without a non-zero measured
    /// span stay `None` (`N/A`).
    pub fn fill_metrics(&self, out: &mut InferenceMetrics) {
        out.prefill_tok_s = rate(self.prompt_tokens, self.prefill_ns);
        out.decode_tok_s = rate(self.decode_steps, self.decode_ns);
        let e2e_span = match (self.first_token_ns, self.last_token_ns) {
            (Some(first), Some(last)) => last.saturating_sub(first),
            _ => 0,
        };
        out.e2e_tok_s = rate(self.intervals, e2e_span);
        out.ttft_ms = match (self.start_ns, self.first_token_ns) {
            (Some(start), Some(first)) => {
                let dt = first.saturating_sub(start);
                (dt > 0).then(|| ns_to_ms(dt))
            }
            _ => None,
        };
        out.itl_p50_ms = self.itl_ns.percentile_nearest_rank(50).map(ns_to_ms);
        out.itl_p95_ms = self.itl_ns.percentile_nearest_rank(95).map(ns_to_ms);
        out.render_ms_per_token = if self.render_records > 0 && self.generated_tokens > 0 {
            Some(self.render_ns as f32 / 1_000_000.0 / self.generated_tokens as f32)
        } else {
            None
        };
        out.idle_ms = self.idle_ms();
        out.generated_tokens = self.generated_tokens;
    }

    /// Measured idle time in the generation window, `None` until `finish`.
    pub fn idle_ms(&self) -> Option<f32> {
        let start = self.start_ns?;
        let finish = self.finish_ns?;
        let window = finish.saturating_sub(start);
        let accounted = self
            .prefill_ns
            .saturating_add(self.decode_ns)
            .saturating_add(self.render_ns);
        let idle = window.saturating_sub(accounted);
        Some(ns_to_ms(idle))
    }

    pub fn generated_tokens(&self) -> u32 {
        self.generated_tokens
    }

    pub fn prompt_tokens(&self) -> u32 {
        self.prompt_tokens
    }

    pub fn samples(&self) -> usize {
        self.itl_ns.len()
    }
}

fn ns_to_ms(ns: u64) -> f32 {
    ns as f32 / 1_000_000.0
}

fn rate(count: u32, elapsed_ns: u64) -> Option<f32> {
    if count == 0 || elapsed_ns == 0 {
        return None;
    }
    Some((count as f64 / (elapsed_ns as f64 / 1_000_000_000.0)) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_compute_e2e_render_and_idle_separately() {
        let mut a = TurnAccounting::new();
        // Request starts at 100 ms.
        a.begin(100_000_000);
        // Prefill 4 tokens in 20 ms => 200 tok/s.
        a.record_prefill(4, 20_000_000);
        // First token available at 130 ms (TTFT 30 ms) after 30 ms decode.
        a.record_decode(30_000_000);
        a.record_token(130_000_000);
        // Render the first token for 2 ms.
        a.record_render(2_000_000);
        // Second decode step 30 ms, second token at 160 ms (ITL 30 ms).
        a.record_decode(30_000_000);
        a.record_token(160_000_000);
        a.record_render(2_000_000);
        a.finish(180_000_000);

        let mut m = InferenceMetrics {
            context_used: 7,
            context_limit: 128,
            active_workers: 3,
            ..Default::default()
        };
        a.fill_metrics(&mut m);

        // Caller-owned fields are untouched.
        assert_eq!(m.context_used, 7);
        assert_eq!(m.context_limit, 128);
        assert_eq!(m.active_workers, 3);

        assert_eq!(m.prefill_tok_s, Some(200.0));
        // Engine decode: 2 steps over 60 ms => 33.33 tok/s (not e2e).
        assert!((m.decode_tok_s.unwrap() - 2.0 / 0.060).abs() < 0.01);
        // E2E: 1 inter-token interval over 30 ms => 33.33 tok/s.
        assert!((m.e2e_tok_s.unwrap() - 1.0 / 0.030).abs() < 0.01);
        assert_eq!(m.ttft_ms, Some(30.0));
        assert_eq!(m.itl_p50_ms, Some(30.0));
        assert_eq!(m.itl_p95_ms, Some(30.0));
        assert_eq!(m.render_ms_per_token, Some(2.0));
        // Window 80 ms - prefill 20 - decode 60 - render 4 = -4 -> saturates 0.
        assert_eq!(m.idle_ms, Some(0.0));
        assert_eq!(m.generated_tokens, 2);
    }

    #[test]
    fn idle_includes_gaps_between_decode_and_render() {
        let mut a = TurnAccounting::new();
        a.begin(0);
        a.record_prefill(2, 5_000_000);
        a.record_decode(10_000_000);
        a.record_token(20_000_000); // includes 5 ms sampling gap before token 1
        a.record_render(1_000_000);
        a.record_decode(10_000_000);
        a.record_token(40_000_000); // 10 ms decode + 10 ms idle gap
        a.record_render(1_000_000);
        a.finish(50_000_000);
        let mut m = InferenceMetrics::default();
        a.fill_metrics(&mut m);
        // window 50 ms - prefill 5 - decode 20 - render 2 = 23 ms idle.
        assert_eq!(m.idle_ms, Some(23.0));
    }

    #[test]
    fn metrics_stay_na_without_measured_spans() {
        let mut a = TurnAccounting::new();
        a.begin(1_000);
        let mut m = InferenceMetrics::default();
        a.fill_metrics(&mut m);
        assert_eq!(m.prefill_tok_s, None);
        assert_eq!(m.decode_tok_s, None);
        assert_eq!(m.e2e_tok_s, None);
        assert_eq!(m.ttft_ms, None);
        assert_eq!(m.itl_p50_ms, None);
        assert_eq!(m.itl_p95_ms, None);
        assert_eq!(m.render_ms_per_token, None);
        assert_eq!(m.idle_ms, None);
        assert_eq!(m.generated_tokens, 0);

        // Single token: no inter-token latency / e2e throughput.
        a.record_token(1_500);
        a.finish(2_000);
        let mut m2 = InferenceMetrics::default();
        a.fill_metrics(&mut m2);
        assert_eq!(m2.ttft_ms, Some(0.0005));
        assert_eq!(m2.itl_p50_ms, None);
        assert_eq!(m2.e2e_tok_s, None);
        // Idle measured even with zero work spans.
        assert_eq!(m2.idle_ms, Some(0.001));
    }

    #[test]
    fn itl_percentiles_are_nearest_rank_and_bounded() {
        let mut a = TurnAccounting::default();
        a.begin(0);
        // 100 intervals: 1 ms .. 100 ms.
        let mut now = 0u64;
        a.record_token(now);
        for i in 1..=100u64 {
            now = now.saturating_add(i * 1_000_000);
            a.record_token(now);
        }
        let mut m = InferenceMetrics::default();
        a.fill_metrics(&mut m);
        // p50 of 1..=100 nearest-rank == 50 ms, p95 == 95 ms.
        assert_eq!(m.itl_p50_ms, Some(50.0));
        assert_eq!(m.itl_p95_ms, Some(95.0));
        assert_eq!(a.samples(), 100);

        // More than ITL_HISTORY intervals: ring keeps the most recent ones.
        let mut b = TurnAccounting::default();
        b.begin(0);
        let mut t = 0u64;
        b.record_token(t);
        for _ in 0..(ITL_HISTORY + 50) {
            t += 1_000_000;
            b.record_token(t);
        }
        assert_eq!(b.samples(), ITL_HISTORY);
        assert_eq!(b.generated_tokens(), (ITL_HISTORY + 51) as u32);
        let mut mb = InferenceMetrics::default();
        b.fill_metrics(&mut mb);
        assert_eq!(mb.itl_p50_ms, Some(1.0));
        // E2E keeps using all intervals, not just the ring window.
        let expected = (ITL_HISTORY + 50) as f64 / (t as f64 / 1e9);
        assert!((mb.e2e_tok_s.unwrap() as f64 - expected).abs() < 0.01);
    }

    #[test]
    fn extreme_values_do_not_overflow_or_panic() {
        let mut a = TurnAccounting::default();
        a.begin(0);
        a.record_prefill(u32::MAX, u64::MAX);
        a.record_decode(u64::MAX);
        a.record_decode(u64::MAX);
        a.record_token(u64::MAX);
        a.record_token(u64::MAX);
        a.record_render(u64::MAX);
        a.record_render(u64::MAX);
        a.finish(u64::MAX);
        let mut m = InferenceMetrics::default();
        a.fill_metrics(&mut m);
        assert!(m.prefill_tok_s.is_some());
        assert!(m.decode_tok_s.is_some());
        // Zero elapsed span -> throughput unavailable, never infinite.
        assert_eq!(m.e2e_tok_s, None);
        assert_eq!(m.itl_p50_ms, Some(0.0));
        assert_eq!(m.render_ms_per_token, Some(u64::MAX as f32 / 2.0 / 1e6));
        assert_eq!(m.idle_ms, Some(0.0));
    }
}
