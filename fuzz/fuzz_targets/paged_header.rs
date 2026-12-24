//! The paged loader's header parser on arbitrary GGUF bytes: no panics, and a
//! rotation it reads is the one the in-memory parser reads.
#![no_main]
use libfuzzer_sys::fuzz_target;
use model_format::{hadamard, Gguf, Limits};
use paged_weights::{HeaderLimits, HeaderModel, ShardStore, SHORT_READ};
use storage_api::StorageError;

struct Bytes<'a>(&'a [u8]);

impl ShardStore for Bytes<'_> {
    fn shard_count(&self) -> u32 {
        1
    }
    fn size(&mut self, _: u32) -> Result<u64, StorageError> {
        Ok(self.0.len() as u64)
    }
    fn read_exact_at(&mut self, _: u32, at: u64, buf: &mut [u8]) -> Result<(), StorageError> {
        let from = usize::try_from(at)
            .ok()
            .and_then(|at| self.0.get(at..)?.get(..buf.len()))
            .ok_or(StorageError::Corrupt(SHORT_READ))?;
        buf.copy_from_slice(from);
        Ok(())
    }
}

fuzz_target!(|data: &[u8]| {
    let limits = HeaderLimits {
        max_tensors: 256,
        max_metadata_kv: 256,
        max_string_len: 4096,
        max_array_len: 1 << 16,
        max_header_bytes: 1 << 20,
        chunk: 4096,
    };
    let Ok(header) = HeaderModel::open(&mut Bytes(data), &limits) else {
        return;
    };
    let Ok(Some(paged)) = header.hadamard() else {
        return;
    };
    let limits = Limits {
        max_tensors: 256,
        max_metadata_kv: 256,
        max_string_len: 4096,
        max_array_len: 1 << 16,
        max_dims: 4,
    };
    let Ok(gguf) = Gguf::parse(data, &limits) else {
        return;
    };
    let resident = hadamard::from_gguf(&gguf)
        .expect("the paged header accepted this rotation")
        .expect("the paged header found a rotation");
    assert!(paged.names().eq(resident.names()));
    for name in paged.names() {
        assert_eq!(paged.rotation(name), resident.rotation(name));
    }
});
