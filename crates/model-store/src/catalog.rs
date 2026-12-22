//! Catalogue of model sources: embedded blobs plus `models/*.gguf` on a store.

use crate::identity::{split_fingerprint, ModelIdentity};
use crate::inspect::{inspect_bytes, inspect_file, InspectLimits, ModelInfo};
use crate::integrity::{verify_bytes, verify_file, Integrity};
use crate::load::{
    load_bytes, load_split_verified_file, load_verified_file, LoadedModel, LoadedShards,
    MemoryBudget,
};
use crate::split::{inspect_split_file, validate_split_headers};
use crate::{ModelError, MODELS_DIR};
use alloc::string::String;
use alloc::vec::Vec;
use model_format::parse_shard_file_name;
use platform_api::ModelStore;
use storage_api::{validate_path, FileStore, StorageError};

fn split_entry(entry: &CatalogEntry) -> bool {
    if entry.shards.len() > 1 || entry.shard_count > 1 {
        return true;
    }
    matches!(&entry.source, ModelSource::File { path } if parse_shard_file_name(path).is_some())
}

/// Where a model's bytes live.
#[derive(Clone, Debug)]
pub enum ModelSource {
    /// Compiled into the kernel image.
    Embedded { bytes: &'static [u8] },
    /// A file in the platform's `FileStore`.
    File { path: String },
}

/// One catalogue row. Reading metadata is lazy: see [`ModelCatalog::inspect`].
#[derive(Clone, Debug)]
pub struct CatalogEntry {
    pub id: usize,
    /// Display name (embedded name, file name, or split base name).
    pub name: String,
    pub source: ModelSource,
    /// Total logical model size (sum of all shards for a split model).
    pub size: u64,
    /// Number of shards (1 for embedded and single-file models).
    pub shard_count: u16,
    /// Ordered store paths of every shard (empty for embedded, one entry for
    /// single-file models).
    pub shards: Vec<String>,
    /// Why a split group was rejected, if any.
    pub split_error: Option<&'static str>,
}

/// Embedded models first, then discovered files in name order.
#[derive(Debug, Default)]
pub struct ModelCatalog {
    entries: Vec<CatalogEntry>,
}

type ShardItem = (u16, u16, storage_api::DirEntry);
type ShardGroup = (String, Vec<ShardItem>);

fn clone_string(value: &str) -> Result<String, ModelError> {
    let mut out = String::new();
    out.try_reserve_exact(value.len())
        .map_err(|_| crate::alloc_failed::<u8>(value.len()))?;
    out.push_str(value);
    Ok(out)
}

/// Weakest integrity across shards: `Mismatch > Unverified > Verified`.
fn aggregate_split_integrity(integrities: &[Integrity]) -> Option<&Integrity> {
    integrities
        .iter()
        .find(|i| matches!(i, Integrity::Mismatch { .. }))
        .or_else(|| {
            integrities
                .iter()
                .find(|i| matches!(i, Integrity::Unverified { .. }))
        })
        .or_else(|| {
            integrities
                .iter()
                .find(|i| matches!(i, Integrity::Verified { .. }))
        })
}

fn make_path(dir: &str, name: &str) -> Result<String, ModelError> {
    let len = dir
        .len()
        .saturating_add(usize::from(!dir.is_empty()))
        .saturating_add(name.len());
    let mut path = String::new();
    path.try_reserve_exact(len)
        .map_err(|_| crate::alloc_failed::<u8>(len))?;
    path.push_str(dir);
    if !dir.is_empty() {
        path.push('/');
    }
    path.push_str(name);
    Ok(path)
}

fn is_gguf(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && ext.eq_ignore_ascii_case("gguf"))
}

impl ModelCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add every model of a platform `ModelStore` (kernel: `&'static`).
    pub fn add_embedded(&mut self, store: &'static dyn ModelStore) {
        for i in 0..store.count() {
            if let Some((name, bytes)) = store.entry(i) {
                let id = self.entries.len();
                self.entries.push(CatalogEntry {
                    id,
                    name: String::from(name),
                    size: bytes.len() as u64,
                    source: ModelSource::Embedded { bytes },
                    shard_count: 1,
                    shards: Vec::new(),
                    split_error: None,
                });
            }
        }
    }

    /// Discover `models/*.gguf`. A missing `models/` directory yields nothing.
    /// Returns the number of catalogue entries added (a split group of N shard
    /// files contributes one entry). Reads directory entries only.
    pub fn discover(&mut self, store: &mut dyn FileStore) -> Result<usize, ModelError> {
        self.discover_in(store, MODELS_DIR)
    }

    /// Refresh the file entries from a particular directory (`""` for the root).
    /// Returns the number of catalogue entries added (split shards are grouped
    /// into one entry). Reads directory entries only.
    pub fn discover_in(
        &mut self,
        store: &mut dyn FileStore,
        dir: &str,
    ) -> Result<usize, ModelError> {
        if !dir.is_empty() {
            validate_path(dir)?;
        }
        // A catalogue refresh is a volume-change boundary: drop filesystem
        // caches so a same-size replacement is read from the current volume
        // rather than from cached FAT sectors, cursors or chain validations.
        store.refresh()?;
        let list = match store.list(dir) {
            Ok(l) => l,
            Err(StorageError::NotFound) if !dir.is_empty() => Vec::new(),
            Err(e) => return Err(e.into()),
        };
        let mut files = Vec::new();
        for e in list {
            if !e.is_dir && is_gguf(&e.name) && !e.name.contains('/') {
                files
                    .try_reserve(1)
                    .map_err(|_| crate::alloc_failed::<storage_api::DirEntry>(files.len() + 1))?;
                files.push(e);
            }
        }
        files.sort_by(|a, b| a.name.cmp(&b.name));
        self.entries
            .retain(|e| matches!(e.source, ModelSource::Embedded { .. }));
        let embedded = self.entries.len();
        let mut file_entries: Vec<CatalogEntry> = Vec::new();
        let mut shard_groups: Vec<ShardGroup> = Vec::new();
        for f in files {
            if let Some(parsed) = parse_shard_file_name(&f.name) {
                let base = parsed.base;
                let index = match shard_groups.iter().position(|(b, _)| b.as_str() == base) {
                    Some(index) => index,
                    None => {
                        let name = clone_string(base)?;
                        shard_groups.try_reserve(1).map_err(|_| {
                            crate::alloc_failed::<ShardGroup>(shard_groups.len() + 1)
                        })?;
                        shard_groups.push((name, Vec::new()));
                        shard_groups.len() - 1
                    }
                };
                let items = &mut shard_groups[index].1;
                items
                    .try_reserve(1)
                    .map_err(|_| crate::alloc_failed::<ShardItem>(items.len() + 1))?;
                items.push((parsed.index, parsed.count, f));
                continue;
            }
            let path = make_path(dir, &f.name)?;
            if validate_path(&path).is_err() {
                continue;
            }
            let shard_path = clone_string(&path)?;
            let mut shards = Vec::new();
            shards
                .try_reserve_exact(1)
                .map_err(|_| crate::alloc_failed::<String>(1))?;
            shards.push(shard_path);
            file_entries
                .try_reserve(1)
                .map_err(|_| crate::alloc_failed::<CatalogEntry>(file_entries.len() + 1))?;
            file_entries.push(CatalogEntry {
                id: 0,
                name: f.name,
                size: f.size,
                source: ModelSource::File { path },
                shard_count: 1,
                shards,
                split_error: None,
            });
        }
        for (base, mut items) in shard_groups {
            items.sort_by_key(|(index, _, _)| *index);
            let mut split_error: Option<&'static str> = None;
            let first_count = items[0].1;
            if items.iter().any(|(_, count, _)| *count != first_count) {
                split_error = Some("inconsistent_shard_count");
            }
            let declared = items.iter().map(|(_, count, _)| *count).max().unwrap_or(1);
            let mut previous = 0u16;
            for (index, _, _) in &items {
                if *index == previous && split_error.is_none() {
                    split_error = Some("duplicate_shard");
                }
                previous = *index;
            }
            if split_error.is_none()
                && (items.len() != declared as usize
                    || items
                        .iter()
                        .enumerate()
                        .any(|(i, (index, _, _))| *index as usize != i + 1))
            {
                split_error = Some("missing_shard");
            }
            let mut shards = Vec::new();
            shards
                .try_reserve_exact(items.len())
                .map_err(|_| crate::alloc_failed::<String>(items.len()))?;
            let mut total_size = 0u64;
            for (_, _, f) in &items {
                let path = make_path(dir, &f.name)?;
                if validate_path(&path).is_err() && split_error.is_none() {
                    // Unrepresentable shard paths still produce a flagged
                    // catalogue entry so callers refuse the group explicitly.
                    split_error = Some("bad_shard_path");
                }
                match total_size.checked_add(f.size) {
                    Some(size) => total_size = size,
                    None => split_error = Some("size_overflow"),
                }
                shards.push(path);
            }
            let Some(first_raw) = shards.first() else {
                continue;
            };
            let first_path = clone_string(first_raw)?;
            if split_error.is_none() && shards.len() != declared as usize {
                split_error = Some("missing_shard");
            }
            if split_error.is_none() && shards.len() == declared as usize {
                match validate_split_headers(store, &shards, &InspectLimits::default()) {
                    Ok(_) => {}
                    Err(ModelError::Split(reason)) => split_error = Some(reason),
                    Err(_) => split_error = Some("invalid_shard_header"),
                }
            }
            file_entries
                .try_reserve(1)
                .map_err(|_| crate::alloc_failed::<CatalogEntry>(file_entries.len() + 1))?;
            file_entries.push(CatalogEntry {
                id: 0,
                name: base,
                size: total_size,
                source: ModelSource::File { path: first_path },
                shard_count: declared,
                shards,
                split_error,
            });
        }
        file_entries.sort_by(|a, b| match (&a.source, &b.source) {
            (ModelSource::File { path: a }, ModelSource::File { path: b }) => a.cmp(b),
            _ => core::cmp::Ordering::Equal,
        });
        let added = file_entries.len();
        self.entries
            .try_reserve(added)
            .map_err(|_| crate::alloc_failed::<CatalogEntry>(added))?;
        for mut entry in file_entries {
            entry.id = self.entries.len();
            self.entries.push(entry);
        }
        Ok(self.entries.len() - embedded)
    }

    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }

    pub fn get(&self, id: usize) -> Result<&CatalogEntry, ModelError> {
        self.entries.get(id).ok_or(ModelError::NoSuchModel(id))
    }

    /// Find by exact path (`models/x.gguf`) or file name (`x.gguf`).
    pub fn find(&self, path_or_name: &str) -> Option<&CatalogEntry> {
        self.entries.iter().find(|e| match &e.source {
            ModelSource::File { path } => path == path_or_name || e.name == path_or_name,
            ModelSource::Embedded { .. } => e.name == path_or_name,
        })
    }

    /// Header-only metadata for `id`.
    pub fn inspect(
        &self,
        id: usize,
        store: Option<&mut dyn FileStore>,
        limits: &InspectLimits,
    ) -> Result<ModelInfo, ModelError> {
        let entry = self.get(id)?;
        if let Some(reason) = entry.split_error {
            return Err(ModelError::Split(reason));
        }
        match &entry.source {
            ModelSource::Embedded { bytes } => inspect_bytes(bytes, limits),
            ModelSource::File { path } => {
                if split_entry(entry) {
                    inspect_split_file(store.ok_or(ModelError::NoFileStore)?, &entry.shards, limits)
                } else {
                    inspect_file(store.ok_or(ModelError::NoFileStore)?, path, limits)
                }
            }
        }
    }

    /// Streaming SHA-256 check (sidecar for files; none for embedded).
    ///
    /// For a split group every shard is verified and the aggregate reports
    /// the weakest result with precedence `Mismatch > Unverified > Verified`:
    /// a model is only `Verified` when every shard has a matching sidecar.
    /// Use [`ModelCatalog::verify_split_sha256`] for per-shard results and
    /// [`ModelCatalog::verify_identity_sha256`] for the identity (the split
    /// aggregate fingerprint) alongside integrity.
    pub fn verify_sha256(
        &self,
        id: usize,
        store: Option<&mut dyn FileStore>,
    ) -> Result<Integrity, ModelError> {
        let entry = self.get(id)?;
        if let Some(reason) = entry.split_error {
            return Err(ModelError::Split(reason));
        }
        match &entry.source {
            ModelSource::Embedded { bytes } => verify_bytes(bytes, None),
            ModelSource::File { path } => {
                let store = store.ok_or(ModelError::NoFileStore)?;
                if split_entry(entry) {
                    let (_, integrity) = self.verify_identity_sha256(id, Some(store))?;
                    Ok(integrity)
                } else {
                    verify_file(store, path)
                }
            }
        }
    }

    /// Identity of `id`: the plain SHA-256 hex for single-file/embedded models,
    /// or the aggregate `bmllm-fp-v1:<hex>` fingerprint for split models.
    /// Files are digested to compute it; integrity status is not part of it.
    pub fn identity(
        &self,
        id: usize,
        store: Option<&mut dyn FileStore>,
    ) -> Result<ModelIdentity, ModelError> {
        self.verify_identity_sha256(id, store)
            .map(|(identity, _)| identity)
    }

    /// Identity plus aggregate integrity for `id`. Split models get the
    /// aggregate fingerprint identity and weakest-shard integrity
    /// (`Mismatch > Unverified > Verified`), reported as separate values.
    pub fn verify_identity_sha256(
        &self,
        id: usize,
        store: Option<&mut dyn FileStore>,
    ) -> Result<(ModelIdentity, Integrity), ModelError> {
        let entry = self.get(id)?;
        if let Some(reason) = entry.split_error {
            return Err(ModelError::Split(reason));
        }
        match &entry.source {
            ModelSource::Embedded { bytes } => {
                let integrity = verify_bytes(bytes, None)?;
                let identity = ModelIdentity::Single {
                    sha256: clone_string(integrity.sha256())?,
                };
                Ok((identity, integrity))
            }
            ModelSource::File { path } => {
                let store = store.ok_or(ModelError::NoFileStore)?;
                if split_entry(entry) {
                    let (identity, integrities) = self.verify_split_identity(id, store)?;
                    let integrity = aggregate_split_integrity(&integrities)
                        .cloned()
                        .ok_or(ModelError::Split("no_shards"))?;
                    Ok((identity, integrity))
                } else {
                    let integrity = verify_file(store, path)?;
                    let identity = ModelIdentity::Single {
                        sha256: clone_string(integrity.sha256())?,
                    };
                    Ok((identity, integrity))
                }
            }
        }
    }

    /// Per-shard integrity for a split model (one entry per shard, in order).
    /// See [`ModelCatalog::verify_split_identity`] for the identity as well.
    pub fn verify_split_sha256(
        &self,
        id: usize,
        store: &mut dyn FileStore,
    ) -> Result<Vec<Integrity>, ModelError> {
        self.verify_split_identity(id, store)
            .map(|(_, integrities)| integrities)
    }

    /// Aggregate split identity plus per-shard integrity, in shard order.
    pub fn verify_split_identity(
        &self,
        id: usize,
        store: &mut dyn FileStore,
    ) -> Result<(ModelIdentity, Vec<Integrity>), ModelError> {
        let entry = self.get(id)?;
        if let Some(reason) = entry.split_error {
            return Err(ModelError::Split(reason));
        }
        if !split_entry(entry) {
            return Err(ModelError::Split("not_a_split_model"));
        }
        let mut out = Vec::new();
        out.try_reserve_exact(entry.shards.len())
            .map_err(|_| crate::alloc_failed::<crate::Integrity>(entry.shards.len()))?;
        for shard_path in &entry.shards {
            out.push(verify_file(store, shard_path)?);
        }
        let mut triples: Vec<(u32, u64, &str)> = Vec::new();
        triples
            .try_reserve_exact(entry.shards.len())
            .map_err(|_| crate::alloc_failed::<(u32, u64, &str)>(entry.shards.len()))?;
        for (i, (shard_path, integrity)) in entry.shards.iter().zip(&out).enumerate() {
            let index = u32::try_from(i + 1).map_err(|_| ModelError::Split("too_many_shards"))?;
            let size = store.size(shard_path)?;
            triples.push((index, size, integrity.sha256()));
        }
        let fingerprint = split_fingerprint(&triples)?;
        let identity = ModelIdentity::Split {
            fingerprint,
            shards: entry.shards.len(),
        };
        Ok((identity, out))
    }

    /// Verify (files only) and load under `budget`. A sidecar mismatch refuses
    /// the load; a missing sidecar loads and reports `Unverified`.
    pub fn load(
        &self,
        id: usize,
        store: Option<&mut dyn FileStore>,
        budget: MemoryBudget,
    ) -> Result<(LoadedModel, Option<Integrity>), ModelError> {
        let entry = self.get(id)?;
        if let Some(reason) = entry.split_error {
            return Err(ModelError::Split(reason));
        }
        match &entry.source {
            ModelSource::Embedded { bytes } => Ok((load_bytes(bytes, budget)?, None)),
            ModelSource::File { path } => {
                if split_entry(entry) {
                    return Err(ModelError::Split("use_load_shards"));
                }
                let (model, integrity) =
                    load_verified_file(store.ok_or(ModelError::NoFileStore)?, path, budget)?;
                Ok((model, Some(integrity)))
            }
        }
    }

    /// Load a split catalogue entry into per-shard aligned buffers. A
    /// single-file entry also works (1-shard case) but `load` remains the
    /// unchanged path for single-file models.
    pub fn load_shards(
        &self,
        id: usize,
        store: &mut dyn FileStore,
        budget: MemoryBudget,
    ) -> Result<(LoadedShards, Option<Vec<Integrity>>), ModelError> {
        let entry = self.get(id)?;
        if let Some(reason) = entry.split_error {
            return Err(ModelError::Split(reason));
        }
        match &entry.source {
            ModelSource::Embedded { bytes } => {
                let model = load_bytes(bytes, budget)?;
                Ok((LoadedShards::from_single(model), None))
            }
            ModelSource::File { .. } => {
                let (shards, integrities) = load_split_verified_file(store, &entry.shards, budget)?;
                Ok((shards, Some(integrities)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use storage_api::{DirEntry, StorageError, StoreInfo};

    struct MemStore {
        files: Vec<(String, Vec<u8>)>,
    }

    impl MemStore {
        fn new() -> Self {
            Self { files: Vec::new() }
        }
        fn put(&mut self, path: &str, data: &[u8]) {
            self.files.push((String::from(path), data.to_vec()));
        }
    }

    impl FileStore for MemStore {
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
        fn size(&mut self, path: &str) -> Result<u64, StorageError> {
            self.files
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, d)| d.len() as u64)
                .ok_or(StorageError::NotFound)
        }
        fn read_at(
            &mut self,
            path: &str,
            offset: u64,
            buf: &mut [u8],
        ) -> Result<usize, StorageError> {
            let (_, data) = self
                .files
                .iter()
                .find(|(p, _)| p == path)
                .ok_or(StorageError::NotFound)?;
            let off = mut_to_usize(offset, data.len())?;
            if off >= data.len() {
                return Ok(0);
            }
            let n = buf.len().min(data.len() - off);
            buf[..n].copy_from_slice(&data[off..off + n]);
            Ok(n)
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

    fn mut_to_usize(offset: u64, len: usize) -> Result<usize, StorageError> {
        usize::try_from(offset)
            .map_err(|_| StorageError::BadPath)
            .map(|o| o.min(len))
    }

    fn file_entry(id: usize, shards: Vec<String>) -> CatalogEntry {
        CatalogEntry {
            id,
            name: String::from("m"),
            size: 0,
            source: ModelSource::File {
                path: shards[0].clone(),
            },
            shard_count: shards.len() as u16,
            shards,
            split_error: None,
        }
    }

    #[test]
    fn single_file_identity_is_plain_sha256() {
        let mut store = MemStore::new();
        store.put("models/x.gguf", b"abc");
        let catalog = ModelCatalog {
            entries: vec![file_entry(0, vec![String::from("models/x.gguf")])],
        };
        let identity = catalog.identity(0, Some(&mut store)).unwrap();
        assert_eq!(
            identity.as_str(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            identity,
            ModelIdentity::Single {
                sha256: String::from(
                    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                )
            }
        );
    }

    #[test]
    fn split_catalog_identity_is_aggregate_fingerprint() {
        let shards = vec![
            String::from("models/m-00001-of-00002.gguf"),
            String::from("models/m-00002-of-00002.gguf"),
        ];
        let mut store = MemStore::new();
        store.put(&shards[0], b"one");
        store.put(&shards[1], b"two-two");
        let catalog = ModelCatalog {
            entries: vec![file_entry(0, shards.clone())],
        };
        let (identity, integrities) = catalog.verify_split_identity(0, &mut store).unwrap();
        let d0 = verify_bytes(b"one", None).unwrap();
        let d1 = verify_bytes(b"two-two", None).unwrap();
        let expected = split_fingerprint(&[(1, 3, d0.sha256()), (2, 7, d1.sha256())]).unwrap();
        assert_eq!(
            identity,
            ModelIdentity::Split {
                fingerprint: expected.clone(),
                shards: 2
            }
        );
        assert_eq!(identity.as_str(), expected);
        assert_eq!(integrities.len(), 2);
        assert!(integrities
            .iter()
            .all(|i| matches!(i, Integrity::Unverified { .. })));

        let (verified_identity, aggregate) =
            catalog.verify_identity_sha256(0, Some(&mut store)).unwrap();
        assert_eq!(verified_identity, identity);
        assert!(matches!(aggregate, Integrity::Unverified { .. }));
        assert!(matches!(
            catalog.verify_sha256(0, Some(&mut store)).unwrap(),
            Integrity::Unverified { .. }
        ));
        assert_eq!(catalog.verify_split_sha256(0, &mut store).unwrap().len(), 2);
    }
}
