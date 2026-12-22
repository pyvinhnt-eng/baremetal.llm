//! Contract-level test doubles. Faults model a device that stops responding
//! until reboot. Atomic replacement always exposes one complete generation.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use storage_api::{validate_path, DirEntry, FileStore, StorageError, StoreInfo};

/// Whether the interrupted operation reached durable storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrashOutcome {
    Old,
    New,
}

#[derive(Clone, Debug, Default)]
pub struct MemStore {
    files: BTreeMap<String, Vec<u8>>,
    dirs: BTreeSet<String>,
    capacity: Option<u64>,
    read_only: bool,
    fault: Option<(usize, CrashOutcome)>,
    operations: usize,
    offline: bool,
}

impl MemStore {
    pub fn set_capacity(&mut self, capacity: Option<u64>) {
        self.capacity = capacity;
    }

    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    /// Cut power at the nth mutating FileStore call, starting from 1.
    pub fn crash_at(&mut self, nth: usize, outcome: CrashOutcome) {
        self.operations = 0;
        self.fault = Some((nth, outcome));
    }

    pub fn mutations(&self) -> usize {
        self.operations
    }

    pub fn reboot(&mut self) {
        self.fault = None;
        self.operations = 0;
        self.offline = false;
    }

    fn available(&self) -> Result<(), StorageError> {
        if self.offline {
            Err(StorageError::Device("simulated crash"))
        } else {
            Ok(())
        }
    }

    fn mutate(&mut self, apply: impl FnOnce(&mut Self)) -> Result<(), StorageError> {
        self.available()?;
        if self.read_only {
            return Err(StorageError::ReadOnly);
        }
        self.operations += 1;
        if let Some((nth, outcome)) = self.fault {
            if self.operations == nth {
                if outcome == CrashOutcome::New {
                    apply(self);
                }
                self.offline = true;
                return self.available();
            }
        }
        apply(self);
        Ok(())
    }
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

impl FileStore for MemStore {
    fn info(&mut self) -> StoreInfo {
        StoreInfo {
            total_bytes: self.capacity,
            free_bytes: self
                .capacity
                .map(|cap| cap.saturating_sub(self.files.values().map(|b| b.len() as u64).sum())),
            read_only: self.read_only,
        }
    }

    fn list(&mut self, dir: &str) -> Result<Vec<DirEntry>, StorageError> {
        self.available()?;
        if !dir.is_empty() {
            validate_path(dir)?;
            if !self.dirs.contains(dir) {
                return Err(StorageError::NotFound);
            }
        }
        let mut entries = Vec::new();
        for (path, data) in &self.files {
            if parent(path) == dir {
                let name = path.rsplit('/').next().unwrap_or(path).to_string();
                entries.push(DirEntry {
                    name,
                    size: data.len() as u64,
                    is_dir: false,
                });
            }
        }
        for path in &self.dirs {
            if parent(path) == dir {
                let name = path.rsplit('/').next().unwrap_or(path).to_string();
                entries.push(DirEntry {
                    name,
                    size: 0,
                    is_dir: true,
                });
            }
        }
        Ok(entries)
    }

    fn size(&mut self, path: &str) -> Result<u64, StorageError> {
        self.available()?;
        validate_path(path)?;
        Ok(self.files.get(path).ok_or(StorageError::NotFound)?.len() as u64)
    }

    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, StorageError> {
        self.available()?;
        validate_path(path)?;
        let data = self.files.get(path).ok_or(StorageError::NotFound)?;
        let start = offset.min(data.len() as u64) as usize;
        let n = buf.len().min(data.len() - start);
        buf[..n].copy_from_slice(&data[start..start + n]);
        Ok(n)
    }

    fn write_atomic(&mut self, path: &str, data: &[u8]) -> Result<(), StorageError> {
        self.available()?;
        validate_path(path)?;
        let dir = parent(path);
        if !dir.is_empty() && !self.dirs.contains(dir) {
            return Err(StorageError::NotFound);
        }
        if self.dirs.contains(path) {
            return Err(StorageError::BadPath);
        }
        if self
            .info()
            .free_bytes
            .is_some_and(|free| (data.len() as u64) > free)
        {
            return Err(StorageError::QuotaExceeded);
        }
        self.mutate(|store| {
            store.files.insert(path.to_string(), data.to_vec());
        })
    }

    fn remove(&mut self, path: &str) -> Result<(), StorageError> {
        self.available()?;
        validate_path(path)?;
        if !self.files.contains_key(path) {
            return Err(StorageError::NotFound);
        }
        self.mutate(|store| {
            store.files.remove(path);
        })
    }

    fn create_dir_all(&mut self, dir: &str) -> Result<(), StorageError> {
        self.available()?;
        validate_path(dir)?;
        let mut paths = Vec::new();
        for path in dir
            .match_indices('/')
            .map(|(pos, _)| &dir[..pos])
            .chain(core::iter::once(dir))
        {
            if self.files.contains_key(path) {
                return Err(StorageError::BadPath);
            }
            paths.push(path.to_string());
        }
        self.mutate(|store| {
            store.dirs.extend(paths);
        })
    }
}

/// Corruption visible through reads of one file. The backing store still
/// receives all writes and removes, so quarantine can be verified there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Damage {
    FlipBit { offset: u64, bit: u8 },
    Truncate { bytes: u64 },
}

#[derive(Debug)]
pub struct CorruptingStore<'a, F> {
    pub inner: &'a mut F,
    pub path: &'a str,
    pub damage: Damage,
}

impl<F: FileStore> FileStore for CorruptingStore<'_, F> {
    fn info(&mut self) -> StoreInfo {
        self.inner.info()
    }

    fn list(&mut self, dir: &str) -> Result<Vec<DirEntry>, StorageError> {
        let mut entries = self.inner.list(dir)?;
        if let Damage::Truncate { bytes } = self.damage {
            if parent(self.path) == dir {
                let name = self.path.rsplit('/').next().unwrap_or(self.path);
                for entry in &mut entries {
                    if !entry.is_dir && entry.name == name {
                        entry.size = entry.size.min(bytes);
                    }
                }
            }
        }
        Ok(entries)
    }

    fn size(&mut self, path: &str) -> Result<u64, StorageError> {
        let size = self.inner.size(path)?;
        match self.damage {
            Damage::Truncate { bytes } if path == self.path => Ok(size.min(bytes)),
            _ => Ok(size),
        }
    }

    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, StorageError> {
        let len = match self.damage {
            Damage::Truncate { bytes } if path == self.path => {
                bytes.saturating_sub(offset).min(buf.len() as u64) as usize
            }
            _ => buf.len(),
        };
        let n = self.inner.read_at(path, offset, &mut buf[..len])?;
        if let Damage::FlipBit { offset: at, bit } = self.damage {
            if path == self.path && bit < 8 && at >= offset && at - offset < n as u64 {
                buf[(at - offset) as usize] ^= 1 << bit;
            }
        }
        Ok(n)
    }

    fn write_atomic(&mut self, path: &str, data: &[u8]) -> Result<(), StorageError> {
        self.inner.write_atomic(path, data)
    }

    fn remove(&mut self, path: &str) -> Result<(), StorageError> {
        self.inner.remove(path)
    }

    fn create_dir_all(&mut self, dir: &str) -> Result<(), StorageError> {
        self.inner.create_dir_all(dir)
    }
}
