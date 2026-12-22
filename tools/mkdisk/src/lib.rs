//! Build a disposable FAT32 disk image and copy host files into it.
//!
//! The on-disk structures follow the Microsoft FAT32 specification and match
//! the VFAT long-name layout consumed by `crates/fs-fat32`. The image is
//! created as a raw file suitable for `qemu-system-aarch64 ... -drive
//! if=none,file=<image>,format=raw,id=d0 -device virtio-blk-device,drive=d0`.

mod exfat;

pub use exfat::{build_exfat_image, build_exfat_image_with_fragmented};

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const SECTOR: u64 = 512;
const RESERVED_SECTORS: u32 = 32;
const NUM_FATS: u32 = 2;
const BACKUP_BOOT_SECTOR: u16 = 6;
const FSINFO_SECTOR: u16 = 1;
const ROOT_CLUSTER: u32 = 2;
const EOC: u32 = 0x0fff_ffff;
const MIN_CLUSTERS: u32 = 65_525;
const MAX_CLUSTERS: u32 = 0x0fff_ffef;
const ENTRY_BYTES: usize = 32;
const ATTR_DIR: u8 = 0x10;
const ATTR_ARCHIVE: u8 = 0x20;
const LAST_LONG: u8 = 0x40;
const UNITS: [usize; 13] = [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30];
const MIN_IMAGE_BYTES: u64 = 40 * 1024 * 1024;

/// Summary of a written image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageSummary {
    pub size_bytes: u64,
    pub sectors_per_cluster: u32,
    pub total_clusters: u32,
    pub free_clusters: u32,
    pub files: usize,
}

#[derive(Clone, Copy, Debug)]
struct Geometry {
    sectors_per_cluster: u32,
    fat_sectors: u32,
    total_sectors: u32,
    data_start: u32,
    last_cluster: u32,
}

impl Geometry {
    fn cluster_bytes(self) -> usize {
        512 * self.sectors_per_cluster as usize
    }

    fn data_offset(self) -> u64 {
        u64::from(self.data_start) * SECTOR
    }
}

#[derive(Clone, Debug)]
struct FileNode {
    host: PathBuf,
    size: u64,
    first_cluster: u32,
    clusters: u32,
    /// Distance between consecutive clusters (1 contiguous, 2 fragmented).
    stride: u32,
}

#[derive(Clone, Debug)]
struct Dir {
    children: BTreeMap<String, Node>,
    first_cluster: u32,
    clusters: u32,
}

#[derive(Clone, Debug)]
enum Node {
    Dir(Dir),
    File(FileNode),
}

impl Dir {
    fn new() -> Self {
        Self {
            children: BTreeMap::new(),
            first_cluster: 0,
            clusters: 0,
        }
    }
}

/// Creates `image_path` as a fresh FAT32 image and copies `files` (host path,
/// guest store-relative path) into it. `size_mib` is the total image size in
/// MiB; `None` picks a size large enough for the inputs.
pub fn build_image(
    image_path: &Path,
    size_mib: Option<u64>,
    files: &[(PathBuf, String)],
) -> Result<ImageSummary, String> {
    build_image_with_fragmented(image_path, size_mib, files, &[])
}

/// As [`build_image`], placing each guest path named in `fragmented_guests`
/// every other cluster with a FAT chain.
pub fn build_image_with_fragmented(
    image_path: &Path,
    size_mib: Option<u64>,
    files: &[(PathBuf, String)],
    fragmented_guests: &[&str],
) -> Result<ImageSummary, String> {
    if let Some(parent) = image_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
    }
    let mut root = Dir::new();
    let mut total_input_bytes = 0u64;
    for (host, guest) in files {
        storage_api::validate_path(guest).map_err(|e| format!("bad guest path {guest:?}: {e}"))?;
        let meta = std::fs::metadata(host).map_err(|e| format!("stat {}: {e}", host.display()))?;
        if !meta.is_file() {
            return Err(format!("{} is not a regular file", host.display()));
        }
        let size = meta.len();
        if size > u64::from(u32::MAX) {
            return Err(format!(
                "{} is {size} bytes; FAT32 files are limited to 4 GiB - 1",
                host.display()
            ));
        }
        total_input_bytes = total_input_bytes
            .checked_add(size)
            .ok_or_else(|| "input size overflow".to_string())?;
        insert_file(
            &mut root,
            guest,
            host.clone(),
            size,
            fragmented_guests.contains(&guest.as_str()),
        )?;
    }

    let size_bytes = match size_mib {
        Some(mib) => {
            if mib == 0 {
                return Err("image size must be at least 1 MiB".to_string());
            }
            mib.checked_mul(1024 * 1024)
                .ok_or_else(|| "image size overflow".to_string())?
        }
        None => {
            let overhead = total_input_bytes / 16 + 8 * 1024 * 1024;
            let need = total_input_bytes
                .checked_add(overhead)
                .ok_or_else(|| "image size overflow".to_string())?;
            need.max(MIN_IMAGE_BYTES).div_ceil(1024 * 1024) * 1024 * 1024
        }
    };
    if size_bytes % SECTOR != 0 || size_bytes / SECTOR > u64::from(u32::MAX) {
        return Err("image size must be a multiple of 512 bytes and fit FAT32".to_string());
    }
    let geo = geometry((size_bytes / SECTOR) as u32)?;

    let mut fat = vec![0u32; geo.last_cluster as usize + 1];
    fat[0] = 0x0fff_ff00 | 0xf8;
    fat[1] = 0x0fff_ffff;
    let mut next_cluster = 3u32;
    plan_dir(&mut root, true, &mut next_cluster, &mut fat, geo)?;
    let file_count = count_files(&root);
    let used = (2..=geo.last_cluster)
        .filter(|&c| fat[c as usize] & 0x0fff_ffff != 0)
        .count() as u32;
    let free_clusters = geo.last_cluster - 1 - used;
    let next_free = (2..=geo.last_cluster)
        .find(|&c| fat[c as usize] == 0)
        .unwrap_or(0xffff_ffff);

    let mut image = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(image_path)
        .map_err(|e| format!("create {}: {e}", image_path.display()))?;
    image
        .set_len(size_bytes)
        .map_err(|e| format!("size {}: {e}", image_path.display()))?;

    let mut boot = [0u8; 512];
    encode_boot(&mut boot, geo, size_bytes);
    write_at(&mut image, 0, &boot)?;
    write_at(&mut image, u64::from(BACKUP_BOOT_SECTOR) * SECTOR, &boot)?;
    let mut fsinfo = [0u8; 512];
    encode_fsinfo(&mut fsinfo, free_clusters, next_free);
    write_at(&mut image, u64::from(FSINFO_SECTOR) * SECTOR, &fsinfo)?;
    write_at(
        &mut image,
        u64::from(FSINFO_SECTOR + BACKUP_BOOT_SECTOR) * SECTOR,
        &fsinfo,
    )?;

    let mut fat_bytes = vec![0u8; geo.fat_sectors as usize * 512];
    for (cluster, &value) in fat.iter().enumerate() {
        fat_bytes[cluster * 4..cluster * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    let fat0 = u64::from(RESERVED_SECTORS) * SECTOR;
    write_at(&mut image, fat0, &fat_bytes)?;
    write_at(
        &mut image,
        fat0 + u64::from(geo.fat_sectors) * SECTOR,
        &fat_bytes,
    )?;

    write_dir(&mut image, &root, 0, geo)?;
    copy_files(&mut image, &root, geo)?;
    image
        .flush()
        .map_err(|e| format!("flush {}: {e}", image_path.display()))?;

    Ok(ImageSummary {
        size_bytes,
        sectors_per_cluster: geo.sectors_per_cluster,
        total_clusters: geo.last_cluster - 1,
        free_clusters,
        files: file_count,
    })
}

fn insert_file(
    root: &mut Dir,
    guest: &str,
    host: PathBuf,
    size: u64,
    fragmented: bool,
) -> Result<(), String> {
    let comps: Vec<&str> = guest.split('/').collect();
    let mut dir = root;
    for (index, name) in comps.iter().enumerate() {
        let leaf = index + 1 == comps.len();
        if leaf {
            if dir.children.contains_key(*name) {
                return Err(format!("duplicate guest path {guest:?}"));
            }
            dir.children.insert(
                (*name).to_string(),
                Node::File(FileNode {
                    host: host.clone(),
                    size,
                    first_cluster: 0,
                    clusters: 0,
                    stride: if fragmented { 2 } else { 1 },
                }),
            );
            return Ok(());
        }
        let entry = dir
            .children
            .entry((*name).to_string())
            .or_insert_with(|| Node::Dir(Dir::new()));
        match entry {
            Node::Dir(child) => dir = child,
            Node::File(_) => {
                return Err(format!("guest path component {name:?} is also a file"));
            }
        }
    }
    Err("empty guest path".to_string())
}

fn geometry(total_sectors: u32) -> Result<Geometry, String> {
    for spc in [1u32, 2, 4, 8, 16, 32, 64, 128] {
        let mut fat_sectors =
            (((u64::from(total_sectors) / u64::from(spc) + 4) * 4).div_ceil(512)) as u32;
        for _ in 0..8 {
            let data_start64 =
                u64::from(RESERVED_SECTORS) + u64::from(NUM_FATS) * u64::from(fat_sectors);
            if data_start64 >= u64::from(total_sectors) {
                break;
            }
            let data_start = data_start64 as u32;
            let clusters = (u64::from(total_sectors) - u64::from(data_start)) / u64::from(spc);
            if clusters > u64::from(MAX_CLUSTERS) || clusters < u64::from(MIN_CLUSTERS) {
                break;
            }
            let clusters = clusters as u32;
            let needed = (((u64::from(clusters) + 2) * 4).div_ceil(512)) as u32;
            if needed > fat_sectors {
                fat_sectors = needed;
                continue;
            }
            return Ok(Geometry {
                sectors_per_cluster: spc,
                fat_sectors,
                total_sectors,
                data_start,
                last_cluster: clusters + 1,
            });
        }
    }
    Err(format!(
        "cannot format {total_sectors} 512-byte sectors as FAT32 (needs at least ~34 MiB and at most ~2 TiB)"
    ))
}

fn alloc_chain(
    next: &mut u32,
    count: u32,
    last_cluster: u32,
    fat: &mut [u32],
) -> Result<u32, String> {
    if count == 0 {
        return Ok(0);
    }
    let first = *next;
    let end = u64::from(first) + u64::from(count);
    if end - 1 > u64::from(last_cluster) {
        return Err(format!(
            "image is too small for the requested files (need {} more clusters)",
            end - 1 - u64::from(last_cluster)
        ));
    }
    for i in 0..count {
        let cluster = first + i;
        fat[cluster as usize] = if i + 1 == count { EOC } else { cluster + 1 };
    }
    *next = end as u32;
    Ok(first)
}

fn alloc_fragmented_chain(
    next: &mut u32,
    count: u32,
    last_cluster: u32,
    fat: &mut [u32],
) -> Result<u32, String> {
    if count == 0 {
        return Ok(0);
    }
    let stride = 2u64;
    let first = *next;
    let span = (u64::from(count) - 1) * stride + 1;
    let end = u64::from(first) + span - 1;
    if end > u64::from(last_cluster) {
        return Err(format!(
            "image is too small for fragmented files (need {} more clusters)",
            end - u64::from(last_cluster)
        ));
    }
    for i in 0..count {
        let cluster = first + i * 2;
        fat[cluster as usize] = if i + 1 == count { EOC } else { cluster + 2 };
    }
    *next = (end + 1) as u32;
    Ok(first)
}

fn slot_count(name: &str) -> u32 {
    (name.len().div_ceil(13) + 1) as u32
}

fn plan_dir(
    dir: &mut Dir,
    is_root: bool,
    next: &mut u32,
    fat: &mut [u32],
    geo: Geometry,
) -> Result<(), String> {
    let slots = (if is_root { 0 } else { 2 })
        + dir
            .children
            .keys()
            .map(|name| slot_count(name))
            .sum::<u32>();
    let cluster_bytes = geo.cluster_bytes();
    let needed = ((slots as usize * ENTRY_BYTES).div_ceil(cluster_bytes)).max(1) as u32;

    if is_root {
        // Root starts at cluster 2; extend contiguously from `next` (3).
        let extra = needed - 1;
        let first_extra = *next;
        if extra > 0 {
            alloc_chain(next, extra, geo.last_cluster, fat)?;
        }
        if extra == 0 {
            fat[ROOT_CLUSTER as usize] = EOC;
        } else {
            fat[ROOT_CLUSTER as usize] = first_extra;
        }
        dir.first_cluster = ROOT_CLUSTER;
        dir.clusters = needed;
    } else {
        let first = alloc_chain(next, needed, geo.last_cluster, fat)?;
        dir.first_cluster = first;
        dir.clusters = needed;
    }

    if dir.first_cluster != ROOT_CLUSTER && dir.clusters > 0 {
        // alloc_chain already set EOC on the last cluster; nothing else.
    }

    for node in dir.children.values_mut() {
        match node {
            Node::Dir(child) => plan_dir(child, false, next, fat, geo)?,
            Node::File(file) => {
                let count = ((file.size as usize).div_ceil(geo.cluster_bytes())) as u32;
                let first = if file.stride == 2 {
                    alloc_fragmented_chain(next, count, geo.last_cluster, fat)?
                } else {
                    alloc_chain(next, count, geo.last_cluster, fat)?
                };
                file.first_cluster = first;
                file.clusters = count;
            }
        }
    }
    Ok(())
}

fn count_files(dir: &Dir) -> usize {
    dir.children
        .values()
        .map(|node| match node {
            Node::File(_) => 1,
            Node::Dir(child) => count_files(child),
        })
        .sum()
}

fn checksum(alias: &[u8; 11]) -> u8 {
    alias
        .iter()
        .fold(0u8, |sum, byte| sum.rotate_right(1).wrapping_add(*byte))
}

fn alias_for(name: &str, index: u32) -> [u8; 11] {
    let mut alias = *b"B0000000   ";
    if let Some((_, ext)) = name.rsplit_once('.') {
        for (dest, byte) in alias[8..].iter_mut().zip(ext.bytes()) {
            *dest = if byte.is_ascii_alphanumeric() {
                byte.to_ascii_uppercase()
            } else {
                b'_'
            };
        }
    }
    for (digit, dest) in alias[1..8].iter_mut().rev().enumerate() {
        *dest = b"0123456789ABCDEF"[((index >> (digit * 4)) & 15) as usize];
    }
    alias
}

fn long_entry(name: &str, number: usize, count: usize, checksum: u8) -> [u8; ENTRY_BYTES] {
    let mut raw = [0u8; ENTRY_BYTES];
    raw[0] = number as u8 | if number == count { LAST_LONG } else { 0 };
    raw[11] = 0x0f;
    raw[13] = checksum;
    let units: Vec<u16> = name
        .bytes()
        .map(u16::from)
        .chain(core::iter::once(0))
        .collect();
    for (k, offset) in UNITS.iter().enumerate() {
        let unit = units
            .get((number - 1) * UNITS.len() + k)
            .copied()
            .unwrap_or(0xffff);
        raw[*offset..*offset + 2].copy_from_slice(&unit.to_le_bytes());
    }
    raw
}

fn short_entry(alias: &[u8; 11], attr: u8, cluster: u32, size: u32) -> [u8; ENTRY_BYTES] {
    let mut raw = [0u8; ENTRY_BYTES];
    raw[..11].copy_from_slice(alias);
    raw[11] = attr;
    for offset in [16usize, 18, 24] {
        raw[offset..offset + 2].copy_from_slice(&0x21u16.to_le_bytes());
    }
    raw[20..22].copy_from_slice(&((cluster >> 16) as u16).to_le_bytes());
    raw[26..28].copy_from_slice(&(cluster as u16).to_le_bytes());
    raw[28..32].copy_from_slice(&size.to_le_bytes());
    raw
}

fn write_dir(
    image: &mut File,
    dir: &Dir,
    parent_cluster: u32,
    geo: Geometry,
) -> Result<(), String> {
    let is_root = dir.first_cluster == ROOT_CLUSTER;
    let cluster_bytes = geo.cluster_bytes();
    let total = dir.clusters as usize * cluster_bytes;
    let mut buf = vec![0u8; total];
    let mut offset = 0usize;
    let mut push = |entry: &[u8; ENTRY_BYTES]| -> Result<(), String> {
        if offset + ENTRY_BYTES > buf.len() {
            return Err("directory entry overflow".to_string());
        }
        buf[offset..offset + ENTRY_BYTES].copy_from_slice(entry);
        offset += ENTRY_BYTES;
        Ok(())
    };
    if !is_root {
        let parent = if parent_cluster == ROOT_CLUSTER {
            0
        } else {
            parent_cluster
        };
        push(&short_entry(b".          ", ATTR_DIR, dir.first_cluster, 0))?;
        push(&short_entry(b"..         ", ATTR_DIR, parent, 0))?;
    }
    for (index, (name, node)) in dir.children.iter().enumerate() {
        let index = u32::try_from(index).map_err(|_| "too many directory entries")?;
        let alias = alias_for(name, index);
        let sum = checksum(&alias);
        let long_count = name.len().div_ceil(UNITS.len());
        for number in (1..=long_count).rev() {
            push(&long_entry(name, number, long_count, sum))?;
        }
        let (attr, cluster, size) = match node {
            Node::Dir(child) => (ATTR_DIR, child.first_cluster, 0),
            Node::File(file) => (ATTR_ARCHIVE, file.first_cluster, file.size as u32),
        };
        push(&short_entry(&alias, attr, cluster, size))?;
        if let Node::Dir(child) = node {
            write_dir(image, child, dir.first_cluster, geo)?;
        }
    }
    let file_offset = geo.data_offset() + u64::from(dir.first_cluster - 2) * cluster_bytes as u64;
    write_at(image, file_offset, &buf)
}

fn copy_files(image: &mut File, dir: &Dir, geo: Geometry) -> Result<(), String> {
    let cluster_bytes = geo.cluster_bytes();
    for node in dir.children.values() {
        match node {
            Node::Dir(child) => copy_files(image, child, geo)?,
            Node::File(file) => {
                if file.size == 0 {
                    continue;
                }
                copy_host_file(file, image, geo, cluster_bytes)?;
            }
        }
    }
    Ok(())
}

fn copy_host_file(
    file: &FileNode,
    image: &mut File,
    geo: Geometry,
    cluster_bytes: usize,
) -> Result<(), String> {
    let mut src =
        File::open(&file.host).map_err(|e| format!("open {}: {e}", file.host.display()))?;
    let mut buf = vec![0u8; cluster_bytes];
    let mut remaining = file.size as usize;
    let mut index = 0u32;
    while remaining != 0 {
        let want = remaining.min(cluster_bytes);
        src.read_exact(&mut buf[..want])
            .map_err(|e| format!("read {}: {e}", file.host.display()))?;
        let cluster = file.first_cluster + index * file.stride;
        let offset = geo.data_offset() + u64::from(cluster - 2) * cluster_bytes as u64;
        write_at(image, offset, &buf[..want])?;
        remaining -= want;
        index += 1;
    }
    Ok(())
}

fn write_at(file: &mut File, offset: u64, bytes: &[u8]) -> Result<(), String> {
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| format!("seek image: {e}"))?;
    file.write_all(bytes)
        .map_err(|e| format!("write image: {e}"))
}

fn encode_boot(boot: &mut [u8; 512], geo: Geometry, size_bytes: u64) {
    boot[0..3].copy_from_slice(&[0xeb, 0x58, 0x90]);
    boot[3..11].copy_from_slice(b"BMLLMDSK");
    boot[11..13].copy_from_slice(&512u16.to_le_bytes());
    boot[13] = geo.sectors_per_cluster as u8;
    boot[14..16].copy_from_slice(&(RESERVED_SECTORS as u16).to_le_bytes());
    boot[16] = NUM_FATS as u8;
    boot[17..19].copy_from_slice(&0u16.to_le_bytes());
    boot[19..21].copy_from_slice(&0u16.to_le_bytes());
    boot[21] = 0xf8;
    boot[22..24].copy_from_slice(&0u16.to_le_bytes());
    boot[24..26].copy_from_slice(&63u16.to_le_bytes());
    boot[26..28].copy_from_slice(&255u16.to_le_bytes());
    boot[28..32].copy_from_slice(&0u32.to_le_bytes());
    boot[32..36].copy_from_slice(&geo.total_sectors.to_le_bytes());
    boot[36..40].copy_from_slice(&geo.fat_sectors.to_le_bytes());
    boot[40..42].copy_from_slice(&0u16.to_le_bytes());
    boot[42..44].copy_from_slice(&0u16.to_le_bytes());
    boot[44..48].copy_from_slice(&ROOT_CLUSTER.to_le_bytes());
    boot[48..50].copy_from_slice(&FSINFO_SECTOR.to_le_bytes());
    boot[50..52].copy_from_slice(&BACKUP_BOOT_SECTOR.to_le_bytes());
    boot[64] = 0x80;
    boot[66] = 0x29;
    boot[67..71].copy_from_slice(&(size_bytes as u32).to_le_bytes());
    boot[71..82].copy_from_slice(b"BMLLM DISK ");
    boot[82..90].copy_from_slice(b"FAT32   ");
    boot[510..512].copy_from_slice(&[0x55, 0xaa]);
}

fn encode_fsinfo(info: &mut [u8; 512], free_clusters: u32, next_free: u32) {
    info[0..4].copy_from_slice(&0x4161_5252u32.to_le_bytes());
    info[484..488].copy_from_slice(&0x6141_7272u32.to_le_bytes());
    info[488..492].copy_from_slice(&free_clusters.to_le_bytes());
    info[492..496].copy_from_slice(&next_free.to_le_bytes());
    info[508..512].copy_from_slice(&0xaa55_0000u32.to_le_bytes());
}

/// Filesystem output format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fs {
    Fat32,
    Exfat,
}

/// Parsed CLI arguments: image path, optional size in MiB, host/guest pairs.
pub type ParsedArgs = (PathBuf, Option<u64>, Vec<(PathBuf, String)>);

/// Parsed CLI arguments including the selected filesystem.
pub type ParsedArgsWithFs = (PathBuf, Option<u64>, Vec<(PathBuf, String)>, Fs);

/// Minimal CLI parsing shared by the binary and tests. Defaults to FAT32.
pub fn parse_args(args: &[String]) -> Result<ParsedArgs, String> {
    let (image, size_mib, files, _) = parse_args_with_fs(args)?;
    Ok((image, size_mib, files))
}

/// CLI parsing with `--fs fat32|exfat` support.
pub fn parse_args_with_fs(args: &[String]) -> Result<ParsedArgsWithFs, String> {
    let mut image = None;
    let mut size_mib = None;
    let mut files = Vec::new();
    let mut fs = Fs::Fat32;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--size-mib" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "--size-mib needs a value".to_string())?;
                size_mib = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| format!("invalid --size-mib {value:?}"))?,
                );
                i += 2;
            }
            "--fs" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "--fs needs fat32 or exfat".to_string())?;
                fs = match value.as_str() {
                    "fat32" => Fs::Fat32,
                    "exfat" => Fs::Exfat,
                    _ => return Err(format!("invalid --fs {value:?} (expected fat32 or exfat)")),
                };
                i += 2;
            }
            "--add" => {
                let host = args
                    .get(i + 1)
                    .ok_or_else(|| "--add needs <host-file> <guest-path>".to_string())?;
                let guest = args
                    .get(i + 2)
                    .ok_or_else(|| "--add needs <host-file> <guest-path>".to_string())?;
                files.push((PathBuf::from(host), guest.clone()));
                i += 3;
            }
            arg if arg.starts_with('-') => return Err(format!("unknown option {arg:?}")),
            arg => {
                if image.is_some() {
                    return Err(format!("unexpected extra argument {arg:?}"));
                }
                image = Some(PathBuf::from(arg));
                i += 1;
            }
        }
    }
    let image = image.ok_or_else(|| "missing image path".to_string())?;
    Ok((image, size_mib, files, fs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alias_and_long_entry_layout() {
        let alias = alias_for("Qwen3.5-0.8B-Q4_0.gguf", 0);
        assert_eq!(&alias, b"B0000000GGU");
        let alias1 = alias_for("long-name.txt", 1);
        assert_eq!(&alias1, b"B0000001TXT");
        let raw = long_entry("abcdefghijklmnop", 2, 2, 0x5a);
        assert_eq!(raw[0], 0x40 | 2);
        assert_eq!(raw[11], 0x0f);
        assert_eq!(raw[13], 0x5a);
        let units: Vec<u16> = UNITS
            .iter()
            .map(|&o| u16::from_le_bytes([raw[o], raw[o + 1]]))
            .collect();
        assert_eq!(
            &units[..3],
            &[u16::from(b'n'), u16::from(b'o'), u16::from(b'p')]
        );
        assert_eq!(units[3], 0);
        assert!(units[4..].iter().all(|&u| u == 0xffff));
    }

    #[test]
    fn geometry_limits() {
        // Below minimum FAT32 cluster count.
        assert!(geometry((30 * 1024 * 1024) / 512).is_err());
        let g = geometry((40 * 1024 * 1024) / 512).unwrap();
        assert_eq!(g.sectors_per_cluster, 1);
        assert!(g.last_cluster > MIN_CLUSTERS);
    }
}
