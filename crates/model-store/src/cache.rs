//! Fixed-size block cache over [`ReadAt`] with an LRU byte budget (prototype
//! for models larger than RAM; not wired into default load paths).
//!
//! Reads are served in aligned blocks of `block_size` bytes. A miss fetches
//! the whole block with one `read_at` call and evicts least-recently-used
//! blocks until the budget fits. Callers copy their requested range out of
//! the cached block, so a block is shared by any number of overlapping
//! tensor ranges.

use crate::reader::{read_exact_at, zeroed, ReadAt};
use crate::ModelError;
use alloc::vec::Vec;

/// Cumulative counters and current occupancy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    /// Bytes actually fetched from the backing reader.
    pub bytes_read: u64,
    /// Bytes copied out to callers.
    pub bytes_copied: u64,
    /// Bytes currently held in cached blocks.
    pub live_bytes: u64,
    /// Number of cached blocks.
    pub blocks: usize,
}

#[derive(Debug)]
struct Block {
    index: u64,
    data: Vec<u8>,
    tick: u64,
}

/// Byte-budgeted LRU cache of file blocks.
#[derive(Debug)]
pub struct BlockCache {
    block_size: usize,
    budget: u64,
    entries: Vec<Block>,
    live_bytes: u64,
    tick: u64,
    stats: CacheStats,
}

impl BlockCache {
    /// `block_size` must be non-zero; `budget` is the maximum cached bytes.
    /// A zero block size is treated as 1 byte.
    pub fn new(block_size: usize, budget: u64) -> Self {
        Self {
            block_size: block_size.max(1),
            budget,
            entries: Vec::new(),
            live_bytes: 0,
            tick: 0,
            stats: CacheStats::default(),
        }
    }

    pub fn block_size(&self) -> usize {
        self.block_size
    }

    pub fn budget(&self) -> u64 {
        self.budget
    }

    /// Fill `out` with `file_size`-bounded bytes at `offset`, fetching and
    /// caching whole blocks as needed. Fails with `OutOfBudget` when one
    /// block cannot fit the cache budget.
    pub fn read_into(
        &mut self,
        src: &mut dyn ReadAt,
        file_size: u64,
        offset: u64,
        out: &mut [u8],
    ) -> Result<(), ModelError> {
        if out.is_empty() {
            return Ok(());
        }
        if self.block_size as u64 > self.budget {
            return Err(ModelError::OutOfBudget {
                needed: self.block_size as u64,
                available: self.budget,
                reserve: 0,
            });
        }
        let end = offset
            .checked_add(out.len() as u64)
            .ok_or(ModelError::Truncated)?;
        if end > file_size {
            return Err(ModelError::Truncated);
        }
        let bs = self.block_size as u64;
        let mut pos = offset;
        let mut written = 0usize;
        while written < out.len() {
            let block_index = pos / bs;
            let block_start = block_index * bs;
            let block_len = (file_size - block_start).min(bs) as usize;
            let slot = self.ensure_block(src, block_index, block_start, block_len)?;
            let within = (pos - block_start) as usize;
            let n = (out.len() - written).min(block_len - within);
            out[written..written + n].copy_from_slice(&self.entries[slot].data[within..within + n]);
            self.stats.bytes_copied += n as u64;
            pos += n as u64;
            written += n;
        }
        Ok(())
    }

    fn ensure_block(
        &mut self,
        src: &mut dyn ReadAt,
        block_index: u64,
        block_start: u64,
        block_len: usize,
    ) -> Result<usize, ModelError> {
        if let Some(i) = self.entries.iter().position(|b| b.index == block_index) {
            self.tick += 1;
            let tick = self.tick;
            self.entries[i].tick = tick;
            self.stats.hits += 1;
            return Ok(i);
        }
        self.stats.misses += 1;
        while self.live_bytes + block_len as u64 > self.budget {
            let Some((victim, _)) = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, b)| b.tick)
                .map(|(i, b)| (i, b.tick))
            else {
                break;
            };
            let removed = self.entries.swap_remove(victim);
            self.live_bytes -= removed.data.len() as u64;
            self.stats.evictions += 1;
        }
        if self.live_bytes + block_len as u64 > self.budget {
            return Err(ModelError::OutOfBudget {
                needed: block_len as u64,
                available: self.budget,
                reserve: 0,
            });
        }
        let mut data = zeroed(block_len)?;
        read_exact_at(src, block_start, &mut data)?;
        self.stats.bytes_read += block_len as u64;
        self.live_bytes += block_len as u64;
        self.tick += 1;
        let tick = self.tick;
        self.entries.push(Block {
            index: block_index,
            data,
            tick,
        });
        Ok(self.entries.len() - 1)
    }

    /// Current counters and occupancy.
    pub fn stats(&self) -> CacheStats {
        CacheStats {
            live_bytes: self.live_bytes,
            blocks: self.entries.len(),
            ..self.stats
        }
    }

    /// Drop all resident blocks so the next read fetches from the current
    /// source contents. Call when the file may have been replaced; the cache
    /// is keyed only by block index and the caller-supplied `file_size`.
    pub fn invalidate(&mut self) {
        self.entries.clear();
        self.live_bytes = 0;
    }

    /// Zero the cumulative counters while keeping cached blocks resident.
    pub fn reset_stats(&mut self) {
        let live_bytes = self.live_bytes;
        let blocks = self.entries.len();
        self.stats = CacheStats {
            live_bytes,
            blocks,
            ..CacheStats::default()
        };
    }
}
