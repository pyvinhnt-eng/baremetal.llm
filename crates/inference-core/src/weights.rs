//! Weight handles and the paged row-tiled driver for Llama (Phase 20F step 3).
//!
//! Resident weights stay zero-copy `WeightMatrix` slices and take the exact
//! existing `matmul_pooled`/`matvec_fused` path. Paged weights carry only a
//! `TensorId` + `MatrixDesc` descriptor in the model; the `PagedWeights`
//! provider is borrowed mutably by the paged session driver on every forward
//! call (never stored in `Model`), keeping `Model<'static>: Send + Sync`.

use crate::{matmul_pooled, InferenceError, Session, SessionState};
use backend_api::CpuExecutor;
use compute::{
    ActivationKind, Backend, GgmlType, WeightMatrix, Q8_0_BLOCK_BYTES, Q8_K_BLOCK_BYTES, QK, QK_K,
};
use core::sync::atomic::AtomicU32;
use model_format::GgufError;
use paged_weights::{MatrixDesc, PagedError, PagedWeights, RowSpan, TensorId};
use platform_api::WorkerPool;

/// A Llama weight matrix: zero-copy resident slice, or a header descriptor
/// resolved through the caller's [`PagedWeights`] provider.
#[derive(Clone, Copy, Debug)]
pub enum WeightRef<'a> {
    Resident(WeightMatrix<'a>),
    Paged { id: TensorId, desc: MatrixDesc },
}

impl<'a> WeightRef<'a> {
    pub fn ty(&self) -> GgmlType {
        match self {
            Self::Resident(m) => m.ty(),
            Self::Paged { desc, .. } => desc.ty,
        }
    }

    pub fn rows(&self) -> usize {
        match self {
            Self::Resident(m) => m.rows(),
            Self::Paged { desc, .. } => desc.rows as usize,
        }
    }

    pub fn cols(&self) -> usize {
        match self {
            Self::Resident(m) => m.cols(),
            Self::Paged { desc, .. } => desc.cols as usize,
        }
    }

    pub fn is_paged(&self) -> bool {
        matches!(self, Self::Paged { .. })
    }

    /// Borrow the zero-copy resident matrix when this weight is resident.
    pub fn resident(&self) -> Option<&WeightMatrix<'a>> {
        match self {
            Self::Resident(m) => Some(m),
            Self::Paged { .. } => None,
        }
    }

    /// Mutable resident view used by in-place Q4_0x4 retagging.
    pub fn resident_mut(&mut self) -> Option<&mut WeightMatrix<'a>> {
        match self {
            Self::Resident(m) => Some(m),
            Self::Paged { .. } => None,
        }
    }

    /// Logical weight bytes of the matrix (`rows * row_bytes`).
    pub fn len_bytes(&self) -> u64 {
        match self {
            Self::Resident(m) => m.held_data().len() as u64,
            Self::Paged { desc, .. } => {
                u64::from(desc.rows).saturating_mul(u64::from(desc.row_bytes))
            }
        }
    }
}

/// Maps a provider error into an existing [`InferenceError`] variant (no new
/// variant this wave, so frontends' exhaustive matches stay unchanged).
pub(crate) fn map_paged_error(e: PagedError) -> InferenceError {
    match e {
        PagedError::Cancelled => InferenceError::Cancelled,
        PagedError::AllocFailed { .. } => InferenceError::AllocFailed,
        PagedError::BudgetTooSmall { needed, .. } | PagedError::Pinned { needed, .. } => {
            InferenceError::OutOfMemoryBudget { requested: needed }
        }
        PagedError::BadHeader(r) | PagedError::Split(r) => {
            InferenceError::Model(GgufError::InvalidConfig(r))
        }
        PagedError::MissingTensor => InferenceError::Model(GgufError::MissingTensor),
        PagedError::UnsupportedTensorType(t) => {
            InferenceError::Model(GgufError::UnsupportedTensorType { ggml_type: t })
        }
        PagedError::InvalidRows { .. } => InferenceError::Model(GgufError::BadTensorShape),
        PagedError::OutOfBounds { .. } | PagedError::Truncated { .. } => {
            InferenceError::Model(GgufError::TensorOutOfBounds)
        }
        PagedError::Io { .. } => {
            InferenceError::Model(GgufError::InvalidConfig("paged weights I/O error"))
        }
        PagedError::ChecksumMismatch { .. } => {
            InferenceError::Model(GgufError::InvalidConfig("paged weights checksum mismatch"))
        }
    }
}

/// Dequantize one embedding row into `out` (`cols` f32 values).
pub(crate) fn dequantize_token_row(
    provider: Option<&mut PagedWeights<'_>>,
    w: &WeightRef<'_>,
    token: usize,
    out: &mut [f32],
) -> Result<(), InferenceError> {
    match w {
        WeightRef::Resident(m) => {
            if token >= m.rows() {
                return Err(InferenceError::Model(GgufError::InvalidConfig(
                    "embedding token out of range",
                )));
            }
            m.dequantize_row(token, out);
            Ok(())
        }
        WeightRef::Paged { id, desc } => {
            if token >= desc.rows as usize || desc.rows == u32::MAX {
                return Err(InferenceError::Model(GgufError::InvalidConfig(
                    "embedding token out of range",
                )));
            }
            let Some(provider) = provider else {
                return Err(InferenceError::Model(GgufError::InvalidConfig(
                    "paged weights require a provider",
                )));
            };
            let lease = provider
                .pin_rows(
                    &[RowSpan {
                        tensor: *id,
                        start_row: token as u32,
                        end_row: token as u32 + 1,
                    }],
                    &(),
                )
                .map_err(map_paged_error)?;
            lease.matrix(0).dequantize_row(0, out);
            Ok(())
        }
    }
}

/// Matrix-vector/matrix multiply with optional paged weight tiling.
///
/// Resident matrices take the existing `matmul_pooled` call unchanged
/// (bit-identical resident path). Paged matrices are pinned in canonical
/// row tiles that fit `max_frame_bytes` (groups of four rows when possible),
/// and each tile is multiplied for every token; rows are independent, so the
/// resulting token/row arithmetic is identical to the resident path.
#[allow(clippy::too_many_arguments)]
pub(crate) fn matmul_weight(
    exec: &CpuExecutor<'_, dyn Backend + '_>,
    pool: &dyn WorkerPool,
    provider: Option<&mut PagedWeights<'_>>,
    w: &WeightRef<'_>,
    layer_idx: usize,
    hook: &mut dyn FnMut(usize) -> bool,
    x: &[f32],
    xq: Option<&[u8]>,
    xq_k: Option<&[u8]>,
    tokens: usize,
    rows: usize,
    out: &mut [f32],
    staging: &[AtomicU32],
) -> Result<(), InferenceError> {
    let m = match w {
        WeightRef::Resident(m) => {
            if rows != m.rows() {
                return Err(InferenceError::Model(GgufError::BadTensorShape));
            }
            matmul_pooled(exec, pool, m, x, xq, xq_k, tokens, rows, out, staging);
            return Ok(());
        }
        WeightRef::Paged { id, desc } => (*id, *desc),
    };
    let (id, desc) = m;
    if rows != desc.rows as usize {
        return Err(InferenceError::Model(GgufError::BadTensorShape));
    }
    let Some(provider) = provider else {
        return Err(InferenceError::Model(GgufError::InvalidConfig(
            "paged weights require a provider",
        )));
    };
    let cols = desc.cols as usize;
    let row_bytes = desc.row_bytes as usize;
    let max_frame = provider.max_frame_bytes() as usize;
    let mut tile = (max_frame / row_bytes.max(1)).max(1);
    if tile >= 4 {
        tile = tile / 4 * 4;
    }
    let tile = u32::try_from(tile.min(desc.rows as usize).max(1))
        .map_err(|_| InferenceError::Model(GgufError::BadTensorShape))?;
    let (qrow, qrow_k) = match desc.ty.activation_kind() {
        Some(ActivationKind::Q8_0) => (cols / QK * Q8_0_BLOCK_BYTES, 0usize),
        Some(ActivationKind::Q8_K) => (0usize, cols / QK_K * Q8_K_BLOCK_BYTES),
        None => (0usize, 0usize),
    };
    let mut start = 0u32;
    while start < desc.rows {
        let end = start.saturating_add(tile).min(desc.rows);
        if !hook(layer_idx) {
            return Err(InferenceError::Cancelled);
        }
        let lease = provider
            .pin_rows(
                &[RowSpan {
                    tensor: id,
                    start_row: start,
                    end_row: end,
                }],
                &(),
            )
            .map_err(map_paged_error)?;
        let tile_mat = lease.matrix(0);
        let local_rows = (end - start) as usize;
        for t in 0..tokens {
            let xt = &x[t * cols..(t + 1) * cols];
            let xqt = if qrow == 0 {
                None
            } else {
                xq.map(|q| &q[t * qrow..(t + 1) * qrow])
            };
            let xqt_k = if qrow_k == 0 {
                None
            } else {
                xq_k.map(|q| &q[t * qrow_k..(t + 1) * qrow_k])
            };
            let out_start = t * rows + start as usize;
            let out_t = &mut out[out_start..out_start + local_rows];
            matmul_pooled(
                exec, pool, &tile_mat, xt, xqt, xqt_k, 1, local_rows, out_t, staging,
            );
        }
        start = end;
    }
    Ok(())
}

impl<'m, 'a> Session<'m, 'a> {
    /// Paged counterpart of [`Session::prefill`]: Llama and Qwen3.5, with
    /// weights streamed row-tile by row-tile through the caller-owned
    /// provider.
    pub fn prefill_paged(
        &mut self,
        tokens: &[u32],
        backend: &dyn Backend,
        pool: &dyn WorkerPool,
        hook: &mut dyn crate::StepHook,
        provider: &mut PagedWeights<'_>,
    ) -> Result<(), InferenceError> {
        if tokens.is_empty() {
            return Err(InferenceError::EmptyInput);
        }
        let vocab = self.model.config.vocab_size;
        for &t in tokens {
            if t as usize >= vocab {
                return Err(InferenceError::TokenOutOfRange(t));
            }
        }
        if tokens.len() > self.context_len.saturating_sub(self.pos) {
            return Err(InferenceError::ContextExhausted);
        }
        if let Some(state) = self.accelerator.as_mut() {
            if state.has_pending_paged_hold() {
                let _ = state.resolve_paged_hold_confirmed(provider);
            }
        }
        if matches!(self.state, SessionState::Qwen35(_)) {
            let mut done = 0usize;
            while done < tokens.len() {
                let chunk_len = core::cmp::min(crate::qwen35::BATCH, tokens.len() - done);
                let base_pos = self.pos;
                let last = done + chunk_len == tokens.len();
                self.forward_qwen35(
                    &tokens[done..done + chunk_len],
                    crate::PlacementPhase::Prefill,
                    base_pos,
                    last,
                    backend,
                    pool,
                    &mut |layer| hook.between_layers(layer),
                    Some(&mut *provider),
                )?;
                self.pos = base_pos + chunk_len;
                done += chunk_len;
            }
            return Ok(());
        }
        let mut done = 0usize;
        while done < tokens.len() {
            let chunk_len = core::cmp::min(crate::PREFILL_BATCH, tokens.len() - done);
            let base_pos = self.pos;
            self.forward(
                &tokens[done..done + chunk_len],
                crate::PlacementPhase::Prefill,
                base_pos,
                backend,
                pool,
                &mut |layer| hook.between_layers(layer),
                Some(&mut *provider),
            )?;
            self.pos = base_pos + chunk_len;
            done += chunk_len;
        }
        Ok(())
    }

    /// Paged counterpart of [`Session::decode`]: Llama and Qwen3.5.
    pub fn decode_paged(
        &mut self,
        token: u32,
        backend: &dyn Backend,
        pool: &dyn WorkerPool,
        hook: &mut dyn crate::StepHook,
        provider: &mut PagedWeights<'_>,
    ) -> Result<(), InferenceError> {
        if token as usize >= self.model.config.vocab_size {
            return Err(InferenceError::TokenOutOfRange(token));
        }
        if self.pos >= self.context_len {
            return Err(InferenceError::ContextExhausted);
        }
        if let Some(state) = self.accelerator.as_mut() {
            if state.has_pending_paged_hold() {
                let _ = state.resolve_paged_hold_confirmed(provider);
            }
        }
        let pos = self.pos;
        if matches!(self.state, SessionState::Qwen35(_)) {
            self.forward_qwen35(
                &[token],
                crate::PlacementPhase::Decode,
                pos,
                true,
                backend,
                pool,
                &mut |layer| hook.between_layers(layer),
                Some(&mut *provider),
            )?;
        } else {
            self.forward(
                &[token],
                crate::PlacementPhase::Decode,
                pos,
                backend,
                pool,
                &mut |layer| hook.between_layers(layer),
                Some(&mut *provider),
            )?;
        }
        self.pos = pos + 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::{Model, NoHook, SessionOptions};
    use alloc::vec::Vec;
    use backend_scalar::Scalar;
    use model_format::{Gguf, Limits};
    use paged_weights::{CacheConfig, HeaderLimits, PagedWeights};
    use platform_api::InlinePool;
    use storage_api::StorageError;

    struct MemShard(Vec<u8>);

    impl paged_weights::ShardStore for MemShard {
        fn shard_count(&self) -> u32 {
            1
        }
        fn size(&mut self, shard: u32) -> Result<u64, StorageError> {
            if shard == 0 {
                Ok(self.0.len() as u64)
            } else {
                Err(StorageError::BadPath)
            }
        }
        fn read_exact_at(
            &mut self,
            shard: u32,
            offset: u64,
            buf: &mut [u8],
        ) -> Result<(), StorageError> {
            if shard != 0 {
                return Err(StorageError::BadPath);
            }
            let start = usize::try_from(offset)
                .map_err(|_| StorageError::Corrupt(paged_weights::SHORT_READ))?;
            let end = start
                .checked_add(buf.len())
                .ok_or(StorageError::Corrupt(paged_weights::SHORT_READ))?;
            let data = self
                .0
                .get(start..end)
                .ok_or(StorageError::Corrupt(paged_weights::SHORT_READ))?;
            buf.copy_from_slice(data);
            Ok(())
        }
    }

    fn push_str(out: &mut alloc::vec::Vec<u8>, s: &str) {
        out.extend_from_slice(&(s.len() as u64).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    fn kv_str(out: &mut alloc::vec::Vec<u8>, key: &str, val: &str) {
        push_str(out, key);
        out.extend_from_slice(&8u32.to_le_bytes());
        push_str(out, val);
    }
    fn kv_u32(out: &mut alloc::vec::Vec<u8>, key: &str, val: u32) {
        push_str(out, key);
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    }
    fn kv_f32(out: &mut alloc::vec::Vec<u8>, key: &str, val: f32) {
        push_str(out, key);
        out.extend_from_slice(&6u32.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    }
    fn kv_str_array(out: &mut alloc::vec::Vec<u8>, key: &str, vals: &[alloc::string::String]) {
        push_str(out, key);
        out.extend_from_slice(&9u32.to_le_bytes());
        out.extend_from_slice(&8u32.to_le_bytes());
        out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
        for v in vals {
            push_str(out, v);
        }
    }
    fn gen(seed: u64, n: usize, scale: f32) -> alloc::vec::Vec<f32> {
        let mut x = seed;
        let mut out = alloc::vec::Vec::with_capacity(n);
        for _ in 0..n {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let u = ((x >> 33) as u32) as f32 / (u32::MAX as f32 * 0.5) - 1.0;
            out.push(u * scale);
        }
        out
    }

    const VOCAB: usize = 16;
    const DIM: usize = 8;
    const HIDDEN: usize = 12;
    const N_LAYERS: usize = 2;
    const N_HEADS: usize = 2;
    const N_KV_HEADS: usize = 1;
    const HEAD_DIM: usize = DIM / N_HEADS;
    const MAX_SEQ: usize = 32;
    const KV_DIM: usize = N_KV_HEADS * HEAD_DIM;

    fn build_gguf() -> alloc::vec::Vec<u8> {
        let mut seed = 10u64;
        let mut next = |n: usize| {
            seed += 1;
            gen(seed, n, 0.25)
        };
        let token_embd = next(VOCAB * DIM);
        let output = next(VOCAB * DIM);
        let output_norm = gen(999, DIM, 0.2);
        struct LW {
            attn_norm: alloc::vec::Vec<f32>,
            ffn_norm: alloc::vec::Vec<f32>,
            attn_q: alloc::vec::Vec<f32>,
            attn_k: alloc::vec::Vec<f32>,
            attn_v: alloc::vec::Vec<f32>,
            attn_output: alloc::vec::Vec<f32>,
            ffn_gate: alloc::vec::Vec<f32>,
            ffn_up: alloc::vec::Vec<f32>,
            ffn_down: alloc::vec::Vec<f32>,
        }
        let mut layers = alloc::vec::Vec::new();
        for _ in 0..N_LAYERS {
            layers.push(LW {
                attn_norm: next(DIM),
                ffn_norm: next(DIM),
                attn_q: next(DIM * DIM),
                attn_k: next(KV_DIM * DIM),
                attn_v: next(KV_DIM * DIM),
                attn_output: next(DIM * DIM),
                ffn_gate: next(HIDDEN * DIM),
                ffn_up: next(HIDDEN * DIM),
                ffn_down: next(DIM * HIDDEN),
            });
        }
        let mut entries: alloc::vec::Vec<(
            alloc::string::String,
            alloc::vec::Vec<u64>,
            alloc::vec::Vec<f32>,
        )> = alloc::vec::Vec::new();
        entries.push((
            "token_embd.weight".into(),
            alloc::vec![DIM as u64, VOCAB as u64],
            token_embd,
        ));
        entries.push((
            "output_norm.weight".into(),
            alloc::vec![DIM as u64],
            output_norm,
        ));
        entries.push((
            "output.weight".into(),
            alloc::vec![DIM as u64, VOCAB as u64],
            output,
        ));
        for (i, l) in layers.iter().enumerate() {
            let mut add =
                |suffix: &str, dims: alloc::vec::Vec<u64>, data: &alloc::vec::Vec<f32>| {
                    entries.push((alloc::format!("blk.{i}.{suffix}"), dims, data.clone()));
                };
            add("attn_norm.weight", alloc::vec![DIM as u64], &l.attn_norm);
            add("ffn_norm.weight", alloc::vec![DIM as u64], &l.ffn_norm);
            add(
                "attn_q.weight",
                alloc::vec![DIM as u64, DIM as u64],
                &l.attn_q,
            );
            add(
                "attn_k.weight",
                alloc::vec![DIM as u64, KV_DIM as u64],
                &l.attn_k,
            );
            add(
                "attn_v.weight",
                alloc::vec![DIM as u64, KV_DIM as u64],
                &l.attn_v,
            );
            add(
                "attn_output.weight",
                alloc::vec![DIM as u64, DIM as u64],
                &l.attn_output,
            );
            add(
                "ffn_gate.weight",
                alloc::vec![DIM as u64, HIDDEN as u64],
                &l.ffn_gate,
            );
            add(
                "ffn_up.weight",
                alloc::vec![DIM as u64, HIDDEN as u64],
                &l.ffn_up,
            );
            add(
                "ffn_down.weight",
                alloc::vec![HIDDEN as u64, DIM as u64],
                &l.ffn_down,
            );
        }
        let mut offsets = alloc::vec::Vec::new();
        let mut off = 0u64;
        for (_, _, data) in &entries {
            offsets.push(off);
            off += (data.len() * 4) as u64;
            off = off.div_ceil(32) * 32;
        }
        let mut out = alloc::vec::Vec::new();
        out.extend_from_slice(b"GGUF");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
        out.extend_from_slice(&11u64.to_le_bytes());
        let mut kv = alloc::vec::Vec::new();
        kv_str(&mut kv, "general.architecture", "llama");
        let tokens: alloc::vec::Vec<alloc::string::String> =
            (0..VOCAB).map(|i| alloc::format!("t{i}")).collect();
        kv_str_array(&mut kv, "tokenizer.ggml.tokens", &tokens);
        kv_u32(&mut kv, "llama.embedding_length", DIM as u32);
        kv_u32(&mut kv, "llama.feed_forward_length", HIDDEN as u32);
        kv_u32(&mut kv, "llama.block_count", N_LAYERS as u32);
        kv_u32(&mut kv, "llama.attention.head_count", N_HEADS as u32);
        kv_u32(&mut kv, "llama.attention.head_count_kv", N_KV_HEADS as u32);
        kv_u32(&mut kv, "llama.context_length", MAX_SEQ as u32);
        kv_f32(&mut kv, "llama.rope.freq_base", 10_000.0);
        kv_f32(&mut kv, "llama.attention.layer_norm_rms_epsilon", 1e-5);
        kv_u32(&mut kv, "llama.rope.dimension_count", HEAD_DIM as u32);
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
            assert_eq!(out.len(), data_start + *offset as usize);
            for &v in data.iter() {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out
    }

    fn greedy(logits: &[f32]) -> u32 {
        let mut best = 0usize;
        for (i, &v) in logits.iter().enumerate().skip(1) {
            if v > logits[best] {
                best = i;
            }
        }
        best as u32
    }

    #[test]
    fn paged_llama_matches_resident_tokens_and_logits() {
        let bytes = build_gguf();
        let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
        let resident = Model::load(&gguf).unwrap();
        let budget = 512u64;
        let frame = 128u32;
        let mut provider = PagedWeights::open(
            alloc::boxed::Box::new(MemShard(bytes.clone())),
            CacheConfig {
                budget_bytes: budget,
                max_frame_bytes: frame,
            },
            &HeaderLimits::default(),
        )
        .unwrap();
        let mut paged = Model::load_paged(&mut provider).unwrap();
        assert!(paged.is_paged());
        assert_eq!(paged.config, resident.config);
        assert!(matches!(
            paged.adopt_q4_0x4(&crate::Q4x4Repacked::default()),
            Err(InferenceError::Model(GgufError::InvalidConfig(_)))
        ));
        assert_eq!(paged.weight_bytes(), resident.weight_bytes());
        assert!(paged.weight_bytes() > budget);

        let backend = Scalar;
        let pool = InlinePool;
        let prompt = [
            1u32, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4,
        ];
        let gen_tokens = 8usize;
        let opts = SessionOptions {
            kv_type: crate::KvType::F32,
            context_len: 32,
            max_bytes: u64::MAX,
        };
        let mut rs = Session::new(&resident, opts).unwrap();
        let mut ps = Session::new(&paged, opts).unwrap();
        let mut hook = NoHook;
        rs.prefill(&prompt, &backend, &pool, &mut hook).unwrap();
        ps.prefill_paged(&prompt, &backend, &pool, &mut hook, &mut provider)
            .unwrap();
        let mut max_diff = 0f32;
        for (a, b) in rs.logits().iter().zip(ps.logits()) {
            max_diff = max_diff.max((a - b).abs());
        }
        let mut r_tokens = alloc::vec::Vec::new();
        let mut p_tokens = alloc::vec::Vec::new();
        r_tokens.push(greedy(rs.logits()));
        p_tokens.push(greedy(ps.logits()));
        for _ in 0..gen_tokens {
            let rt = *r_tokens.last().unwrap();
            let pt = *p_tokens.last().unwrap();
            rs.decode(rt, &backend, &pool, &mut hook).unwrap();
            ps.decode_paged(pt, &backend, &pool, &mut hook, &mut provider)
                .unwrap();
            for (a, b) in rs.logits().iter().zip(ps.logits()) {
                max_diff = max_diff.max((a - b).abs());
            }
            r_tokens.push(greedy(rs.logits()));
            p_tokens.push(greedy(ps.logits()));
        }
        assert_eq!(r_tokens, p_tokens, "paged token ids must match resident");
        assert!(max_diff <= 1e-5, "max logit abs diff too large: {max_diff}");
        let stats = provider.stats();
        let resident_bytes = provider.resident_bytes();
        std::println!(
            "synthetic paged: max_logit_abs_diff={max_diff} hits={} misses={} evictions={} reads={} bytes_read={} peak_resident_bytes={} small_weight_bytes={} metadata_bytes={} model_weight_bytes={}",
            stats.hits,
            stats.misses,
            stats.evictions,
            stats.reads,
            stats.bytes_read,
            resident_bytes.peak_resident_bytes,
            stats.small_weight_bytes,
            stats.metadata_bytes,
            paged.weight_bytes()
        );
        assert!(stats.misses > 0);
        assert!(stats.evictions > 0);
        assert_eq!(stats.pinned_bytes, 0);
        assert!(stats.cache_live_bytes <= budget);
        assert!(resident_bytes.peak_resident_bytes < paged.weight_bytes());

        struct CancelAtLayer1;
        impl crate::StepHook for CancelAtLayer1 {
            fn between_layers(&mut self, layer: usize) -> bool {
                layer < 1
            }
        }
        let pos_before = ps.position();
        assert_eq!(
            ps.decode_paged(0, &backend, &pool, &mut CancelAtLayer1, &mut provider)
                .unwrap_err(),
            InferenceError::Cancelled
        );
        assert_eq!(ps.position(), pos_before);
        assert_eq!(provider.stats().pinned_bytes, 0);
    }
}
