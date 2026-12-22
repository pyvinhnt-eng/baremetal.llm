//! FAT chain traversal, cycle/bounds detection and contiguous cluster runs.
//!
//! exFAT FAT entries are 32-bit little-endian values indexed by cluster number
//! (clusters start at 2). The active FAT is selected by VolumeFlags bit 0. All
//! traversals are bounded by `ClusterCount` so a cyclic or truncated chain can
//! never hang or panic.

use super::layout::u32_at;
use super::{counted_read, device_error, ExFat, FAT_CACHE_SECTORS, MAX_SECTOR};
use block_device::BlockDevice;
use storage_api::StorageError as Error;

pub(crate) const FAT_BAD_CLUSTER: u32 = 0xFFFF_FFF7;
pub(crate) const FAT_EOC_MIN: u32 = 0xFFFF_FFF8;

/// A validated stream cluster sequence: either a contiguous run described by
/// the NoFatChain flag, or a FAT chain of a known or unknown length.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Chain {
    Empty,
    Contiguous {
        first: u32,
        remaining: u32,
    },
    Fat {
        next: Option<u32>,
        remaining: Option<u32>,
        steps: u32,
    },
}

impl Chain {
    pub fn root(first: u32) -> Self {
        Chain::Fat {
            next: Some(first),
            remaining: None,
            steps: 0,
        }
    }

    pub fn contiguous(first: u32, count: u32) -> Self {
        if count == 0 {
            Chain::Empty
        } else {
            Chain::Contiguous {
                first,
                remaining: count,
            }
        }
    }

    pub fn fat(first: u32, count: u32) -> Self {
        if count == 0 {
            Chain::Empty
        } else {
            Chain::Fat {
                next: Some(first),
                remaining: Some(count),
                steps: 0,
            }
        }
    }
}

impl<D: BlockDevice> ExFat<D> {
    pub(crate) fn read_sector(&mut self, lba: u64, buf: &mut [u8]) -> Result<(), Error> {
        let bytes = self.layout.bytes;
        let end = lba
            .checked_add(1)
            .ok_or(Error::Corrupt("exFAT sector address overflow"))?;
        if end > self.layout.volume_length {
            return Err(Error::Corrupt("exFAT sector outside volume"));
        }
        counted_read(&mut self.device, &mut self.stats, lba, &mut buf[..bytes])
            .map_err(device_error)
    }

    /// Read `out.len()` bytes from a contiguous cluster run starting at
    /// `first_cluster`. Range is validated against the cluster heap.
    pub(crate) fn read_contiguous_into(
        &mut self,
        first_cluster: u32,
        out: &mut [u8],
    ) -> Result<(), Error> {
        let layout = self.layout;
        let cluster_bytes = layout.cluster_bytes();
        let bytes = layout.bytes;
        if out.is_empty() {
            return Ok(());
        }
        layout.check_cluster(first_cluster)?;
        let clusters = out.len().div_ceil(cluster_bytes);
        let end = u64::from(first_cluster)
            .checked_add(clusters as u64 - 1)
            .ok_or(Error::Corrupt("exFAT contiguous extent overflow"))?;
        if end > u64::from(layout.last_cluster()) {
            return Err(Error::Corrupt("exFAT contiguous extent out of range"));
        }
        let mut scratch = [0u8; super::MAX_SECTOR];
        let mut done = 0usize;
        while done < out.len() {
            let cluster_index = done / cluster_bytes;
            let within = done % cluster_bytes;
            let cluster = first_cluster + cluster_index as u32;
            let lba_base = layout.cluster_lba(cluster)?;
            let chunk = (out.len() - done).min(cluster_bytes - within);
            let mut copied = 0usize;
            while copied < chunk {
                let absolute = within + copied;
                let lba = lba_base + (absolute / bytes) as u64;
                let sector_offset = absolute % bytes;
                let take = (chunk - copied).min(bytes - sector_offset);
                if sector_offset == 0 && take == bytes {
                    let dst = &mut out[done + copied..done + copied + bytes];
                    if lba >= layout.volume_length {
                        return Err(Error::Corrupt("exFAT extent outside volume"));
                    }
                    counted_read(&mut self.device, &mut self.stats, lba, dst)
                        .map_err(device_error)?;
                } else {
                    if lba >= layout.volume_length {
                        return Err(Error::Corrupt("exFAT extent outside volume"));
                    }
                    counted_read(
                        &mut self.device,
                        &mut self.stats,
                        lba,
                        &mut scratch[..bytes],
                    )
                    .map_err(device_error)?;
                    out[done + copied..done + copied + take]
                        .copy_from_slice(&scratch[sector_offset..sector_offset + take]);
                }
                copied += take;
            }
            done += chunk;
        }
        Ok(())
    }

    fn fat_cache_slot(&mut self, page: u64) -> Result<usize, Error> {
        for slot in 0..FAT_CACHE_SECTORS {
            if self.fat_valid[slot] && self.fat_pages[slot] == page {
                self.stats.cache_hits = self.stats.cache_hits.saturating_add(1);
                self.fat_clock = self.fat_clock.wrapping_add(1);
                self.fat_used[slot] = self.fat_clock;
                return Ok(slot);
            }
        }
        self.stats.cache_misses = self.stats.cache_misses.saturating_add(1);
        let mut slot = 0usize;
        let mut oldest = u64::MAX;
        let mut found_invalid = None;
        for (index, &valid) in self.fat_valid.iter().enumerate() {
            if !valid {
                found_invalid = Some(index);
                break;
            }
            if self.fat_used[index] < oldest {
                oldest = self.fat_used[index];
                slot = index;
            }
        }
        if let Some(index) = found_invalid {
            slot = index;
        }
        let lba = self
            .layout
            .fat_start
            .checked_add(page)
            .ok_or(Error::Corrupt("exFAT FAT address overflow"))?;
        if lba >= self.layout.volume_length {
            return Err(Error::Corrupt("exFAT FAT address outside volume"));
        }
        let bytes = self.layout.bytes;
        let start = slot * MAX_SECTOR;
        counted_read(
            &mut self.device,
            &mut self.stats,
            lba,
            &mut self.fat_data[start..start + bytes],
        )
        .map_err(device_error)?;
        self.fat_valid[slot] = true;
        self.fat_pages[slot] = page;
        self.fat_clock = self.fat_clock.wrapping_add(1);
        self.fat_used[slot] = self.fat_clock;
        Ok(slot)
    }

    pub(crate) fn fat_entry(&mut self, cluster: u32) -> Result<u32, Error> {
        self.layout.check_cluster(cluster)?;
        let bytes = self.layout.bytes;
        let byte_offset = u64::from(cluster) * 4;
        let page = byte_offset / bytes as u64;
        if page >= u64::from(self.layout.fat_length) {
            return Err(Error::Corrupt("exFAT FAT entry outside FAT"));
        }
        let at = (byte_offset % bytes as u64) as usize;
        let slot = self.fat_cache_slot(page)?;
        let start = slot * MAX_SECTOR;
        let bytes = self.layout.bytes;
        Ok(u32_at(&self.fat_data[start..start + bytes], at))
    }

    pub(crate) fn next_cluster(&mut self, cluster: u32) -> Result<Option<u32>, Error> {
        let value = self.fat_entry(cluster)?;
        classify_fat_entry(self.layout.last_cluster(), value)
    }

    /// Validate a FAT chain and return its length. Bounded by `ClusterCount`.
    pub(crate) fn chain_len(&mut self, first: u32) -> Result<u32, Error> {
        self.layout.check_cluster(first)?;
        let mut checkpoint = first;
        let mut interval = 1u64;
        let mut distance = 0u64;
        let mut len = 1u64;
        let mut current = first;
        while let Some(next) = self.next_cluster(current)? {
            len = len
                .checked_add(1)
                .ok_or(Error::Corrupt("exFAT FAT chain loop"))?;
            if len > u64::from(self.layout.cluster_count) {
                return Err(Error::Corrupt("exFAT FAT chain loop"));
            }
            distance += 1;
            if next == checkpoint {
                return Err(Error::Corrupt("exFAT FAT chain loop"));
            }
            if distance == interval {
                checkpoint = next;
                interval = interval.saturating_mul(2);
                distance = 0;
            }
            current = next;
        }
        Ok(len as u32)
    }

    /// Validate a file/directory stream chain and return its cluster count.
    /// For FAT chains this walks the full chain so cycles are detected before
    /// any read begins. For NoFatChain streams it only range-checks the extent.
    pub(crate) fn validate_stream_chain(
        &mut self,
        first: u32,
        data_length: u64,
        no_fat_chain: bool,
        directory: bool,
    ) -> Result<u32, Error> {
        let cluster_bytes = self.layout.cluster_bytes() as u64;
        if directory && data_length == 0 {
            return Err(Error::Corrupt("exFAT directory has zero length"));
        }
        let needed = data_length.div_ceil(cluster_bytes);
        if needed > u64::from(self.layout.cluster_count) {
            return Err(Error::Corrupt("exFAT stream larger than cluster heap"));
        }
        let needed = needed as u32;
        if needed == 0 {
            if first != 0 {
                self.layout.check_cluster(first)?;
            }
            return Ok(0);
        }
        self.layout.check_cluster(first)?;
        if no_fat_chain {
            let end = u64::from(first)
                .checked_add(u64::from(needed - 1))
                .ok_or(Error::Corrupt("exFAT contiguous run overflow"))?;
            if end > u64::from(self.layout.last_cluster()) {
                return Err(Error::Corrupt("exFAT contiguous run out of range"));
            }
            return Ok(needed);
        }
        let len = self.chain_len(first)?;
        if len < needed {
            return Err(Error::Corrupt("exFAT FAT chain shorter than stream"));
        }
        Ok(needed)
    }

    pub(crate) fn directory_chain(
        &mut self,
        first: u32,
        data_length: u64,
        no_fat_chain: bool,
    ) -> Result<Chain, Error> {
        let needed = self.validate_stream_chain(first, data_length, no_fat_chain, true)?;
        if no_fat_chain {
            Ok(Chain::contiguous(first, needed))
        } else {
            Ok(Chain::fat(first, needed))
        }
    }

    pub(crate) fn root_chain(&self) -> Chain {
        Chain::root(self.layout.root_cluster)
    }

    /// Return the next contiguous cluster run `(start, count)` from `chain`.
    /// Coalesces consecutive FAT entries into one run. Returns `None` at the
    /// end of the chain.
    pub(crate) fn next_run(&mut self, chain: &mut Chain) -> Result<Option<(u32, u32)>, Error> {
        match *chain {
            Chain::Empty => Ok(None),
            Chain::Contiguous { first, remaining } => {
                *chain = Chain::Empty;
                if remaining == 0 {
                    Ok(None)
                } else {
                    self.layout.check_cluster(first)?;
                    Ok(Some((first, remaining)))
                }
            }
            Chain::Fat {
                next,
                remaining,
                steps,
            } => {
                let Some(start) = next else {
                    *chain = Chain::Empty;
                    if remaining.unwrap_or(0) > 0 {
                        return Err(Error::Corrupt("exFAT FAT chain shorter than stream"));
                    }
                    return Ok(None);
                };
                if remaining == Some(0) {
                    *chain = Chain::Empty;
                    return Ok(None);
                }
                self.layout.check_cluster(start)?;
                let mut step_count = steps
                    .checked_add(1)
                    .ok_or(Error::Corrupt("exFAT FAT chain loop"))?;
                if step_count > self.layout.cluster_count {
                    return Err(Error::Corrupt("exFAT FAT chain loop"));
                }
                let mut remaining = remaining;
                if let Some(rem) = remaining.as_mut() {
                    *rem -= 1;
                }
                let mut run_len = 1u32;
                let mut current = start;
                let mut next = None;
                loop {
                    if remaining == Some(0) {
                        break;
                    }
                    let value = self.fat_entry(current)?;
                    let Some(following) = classify_fat_entry(self.layout.last_cluster(), value)?
                    else {
                        break;
                    };
                    step_count = step_count
                        .checked_add(1)
                        .ok_or(Error::Corrupt("exFAT FAT chain loop"))?;
                    if step_count > self.layout.cluster_count {
                        return Err(Error::Corrupt("exFAT FAT chain loop"));
                    }
                    if Some(following) == current.checked_add(1) {
                        run_len += 1;
                        current = following;
                        if let Some(rem) = remaining.as_mut() {
                            *rem -= 1;
                        }
                    } else {
                        next = Some(following);
                        break;
                    }
                }
                *chain = Chain::Fat {
                    next,
                    remaining,
                    steps: step_count,
                };
                Ok(Some((start, run_len)))
            }
        }
    }
}

fn classify_fat_entry(last_cluster: u32, value: u32) -> Result<Option<u32>, Error> {
    if value >= FAT_EOC_MIN {
        return Ok(None);
    }
    if value == 0 {
        return Err(Error::Corrupt("exFAT free cluster in chain"));
    }
    if value == FAT_BAD_CLUSTER {
        return Err(Error::Corrupt("exFAT bad cluster in chain"));
    }
    if value < 2 || value > last_cluster {
        return Err(Error::Corrupt("exFAT FAT entry out of range"));
    }
    Ok(Some(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ExFat;
    use alloc::vec;
    use alloc::vec::Vec;
    use block_device::MemBlockDevice;

    const BS: usize = 512;
    const FAT_OFFSET: u32 = 24;
    const FAT_LENGTH: u32 = 8;
    const HEAP_OFFSET: u32 = 32;
    const CLUSTERS: u32 = 1000;
    const SECTORS: usize = 1032;

    fn put_u16(bytes: &mut [u8], at: usize, value: u16) {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    fn put_u32(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn put_u64(bytes: &mut [u8], at: usize, value: u64) {
        bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }

    fn boot_region() -> Vec<u8> {
        let mut bytes = vec![0u8; SECTORS * BS];
        {
            let boot = &mut bytes[..BS];
            boot[0..3].copy_from_slice(&[0xeb, 0x76, 0x90]);
            boot[3..11].copy_from_slice(b"EXFAT   ");
            put_u64(boot, 72, SECTORS as u64);
            put_u32(boot, 80, FAT_OFFSET);
            put_u32(boot, 84, FAT_LENGTH);
            put_u32(boot, 88, HEAP_OFFSET);
            put_u32(boot, 92, CLUSTERS);
            put_u32(boot, 96, 2);
            put_u16(boot, 104, 0x0100);
            boot[108] = 9;
            boot[109] = 0;
            boot[110] = 1;
            boot[112] = 0xff;
            boot[510..512].copy_from_slice(&[0x55, 0xaa]);
        }
        let mut checksum = 0u32;
        for index in 0..11usize {
            for offset in 0..BS {
                if index == 0 && matches!(offset, 106 | 107 | 112) {
                    continue;
                }
                checksum = ((checksum & 1) << 31)
                    .wrapping_add(checksum >> 1)
                    .wrapping_add(u32::from(bytes[index * BS + offset]));
            }
        }
        for chunk in bytes[11 * BS..12 * BS].chunks_exact_mut(4) {
            chunk.copy_from_slice(&checksum.to_le_bytes());
        }
        for i in 0..12 {
            let sector = bytes[i * BS..(i + 1) * BS].to_vec();
            bytes[(i + 12) * BS..(i + 13) * BS].copy_from_slice(&sector);
        }
        bytes
    }

    fn image() -> Vec<u8> {
        let mut bytes = boot_region();
        set_fat(&mut bytes, 2, 0xFFFF_FFFF);
        bytes
    }

    fn set_fat(bytes: &mut [u8], cluster: u32, value: u32) {
        let at = FAT_OFFSET as usize * BS + cluster as usize * 4;
        put_u32(bytes, at, value);
    }

    fn mount(bytes: &mut [u8]) -> ExFat<MemBlockDevice<'_>> {
        ExFat::mount(MemBlockDevice::new(bytes, BS as u32)).unwrap()
    }

    #[test]
    fn chain_runs_and_contiguous_ranges() {
        let mut bytes = image();
        // 5 -> 6 -> 9 -> 10 -> 11 -> EOC
        set_fat(&mut bytes, 5, 6);
        set_fat(&mut bytes, 6, 9);
        set_fat(&mut bytes, 9, 10);
        set_fat(&mut bytes, 10, 11);
        set_fat(&mut bytes, 11, 0xFFFF_FFFF);
        let mut fs = mount(&mut bytes);
        assert_eq!(fs.chain_len(5), Ok(5));
        let mut chain = Chain::root(5);
        assert_eq!(fs.next_run(&mut chain), Ok(Some((5, 2))));
        assert_eq!(fs.next_run(&mut chain), Ok(Some((9, 3))));
        assert_eq!(fs.next_run(&mut chain), Ok(None));
        assert_eq!(fs.next_run(&mut chain), Ok(None));

        // Stream with expected length 4 stops at cluster 10; a chain of 4.
        let mut chain = Chain::fat(5, 4);
        assert_eq!(fs.next_run(&mut chain), Ok(Some((5, 2))));
        assert_eq!(fs.next_run(&mut chain), Ok(Some((9, 2))));
        assert_eq!(fs.next_run(&mut chain), Ok(None));

        // NoFatChain contiguous run is validated by extent.
        assert_eq!(
            fs.validate_stream_chain(900, 3 * BS as u64, true, false),
            Ok(3)
        );
        assert!(fs
            .validate_stream_chain(1000, 3 * BS as u64, true, false)
            .is_err());
        let mut chain = Chain::contiguous(900, 3);
        assert_eq!(fs.next_run(&mut chain), Ok(Some((900, 3))));
        assert_eq!(fs.next_run(&mut chain), Ok(None));
    }

    #[test]
    fn cyclic_truncated_bad_and_out_of_range_chains() {
        let mut bytes = image();
        // Loop: 5 -> 6 -> 5.
        set_fat(&mut bytes, 5, 6);
        set_fat(&mut bytes, 6, 5);
        let mut fs = mount(&mut bytes);
        assert!(matches!(fs.chain_len(5), Err(Error::Corrupt(_))));
        let mut chain = Chain::root(5);
        let mut error = false;
        for _ in 0..=CLUSTERS {
            match fs.next_run(&mut chain) {
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(Error::Corrupt(_)) => {
                    error = true;
                    break;
                }
                Err(other) => panic!("unexpected error {other:?}"),
            }
        }
        assert!(error);

        // Self-loop.
        set_fat(&mut bytes, 5, 5);
        let mut fs = mount(&mut bytes);
        assert!(matches!(fs.chain_len(5), Err(Error::Corrupt(_))));

        // Truncated vs expected stream length.
        set_fat(&mut bytes, 5, 0xFFFF_FFF8);
        let mut fs = mount(&mut bytes);
        assert!(matches!(
            fs.validate_stream_chain(5, 2 * BS as u64, false, false),
            Err(Error::Corrupt(_))
        ));
        let mut chain = Chain::fat(5, 2);
        assert_eq!(fs.next_run(&mut chain), Ok(Some((5, 1))));
        assert!(matches!(fs.next_run(&mut chain), Err(Error::Corrupt(_))));

        // Free / bad / out-of-range entries.
        for value in [0, FAT_BAD_CLUSTER, 1, CLUSTERS + 2] {
            let mut bytes = image();
            set_fat(&mut bytes, 5, value);
            let mut fs = mount(&mut bytes);
            assert!(
                matches!(fs.chain_len(5), Err(Error::Corrupt(_))),
                "value {value:#x}"
            );
        }
    }
}
