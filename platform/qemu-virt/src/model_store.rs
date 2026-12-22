//! Optional compiled-in GGUF model (`embed-model` feature), 32-byte aligned
//! and exposed as `platform_api::ModelStore`.

use platform_api::ModelStore;
use storage_api::FileStore;

/// Model filesystem hook. Return the mounted virtio-blk filesystem here
/// once the QEMU platform owns it.
pub fn file_store(_platform: &mut crate::KernelPlatform) -> Option<&mut dyn FileStore> {
    None
}

#[cfg(feature = "embed-model")]
mod embedded {
    use super::*;

    const MODEL_LEN: usize = include_bytes!(env!("BMLLM_MODEL_ABS")).len();

    #[repr(C, align(32))]
    struct Aligned<const N: usize>([u8; N]);

    static MODEL_DATA: Aligned<MODEL_LEN> = Aligned(*include_bytes!(env!("BMLLM_MODEL_ABS")));

    /// `ModelStore` backed by the single embedded GGUF blob.
    pub struct EmbeddedModelStore {
        name: &'static str,
        bytes: &'static [u8],
    }

    static STORE: EmbeddedModelStore = EmbeddedModelStore {
        name: "embedded-model.gguf",
        bytes: &MODEL_DATA.0,
    };

    pub fn store() -> &'static dyn ModelStore {
        &STORE
    }

    impl ModelStore for EmbeddedModelStore {
        fn count(&self) -> usize {
            1
        }

        fn name(&self, i: usize) -> &str {
            if i == 0 {
                self.name
            } else {
                ""
            }
        }

        fn bytes(&self, i: usize) -> Option<&[u8]> {
            if i == 0 {
                Some(self.bytes)
            } else {
                None
            }
        }
    }
}

#[cfg(feature = "embed-model")]
pub use embedded::store as embedded_store;

/// Returns the embedded model store when built with `embed-model`.
pub fn model_store() -> Option<&'static dyn ModelStore> {
    #[cfg(feature = "embed-model")]
    {
        Some(embedded::store())
    }
    #[cfg(not(feature = "embed-model"))]
    {
        None
    }
}
