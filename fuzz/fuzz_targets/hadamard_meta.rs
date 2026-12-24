//! `prism.hadamard.*` parsing on arbitrary GGUF bytes: no panics, and every
//! described rotation fits the tensor it names.
#![no_main]
use libfuzzer_sys::fuzz_target;
use model_format::{hadamard, Gguf, Limits};

fuzz_target!(|data: &[u8]| {
    let limits = Limits {
        max_tensors: 256,
        max_metadata_kv: 256,
        max_string_len: 4096,
        max_array_len: 1 << 16,
        max_dims: 4,
    };
    let Ok(g) = Gguf::parse(data, &limits) else { return };
    let Ok(Some(h)) = hadamard::from_gguf(&g) else { return };
    for name in h.names() {
        let rotation = h.rotation(name).expect("listed name has a rotation");
        let width = g.tensor(name).expect("listed tensor exists").dims[0];
        assert!(rotation.fits(width as usize));
    }
});
