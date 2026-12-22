//! Root-directory Allocation Bitmap entry (0x81) and bounded free-space scan.

use super::layout::{u32_at, u64_at, Layout};
use super::{counted_read, device_error, ExFat, MAX_SECTOR};
use block_device::BlockDevice;
use storage_api::StorageError as Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AllocationBitmap {
    pub first_cluster: u32,
    pub data_length: u64,
    pub identifier: u8,
}

impl AllocationBitmap {
    pub fn parse(layout: Layout, raw: &[u8; 32]) -> Result<Self, Error> {
        if raw[0] != 0x81 {
            return Err(Error::Corrupt("exFAT bitmap entry type"));
        }
        let flags = raw[1];
        if flags & !1 != 0 {
            return Err(Error::Corrupt("exFAT bitmap flags"));
        }
        let identifier = flags & 1;
        if identifier >= layout.fat_count {
            return Err(Error::Corrupt("exFAT bitmap identifier"));
        }
        let first_cluster = u32_at(raw, 20);
        let data_length = u64_at(raw, 24);
        let expected = u64::from(layout.cluster_count).div_ceil(8);
        if data_length != expected {
            return Err(Error::Corrupt("exFAT bitmap data length"));
        }
        layout.check_cluster(first_cluster)?;
        let cluster_bytes = layout.cluster_bytes() as u64;
        let clusters = data_length.div_ceil(cluster_bytes);
        let end = u64::from(first_cluster)
            .checked_add(clusters.saturating_sub(1))
            .ok_or(Error::Corrupt("exFAT bitmap extent overflow"))?;
        if clusters == 0 || end > u64::from(layout.last_cluster()) {
            return Err(Error::Corrupt("exFAT bitmap outside cluster heap"));
        }
        Ok(Self {
            first_cluster,
            data_length,
            identifier,
        })
    }
}

impl<D: BlockDevice> ExFat<D> {
    /// Count free clusters from the allocation bitmap, reading it in bounded
    /// blocks (never allocating in proportion to volume size).
    pub(crate) fn count_free_clusters(&mut self, bitmap: AllocationBitmap) -> Result<u64, Error> {
        let layout = self.layout;
        let bytes = layout.bytes;
        let lba_start = layout.cluster_lba(bitmap.first_cluster)?;
        let mut scratch = [0u8; MAX_SECTOR];
        let mut free = 0u64;
        let mut processed_bits = 0u64;
        let total_bits = u64::from(layout.cluster_count);
        let blocks = bitmap.data_length.div_ceil(bytes as u64);
        for block in 0..blocks {
            let lba = lba_start
                .checked_add(block)
                .ok_or(Error::Corrupt("exFAT bitmap address overflow"))?;
            if lba >= layout.volume_length {
                return Err(Error::Corrupt("exFAT bitmap outside volume"));
            }
            counted_read(
                &mut self.device,
                &mut self.stats,
                lba,
                &mut scratch[..bytes],
            )
            .map_err(device_error)?;
            let block_bytes =
                (bitmap.data_length - block * bytes as u64).min(bytes as u64) as usize;
            for &byte in &scratch[..block_bytes] {
                if processed_bits >= total_bits {
                    break;
                }
                let bits_here = (total_bits - processed_bits).min(8) as u32;
                let mask = ((1u32 << bits_here) - 1) as u8;
                let allocated = u32::from(byte & mask).count_ones();
                free += u64::from(bits_here - allocated);
                processed_bits += u64::from(bits_here);
            }
            if processed_bits >= total_bits {
                break;
            }
        }
        let _ = bitmap.identifier;
        Ok(free)
    }
}
