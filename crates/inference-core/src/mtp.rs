//! Qwen3.5 multi-token prediction (MTP) core (Phase 20 G1, Workstream M).
//!
//! This module loads the `blk.{n_layers}` MTP head of a Qwen3.5 GGUF, plans
//! its state, and computes the MTP layer and draft distribution using the
//! existing backend-api kernels. The MTP layer is a dense full-attention
//! Qwen3.5 decoder block with its own position-indexed KV cache; it shares
//! the trunk token-embedding/LM-head weights and has no DeltaNet or conv
//! state. It is not wired into `Session`/`Conversation` until step 3.
//!
//! `no_std + alloc`, no `unsafe`. See `docs/phase20/mtp.md` for the design
//! and the pinned llama.cpp reference lines.

use alloc::vec::Vec;
use backend_api::CpuExecutor;
use compute::{Backend, GgmlType, WeightMatrix, Q8_0_BLOCK_BYTES};
use core::sync::atomic::AtomicU32;
use model_format::{Gguf, GgufError, Qwen35Config};
use platform_api::WorkerPool;

use crate::weights::WeightRef;
use crate::{InferenceError, SessionBufferClass, StepHook};

/// Maximum tokens processed by one MTP batch (matches the trunk prefill
/// batching and keeps verification batches `k + 1 <= 16`).
pub const MTP_MAX_BATCH: usize = crate::PREFILL_BATCH;

/// Maximum buffers in one [`MtpPlan`] (currently 17: KV + 16 scratch).
pub const MTP_PLAN_MAX_BUFFERS: usize = 20;

fn oom() -> InferenceError {
    InferenceError::OutOfMemoryBudget {
        requested: u64::MAX,
    }
}

fn invalid(what: &'static str) -> InferenceError {
    InferenceError::Model(GgufError::InvalidConfig(what))
}

fn mul(a: usize, b: usize) -> Result<usize, InferenceError> {
    a.checked_mul(b).ok_or_else(oom)
}

fn refuse_k_quant(weights: &MtpWeights<'_>) -> Result<(), InferenceError> {
    if let Some(ty) = weights.first_k_quant_type() {
        return Err(InferenceError::Model(GgufError::UnsupportedTensorType {
            ggml_type: ty.id(),
        }));
    }
    Ok(())
}

fn f32_bytes(len: usize) -> Result<u64, InferenceError> {
    (len as u64).checked_mul(4).ok_or_else(oom)
}

fn layer_name<'b>(
    buf: &'b mut [u8; 64],
    layer: usize,
    suffix: &str,
) -> Result<&'b str, InferenceError> {
    let end = crate::layer_tensor_name(buf, layer, suffix)
        .ok_or(InferenceError::Model(GgufError::MissingTensor))?;
    core::str::from_utf8(&buf[..end]).map_err(|_| InferenceError::Model(GgufError::MissingTensor))
}

fn optional_layer_matrix<'a>(
    g: &Gguf<'a>,
    layer: usize,
    suffix: &str,
    rows: usize,
    cols: usize,
) -> Result<Option<WeightRef<'a>>, InferenceError> {
    let mut buf = [0u8; 64];
    let name = layer_name(&mut buf, layer, suffix)?;
    if g.tensor(name).is_none() {
        return Ok(None);
    }
    Ok(Some(WeightRef::Resident(crate::load_matrix(
        g, name, rows, cols,
    )?)))
}

fn optional_layer_norm(
    g: &Gguf<'_>,
    layer: usize,
    suffix: &str,
    dim: usize,
) -> Result<Option<Vec<f32>>, InferenceError> {
    let mut buf = [0u8; 64];
    let name = layer_name(&mut buf, layer, suffix)?;
    if g.tensor(name).is_none() {
        return Ok(None);
    }
    Ok(Some(crate::load_norm(g, name, dim)?))
}

fn visit_matrix_mut<'a>(
    w: &mut WeightRef<'a>,
    f: &mut dyn FnMut(&mut WeightMatrix<'a>) -> Result<(), InferenceError>,
) -> Result<(), InferenceError> {
    match w.resident_mut() {
        Some(m) => f(m),
        None => Err(invalid("mtp weights must be resident")),
    }
}

fn visit_matrix_ref<'a>(
    w: &WeightRef<'a>,
    f: &mut dyn FnMut(&WeightMatrix<'a>) -> Result<(), InferenceError>,
) -> Result<(), InferenceError> {
    match w.resident() {
        Some(m) => f(m),
        None => Err(invalid("mtp weights must be resident")),
    }
}

/// Borrowed MTP block tensors for a single-nextn-layer Qwen3.5 model.
///
/// Loads and validates all `blk.{n_layers}` tensors required by the Qwen3.5
/// MTP graph (plus the optional `nextn.embed_tokens`, `nextn.shared_head_head`
/// and `nextn.shared_head_norm` overrides when present) and the shared trunk
/// `token_embd` / `output` / `output_norm` views. Matrices stay zero-copy;
/// only the F32 norm vectors are copied (22,528 B for the 0.8B model).
#[derive(Debug)]
pub struct MtpWeights<'a> {
    cfg: Qwen35Config,
    layer: usize,
    token_embd: WeightRef<'a>,
    output: WeightRef<'a>,
    head_norm: Vec<f32>,
    embed_tokens: Option<WeightRef<'a>>,
    shared_head_head: Option<WeightRef<'a>>,
    attn_norm: Vec<f32>,
    post_attention_norm: Vec<f32>,
    q_norm: Vec<f32>,
    k_norm: Vec<f32>,
    enorm: Vec<f32>,
    hnorm: Vec<f32>,
    eh_proj: WeightRef<'a>,
    q: WeightRef<'a>,
    k: WeightRef<'a>,
    v: WeightRef<'a>,
    out: WeightRef<'a>,
    ffn_gate: WeightRef<'a>,
    ffn_up: WeightRef<'a>,
    ffn_down: WeightRef<'a>,
    weight_bytes: u64,
}

impl<'a> MtpWeights<'a> {
    /// Validates and borrows the Qwen3.5 MTP tensors from `g`.
    ///
    /// Rejects configs without exactly one MTP layer (`n_layers_all ==
    /// n_layers + 1`), missing required MTP tensors, wrong shapes and wrong
    /// dtypes. Optional `nextn.*` overrides are validated when present and
    /// fall back to the shared trunk tensors when absent.
    pub fn load(g: &Gguf<'a>, cfg: &Qwen35Config) -> Result<Self, InferenceError> {
        Self::load_inner(g, cfg, None)
    }

    /// Loads the MTP block using the trunk's already validated
    /// `token_embd`/tied `output` views so both share the same descriptors
    /// (and Q4_0x4 retagging).
    pub(crate) fn load_shared(
        g: &Gguf<'a>,
        cfg: &Qwen35Config,
        token_embd: WeightRef<'a>,
        output: WeightRef<'a>,
    ) -> Result<Self, InferenceError> {
        Self::load_inner(g, cfg, Some((token_embd, output)))
    }

    fn load_inner(
        g: &Gguf<'a>,
        cfg: &Qwen35Config,
        shared: Option<(WeightRef<'a>, WeightRef<'a>)>,
    ) -> Result<Self, InferenceError> {
        if cfg.n_layers_all != cfg.n_layers.saturating_add(1) {
            return Err(invalid("qwen35.nextn_predict_layers"));
        }
        let layer = cfg.n_layers;
        let d = cfg.dim;
        let h = cfg.hidden_dim;
        let vocab = cfg.vocab_size;
        let hd = cfg.head_dim;
        let n_heads = cfg.n_heads;
        let n_kv_heads = cfg.n_kv_heads;
        if d == 0
            || h == 0
            || vocab == 0
            || hd == 0
            || n_heads == 0
            || n_kv_heads == 0
            || !n_heads.is_multiple_of(n_kv_heads)
        {
            return Err(invalid("qwen35"));
        }
        let attn_heads_dim = mul(n_heads, hd)?;
        let q_full_rows = mul(attn_heads_dim, 2)?;
        let kv_dim = mul(n_kv_heads, hd)?;
        let concat_cols = mul(d, 2)?;

        let (token_embd, output) = match shared {
            Some(pair) => pair,
            None => {
                let token_embd =
                    WeightRef::Resident(crate::load_matrix(g, "token_embd.weight", vocab, d)?);
                let output = if cfg.tied_embeddings {
                    token_embd
                } else {
                    WeightRef::Resident(crate::load_matrix(g, "output.weight", vocab, d)?)
                };
                (token_embd, output)
            }
        };
        let output_norm = crate::load_norm(g, "output_norm.weight", d)?;

        // Required standard MTP decoder-block tensors.
        let attn_norm = crate::layer_norm(g, layer, "attn_norm.weight", d)?;
        let post_attention_norm = crate::layer_norm(g, layer, "post_attention_norm.weight", d)?;
        let q_norm = crate::layer_norm(g, layer, "attn_q_norm.weight", hd)?;
        let k_norm = crate::layer_norm(g, layer, "attn_k_norm.weight", hd)?;
        let q = WeightRef::Resident(crate::layer_matrix(
            g,
            layer,
            "attn_q.weight",
            q_full_rows,
            d,
        )?);
        let k = WeightRef::Resident(crate::layer_matrix(g, layer, "attn_k.weight", kv_dim, d)?);
        let v = WeightRef::Resident(crate::layer_matrix(g, layer, "attn_v.weight", kv_dim, d)?);
        let out = WeightRef::Resident(crate::layer_matrix(
            g,
            layer,
            "attn_output.weight",
            d,
            attn_heads_dim,
        )?);
        let ffn_gate = WeightRef::Resident(crate::layer_matrix(g, layer, "ffn_gate.weight", h, d)?);
        let ffn_up = WeightRef::Resident(crate::layer_matrix(g, layer, "ffn_up.weight", h, d)?);
        let ffn_down = WeightRef::Resident(crate::layer_matrix(g, layer, "ffn_down.weight", d, h)?);

        // Required NextN tensors (eh_proj input is [e_norm || h_norm]).
        let eh_proj = WeightRef::Resident(crate::layer_matrix(
            g,
            layer,
            "nextn.eh_proj.weight",
            d,
            concat_cols,
        )?);
        let enorm = crate::layer_norm(g, layer, "nextn.enorm.weight", d)?;
        let hnorm = crate::layer_norm(g, layer, "nextn.hnorm.weight", d)?;

        // Optional NextN overrides; absent means the shared trunk fallback.
        let embed_tokens = optional_layer_matrix(g, layer, "nextn.embed_tokens.weight", vocab, d)?;
        let shared_head_head =
            optional_layer_matrix(g, layer, "nextn.shared_head_head.weight", vocab, d)?;
        let shared_head_norm = optional_layer_norm(g, layer, "nextn.shared_head_norm.weight", d)?;

        let mut weight_bytes = 0u64;
        for norm in [
            &attn_norm,
            &post_attention_norm,
            &q_norm,
            &k_norm,
            &enorm,
            &hnorm,
        ] {
            weight_bytes = weight_bytes.saturating_add((norm.len() as u64).saturating_mul(4));
        }
        let head_norm = match shared_head_norm {
            Some(norm) => {
                weight_bytes = weight_bytes.saturating_add((norm.len() as u64).saturating_mul(4));
                norm
            }
            None => output_norm,
        };
        for w in [&eh_proj, &q, &k, &v, &out, &ffn_gate, &ffn_up, &ffn_down] {
            weight_bytes = weight_bytes.saturating_add(w.len_bytes());
        }
        if let Some(w) = &embed_tokens {
            weight_bytes = weight_bytes.saturating_add(w.len_bytes());
        }
        if let Some(w) = &shared_head_head {
            weight_bytes = weight_bytes.saturating_add(w.len_bytes());
        }

        Ok(Self {
            cfg: *cfg,
            layer,
            token_embd,
            output,
            head_norm,
            embed_tokens,
            shared_head_head,
            attn_norm,
            post_attention_norm,
            q_norm,
            k_norm,
            enorm,
            hnorm,
            eh_proj,
            q,
            k,
            v,
            out,
            ffn_gate,
            ffn_up,
            ffn_down,
            weight_bytes,
        })
    }

    /// Model config this MTP block was loaded against.
    pub fn config(&self) -> &Qwen35Config {
        &self.cfg
    }

    /// Trunk layer index of the MTP block (`n_layers`, 24 for the 0.8B).
    pub fn layer_index(&self) -> usize {
        self.layer
    }

    /// Bytes of `blk.{layer}` tensor payload referenced/copied by this struct
    /// (excludes shared trunk `token_embd`/`output`/`output_norm`).
    pub fn weight_bytes(&self) -> u64 {
        self.weight_bytes
    }

    /// First K-quant tensor type held by the MTP block (including shared trunk
    /// views), if any. MTP with K-quants is refused with a typed error for now.
    pub(crate) fn first_k_quant_type(&self) -> Option<GgmlType> {
        let mut refs = alloc::vec![
            &self.token_embd,
            &self.output,
            &self.eh_proj,
            &self.q,
            &self.k,
            &self.v,
            &self.out,
            &self.ffn_gate,
            &self.ffn_up,
            &self.ffn_down,
        ];
        if let Some(w) = &self.embed_tokens {
            refs.push(w);
        }
        if let Some(w) = &self.shared_head_head {
            refs.push(w);
        }
        refs.into_iter()
            .map(|w| w.ty())
            .find(|ty| ty.is_q8_k_activated())
    }

    /// MTP-layer matrix payload bytes (the part that can be repacked).
    pub fn matrix_weight_bytes(&self) -> u64 {
        let mut bytes = 0u64;
        for w in [
            &self.eh_proj,
            &self.q,
            &self.k,
            &self.v,
            &self.out,
            &self.ffn_gate,
            &self.ffn_up,
            &self.ffn_down,
        ] {
            bytes = bytes.saturating_add(w.len_bytes());
        }
        if let Some(w) = &self.embed_tokens {
            bytes = bytes.saturating_add(w.len_bytes());
        }
        if let Some(w) = &self.shared_head_head {
            bytes = bytes.saturating_add(w.len_bytes());
        }
        bytes
    }

    /// Visits every resident matrix this MTP loader holds (for Q4_0x4
    /// retagging/accounting in step 3). Shared trunk views are included so a
    /// tied embedding is retagged consistently; callers that also visit the
    /// trunk should tolerate repeated views of the same buffer.
    pub fn for_each_matrix_mut(
        &mut self,
        f: &mut dyn FnMut(&mut WeightMatrix<'a>) -> Result<(), InferenceError>,
    ) -> Result<(), InferenceError> {
        visit_matrix_mut(&mut self.token_embd, f)?;
        visit_matrix_mut(&mut self.output, f)?;
        self.for_each_own_matrix_mut(f)
    }

    /// Visits only matrices owned by the MTP block (optional
    /// `nextn.embed_tokens`/`nextn.shared_head_head` overrides and the eight
    /// MTP-layer matrices), excluding the shared trunk views so a combined
    /// model visitor counts each shared buffer once.
    pub(crate) fn for_each_own_matrix_mut(
        &mut self,
        f: &mut dyn FnMut(&mut WeightMatrix<'a>) -> Result<(), InferenceError>,
    ) -> Result<(), InferenceError> {
        if let Some(w) = self.embed_tokens.as_mut() {
            visit_matrix_mut(w, f)?;
        }
        if let Some(w) = self.shared_head_head.as_mut() {
            visit_matrix_mut(w, f)?;
        }
        for w in [
            &mut self.eh_proj,
            &mut self.q,
            &mut self.k,
            &mut self.v,
            &mut self.out,
            &mut self.ffn_gate,
            &mut self.ffn_up,
            &mut self.ffn_down,
        ] {
            visit_matrix_mut(w, f)?;
        }
        Ok(())
    }

    /// Read-only counterpart of [`Self::for_each_matrix_mut`] over every
    /// resident matrix this MTP loader holds (shared trunk views included).
    pub fn for_each_matrix(
        &self,
        f: &mut dyn FnMut(&WeightMatrix<'a>) -> Result<(), InferenceError>,
    ) -> Result<(), InferenceError> {
        visit_matrix_ref(&self.token_embd, f)?;
        visit_matrix_ref(&self.output, f)?;
        self.for_each_own_matrix(f)
    }

    /// Read-only visitor over matrices owned by the MTP block (optional
    /// `nextn.embed_tokens`/`nextn.shared_head_head` overrides and the eight
    /// MTP-layer matrices), excluding shared trunk views.
    pub(crate) fn for_each_own_matrix(
        &self,
        f: &mut dyn FnMut(&WeightMatrix<'a>) -> Result<(), InferenceError>,
    ) -> Result<(), InferenceError> {
        if let Some(w) = self.embed_tokens.as_ref() {
            visit_matrix_ref(w, f)?;
        }
        if let Some(w) = self.shared_head_head.as_ref() {
            visit_matrix_ref(w, f)?;
        }
        for w in [
            &self.eh_proj,
            &self.q,
            &self.k,
            &self.v,
            &self.out,
            &self.ffn_gate,
            &self.ffn_up,
            &self.ffn_down,
        ] {
            visit_matrix_ref(w, f)?;
        }
        Ok(())
    }

    /// Updates the shared trunk views after the trunk retagged them (for
    /// example Q4_0 -> Q4_0x4 adoption).
    pub(crate) fn sync_shared(&mut self, token_embd: WeightRef<'a>, output: WeightRef<'a>) {
        self.token_embd = token_embd;
        self.output = output;
    }

    fn embed_weight(&self) -> &WeightRef<'a> {
        self.embed_tokens.as_ref().unwrap_or(&self.token_embd)
    }

    fn lm_head_weight(&self) -> &WeightRef<'a> {
        self.shared_head_head.as_ref().unwrap_or(&self.output)
    }

    fn head_norm(&self) -> &[f32] {
        &self.head_norm
    }
}

/// One planned allocation of [`MtpState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MtpBuffer {
    pub name: &'static str,
    pub class: SessionBufferClass,
    pub bytes: u64,
}

const EMPTY_MTP_BUFFER: MtpBuffer = MtpBuffer {
    name: "",
    class: SessionBufferClass::Scratch,
    bytes: 0,
};

/// Exact contiguous-allocation plan for [`MtpState::new`].
///
/// Separate from [`crate::SessionPlan`] so MTP can be enabled per caller
/// without changing `SessionOptions`. Classes follow the frozen memory-ledger
/// decision: the MTP KV cache is `KvCache`; all scratch is `Scratch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MtpPlan {
    buffers: [MtpBuffer; MTP_PLAN_MAX_BUFFERS],
    len: usize,
    kv_cache_bytes: u64,
    recurrent_state_bytes: u64,
    conv_history_bytes: u64,
    scratch_bytes: u64,
    total_bytes: u64,
}

impl MtpPlan {
    const fn new() -> Self {
        Self {
            buffers: [EMPTY_MTP_BUFFER; MTP_PLAN_MAX_BUFFERS],
            len: 0,
            kv_cache_bytes: 0,
            recurrent_state_bytes: 0,
            conv_history_bytes: 0,
            scratch_bytes: 0,
            total_bytes: 0,
        }
    }

    fn push(
        &mut self,
        name: &'static str,
        class: SessionBufferClass,
        bytes: u64,
    ) -> Result<(), InferenceError> {
        if self.len >= MTP_PLAN_MAX_BUFFERS {
            return Err(oom());
        }
        self.buffers[self.len] = MtpBuffer { name, class, bytes };
        self.len += 1;
        self.total_bytes = self.total_bytes.checked_add(bytes).ok_or_else(oom)?;
        match class {
            SessionBufferClass::KvCache => {
                self.kv_cache_bytes = self.kv_cache_bytes.checked_add(bytes).ok_or_else(oom)?;
            }
            SessionBufferClass::Scratch => {
                self.scratch_bytes = self.scratch_bytes.checked_add(bytes).ok_or_else(oom)?;
            }
            SessionBufferClass::RecurrentState => {
                self.recurrent_state_bytes = self
                    .recurrent_state_bytes
                    .checked_add(bytes)
                    .ok_or_else(oom)?;
            }
            SessionBufferClass::ConvHistory => {
                self.conv_history_bytes =
                    self.conv_history_bytes.checked_add(bytes).ok_or_else(oom)?;
            }
        }
        Ok(())
    }

    /// Computes the exact plan for `context_len` without allocating.
    pub fn compute(cfg: &Qwen35Config, context_len: usize) -> Result<Self, InferenceError> {
        Ok(MtpLayout::compute(cfg, context_len)?.plan)
    }

    /// Computes the MTP state plan plus a speculative round snapshot
    /// (`RecurrentState` + `ConvHistory` buffers) for one frontend admission
    /// total.
    pub fn compute_with_snapshot(
        cfg: &Qwen35Config,
        context_len: usize,
        snapshot: crate::checkpoint::CheckpointPlan,
    ) -> Result<Self, InferenceError> {
        Self::compute(cfg, context_len)?.with_snapshot(snapshot)
    }

    /// Appends the speculative round snapshot's two buffers to this plan.
    pub fn with_snapshot(
        mut self,
        snapshot: crate::checkpoint::CheckpointPlan,
    ) -> Result<Self, InferenceError> {
        if !snapshot.is_needed() {
            return Ok(self);
        }
        self.push(
            "speculative_snapshot.recurrent",
            SessionBufferClass::RecurrentState,
            snapshot.recurrent_bytes,
        )?;
        self.push(
            "speculative_snapshot.conv",
            SessionBufferClass::ConvHistory,
            snapshot.conv_bytes,
        )?;
        Ok(self)
    }

    /// Appends one caller-owned speculative-loop scratch buffer (for example
    /// the Conversation's h_nextn/verify/draft buffers) so one plan and one
    /// admission covers all MTP state. Zero bytes adds nothing.
    pub fn with_extra_scratch(
        mut self,
        name: &'static str,
        bytes: u64,
    ) -> Result<Self, InferenceError> {
        if bytes == 0 {
            return Ok(self);
        }
        self.push(name, SessionBufferClass::Scratch, bytes)?;
        Ok(self)
    }

    /// Every planned buffer in allocation order.
    pub fn buffers(&self) -> &[MtpBuffer] {
        &self.buffers[..self.len]
    }

    /// MTP attention KV cache bytes (one full-attention layer).
    pub fn kv_cache_bytes(&self) -> u64 {
        self.kv_cache_bytes
    }

    /// MTP scratch bytes.
    pub fn scratch_bytes(&self) -> u64 {
        self.scratch_bytes
    }

    /// Speculative round snapshot recurrent-state bytes (`RecurrentState`).
    pub fn recurrent_state_bytes(&self) -> u64 {
        self.recurrent_state_bytes
    }

    /// Speculative round snapshot conv-history bytes (`ConvHistory`).
    pub fn conv_history_bytes(&self) -> u64 {
        self.conv_history_bytes
    }

    /// Total bytes of all MTP buffers.
    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    /// Refuses admission when the total exceeds `budget` or the largest
    /// contiguous free block, mirroring `telemetry::memory::admit_contiguous`.
    pub fn admit(
        &self,
        budget: Option<u64>,
        largest_free_block: Option<u64>,
    ) -> Result<(), InferenceError> {
        let requested = self.total_bytes();
        if budget.is_some_and(|b| requested > b)
            || largest_free_block.is_some_and(|l| requested > l)
        {
            return Err(InferenceError::OutOfMemoryBudget { requested });
        }
        Ok(())
    }
}

struct MtpLayout {
    context_len: usize,
    e_len: usize,
    concat_len: usize,
    res_len: usize,
    norm_len: usize,
    proj_len: usize,
    k_len: usize,
    v_len: usize,
    attn_out_len: usize,
    ffn_gate_len: usize,
    ffn_up_len: usize,
    logits_len: usize,
    scores_len: usize,
    head_out_len: usize,
    rope_len: usize,
    q8_len: usize,
    staging_len: usize,
    kv_elems: usize,
    plan: MtpPlan,
}

impl MtpLayout {
    fn compute(cfg: &Qwen35Config, context_len: usize) -> Result<Self, InferenceError> {
        if context_len > cfg.max_seq_len {
            return Err(invalid("context_len"));
        }
        let dim = cfg.dim;
        let hidden_dim = cfg.hidden_dim;
        let vocab = cfg.vocab_size;
        let n_heads = cfg.n_heads;
        let n_kv_heads = cfg.n_kv_heads;
        let head_dim = cfg.head_dim;
        let rope_dims = cfg.rope_dims;
        if dim == 0
            || hidden_dim == 0
            || vocab == 0
            || n_heads == 0
            || n_kv_heads == 0
            || head_dim == 0
            || !n_heads.is_multiple_of(n_kv_heads)
            || rope_dims == 0
            || rope_dims > head_dim
            || !rope_dims.is_multiple_of(2)
        {
            return Err(invalid("qwen35"));
        }
        let batch = MTP_MAX_BATCH;
        let kv_dim = mul(n_kv_heads, head_dim)?;
        let attn_heads_dim = mul(n_heads, head_dim)?;
        let q_full_rows = mul(attn_heads_dim, 2)?;
        let concat_cols = mul(dim, 2)?;

        let e_len = mul(batch, dim)?;
        let concat_len = mul(batch, concat_cols)?;
        let res_len = mul(batch, dim)?;
        let norm_len = mul(batch, dim)?;
        let proj_len = mul(batch, q_full_rows)?;
        let k_len = mul(batch, kv_dim)?;
        let v_len = mul(batch, kv_dim)?;
        let attn_out_len = mul(batch, attn_heads_dim)?;
        let ffn_gate_len = mul(batch, hidden_dim)?;
        let ffn_up_len = mul(batch, hidden_dim)?;
        let logits_len = vocab;
        let scores_len = context_len;
        let head_out_len = head_dim;
        let rope_len = rope_dims;
        let max_cols = concat_cols.max(hidden_dim).max(attn_heads_dim).max(dim);
        let q8_len = mul(
            mul(max_cols.div_ceil(compute::QK), Q8_0_BLOCK_BYTES)?,
            batch,
        )?;
        let staging_len = vocab
            .max(mul(q_full_rows, batch)?)
            .max(mul(hidden_dim, batch)?)
            .max(mul(dim, batch)?);
        let kv_elems = mul(mul(2, context_len)?, kv_dim)?;

        let mut plan = MtpPlan::new();
        plan.push("mtp.kv", SessionBufferClass::KvCache, f32_bytes(kv_elems)?)?;
        for (name, len) in [
            ("mtp.scratch.e", e_len),
            ("mtp.scratch.concat", concat_len),
            ("mtp.scratch.res", res_len),
            ("mtp.scratch.norm", norm_len),
            ("mtp.scratch.proj", proj_len),
            ("mtp.scratch.k", k_len),
            ("mtp.scratch.v", v_len),
            ("mtp.scratch.attn_out", attn_out_len),
            ("mtp.scratch.ffn_gate", ffn_gate_len),
            ("mtp.scratch.ffn_up", ffn_up_len),
            ("mtp.scratch.logits", logits_len),
            ("mtp.scratch.scores", scores_len),
            ("mtp.scratch.head_out", head_out_len),
            ("mtp.scratch.rope", rope_len),
        ] {
            plan.push(name, SessionBufferClass::Scratch, f32_bytes(len)?)?;
        }
        plan.push("mtp.scratch.q8", SessionBufferClass::Scratch, q8_len as u64)?;
        plan.push(
            "mtp.scratch.staging",
            SessionBufferClass::Scratch,
            f32_bytes(staging_len)?,
        )?;

        Ok(Self {
            context_len,
            e_len,
            concat_len,
            res_len,
            norm_len,
            proj_len,
            k_len,
            v_len,
            attn_out_len,
            ffn_gate_len,
            ffn_up_len,
            logits_len,
            scores_len,
            head_out_len,
            rope_len,
            q8_len,
            staging_len,
            kv_elems,
            plan,
        })
    }
}

#[derive(Debug)]
struct MtpScratch {
    e: Vec<f32>,
    concat: Vec<f32>,
    res: Vec<f32>,
    norm: Vec<f32>,
    proj: Vec<f32>,
    k: Vec<f32>,
    v: Vec<f32>,
    attn_out: Vec<f32>,
    ffn_gate: Vec<f32>,
    ffn_up: Vec<f32>,
    logits: Vec<f32>,
    scores: Vec<f32>,
    head_out: Vec<f32>,
    rope: Vec<f32>,
    q8: Vec<u8>,
    staging: Vec<AtomicU32>,
}

/// Per-speculative-session MTP state: one full-attention layer's KV cache,
/// scratch buffers and prefix/draft position bookkeeping.
///
/// `valid_prefix` is the number of committed target positions whose MTP KV is
/// valid (`0..valid_prefix`). `next_draft_pos` is the next position expected
/// by [`MtpState::draft_step`] inside an active draft sequence, or
/// `valid_prefix` when no draft is active. Positions `>= valid_prefix` are
/// stale outside an active draft sequence and are always overwritten before
/// being read; no KV snapshot is needed.
#[derive(Debug)]
pub struct MtpState {
    cfg: Qwen35Config,
    context_len: usize,
    valid_prefix: usize,
    next_draft_pos: usize,
    theta_scale: f32,
    attn_scale: f32,
    kv: Vec<f32>,
    scratch: MtpScratch,
}

impl MtpState {
    /// Exact buffer plan for `context_len` without allocating.
    pub fn plan(cfg: &Qwen35Config, context_len: usize) -> Result<MtpPlan, InferenceError> {
        MtpPlan::compute(cfg, context_len)
    }

    /// Allocates all MTP state buffers fallibly.
    pub fn new(weights: &MtpWeights<'_>, context_len: usize) -> Result<Self, InferenceError> {
        refuse_k_quant(weights)?;
        let layout = MtpLayout::compute(&weights.cfg, context_len)?;
        Self::from_layout(weights.cfg, &layout)
    }

    /// Admission-checked allocation: refuses before allocating when the
    /// exact plan exceeds `budget` or `largest_free_block`.
    pub fn try_new(
        weights: &MtpWeights<'_>,
        context_len: usize,
        budget: Option<u64>,
        largest_free_block: Option<u64>,
    ) -> Result<Self, InferenceError> {
        refuse_k_quant(weights)?;
        let layout = MtpLayout::compute(&weights.cfg, context_len)?;
        layout.plan.admit(budget, largest_free_block)?;
        Self::from_layout(weights.cfg, &layout)
    }

    fn from_layout(cfg: Qwen35Config, layout: &MtpLayout) -> Result<Self, InferenceError> {
        let kv = crate::alloc_f32(layout.kv_elems)?;
        let scratch = MtpScratch {
            e: crate::alloc_f32(layout.e_len)?,
            concat: crate::alloc_f32(layout.concat_len)?,
            res: crate::alloc_f32(layout.res_len)?,
            norm: crate::alloc_f32(layout.norm_len)?,
            proj: crate::alloc_f32(layout.proj_len)?,
            k: crate::alloc_f32(layout.k_len)?,
            v: crate::alloc_f32(layout.v_len)?,
            attn_out: crate::alloc_f32(layout.attn_out_len)?,
            ffn_gate: crate::alloc_f32(layout.ffn_gate_len)?,
            ffn_up: crate::alloc_f32(layout.ffn_up_len)?,
            logits: crate::alloc_f32(layout.logits_len)?,
            scores: crate::alloc_f32(layout.scores_len)?,
            head_out: crate::alloc_f32(layout.head_out_len)?,
            rope: crate::alloc_f32(layout.rope_len)?,
            q8: crate::alloc_u8(layout.q8_len)?,
            staging: crate::alloc_atomics(layout.staging_len)?,
        };
        Ok(Self {
            cfg,
            context_len: layout.context_len,
            valid_prefix: 0,
            next_draft_pos: 0,
            theta_scale: rope_theta_scale(cfg.rope_theta, cfg.rope_dims),
            attn_scale: 1.0 / compute::math::sqrtf(cfg.head_dim as f32),
            kv,
            scratch,
        })
    }

    /// Configured context length (KV capacity in positions).
    pub fn context_len(&self) -> usize {
        self.context_len
    }

    /// Number of committed target positions with valid MTP KV.
    pub fn valid_prefix(&self) -> usize {
        self.valid_prefix
    }

    /// Next position expected by [`Self::draft_step`].
    pub fn next_draft_pos(&self) -> usize {
        self.next_draft_pos
    }

    /// Actual allocated bytes `(kv_cache, scratch)` for ledger/memory tests.
    pub fn memory_bytes(&self) -> (u64, u64) {
        let s = &self.scratch;
        let scratch = (s.e.len() as u64)
            .saturating_add(s.concat.len() as u64)
            .saturating_add(s.res.len() as u64)
            .saturating_add(s.norm.len() as u64)
            .saturating_add(s.proj.len() as u64)
            .saturating_add(s.k.len() as u64)
            .saturating_add(s.v.len() as u64)
            .saturating_add(s.attn_out.len() as u64)
            .saturating_add(s.ffn_gate.len() as u64)
            .saturating_add(s.ffn_up.len() as u64)
            .saturating_add(s.logits.len() as u64)
            .saturating_add(s.scores.len() as u64)
            .saturating_add(s.head_out.len() as u64)
            .saturating_add(s.rope.len() as u64)
            .saturating_mul(4)
            .saturating_add(s.q8.len() as u64)
            .saturating_add((s.staging.len() as u64).saturating_mul(4));
        ((self.kv.len() as u64).saturating_mul(4), scratch)
    }

    /// Logits from the most recent [`Self::draft_step`] (`vocab_size` f32s).
    pub fn logits(&self) -> &[f32] {
        self.scratch.logits.as_slice()
    }

    /// Resets the MTP prefix to empty (position 0). KV slots become stale and
    /// are overwritten by the next catch-up/draft; no clearing copy is paid.
    pub fn reset(&mut self) {
        self.valid_prefix = 0;
        self.next_draft_pos = 0;
    }

    /// Abandons an active draft sequence: the next `draft_step` must start at
    /// the committed `valid_prefix`. Draft KV positions are stale.
    pub fn abort_drafts(&mut self) {
        self.next_draft_pos = self.valid_prefix;
    }

    /// Rewinds the committed MTP prefix to `prefix` (`<= valid_prefix`) after
    /// a target rollback/restore. Slots at and past `prefix` become stale and
    /// are overwritten by the next catch-up; existing slots below `prefix`
    /// stay valid because catch-up only ever wrote forward from the old
    /// prefix.
    pub fn rewind_to(&mut self, prefix: usize) -> Result<(), InferenceError> {
        if prefix > self.valid_prefix || prefix > self.context_len {
            return Err(invalid("mtp rewind"));
        }
        self.valid_prefix = prefix;
        self.next_draft_pos = prefix;
        Ok(())
    }

    fn check_weights(&self, weights: &MtpWeights<'_>) -> Result<(), InferenceError> {
        if weights.cfg != self.cfg {
            return Err(invalid("mtp weights"));
        }
        refuse_k_quant(weights)
    }

    /// Fills MTP KV for `tokens.len()` consecutive committed positions at
    /// `base_pos == valid_prefix`. `h_rows` is flat `[token][dim]` target
    /// `h_nextn` rows where row `i` is the target hidden at position
    /// `base_pos + i - 1` (the preceding position; position 0 uses a zero row,
    /// matching llama.cpp's zero-initialized pending hidden).
    ///
    /// Logits are not computed and no output hidden is returned. On
    /// cancellation the hook returns `Err(Cancelled)` before any token is
    /// applied and `valid_prefix` is unchanged.
    #[allow(clippy::too_many_arguments)]
    pub fn catch_up_batch(
        &mut self,
        weights: &MtpWeights<'_>,
        tokens: &[u32],
        h_rows: &[f32],
        base_pos: usize,
        exec: &CpuExecutor<'_, dyn Backend + '_>,
        pool: &dyn WorkerPool,
        hook: &mut dyn StepHook,
    ) -> Result<(), InferenceError> {
        self.check_weights(weights)?;
        if tokens.is_empty() {
            return Err(InferenceError::EmptyInput);
        }
        if tokens.len() > MTP_MAX_BATCH {
            return Err(invalid("mtp batch"));
        }
        if base_pos != self.valid_prefix {
            return Err(invalid("mtp prefix"));
        }
        let end = base_pos.checked_add(tokens.len()).ok_or_else(oom)?;
        if end > self.context_len {
            return Err(InferenceError::ContextExhausted);
        }
        let need = mul(tokens.len(), self.cfg.dim)?;
        if h_rows.len() != need {
            return Err(invalid("mtp h rows"));
        }
        for &tok in tokens {
            if tok as usize >= self.cfg.vocab_size {
                return Err(InferenceError::TokenOutOfRange(tok));
            }
        }
        self.forward(
            weights, tokens, h_rows, base_pos, exec, pool, hook, None, false,
        )?;
        self.valid_prefix = end;
        self.next_draft_pos = end;
        Ok(())
    }

    /// Runs one single-token MTP draft step at `pos` using the token at that
    /// position and its paired hidden row `h` (target `h_nextn` for the first
    /// token of a round, or the previous `draft_step`'s hidden output for
    /// subsequent draft tokens). Writes the MTP head hidden (`d` f32s, the
    /// `shared_head_norm` output) into `out_h`, computes the tied/shared LM
    /// head logits into [`Self::logits`], and returns the greedy argmax token.
    ///
    /// `pos` must be `valid_prefix` (starting a fresh draft sequence) or
    /// `next_draft_pos` (continuing the active sequence). On cancellation the
    /// hook returns `Err(Cancelled)` before any state change.
    #[allow(clippy::too_many_arguments)]
    pub fn draft_step(
        &mut self,
        weights: &MtpWeights<'_>,
        token: u32,
        h: &[f32],
        pos: usize,
        exec: &CpuExecutor<'_, dyn Backend + '_>,
        pool: &dyn WorkerPool,
        hook: &mut dyn StepHook,
        out_h: &mut [f32],
    ) -> Result<u32, InferenceError> {
        self.check_weights(weights)?;
        if token as usize >= self.cfg.vocab_size {
            return Err(InferenceError::TokenOutOfRange(token));
        }
        if h.len() != self.cfg.dim {
            return Err(invalid("mtp h"));
        }
        if out_h.len() != self.cfg.dim {
            return Err(invalid("mtp out_h"));
        }
        if pos != self.valid_prefix && pos != self.next_draft_pos {
            return Err(invalid("mtp draft position"));
        }
        if pos >= self.context_len {
            return Err(InferenceError::ContextExhausted);
        }
        let tokens = [token];
        self.forward(
            weights,
            &tokens,
            h,
            pos,
            exec,
            pool,
            hook,
            Some(out_h),
            true,
        )?;
        self.next_draft_pos = pos.checked_add(1).ok_or_else(oom)?;
        Ok(greedy_argmax(self.scratch.logits.as_slice()))
    }

    /// [`Self::forward_unchecked`], refused if the backend lost rows: the
    /// prefix then stays.
    #[allow(clippy::too_many_arguments)]
    fn forward(
        &mut self,
        weights: &MtpWeights<'_>,
        tokens: &[u32],
        h_rows: &[f32],
        base_pos: usize,
        exec: &CpuExecutor<'_, dyn Backend + '_>,
        pool: &dyn WorkerPool,
        hook: &mut dyn StepHook,
        out_hidden: Option<&mut [f32]>,
        want_logits: bool,
    ) -> Result<(), InferenceError> {
        let r = self.forward_unchecked(
            weights,
            tokens,
            h_rows,
            base_pos,
            exec,
            pool,
            hook,
            out_hidden,
            want_logits,
        );
        if exec.kernel().lost() {
            return Err(crate::BACKEND_LOST);
        }
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn forward_unchecked(
        &mut self,
        weights: &MtpWeights<'_>,
        tokens: &[u32],
        h_rows: &[f32],
        base_pos: usize,
        exec: &CpuExecutor<'_, dyn Backend + '_>,
        pool: &dyn WorkerPool,
        hook: &mut dyn StepHook,
        out_hidden: Option<&mut [f32]>,
        want_logits: bool,
    ) -> Result<(), InferenceError> {
        let cfg = self.cfg;
        let d = cfg.dim;
        let hidden_dim = cfg.hidden_dim;
        let vocab = cfg.vocab_size;
        let n_heads = cfg.n_heads;
        let n_kv_heads = cfg.n_kv_heads;
        let hd = cfg.head_dim;
        let rope_dims = cfg.rope_dims;
        let eps = cfg.rms_eps;
        let attn_heads_dim = mul(n_heads, hd)?;
        let q_full_rows = mul(attn_heads_dim, 2)?;
        let kv_dim = mul(n_kv_heads, hd)?;
        let group = n_heads / n_kv_heads;
        let n = tokens.len();
        if n == 0 || n > MTP_MAX_BATCH {
            return Err(invalid("mtp batch"));
        }
        if base_pos
            .checked_add(n)
            .is_none_or(|end| end > self.context_len)
        {
            return Err(InferenceError::ContextExhausted);
        }
        if h_rows.len() != mul(n, d)? {
            return Err(invalid("mtp h rows"));
        }
        if want_logits && out_hidden.is_none() {
            return Err(invalid("mtp out_h"));
        }
        if let Some(h) = out_hidden.as_deref() {
            if h.len() != d {
                return Err(invalid("mtp out_h"));
            }
        }
        for &tok in tokens {
            if tok as usize >= vocab {
                return Err(InferenceError::TokenOutOfRange(tok));
            }
        }

        // One MTP layer: check cancellation before any KV/state mutation.
        if !hook.between_layers(weights.layer_index()) {
            return Err(InferenceError::Cancelled);
        }

        let kv = &mut self.kv;
        let scratch = &mut self.scratch;
        let MtpScratch {
            e,
            concat,
            res,
            norm,
            proj,
            k,
            v,
            attn_out,
            ffn_gate,
            ffn_up,
            logits,
            scores,
            head_out,
            rope,
            q8,
            staging,
        } = scratch;
        let staging = staging.as_slice();
        let ctx = self.context_len;
        let theta_scale = self.theta_scale;
        let attn_scale = self.attn_scale;

        for (ti, &tok) in tokens.iter().enumerate() {
            crate::weights::dequantize_token_row(
                None,
                weights.embed_weight(),
                tok as usize,
                &mut e[ti * d..(ti + 1) * d],
            )?;
        }
        for ti in 0..n {
            let r = ti * d..(ti + 1) * d;
            let h_row = &h_rows[r.clone()];
            exec.rmsnorm(
                &mut concat[ti * 2 * d..ti * 2 * d + d],
                &e[r.clone()],
                &weights.enorm,
                eps,
            );
            exec.rmsnorm(
                &mut concat[ti * 2 * d + d..(ti + 1) * 2 * d],
                h_row,
                &weights.hnorm,
                eps,
            );
        }
        {
            let cols = 2 * d;
            let need = crate::needs_q8(weights.eh_proj.ty());
            let xq = quantize_rows(exec, concat, cols, n, need, q8);
            matmul_mtp(
                exec,
                pool,
                &weights.eh_proj,
                &concat[..n * cols],
                xq,
                n,
                d,
                &mut res[..n * d],
                staging,
            )?;
        }
        for ti in 0..n {
            let r = ti * d..(ti + 1) * d;
            exec.rmsnorm(&mut norm[r.clone()], &res[r], &weights.attn_norm, eps);
        }
        {
            let need = crate::needs_q8(weights.q.ty())
                || crate::needs_q8(weights.k.ty())
                || crate::needs_q8(weights.v.ty());
            let xq = quantize_rows(exec, norm, d, n, need, q8);
            matmul_mtp(
                exec,
                pool,
                &weights.q,
                &norm[..n * d],
                xq,
                n,
                q_full_rows,
                &mut proj[..n * q_full_rows],
                staging,
            )?;
            matmul_mtp(
                exec,
                pool,
                &weights.k,
                &norm[..n * d],
                xq,
                n,
                kv_dim,
                &mut k[..n * kv_dim],
                staging,
            )?;
            matmul_mtp(
                exec,
                pool,
                &weights.v,
                &norm[..n * d],
                xq,
                n,
                kv_dim,
                &mut v[..n * kv_dim],
                staging,
            )?;
        }

        let v_half = ctx * kv_dim;
        for ti in 0..n {
            let pos = base_pos + ti;
            let kv_len = pos + 1;
            let proj_row = &mut proj[ti * q_full_rows..(ti + 1) * q_full_rows];
            let k_row = &mut k[ti * kv_dim..(ti + 1) * kv_dim];
            let v_row = &v[ti * kv_dim..(ti + 1) * kv_dim];
            for h in 0..n_heads {
                let q_off = h * 2 * hd;
                exec.rmsnorm(
                    &mut head_out[..hd],
                    &proj_row[q_off..q_off + hd],
                    &weights.q_norm,
                    eps,
                );
                proj_row[q_off..q_off + hd].copy_from_slice(&head_out[..hd]);
            }
            for kvh in 0..n_kv_heads {
                let off = kvh * hd;
                exec.rmsnorm(
                    &mut head_out[..hd],
                    &k_row[off..off + hd],
                    &weights.k_norm,
                    eps,
                );
                k_row[off..off + hd].copy_from_slice(&head_out[..hd]);
            }
            rope_build_cache(pos, rope_dims, theta_scale, &mut rope[..rope_dims]);
            for h in 0..n_heads {
                let q_off = h * 2 * hd;
                apply_rope(
                    &mut proj_row[q_off..q_off + hd],
                    rope_dims,
                    &rope[..rope_dims],
                );
            }
            for kvh in 0..n_kv_heads {
                let off = kvh * hd;
                apply_rope(&mut k_row[off..off + hd], rope_dims, &rope[..rope_dims]);
            }
            for kvh in 0..n_kv_heads {
                let off = kvh * hd;
                let k_dst = kvh * ctx * hd + pos * hd;
                kv[k_dst..k_dst + hd].copy_from_slice(&k_row[off..off + hd]);
                let v_dst = v_half + kvh * ctx * hd + pos * hd;
                kv[v_dst..v_dst + hd].copy_from_slice(&v_row[off..off + hd]);
            }
            for h in 0..n_heads {
                let kvh = h / group;
                let k_base = kvh * ctx * hd;
                let v_base = v_half + kvh * ctx * hd;
                let q_off = h * 2 * hd;
                let out_base = ti * attn_heads_dim + h * hd;
                exec.attention_head(
                    &proj_row[q_off..q_off + hd],
                    &kv[k_base..k_base + kv_len * hd],
                    &kv[v_base..v_base + kv_len * hd],
                    kv_len,
                    hd,
                    attn_scale,
                    &mut scores[..kv_len],
                    &mut attn_out[out_base..out_base + hd],
                );
                let gate_off = q_off + hd;
                for i in 0..hd {
                    let g = sigmoid(proj_row[gate_off + i]);
                    attn_out[out_base + i] *= g;
                }
            }
        }
        {
            let need = crate::needs_q8(weights.out.ty());
            let xq = quantize_rows(
                exec,
                &attn_out[..n * attn_heads_dim],
                attn_heads_dim,
                n,
                need,
                q8,
            );
            matmul_mtp(
                exec,
                pool,
                &weights.out,
                &attn_out[..n * attn_heads_dim],
                xq,
                n,
                d,
                &mut norm[..n * d],
                staging,
            )?;
            for ti in 0..n {
                let r = ti * d..(ti + 1) * d;
                for i in 0..d {
                    res[r.start + i] += norm[r.start + i];
                }
            }
        }
        for ti in 0..n {
            let r = ti * d..(ti + 1) * d;
            exec.rmsnorm(
                &mut norm[r.clone()],
                &res[r],
                &weights.post_attention_norm,
                eps,
            );
        }
        {
            let need =
                crate::needs_q8(weights.ffn_gate.ty()) || crate::needs_q8(weights.ffn_up.ty());
            let xq = quantize_rows(exec, &norm[..n * d], d, n, need, q8);
            matmul_mtp(
                exec,
                pool,
                &weights.ffn_gate,
                &norm[..n * d],
                xq,
                n,
                hidden_dim,
                &mut ffn_gate[..n * hidden_dim],
                staging,
            )?;
            matmul_mtp(
                exec,
                pool,
                &weights.ffn_up,
                &norm[..n * d],
                xq,
                n,
                hidden_dim,
                &mut ffn_up[..n * hidden_dim],
                staging,
            )?;
        }
        for ti in 0..n {
            let r = ti * hidden_dim..(ti + 1) * hidden_dim;
            exec.silu_mul(&mut ffn_gate[r.clone()], &ffn_up[r]);
        }
        {
            let need = crate::needs_q8(weights.ffn_down.ty());
            let xq = quantize_rows(exec, &ffn_gate[..n * hidden_dim], hidden_dim, n, need, q8);
            matmul_mtp(
                exec,
                pool,
                &weights.ffn_down,
                &ffn_gate[..n * hidden_dim],
                xq,
                n,
                d,
                &mut norm[..n * d],
                staging,
            )?;
            for ti in 0..n {
                let r = ti * d..(ti + 1) * d;
                for i in 0..d {
                    res[r.start + i] += norm[r.start + i];
                }
            }
        }

        if want_logits || out_hidden.is_some() {
            let out_h = out_hidden.ok_or_else(|| invalid("mtp out_h"))?;
            let last = (n - 1) * d..n * d;
            let head_w = weights.head_norm();
            exec.rmsnorm(out_h, &res[last], head_w, eps);
            if want_logits {
                let head = weights.lm_head_weight();
                let need = crate::needs_q8(head.ty());
                let xq = quantize_rows(exec, out_h, d, 1, need, q8);
                matmul_mtp(
                    exec,
                    pool,
                    head,
                    out_h,
                    xq,
                    1,
                    vocab,
                    &mut logits[..vocab],
                    staging,
                )?;
            }
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn matmul_mtp(
    exec: &CpuExecutor<'_, dyn Backend + '_>,
    pool: &dyn WorkerPool,
    w: &WeightRef<'_>,
    x: &[f32],
    xq: Option<&[u8]>,
    tokens: usize,
    rows: usize,
    out: &mut [f32],
    staging: &[AtomicU32],
) -> Result<(), InferenceError> {
    let Some(m) = w.resident() else {
        return Err(invalid("mtp weights must be resident"));
    };
    if m.rows() != rows {
        return Err(InferenceError::Model(GgufError::BadTensorShape));
    }
    crate::matmul_pooled(exec, pool, m, x, xq, None, tokens, rows, out, staging);
    Ok(())
}

fn quantize_rows<'q>(
    exec: &CpuExecutor<'_, dyn Backend + '_>,
    x: &[f32],
    cols: usize,
    n: usize,
    need: bool,
    q8: &'q mut [u8],
) -> Option<&'q [u8]> {
    if !need {
        return None;
    }
    let qrow = cols / 32 * Q8_0_BLOCK_BYTES;
    for t in 0..n {
        exec.quantize_row_q8_0(
            &x[t * cols..(t + 1) * cols],
            &mut q8[t * qrow..(t + 1) * qrow],
        );
    }
    Some(&q8[..n * qrow])
}

fn expf(x: f32) -> f32 {
    compute::math::expf(x)
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + expf(-x))
}

/// Per-pair theta multiplier for IMROPE text positions:
/// `rope_theta^(-2/rope_dims)` (same formula as `qwen35.rs`).
fn rope_theta_scale(theta: f32, rope_dims: usize) -> f32 {
    if rope_dims == 0 {
        1.0
    } else {
        let arg = (-2.0 / rope_dims as f64) * crate::math::ln_f64(f64::from(theta));
        compute::math::expf(arg as f32)
    }
}

/// Fills the per-token RoPE cache (`cos[0..half]`, `sin[half..2*half]`)
/// using NeoX ordering (`pair i` rotates `(v[i], v[i + half])`), matching
/// the Qwen3.5 trunk attention implementation.
fn rope_build_cache(pos: usize, rope_dims: usize, theta_scale: f32, cache: &mut [f32]) {
    let half = rope_dims / 2;
    debug_assert!(rope_dims.is_multiple_of(2));
    debug_assert!(cache.len() >= rope_dims);
    let mut theta = pos as f32;
    for i in 0..half {
        let (sin_t, cos_t) = crate::math::sin_cos_f32(theta);
        cache[i] = cos_t;
        cache[half + i] = sin_t;
        theta *= theta_scale;
    }
}

fn apply_rope(v: &mut [f32], rope_dims: usize, cache: &[f32]) {
    let half = rope_dims / 2;
    for i in 0..half {
        let cos_t = cache[i];
        let sin_t = cache[half + i];
        let x0 = v[i];
        let x1 = v[i + half];
        v[i] = x0 * cos_t - x1 * sin_t;
        v[i + half] = x0 * sin_t + x1 * cos_t;
    }
}

/// Greedy argmax with the exact policy of `SamplerConfig::GREEDY`: strict `>`
/// comparisons, ties keep the lowest id, NaNs never win (a NaN at index 0
/// yields token 0), empty logits yield 0.
pub fn greedy_argmax(logits: &[f32]) -> u32 {
    let Some(&first) = logits.first() else {
        return 0;
    };
    let mut best_id = 0usize;
    let mut best = first;
    for (i, &v) in logits.iter().enumerate().skip(1) {
        if v > best {
            best = v;
            best_id = i;
        }
    }
    best_id as u32
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::{Model, NoHook};
    use alloc::format;
    use alloc::string::String;
    use alloc::vec;
    use backend_api::OpCounters;
    use backend_scalar::Scalar;
    use model_format::{Gguf, Limits, Qwen35Ssm};
    use platform_api::InlinePool;
    use std::path::PathBuf;

    const VOCAB: usize = 8;
    const DIM: usize = 16;
    const HIDDEN: usize = 24;
    const N_LAYERS: usize = 2;
    const MAX_SEQ: usize = 32;
    const N_HEADS: usize = 2;
    const N_KV_HEADS: usize = 1;
    const HEAD_DIM: usize = 8;
    const ROPE_DIMS: usize = 4;
    const CONV_KERNEL: usize = 4;
    const STATE: usize = 4;
    const GROUPS: usize = 2;
    const V_HEADS: usize = 2;
    const INNER: usize = V_HEADS * STATE;

    fn synthetic_config() -> Qwen35Config {
        let mut recurrent = [false; model_format::QWEN35_MAX_LAYERS];
        recurrent[0] = true;
        recurrent[1] = false;
        recurrent[2] = false;
        Qwen35Config {
            vocab_size: VOCAB,
            dim: DIM,
            hidden_dim: HIDDEN,
            n_layers: N_LAYERS,
            n_layers_all: N_LAYERS + 1,
            n_heads: N_HEADS,
            n_kv_heads: N_KV_HEADS,
            head_dim: HEAD_DIM,
            rope_dims: ROPE_DIMS,
            rope_sections: [1, 1, 0, 0],
            rope_theta: 10_000.0,
            rms_eps: 1e-5,
            max_seq_len: MAX_SEQ,
            ssm: Qwen35Ssm {
                conv_kernel: CONV_KERNEL,
                state_size: STATE,
                groups: GROUPS,
                v_heads: V_HEADS,
                inner: INNER,
            },
            recurrent,
            tied_embeddings: true,
        }
    }

    fn push_str(out: &mut Vec<u8>, s: &str) {
        out.extend_from_slice(&(s.len() as u64).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    fn kv_str(out: &mut Vec<u8>, key: &str, val: &str) {
        push_str(out, key);
        out.extend_from_slice(&8u32.to_le_bytes());
        push_str(out, val);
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

    fn gen(seed: u64, n: usize, scale: f32, bias: f32) -> Vec<f32> {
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

    #[derive(Clone)]
    struct Entry {
        name: String,
        dims: Vec<u64>,
        ty: u32,
        data: Vec<u8>,
    }

    fn f32_entry(name: impl Into<String>, dims: Vec<u64>, vals: &[f32]) -> Entry {
        let mut data = Vec::with_capacity(vals.len() * 4);
        for &v in vals {
            data.extend_from_slice(&v.to_le_bytes());
        }
        Entry {
            name: name.into(),
            dims,
            ty: 0,
            data,
        }
    }

    fn build_entries(cfg: &Qwen35Config, with_optionals: bool) -> Vec<Entry> {
        let mut entries: Vec<Entry> = Vec::new();
        let mut seed = 100u64;
        entries.push(f32_entry(
            "token_embd.weight",
            vec![cfg.dim as u64, cfg.vocab_size as u64],
            &gen(1, cfg.vocab_size * cfg.dim, 0.2, 0.0),
        ));
        entries.push(f32_entry(
            "output_norm.weight",
            vec![cfg.dim as u64],
            &gen(2, cfg.dim, 0.05, 1.0),
        ));
        let key_dim = cfg.ssm.groups * cfg.ssm.state_size;
        let conv_channels = 2 * key_dim + cfg.ssm.inner;
        let qkvz_rows = conv_channels + cfg.ssm.inner;
        let attn_heads_dim = cfg.n_heads * cfg.head_dim;
        let kv_dim = cfg.n_kv_heads * cfg.head_dim;
        let mut add_mat = |entries: &mut Vec<Entry>, name: String, rows: usize, cols: usize| {
            seed += 1;
            entries.push(f32_entry(
                name,
                vec![cols as u64, rows as u64],
                &gen(seed, rows * cols, 0.08, 0.0),
            ));
        };
        for i in 0..cfg.n_layers {
            entries.push(f32_entry(
                format!("blk.{i}.attn_norm.weight"),
                vec![cfg.dim as u64],
                &gen(10 + i as u64 * 30 + 1, cfg.dim, 0.05, 1.0),
            ));
            entries.push(f32_entry(
                format!("blk.{i}.post_attention_norm.weight"),
                vec![cfg.dim as u64],
                &gen(10 + i as u64 * 30 + 2, cfg.dim, 0.05, 1.0),
            ));
            add_mat(
                &mut entries,
                format!("blk.{i}.ffn_gate.weight"),
                cfg.hidden_dim,
                cfg.dim,
            );
            add_mat(
                &mut entries,
                format!("blk.{i}.ffn_up.weight"),
                cfg.hidden_dim,
                cfg.dim,
            );
            add_mat(
                &mut entries,
                format!("blk.{i}.ffn_down.weight"),
                cfg.dim,
                cfg.hidden_dim,
            );
            if cfg.recurrent[i] {
                add_mat(
                    &mut entries,
                    format!("blk.{i}.attn_qkv_gate.weight"),
                    qkvz_rows,
                    cfg.dim,
                );
                entries.push(f32_entry(
                    format!("blk.{i}.ssm_conv1d.weight"),
                    vec![cfg.ssm.conv_kernel as u64, conv_channels as u64],
                    &gen(
                        100 + i as u64,
                        cfg.ssm.conv_kernel * conv_channels,
                        0.1,
                        0.0,
                    ),
                ));
                entries.push(f32_entry(
                    format!("blk.{i}.ssm_a"),
                    vec![cfg.ssm.v_heads as u64],
                    &gen(200 + i as u64, cfg.ssm.v_heads, 0.05, -0.5),
                ));
                entries.push(f32_entry(
                    format!("blk.{i}.ssm_dt.bias"),
                    vec![cfg.ssm.v_heads as u64],
                    &gen(300 + i as u64, cfg.ssm.v_heads, 0.1, 0.0),
                ));
                add_mat(
                    &mut entries,
                    format!("blk.{i}.ssm_beta_alpha.weight"),
                    cfg.ssm.v_heads * 2,
                    cfg.dim,
                );
                entries.push(f32_entry(
                    format!("blk.{i}.ssm_norm.weight"),
                    vec![cfg.ssm.state_size as u64],
                    &gen(400 + i as u64, cfg.ssm.state_size, 0.05, 1.0),
                ));
                add_mat(
                    &mut entries,
                    format!("blk.{i}.ssm_out.weight"),
                    cfg.dim,
                    cfg.ssm.inner,
                );
            } else {
                add_mat(
                    &mut entries,
                    format!("blk.{i}.attn_q.weight"),
                    attn_heads_dim * 2,
                    cfg.dim,
                );
                add_mat(
                    &mut entries,
                    format!("blk.{i}.attn_k.weight"),
                    kv_dim,
                    cfg.dim,
                );
                add_mat(
                    &mut entries,
                    format!("blk.{i}.attn_v.weight"),
                    kv_dim,
                    cfg.dim,
                );
                entries.push(f32_entry(
                    format!("blk.{i}.attn_q_norm.weight"),
                    vec![cfg.head_dim as u64],
                    &gen(500 + i as u64, cfg.head_dim, 0.05, 1.0),
                ));
                entries.push(f32_entry(
                    format!("blk.{i}.attn_k_norm.weight"),
                    vec![cfg.head_dim as u64],
                    &gen(600 + i as u64, cfg.head_dim, 0.05, 1.0),
                ));
                add_mat(
                    &mut entries,
                    format!("blk.{i}.attn_output.weight"),
                    cfg.dim,
                    attn_heads_dim,
                );
            }
        }

        // One MTP block at layer cfg.n_layers (single-nextn-layer model).
        let il = cfg.n_layers;
        entries.push(f32_entry(
            format!("blk.{il}.attn_norm.weight"),
            vec![cfg.dim as u64],
            &gen(1000, cfg.dim, 0.05, 1.0),
        ));
        entries.push(f32_entry(
            format!("blk.{il}.post_attention_norm.weight"),
            vec![cfg.dim as u64],
            &gen(1001, cfg.dim, 0.05, 1.0),
        ));
        entries.push(f32_entry(
            format!("blk.{il}.nextn.enorm.weight"),
            vec![cfg.dim as u64],
            &gen(1002, cfg.dim, 0.05, 1.0),
        ));
        entries.push(f32_entry(
            format!("blk.{il}.nextn.hnorm.weight"),
            vec![cfg.dim as u64],
            &gen(1003, cfg.dim, 0.05, 1.0),
        ));
        entries.push(f32_entry(
            format!("blk.{il}.nextn.shared_head_norm.weight"),
            vec![cfg.dim as u64],
            &gen(1004, cfg.dim, 0.05, 1.0),
        ));
        entries.push(f32_entry(
            format!("blk.{il}.attn_q_norm.weight"),
            vec![cfg.head_dim as u64],
            &gen(1005, cfg.head_dim, 0.05, 1.0),
        ));
        entries.push(f32_entry(
            format!("blk.{il}.attn_k_norm.weight"),
            vec![cfg.head_dim as u64],
            &gen(1006, cfg.head_dim, 0.05, 1.0),
        ));
        add_mat(
            &mut entries,
            format!("blk.{il}.nextn.eh_proj.weight"),
            cfg.dim,
            2 * cfg.dim,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.attn_q.weight"),
            attn_heads_dim * 2,
            cfg.dim,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.attn_k.weight"),
            kv_dim,
            cfg.dim,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.attn_v.weight"),
            kv_dim,
            cfg.dim,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.attn_output.weight"),
            cfg.dim,
            attn_heads_dim,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.ffn_gate.weight"),
            cfg.hidden_dim,
            cfg.dim,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.ffn_up.weight"),
            cfg.hidden_dim,
            cfg.dim,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.ffn_down.weight"),
            cfg.dim,
            cfg.hidden_dim,
        );
        if with_optionals {
            entries.push(f32_entry(
                format!("blk.{il}.nextn.embed_tokens.weight"),
                vec![cfg.dim as u64, cfg.vocab_size as u64],
                &gen(1007, cfg.vocab_size * cfg.dim, 0.2, 0.0),
            ));
            entries.push(f32_entry(
                format!("blk.{il}.nextn.shared_head_head.weight"),
                vec![cfg.dim as u64, cfg.vocab_size as u64],
                &gen(1008, cfg.vocab_size * cfg.dim, 0.2, 0.0),
            ));
        }
        entries
    }

    fn encode_gguf(cfg: &Qwen35Config, entries: &[Entry]) -> Vec<u8> {
        let mut kv = Vec::new();
        kv_str(&mut kv, "general.architecture", "qwen35");
        kv_u32(&mut kv, "qwen35.block_count", cfg.n_layers_all as u32);
        kv_u32(&mut kv, "qwen35.context_length", cfg.max_seq_len as u32);
        kv_u32(&mut kv, "qwen35.embedding_length", cfg.dim as u32);
        kv_u32(&mut kv, "qwen35.feed_forward_length", cfg.hidden_dim as u32);
        kv_u32(&mut kv, "qwen35.attention.head_count", cfg.n_heads as u32);
        kv_u32(
            &mut kv,
            "qwen35.attention.head_count_kv",
            cfg.n_kv_heads as u32,
        );
        kv_u32(&mut kv, "qwen35.attention.key_length", cfg.head_dim as u32);
        kv_u32(
            &mut kv,
            "qwen35.attention.value_length",
            cfg.head_dim as u32,
        );
        kv_u32(
            &mut kv,
            "qwen35.nextn_predict_layers",
            (cfg.n_layers_all - cfg.n_layers) as u32,
        );
        kv_u32(&mut kv, "qwen35.rope.dimension_count", cfg.rope_dims as u32);
        kv_u32(
            &mut kv,
            "qwen35.ssm.conv_kernel",
            cfg.ssm.conv_kernel as u32,
        );
        kv_u32(&mut kv, "qwen35.ssm.state_size", cfg.ssm.state_size as u32);
        kv_u32(&mut kv, "qwen35.ssm.group_count", cfg.ssm.groups as u32);
        kv_u32(&mut kv, "qwen35.ssm.time_step_rank", cfg.ssm.v_heads as u32);
        kv_u32(&mut kv, "qwen35.ssm.inner_size", cfg.ssm.inner as u32);
        kv_f32(
            &mut kv,
            "qwen35.attention.layer_norm_rms_epsilon",
            cfg.rms_eps,
        );
        kv_f32(&mut kv, "qwen35.rope.freq_base", cfg.rope_theta);
        push_str(&mut kv, "qwen35.rope.dimension_sections");
        kv.extend_from_slice(&9u32.to_le_bytes());
        kv.extend_from_slice(&5u32.to_le_bytes());
        kv.extend_from_slice(&4u64.to_le_bytes());
        for &s in &cfg.rope_sections {
            kv.extend_from_slice(&(s as i32).to_le_bytes());
        }
        push_str(&mut kv, "qwen35.attention.recurrent_layers");
        kv.extend_from_slice(&9u32.to_le_bytes());
        kv.extend_from_slice(&7u32.to_le_bytes());
        kv.extend_from_slice(&(cfg.n_layers_all as u64).to_le_bytes());
        for i in 0..cfg.n_layers_all {
            kv.push(u8::from(cfg.recurrent[i]));
        }
        let tokens: Vec<String> = (0..cfg.vocab_size).map(|i| format!("t{i}")).collect();
        kv_str_array(&mut kv, "tokenizer.ggml.tokens", &tokens);
        let kv_count = 21u64;

        let mut offsets = Vec::new();
        let mut off = 0u64;
        for e in entries {
            offsets.push(off);
            off = (off + e.data.len() as u64).div_ceil(32) * 32;
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"GGUF");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
        out.extend_from_slice(&kv_count.to_le_bytes());
        out.extend_from_slice(&kv);
        for (e, offset) in entries.iter().zip(offsets.iter()) {
            push_str(&mut out, &e.name);
            out.extend_from_slice(&(e.dims.len() as u32).to_le_bytes());
            for &d in &e.dims {
                out.extend_from_slice(&d.to_le_bytes());
            }
            out.extend_from_slice(&e.ty.to_le_bytes());
            out.extend_from_slice(&offset.to_le_bytes());
        }
        while !out.len().is_multiple_of(32) {
            out.push(0);
        }
        let data_start = out.len();
        for (e, offset) in entries.iter().zip(offsets.iter()) {
            let want = data_start + *offset as usize;
            if out.len() < want {
                out.resize(want, 0);
            }
            out.extend_from_slice(&e.data);
        }
        out
    }

    fn fixture(with_optionals: bool) -> (Qwen35Config, Vec<Entry>) {
        let cfg = synthetic_config();
        let entries = build_entries(&cfg, with_optionals);
        (cfg, entries)
    }

    fn entry_values(entries: &[Entry], name: &str) -> Vec<f32> {
        let e = entries
            .iter()
            .find(|e| e.name == name)
            .unwrap_or_else(|| panic!("missing fixture tensor {name}"));
        assert_eq!(e.ty, 0);
        e.data
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    }

    // ---- naive independent reference used to check concat/order/RoPE/FFN ----

    fn ref_rmsnorm(x: &[f32], w: &[f32], eps: f32) -> Vec<f32> {
        let ss = x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32;
        let scale = 1.0 / compute::math::sqrtf(ss + eps);
        x.iter().zip(w).map(|(&v, &g)| v * scale * g).collect()
    }

    fn ref_matvec_values(w: &[f32], x: &[f32], rows: usize, cols: usize) -> Vec<f32> {
        assert_eq!(w.len(), rows * cols);
        let mut out = vec![0f32; rows];
        for r in 0..rows {
            let mut s = 0f32;
            for c in 0..cols {
                s += w[r * cols + c] * x[c];
            }
            out[r] = s;
        }
        out
    }

    fn ref_matvec(entries: &[Entry], name: &str, x: &[f32], rows: usize, cols: usize) -> Vec<f32> {
        ref_matvec_values(&entry_values(entries, name), x, rows, cols)
    }

    fn ref_softmax(x: &mut [f32]) {
        let max = x.iter().fold(f32::NEG_INFINITY, |m, &v| m.max(v));
        let mut sum = 0f32;
        for v in x.iter_mut() {
            *v = compute::math::expf(*v - max);
            sum += *v;
        }
        let inv = 1.0 / sum;
        for v in x.iter_mut() {
            *v *= inv;
        }
    }

    fn ref_rope(v: &mut [f32], pos: usize, _theta: f32, theta_scale: f32) {
        let half = v.len() / 2;
        let mut cur = pos as f32;
        for i in 0..half {
            let (sin_t, cos_t) = crate::math::sin_cos_f32(cur);
            let x0 = v[i];
            let x1 = v[i + half];
            v[i] = x0 * cos_t - x1 * sin_t;
            v[i + half] = x0 * sin_t + x1 * cos_t;
            cur *= theta_scale;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ref_mtp_step(
        cfg: &Qwen35Config,
        entries: &[Entry],
        token: u32,
        h: &[f32],
        pos: usize,
        kv_k: &mut [f32],
        kv_v: &mut [f32],
    ) -> (Vec<f32>, Vec<f32>) {
        let d = cfg.dim;
        let hf = cfg.hidden_dim;
        let hd = cfg.head_dim;
        let ahd = cfg.n_heads * hd;
        let kv_dim = cfg.n_kv_heads * hd;
        let group = cfg.n_heads / cfg.n_kv_heads;
        let eps = cfg.rms_eps;
        let theta_scale = rope_theta_scale(cfg.rope_theta, cfg.rope_dims);
        let il = cfg.n_layers;
        let name = |suffix: &str| format!("blk.{il}.{suffix}");

        let emb = entry_values(entries, "token_embd.weight");
        let e = &emb[token as usize * d..(token as usize + 1) * d];
        let e_norm = ref_rmsnorm(e, &entry_values(entries, &name("nextn.enorm.weight")), eps);
        let h_norm = ref_rmsnorm(h, &entry_values(entries, &name("nextn.hnorm.weight")), eps);
        let mut concat = Vec::with_capacity(2 * d);
        concat.extend_from_slice(&e_norm);
        concat.extend_from_slice(&h_norm);
        let cur = ref_matvec(entries, &name("nextn.eh_proj.weight"), &concat, d, 2 * d);
        let inp_sa = cur.clone();
        let x = ref_rmsnorm(&cur, &entry_values(entries, &name("attn_norm.weight")), eps);
        let q_full = ref_matvec(entries, &name("attn_q.weight"), &x, 2 * ahd, d);
        let k_raw = ref_matvec(entries, &name("attn_k.weight"), &x, kv_dim, d);
        let v_raw = ref_matvec(entries, &name("attn_v.weight"), &x, kv_dim, d);
        let q_norm_w = entry_values(entries, &name("attn_q_norm.weight"));
        let k_norm_w = entry_values(entries, &name("attn_k_norm.weight"));
        let mut q_heads = Vec::with_capacity(cfg.n_heads);
        for hh in 0..cfg.n_heads {
            let off = hh * 2 * hd;
            let mut q = ref_rmsnorm(&q_full[off..off + hd], &q_norm_w, eps);
            ref_rope(&mut q[..cfg.rope_dims], pos, cfg.rope_theta, theta_scale);
            q_heads.push(q);
        }
        for kvh in 0..cfg.n_kv_heads {
            let off = kvh * hd;
            let mut k = ref_rmsnorm(&k_raw[off..off + hd], &k_norm_w, eps);
            ref_rope(&mut k[..cfg.rope_dims], pos, cfg.rope_theta, theta_scale);
            let dst = kvh * MAX_SEQ * hd + pos * hd;
            kv_k[dst..dst + hd].copy_from_slice(&k);
            kv_v[dst..dst + hd].copy_from_slice(&v_raw[off..off + hd]);
        }
        let scale = 1.0 / compute::math::sqrtf(hd as f32);
        let mut attn_out = vec![0f32; ahd];
        for hh in 0..cfg.n_heads {
            let kvh = hh / group;
            let k_base = kvh * MAX_SEQ * hd;
            let v_base = kvh * MAX_SEQ * hd;
            let kv_len = pos + 1;
            let mut scores = vec![0f32; kv_len];
            for t in 0..kv_len {
                let mut s = 0f32;
                for i in 0..hd {
                    s += q_heads[hh][i] * kv_k[k_base + t * hd + i];
                }
                scores[t] = s * scale;
            }
            ref_softmax(&mut scores);
            let mut o = vec![0f32; hd];
            for t in 0..kv_len {
                let p = scores[t];
                for i in 0..hd {
                    o[i] += p * kv_v[v_base + t * hd + i];
                }
            }
            let gate_off = hh * 2 * hd + hd;
            for i in 0..hd {
                let g = 1.0 / (1.0 + compute::math::expf(-q_full[gate_off + i]));
                attn_out[hh * hd + i] = o[i] * g;
            }
        }
        let wo = ref_matvec(entries, &name("attn_output.weight"), &attn_out, d, ahd);
        let mut cur2: Vec<f32> = inp_sa.iter().zip(&wo).map(|(&a, &b)| a + b).collect();
        let x2 = ref_rmsnorm(
            &cur2,
            &entry_values(entries, &name("post_attention_norm.weight")),
            eps,
        );
        let mut gate = ref_matvec(entries, &name("ffn_gate.weight"), &x2, hf, d);
        let up = ref_matvec(entries, &name("ffn_up.weight"), &x2, hf, d);
        for (g, u) in gate.iter_mut().zip(&up) {
            *g = *g / (1.0 + compute::math::expf(-*g)) * *u;
        }
        let down = ref_matvec(entries, &name("ffn_down.weight"), &gate, d, hf);
        for (a, b) in cur2.iter_mut().zip(&down) {
            *a += *b;
        }
        let head_norm = if entries
            .iter()
            .any(|e| e.name == name("nextn.shared_head_norm.weight"))
        {
            entry_values(entries, &name("nextn.shared_head_norm.weight"))
        } else {
            entry_values(entries, "output_norm.weight")
        };
        let hidden = ref_rmsnorm(&cur2, &head_norm, eps);
        let lm_head = if entries
            .iter()
            .any(|e| e.name == name("nextn.shared_head_head.weight"))
        {
            entry_values(entries, &name("nextn.shared_head_head.weight"))
        } else if cfg.tied_embeddings {
            entry_values(entries, "token_embd.weight")
        } else {
            entry_values(entries, "output.weight")
        };
        let logits = ref_matvec_values(&lm_head, &hidden, cfg.vocab_size, d);
        (hidden, logits)
    }

    fn assert_close(a: &[f32], b: &[f32]) {
        assert_eq!(a.len(), b.len());
        for (i, (&x, &y)) in a.iter().zip(b.iter()).enumerate() {
            assert!(
                (x - y).abs() <= 1e-4 * (1.0 + y.abs()),
                "index {i}: {x} vs {y}"
            );
        }
    }

    struct RecordingHook {
        cancel: bool,
        calls: usize,
        last: usize,
    }

    impl StepHook for RecordingHook {
        fn between_layers(&mut self, layer: usize) -> bool {
            self.calls += 1;
            self.last = layer;
            !self.cancel
        }
    }

    #[test]
    fn mtp_weights_load_validates_all_tensors_and_plan() {
        let cfg = synthetic_config();
        for with_optionals in [false, true] {
            let entries = build_entries(&cfg, with_optionals);
            let bytes = encode_gguf(&cfg, &entries);
            let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
            let parsed_cfg = Qwen35Config::from_gguf(&g).unwrap();
            assert_eq!(parsed_cfg, cfg);
            // Model::load loads the MTP block alongside the trunk and reports
            // its weight bytes in the model total.
            let model = Model::load(&g).unwrap();
            assert!(model.is_qwen35());
            let model_mtp = model.mtp_weights().expect("MTP weights loaded");
            assert_eq!(model_mtp.layer_index(), N_LAYERS);
            let total_bytes: u64 = entries.iter().map(|e| e.data.len() as u64).sum();
            assert_eq!(model.weight_bytes(), total_bytes);
            let mut weights = MtpWeights::load(&g, &parsed_cfg).unwrap();
            assert_eq!(weights.layer_index(), N_LAYERS);
            assert_eq!(weights.config(), &cfg);
            let expected_bytes: u64 = entries
                .iter()
                .filter(|e| e.name.starts_with("blk.2."))
                .map(|e| e.data.len() as u64)
                .sum();
            assert_eq!(weights.weight_bytes(), expected_bytes);
            let expected_matrix: u64 = entries
                .iter()
                .filter(|e| e.name.starts_with("blk.2.") && e.dims.len() == 2)
                .map(|e| e.data.len() as u64)
                .sum();
            assert_eq!(weights.matrix_weight_bytes(), expected_matrix);
            let mut visited = 0usize;
            weights
                .for_each_matrix_mut(&mut |_w| {
                    visited += 1;
                    Ok(())
                })
                .unwrap();
            assert_eq!(visited, if with_optionals { 12 } else { 10 });
        }
    }

    #[test]
    fn accelerator_projection_visitor_skips_mtp_owned_matrices() {
        let cfg = synthetic_config();
        for with_optionals in [false, true] {
            let entries = build_entries(&cfg, with_optionals);
            let bytes = encode_gguf(&cfg, &entries);
            let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
            let model = Model::load(&g).unwrap();
            assert!(model.mtp_weights().is_some());
            let mut all = 0usize;
            model
                .for_each_matrix(&mut |_w| {
                    all += 1;
                    Ok(())
                })
                .unwrap();
            let mut projections = 0usize;
            model
                .for_each_projection_matrix(&mut |_w| {
                    projections += 1;
                    Ok(())
                })
                .unwrap();
            // 14 trunk projections (output head + 6 recurrent + 7 attention),
            // independent of the MTP block. `for_each_matrix` still sees the
            // token embedding and the MTP-owned matrices (8, or 10 with the
            // optional embed/head overrides).
            assert_eq!(projections, 14);
            assert_eq!(all, projections + 1 + if with_optionals { 10 } else { 8 });
        }
    }

    #[test]
    fn mtp_weights_reject_invalid_config_and_tensors() {
        let cfg = synthetic_config();
        let entries = build_entries(&cfg, false);
        let bytes = encode_gguf(&cfg, &entries);
        let g = Gguf::parse(&bytes, &Limits::default()).unwrap();

        let mut no_mtp = cfg;
        no_mtp.n_layers_all = N_LAYERS;
        assert!(matches!(
            MtpWeights::load(&g, &no_mtp).unwrap_err(),
            InferenceError::Model(GgufError::InvalidConfig("qwen35.nextn_predict_layers"))
        ));
        let mut multi = cfg;
        multi.n_layers_all = N_LAYERS + 2;
        assert!(matches!(
            MtpWeights::load(&g, &multi).unwrap_err(),
            InferenceError::Model(GgufError::InvalidConfig("qwen35.nextn_predict_layers"))
        ));

        // Missing required tensor.
        let mut broken = build_entries(&cfg, false);
        broken.retain(|e| e.name != "blk.2.attn_q.weight");
        let bytes = encode_gguf(&cfg, &broken);
        let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
        assert!(matches!(
            MtpWeights::load(&g, &cfg).unwrap_err(),
            InferenceError::Model(GgufError::MissingTensor)
        ));

        // Wrong matrix shape.
        let mut broken = build_entries(&cfg, false);
        if let Some(e) = broken
            .iter_mut()
            .find(|e| e.name == "blk.2.ffn_gate.weight")
        {
            e.dims = vec![cfg.hidden_dim as u64, cfg.dim as u64];
        }
        let bytes = encode_gguf(&cfg, &broken);
        let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
        assert!(matches!(
            MtpWeights::load(&g, &cfg).unwrap_err(),
            InferenceError::Model(GgufError::BadTensorShape)
        ));

        // Wrong norm dtype (F16 instead of F32).
        let mut broken = build_entries(&cfg, false);
        if let Some(e) = broken
            .iter_mut()
            .find(|e| e.name == "blk.2.nextn.hnorm.weight")
        {
            e.ty = 1;
            e.data = vec![0u8; cfg.dim * 2];
        }
        let bytes = encode_gguf(&cfg, &broken);
        let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
        assert!(matches!(
            MtpWeights::load(&g, &cfg).unwrap_err(),
            InferenceError::Model(GgufError::UnsupportedTensorType { ggml_type: 1 })
        ));

        // Malformed optional tensor is rejected when present.
        let mut broken = build_entries(&cfg, true);
        if let Some(e) = broken
            .iter_mut()
            .find(|e| e.name == "blk.2.nextn.embed_tokens.weight")
        {
            e.dims = vec![cfg.vocab_size as u64, cfg.dim as u64];
        }
        let bytes = encode_gguf(&cfg, &broken);
        let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
        assert!(matches!(
            MtpWeights::load(&g, &cfg).unwrap_err(),
            InferenceError::Model(GgufError::BadTensorShape)
        ));

        // Optional shared_head_norm may be absent: fallback output_norm.
        let mut no_optional_norm = build_entries(&cfg, false);
        no_optional_norm.retain(|e| e.name != "blk.2.nextn.shared_head_norm.weight");
        let bytes = encode_gguf(&cfg, &no_optional_norm);
        let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
        let weights = MtpWeights::load(&g, &cfg).unwrap();
        assert_eq!(weights.head_norm().len(), cfg.dim);
    }

    fn patch_nextn_predict_layers(bytes: &mut [u8], value: u32) {
        let key = b"qwen35.nextn_predict_layers";
        let p = bytes
            .windows(key.len())
            .position(|w| w == key)
            .expect("nextn key present");
        let len = u64::from_le_bytes(bytes[p - 8..p].try_into().unwrap());
        assert_eq!(len as usize, key.len());
        let vp = p + key.len() + 4;
        let ty = u32::from_le_bytes(bytes[vp - 4..vp].try_into().unwrap());
        assert_eq!(ty, 4);
        bytes[vp..vp + 4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn mtp_load_refuses_hostile_nextn_headers() {
        let cfg = synthetic_config();
        let entries = build_entries(&cfg, false);
        let bytes = encode_gguf(&cfg, &entries);

        // nextn_predict_layers = 0: trunk-only config parses, but the MTP
        // loader refuses a model without a single nextn layer.
        let mut zero = bytes.clone();
        patch_nextn_predict_layers(&mut zero, 0);
        let g = Gguf::parse(&zero, &Limits::default()).unwrap();
        let parsed = Qwen35Config::from_gguf(&g).unwrap();
        assert_eq!(parsed.n_layers, parsed.n_layers_all);
        assert!(matches!(
            MtpWeights::load(&g, &parsed).unwrap_err(),
            InferenceError::Model(GgufError::InvalidConfig("qwen35.nextn_predict_layers"))
        ));

        // Huge nextn counts are rejected by the header parser (typed config
        // error), never turned into loops or allocations.
        for value in [cfg.n_layers_all as u32 + 1, 99, u32::MAX] {
            let mut hostile = bytes.clone();
            patch_nextn_predict_layers(&mut hostile, value);
            let g = Gguf::parse(&hostile, &Limits::default()).unwrap();
            assert!(
                matches!(
                    Qwen35Config::from_gguf(&g).unwrap_err(),
                    GgufError::InvalidConfig("qwen35.nextn_predict_layers")
                ),
                "nextn={value}"
            );
        }
    }

    #[test]
    fn mtp_load_refuses_hostile_block_tensor_mutations() {
        let cfg = synthetic_config();
        let il = cfg.n_layers;
        let norm_names: Vec<String> = [
            "attn_norm.weight",
            "post_attention_norm.weight",
            "attn_q_norm.weight",
            "attn_k_norm.weight",
            "nextn.enorm.weight",
            "nextn.hnorm.weight",
        ]
        .iter()
        .map(|s| format!("blk.{il}.{s}"))
        .collect();
        let matrix_names: Vec<String> = [
            "nextn.eh_proj.weight",
            "attn_q.weight",
            "attn_k.weight",
            "attn_v.weight",
            "attn_output.weight",
            "ffn_gate.weight",
            "ffn_up.weight",
            "ffn_down.weight",
        ]
        .iter()
        .map(|s| format!("blk.{il}.{s}"))
        .collect();
        let required: Vec<String> = norm_names
            .iter()
            .chain(matrix_names.iter())
            .cloned()
            .collect();

        let load = |entries: &[Entry]| -> Result<(), InferenceError> {
            let bytes = encode_gguf(&cfg, entries);
            let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
            MtpWeights::load(&g, &cfg).map(|_| ())
        };

        // Missing blk.N tensor for every required matrix and norm.
        for name in &required {
            let mut broken = build_entries(&cfg, false);
            broken.retain(|e| &e.name != name);
            let err = load(&broken).unwrap_err();
            assert!(
                matches!(err, InferenceError::Model(GgufError::MissingTensor)),
                "missing {name}: {err:?}"
            );
        }

        // Wrong shape (same byte count where possible) for every required
        // matrix and norm.
        for name in &required {
            let mut broken = build_entries(&cfg, false);
            let e = broken.iter_mut().find(|e| &e.name == name).unwrap();
            if norm_names.contains(name) {
                e.dims[0] /= 2;
            } else if e.dims[0] != e.dims[1] {
                e.dims.swap(0, 1);
            } else {
                e.dims[0] /= 2;
                e.dims[1] *= 2;
            }
            let err = load(&broken).unwrap_err();
            assert!(
                matches!(err, InferenceError::Model(GgufError::BadTensorShape)),
                "wrong shape {name}: {err:?}"
            );
        }

        // Wrong dtype (F16 instead of F32) for every required norm.
        for name in &norm_names {
            let mut broken = build_entries(&cfg, false);
            let e = broken.iter_mut().find(|e| &e.name == name).unwrap();
            let elems: usize = e.dims.iter().product::<u64>() as usize;
            e.ty = 1; // F16
            e.data = vec![0u8; elems * 2];
            let err = load(&broken).unwrap_err();
            assert!(
                matches!(
                    err,
                    InferenceError::Model(GgufError::UnsupportedTensorType { ggml_type: 1 })
                ),
                "wrong dtype {name}: {err:?}"
            );
        }

        // Optional nextn overrides, when present, are validated too.
        let mut broken = build_entries(&cfg, true);
        for name in [
            format!("blk.{il}.nextn.embed_tokens.weight"),
            format!("blk.{il}.nextn.shared_head_head.weight"),
        ] {
            let e = broken.iter_mut().find(|e| e.name == name).unwrap();
            e.dims.swap(0, 1);
        }
        assert!(matches!(
            load(&broken).unwrap_err(),
            InferenceError::Model(GgufError::BadTensorShape)
        ));

        let mut broken = build_entries(&cfg, true);
        let e = broken
            .iter_mut()
            .find(|e| e.name == format!("blk.{il}.nextn.shared_head_norm.weight"))
            .unwrap();
        e.ty = 1;
        e.data = vec![0u8; cfg.dim * 2];
        assert!(matches!(
            load(&broken).unwrap_err(),
            InferenceError::Model(GgufError::UnsupportedTensorType { ggml_type: 1 })
        ));
    }

    #[test]
    fn mtp_draft_math_matches_reference() {
        let (cfg, entries) = fixture(false);
        let bytes = encode_gguf(&cfg, &entries);
        let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
        let weights = MtpWeights::load(&g, &cfg).unwrap();
        let mut state = MtpState::new(&weights, MAX_SEQ).unwrap();
        let plan = MtpState::plan(&cfg, MAX_SEQ).unwrap();
        assert_eq!(plan.buffers().len(), 17);
        assert_eq!(plan.buffers()[0].name, "mtp.kv");
        assert_eq!(plan.buffers()[0].class, SessionBufferClass::KvCache);
        let sum: u64 = plan.buffers().iter().map(|b| b.bytes).sum();
        assert_eq!(sum, plan.total_bytes());
        assert_eq!(
            plan.kv_cache_bytes(),
            (2 * MAX_SEQ * N_KV_HEADS * HEAD_DIM * 4) as u64
        );
        assert_eq!(
            state.memory_bytes(),
            (plan.kv_cache_bytes(), plan.scratch_bytes())
        );

        let backend = Scalar;
        let backend: &dyn Backend = &backend;
        let counters = OpCounters::new();
        let exec = CpuExecutor::new(backend, &counters);
        let pool = InlinePool;
        let h0 = vec![0f32; DIM];
        let mut out_h = vec![0f32; DIM];
        let mut kv_k = vec![0f32; N_KV_HEADS * MAX_SEQ * HEAD_DIM];
        let mut kv_v = vec![0f32; N_KV_HEADS * MAX_SEQ * HEAD_DIM];
        let (ref_h, ref_logits) = ref_mtp_step(&cfg, &entries, 3, &h0, 0, &mut kv_k, &mut kv_v);
        let tok = state
            .draft_step(&weights, 3, &h0, 0, &exec, &pool, &mut NoHook, &mut out_h)
            .unwrap();
        assert_close(&out_h, &ref_h);
        assert_close(state.logits(), &ref_logits);
        assert_eq!(tok, greedy_argmax(&ref_logits));
        assert!(state.logits().iter().all(|v| v.is_finite()));
        assert!(counters.snapshot().total() > 0);
        assert!(counters.snapshot().attention_head > 0);
        assert_eq!(state.valid_prefix(), 0);
        assert_eq!(state.next_draft_pos(), 1);
    }

    #[test]
    fn mtp_catch_up_batch_matches_sequential_reference_and_drafts() {
        let (cfg, entries) = fixture(false);
        let bytes = encode_gguf(&cfg, &entries);
        let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
        let weights = MtpWeights::load(&g, &cfg).unwrap();
        let backend = Scalar;
        let backend: &dyn Backend = &backend;
        let counters = OpCounters::new();
        let exec = CpuExecutor::new(backend, &counters);
        let pool = InlinePool;

        // Two committed positions via catch_up_batch, then one draft step.
        let h_pos0 = gen(9001, DIM, 0.2, 0.0);
        let h_pos1 = gen(9002, DIM, 0.2, 0.0);
        let h_pos2 = gen(9003, DIM, 0.2, 0.0);
        let mut h_rows = vec![0f32; 2 * DIM];
        h_rows[..DIM].copy_from_slice(&h_pos0);
        h_rows[DIM..].copy_from_slice(&h_pos1);
        let mut state = MtpState::new(&weights, MAX_SEQ).unwrap();
        state
            .catch_up_batch(&weights, &[1, 2], &h_rows, 0, &exec, &pool, &mut NoHook)
            .unwrap();
        assert_eq!(state.valid_prefix(), 2);
        assert_eq!(state.next_draft_pos(), 2);

        let mut ref_k = vec![0f32; N_KV_HEADS * MAX_SEQ * HEAD_DIM];
        let mut ref_v = vec![0f32; N_KV_HEADS * MAX_SEQ * HEAD_DIM];
        let _ = ref_mtp_step(&cfg, &entries, 1, &h_pos0, 0, &mut ref_k, &mut ref_v);
        let _ = ref_mtp_step(&cfg, &entries, 2, &h_pos1, 1, &mut ref_k, &mut ref_v);
        let (ref_h, ref_logits) =
            ref_mtp_step(&cfg, &entries, 3, &h_pos2, 2, &mut ref_k, &mut ref_v);
        let mut out_h = vec![0f32; DIM];
        let tok = state
            .draft_step(
                &weights,
                3,
                &h_pos2,
                2,
                &exec,
                &pool,
                &mut NoHook,
                &mut out_h,
            )
            .unwrap();
        assert_close(&out_h, &ref_h);
        assert_close(state.logits(), &ref_logits);
        assert_eq!(tok, greedy_argmax(&ref_logits));
        assert_eq!(state.valid_prefix(), 2);
        assert_eq!(state.next_draft_pos(), 3);

        // Restart a fresh draft sequence at valid_prefix=2 yields the same
        // first draft token; continuation consumes the updated hidden.
        let mut restart_h = vec![0f32; DIM];
        let tok_restart = state
            .draft_step(
                &weights,
                3,
                &h_pos2,
                2,
                &exec,
                &pool,
                &mut NoHook,
                &mut restart_h,
            )
            .unwrap();
        assert_eq!(tok_restart, tok);
        assert_close(&restart_h, &ref_h);
        let mut next_h = vec![0f32; DIM];
        let tok2 = state
            .draft_step(
                &weights,
                tok,
                &restart_h,
                3,
                &exec,
                &pool,
                &mut NoHook,
                &mut next_h,
            )
            .unwrap();
        let (ref_h2, ref_logits2) =
            ref_mtp_step(&cfg, &entries, tok, &restart_h, 3, &mut ref_k, &mut ref_v);
        assert_close(&next_h, &ref_h2);
        assert_close(state.logits(), &ref_logits2);
        assert_eq!(tok2, greedy_argmax(&ref_logits2));
    }

    #[test]
    fn mtp_admission_errors_and_cancellation() {
        let (cfg, entries) = fixture(false);
        let bytes = encode_gguf(&cfg, &entries);
        let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
        let weights = MtpWeights::load(&g, &cfg).unwrap();
        let plan = MtpState::plan(&cfg, 8).unwrap();
        let total = plan.total_bytes();
        assert!(matches!(
            MtpState::try_new(&weights, 8, Some(total - 1), None).unwrap_err(),
            InferenceError::OutOfMemoryBudget { requested } if requested == total
        ));
        assert!(matches!(
            MtpState::try_new(&weights, 8, None, Some(total - 1)).unwrap_err(),
            InferenceError::OutOfMemoryBudget { requested } if requested == total
        ));
        let mut state = MtpState::try_new(&weights, 8, Some(total), Some(total)).unwrap();
        assert_eq!(
            state.memory_bytes(),
            (plan.kv_cache_bytes(), plan.scratch_bytes())
        );
        assert!(matches!(
            MtpState::plan(&cfg, MAX_SEQ + 1).unwrap_err(),
            InferenceError::Model(GgufError::InvalidConfig("context_len"))
        ));

        let backend = Scalar;
        let backend: &dyn Backend = &backend;
        let counters = OpCounters::new();
        let exec = CpuExecutor::new(backend, &counters);
        let pool = InlinePool;
        let h = vec![0f32; DIM];
        let h_rows = vec![0f32; 2 * DIM];
        let mut out_h = vec![0f32; DIM];

        // Input validation.
        assert!(matches!(
            state
                .catch_up_batch(&weights, &[], &h_rows, 0, &exec, &pool, &mut NoHook)
                .unwrap_err(),
            InferenceError::EmptyInput
        ));
        assert!(matches!(
            state
                .catch_up_batch(&weights, &[0], &h_rows, 1, &exec, &pool, &mut NoHook)
                .unwrap_err(),
            InferenceError::Model(GgufError::InvalidConfig("mtp prefix"))
        ));
        assert!(matches!(
            state
                .catch_up_batch(
                    &weights,
                    &[0],
                    &h_rows[..DIM - 1],
                    0,
                    &exec,
                    &pool,
                    &mut NoHook
                )
                .unwrap_err(),
            InferenceError::Model(GgufError::InvalidConfig("mtp h rows"))
        ));
        assert!(matches!(
            state
                .catch_up_batch(
                    &weights,
                    &[VOCAB as u32],
                    &h_rows[..DIM],
                    0,
                    &exec,
                    &pool,
                    &mut NoHook
                )
                .unwrap_err(),
            InferenceError::TokenOutOfRange(_)
        ));
        let many = vec![0u32; MTP_MAX_BATCH + 1];
        let many_h = vec![0f32; (MTP_MAX_BATCH + 1) * DIM];
        assert!(matches!(
            state
                .catch_up_batch(&weights, &many, &many_h, 0, &exec, &pool, &mut NoHook)
                .unwrap_err(),
            InferenceError::Model(GgufError::InvalidConfig("mtp batch"))
        ));
        assert!(matches!(
            state
                .draft_step(
                    &weights,
                    0,
                    &h,
                    0,
                    &exec,
                    &pool,
                    &mut NoHook,
                    &mut out_h[..DIM - 1]
                )
                .unwrap_err(),
            InferenceError::Model(GgufError::InvalidConfig("mtp out_h"))
        ));
        assert!(matches!(
            state
                .draft_step(
                    &weights,
                    0,
                    &h[..DIM - 1],
                    0,
                    &exec,
                    &pool,
                    &mut NoHook,
                    &mut out_h
                )
                .unwrap_err(),
            InferenceError::Model(GgufError::InvalidConfig("mtp h"))
        ));
        assert!(matches!(
            state
                .draft_step(
                    &weights,
                    VOCAB as u32,
                    &h,
                    0,
                    &exec,
                    &pool,
                    &mut NoHook,
                    &mut out_h
                )
                .unwrap_err(),
            InferenceError::TokenOutOfRange(_)
        ));
        assert!(matches!(
            state
                .draft_step(&weights, 0, &h, 1, &exec, &pool, &mut NoHook, &mut out_h)
                .unwrap_err(),
            InferenceError::Model(GgufError::InvalidConfig("mtp draft position"))
        ));

        // Cancellation hook: Err(Cancelled), layer index reported, state untouched.
        let mut hook = RecordingHook {
            cancel: true,
            calls: 0,
            last: usize::MAX,
        };
        assert!(matches!(
            state
                .draft_step(&weights, 0, &h, 0, &exec, &pool, &mut hook, &mut out_h)
                .unwrap_err(),
            InferenceError::Cancelled
        ));
        assert_eq!(hook.calls, 1);
        assert_eq!(hook.last, N_LAYERS);
        assert_eq!(state.valid_prefix(), 0);
        assert_eq!(state.next_draft_pos(), 0);
        assert!(matches!(
            state
                .catch_up_batch(&weights, &[1, 2], &h_rows, 0, &exec, &pool, &mut hook)
                .unwrap_err(),
            InferenceError::Cancelled
        ));
        assert_eq!(state.valid_prefix(), 0);
        assert_eq!(state.next_draft_pos(), 0);

        // Successful hook, then prefix/reset/abort and exhaustion paths.
        let mut hook = RecordingHook {
            cancel: false,
            calls: 0,
            last: usize::MAX,
        };
        state
            .catch_up_batch(&weights, &[1, 2], &h_rows, 0, &exec, &pool, &mut hook)
            .unwrap();
        assert_eq!(hook.calls, 1);
        assert_eq!(hook.last, N_LAYERS);
        assert_eq!(state.valid_prefix(), 2);
        state
            .draft_step(&weights, 3, &h, 2, &exec, &pool, &mut hook, &mut out_h)
            .unwrap();
        assert_eq!(state.next_draft_pos(), 3);
        state.abort_drafts();
        assert_eq!(state.next_draft_pos(), 2);
        state.reset();
        assert_eq!(state.valid_prefix(), 0);
        assert_eq!(state.next_draft_pos(), 0);

        // Context exhaustion: length 3 batch at base 0 exceeds ctx=2.
        let mut small = MtpState::new(&weights, 2).unwrap();
        let h3 = vec![0f32; 3 * DIM];
        assert!(matches!(
            small
                .catch_up_batch(&weights, &[0, 1, 2], &h3, 0, &exec, &pool, &mut NoHook)
                .unwrap_err(),
            InferenceError::ContextExhausted
        ));
        small
            .catch_up_batch(&weights, &[0, 1], &h_rows, 0, &exec, &pool, &mut NoHook)
            .unwrap();
        assert!(matches!(
            small
                .draft_step(&weights, 0, &h, 2, &exec, &pool, &mut NoHook, &mut out_h)
                .unwrap_err(),
            InferenceError::ContextExhausted
        ));
    }

    #[test]
    fn greedy_argmax_matches_sampler_policy() {
        let cases: [&[f32]; 8] = [
            &[],
            &[1.0],
            &[1.0, 2.0, 2.0, 0.0],
            &[f32::NAN, 1.0, 2.0],
            &[1.0, f32::NAN, 2.0, 0.0],
            &[f32::INFINITY, 1.0, f32::INFINITY],
            &[f32::NEG_INFINITY, f32::NEG_INFINITY],
            &[f32::NAN; 4],
        ];
        for logits in cases {
            let mut sampler = crate::Sampler::new(crate::SamplerConfig::GREEDY, logits.len());
            let sampled = sampler.sample(logits);
            assert_eq!(greedy_argmax(logits), sampled);
        }
    }

    #[test]
    #[ignore = "smoke: needs models/qwen3.5-0.8b-q4_0.gguf; run --release -- --ignored --nocapture"]
    fn mtp_real_model_smoke() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let Some(path) = [
            root.join("models/qwen3.5-0.8b-q4_0.gguf"),
            root.join("tools/models/.cache/models/qwen3.5-0.8b-q4_0.gguf"),
        ]
        .into_iter()
        .find(|p| p.exists()) else {
            std::println!("skip: qwen3.5-0.8b-q4_0.gguf not found");
            return;
        };
        let bytes = std::fs::read(&path).unwrap();
        let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
        let cfg = Qwen35Config::from_gguf(&g).unwrap();
        let weights = MtpWeights::load(&g, &cfg).unwrap();
        assert_eq!(weights.layer_index(), 24);
        assert_eq!(weights.weight_bytes(), 11_524_096);
        assert_eq!(weights.matrix_weight_bytes(), 11_501_568);
        let ctx = 512usize;
        let plan = MtpState::plan(&cfg, ctx).unwrap();
        assert_eq!(plan.buffers().len(), 17);
        assert_eq!(plan.kv_cache_bytes(), 2_097_152);
        assert_eq!(plan.scratch_bytes(), 3_296_000);
        assert_eq!(plan.total_bytes(), 5_393_152);
        let sum: u64 = plan.buffers().iter().map(|b| b.bytes).sum();
        assert_eq!(sum, plan.total_bytes());
        for b in plan.buffers() {
            std::println!(
                "mtp plan buffer={} class={} bytes={}",
                b.name,
                b.class.name(),
                b.bytes
            );
        }
        let backend = Scalar;
        let backend: &dyn Backend = &backend;
        let counters = OpCounters::new();
        let exec = CpuExecutor::new(backend, &counters);
        let pool = InlinePool;
        let mut state = MtpState::try_new(
            &weights,
            ctx,
            Some(plan.total_bytes()),
            Some(plan.total_bytes()),
        )
        .unwrap();
        assert_eq!(
            state.memory_bytes(),
            (plan.kv_cache_bytes(), plan.scratch_bytes())
        );
        let h = vec![0f32; cfg.dim];
        let mut out_h = vec![0f32; cfg.dim];
        let tok = state
            .draft_step(&weights, 0, &h, 0, &exec, &pool, &mut NoHook, &mut out_h)
            .unwrap();
        assert!((tok as usize) < cfg.vocab_size);
        assert!(out_h.iter().all(|v| v.is_finite()));
        assert_eq!(state.logits().len(), cfg.vocab_size);
        assert!(state.logits().iter().all(|v| v.is_finite()));
        assert_eq!(tok, greedy_argmax(state.logits()));
        assert!(counters.snapshot().total() > 0);
        let logits = state.logits();
        let min = logits.iter().fold(f32::INFINITY, |a, &b| a.min(b));
        let max = logits.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b));
        std::println!(
            "mtp smoke: model={} cfg_layers={}+{} vocab={} dim={} ctx={} plan_kv={} plan_scratch={} plan_total={} weight_bytes={} draft_token={} logits_min={} logits_max={}",
            path.display(),
            cfg.n_layers,
            cfg.n_layers_all - cfg.n_layers,
            cfg.vocab_size,
            cfg.dim,
            ctx,
            plan.kv_cache_bytes(),
            plan.scratch_bytes(),
            plan.total_bytes(),
            weights.weight_bytes(),
            tok,
            min,
            max
        );
    }
}
