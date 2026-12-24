//! Files kept in memory until the device restarts, for a board whose storage
//! must not be written.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use storage_api::{validate_path, DirEntry, FileStore, StorageError, StoreInfo};

/// Holds at most `capacity` bytes of file data, allocated as files are written.
#[derive(Debug)]
pub struct RamStore {
    files: BTreeMap<String, Vec<u8>>,
    dirs: BTreeSet<String>,
    capacity: usize,
    used: usize,
}

impl RamStore {
    pub const fn new(capacity: usize) -> Self {
        Self {
            files: BTreeMap::new(),
            dirs: BTreeSet::new(),
            capacity,
            used: 0,
        }
    }
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn entry(path: &str, size: usize, is_dir: bool) -> DirEntry {
    DirEntry {
        name: path.rsplit('/').next().unwrap_or(path).to_string(),
        size: size as u64,
        is_dir,
    }
}

impl FileStore for RamStore {
    fn info(&mut self) -> StoreInfo {
        StoreInfo {
            total_bytes: Some(self.capacity as u64),
            free_bytes: Some((self.capacity - self.used) as u64),
            read_only: false,
        }
    }

    fn list(&mut self, dir: &str) -> Result<Vec<DirEntry>, StorageError> {
        if !dir.is_empty() {
            validate_path(dir)?;
            if !self.dirs.contains(dir) {
                return Err(StorageError::NotFound);
            }
        }
        let files = self
            .files
            .iter()
            .map(|(path, data)| (path, data.len(), false));
        let dirs = self.dirs.iter().map(|path| (path, 0, true));
        Ok(files
            .chain(dirs)
            .filter(|(path, ..)| parent(path) == dir)
            .map(|(path, size, is_dir)| entry(path, size, is_dir))
            .collect())
    }

    fn size(&mut self, path: &str) -> Result<u64, StorageError> {
        validate_path(path)?;
        Ok(self.files.get(path).ok_or(StorageError::NotFound)?.len() as u64)
    }

    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, StorageError> {
        validate_path(path)?;
        let data = self.files.get(path).ok_or(StorageError::NotFound)?;
        let start = offset.min(data.len() as u64) as usize;
        let n = buf.len().min(data.len() - start);
        buf[..n].copy_from_slice(&data[start..start + n]);
        Ok(n)
    }

    fn write_atomic(&mut self, path: &str, data: &[u8]) -> Result<(), StorageError> {
        validate_path(path)?;
        let dir = parent(path);
        if !dir.is_empty() && !self.dirs.contains(dir) {
            return Err(StorageError::NotFound);
        }
        if self.dirs.contains(path) {
            return Err(StorageError::BadPath);
        }
        // The old contents stay until the new ones are complete.
        if data.len() > self.capacity - self.used {
            return Err(StorageError::QuotaExceeded);
        }
        let mut copy = Vec::new();
        copy.try_reserve_exact(data.len())
            .map_err(|_| StorageError::QuotaExceeded)?;
        copy.extend_from_slice(data);
        let old = self.files.insert(path.to_string(), copy);
        self.used = self.used + data.len() - old.map_or(0, |old| old.len());
        Ok(())
    }

    fn remove(&mut self, path: &str) -> Result<(), StorageError> {
        validate_path(path)?;
        let old = self.files.remove(path).ok_or(StorageError::NotFound)?;
        self.used -= old.len();
        Ok(())
    }

    fn create_dir_all(&mut self, dir: &str) -> Result<(), StorageError> {
        validate_path(dir)?;
        let ends = dir.match_indices('/').map(|(pos, _)| pos);
        let paths: Vec<&str> = ends.chain([dir.len()]).map(|end| &dir[..end]).collect();
        if paths.iter().any(|path| self.files.contains_key(*path)) {
            return Err(StorageError::BadPath);
        }
        self.dirs.extend(paths.into_iter().map(String::from));
        Ok(())
    }
}
