//! exFAT image output for `mkdisk`.
//!
//! Uses the shared deterministic builder in `fs-exfat` (behind its
//! `image-builder` feature) for the metadata regions, then streams each host
//! file into its allocated cluster range. The guest layout is identical to the
//! FAT32 image mode (`models/*.gguf` plus `.sha256` sidecars as passed via
//! `--add`), but files are not limited to 4 GiB - 1.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use fs_exfat::builder::{self, BuildError, FileSpec};

use crate::ImageSummary;

const MIN_DEFAULT_BYTES: u64 = 8 * 1024 * 1024;

/// Creates `image_path` as a fresh exFAT image and copies `files`.
pub fn build_exfat_image(
    image_path: &Path,
    size_mib: Option<u64>,
    files: &[(PathBuf, String)],
) -> Result<ImageSummary, String> {
    build_exfat_image_with_fragmented(image_path, size_mib, files, &[])
}

/// As [`build_exfat_image`], placing each guest path named in
/// `fragmented_guests` every other cluster with a FAT chain.
pub fn build_exfat_image_with_fragmented(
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
    let mut host_by_guest = BTreeMap::new();
    let mut specs = Vec::with_capacity(files.len());
    let mut total_input_bytes = 0u64;
    for (host, guest) in files {
        builder::validate_guest_path(guest)
            .map_err(|e| format!("bad guest path {guest:?}: {e}"))?;
        let meta = std::fs::metadata(host).map_err(|e| format!("stat {}: {e}", host.display()))?;
        if !meta.is_file() {
            return Err(format!("{} is not a regular file", host.display()));
        }
        let size = meta.len();
        total_input_bytes = total_input_bytes
            .checked_add(size)
            .ok_or_else(|| "input size overflow".to_string())?;
        host_by_guest.insert(guest.clone(), host.clone());
        specs.push(FileSpec {
            path: guest.as_str(),
            size,
            fragmented: fragmented_guests.contains(&guest.as_str()),
        });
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
            let needed = total_input_bytes
                .checked_add(overhead)
                .ok_or_else(|| "image size overflow".to_string())?;
            needed.max(MIN_DEFAULT_BYTES).div_ceil(1024 * 1024) * 1024 * 1024
        }
    };
    if size_bytes % 512 != 0 {
        return Err("image size must be a multiple of 512 bytes".to_string());
    }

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

    let built = builder::build(size_bytes, None, &specs, |offset, data| {
        write_at(&mut image, offset, data)
    })
    .map_err(|error| match error {
        BuildError::Invalid(message) => format!("exFAT builder: {message}"),
        BuildError::Write(message) => message,
    })?;

    for file in &built.files {
        if file.size == 0 {
            continue;
        }
        let host = host_by_guest
            .get(&file.path)
            .ok_or_else(|| format!("internal error: no host file for {}", file.path))?;
        copy_host_file(
            host,
            &mut image,
            file.offset,
            file.size,
            u64::from(built.cluster_bytes),
            u64::from(file.cluster_stride),
        )?;
    }
    image
        .flush()
        .map_err(|e| format!("flush {}: {e}", image_path.display()))?;

    Ok(ImageSummary {
        size_bytes,
        sectors_per_cluster: 1u32 << built.sectors_per_cluster_shift,
        total_clusters: built.total_clusters,
        free_clusters: built.free_clusters,
        files: built.files.len(),
    })
}

fn copy_host_file(
    host: &Path,
    image: &mut File,
    offset: u64,
    size: u64,
    cluster_bytes: u64,
    stride: u64,
) -> Result<(), String> {
    let mut src = File::open(host).map_err(|e| format!("open {}: {e}", host.display()))?;
    let mut buf = vec![0u8; cluster_bytes as usize];
    let mut remaining = size;
    let mut index = 0u64;
    while remaining != 0 {
        let want = remaining.min(cluster_bytes) as usize;
        src.read_exact(&mut buf[..want])
            .map_err(|e| format!("read {}: {e}", host.display()))?;
        write_at(image, offset + index * stride * cluster_bytes, &buf[..want])?;
        remaining -= want as u64;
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
