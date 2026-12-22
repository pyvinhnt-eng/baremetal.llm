//! Streaming SHA-256 verification with an optional `<file>.sha256` sidecar.

use crate::reader::{read_exact_at, zeroed, FileRead, ReadAt};
use crate::ModelError;
use alloc::string::String;
use benchmark::sha256::{hex, Sha256};
use storage_api::{FileStore, StorageError};

const CHUNK: usize = 64 * 1024;

/// Result of an integrity check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Integrity {
    /// A sidecar exists and matches.
    Verified { sha256: String },
    /// No sidecar: the digest was computed but there is nothing to compare to.
    Unverified { sha256: String },
    /// A sidecar exists and differs.
    Mismatch { expected: String, actual: String },
}

impl Integrity {
    pub fn sha256(&self) -> &str {
        match self {
            Self::Verified { sha256 } | Self::Unverified { sha256 } => sha256,
            Self::Mismatch { actual, .. } => actual,
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Verified { .. } => "verified",
            Self::Unverified { .. } => "unverified",
            Self::Mismatch { .. } => "MISMATCH",
        }
    }
}

/// Stream the digest of `src` in constant memory.
pub fn digest(src: &mut dyn ReadAt) -> Result<String, ModelError> {
    let mut h = Sha256::new();
    let size = src.size()?;
    let mut buf = zeroed(size.min(CHUNK as u64) as usize)?;
    let mut off = 0u64;
    while off < size {
        let len = (size - off).min(CHUNK as u64) as usize;
        read_exact_at(src, off, &mut buf[..len])?;
        h.update(&buf[..len]);
        off += len as u64;
    }
    Ok(hex(&h.finalize()))
}

/// Parse a `sha256sum`-style line: first token, 64 hex digits (any case).
pub fn parse_sidecar(text: &[u8]) -> Result<String, ModelError> {
    let s = core::str::from_utf8(text).map_err(|_| ModelError::BadSidecar)?;
    let tok = s.split_whitespace().next().ok_or(ModelError::BadSidecar)?;
    if tok.len() != 64 || !tok.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ModelError::BadSidecar);
    }
    Ok(tok.to_ascii_lowercase())
}

/// Digest `path` and compare with `<path>.sha256` when present.
pub fn verify_file(store: &mut dyn FileStore, path: &str) -> Result<Integrity, ModelError> {
    let expected = read_sidecar(store, path)?;
    let actual = digest(&mut FileRead { store, path })?;
    Ok(compare(expected, actual))
}

pub(crate) fn read_sidecar(
    store: &mut dyn FileStore,
    path: &str,
) -> Result<Option<String>, ModelError> {
    storage_api::validate_path(path)?;
    let mut side = String::from(path);
    side.push_str(".sha256");
    // A legal model path can be too long for a legal sidecar path.
    if storage_api::validate_path(&side).is_err() {
        return Ok(None);
    }
    let size = match store.size(&side) {
        Ok(size) if size <= 4096 => size,
        Ok(_) => return Err(ModelError::BadSidecar),
        Err(StorageError::NotFound) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let mut buf = zeroed(size as usize)?;
    read_exact_at(&mut FileRead { store, path: &side }, 0, &mut buf)?;
    Ok(Some(parse_sidecar(&buf)?))
}

/// Digest an in-memory (embedded) blob; `expected` is an optional known digest.
pub fn verify_bytes(bytes: &[u8], expected: Option<&str>) -> Result<Integrity, ModelError> {
    let expected = expected.map(|e| parse_sidecar(e.as_bytes())).transpose()?;
    Ok(verify_loaded(bytes, expected))
}

pub(crate) fn verify_loaded(bytes: &[u8], expected: Option<String>) -> Integrity {
    compare(expected, {
        let mut hash = Sha256::new();
        hash.update(bytes);
        hex(&hash.finalize())
    })
}

fn compare(expected: Option<String>, actual: String) -> Integrity {
    match expected {
        None => Integrity::Unverified { sha256: actual },
        Some(e) if e == actual => Integrity::Verified { sha256: actual },
        Some(e) => Integrity::Mismatch {
            expected: e,
            actual,
        },
    }
}
