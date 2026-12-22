#![no_main]
//! Split-GGUF header validation: the input is cut into 1..=4 shards by a
//! leading count byte and 2-byte little-endian length prefixes; the shards
//! are validated in order and, if consistent, inspected and estimated.
use libfuzzer_sys::fuzz_target;
use model_store::{estimate, inspect_split_file, validate_split_headers, InspectLimits, RuntimeConfig};

mod mem_store;

fn limits() -> InspectLimits {
    InspectLimits {
        max_tensors: 256,
        max_metadata_kv: 256,
        max_string_len: 4096,
        max_array_len: 4096,
        max_header_bytes: 1 << 20,
        chunk: 4096,
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((&count, mut rest)) = data.split_first() else { return };
    let shards = usize::from(count % 4) + 1;
    let mut store = mem_store::MemStore { files: Default::default() };
    let mut paths = Vec::new();
    for i in 0..shards {
        let body = if i + 1 == shards || rest.len() < 2 {
            core::mem::take(&mut rest)
        } else {
            let n = usize::from(u16::from_le_bytes([rest[0], rest[1]])).min(rest.len() - 2);
            let (b, r) = rest[2..].split_at(n);
            rest = r;
            b
        };
        let path = format!("m-{:05}-of-{:05}.gguf", i + 1, shards);
        store.files.insert(path.clone(), body.to_vec());
        paths.push(path);
    }
    let l = limits();
    let _ = validate_split_headers(&mut store, &paths, &l);
    if let Ok(info) = inspect_split_file(&mut store, &paths, &l) {
        let _ = estimate(&info, &RuntimeConfig::new(info.context_len.unwrap_or(128).min(4096) as usize, 1 << 20));
    }
});
