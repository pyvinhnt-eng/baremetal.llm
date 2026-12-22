//! Split-GGUF (llama.cpp `gguf-split`) validation and catalogue helpers.
//!
//! Convention: files are named `<name>-00001-of-0000N.gguf`; every shard
//! carries `split.no` (u16, zero-based), `split.count` (u16) and
//! `split.tensors.count` (i32, total tensors across all shards). Original
//! model metadata (architecture, tokenizer, hyper-parameters) lives in shard
//! 0 only, so the multi-shard model view takes metadata from shard 0 and
//! tensors from every shard.

use crate::inspect::{inspect_file, read_shard_header_file, InspectLimits, ModelInfo, SplitHeader};
use crate::ModelError;
use alloc::string::String;
use alloc::vec::Vec;
use model_format::parse_shard_file_name;
use storage_api::FileStore;

/// Cross-shard facts validated from shard headers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitSummary {
    pub shard_count: u16,
    pub total_size: u64,
    pub tensor_count: u64,
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn validate_plain_or_single(header: &SplitHeader, path: &str) -> Result<u64, ModelError> {
    match (
        header.split_no,
        header.split_count,
        header.split_tensors_count,
    ) {
        (None, None, None) => {
            // A plain GGUF whose file name claims to be a multi-shard or
            // non-first shard is rejected even without split.* metadata.
            if let Some(parsed) = parse_shard_file_name(basename(path)) {
                if parsed.count != 1 || parsed.index != 1 {
                    return Err(ModelError::Split("shard_count_mismatch"));
                }
            }
        }
        (Some(no), Some(count), Some(tensors)) => {
            if count != 1 {
                return Err(ModelError::Split("split_count_mismatch"));
            }
            if no != 0 {
                return Err(ModelError::Split("shard_order"));
            }
            if tensors as u64 != header.declared_tensors
                || header.tensor_names.len() as u64 != header.declared_tensors
            {
                return Err(ModelError::Split("split_tensor_count_mismatch"));
            }
            if let Some(parsed) = parse_shard_file_name(basename(path)) {
                if parsed.count != 1 || parsed.index != 1 {
                    return Err(ModelError::Split("shard_count_mismatch"));
                }
            }
        }
        _ => return Err(ModelError::Split("missing_split_metadata")),
    }
    Ok(header.declared_tensors)
}

/// Validate header-level split consistency for `paths` (expected in shard
/// order). Reads headers only, never tensor data.
pub fn validate_split_headers(
    store: &mut dyn FileStore,
    paths: &[String],
    limits: &InspectLimits,
) -> Result<SplitSummary, ModelError> {
    if paths.is_empty() {
        return Err(ModelError::Split("no_shards"));
    }
    let n = paths.len();
    if n > u16::MAX as usize {
        return Err(ModelError::Split("too_many_shards"));
    }
    let mut total_size = 0u64;
    let mut headers: Vec<SplitHeader> = Vec::new();
    headers
        .try_reserve_exact(n)
        .map_err(|_| crate::alloc_failed::<SplitHeader>(n))?;
    let shard_size = |store: &mut dyn FileStore, path: &str| -> Result<u64, ModelError> {
        match store.size(path) {
            Ok(size) => Ok(size),
            Err(storage_api::StorageError::NotFound) => Err(ModelError::Split("missing_shard")),
            Err(e) => Err(e.into()),
        }
    };
    if n == 1 {
        let size = shard_size(store, &paths[0])?;
        let header = read_shard_header_file(store, &paths[0], limits)?;
        let tensor_count = validate_plain_or_single(&header, &paths[0])?;
        return Ok(SplitSummary {
            shard_count: 1,
            total_size: size,
            tensor_count,
        });
    }
    let first_base = parse_shard_file_name(basename(&paths[0]))
        .ok_or(ModelError::Split("shard_name"))?
        .base;
    for (i, path) in paths.iter().enumerate() {
        let parsed =
            parse_shard_file_name(basename(path)).ok_or(ModelError::Split("shard_name"))?;
        if parsed.base != first_base {
            return Err(ModelError::Split("shard_order"));
        }
        if parsed.index as usize != i + 1 {
            return Err(ModelError::Split("shard_order"));
        }
        if parsed.count as usize != n {
            return Err(ModelError::Split("shard_count_mismatch"));
        }
        let size = shard_size(store, path)?;
        total_size = total_size
            .checked_add(size)
            .ok_or(ModelError::Split("size_overflow"))?;
        headers.push(read_shard_header_file(store, path, limits)?);
    }
    let declared_first = headers[0]
        .split_tensors_count
        .ok_or(ModelError::Split("missing_split_metadata"))?;
    if declared_first < 0 {
        return Err(ModelError::Split("split_tensor_count_mismatch"));
    }
    let mut names: Vec<&str> = Vec::new();
    let mut total_names = 0u64;
    for (i, h) in headers.iter().enumerate() {
        let (Some(no), Some(count), Some(tensors)) =
            (h.split_no, h.split_count, h.split_tensors_count)
        else {
            return Err(ModelError::Split("missing_split_metadata"));
        };
        if count as usize != n {
            return Err(ModelError::Split("split_count_mismatch"));
        }
        if no as usize != i {
            return Err(ModelError::Split("shard_order"));
        }
        if tensors != declared_first {
            return Err(ModelError::Split("split_tensor_count_mismatch"));
        }
        if h.tensor_names.len() as u64 != h.declared_tensors {
            return Err(ModelError::Split("split_tensor_count_mismatch"));
        }
        total_names = total_names
            .checked_add(h.tensor_names.len() as u64)
            .ok_or(ModelError::Split("split_tensor_count_mismatch"))?;
        for name in &h.tensor_names {
            names
                .try_reserve(1)
                .map_err(|_| crate::alloc_failed::<&str>(names.len() + 1))?;
            names.push(name.as_str());
        }
    }
    if total_names != declared_first as u64 {
        return Err(ModelError::Split("split_tensor_count_mismatch"));
    }
    names.sort_unstable();
    if names.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(ModelError::Split("duplicate_tensor"));
    }
    let tensor_count = total_names;
    Ok(SplitSummary {
        shard_count: n as u16,
        total_size,
        tensor_count,
    })
}

/// Header-only inspect of a split model: validates every shard and returns
/// the first shard's metadata with aggregate `file_size`, `tensor_count` and
/// `shard_count`.
pub fn inspect_split_file(
    store: &mut dyn FileStore,
    paths: &[String],
    limits: &InspectLimits,
) -> Result<ModelInfo, ModelError> {
    let summary = validate_split_headers(store, paths, limits)?;
    let first = paths.first().ok_or(ModelError::Split("no_shards"))?;
    let mut info = inspect_file(store, first, limits)?;
    info.file_size = summary.total_size;
    info.tensor_count = summary.tensor_count;
    info.shard_count = summary.shard_count;
    Ok(info)
}

/// A parsed split model borrowing from the caller's loaded shard buffers.
/// `Gguf::parse_shards` itself lives in `model-format`; this alias documents
/// the model-store view used by loaders and tests.
pub type SplitGguf<'a> = model_format::Gguf<'a>;
