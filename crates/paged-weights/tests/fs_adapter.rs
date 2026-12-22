mod common;

use common::*;
use paged_weights::{CacheConfig, FileStoreShards, HeaderLimits, PagedWeights, RowSpan};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use storage_api::{DirEntry, FileStore, StorageError, StoreInfo};

static SEQ: AtomicU64 = AtomicU64::new(0);

struct DirStore {
    root: PathBuf,
}

impl DirStore {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "paged-weights-test-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }
    fn path(&self, p: &str) -> PathBuf {
        self.root.join(p)
    }
}

impl Drop for DirStore {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl FileStore for DirStore {
    fn info(&mut self) -> StoreInfo {
        StoreInfo {
            total_bytes: None,
            free_bytes: None,
            read_only: false,
        }
    }
    fn list(&mut self, dir: &str) -> Result<Vec<DirEntry>, StorageError> {
        let path = if dir.is_empty() {
            self.root.clone()
        } else {
            self.path(dir)
        };
        let mut out = Vec::new();
        for e in fs::read_dir(path).map_err(|_| StorageError::NotFound)? {
            let e = e.map_err(|_| StorageError::Device("read_dir"))?;
            let meta = e.metadata().map_err(|_| StorageError::Device("meta"))?;
            out.push(DirEntry {
                name: e.file_name().to_string_lossy().into_owned(),
                size: if meta.is_dir() { 0 } else { meta.len() },
                is_dir: meta.is_dir(),
            });
        }
        Ok(out)
    }
    fn size(&mut self, path: &str) -> Result<u64, StorageError> {
        fs::metadata(self.path(path))
            .map(|m| m.len())
            .map_err(|_| StorageError::NotFound)
    }
    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, StorageError> {
        let mut f = File::open(self.path(path)).map_err(|_| StorageError::NotFound)?;
        f.seek(SeekFrom::Start(offset))
            .map_err(|_| StorageError::Device("seek"))?;
        f.read(buf).map_err(|_| StorageError::Device("read"))
    }
    fn write_atomic(&mut self, path: &str, data: &[u8]) -> Result<(), StorageError> {
        let p = self.path(path);
        let tmp = p.with_extension("tmp");
        {
            let mut f = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&tmp)
                .map_err(|_| StorageError::Device("open"))?;
            f.write_all(data)
                .map_err(|_| StorageError::Device("write"))?;
        }
        fs::rename(&tmp, &p).map_err(|_| StorageError::Device("rename"))
    }
    fn remove(&mut self, path: &str) -> Result<(), StorageError> {
        fs::remove_file(self.path(path)).map_err(|_| StorageError::NotFound)
    }
    fn create_dir_all(&mut self, dir: &str) -> Result<(), StorageError> {
        fs::create_dir_all(self.path(dir)).map_err(|_| StorageError::Device("mkdir"))
    }
}

fn write_split_fixture(
    store: &mut DirStore,
    tensors_per_shard: usize,
) -> (Vec<String>, Vec<Vec<u8>>) {
    let total = tensors_per_shard * 2;
    let mut paths = Vec::new();
    let mut bodies = Vec::new();
    for shard in 0..2u16 {
        let mut kvs = llama_kvs(8, 64, 32, 1, 2, 1);
        push_split(&mut kvs, shard, 2, total as i32);
        let mut tensors = Vec::new();
        for i in 0..tensors_per_shard {
            let idx = shard as usize * tensors_per_shard + i;
            tensors.push(tensor(
                &format!("t{idx}"),
                &[64, 8],
                2,
                q4_0_rows(64, 8, idx as u8 + 40),
            ));
        }
        let bytes = build_shard(&kvs, &tensors);
        let name = format!("part-{:05}-of-00002.gguf", shard + 1);
        store.write_atomic(&name, &bytes).unwrap();
        paths.push(name);
        bodies.push(bytes);
    }
    (paths, bodies)
}

#[test]
fn file_store_shards_split_fixture_in_temp_dir() {
    let mut dir = DirStore::new();
    let (paths, bodies) = write_split_fixture(&mut dir, 6);
    let root = dir.root.clone();
    let store = FileStoreShards::new(&mut dir, paths);
    let provider = PagedWeights::open(
        Box::new(store),
        CacheConfig {
            budget_bytes: 3 * 288,
            max_frame_bytes: 288,
        },
        &HeaderLimits::default(),
    )
    .unwrap();
    let mut provider = provider;
    assert_eq!(provider.header().shard_count(), 2);
    assert_eq!(provider.header().tensor_count(), 12);
    let mut x = 7u32;
    for _ in 0..100 {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        let idx = (x as usize) % 12;
        let name = format!("t{idx}");
        let id = provider.header().tensor_id(&name).unwrap();
        let d = provider.header().desc(id).clone();
        let start = (x >> 16) % 7;
        let end = start + 1 + (x >> 8) % (8 - start).min(2);
        let lease = provider
            .pin_rows(
                &[RowSpan {
                    tensor: id,
                    start_row: start,
                    end_row: end,
                }],
                &(),
            )
            .unwrap();
        let w = lease.matrix(0);
        let at = d.offset as usize + start as usize * 36;
        let len = (end - start) as usize * 36;
        assert_eq!(w.data(), &bodies[d.shard as usize][at..at + len]);
    }
    let s = provider.stats();
    assert!(s.evictions > 0);
    assert!(s.cache_live_bytes <= 3 * 288);
    assert_eq!(s.pinned_bytes, 0);

    // Shrink a shard on disk after open: a later row read reports Truncated.
    let last = format!("t{}", 11);
    let id = provider.header().tensor_id(&last).unwrap();
    let d = provider.header().desc(id).clone();
    let shard_path = format!("part-{:05}-of-00002.gguf", d.shard + 1);
    let keep = bodies[d.shard as usize].len().saturating_sub(10);
    let f = OpenOptions::new()
        .write(true)
        .open(root.join(&shard_path))
        .unwrap();
    f.set_len(keep as u64).unwrap();
    drop(f);
    // The last row touches the truncated tail.
    let err = provider
        .pin_rows(
            &[RowSpan {
                tensor: id,
                start_row: 7,
                end_row: 8,
            }],
            &(),
        )
        .unwrap_err();
    assert!(matches!(err, paged_weights::PagedError::Truncated { .. }));
    assert_eq!(provider.stats().pinned_bytes, 0);
}
