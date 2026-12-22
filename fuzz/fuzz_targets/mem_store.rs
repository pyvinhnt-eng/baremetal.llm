//! Read-only in-memory `FileStore` shared by the model-store fuzz targets.
use std::collections::BTreeMap;
use storage_api::{DirEntry, FileStore, StorageError, StoreInfo};

pub struct MemStore {
    pub files: BTreeMap<String, Vec<u8>>,
}

impl FileStore for MemStore {
    fn info(&mut self) -> StoreInfo {
        StoreInfo { total_bytes: None, free_bytes: None, read_only: true }
    }
    fn list(&mut self, _dir: &str) -> Result<Vec<DirEntry>, StorageError> {
        Err(StorageError::Unsupported)
    }
    fn size(&mut self, path: &str) -> Result<u64, StorageError> {
        self.files.get(path).map(|d| d.len() as u64).ok_or(StorageError::NotFound)
    }
    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, StorageError> {
        let d = self.files.get(path).ok_or(StorageError::NotFound)?;
        let Ok(off) = usize::try_from(offset) else { return Ok(0) };
        if off >= d.len() {
            return Ok(0);
        }
        let n = buf.len().min(d.len() - off);
        buf[..n].copy_from_slice(&d[off..off + n]);
        Ok(n)
    }
    fn write_atomic(&mut self, _p: &str, _d: &[u8]) -> Result<(), StorageError> {
        Err(StorageError::ReadOnly)
    }
    fn remove(&mut self, _p: &str) -> Result<(), StorageError> {
        Err(StorageError::ReadOnly)
    }
    fn create_dir_all(&mut self, _d: &str) -> Result<(), StorageError> {
        Err(StorageError::ReadOnly)
    }
}
