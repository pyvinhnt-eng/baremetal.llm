//! File-level storage contract (no_std + alloc) used by model loading and
//! persistent application data. Frozen Phase 17 contract.
//!
//! Implementations: a filesystem over a `block_device::BlockDevice`
//! (Agent B), a host directory (hosted/Android tests), and an in-memory store
//! for tests. Paths are `/`-separated, relative to the store root, ASCII
//! `[A-Za-z0-9._-]` components only (implementations reject anything else).
#![no_std]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

/// Storage errors. No implementation may panic on bad input or bad media.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StorageError {
    /// File or directory does not exist.
    NotFound,
    /// Path is malformed or uses forbidden characters.
    BadPath,
    /// Operation would exceed the store's quota or the medium's free space.
    QuotaExceeded,
    /// Store is read-only (medium or policy).
    ReadOnly,
    /// On-media data failed validation (checksum, magic, version, bounds).
    Corrupt(&'static str),
    /// The underlying block device failed (timeout, I/O, not ready).
    Device(&'static str),
    /// Not supported by this store.
    Unsupported,
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("not found"),
            Self::BadPath => f.write_str("bad path"),
            Self::QuotaExceeded => f.write_str("quota exceeded"),
            Self::ReadOnly => f.write_str("read-only"),
            Self::Corrupt(w) => write!(f, "corrupt: {w}"),
            Self::Device(w) => write!(f, "device error: {w}"),
            Self::Unsupported => f.write_str("unsupported"),
        }
    }
}

/// Directory entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirEntry {
    /// Name within its directory.
    pub name: String,
    /// Size in bytes (0 for directories).
    pub size: u64,
    /// True for directories.
    pub is_dir: bool,
}

/// Counters for the storage path, frozen Phase 20 contract.
///
/// `requests` and `bytes` count block-device reads (including metadata),
/// `read_calls` counts `FileStore::read_at` calls, and `max_request_bytes` is
/// the largest single block-device read. `cache_hits`/`cache_misses`/`ns` are
/// left zero until a timed host or device backend reports them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IoStats {
    pub requests: u64,
    pub bytes: u64,
    pub read_calls: u64,
    pub max_request_bytes: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub ns: u64,
}

impl IoStats {
    /// Field-wise saturating addition.
    pub const fn saturating_add(self, other: Self) -> Self {
        Self {
            requests: self.requests.saturating_add(other.requests),
            bytes: self.bytes.saturating_add(other.bytes),
            read_calls: self.read_calls.saturating_add(other.read_calls),
            max_request_bytes: if self.max_request_bytes >= other.max_request_bytes {
                self.max_request_bytes
            } else {
                other.max_request_bytes
            },
            cache_hits: self.cache_hits.saturating_add(other.cache_hits),
            cache_misses: self.cache_misses.saturating_add(other.cache_misses),
            ns: self.ns.saturating_add(other.ns),
        }
    }

    /// Merge `other` into `self` with saturating arithmetic.
    pub fn merge(&mut self, other: Self) {
        *self = self.saturating_add(other);
    }
}

impl core::ops::Add for IoStats {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        self.saturating_add(rhs)
    }
}

/// Capacity facts, for quota decisions and UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreInfo {
    /// Total bytes of the medium (or quota), if known.
    pub total_bytes: Option<u64>,
    /// Free bytes, if known.
    pub free_bytes: Option<u64>,
    /// Writes refused.
    pub read_only: bool,
}

/// A small file store.
pub trait FileStore {
    /// Capacity and access policy.
    fn info(&mut self) -> StoreInfo;

    /// List a directory (`""` is the root).
    fn list(&mut self, dir: &str) -> Result<Vec<DirEntry>, StorageError>;

    /// Size of a file.
    fn size(&mut self, path: &str) -> Result<u64, StorageError>;

    /// Read up to `buf.len()` bytes at `offset`; returns bytes read (0 at EOF).
    /// This is the bounded-memory path for large files such as GGUF models.
    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, StorageError>;

    /// Replace `path` with `data` atomically: after a crash at any point the
    /// file holds either the complete old contents or the complete new
    /// contents (typically write temp + flush + rename + flush).
    fn write_atomic(&mut self, path: &str, data: &[u8]) -> Result<(), StorageError>;

    /// Remove a file. Missing files return `NotFound`.
    fn remove(&mut self, path: &str) -> Result<(), StorageError>;

    /// Create a directory and missing parents (no error if it exists).
    fn create_dir_all(&mut self, dir: &str) -> Result<(), StorageError>;

    /// Optional I/O counters for profiling. Default: no counters.
    fn io_stats(&self) -> Option<IoStats> {
        None
    }

    /// Drop any cached filesystem metadata (FAT sectors, chain validation,
    /// read cursors, cached volume tables) and re-read what can be re-read
    /// from the backing device so subsequent operations observe the current
    /// volume contents. Called by catalogue refresh; default is a no-op for
    /// stores that keep no mutable caches.
    fn refresh(&mut self) -> Result<(), StorageError> {
        Ok(())
    }

    /// Read a whole file (convenience over `read_at`). Allocation is
    /// fallible: an implausibly large size reports `QuotaExceeded` instead of
    /// aborting the process.
    fn read_all(&mut self, path: &str) -> Result<Vec<u8>, StorageError> {
        let size = self.size(path)?;
        let len = usize::try_from(size).map_err(|_| StorageError::QuotaExceeded)?;
        let mut out = Vec::new();
        out.try_reserve_exact(len)
            .map_err(|_| StorageError::QuotaExceeded)?;
        out.resize(len, 0);
        let mut done = 0;
        while done < len {
            let n = self.read_at(path, done as u64, &mut out[done..])?;
            if n == 0 {
                return Err(StorageError::Corrupt("file shorter than its size"));
            }
            done += n;
        }
        Ok(out)
    }
}

/// Validate a store path: non-empty `/`-separated components of
/// `[A-Za-z0-9._-]`, no `.`/`..` components, at most 255 bytes.
pub fn validate_path(path: &str) -> Result<(), StorageError> {
    if path.is_empty() || path.len() > 255 {
        return Err(StorageError::BadPath);
    }
    for comp in path.split('/') {
        if comp.is_empty() || comp == "." || comp == ".." {
            return Err(StorageError::BadPath);
        }
        if !comp
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        {
            return Err(StorageError::BadPath);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_all_rejects_huge_sizes_without_aborting() {
        struct HugeStore;
        impl FileStore for HugeStore {
            fn info(&mut self) -> StoreInfo {
                StoreInfo {
                    total_bytes: None,
                    free_bytes: None,
                    read_only: true,
                }
            }
            fn list(&mut self, _: &str) -> Result<Vec<DirEntry>, StorageError> {
                Ok(Vec::new())
            }
            fn size(&mut self, _: &str) -> Result<u64, StorageError> {
                Ok(u64::MAX)
            }
            fn read_at(&mut self, _: &str, _: u64, _: &mut [u8]) -> Result<usize, StorageError> {
                Ok(0)
            }
            fn write_atomic(&mut self, _: &str, _: &[u8]) -> Result<(), StorageError> {
                Err(StorageError::ReadOnly)
            }
            fn remove(&mut self, _: &str) -> Result<(), StorageError> {
                Err(StorageError::ReadOnly)
            }
            fn create_dir_all(&mut self, _: &str) -> Result<(), StorageError> {
                Err(StorageError::ReadOnly)
            }
        }
        assert_eq!(HugeStore.read_all("x"), Err(StorageError::QuotaExceeded));
    }

    #[test]
    fn io_stats_defaults_and_saturates() {
        assert_eq!(IoStats::default().requests, 0);
        let a = IoStats {
            requests: u64::MAX,
            bytes: 10,
            read_calls: 2,
            max_request_bytes: 512,
            cache_hits: 1,
            cache_misses: 3,
            ns: 4,
        };
        let b = IoStats {
            requests: 5,
            bytes: 20,
            read_calls: 3,
            max_request_bytes: 4096,
            cache_hits: 2,
            cache_misses: 4,
            ns: 6,
        };
        let sum = a.saturating_add(b);
        assert_eq!(sum.requests, u64::MAX);
        assert_eq!(sum.bytes, 30);
        assert_eq!(sum.read_calls, 5);
        assert_eq!(sum.max_request_bytes, 4096);
        assert_eq!(sum.cache_hits, 3);
        assert_eq!(sum.cache_misses, 7);
        assert_eq!(sum.ns, 10);
        assert_eq!(a + b, sum);
        let mut merged = a;
        merged.merge(b);
        assert_eq!(merged, sum);
    }

    #[test]
    fn paths() {
        assert!(validate_path("models/qwen.gguf").is_ok());
        assert!(validate_path("a").is_ok());
        for bad in ["", "/a", "a/", "a//b", "../x", "a/./b", "a b", "ü"] {
            assert_eq!(validate_path(bad), Err(StorageError::BadPath), "{bad}");
        }
    }
}
