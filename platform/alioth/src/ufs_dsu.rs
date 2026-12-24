//! Read-only model disk on the phone: a FAT32 or exFAT image stored as an
//! Android DSU `system_gsi` image (owner-approved, 2026-12-16).
//!
//! Android's `gsi_tool` allocated the image as fixed extents inside
//! `userdata`; the owner's root shell wrote the FAT32 image through the DSU's
//! own linear device-mapper target, so the blocks on the storage are
//! plaintext. The extents are recorded in `/metadata/gsi/dsu/dsu/lp_metadata`
//! (a `liblp` image). This module finds that file by scanning the raw
//! `metadata` partition for verified LP metadata, keeps only maps that pass
//! every check, and exposes `system_gsi` as a read-only 512-byte block device
//! for `fs-mount` (FAT32 or exFAT). Nothing is written.
//!
//! A map is used only if: all three SHA-256 checksums verify; its only block
//! device is `userdata`; every `system_gsi` extent is linear, 4 KiB aligned
//! and inside the `userdata` partition; and the image's first block carries a
//! FAT32 or exFAT boot signature. If two such maps disagree, nothing is used.
//!
//! A second image, the DSU's `userdata_gsi`, holds more models when the owner
//! wrote a FAT32 or exFAT volume there the same way. It comes from the same
//! verified metadata under the same checks and is shown together with the
//! first ([`Overlay`]). Without a volume in it, only the first is used.
//!
//! PENDING physical re-verification after the Phase 18 generalisation to
//! `with_store` / `mount_auto` (the FAT32 code path is unchanged).

use core::cell::RefCell;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::ufs_gpt::{attach, read_capacity, Hw, Lun};
use block_device::{BlockDevice, BlockError, BlockInfo, Lba};
use fs_fat32::Fat32;
use fs_mount::{mount_auto, AnyFs, MountError, Overlay};
use gpt::lp::{image_len, LpExtent, LpMetadata, GEOMETRY_MAGIC, GEOMETRY_SIZE, TARGET_LINEAR};
use gpt::Gpt;
use sm8250::ufs::Ufs;

const LUN_MAIN: u8 = 0;
/// A 6.5 GiB image is split into many pieces on a used phone (the 700 MiB one
/// had 72), and one `META_MAX` metadata image cannot describe more than about
/// 2700 extents. The tables are statics: they are too large for a core stack.
const MAX_EXTENTS: usize = 2048;
const META_MAX: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Extent {
    /// Logical start (512-byte sectors) within the image.
    start: u64,
    sectors: u64,
    /// Sector within `userdata`.
    target: u64,
}

#[repr(C, align(4096))]
struct Meta([u8; META_MAX]);
static mut META: Meta = Meta([0; META_MAX]);
static mut SCRATCH: [u8; 4096] = [0; 4096];
static mut STATE: Option<(Ufs<Hw>, &'static mut [u8])> = None;
static mut USED: bool = false;
/// The validated map, kept after the first successful search (the DSU
/// cannot change while bare metal runs).
static mut FOUND: Option<Found> = None;
/// Extent table of the accepted map (`FOUND.count` entries are valid).
// SAFETY: written only by `find`, which `with_store` calls only while `FOUND`
// is `None`; shared references are made only after `FOUND` is set. Boot core only.
static mut EXTENTS: [Extent; MAX_EXTENTS] = [EMPTY; MAX_EXTENTS];
/// Extent table of the second image (`FOUND.extra` entries are valid).
// SAFETY: as `EXTENTS`.
static mut EXTRA: [Extent; MAX_EXTENTS] = [EMPTY; MAX_EXTENTS];
/// Extent table of the map being checked.
// SAFETY: referenced only inside `find`, under the same single-core rule.
static mut CANDIDATE: [Extent; MAX_EXTENTS] = [EMPTY; MAX_EXTENTS];

/// Set while a [`with_store`] call runs: it lends out the statics above.
static BUSY: AtomicBool = AtomicBool::new(false);

/// Holds a flag set until dropped.
struct Claim<'a>(&'a AtomicBool);

impl<'a> Claim<'a> {
    fn take(flag: &'a AtomicBool) -> Result<Self, &'static str> {
        flag.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            // Built only on success: dropping a `Claim` releases the flag.
            .map(|_| Claim(flag))
            .map_err(|_| "DSU store is already in use")
    }
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

const EMPTY: Extent = Extent {
    start: 0,
    sectors: 0,
    target: 0,
};

/// The volume `with_store` lends out.
pub type Store<'a> = Overlay<AnyFs<DsuDisk<'a>>, AnyFs<DsuDisk<'a>>>;

/// The accepted map: `count` entries of `EXTENTS`, image size, the same of the
/// second image (0 without one), `userdata` LBA.
#[derive(Clone, Copy, Debug)]
struct Found {
    count: usize,
    sectors: u64,
    extra: (usize, u64),
    userdata_lba: u64,
}

fn sha(d: &[u8]) -> [u8; 32] {
    benchmark::sha256::sha256(d)
}

/// One DSU image as a read-only block device (512-byte blocks).
pub struct DsuDisk<'a> {
    /// Shared by the two images; borrowed for one read at a time.
    lun: &'a RefCell<Lun<'a>>,
    userdata_lba: u64,
    /// Sorted by `start`, gapless from 0 (built by [`map_extents`]).
    extents: &'a [Extent],
    sectors: u64,
    chunk: [u8; 4096],
}

impl core::fmt::Debug for DsuDisk<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("DsuDisk")
            .field("extents", &self.extents.len())
            .field("sectors", &self.sectors)
            .finish()
    }
}

impl BlockDevice for DsuDisk<'_> {
    fn info(&self) -> BlockInfo {
        BlockInfo {
            block_size: 512,
            block_count: self.sectors,
            read_only: true,
        }
    }

    fn read_blocks(&mut self, lba: Lba, buf: &mut [u8]) -> Result<(), BlockError> {
        block_device::check_request(&self.info(), lba, buf.len())?;
        let mut sector = lba;
        let mut done = 0usize;
        while done < buf.len() {
            let e = extent_at(self.extents, sector).ok_or(BlockError::OutOfRange)?;
            let within = sector - e.start;
            let target = e.target.checked_add(within).ok_or(BlockError::OutOfRange)?;
            // Bound the remaining extent bytes without overflowing u64 or
            // usize; a zero-length chunk must never stall the loop.
            let left_bytes = (e.sectors - within)
                .saturating_mul(512)
                .min(usize::MAX as u64) as usize;
            let want = (buf.len() - done).min(left_bytes);
            if want == 0 {
                return Err(BlockError::OutOfRange);
            }
            // Whole 4 KiB device blocks straight into `buf` when aligned.
            if target.is_multiple_of(8) && want >= 4096 {
                let bytes = want - want % 4096;
                let lba4k = self
                    .userdata_lba
                    .checked_add(target / 8)
                    .ok_or(BlockError::OutOfRange)?;
                self.lun
                    .borrow_mut()
                    .read_blocks(lba4k, &mut buf[done..done + bytes])?;
                done += bytes;
                sector += (bytes / 512) as u64;
                continue;
            }
            // Partial block: read the containing 4 KiB block and copy.
            let lba4k = self
                .userdata_lba
                .checked_add(target / 8)
                .ok_or(BlockError::OutOfRange)?;
            let off = ((target % 8) * 512) as usize;
            let n = want.min(4096 - off);
            let mut chunk = self.chunk;
            self.lun.borrow_mut().read_blocks(lba4k, &mut chunk)?;
            buf[done..done + n].copy_from_slice(&chunk[off..off + n]);
            done += n;
            sector += (n / 512) as u64;
        }
        Ok(())
    }

    fn write_blocks(&mut self, _lba: Lba, _buf: &[u8]) -> Result<(), BlockError> {
        Err(BlockError::ReadOnly)
    }
}

/// The extent holding image `sector`. `extents` is sorted by `start`.
fn extent_at(extents: &[Extent], sector: u64) -> Option<Extent> {
    let after = extents.partition_point(|e| e.start <= sector);
    let e = *extents.get(after.checked_sub(1)?)?;
    (sector - e.start < e.sectors).then_some(e)
}

/// Maps `num_extents` raw liblp extents into the linear DSU sector map.
/// Pure and host-testable: checks count, type/source, alignment, zero length,
/// target range and cumulative overflow before writing `out`.
fn map_extents(
    num_extents: u32,
    mut get: impl FnMut(u32) -> Option<LpExtent>,
    userdata_sectors: u64,
    out: &mut [Extent; MAX_EXTENTS],
) -> Result<(usize, u64), &'static str> {
    if num_extents as usize > MAX_EXTENTS || num_extents == 0 {
        return Err("extent count");
    }
    let mut start = 0u64;
    for k in 0..num_extents {
        let e = get(k).ok_or("extent index")?;
        if e.target_type != TARGET_LINEAR || e.source != 0 {
            return Err("extent not linear on userdata");
        }
        if e.num_sectors == 0 {
            return Err("empty extent");
        }
        if !e.num_sectors.is_multiple_of(8) || !e.target_sector.is_multiple_of(8) {
            return Err("extent not 4 KiB aligned");
        }
        let end = e
            .target_sector
            .checked_add(e.num_sectors)
            .ok_or("extent overflow")?;
        if end > userdata_sectors {
            return Err("extent outside userdata");
        }
        let next = start
            .checked_add(e.num_sectors)
            .ok_or("extent total overflow")?;
        out[k as usize] = Extent {
            start,
            sectors: e.num_sectors,
            target: e.target_sector,
        };
        start = next;
    }
    Ok((num_extents as usize, start))
}

/// Collects the extents of image `name` from verified metadata, or why not.
fn extents_of(
    md: &LpMetadata<'_>,
    name: &str,
    userdata_sectors: u64,
    out: &mut [Extent; MAX_EXTENTS],
) -> Result<(usize, u64), &'static str> {
    if md.block_device_count() != 1 || md.block_device_name(0) != Some("userdata") {
        return Err("block device is not userdata");
    }
    let p = md.find(name).ok_or("image not listed")?;
    map_extents(p.num_extents, |k| md.extent(&p, k), userdata_sectors, out)
}

/// Finds the DSU model image, mounts it read-only as FAT32 or exFAT via
/// automatic detection, and runs `f`. Not re-entrant: a call made from inside
/// `f` returns an error.
pub fn with_store<R>(f: impl FnOnce(&mut Store<'_>) -> R) -> Result<R, &'static str> {
    // Declared first, so it is released after everything that borrows.
    let _claim = Claim::take(&BUSY)?;
    if !crate::ufs_gpt::reserved() {
        return Err("UFS not reserved at boot (bmllm.models=dsu)");
    }
    // SAFETY: single-threaded use during boot model selection; the UFS
    // statics are attached once and reused.
    let state = unsafe { &mut *core::ptr::addr_of_mut!(STATE) };
    // SAFETY: as above.
    let used = unsafe { &mut *core::ptr::addr_of_mut!(USED) };
    if state.is_none() {
        if *used {
            return Err("UFS attach failed earlier");
        }
        *used = true;
        *state = attach();
    }
    let (ufs, bounce) = state.as_mut().ok_or("UFS controller not available")?;
    let cap =
        read_capacity(ufs, LUN_MAIN, &mut bounce[..64]).map_err(|_| "LUN 0 capacity failed")?;
    if cap.block_size != 4096 {
        return Err("LUN 0 block size is not 4 KiB");
    }
    let mut lun = Lun::new(ufs, LUN_MAIN, cap, bounce);
    // SAFETY: single-threaded; FOUND is only touched here.
    let found = unsafe { &mut *core::ptr::addr_of_mut!(FOUND) };
    if found.is_none() {
        *found = Some(find(&mut lun)?);
    }
    let Found {
        count,
        sectors,
        extra,
        userdata_lba,
    } = found.ok_or("no valid DSU model image")?;
    // SAFETY: `EXTENTS` is written only by `find`, which ran above and never
    // runs again once `FOUND` is set; boot model selection is single-threaded.
    let extents: &[Extent] = unsafe { &(&*core::ptr::addr_of!(EXTENTS))[..count] };
    // SAFETY: as `EXTENTS`.
    let more: &[Extent] = unsafe { &(&*core::ptr::addr_of!(EXTRA))[..extra.0] };
    let lun = RefCell::new(lun);
    let disk = |extents, sectors| DsuDisk {
        lun: &lun,
        userdata_lba,
        extents,
        sectors,
        chunk: [0; 4096],
    };
    let first = mount_auto(disk(extents, sectors)).map_err(|error| match error {
        MountError::UnknownFilesystem => "unknown filesystem on DSU image",
        MountError::Fat32(_) => "FAT32 mount failed",
        MountError::ExFat(_) => "exFAT mount failed",
        MountError::Device(_) => "storage device error on DSU image",
    })?;
    let kind = first.kind();
    // The first image stays usable whatever is wrong with the second.
    let second = match extra.0 {
        0 => None,
        _ => match mount_auto(disk(more, extra.1)) {
            Ok(fs) => Some(fs),
            Err(e) => {
                crate::uart::print(format_args!("BMLLM: dsu: userdata_gsi not used: {}\n", e));
                None
            }
        },
    };
    crate::uart::print(format_args!(
        "BMLLM: STORAGE fs={} source=dsu read_only=true sectors={}\n",
        kind.as_str(),
        sectors
    ));
    Ok(f(&mut Overlay { first, second }))
}

/// Compatibility wrapper: mount the DSU image and require FAT32.
pub fn with_fat32<R>(f: impl FnOnce(&mut Fat32<DsuDisk<'_>>) -> R) -> Result<R, &'static str> {
    with_store(|store| match &mut store.first {
        AnyFs::Fat32(fs) => Ok(f(fs)),
        AnyFs::ExFat(_) => Err("DSU model image is exFAT; FAT32 required"),
    })?
}

/// Searches `metadata` for the one valid DSU map of a FAT32/exFAT `system_gsi`.
fn find(lun: &mut Lun<'_>) -> Result<Found, &'static str> {
    let print = |args: core::fmt::Arguments<'_>| crate::uart::print(args);
    let gpt = Gpt::open(&mut *lun).map_err(|_| "LUN 0 GPT unreadable")?;
    gpt.validate_entries(&mut *lun)
        .map_err(|_| "GPT entries invalid")?;
    let (_, meta) = gpt
        .find_by_name(&mut *lun, "metadata")
        .map_err(|_| "GPT error")?
        .ok_or("no metadata partition")?;
    let (_, userdata) = gpt
        .find_by_name(&mut *lun, "userdata")
        .map_err(|_| "GPT error")?
        .ok_or("no userdata partition")?;
    let userdata_sectors = userdata
        .block_count()
        .checked_mul(8)
        .ok_or("userdata size overflow")?;

    // SAFETY: single-threaded; statics used only here.
    let (buf, scratch, accepted, accepted_extra, ext) = unsafe {
        (
            &mut (*core::ptr::addr_of_mut!(META)).0,
            &mut *core::ptr::addr_of_mut!(SCRATCH),
            &mut *core::ptr::addr_of_mut!(EXTENTS),
            &mut *core::ptr::addr_of_mut!(EXTRA),
            &mut *core::ptr::addr_of_mut!(CANDIDATE),
        )
    };
    let mut chosen: Option<(usize, u64)> = None;
    let mut extra: Option<(usize, u64)> = None;
    let mut seen = 0u32;
    let blocks = meta.block_count();
    let mut b = 0u64;
    while b < blocks {
        let n = (blocks - b).min(16);
        let chunk = &mut buf[..(n * 4096) as usize];
        lun.read_blocks(meta.first_lba + b, chunk)
            .map_err(|_| "metadata read failed")?;
        let hits: [Option<u64>; 16] = core::array::from_fn(|i| {
            let o = i * 4096;
            (o + 4 <= chunk.len()
                && u32::from_le_bytes([chunk[o], chunk[o + 1], chunk[o + 2], chunk[o + 3]])
                    == GEOMETRY_MAGIC)
                .then_some(b + i as u64)
        });
        b += n;
        for at in hits.into_iter().flatten() {
            seen += 1;
            let span = (META_MAX as u64 / 4096).min(blocks - at);
            if ((span * 4096) as usize) < GEOMETRY_SIZE + 256 {
                continue;
            }
            let img = &mut buf[..(span * 4096) as usize];
            if lun.read_blocks(meta.first_lba + at, img).is_err() {
                continue;
            }
            let Some(len) = image_len(&img[..GEOMETRY_SIZE + 256]).filter(|&l| l <= img.len())
            else {
                continue;
            };
            let md = match LpMetadata::parse(&img[..len], sha, scratch) {
                Ok(m) => m,
                Err(e) => {
                    print(format_args!(
                        "BMLLM: dsu: map at +{} rejected: {:?}\n",
                        at, e
                    ));
                    continue;
                }
            };
            let (count, sectors) = match extents_of(&md, "system_gsi", userdata_sectors, ext) {
                Ok(v) => v,
                Err(why) => {
                    print(format_args!(
                        "BMLLM: dsu: map at +{} rejected: {}\n",
                        at, why
                    ));
                    continue;
                }
            };
            // The image must start with a FAT32 or exFAT boot sector.
            let mut first = [0u8; 4096];
            if lun
                .read_blocks(userdata.first_lba + ext[0].target / 8, &mut first)
                .is_err()
            {
                print(format_args!(
                    "BMLLM: dsu: map at +{} rejected: could not read first sector\n",
                    at
                ));
                continue;
            }
            if fs_mount::probe_kind(&first[..512]).is_none() {
                print(format_args!(
                    "BMLLM: dsu: map at +{} rejected: image is not FAT32 or exFAT\n",
                    at
                ));
                continue;
            }
            match &chosen {
                Some((c, s)) if (*c, *s) != (count, sectors) || accepted[..*c] != ext[..count] => {
                    print(format_args!(
                        "BMLLM: dsu: two different valid maps; refusing\n"
                    ));
                    return Err("ambiguous DSU maps");
                }
                Some(_) => {}
                None => {
                    accepted[..count].copy_from_slice(&ext[..count]);
                    chosen = Some((count, sectors));
                }
            }
            let (n, sectors) = match extents_of(&md, "userdata_gsi", userdata_sectors, ext) {
                Ok(v)
                    if lun
                        .read_blocks(userdata.first_lba + ext[0].target / 8, &mut first)
                        .is_ok()
                        && fs_mount::probe_kind(&first[..512]).is_some() =>
                {
                    v
                }
                _ => (0, 0),
            };
            match extra {
                Some((c, s)) if (c, s) != (n, sectors) || accepted_extra[..c] != ext[..n] => {
                    return Err("ambiguous DSU maps");
                }
                Some(_) => {}
                None => {
                    accepted_extra[..n].copy_from_slice(&ext[..n]);
                    extra = Some((n, sectors));
                }
            }
        }
    }
    let (count, sectors) = chosen.ok_or("no valid DSU model image")?;
    print(format_args!(
        "BMLLM: dsu: system_gsi {} MiB in {} extents (maps seen {}), read-only\n",
        sectors * 512 / (1024 * 1024),
        count,
        seen
    ));
    let extra = extra.unwrap_or((0, 0));
    if extra.0 > 0 {
        print(format_args!(
            "BMLLM: dsu: userdata_gsi {} MiB in {} extents, read-only\n",
            extra.1 * 512 / (1024 * 1024),
            extra.0
        ));
    }
    Ok(Found {
        count,
        sectors,
        extra,
        userdata_lba: userdata.first_lba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_claim_refuses_a_second_one_until_it_is_dropped() {
        let flag = AtomicBool::new(false);
        let first = Claim::take(&flag).unwrap();
        assert_eq!(
            Claim::take(&flag).map(drop),
            Err("DSU store is already in use")
        );
        // The refused attempt did not release the first claim.
        assert!(Claim::take(&flag).is_err());
        drop(first);
        assert!(Claim::take(&flag).is_ok());
    }

    #[test]
    fn a_claim_is_released_by_an_early_error() {
        fn fails(flag: &AtomicBool) -> Result<(), &'static str> {
            let _claim = Claim::take(flag)?;
            Err("early")
        }
        let flag = AtomicBool::new(false);
        assert_eq!(fails(&flag), Err("early"));
        assert_eq!(fails(&flag), Err("early"));
    }

    /// The only test that uses the real flag. The host has not reserved UFS,
    /// so `with_store` stops before any storage access.
    #[test]
    fn with_store_refuses_re_entry_and_releases_on_error() {
        let held = Claim::take(&BUSY).unwrap();
        let nested = with_store(|_| ());
        assert_eq!(nested, Err("DSU store is already in use"));
        drop(held);
        for _ in 0..2 {
            assert_eq!(
                with_store(|_| ()),
                Err("UFS not reserved at boot (bmllm.models=dsu)")
            );
        }
    }

    fn extent(sectors: u64, target: u64) -> LpExtent {
        LpExtent {
            num_sectors: sectors,
            target_type: TARGET_LINEAR,
            target_sector: target,
            source: 0,
        }
    }

    #[test]
    fn maps_multiple_extents_and_accumulates_logical_offsets() {
        let exts = [extent(16, 800), extent(8, 4000)];
        let mut out = [Extent::default(); MAX_EXTENTS];
        let (count, total) = map_extents(2, |k| Some(exts[k as usize]), 5000, &mut out).unwrap();
        assert_eq!((count, total), (2, 24));
        assert_eq!(
            out[0],
            Extent {
                start: 0,
                sectors: 16,
                target: 800
            }
        );
        assert_eq!(
            out[1],
            Extent {
                start: 16,
                sectors: 8,
                target: 4000
            }
        );
    }

    #[test]
    fn finds_the_extent_of_every_sector() {
        assert_eq!(extent_at(&[], 0), None);
        let mut out = [Extent::default(); MAX_EXTENTS];
        let (count, total) = map_extents(
            MAX_EXTENTS as u32,
            |k| {
                Some(extent(
                    8 * (1 + u64::from(k % 3)),
                    100_000 * u64::from(k + 1),
                ))
            },
            u64::MAX,
            &mut out,
        )
        .unwrap();
        for sector in 0..total {
            let linear = out[..count]
                .iter()
                .find(|e| sector >= e.start && sector - e.start < e.sectors)
                .copied();
            assert!(linear.is_some());
            assert_eq!(extent_at(&out[..count], sector), linear);
        }
        assert_eq!(extent_at(&out[..count], total), None);
    }

    #[test]
    fn rejects_bad_counts_alignment_type_and_ranges() {
        let mut out = [Extent::default(); MAX_EXTENTS];
        assert_eq!(
            map_extents(0, |_| Some(extent(8, 0)), 100, &mut out),
            Err("extent count")
        );
        assert_eq!(
            map_extents(
                MAX_EXTENTS as u32 + 1,
                |_| Some(extent(8, 0)),
                100,
                &mut out
            ),
            Err("extent count")
        );
        assert_eq!(
            map_extents(2, |k| (k == 0).then(|| extent(8, 0)), 100, &mut out),
            Err("extent index")
        );
        let mut bad = extent(8, 0);
        bad.target_type = 1;
        assert_eq!(
            map_extents(1, |_| Some(bad), 100, &mut out),
            Err("extent not linear on userdata")
        );
        let mut bad = extent(8, 0);
        bad.source = 1;
        assert_eq!(
            map_extents(1, |_| Some(bad), 100, &mut out),
            Err("extent not linear on userdata")
        );
        assert_eq!(
            map_extents(1, |_| Some(extent(0, 0)), 100, &mut out),
            Err("empty extent")
        );
        assert_eq!(
            map_extents(1, |_| Some(extent(12, 0)), 100, &mut out),
            Err("extent not 4 KiB aligned")
        );
        assert_eq!(
            map_extents(1, |_| Some(extent(8, 4)), 100, &mut out),
            Err("extent not 4 KiB aligned")
        );
        // Extent ends past the userdata partition (including exactly at end).
        assert_eq!(
            map_extents(1, |_| Some(extent(16, 88)), 100, &mut out),
            Err("extent outside userdata")
        );
        assert!(map_extents(1, |_| Some(extent(16, 80)), 100, &mut out).is_ok());
        // Target + sectors overflow u64.
        assert_eq!(
            map_extents(1, |_| Some(extent(8, u64::MAX - 7)), u64::MAX, &mut out),
            Err("extent overflow")
        );
        // Cumulative logical start overflow across valid individual extents.
        let huge = u64::MAX - 7; // largest multiple of 8
        let exts = [extent(huge, 0), extent(8, 0)];
        assert_eq!(
            map_extents(2, |k| Some(exts[k as usize]), u64::MAX, &mut out),
            Err("extent total overflow")
        );
        // Exactly MAX_EXTENTS extents are accepted.
        assert!(map_extents(MAX_EXTENTS as u32, |_| Some(extent(8, 0)), 100, &mut out).is_ok());
    }
}
