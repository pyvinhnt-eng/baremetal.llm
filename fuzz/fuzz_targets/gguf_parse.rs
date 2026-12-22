#![no_main]

use inference_core::Model;
use libfuzzer_sys::fuzz_target;
use model_format::{Gguf, Limits, LlamaConfig, ModelArch};

/// Bounds applied to untrusted GGUF bytes: much smaller than `Limits::default`
/// so a malformed file cannot make the parser allocate large tables.
const SMALL_LIMITS: Limits = Limits {
    max_tensors: 64,
    max_metadata_kv: 128,
    max_string_len: 4 * 1024,
    max_array_len: 4 * 1024,
    max_dims: 4,
};

fuzz_target!(|data: &[u8]| {
    let Ok(g) = Gguf::parse(data, &SMALL_LIMITS) else {
        return;
    };
    let _ = LlamaConfig::from_gguf(&g);
    let _ = ModelArch::detect(&g);
    let _ = g.split_info();
    let _ = Model::load(&g);
});
