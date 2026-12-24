//! Whole-process memory admission from the header alone, before any large
//! allocation. Both gates are opt-in (`--ram-budget-mib`): the host measures no
//! free RAM, so none is invented. A resident run that does not fit is refused;
//! paged inference is never substituted for it.

use model_store::{
    check_estimated_budget, estimate_paged, host::DirStore, inspect_split_file, paged_frame_budget,
    paged_min_cache_bytes, EstimateError, InspectLimits, KvPrecision, MemoryBudget, MemoryEstimate,
    ModelError, RuntimeConfig,
};
use std::path::Path;

/// `--kv` spelling to the estimator's storage type.
pub fn kv_precision(kv: inference_core::KvType) -> KvPrecision {
    match kv {
        inference_core::KvType::F32 => KvPrecision::F32,
        inference_core::KvType::F16 => KvPrecision::F16,
        inference_core::KvType::Q8_0 => KvPrecision::Q8_0,
    }
}

/// Refuses a resident run of the single-file model at `path` whose estimate
/// exceeds `available` bytes, with [`ModelError::OutOfBudgetEstimate`]. Only
/// the header is read. `context` defaults to the model's, capped at `cap`.
pub fn resident(
    path: &Path,
    context: Option<usize>,
    cap: usize,
    kv: inference_core::KvType,
    prefill_batch: usize,
    available: u64,
) -> Result<MemoryEstimate, ModelError> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| ModelError::from(storage_api::StorageError::NotFound))?;
    let mut store = DirStore::new(dir);
    let context_len = match context {
        Some(c) => c,
        None => model_store::inspect_file(&mut store, name, &InspectLimits::default())?
            .context_len
            .map_or(cap, |m| m.min(cap as u64) as usize),
    };
    let runtime = RuntimeConfig::new(context_len, 0)
        .with_kv(kv_precision(kv))
        .with_prefill_batch(prefill_batch);
    check_estimated_budget(&mut store, name, MemoryBudget::new(available, 0), &runtime)
}

/// Frame-cache bytes a paged run of `shards` (in `root`) may use inside a
/// total budget of `available` bytes, decided from the header. Returns the
/// header estimate without frames alongside it.
pub fn paged(
    root: &Path,
    shards: &[String],
    context_len: usize,
    kv: inference_core::KvType,
    frame_bytes: u64,
    available: u64,
) -> Result<(u64, MemoryEstimate), ModelError> {
    let mut store = DirStore::new(root);
    let info = inspect_split_file(&mut store, shards, &InspectLimits::default())?;
    // Paged sessions use the default prefill chunk size.
    let runtime = RuntimeConfig::new(context_len, 0).with_kv(kv_precision(kv));
    let fixed = estimate_paged(&info, &runtime, false).map_err(|e| match e {
        EstimateError::Missing(k) | EstimateError::InvalidConfig(k) => ModelError::BadTensor(k),
        EstimateError::Overflow => ModelError::BadTensor("estimate overflow"),
    })?;
    let min_cache = paged_min_cache_bytes(&info, frame_bytes);
    match paged_frame_budget(&fixed, min_cache, available) {
        Ok(cache) => Ok((cache, fixed)),
        Err(estimate) => Err(ModelError::OutOfBudgetEstimate {
            estimate,
            available,
        }),
    }
}
