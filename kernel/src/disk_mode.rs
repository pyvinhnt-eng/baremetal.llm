//! Disk self-test (`bmllm.disk=selftest` / `bmllm.disk=verify`) over
//! virtio-blk and the unified FAT32/exFAT `FileStore`. Proves the QEMU block
//! driver and filesystem end to end and that `write_atomic` data survives a
//! reboot of the QEMU machine using the same raw image.

use alloc::alloc::{alloc_zeroed, dealloc};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use core::alloc::Layout;
use core::cell::Cell;
use core::slice;

use block_device::{BlockDevice, BlockError, BlockInfo, Lba};

use crate::board::KernelPlatform;
use fs_mount::{mount_auto, AnyFs, FsKind, MountError};
use platform_qemu_virt::virtio_blk::{DmaBlkMemory, VirtioBlk};
use storage_api::{FileStore, StorageError, StoreInfo};

const PERSIST_PATH: &str = "selftest/persist.bin";
const PAYLOAD_LEN: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Selftest,
    Verify,
    Unknown,
}

impl Action {
    fn name(self) -> &'static str {
        match self {
            Self::Selftest => "SELFTEST",
            Self::Verify => "VERIFY",
            Self::Unknown => "UNKNOWN",
        }
    }
}

fn payload() -> alloc::vec::Vec<u8> {
    (0..PAYLOAD_LEN)
        .map(|i| (i as u8).wrapping_mul(37).wrapping_add(11))
        .collect()
}

fn storage_fail(what: &str, error: StorageError) -> String {
    format!("{what}: {error}")
}

/// Runs one disk action and prints the PASS/FAIL marker. Returns true on pass.
pub fn run(platform: &mut KernelPlatform, action: Action) -> bool {
    match run_inner(platform, action) {
        Ok(summary) => {
            println!("BMLLM: DISK {} PASS {}", action.name(), summary);
            true
        }
        Err(error) => {
            println!("BMLLM: DISK {} FAIL: {}", action.name(), error);
            false
        }
    }
}

fn run_inner(platform: &KernelPlatform, action: Action) -> Result<String, String> {
    if action == Action::Unknown {
        return Err("unknown bmllm.disk action (use selftest or verify)".into());
    }
    with_store(platform, |store| {
        let kind = store.kind();
        let info = store.info();
        let summary = match action {
            Action::Selftest => {
                if info.read_only {
                    return Err(format!(
                        "disk is read-only (fs={}); selftest needs a writable FAT32 image",
                        kind
                    ));
                }
                selftest(store)
            }
            Action::Verify => verify(store),
            Action::Unknown => Err("unreachable".to_string()),
        }?;
        Ok(format!("fs={} {}", kind, summary))
    })
    .map_err(|error| error.to_string())?
}

/// Tracks whether the wrapped virtio-blk driver is quiescent when it is
/// dropped, so the DMA block can be freed only after the device has confirmed
/// it is no longer accessing it.
pub struct TrackedBlk<'a> {
    inner: VirtioBlk<'a>,
    quiescent: Rc<Cell<bool>>,
}

impl core::fmt::Debug for TrackedBlk<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("TrackedBlk")
            .field("inner", &self.inner)
            .finish()
    }
}

impl Drop for TrackedBlk<'_> {
    fn drop(&mut self) {
        self.quiescent.set(self.inner.is_quiescent());
    }
}

impl BlockDevice for TrackedBlk<'_> {
    fn info(&self) -> BlockInfo {
        self.inner.info()
    }

    fn read_blocks(&mut self, lba: Lba, buf: &mut [u8]) -> Result<(), BlockError> {
        self.inner.read_blocks(lba, buf)
    }

    fn write_blocks(&mut self, lba: Lba, buf: &[u8]) -> Result<(), BlockError> {
        self.inner.write_blocks(lba, buf)
    }

    fn flush(&mut self) -> Result<(), BlockError> {
        self.inner.flush()
    }
}

/// Frees the 8 KiB DMA backing allocation, unless the driver reported it was
/// not quiescent (the device may still DMA); in that case the block is
/// deliberately leaked and never freed.
fn release_dma(ptr: *mut u8, layout: Layout, quiescent: bool) -> Result<(), String> {
    if quiescent {
        // SAFETY: all DMA slice borrows ended when the tracked driver was
        // dropped; `ptr`/`layout` are the original allocation.
        unsafe { dealloc(ptr, layout) };
        Ok(())
    } else {
        println!(
            "BMLLM: DISK DMA LEAKED: virtio-blk reset not confirmed; driver dead and DMA block quarantined"
        );
        Err(
            "virtio-blk device not quiescent after timeout; DMA block leaked and driver dead"
                .into(),
        )
    }
}

/// Why opening the first virtio-blk disk failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// No virtio-blk device or the driver could not be initialized.
    NoDevice(String),
    /// A device was found but its filesystem could not be mounted.
    Mount(MountError),
    /// DMA allocation/layout or teardown failed.
    Other(String),
}

impl core::fmt::Display for OpenError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NoDevice(reason) => write!(f, "no virtio-blk device: {reason}"),
            Self::Mount(error) => write!(f, "{error}"),
            Self::Other(reason) => f.write_str(reason),
        }
    }
}

/// Probe the first virtio-blk disk, auto-detect FAT32/exFAT, log
/// `BMLLM: STORAGE fs=...`, run `f` on the mounted store, then unmount and
/// release the DMA block. Errors describe which step failed.
pub fn with_store<R>(
    platform: &KernelPlatform,
    f: impl FnOnce(&mut AnyFs<TrackedBlk<'_>>) -> R,
) -> Result<R, OpenError> {
    let (_, result) = with_store_kind_dtb(platform.dtb_slice(), f)?;
    Ok(result)
}

/// Same mount-per-operation helper for callers that already hold the
/// `'static` validated DTB bytes (the TUI host captures them at boot so it
/// does not borrow `KernelPlatform` for the whole event loop). Returns the
/// detected filesystem kind with the closure result.
pub fn with_store_kind_dtb<R>(
    dtb: &'static [u8],
    f: impl FnOnce(&mut AnyFs<TrackedBlk<'_>>) -> R,
) -> Result<(FsKind, R), OpenError> {
    let layout = Layout::from_size_align(DmaBlkMemory::REQUIRED_BYTES, 4096)
        .map_err(|_| OpenError::Other("bad DMA layout".to_string()))?;
    // SAFETY: `layout` has non-zero size and a power-of-two alignment; the
    // returned pointer is checked for null before any slice is created.
    let ptr = unsafe { alloc_zeroed(layout) };
    if ptr.is_null() {
        return Err(OpenError::Other(
            "out of memory allocating virtio-blk DMA block".to_string(),
        ));
    }
    // SAFETY: `ptr` is a fresh 4096-aligned allocation of
    // `DmaBlkMemory::REQUIRED_BYTES` zeroed bytes, exclusively owned here
    // until it is either moved into the driver (and freed below after the
    // driver is dropped) or freed on the error path.
    let block = unsafe { slice::from_raw_parts_mut(ptr, DmaBlkMemory::REQUIRED_BYTES) };
    let dma = match DmaBlkMemory::from_block(block) {
        Ok(dma) => dma,
        Err(error) => {
            // SAFETY: same allocation and layout, no slices survive.
            unsafe { dealloc(ptr, layout) };
            return Err(OpenError::Other(format!("DMA memory rejected: {error:?}")));
        }
    };
    // SAFETY: `dtb` is the validated DTB, every virtio,mmio window it names
    // is live and identity-mapped, and `dma` is a fresh identity-mapped heap
    // block satisfying DmaBlkMemory's contract.
    let device = match unsafe { VirtioBlk::probe(dtb, dma) } {
        Ok(device) => device,
        Err(error) => {
            // SAFETY: `probe` consumed and dropped the DMA slices on error;
            // the backing allocation is ours and no longer borrowed.
            unsafe { dealloc(ptr, layout) };
            return Err(OpenError::NoDevice(format!(
                "{error:?} (pass -global virtio-mmio.force-legacy=false -drive if=none,file=...,format=raw,id=d0 -device virtio-blk-device,drive=d0)"
            )));
        }
    };
    let quiescent = Rc::new(Cell::new(true));
    let tracked = TrackedBlk {
        inner: device,
        quiescent: Rc::clone(&quiescent),
    };
    let device_info = tracked.info();
    let mut store = match mount_auto(tracked) {
        Ok(store) => store,
        Err(error) => {
            // `mount_auto` consumed and dropped the tracked device on error,
            // recording its quiescence status.
            release_dma(ptr, layout, quiescent.get()).map_err(OpenError::Other)?;
            return Err(OpenError::Mount(error));
        }
    };
    let kind = store.kind();
    // Report mount facts without calling `FileStore::info()`: FAT32 computes
    // free space by scanning the FAT, which is far too slow to do on every
    // mount (and would stall the TUI event loop while persistence mounts).
    let read_only = kind == FsKind::ExFat || device_info.read_only;
    let device_bytes = device_info
        .block_count
        .saturating_mul(u64::from(device_info.block_size));
    println!(
        "BMLLM: STORAGE fs={} source=virtio-blk read_only={} device_bytes={}",
        kind.as_str(),
        read_only,
        device_bytes
    );
    let result = f(&mut store);
    // Consume and drop the driver (releasing its DMA slice borrows and
    // recording quiescence) before deciding whether to free the block.
    drop(store.into_device());
    release_dma(ptr, layout, quiescent.get()).map_err(OpenError::Other)?;
    Ok((kind, result))
}

fn info_text(info: StoreInfo) -> String {
    format!(
        "total={:?} free={:?} read_only={}",
        info.total_bytes, info.free_bytes, info.read_only
    )
}

fn selftest<D: FileStore + ?Sized>(store: &mut D) -> Result<String, String> {
    let info = store.info();
    println!("BMLLM: disk mount ok {}", info_text(info));
    let root = store.list("").map_err(|e| storage_fail("list root", e))?;
    println!("BMLLM: disk root entries={}", root.len());
    store
        .create_dir_all("selftest")
        .map_err(|e| storage_fail("create_dir_all selftest", e))?;
    let old = alloc::vec![0x11u8; 777];
    store
        .write_atomic(PERSIST_PATH, &old)
        .map_err(|e| storage_fail("write_atomic old", e))?;
    let data = payload();
    store
        .write_atomic(PERSIST_PATH, &data)
        .map_err(|e| storage_fail("write_atomic new", e))?;
    let got = store
        .read_all(PERSIST_PATH)
        .map_err(|e| storage_fail("read_all", e))?;
    if got != data {
        return Err(format!(
            "read-back mismatch: got {} bytes expected {}",
            got.len(),
            data.len()
        ));
    }
    let size = store
        .size(PERSIST_PATH)
        .map_err(|e| storage_fail("size", e))?;
    if size != data.len() as u64 {
        return Err(format!("size mismatch: {size} != {}", data.len()));
    }
    let listing = store
        .list("selftest")
        .map_err(|e| storage_fail("list selftest", e))?;
    if !listing.iter().any(|entry| {
        entry.name == "persist.bin" && !entry.is_dir && entry.size == PAYLOAD_LEN as u64
    }) {
        return Err("selftest listing missing persist.bin".into());
    }
    let mut part = [0u8; 333];
    let n = store
        .read_at(PERSIST_PATH, 501, &mut part)
        .map_err(|e| storage_fail("read_at", e))?;
    if n != part.len() || part != data[501..501 + part.len()] {
        return Err("partial read_at mismatch".into());
    }
    let info_after = store.info();
    println!("BMLLM: disk after write {}", info_text(info_after));
    Ok(format!(
        "bytes={} free_before={:?} free_after={:?}",
        data.len(),
        info.free_bytes,
        info_after.free_bytes
    ))
}

fn verify<D: FileStore + ?Sized>(store: &mut D) -> Result<String, String> {
    let info = store.info();
    println!("BMLLM: disk mount ok {}", info_text(info));
    let data = store
        .read_all(PERSIST_PATH)
        .map_err(|e| storage_fail("read persisted file", e))?;
    let expected = payload();
    if data != expected {
        return Err(format!(
            "persisted data differs: got {} bytes expected {}",
            data.len(),
            expected.len()
        ));
    }
    let listing = store
        .list("selftest")
        .map_err(|e| storage_fail("list selftest", e))?;
    if !listing.iter().any(|entry| {
        entry.name == "persist.bin" && !entry.is_dir && entry.size == PAYLOAD_LEN as u64
    }) {
        return Err("verify listing missing persist.bin".into());
    }
    Ok(format!(
        "persisted bytes={} verified after reboot",
        data.len()
    ))
}
