//! Engine contract driven by the TUI, plus the `CoreEngine` adapter over the
//! frozen `inference-core` / `tokenizer` / `sampler` APIs.
//! OWNER: Agent B.

use alloc::string::String;
use alloc::vec::Vec;
use compute::Backend;
use inference_core::chat::{self, ChatTemplate, ThinkingHistory};
pub use inference_core::conversation::CancelOutcome;
use inference_core::conversation::{Conversation, Recovery};
use inference_core::sampler::SamplerConfig;
use inference_core::{InferenceError, Model, NoHook, Sampler, Session, SessionOptions};
use platform_api::{Clock, WorkerPool, WorkerStat};
#[cfg(test)]
use tokenizer::TokenizerError;
use tokenizer::{Tokenizer, Utf8Stream};

/// Error reported by an [`Engine`] implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineError {
    Busy,
    EmptyInput,
    ContextExhausted,
    Cancelled,
    LoadFailed(&'static str),
    StartFailed(&'static str),
    StepFailed(&'static str),
}

impl EngineError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::Busy => "engine busy",
            Self::EmptyInput => "empty prompt",
            Self::ContextExhausted => "context exhausted",
            Self::Cancelled => "cancelled",
            Self::LoadFailed(what) => what,
            Self::StartFailed(what) => what,
            Self::StepFailed(what) => what,
        }
    }
}

/// Result of one bounded [`Engine::step`] call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineStep {
    /// Nothing to do (no generation active).
    Idle,
    /// One bounded unit completed without emitting text (prefill chunk or a
    /// token that produced no complete UTF-8 yet).
    Progress,
    /// A piece of UTF-8 text for the generated token stream.
    Token(String),
    /// Generation finished normally (EOS or output limit).
    Done,
    /// Generation failed or was cancelled.
    Error(EngineError),
}

/// Engine telemetry surfaced by the screens. Unavailable values are `None`
/// and rendered as "N/A".
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EngineStats {
    pub ttft_ms: Option<f32>,
    pub prefill_tok_s: Option<f32>,
    pub decode_tok_s: Option<f32>,
    pub context_used: usize,
    pub context_limit: usize,
    pub engine_memory_bytes: Option<u64>,
    pub kv_cache_bytes: Option<u64>,
    pub scratch_bytes: Option<u64>,
    pub weight_bytes: Option<u64>,
    pub generated_tokens: usize,
}

/// Text generation engine driven cooperatively by [`crate::app::App::tick`].
///
/// PHASE 14 FROZEN CONTRACT (orchestrator; Agent D implements `CoreEngine`).
///
/// Conversation semantics:
/// * `start` appends one **user turn** to the current conversation, formatted
///   with the model's chat template ([`Engine::chat_template`]), then
///   generates the assistant turn. The KV cache of earlier turns is reused;
///   only the newly required template tokens are prefilled. Models without a
///   chat template (e.g. TinyStories) continue the raw text stream.
/// * `reset` explicitly starts a new conversation (clears the KV cache).
///   Nothing else may silently discard conversation history.
/// * `cancel` during prefill rolls the uncommitted user turn back; during
///   decode it commits the partial assistant turn (keeps the text the user
///   already sees, appends the template end-of-turn token) and reports the
///   outcome through [`Engine::last_cancel_outcome`]. Either way the session
///   stays at a consistent committed boundary.
/// * Context exhaustion ends the turn with `EngineError::ContextExhausted`
///   and leaves the session consistent; the UI offers `reset`.
///
/// `step` must perform at most one bounded unit of work. `now_ns` is the
/// monotonic clock value supplied by the platform so implementations can
/// compute TTFT and token rates.
pub trait Engine {
    fn start(&mut self, prompt: &str, now_ns: u64) -> Result<(), EngineError>;
    fn step(&mut self, now_ns: u64) -> EngineStep;
    fn cancel(&mut self);
    fn reset(&mut self);
    fn stats(&self) -> EngineStats;

    /// Outcome of the most recent [`Engine::cancel`] for the current turn,
    /// or `None` if none happened. The default implementation reports none.
    fn last_cancel_outcome(&self) -> Option<CancelOutcome> {
        None
    }

    /// Updates sampling parameters for subsequent generations. The default
    /// implementation ignores the request.
    fn set_sampler(&mut self, _config: &SamplerConfig) {}

    /// Backends this engine can switch between (display names).
    fn backends(&self) -> &[&'static str] {
        &[]
    }

    /// The configuration the engine is **actually** using right now. The UI
    /// must display this, never a pending/unapplied value.
    fn config(&self) -> Option<EngineConfig> {
        None
    }

    /// Transactionally applies `next`. On success the engine uses `next`
    /// from the next turn on. On any error the previous working session and
    /// configuration remain active and unchanged.
    fn reconfigure(&mut self, _next: &EngineConfig) -> Result<ReconfigOutcome, ReconfigError> {
        Err(ReconfigError::Unsupported)
    }

    /// Name of the chat template in use ("raw" when the model has none).
    fn chat_template(&self) -> &'static str {
        "raw"
    }

    /// True when the model has a reasoning ("thinking") chat mode
    /// (Qwen3.5). The default engine has none.
    fn supports_thinking(&self) -> bool {
        false
    }

    /// Enables or disables thinking mode from the next turn on; ignored
    /// when [`Engine::supports_thinking`] is false.
    fn set_thinking(&mut self, _on: bool) {}

    /// History policy for thinking models from the next turn on (Phase 20
    /// D3); ignored when [`Engine::supports_thinking`] is false.
    fn set_thinking_history(&mut self, _policy: ThinkingHistory) {}

    /// Tokens re-prefilled to replay a template-rendered history at the
    /// start of the current or last turn (0 without a replay).
    fn last_replay_tokens(&self) -> usize {
        0
    }

    /// True (once) when the engine had to drop the whole conversation from
    /// the model's memory (a recurrent model cannot rewind a discarded
    /// turn). The UI must tell the user: earlier turns stay on screen but
    /// are no longer in the model's context.
    fn take_history_reset(&mut self) -> bool {
        false
    }

    /// Reply token limit of the current or last turn, if it differs from
    /// the configured `max_new_tokens` (thinking turns get a larger one).
    fn turn_limit(&self) -> Option<usize> {
        None
    }

    /// Fills measured inference metrics (shared `telemetry` definitions).
    fn metrics(&self, _out: &mut telemetry::InferenceMetrics) {}
}

/// Runtime engine configuration. Every field is applied by
/// [`Engine::reconfigure`]; the UI never shows a value the engine isn't using.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineConfig {
    pub context_len: usize,
    pub max_new_tokens: usize,
    pub workers: usize,
    /// Index into [`Engine::backends`].
    pub backend: usize,
    pub sampler: SamplerConfig,
}

/// What a successful reconfiguration did to the conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconfigOutcome {
    /// Applied in place; conversation and KV cache untouched.
    Applied,
    /// The session was rebuilt; `history_restored` says whether the
    /// conversation was re-prefilled into the new session (it is never
    /// dropped silently: if it could not be kept, the call must fail with
    /// `ReconfigError::WouldDiscardHistory` unless the UI confirmed a reset).
    SessionRebuilt { history_restored: bool },
}

/// Why a reconfiguration was rejected. The old session stays active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconfigError {
    Unsupported,
    /// Generation in progress.
    Busy,
    /// Invalid value or combination, with a short reason.
    Invalid(&'static str),
    /// Exceeds the model's limits (e.g. context > model context length).
    ExceedsModelLimit(&'static str),
    /// The replacement session could not be allocated.
    OutOfMemory,
    /// The new context cannot hold the current conversation; resetting the
    /// conversation is required (needs explicit user confirmation).
    WouldDiscardHistory,
}

impl ReconfigError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::Unsupported => "not supported by this engine",
            Self::Busy => "busy: stop generation first",
            Self::Invalid(why) | Self::ExceedsModelLimit(why) => why,
            Self::OutOfMemory => "not enough memory; previous session kept",
            Self::WouldDiscardHistory => "conversation does not fit; reset required",
        }
    }
}

#[cfg(test)]
fn map_tokenizer_error(err: TokenizerError) -> EngineError {
    EngineError::LoadFailed(match err {
        TokenizerError::MissingVocab => "tokenizer: missing vocab",
        TokenizerError::UnsupportedModel => "tokenizer: unsupported model",
        TokenizerError::BadVocab => "tokenizer: bad vocab",
        TokenizerError::TooManyTokens => "tokenizer: too many tokens",
    })
}

fn map_inference_error(err: InferenceError) -> EngineError {
    match err {
        InferenceError::Cancelled => EngineError::Cancelled,
        InferenceError::EmptyInput => EngineError::EmptyInput,
        InferenceError::ContextExhausted => EngineError::ContextExhausted,
        InferenceError::OutOfMemoryBudget { .. } => EngineError::StartFailed("out of memory"),
        InferenceError::AllocFailed => EngineError::StartFailed("allocation failed"),
        InferenceError::TokenOutOfRange(_) => EngineError::StepFailed("token out of range"),
        InferenceError::Model(_) => EngineError::LoadFailed("model error"),
        InferenceError::Accelerator(_) => EngineError::StepFailed("accelerator failure"),
    }
}

/// Bounded prefill chunk size (tokens per engine step).
pub const PREFILL_CHUNK_TOKENS: usize = 32;

/// Minimum reply budget of a thinking turn (Qwen3.5), bounded by half the
/// context; matches the kernel's `bmllm.think_reply` default.
pub const THINKING_MIN_REPLY: usize = 1024;

enum CoreState {
    Idle,
    Prefilling,
    Decoding,
}

/// Upper bound on retained inter-token latency samples (bounded ring).
const ITL_RING_LEN: usize = 256;

/// Wall-clock timing for one generation, updated only from measured spans.
///
/// All rates/TTFT/ITL stay `None` until a non-zero span has actually been
/// observed with the platform [`Clock`] (rendered as `N/A`).
#[derive(Clone, Copy, Debug)]
struct CoreTiming {
    start_ns: Option<u64>,
    prompt_tokens: usize,
    prefill_ns: u64,
    decode_steps: usize,
    decode_ns: u64,
    ttft_checked: bool,
    ttft_ms: Option<f32>,
    prefill_tok_s: Option<f32>,
    decode_tok_s: Option<f32>,
    /// Ring of measured inter-token latencies in nanoseconds.
    itl: [u64; ITL_RING_LEN],
    itl_len: usize,
    itl_next: usize,
}

impl Default for CoreTiming {
    fn default() -> Self {
        Self {
            start_ns: None,
            prompt_tokens: 0,
            prefill_ns: 0,
            decode_steps: 0,
            decode_ns: 0,
            ttft_checked: false,
            ttft_ms: None,
            prefill_tok_s: None,
            decode_tok_s: None,
            itl: [0; ITL_RING_LEN],
            itl_len: 0,
            itl_next: 0,
        }
    }
}

impl CoreTiming {
    fn reset(&mut self) {
        *self = Self::default();
    }

    /// Records the submit instant with the platform clock.
    fn begin<C: Clock>(&mut self, clock: &C) {
        self.reset();
        self.start_ns = Some(clock.now_ns());
    }

    fn set_prompt_tokens(&mut self, prompt_tokens: usize) {
        self.prompt_tokens = prompt_tokens;
    }

    fn record_prefill(&mut self, dt_ns: u64) {
        self.prefill_ns = self.prefill_ns.saturating_add(dt_ns);
    }

    fn finish_prefill(&mut self) {
        self.prefill_tok_s = rate(self.prompt_tokens, self.prefill_ns);
    }

    fn record_decode(&mut self, dt_ns: u64) {
        self.decode_steps = self.decode_steps.saturating_add(1);
        self.decode_ns = self.decode_ns.saturating_add(dt_ns);
        self.decode_tok_s = rate(self.decode_steps, self.decode_ns);
    }

    fn record_itl(&mut self, dt_ns: u64) {
        if dt_ns == 0 {
            return;
        }
        self.itl[self.itl_next] = dt_ns;
        self.itl_next = (self.itl_next + 1) % ITL_RING_LEN;
        if self.itl_len < ITL_RING_LEN {
            self.itl_len += 1;
        }
    }

    /// Nearest-rank percentile (`num`/`den`) of the measured ITL ring.
    fn itl_percentile_ms(&self, num: usize, den: usize) -> Option<f32> {
        if self.itl_len == 0 {
            return None;
        }
        let mut sorted = [0u64; ITL_RING_LEN];
        sorted[..self.itl_len].copy_from_slice(&self.itl[..self.itl_len]);
        let values = &mut sorted[..self.itl_len];
        values.sort_unstable();
        let rank = (self.itl_len * num).div_ceil(den);
        let idx = rank.saturating_sub(1).min(self.itl_len - 1);
        Some(values[idx] as f32 / 1_000_000.0)
    }

    /// Records TTFT once, at the first token text actually emitted.
    fn note_emitted_token(&mut self, now_ns: u64) {
        if self.ttft_checked {
            return;
        }
        self.ttft_checked = true;
        if let Some(start) = self.start_ns {
            let elapsed = now_ns.saturating_sub(start);
            if elapsed > 0 {
                self.ttft_ms = Some(elapsed as f32 / 1_000_000.0);
            }
        }
    }
}

fn rate(tokens: usize, elapsed_ns: u64) -> Option<f32> {
    if tokens == 0 || elapsed_ns == 0 {
        return None;
    }
    let secs = elapsed_ns as f64 / 1_000_000_000.0;
    Some((tokens as f64 / secs) as f32)
}

/// Worker pool view limited to at most `limit` concurrent tasks. The
/// underlying platform pool still owns the threads, but `workers()` reports
/// the effective count and `run` never submits more tasks than the limit.
/// Shared by the chat engine and the benchmark runner (one implementation).
pub(crate) struct LimitedPool<'a> {
    inner: &'a dyn WorkerPool,
    limit: usize,
}

impl<'a> LimitedPool<'a> {
    pub(crate) fn new(inner: &'a dyn WorkerPool, limit: usize) -> Self {
        let max = inner.workers().max(1);
        Self {
            inner,
            limit: limit.clamp(1, max),
        }
    }
}

impl WorkerPool for LimitedPool<'_> {
    fn workers(&self) -> usize {
        self.limit.min(self.inner.workers().max(1)).max(1)
    }

    /// Honours the `WorkerPool` contract (`f(i)` exactly once for every
    /// `i in 0..n_tasks`) while using at most `workers()` concurrent
    /// executors, which claim indices dynamically from a shared counter so
    /// executors on faster cores run more of them (big.LITTLE balance).
    fn run(&self, n_tasks: usize, f: &(dyn Fn(usize) + Sync)) {
        let k = n_tasks.min(self.workers());
        if k == 0 {
            return;
        }
        if k == 1 {
            // A single executor: run on the caller without waking (or
            // joining) any other worker of the shared pool (audit H14-9).
            for i in 0..n_tasks {
                f(i);
            }
            return;
        }
        if k == n_tasks {
            self.inner.run(n_tasks, f);
            return;
        }
        let next = core::sync::atomic::AtomicUsize::new(0);
        self.inner.run(k, &|_| loop {
            let i = next.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
            if i >= n_tasks {
                break;
            }
            f(i);
        });
    }

    /// Forwards to the inner pool when the chunk count is within the limit
    /// (so concurrency never exceeds `workers()`); otherwise runs serially.
    fn run_chunked(
        &self,
        data: &mut [f32],
        chunk_len: usize,
        f: &(dyn Fn(usize, &mut [f32]) + Sync),
    ) {
        assert!(chunk_len > 0, "run_chunked: chunk_len must be > 0");
        let n = data.len() / chunk_len;
        if n > 1 && n <= self.workers() && self.workers() > 1 {
            self.inner.run_chunked(data, chunk_len, f);
            return;
        }
        for (i, chunk) in data.chunks_exact_mut(chunk_len).enumerate() {
            f(i, chunk);
        }
    }

    fn worker_stats(&self, out: &mut [WorkerStat]) -> usize {
        self.inner.worker_stats(out)
    }

    fn reset_worker_stats(&self) {
        self.inner.reset_worker_stats();
    }

    fn inline_work_threshold(&self) -> u64 {
        self.inner.inline_work_threshold()
    }
}

/// Adapter implementing [`Engine`] on top of the inference/tokenizer crates.
///
/// The caller/platform owns the loaded [`Model`] (borrowed from `'static`
/// model bytes, e.g. a boot-time embedded or memory-mapped GGUF image), the
/// [`Tokenizer`] and the platform [`Clock`]; `CoreEngine` leaks no memory and
/// borrows the model for `'static`.
///
/// Conversations are backed by [`inference_core::conversation::Conversation`]:
/// `start` appends one formatted user turn and reuses the KV cache of earlier
/// turns; `reset` starts a new conversation. `cancel` during prefill removes
/// the uncommitted user turn, while a cancel during decode commits the visible
/// partial assistant turn plus the template's end-of-turn token; the result is
/// reported by [`Engine::last_cancel_outcome`]. Statistics are measured with
/// the supplied clock around prefill/decode calls and token emission, and stay
/// `None` (`N/A`) until a real non-zero span is observed.
pub struct CoreEngine<C: Clock> {
    model: &'static Model<'static>,
    tokenizer: Tokenizer,
    backend_impls: Vec<&'static dyn Backend>,
    backend_names: Vec<&'static str>,
    base_pool: &'static dyn WorkerPool,
    pool: LimitedPool<'static>,
    clock: C,
    model_max_seq_len: usize,
    max_bytes: u64,
    /// Measured largest contiguous free block for the admission gate when the
    /// caller/platform supplies one; `None` leaves budget-only admission.
    largest_free_block: Option<u64>,
    /// Live provider for the largest contiguous free block, consulted at each
    /// reconfigure admission so a long-lived engine never uses a stale value.
    largest_free_block_fn: Option<fn() -> u64>,
    /// Last contiguous-admission refusal raised while building/reconfiguring
    /// the session, for diagnostics and tests.
    last_admission_refusal: Option<inference_core::memory::SessionAdmissionRefusal>,
    config: EngineConfig,
    template: ChatTemplate,
    /// Qwen3.5 turns (ChatML + think block, no BOS).
    qwen35: bool,
    /// Qwen3.5 thinking mode for the next turn (`set_thinking`).
    thinking: bool,
    /// Reasoning/answer phase of the current turn.
    think_split: chat::ThinkSplit,
    /// Whether the current (or last) turn was started in thinking mode;
    /// set by `start`, kept after the turn so `turn_limit` stays accurate.
    turn_thinking: bool,
    /// Set when the conversation had to be dropped from the model state;
    /// read once through `Engine::take_history_reset`.
    history_reset: bool,
    /// User text and answer text (reasoning excluded) of the current turn,
    /// recorded as a template-rendered turn on commit (Phase 20 D3).
    turn_prompt: String,
    turn_answer: String,
    end_turn: Option<u32>,
    conv: Conversation<'static, 'static, 'static, 'static>,
    state: CoreState,
    /// Formatted user-turn tokens + sampled tokens of the current turn.
    turn_tokens: Vec<u32>,
    turn_last_sampled: Option<u32>,
    turn_sampled: usize,
    /// Generated content tokens in the current turn (enforces the limit).
    turn_generated: usize,
    /// Committed conversation tokens in KV order (replayed on reconfigure).
    history: Vec<u32>,
    utf8: Utf8Stream,
    generated_tokens: usize,
    last_cancel: Option<CancelOutcome>,
    timing: CoreTiming,
    weight_bytes: u64,
}

impl<C: Clock> core::fmt::Debug for CoreEngine<C> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("CoreEngine")
            .field("context_used", &self.conv.position())
            .field("history_tokens", &self.history.len())
            .field("generated_tokens", &self.generated_tokens)
            .field("weight_bytes", &self.weight_bytes)
            .finish_non_exhaustive()
    }
}

fn validate_sampler(config: &SamplerConfig, _vocab: usize) -> Result<(), ReconfigError> {
    if !config.temperature.is_finite() || config.temperature < 0.0 {
        return Err(ReconfigError::Invalid(
            "temperature must be finite and >= 0",
        ));
    }
    if !config.top_p.is_finite() || config.top_p <= 0.0 || config.top_p > 1.0 {
        return Err(ReconfigError::Invalid("top_p must be in (0, 1]"));
    }
    Ok(())
}

impl<C: Clock> CoreEngine<C> {
    /// Builds a `CoreEngine` from a platform-owned, `'static` loaded model and
    /// tokenizer, in a fresh conversation. `chat_template` is the model's
    /// `tokenizer.chat_template` metadata string (`None` for raw models);
    /// [`Self::with_template_override`] can replace it explicitly.
    /// `max_new_tokens` bounds one assistant turn (`1..=context_len`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        model: &'static Model<'static>,
        tokenizer: Tokenizer,
        backends: &[&'static dyn Backend],
        backend_index: usize,
        pool: &'static dyn WorkerPool,
        session_opts: SessionOptions,
        sampler_config: SamplerConfig,
        chat_template: Option<&str>,
        max_new_tokens: usize,
        clock: C,
    ) -> Result<Self, EngineError> {
        let Some(&backend) = backends.get(backend_index) else {
            return Err(EngineError::LoadFailed("no such backend"));
        };
        if backends.is_empty() {
            return Err(EngineError::LoadFailed("no backends configured"));
        }
        if session_opts.context_len == 0 {
            return Err(EngineError::LoadFailed("context_len must be > 0"));
        }
        if max_new_tokens == 0 || max_new_tokens > session_opts.context_len {
            return Err(EngineError::LoadFailed(
                "max_new_tokens must be in 1..=context_len",
            ));
        }
        validate_sampler(&sampler_config, model.config.vocab_size)
            .map_err(|_| EngineError::LoadFailed("invalid sampler config"))?;
        let weight_bytes = model.weight_bytes();
        // Contract-8 gate: plan every session buffer and admit the sequence
        // against the configured budget before allocating session state.
        let plan = Session::plan(model, &session_opts).map_err(map_inference_error)?;
        if inference_core::memory::admit_session_plan(&plan, Some(session_opts.max_bytes), None)
            .is_err()
        {
            return Err(EngineError::StartFailed("out of memory"));
        }
        let session = Session::new(model, session_opts).map_err(map_inference_error)?;
        let qwen35 = chat::detect_qwen35(model.is_qwen35(), chat_template);
        let template = if qwen35 {
            ChatTemplate::ChatMl
        } else {
            ChatTemplate::detect(chat_template)
        };
        let end_turn = chat::end_of_turn_token(template, &tokenizer);
        let think_split = chat::ThinkSplit::new(&tokenizer, false);
        let sampler = Sampler::new(sampler_config, model.config.vocab_size);
        let mut conv = Conversation::new(session, backend, pool, sampler, end_turn);
        if qwen35 {
            conv.set_end_turn_suffix(&chat::qwen35_end_turn_suffix(&tokenizer));
        }
        let workers = pool.workers().max(1);
        let limited_pool = LimitedPool::new(pool, workers);
        let backend_names = backends.iter().map(|b| b.name()).collect();
        let config = EngineConfig {
            context_len: session_opts.context_len,
            max_new_tokens,
            workers,
            backend: backend_index,
            sampler: sampler_config,
        };
        Ok(Self {
            model,
            tokenizer,
            backend_impls: backends.to_vec(),
            backend_names,
            base_pool: pool,
            pool: limited_pool,
            clock,
            model_max_seq_len: model.config.max_seq_len,
            max_bytes: session_opts.max_bytes,
            largest_free_block: None,
            largest_free_block_fn: None,
            last_admission_refusal: None,
            config,
            template,
            qwen35,
            thinking: false,
            think_split,
            turn_thinking: false,
            history_reset: false,
            turn_prompt: String::new(),
            turn_answer: String::new(),
            end_turn,
            conv,
            state: CoreState::Idle,
            turn_tokens: Vec::new(),
            turn_last_sampled: None,
            turn_sampled: 0,
            turn_generated: 0,
            history: Vec::new(),
            utf8: Utf8Stream::default(),
            generated_tokens: 0,
            last_cancel: None,
            timing: CoreTiming::default(),
            weight_bytes,
        })
    }

    pub fn model(&self) -> &Model<'static> {
        self.model
    }

    /// Records the measured largest contiguous free block used by the
    /// contiguous-admission gate for subsequent session rebuilds.
    pub fn with_largest_free_block(mut self, largest_free_block: Option<u64>) -> Self {
        self.largest_free_block = largest_free_block;
        self
    }

    /// Supplies a live provider for the largest contiguous free block. It is
    /// called at each reconfigure admission, so a long-lived TUI engine does
    /// not act on a value captured once at construction.
    pub fn with_largest_free_block_fn(mut self, largest_free_block: fn() -> u64) -> Self {
        self.largest_free_block_fn = Some(largest_free_block);
        self
    }

    /// Typed refusal from the last refused session build/reconfigure, if any.
    pub fn last_admission_refusal(
        &self,
    ) -> Option<inference_core::memory::SessionAdmissionRefusal> {
        self.last_admission_refusal
    }

    /// Read-only committed conversation tokens currently represented in the
    /// KV cache (previous finished turns in order, excluding any in-progress
    /// or cancelled turn). Useful for persistence/parity validation.
    pub fn history_tokens(&self) -> &[u32] {
        &self.history
    }

    /// Explicit chat-template override hook (e.g. for a model whose GGUF has
    /// no `tokenizer.chat_template` metadata). Default is metadata detection;
    /// call before the first `start`.
    pub fn with_template_override(mut self, template_str: Option<&str>) -> Self {
        if let Some(s) = template_str {
            self.qwen35 = chat::detect_qwen35(self.model.is_qwen35(), Some(s));
            self.template = if self.qwen35 {
                ChatTemplate::ChatMl
            } else {
                ChatTemplate::detect(Some(s))
            };
            self.end_turn = chat::end_of_turn_token(self.template, &self.tokenizer);
            self.conv.set_end_turn_token(self.end_turn);
            let suffix = if self.qwen35 {
                chat::qwen35_end_turn_suffix(&self.tokenizer)
            } else {
                Vec::new()
            };
            self.conv.set_end_turn_suffix(&suffix);
        }
        self
    }

    /// Reply limit for the current turn: thinking turns get at least
    /// [`THINKING_MIN_REPLY`] tokens (bounded by half the context) so the
    /// reasoning can finish; the reference answer to "What is 2+3?" closes
    /// its reasoning after 118-177 tokens.
    fn reply_limit(&self) -> usize {
        let cfg = self.config.max_new_tokens;
        if self.turn_thinking {
            cfg.max(THINKING_MIN_REPLY.min(self.config.context_len / 2))
        } else {
            cfg
        }
    }

    pub fn set_sampler_config(&mut self, config: SamplerConfig) {
        self.config.sampler = config;
    }

    fn active_backend(&self) -> &'static dyn Backend {
        self.backend_impls[self.config.backend]
    }

    fn validate_config(&self, next: &EngineConfig) -> Result<(), ReconfigError> {
        if next.backend >= self.backend_impls.len() {
            return Err(ReconfigError::Invalid("unknown backend index"));
        }
        if next.context_len == 0 {
            return Err(ReconfigError::Invalid("context_len must be > 0"));
        }
        if next.context_len > self.model_max_seq_len {
            return Err(ReconfigError::ExceedsModelLimit("context_len"));
        }
        let max_workers = self.base_pool.workers().max(1);
        if next.workers == 0 || next.workers > max_workers {
            return Err(ReconfigError::Invalid(
                "workers must be in 1..=pool workers",
            ));
        }
        if next.max_new_tokens == 0 || next.max_new_tokens > next.context_len {
            return Err(ReconfigError::Invalid(
                "max_new_tokens must be in 1..=context_len",
            ));
        }
        validate_sampler(&next.sampler, self.model.config.vocab_size)?;
        Ok(())
    }

    fn clear_turn_state(&mut self) {
        self.turn_tokens.clear();
        self.turn_last_sampled = None;
        self.turn_sampled = 0;
        self.turn_generated = 0;
        self.utf8 = Utf8Stream::default();
        self.think_split = chat::ThinkSplit::new(&self.tokenizer, false);
        self.turn_prompt.clear();
        self.turn_answer.clear();
    }

    fn abort_turn(&mut self) {
        // Error paths must never commit partial output; only a user cancel
        // may retain visible assistant tokens.
        self.conv.discard_turn();
        self.sync_dropped_history();
        self.clear_turn_state();
        self.state = CoreState::Idle;
    }

    /// Recurrent models (Qwen3.5) cannot rewind with `truncate`: a rollback
    /// restores the turn-boundary checkpoint (`Recovery::Recovered`, keep the
    /// history mirror at the restored boundary, no reset notice) or, only
    /// when no checkpoint was admitted, resets the conversation and drops
    /// history (`Recovery::Reset`, today's reset notice).
    fn sync_dropped_history(&mut self) {
        let recovery = self.conv.take_recovery();
        let dropped = self.conv.take_history_dropped();
        if matches!(recovery, Some(Recovery::Reset)) || (recovery.is_none() && dropped) {
            self.history.clear();
            self.history_reset = true;
        }
        // A non-rewindable rollback under TemplateCompatible resets the
        // model state but keeps the recorded history (replayed next turn):
        // the KV mirror must not claim more than the state holds.
        let pos = self.conv.position();
        if self.history.len() > pos {
            self.history.truncate(pos);
        }
    }

    /// Records the turn just committed as the chat template renders it
    /// (Qwen3.5 only), so TemplateCompatible can replay it later.
    fn record_template_turn(&mut self) {
        if !self.qwen35 {
            return;
        }
        let ids =
            chat::qwen35_history_turn_tokens(&self.tokenizer, &self.turn_prompt, &self.turn_answer);
        // Allocation failure only loses the template copy; the generated
        // history in the model state is unaffected.
        let _ = self.conv.record_template_turn(&ids);
    }

    /// Appends the current turn's tokens (user + sampled assistant tokens)
    /// plus the template end-of-turn token when `finish_turn`/a partial
    /// cancel actually appended it, keeping `history` in KV order.
    ///
    /// `tail` is [`Conversation::commit_tail`] taken just before the commit:
    /// it restarts at the last sampled token (not yet in the KV), so that
    /// token is replaced by the tail here.
    fn commit_history(&mut self, tail: &[u32]) {
        if self.turn_last_sampled.is_some() {
            self.turn_tokens.pop();
        }
        self.turn_tokens.extend_from_slice(tail);
        self.history.extend_from_slice(&self.turn_tokens);
    }

    /// A thinking turn ending inside its reasoning is committed with the
    /// think block closed (Q19-R-08).
    fn prepare_commit(&mut self) -> Vec<u32> {
        if self.think_split.in_reasoning() {
            let close = chat::qwen35_close_reasoning_tokens(&self.tokenizer);
            self.conv.set_turn_close(&close);
        }
        self.conv.commit_tail()
    }

    fn finish_current_turn(&mut self) -> EngineStep {
        let tail = self.prepare_commit();
        let backend = self.active_backend();
        let result = self.conv.finish_turn_with(backend, &self.pool);
        match result {
            Ok(()) => {
                self.commit_history(&tail);
                self.record_template_turn();
                self.clear_turn_state();
                self.state = CoreState::Idle;
                EngineStep::Done
            }
            Err(err) => {
                // Conversation already rolled back on ContextExhausted; any
                // other error is also closed to a consistent boundary.
                self.abort_turn();
                EngineStep::Error(map_inference_error(err))
            }
        }
    }

    fn step_decoding(&mut self) -> EngineStep {
        let feed_step = self.turn_sampled > 0;
        let backend = self.active_backend();
        let before = self.clock.now_ns();
        let result = self.conv.decode_step_with(backend, &self.pool);
        let after = self.clock.now_ns();
        let dt = after.saturating_sub(before);
        if feed_step {
            self.timing.record_decode(dt);
            self.timing.record_itl(dt);
        }
        match result {
            Ok(token) => {
                self.turn_sampled += 1;
                self.turn_last_sampled = Some(token);
                self.turn_tokens.push(token);
                let stop = Some(token) == self.tokenizer.eos
                    || Some(token) == self.end_turn
                    || (self.qwen35 && chat::qwen35_is_stop_token(&self.tokenizer, token));
                if stop {
                    return self.finish_current_turn();
                }
                self.turn_generated += 1;
                self.generated_tokens += 1;
                let mut text = String::new();
                // Thinking turns: reasoning is shown after a "(thinking)"
                // marker, the `</think>` token becomes an "(answer)" marker.
                let first = self.turn_generated == 1;
                let part = self.think_split.push(token);
                match part {
                    chat::ThinkPart::EndOfReasoning => {
                        text.push_str("\n(answer) ");
                        let now_ns = self.clock.now_ns();
                        self.timing.note_emitted_token(now_ns);
                        return EngineStep::Token(text);
                    }
                    chat::ThinkPart::Reasoning if first => text.push_str("(thinking) "),
                    _ => {}
                }
                let mut piece = Vec::new();
                self.tokenizer.piece_bytes(token, &mut piece);
                self.utf8.push(&piece, &mut |s| text.push_str(s));
                if part == chat::ThinkPart::Answer {
                    self.turn_answer.push_str(&text);
                }
                if text.is_empty() {
                    EngineStep::Progress
                } else {
                    let now_ns = self.clock.now_ns();
                    self.timing.note_emitted_token(now_ns);
                    EngineStep::Token(text)
                }
            }
            Err(err) => {
                self.abort_turn();
                EngineStep::Error(map_inference_error(err))
            }
        }
    }
}

/// Encodes a prompt using the tokenizer's configured BOS policy.
#[cfg(test)]
fn encode_prompt_tokens(
    tokenizer: &Tokenizer,
    prompt: &str,
    max_tokens: usize,
) -> Result<Vec<u32>, EngineError> {
    let mut tokens = Vec::new();
    tokenizer
        .encode(prompt, tokenizer.add_bos, max_tokens, &mut tokens)
        .map_err(|err| match err {
            TokenizerError::TooManyTokens => EngineError::ContextExhausted,
            other => map_tokenizer_error(other),
        })?;
    Ok(tokens)
}

impl<C: Clock> Engine for CoreEngine<C> {
    fn start(&mut self, prompt: &str, _now_ns: u64) -> Result<(), EngineError> {
        if !matches!(self.state, CoreState::Idle) {
            return Err(EngineError::Busy);
        }
        if prompt.is_empty() {
            return Err(EngineError::EmptyInput);
        }
        let first_turn = self.history.is_empty();
        let user_tokens = if self.qwen35 {
            chat::qwen35_turn_tokens(&self.tokenizer, prompt, self.thinking)
        } else {
            chat::user_turn_tokens(self.template, &self.tokenizer, prompt, first_turn)
        };
        if user_tokens.is_empty() {
            return Err(EngineError::EmptyInput);
        }
        let template = self.qwen35
            && self.conv.thinking_history() == ThinkingHistory::TemplateCompatible
            && self.conv.template_history_complete()
            && !self.conv.template_history().is_empty();
        let base = if template {
            self.conv.template_history().len()
        } else {
            self.history.len()
        };
        if base.saturating_add(user_tokens.len()) > self.config.context_len {
            return Err(EngineError::ContextExhausted);
        }
        self.conv
            .begin_user_turn(&user_tokens)
            .map_err(map_inference_error)?;
        if self.conv.last_replay_tokens() > 0 {
            // The model state restarted from the template-rendered history:
            // mirror it so a reconfigure replays the same tokens.
            self.history.clear();
            self.history.extend_from_slice(self.conv.template_history());
        }
        self.last_cancel = None;
        self.clear_turn_state();
        self.turn_prompt.push_str(prompt);
        self.turn_tokens.extend_from_slice(&user_tokens);
        self.turn_thinking = self.qwen35 && self.thinking;
        self.think_split = chat::ThinkSplit::new(&self.tokenizer, self.turn_thinking);
        self.generated_tokens = 0;
        self.timing.reset();
        self.timing.begin(&self.clock);
        self.timing.set_prompt_tokens(user_tokens.len());
        *self.conv.sampler_mut() = Sampler::new(self.config.sampler, self.model.config.vocab_size);
        self.state = CoreState::Prefilling;
        Ok(())
    }

    fn step(&mut self, _now_ns: u64) -> EngineStep {
        match self.state {
            CoreState::Idle => EngineStep::Idle,
            CoreState::Prefilling => {
                let backend = self.active_backend();
                let before = self.clock.now_ns();
                let result = self
                    .conv
                    .prefill_step_with(PREFILL_CHUNK_TOKENS, backend, &self.pool);
                let after = self.clock.now_ns();
                self.timing.record_prefill(after.saturating_sub(before));
                match result {
                    Ok(_) => {
                        if self.conv.has_pending_prefill() {
                            EngineStep::Progress
                        } else {
                            self.timing.finish_prefill();
                            self.state = CoreState::Decoding;
                            self.step_decoding()
                        }
                    }
                    Err(err) => {
                        self.abort_turn();
                        EngineStep::Error(map_inference_error(err))
                    }
                }
            }
            CoreState::Decoding => {
                if self.turn_generated >= self.reply_limit() {
                    return self.finish_current_turn();
                }
                self.step_decoding()
            }
        }
    }

    fn cancel(&mut self) {
        if !matches!(self.state, CoreState::Idle) {
            let tail = self.prepare_commit();
            let outcome = self.conv.cancel();
            match outcome {
                CancelOutcome::RolledBack => {
                    self.sync_dropped_history();
                    self.clear_turn_state();
                }
                CancelOutcome::CommittedPartial { .. } => {
                    self.commit_history(&tail);
                    self.record_template_turn();
                    // Committed partial cancel is a Recovered outcome; keep
                    // the one-shot recovery state consumed.
                    self.sync_dropped_history();
                    self.clear_turn_state();
                }
            }
            self.state = CoreState::Idle;
            self.last_cancel = Some(outcome);
        }
    }

    fn reset(&mut self) {
        self.conv.reset();
        self.history.clear();
        self.clear_turn_state();
        self.state = CoreState::Idle;
        self.generated_tokens = 0;
        self.last_cancel = None;
        self.timing.reset();
    }

    fn last_cancel_outcome(&self) -> Option<CancelOutcome> {
        self.last_cancel
    }

    fn stats(&self) -> EngineStats {
        let mem = self.conv.session().memory();
        let engine_memory = mem.kv_cache_bytes.checked_add(mem.scratch_bytes);
        EngineStats {
            ttft_ms: self.timing.ttft_ms,
            prefill_tok_s: self.timing.prefill_tok_s,
            decode_tok_s: self.timing.decode_tok_s,
            context_used: self.conv.position(),
            context_limit: self.config.context_len,
            engine_memory_bytes: engine_memory,
            kv_cache_bytes: Some(mem.kv_cache_bytes),
            scratch_bytes: Some(mem.scratch_bytes),
            weight_bytes: Some(self.weight_bytes),
            generated_tokens: self.generated_tokens,
        }
    }

    fn set_sampler(&mut self, config: &SamplerConfig) {
        self.set_sampler_config(*config);
    }

    fn backends(&self) -> &[&'static str] {
        &self.backend_names
    }

    fn config(&self) -> Option<EngineConfig> {
        Some(self.config)
    }

    fn reconfigure(&mut self, next: &EngineConfig) -> Result<ReconfigOutcome, ReconfigError> {
        if !matches!(self.state, CoreState::Idle) {
            return Err(ReconfigError::Busy);
        }
        self.validate_config(next)?;
        if next.context_len < self.history.len() {
            return Err(ReconfigError::WouldDiscardHistory);
        }
        let needs_rebuild = next.context_len != self.config.context_len
            || next.workers != self.config.workers
            || next.backend != self.config.backend;
        if !needs_rebuild {
            self.config = *next;
            return Ok(ReconfigOutcome::Applied);
        }
        let new_backend = self.backend_impls[next.backend];
        let new_pool = LimitedPool::new(self.base_pool, next.workers);
        let opts = SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: next.context_len,
            max_bytes: self.max_bytes,
        };
        // Contract-8 gate for the replacement session (allocated while the
        // old one is still live): plan then admit every buffer before
        // Session::new allocates state.
        let plan = Session::plan(self.model, &opts).map_err(|err| match err {
            InferenceError::OutOfMemoryBudget { .. } | InferenceError::AllocFailed => {
                ReconfigError::OutOfMemory
            }
            _ => ReconfigError::Invalid("session allocation failed"),
        })?;
        let largest_free_block = match self.largest_free_block_fn {
            Some(provider) => Some(provider()),
            None => self.largest_free_block,
        };
        if let Err(refusal) = inference_core::memory::admit_session_plan(
            &plan,
            Some(opts.max_bytes),
            largest_free_block,
        ) {
            self.last_admission_refusal = Some(refusal);
            return Err(ReconfigError::OutOfMemory);
        }
        self.last_admission_refusal = None;
        let mut new_session = Session::new(self.model, opts).map_err(|err| match err {
            InferenceError::OutOfMemoryBudget { .. } | InferenceError::AllocFailed => {
                ReconfigError::OutOfMemory
            }
            _ => ReconfigError::Invalid("session allocation failed"),
        })?;
        if !self.history.is_empty() {
            new_session
                .prefill(&self.history, new_backend, &new_pool, &mut NoHook)
                .map_err(|err| match err {
                    InferenceError::ContextExhausted => ReconfigError::WouldDiscardHistory,
                    InferenceError::OutOfMemoryBudget { .. } | InferenceError::AllocFailed => {
                        ReconfigError::OutOfMemory
                    }
                    _ => ReconfigError::Invalid("history prefill failed"),
                })?;
        }
        let sampler = Sampler::new(next.sampler, self.model.config.vocab_size);
        let mut new_conv = Conversation::new(
            new_session,
            new_backend,
            self.base_pool,
            sampler,
            self.end_turn,
        );
        if self.qwen35 {
            // Without the suffix, turns committed after a reconfigure lacked
            // the template's newline after <|im_end|>.
            new_conv.set_end_turn_suffix(&chat::qwen35_end_turn_suffix(&self.tokenizer));
        }
        // Carry the history policy and the template-rendered history over;
        // re-recording marks it for replay, which is always correct (at most
        // one extra replay when the state already matched it).
        new_conv.set_thinking_history(self.conv.thinking_history());
        if !self.conv.template_history().is_empty() {
            new_conv
                .record_template_turn(self.conv.template_history())
                .map_err(|_| ReconfigError::Invalid("history allocation failed"))?;
        }
        // Commit only after everything above succeeded; the old session and
        // configuration stay untouched on any error path.
        self.pool = new_pool;
        self.conv = new_conv;
        self.config = *next;
        self.clear_turn_state();
        Ok(ReconfigOutcome::SessionRebuilt {
            history_restored: true,
        })
    }

    fn chat_template(&self) -> &'static str {
        self.template.name()
    }

    fn supports_thinking(&self) -> bool {
        self.qwen35
    }

    fn take_history_reset(&mut self) -> bool {
        core::mem::take(&mut self.history_reset)
    }

    fn turn_limit(&self) -> Option<usize> {
        Some(self.reply_limit())
    }

    fn set_thinking(&mut self, on: bool) {
        self.thinking = self.qwen35 && on;
    }

    fn set_thinking_history(&mut self, policy: ThinkingHistory) {
        if self.qwen35 {
            self.conv.set_thinking_history(policy);
        }
    }

    fn last_replay_tokens(&self) -> usize {
        self.conv.last_replay_tokens()
    }

    fn metrics(&self, out: &mut telemetry::InferenceMetrics) {
        out.prefill_tok_s = self.timing.prefill_tok_s;
        out.decode_tok_s = self.timing.decode_tok_s;
        out.e2e_tok_s = None;
        out.ttft_ms = self.timing.ttft_ms;
        out.itl_p50_ms = self.timing.itl_percentile_ms(50, 100);
        out.itl_p95_ms = self.timing.itl_percentile_ms(95, 100);
        out.render_ms_per_token = None;
        out.idle_ms = None;
        out.generated_tokens = self.generated_tokens as u32;
        out.context_used = self.conv.position() as u32;
        out.context_limit = self.config.context_len as u32;
        out.active_workers = WorkerPool::workers(&self.pool) as u32;
    }
}

/// Placeholder engine used while a model slot is deliberately released before
/// loading the next model (the previous engine, session/KV and model owner
/// must be dropped first so repeated switches do not grow the heap).
#[derive(Debug, Default, Clone, Copy)]
pub struct NullEngine;

impl Engine for NullEngine {
    fn start(&mut self, _prompt: &str, _now_ns: u64) -> Result<(), EngineError> {
        Err(EngineError::LoadFailed("no model loaded"))
    }

    fn step(&mut self, _now_ns: u64) -> EngineStep {
        EngineStep::Idle
    }

    fn cancel(&mut self) {}

    fn reset(&mut self) {}

    fn stats(&self) -> EngineStats {
        EngineStats::default()
    }
}

/// Benchmark request built by the Benchmark screen from Settings.
#[derive(Clone, Debug, PartialEq)]
pub struct BenchRequest {
    pub model_name: String,
    pub backend: String,
    pub context_len: usize,
    pub prompt_tokens: usize,
    pub output_tokens: usize,
    pub workers: usize,
    pub measured_runs: usize,
    pub warmup_runs: usize,
    pub stop_at_eos: bool,
    pub ui_enabled: bool,
    pub sampler: SamplerConfig,
}

/// Completed benchmark result: the schema-v1 JSON record plus a short
/// human-readable summary for display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BenchResult {
    pub record_json: String,
    pub summary: String,
}

/// Progress/status of a [`BenchRunner`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BenchStatus {
    Idle,
    Running {
        completed: usize,
        total: usize,
        phase: String,
    },
    Finished(BenchResult),
    Failed(String),
    Cancelled,
}

/// Benchmark driver used by the Benchmark screen. Agent F implements this on
/// top of `crates/benchmark`. `step` must do at most one bounded unit of work
/// per call so the UI stays responsive.
pub trait BenchRunner {
    fn start(&mut self, request: &BenchRequest) -> Result<(), String>;
    fn step(&mut self, now_ns: u64) -> BenchStatus;
    fn cancel(&mut self);
}

/// Stub runner used until Agent F wires the real benchmark crate: reports
/// unavailable rather than fabricating results.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullBenchRunner;

impl BenchRunner for NullBenchRunner {
    fn start(&mut self, _request: &BenchRequest) -> Result<(), String> {
        Err(String::from("N/A (no benchmark runner configured)"))
    }

    fn step(&mut self, _now_ns: u64) -> BenchStatus {
        BenchStatus::Failed(String::from("N/A (no benchmark runner configured)"))
    }

    fn cancel(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limited_pool_runs_every_task_exactly_once() {
        use core::sync::atomic::{AtomicU32, Ordering};
        struct Seq(usize);
        impl WorkerPool for Seq {
            fn workers(&self) -> usize {
                self.0
            }
            fn run(&self, n: usize, f: &(dyn Fn(usize) + Sync)) {
                for i in 0..n {
                    f(i);
                }
            }
        }
        let inner = Seq(8);
        for limit in 1..=8 {
            let pool = LimitedPool::new(&inner, limit);
            for n in [0usize, 1, 3, 7, 8, 13, 64] {
                let hits: Vec<AtomicU32> = (0..n).map(|_| AtomicU32::new(0)).collect();
                pool.run(n, &|i| {
                    hits[i].fetch_add(1, Ordering::Relaxed);
                });
                assert!(
                    hits.iter().all(|h| h.load(Ordering::Relaxed) == 1),
                    "limit {limit} n {n}"
                );
            }
        }
    }
    use alloc::vec;
    use core::cell::Cell;
    use model_format::{Gguf, Limits};

    fn push_str(out: &mut Vec<u8>, s: &str) {
        out.extend_from_slice(&(s.len() as u64).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    fn kv_str(out: &mut Vec<u8>, key: &str, val: &str) {
        push_str(out, key);
        out.extend_from_slice(&8u32.to_le_bytes());
        push_str(out, val);
    }
    fn kv_bool(out: &mut Vec<u8>, key: &str, val: bool) {
        push_str(out, key);
        out.extend_from_slice(&7u32.to_le_bytes());
        out.push(val as u8);
    }
    fn kv_u32(out: &mut Vec<u8>, key: &str, val: u32) {
        push_str(out, key);
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    }
    fn kv_f32(out: &mut Vec<u8>, key: &str, val: f32) {
        push_str(out, key);
        out.extend_from_slice(&6u32.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    }
    fn kv_str_array(out: &mut Vec<u8>, key: &str, vals: &[String]) {
        push_str(out, key);
        out.extend_from_slice(&9u32.to_le_bytes());
        out.extend_from_slice(&8u32.to_le_bytes());
        out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
        for v in vals {
            push_str(out, v);
        }
    }
    fn kv_f32_array(out: &mut Vec<u8>, key: &str, vals: &[f32]) {
        push_str(out, key);
        out.extend_from_slice(&9u32.to_le_bytes());
        out.extend_from_slice(&6u32.to_le_bytes());
        out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
        for v in vals {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    fn kv_i32_array(out: &mut Vec<u8>, key: &str, vals: &[i32]) {
        push_str(out, key);
        out.extend_from_slice(&9u32.to_le_bytes());
        out.extend_from_slice(&5u32.to_le_bytes());
        out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
        for v in vals {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }

    /// Minimal SPM tokenizer GGUF (same shape as the tokenizer crate tests):
    /// 0=<unk>, 1=<s>, 2=</s>, 3=▁, 4..8=▁hello, plus byte tokens from 14.
    fn tokenizer_gguf(add_bos: bool) -> Vec<u8> {
        let mut toks: Vec<String> = [
            "<unk>",
            "<s>",
            "</s>",
            "\u{2581}",
            "\u{2581}h",
            "\u{2581}he",
            "\u{2581}hel",
            "\u{2581}hell",
            "\u{2581}hello",
        ]
        .iter()
        .map(|s| String::from(*s))
        .collect();
        let mut kinds = vec![2i32, 3, 3, 1, 1, 1, 1, 1, 1];
        let mut scores = vec![0.0f32, 0.0, 0.0, -1.0, -2.0, -2.0, -2.0, -2.0, -1.5];
        for b in 0..=255u16 {
            toks.push(alloc::format!("<0x{:02X}>", b));
            kinds.push(6);
            scores.push(0.0);
        }
        let mut kv = Vec::new();
        kv_str(&mut kv, "tokenizer.ggml.model", "llama");
        kv_str_array(&mut kv, "tokenizer.ggml.tokens", &toks);
        kv_f32_array(&mut kv, "tokenizer.ggml.scores", &scores);
        kv_i32_array(&mut kv, "tokenizer.ggml.token_type", &kinds);
        kv_u32(&mut kv, "tokenizer.ggml.bos_token_id", 1);
        kv_u32(&mut kv, "tokenizer.ggml.eos_token_id", 2);
        kv_u32(&mut kv, "tokenizer.ggml.unknown_token_id", 0);
        kv_bool(&mut kv, "tokenizer.ggml.add_bos_token", add_bos);
        let mut out = Vec::new();
        out.extend_from_slice(b"GGUF");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&8u64.to_le_bytes());
        out.extend_from_slice(&kv);
        out
    }

    fn tokenizer(add_bos: bool) -> (Vec<u8>, Tokenizer) {
        let bytes = tokenizer_gguf(add_bos);
        let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
        let tok = Tokenizer::from_gguf(&gguf).unwrap();
        drop(gguf);
        (bytes, tok)
    }

    #[test]
    fn prompt_encoding_honours_tokenizer_add_bos_setting() {
        let (_bytes, tok) = tokenizer(true);
        assert!(tok.add_bos);
        assert_eq!(encode_prompt_tokens(&tok, "hello", 64).unwrap(), vec![1, 8]);
    }

    #[test]
    fn prompt_encoding_omits_bos_when_tokenizer_disables_it() {
        let (_bytes, tok) = tokenizer(false);
        assert!(!tok.add_bos);
        assert_eq!(encode_prompt_tokens(&tok, "hello", 64).unwrap(), vec![8]);
    }

    #[test]
    fn prompt_encoding_maps_context_overflow_to_context_exhausted() {
        let (_bytes, tok) = tokenizer(true);
        assert_eq!(
            encode_prompt_tokens(&tok, "hello", 1).unwrap_err(),
            EngineError::ContextExhausted
        );
    }

    struct FakeClock {
        next_ns: Cell<u64>,
        step_ns: u64,
    }

    impl FakeClock {
        fn new(start_ns: u64, step_ns: u64) -> Self {
            Self {
                next_ns: Cell::new(start_ns),
                step_ns,
            }
        }
    }

    impl Clock for FakeClock {
        fn now_ns(&self) -> u64 {
            let value = self.next_ns.get();
            self.next_ns.set(value.saturating_add(self.step_ns));
            value
        }
    }

    #[test]
    fn timing_uses_measured_prefill_and_decode_spans_only() {
        // 1 ms per clock read. begin=1ms, prefill spans 2->3ms and 4->5ms.
        let clock = FakeClock::new(1_000_000, 1_000_000);
        let mut timing = CoreTiming::default();
        timing.begin(&clock);
        timing.set_prompt_tokens(4);
        assert_eq!(timing.ttft_ms, None);
        assert_eq!(timing.prefill_tok_s, None);
        assert_eq!(timing.decode_tok_s, None);

        for _ in 0..2 {
            let before = clock.now_ns();
            let after = clock.now_ns();
            timing.record_prefill(after - before);
        }
        // Prefill not finished yet -> still N/A.
        assert_eq!(timing.prefill_tok_s, None);
        timing.finish_prefill();
        // 4 tokens over 2 ms of Session::prefill wall time = 2000 tok/s.
        assert_eq!(timing.prefill_tok_s, Some(2000.0));
        assert_eq!(timing.ttft_ms, None);

        // First emitted token at clock read 6ms: TTFT = 6 - 1 = 5 ms.
        let emitted_at = clock.now_ns();
        timing.note_emitted_token(emitted_at);
        assert_eq!(timing.ttft_ms, Some(5.0));

        // Decode steps: each measured around the decode call.
        let before = clock.now_ns();
        let after = clock.now_ns();
        timing.record_decode(after - before);
        // Simulate idle UI ticks between decode steps: they must not count.
        for _ in 0..5 {
            let _ = clock.now_ns();
        }
        let before = clock.now_ns();
        let after = clock.now_ns();
        timing.record_decode(after - before);
        // 2 decode steps over 2 ms of decode wall time = 1000 tok/s.
        assert_eq!(timing.decode_tok_s, Some(1000.0));
    }

    #[test]
    fn timing_stays_na_without_nonzero_measured_span() {
        let clock = FakeClock::new(0, 0);
        let mut timing = CoreTiming::default();
        timing.begin(&clock);
        timing.set_prompt_tokens(8);
        let before = clock.now_ns();
        let after = clock.now_ns();
        timing.record_prefill(after - before);
        timing.finish_prefill();
        timing.note_emitted_token(clock.now_ns());
        timing.record_decode(0);
        assert_eq!(timing.prefill_tok_s, None);
        assert_eq!(timing.ttft_ms, None);
        assert_eq!(timing.decode_tok_s, None);
    }

    #[test]
    fn timing_ttft_waits_for_first_emitted_token() {
        let clock = FakeClock::new(10_000_000, 2_000_000);
        let mut timing = CoreTiming::default();
        timing.begin(&clock); // start at 10ms
                              // A non-zero prefill span does not set TTFT by itself.
        let before = clock.now_ns(); // 12ms
        let after = clock.now_ns(); // 14ms
        timing.record_prefill(after - before);
        timing.finish_prefill();
        assert_eq!(timing.ttft_ms, None);
        // First emitted token at 16ms => 6ms TTFT; later tokens do not move it.
        timing.note_emitted_token(clock.now_ns());
        assert_eq!(timing.ttft_ms, Some(6.0));
        timing.note_emitted_token(clock.now_ns());
        assert_eq!(timing.ttft_ms, Some(6.0));
    }

    // ------------------------------------ phase 20 D2 TUI recovery test

    fn qwen35_gen(seed: u64, n: usize, scale: f32, bias: f32) -> Vec<f32> {
        let mut x = seed;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let u = ((x >> 33) as u32) as f32 / (u32::MAX as f32 * 0.5) - 1.0;
            out.push(bias + u * scale);
        }
        out
    }

    /// Synthetic Qwen3.5 model + tokenizer GGUF for the TUI CoreEngine
    /// (ChatML specials + byte-fallback vocab, 1 DeltaNet + 1 attention
    /// layer, context 256).
    fn synthetic_qwen35_gguf() -> Vec<u8> {
        const Q_DIM: usize = 16;
        const Q_HIDDEN: usize = 24;
        const Q_LAYERS: usize = 2;
        const Q_MAX_SEQ: usize = 256;
        const Q_N_HEADS: usize = 2;
        const Q_N_KV_HEADS: usize = 1;
        const Q_HEAD_DIM: usize = 8;
        const Q_ROPE_DIMS: usize = 4;
        const Q_CONV: usize = 4;
        const Q_STATE: usize = 4;
        const Q_GROUPS: usize = 2;
        const Q_V_HEADS: usize = 2;
        const Q_INNER: usize = Q_V_HEADS * Q_STATE;

        let mut tokens: Vec<String> = [
            "<unk>",
            "<s>",
            "</s>",
            "<|im_start|>",
            "<|im_end|>",
            "<|endoftext|>",
            "<think>",
            "</think>",
        ]
        .iter()
        .map(|s| String::from(*s))
        .collect();
        let mut types = vec![2i32, 3, 3, 3, 3, 3, 1, 1];
        let mut scores = vec![0.0f32; 8];
        for b in 0..=255u16 {
            tokens.push(alloc::format!("<0x{b:02X}>"));
            types.push(6);
            scores.push(-1.0);
        }
        let vocab = tokens.len();

        let key_dim = Q_GROUPS * Q_STATE;
        let conv_channels = 2 * key_dim + Q_INNER;
        let qkvz_rows = conv_channels + Q_INNER;
        let attn_heads_dim = Q_N_HEADS * Q_HEAD_DIM;
        let kv_dim = Q_N_KV_HEADS * Q_HEAD_DIM;

        type Entry = (String, Vec<u64>, Vec<f32>);
        let mut entries: Vec<Entry> = Vec::new();
        let mut seed = 100u64;
        let mut mat = |entries: &mut Vec<Entry>, name: String, rows: usize, cols: usize| {
            seed += 1;
            entries.push((
                name,
                vec![cols as u64, rows as u64],
                qwen35_gen(seed, rows * cols, 0.08, 0.0),
            ));
        };
        entries.push((
            "token_embd.weight".into(),
            vec![Q_DIM as u64, vocab as u64],
            qwen35_gen(1, vocab * Q_DIM, 0.1, 0.0),
        ));
        entries.push((
            "output_norm.weight".into(),
            vec![Q_DIM as u64],
            qwen35_gen(2, Q_DIM, 0.05, 1.0),
        ));
        for i in 0..Q_LAYERS {
            entries.push((
                alloc::format!("blk.{i}.attn_norm.weight"),
                vec![Q_DIM as u64],
                vec![1.0; Q_DIM],
            ));
            entries.push((
                alloc::format!("blk.{i}.post_attention_norm.weight"),
                vec![Q_DIM as u64],
                vec![1.0; Q_DIM],
            ));
            mat(
                &mut entries,
                alloc::format!("blk.{i}.ffn_gate.weight"),
                Q_HIDDEN,
                Q_DIM,
            );
            mat(
                &mut entries,
                alloc::format!("blk.{i}.ffn_up.weight"),
                Q_HIDDEN,
                Q_DIM,
            );
            mat(
                &mut entries,
                alloc::format!("blk.{i}.ffn_down.weight"),
                Q_DIM,
                Q_HIDDEN,
            );
            if i == 0 {
                mat(
                    &mut entries,
                    alloc::format!("blk.{i}.attn_qkv_gate.weight"),
                    qkvz_rows,
                    Q_DIM,
                );
                entries.push((
                    alloc::format!("blk.{i}.ssm_conv1d.weight"),
                    vec![Q_CONV as u64, conv_channels as u64],
                    qwen35_gen(101, Q_CONV * conv_channels, 0.1, 0.0),
                ));
                entries.push((
                    alloc::format!("blk.{i}.ssm_a"),
                    vec![Q_V_HEADS as u64],
                    vec![-0.5; Q_V_HEADS],
                ));
                entries.push((
                    alloc::format!("blk.{i}.ssm_dt.bias"),
                    vec![Q_V_HEADS as u64],
                    vec![0.0; Q_V_HEADS],
                ));
                mat(
                    &mut entries,
                    alloc::format!("blk.{i}.ssm_beta_alpha.weight"),
                    Q_V_HEADS * 2,
                    Q_DIM,
                );
                entries.push((
                    alloc::format!("blk.{i}.ssm_norm.weight"),
                    vec![Q_STATE as u64],
                    vec![1.0; Q_STATE],
                ));
                mat(
                    &mut entries,
                    alloc::format!("blk.{i}.ssm_out.weight"),
                    Q_DIM,
                    Q_INNER,
                );
            } else {
                mat(
                    &mut entries,
                    alloc::format!("blk.{i}.attn_q.weight"),
                    attn_heads_dim * 2,
                    Q_DIM,
                );
                mat(
                    &mut entries,
                    alloc::format!("blk.{i}.attn_k.weight"),
                    kv_dim,
                    Q_DIM,
                );
                mat(
                    &mut entries,
                    alloc::format!("blk.{i}.attn_v.weight"),
                    kv_dim,
                    Q_DIM,
                );
                entries.push((
                    alloc::format!("blk.{i}.attn_q_norm.weight"),
                    vec![Q_HEAD_DIM as u64],
                    vec![1.0; Q_HEAD_DIM],
                ));
                entries.push((
                    alloc::format!("blk.{i}.attn_k_norm.weight"),
                    vec![Q_HEAD_DIM as u64],
                    vec![1.0; Q_HEAD_DIM],
                ));
                mat(
                    &mut entries,
                    alloc::format!("blk.{i}.attn_output.weight"),
                    Q_DIM,
                    attn_heads_dim,
                );
            }
        }

        let mut kv = Vec::new();
        let mut kv_count = 0u64;
        macro_rules! k {
            ($e:expr) => {{
                $e;
                kv_count += 1;
            }};
        }
        k!(kv_str(&mut kv, "general.architecture", "qwen35"));
        k!(kv_u32(&mut kv, "qwen35.block_count", Q_LAYERS as u32));
        k!(kv_u32(&mut kv, "qwen35.context_length", Q_MAX_SEQ as u32));
        k!(kv_u32(&mut kv, "qwen35.embedding_length", Q_DIM as u32));
        k!(kv_u32(
            &mut kv,
            "qwen35.feed_forward_length",
            Q_HIDDEN as u32
        ));
        k!(kv_u32(
            &mut kv,
            "qwen35.attention.head_count",
            Q_N_HEADS as u32
        ));
        k!(kv_u32(
            &mut kv,
            "qwen35.attention.head_count_kv",
            Q_N_KV_HEADS as u32
        ));
        k!(kv_u32(
            &mut kv,
            "qwen35.attention.key_length",
            Q_HEAD_DIM as u32
        ));
        k!(kv_u32(
            &mut kv,
            "qwen35.attention.value_length",
            Q_HEAD_DIM as u32
        ));
        k!(kv_u32(&mut kv, "qwen35.nextn_predict_layers", 0));
        k!(kv_u32(
            &mut kv,
            "qwen35.rope.dimension_count",
            Q_ROPE_DIMS as u32
        ));
        k!(kv_u32(&mut kv, "qwen35.ssm.conv_kernel", Q_CONV as u32));
        k!(kv_u32(&mut kv, "qwen35.ssm.state_size", Q_STATE as u32));
        k!(kv_u32(&mut kv, "qwen35.ssm.group_count", Q_GROUPS as u32));
        k!(kv_u32(
            &mut kv,
            "qwen35.ssm.time_step_rank",
            Q_V_HEADS as u32
        ));
        k!(kv_u32(&mut kv, "qwen35.ssm.inner_size", Q_INNER as u32));
        k!(kv_f32(
            &mut kv,
            "qwen35.attention.layer_norm_rms_epsilon",
            1e-5
        ));
        k!(kv_f32(&mut kv, "qwen35.rope.freq_base", 10_000.0));
        k!(kv_i32_array(
            &mut kv,
            "qwen35.rope.dimension_sections",
            &[1, 1, 0, 0]
        ));
        // bool array [true, false]
        k!({
            push_str(&mut kv, "qwen35.attention.recurrent_layers");
            kv.extend_from_slice(&9u32.to_le_bytes());
            kv.extend_from_slice(&7u32.to_le_bytes());
            kv.extend_from_slice(&(Q_LAYERS as u64).to_le_bytes());
            kv.push(1);
            kv.push(0);
        });
        k!(kv_str(&mut kv, "tokenizer.ggml.model", "llama"));
        k!(kv_str_array(&mut kv, "tokenizer.ggml.tokens", &tokens));
        k!(kv_f32_array(&mut kv, "tokenizer.ggml.scores", &scores));
        k!(kv_i32_array(&mut kv, "tokenizer.ggml.token_type", &types));
        k!(kv_u32(&mut kv, "tokenizer.ggml.bos_token_id", 1));
        k!(kv_u32(&mut kv, "tokenizer.ggml.eos_token_id", 2));
        k!(kv_u32(&mut kv, "tokenizer.ggml.unknown_token_id", 0));
        k!(kv_bool(&mut kv, "tokenizer.ggml.add_bos_token", false));
        k!(kv_bool(&mut kv, "tokenizer.ggml.add_space_prefix", false));

        let mut offsets = Vec::new();
        let mut off = 0u64;
        for (_, _, data) in &entries {
            offsets.push(off);
            let bytes = data.len() as u64 * 4;
            off = (off + bytes).div_ceil(32) * 32;
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"GGUF");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
        out.extend_from_slice(&kv_count.to_le_bytes());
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
        while out.len() % 32 != 0 {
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

    fn qwen35_engine() -> CoreEngine<FakeClock> {
        use alloc::boxed::Box;
        static SCALAR: backend_scalar::Scalar = backend_scalar::Scalar;
        static INLINE: platform_api::InlinePool = platform_api::InlinePool;
        let bytes: &'static [u8] = Box::leak(synthetic_qwen35_gguf().into_boxed_slice());
        let gguf: &'static Gguf<'static> =
            Box::leak(Box::new(Gguf::parse(bytes, &Limits::default()).unwrap()));
        let model: &'static Model<'static> = Box::leak(Box::new(Model::load(gguf).unwrap()));
        let tok = Tokenizer::from_gguf(gguf).unwrap();
        let backends: [&'static dyn Backend; 1] = [&SCALAR];
        CoreEngine::new(
            model,
            tok,
            &backends,
            0,
            &INLINE,
            SessionOptions {
                kv_type: inference_core::KvType::F32,
                context_len: 256,
                max_bytes: u64::MAX,
            },
            SamplerConfig::GREEDY,
            None,
            2,
            FakeClock::new(1_000_000, 25_000),
        )
        .unwrap()
    }

    fn drive_engine(engine: &mut CoreEngine<FakeClock>) {
        for i in 0..20_000u64 {
            match engine.step(i * 1_000_000) {
                EngineStep::Done | EngineStep::Idle => return,
                EngineStep::Progress | EngineStep::Token(_) => {}
                EngineStep::Error(e) => panic!("engine error: {e:?}"),
            }
        }
        panic!("turn did not finish");
    }

    /// TUI Qwen3.5 cancel mid-prefill: the conversation checkpoint restores
    /// the last committed boundary, the history mirror is kept (no
    /// "conversation reset" notice) and the next turn continues from the
    /// committed history.
    #[test]
    fn qwen35_cancel_mid_prefill_recovers_without_history_reset_notice() {
        let mut engine = qwen35_engine();
        assert!(engine.supports_thinking());
        engine.start("hi", 0).unwrap();
        drive_engine(&mut engine);
        let committed = engine.history_tokens().to_vec();
        let boundary = engine.stats().context_used;
        assert!(!committed.is_empty());
        assert_eq!(boundary, committed.len());
        assert!(!engine.take_history_reset());

        // Long user turn: first 32-token prefill chunk lands, then cancel.
        let long = "hello ".repeat(10);
        engine.start(&long, 0).unwrap();
        assert_eq!(engine.step(1), EngineStep::Progress);
        let mid = engine.stats().context_used;
        assert!(
            mid > boundary && mid < boundary + 64,
            "expected mid-prefill position, got {mid} vs boundary {boundary}"
        );
        engine.cancel();
        assert_eq!(
            engine.last_cancel_outcome(),
            Some(CancelOutcome::RolledBack)
        );
        assert!(
            !engine.take_history_reset(),
            "recovered cancel must not report a conversation reset"
        );
        assert_eq!(engine.stats().context_used, boundary);
        assert_eq!(engine.history_tokens(), committed.as_slice());
        assert_eq!(engine.step(2), EngineStep::Idle);

        // Next turn appends to the recovered committed history; the
        // discarded long prompt stays absent.
        engine.start("ok", 0).unwrap();
        drive_engine(&mut engine);
        let after = engine.history_tokens().to_vec();
        assert!(after.starts_with(&committed));
        assert!(after.len() > committed.len());
        assert!(!engine.take_history_reset());
        assert_eq!(engine.stats().context_used, after.len());
    }

    #[test]
    fn reconfigure_consults_live_largest_free_block_provider() {
        fn zero_largest_free_block() -> u64 {
            0
        }
        // The static value is generous, so only the live provider can refuse.
        let mut engine = qwen35_engine()
            .with_largest_free_block(Some(u64::MAX))
            .with_largest_free_block_fn(zero_largest_free_block);
        let old = engine.config().unwrap();
        let mut next = old;
        next.context_len = 128;
        assert_eq!(engine.reconfigure(&next), Err(ReconfigError::OutOfMemory));
        let refusal = engine.last_admission_refusal().expect("refusal recorded");
        assert_eq!(refusal.largest_free_block, Some(0));
        assert!(refusal.message().contains("largest free block is 0 bytes"));
        assert_eq!(engine.config(), Some(old));
    }

    #[test]
    fn reconfigure_admission_refusal_names_plan_total_and_largest_free_block() {
        let mut engine = qwen35_engine().with_largest_free_block(Some(0));
        let old = engine.config().unwrap();
        let mut next = old;
        next.context_len = 128;
        assert_eq!(engine.reconfigure(&next), Err(ReconfigError::OutOfMemory));
        let refusal = engine.last_admission_refusal().expect("refusal recorded");
        assert_eq!(refusal.largest_free_block, Some(0));
        assert!(refusal.plan_total_bytes > 0);
        let message = refusal.message();
        assert!(message.contains(&alloc::format!(
            "plan total {} bytes",
            refusal.plan_total_bytes
        )));
        assert!(message.contains("largest free block is 0 bytes"));
        assert_eq!(engine.config(), Some(old));
    }
}
