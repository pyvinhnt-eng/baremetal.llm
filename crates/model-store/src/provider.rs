//! Weight-provider interface (design + trait only).
//!
//! `ResidentWeights` exposes tensors from a parsed [`model_format::Gguf`]
//! view (single-file or multi-shard). The paged trait below is a **design
//! sketch only**: out-of-core / paged weight execution is NOT implemented in
//! this engine. Inference still loads every shard into RAM and passes slices
//! to `inference-core`.

use alloc::string::String;
use compute::GgmlType;
use model_format::Gguf;

/// Failure to resolve or read a tensor through a weight provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeightError {
    /// No tensor with that name exists in the model.
    MissingTensor,
    /// Requested byte range is outside the tensor.
    OutOfBounds,
    /// Paged/out-of-core access is not implemented.
    NotImplemented(&'static str),
}

/// Geometry and origin of one tensor in a multi-shard model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TensorDescriptor {
    pub name: String,
    pub dims: [u64; 4],
    pub n_dims: u32,
    pub ty: GgmlType,
    /// Zero-based shard index (0 for a single-file model).
    pub shard: u32,
    /// Absolute byte offset inside that shard's file.
    pub offset: u64,
    /// Tensor byte length.
    pub len: u64,
}

/// Source of resident model weights. Implementations return a borrowed slice
/// for a tensor; they never allocate per token and never perform I/O.
pub trait WeightProvider {
    /// Borrow the bytes of tensor `name` from its owning shard buffer.
    fn tensor(&self, name: &str) -> Result<&[u8], WeightError>;
    /// Geometry and `(shard, offset)` origin of tensor `name`.
    fn descriptor(&self, name: &str) -> Result<TensorDescriptor, WeightError>;
}

/// Resident weight provider backed by a single-file or multi-shard GGUF view.
#[derive(Clone, Copy, Debug)]
pub struct ResidentWeights<'g, 'a> {
    gguf: &'g Gguf<'a>,
}

impl<'g, 'a> ResidentWeights<'g, 'a> {
    pub fn new(gguf: &'g Gguf<'a>) -> Self {
        Self { gguf }
    }
    pub fn gguf(&self) -> &'g Gguf<'a> {
        self.gguf
    }
}

impl WeightProvider for ResidentWeights<'_, '_> {
    fn tensor(&self, name: &str) -> Result<&[u8], WeightError> {
        self.gguf
            .tensor(name)
            .map(|t| t.data)
            .ok_or(WeightError::MissingTensor)
    }

    fn descriptor(&self, name: &str) -> Result<TensorDescriptor, WeightError> {
        let t = self.gguf.tensor(name).ok_or(WeightError::MissingTensor)?;
        Ok(TensorDescriptor {
            name: String::from(t.name),
            dims: t.dims,
            n_dims: t.n_dims,
            ty: t.ty,
            shard: t.shard,
            offset: t.offset,
            len: t.data.len() as u64,
        })
    }
}

/// **Design sketch only — not implemented.** Future paged provider for models
/// that do not fit in RAM: tensor metadata comes from the header, while byte
/// ranges are fetched on demand from shards through a cache (see
/// `BlockCache`) into caller-provided buffers. No implementation exists and
/// no inference path calls this trait yet.
pub trait PagedWeightProvider {
    /// Header-only tensor geometry, including the owning shard.
    fn descriptor(&self, name: &str) -> Result<TensorDescriptor, WeightError>;
    /// Fill `dst` with the bytes of `name` starting at `offset`.
    fn read_tensor_range(
        &mut self,
        name: &str,
        offset: u64,
        dst: &mut [u8],
    ) -> Result<(), WeightError>;
    /// Optional hint that the given byte range will be consumed next.
    fn prefetch(&mut self, _name: &str, _offset: u64, _len: u64) -> Result<(), WeightError> {
        Err(WeightError::NotImplemented("prefetch"))
    }
}
