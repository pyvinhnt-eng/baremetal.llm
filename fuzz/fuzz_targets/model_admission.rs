#![no_main]
//! Model admission: header-only inspection of untrusted GGUF bytes, then the
//! memory estimate and budget check with fuzzer-chosen runtime settings.
//! Must never panic or overflow, whatever the header declares.
use libfuzzer_sys::fuzz_target;
use model_store::{estimate, estimate_within_budget, inspect_bytes, InspectLimits, RuntimeConfig};

fuzz_target!(|data: &[u8]| {
    if data.len() < 20 {
        return;
    }
    let (cfg, gguf) = data.split_at(20);
    let word = |i: usize| u32::from_le_bytes([cfg[i], cfg[i + 1], cfg[i + 2], cfg[i + 3]]);
    let limits = InspectLimits {
        max_tensors: 256,
        max_metadata_kv: 256,
        max_string_len: 4096,
        max_array_len: 4096,
        max_header_bytes: 1 << 20,
        chunk: 4096,
    };
    let Ok(info) = inspect_bytes(gguf, &limits) else { return };
    let mut rc = RuntimeConfig::new(word(0) as usize, u64::from(word(4)) << 8);
    rc.prefill_batch = word(8) as usize;
    let budget = (u64::from(word(12)) << 32) | u64::from(word(16));
    let _ = estimate(&info, &rc);
    let _ = estimate_within_budget(&info, &rc, budget);
});
