//! `std::fs` directory adapter implementing `FileStore` (host tools/tests).

use alloc::vec::Vec;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use storage_api::{validate_path, DirEntry, FileStore, StorageError, StoreInfo};

/// A directory on the host exposed as a store root.
#[derive(Debug)]
pub struct DirStore {
    root: PathBuf,
    /// Total bytes returned by `read_at` (for bytes-read-per-token metrics).
    pub bytes_read: u64,
}

impl DirStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            bytes_read: 0,
        }
    }
    fn io(e: std::io::Error) -> StorageError {
        match e.kind() {
            std::io::ErrorKind::NotFound => StorageError::NotFound,
            _ => StorageError::Device("host io"),
        }
    }
}

impl FileStore for DirStore {
    fn info(&mut self) -> StoreInfo {
        StoreInfo {
            total_bytes: None,
            free_bytes: None,
            read_only: true,
        }
    }

    fn list(&mut self, dir: &str) -> Result<Vec<DirEntry>, StorageError> {
        let mut p = self.root.clone();
        if !dir.is_empty() {
            validate_path(dir)?;
            p.push(dir);
        }
        let mut out = Vec::new();
        for e in fs::read_dir(&p).map_err(Self::io)? {
            let e = e.map_err(Self::io)?;
            let Ok(name) = e.file_name().into_string() else {
                continue;
            };
            // Skip names the contract forbids instead of failing the listing.
            if validate_path(&name).is_err() {
                continue;
            }
            let md = match fs::metadata(e.path()) {
                Ok(md) if md.is_file() || md.is_dir() => md,
                Ok(_) => continue,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(Self::io(e)),
            };
            out.push(DirEntry {
                name,
                size: if md.is_dir() { 0 } else { md.len() },
                is_dir: md.is_dir(),
            });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    fn size(&mut self, path: &str) -> Result<u64, StorageError> {
        validate_path(path)?;
        let metadata = fs::metadata(self.root.join(path)).map_err(Self::io)?;
        if !metadata.is_file() {
            return Err(StorageError::Unsupported);
        }
        Ok(metadata.len())
    }

    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, StorageError> {
        validate_path(path)?;
        let mut f = fs::File::open(self.root.join(path)).map_err(Self::io)?;
        f.seek(SeekFrom::Start(offset)).map_err(Self::io)?;
        let mut done = 0;
        while done < buf.len() {
            let n = f.read(&mut buf[done..]).map_err(Self::io)?;
            if n == 0 {
                break;
            }
            done += n;
        }
        self.bytes_read += done as u64;
        Ok(done)
    }

    fn write_atomic(&mut self, _path: &str, _data: &[u8]) -> Result<(), StorageError> {
        Err(StorageError::ReadOnly)
    }

    fn remove(&mut self, _path: &str) -> Result<(), StorageError> {
        Err(StorageError::ReadOnly)
    }

    fn create_dir_all(&mut self, _dir: &str) -> Result<(), StorageError> {
        Err(StorageError::ReadOnly)
    }
}
