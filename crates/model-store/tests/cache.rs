mod support;

use model_store::reader::{FileRead, ReadAt, SliceRead};
use model_store::{BlockCache, ModelError};
use support::MemFileStore;

#[test]
fn reads_across_blocks_are_byte_exact_and_bounded() {
    let data: Vec<u8> = (0..100u32).map(|i| (i * 7) as u8).collect();
    let mut src = SliceRead(&data);
    let mut cache = BlockCache::new(8, 24);
    let mut out = [0u8; 30];
    // Unaligned span crossing four blocks.
    cache
        .read_into(&mut src, data.len() as u64, 5, &mut out)
        .unwrap();
    assert_eq!(&out[..], &data[5..35]);
    let stats = cache.stats();
    assert_eq!(stats.misses, 5);
    assert_eq!(stats.bytes_read, 5 * 8);
    assert_eq!(stats.bytes_copied, 30);
    assert_eq!(stats.evictions, 2);
    assert_eq!(stats.live_bytes, 24);
    // A 5-block cyclic scan through a 3-block LRU cache misses every block.
    cache
        .read_into(&mut src, data.len() as u64, 5, &mut out)
        .unwrap();
    assert_eq!(&out[..], &data[5..35]);
    let stats = cache.stats();
    assert_eq!(stats.hits, 0);
    assert_eq!(stats.misses, 10);

    // The final short block works, and reads past EOF are refused.
    let mut tail = [0u8; 5];
    cache
        .read_into(&mut src, data.len() as u64, 95, &mut tail)
        .unwrap();
    assert_eq!(&tail, &data[95..100]);
    assert_eq!(
        cache.read_into(&mut src, data.len() as u64, 98, &mut tail),
        Err(ModelError::Truncated)
    );
}

#[test]
fn lru_evicts_least_recently_used_and_respects_budget() {
    // Four 16-byte blocks in a 100-byte file; budget holds two blocks.
    let data: Vec<u8> = (0..100u32).map(|i| i as u8).collect();
    let mut cache = BlockCache::new(16, 32);
    let mut one = [0u8; 1];
    let mut read = |cache: &mut BlockCache, off: u64| {
        let mut src = SliceRead(&data);
        cache
            .read_into(&mut src, data.len() as u64, off, &mut one)
            .unwrap();
        assert_eq!(one[0], data[off as usize]);
    };
    read(&mut cache, 0); // block 0
    read(&mut cache, 16); // block 1
    read(&mut cache, 0); // touch block 0 => LRU is block 1
    read(&mut cache, 32); // block 2 evicts block 1
    let stats = cache.stats();
    assert_eq!(stats.misses, 3);
    assert_eq!(stats.hits, 1);
    assert_eq!(stats.evictions, 1);
    assert_eq!(stats.live_bytes, 32);
    assert_eq!(stats.blocks, 2);
    cache.reset_stats();
    assert_eq!(cache.stats().hits, 0);
    assert_eq!(cache.stats().blocks, 2);
    read(&mut cache, 0);
    assert_eq!(cache.stats().hits, 1);
    read(&mut cache, 16);
    assert_eq!(cache.stats().misses, 1);

    // A block larger than the budget cannot be cached.
    let mut small = BlockCache::new(64, 32);
    let mut src = SliceRead(&data);
    assert_eq!(
        small.read_into(&mut src, data.len() as u64, 0, &mut [0u8; 4]),
        Err(ModelError::OutOfBudget {
            needed: 64,
            available: 32,
            reserve: 0
        })
    );
}

#[test]
fn serves_file_store_reads_and_counts_actual_bytes() {
    let mut store = MemFileStore::new();
    let data: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
    store.insert("models/a.bin", data.clone());
    store.read_limit = Some(3); // short reads must still fill blocks
    let mut cache = BlockCache::new(64, 256);
    let mut out = vec![0u8; 300];
    let size = 1000u64;
    let mut read = FileRead {
        store: &mut store,
        path: "models/a.bin",
    };
    cache.read_into(&mut read, size, 17, &mut out).unwrap();
    assert_eq!(&out[..], &data[17..317]);
    let stats = cache.stats();
    assert_eq!(stats.bytes_copied, 300);
    assert_eq!(stats.misses, 5);
    assert_eq!(stats.bytes_read, 5 * 64);
    assert!(stats.live_bytes <= 256);
    assert!(store.bytes_read >= 300);
}

#[test]
fn invalidate_drops_stale_blocks_after_same_size_replacement() {
    let old: Vec<u8> = vec![0xAA; 64];
    let new: Vec<u8> = vec![0x55; 64];
    assert_eq!(old.len(), new.len());
    let mut cache = BlockCache::new(16, 64);
    let mut out = [0u8; 32];
    cache
        .read_into(&mut SliceRead(&old), old.len() as u64, 8, &mut out)
        .unwrap();
    assert!(out.iter().all(|&b| b == 0xAA));
    assert_eq!(cache.stats().live_bytes, 48);
    cache.invalidate();
    assert_eq!(cache.stats().live_bytes, 0);
    assert_eq!(cache.stats().blocks, 0);
    cache
        .read_into(&mut SliceRead(&new), new.len() as u64, 8, &mut out)
        .unwrap();
    assert!(out.iter().all(|&b| b == 0x55));
}

// Keep a compile-time check that ReadAt is object safe for the cache.
#[allow(dead_code)]
fn assert_read_at_object_safe(src: &mut dyn ReadAt) -> Result<u64, ModelError> {
    src.size()
}
