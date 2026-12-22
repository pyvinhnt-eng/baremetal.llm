mod support;

use model_store::{
    estimate, inspect_file, load_verified_file_with_policy_estimated, EstimateError, InspectLimits,
    IntegrityPolicy, MemoryBudget, ModelError, RuntimeConfig,
};
use support::{synthetic_model, MemFileStore};

#[test]
fn loader_refuses_over_budget_from_header_only_and_accepts_within_budget() {
    let bytes = synthetic_model();
    let path = "models/synth.gguf";
    let mut store = MemFileStore::new();
    store.insert(path, bytes.clone());
    let info = inspect_file(&mut store, path, &InspectLimits::default()).unwrap();
    let runtime = RuntimeConfig::new(32, 0);
    let est = estimate(&info, &runtime).unwrap();
    store.reset_counters();
    let err = load_verified_file_with_policy_estimated(
        &mut store,
        path,
        MemoryBudget::new(est.total - 1, 0),
        32,
        IntegrityPolicy::AllowUnverified,
    )
    .unwrap_err();
    match err {
        ModelError::OutOfBudgetEstimate {
            estimate: got,
            available,
        } => {
            assert_eq!(got, est);
            assert_eq!(available, est.total - 1);
        }
        other => panic!("expected OutOfBudgetEstimate, got {other:?}"),
    }
    // Refused before any tensor data was read: only header bytes were touched.
    assert!(
        store.max_end <= info.data_offset,
        "read past header: {} > {}",
        store.max_end,
        info.data_offset
    );
    assert!(store.bytes_read < info.file_size);

    // With enough advertised heap the same model loads.
    let (loaded, _integrity, got) = load_verified_file_with_policy_estimated(
        &mut store,
        path,
        MemoryBudget::new(est.total + 1024, 0),
        32,
        IntegrityPolicy::AllowUnverified,
    )
    .unwrap();
    assert_eq!(loaded.bytes(), bytes.as_slice());
    assert_eq!(got, est);

    // Context cap of 64 exceeds the synthetic model's context_length 32:
    // the estimated loader clamps to 32, so the returned estimate must match
    // the context-32 estimate and KV size, not a context-64 one.
    let (clamped_loaded, _integrity, clamped_est) = load_verified_file_with_policy_estimated(
        &mut store,
        path,
        MemoryBudget::new(u64::MAX, 0),
        64,
        IntegrityPolicy::AllowUnverified,
    )
    .unwrap();
    assert_eq!(clamped_loaded.bytes(), bytes.as_slice());
    assert_eq!(clamped_est, est);
    assert_eq!(clamped_est.kv_cache, est.kv_cache);
    // 2 layers * 2 (K+V) * 32 ctx * kv_dim 4 * 4 bytes = 2048 B; a context-64
    // KV cache would be 4096 B.
    let kv_dim = info.n_kv_heads.unwrap() * (info.embedding.unwrap() / info.n_heads.unwrap());
    assert_eq!(
        clamped_est.kv_cache,
        info.layers.unwrap() * 2 * 32 * kv_dim * 4
    );
    assert_eq!(clamped_est.kv_cache, 2048);
    assert_ne!(clamped_est.kv_cache, 4096);
    // Direct estimator calls still reject a context above the model maximum.
    assert_eq!(
        estimate(&info, &RuntimeConfig::new(64, 0)).unwrap_err(),
        EstimateError::InvalidConfig("context_len")
    );
}
