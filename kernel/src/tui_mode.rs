//! TUI mode (`bmllm.mode=tui`): ramfb via fw_cfg from the DTB, embedded model,
//! `tui::CoreEngine` over the PSCI WorkerPool, and virtio-input keyboard +
//! absolute tablet (Agent C's `input-drivers` virtio-mmio v2 driver). The
//! UART is output-only and is not an input/touchscreen deliverable.
//!
//! With the `alioth` kernel feature the TUI renders directly to the
//! continuous-splash framebuffer (`SimpleFb`, Normal-NC). Input is the same
//! event-driven loop as QEMU through the `tui::input::InputBackend`
//! abstraction: the USB-serial diagnostic backend (`tap X Y`, `swipe ..`,
//! `key <text>`, `enter`, `cancel`, `reboot`) and the optional FT3658U
//! source when the platform hands off an initialized driver.

#[cfg(not(feature = "alioth"))]
use alloc::alloc::{alloc_zeroed, dealloc, Layout};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[cfg(not(feature = "alioth"))]
use crate::board::mmu;
use crate::board::KernelPlatform;
use backend_aarch64::Aarch64;
use benchmark::thermal_guard::{policy_for_bootargs, SensorError, ThermalGuard, ThermalPolicy};
use compute::Backend;
#[cfg(not(feature = "alioth"))]
use fb_drivers::Ramfb;
#[cfg(feature = "alioth")]
use fb_drivers::{noop_cache_clean, SimpleFb};
use inference_core::sampler::SamplerConfig;
use inference_core::{Model, Session, SessionOptions};
#[cfg(not(feature = "alioth"))]
use input_drivers::fdt::find_virtio_mmio;
#[cfg(not(feature = "alioth"))]
use input_drivers::virtio_input::{qemu_transform, DmaMemory, VirtioInput, MAX_QUEUE_SIZE};
use model_format::{Gguf, Limits, MetaValue};
use model_store::{
    estimate, split_fingerprint, CatalogEntry, EstimateError, InspectLimits,
    Integrity as StoreIntegrity, LoadedShards, MemoryBudget, ModelCatalog, ModelError,
    ModelIdentity, ModelInfo, ModelSource, RuntimeConfig,
};
use platform_api::{Clock, CpuFrequency, PlatformInfo, ThermalSensor, WorkerPool};
#[cfg(not(feature = "alioth"))]
use platform_api::{FramebufferInfo, InputEvent, PixelFormat};
use platform_qemu_virt::memory::QemuMemorySource;
use platform_qemu_virt::timer::GenericTimer;
use storage_api::{FileStore, StoreInfo};
use telemetry::memory::{admit_contiguous, ContiguousAdmission};
use telemetry::{MemoryBreakdown, MemorySource, Profiler};
use tokenizer::Tokenizer;
use tui::app::Screen;
use tui::app::{App, AppConfig};
use tui::bench::{BenchModel, RealBenchRunner};
use tui::engine::CoreEngine;
#[cfg(feature = "alioth")]
use tui::input::source::ByteSource;
#[cfg(not(feature = "alioth"))]
use tui::input::InputItem;
use tui::input::InputOrigin;
use tui::input::UiAction;
use tui::input::{InputBackend, InputRouter, SystemRequest};
#[cfg(feature = "alioth")]
use tui::input::{SerialInput, SourceBackend, UnavailableTouch};
use tui::model_host::{
    FilesystemKind, IntegrityState, MemoryEstimateView, ModelDetails, ModelEntry as TuiModelEntry,
    ModelErrorKind, ModelHost, ModelHostError, ModelListing, ModelSlot, ModelSourceKind,
    SelectConfig, SelectedModel,
};
use tui::storage::StoreHost;

use crate::bench_mode::detect_quantization;
use crate::result_sink;

#[cfg(not(feature = "alioth"))]
const DEFAULT_FB_WIDTH: u32 = 1024;
#[cfg(not(feature = "alioth"))]
const DEFAULT_FB_HEIGHT: u32 = 768;

/// Parses `bmllm.fb=<W>x<H>` from the kernel command line. Falls back to
/// 1024x768 when absent/invalid; bounds keep the framebuffer buffer sane.
#[cfg(not(feature = "alioth"))]
fn parse_fb_size(bootargs: Option<&str>) -> Option<(u32, u32)> {
    let args = bootargs?;
    for tok in args.split([' ', '\t', '\n', '\r']) {
        if let Some(v) = tok.strip_prefix("bmllm.fb=") {
            let (w, h) = v.split_once('x')?;
            let w: u32 = w.parse().ok()?;
            let h: u32 = h.parse().ok()?;
            if w >= 16 && h >= 16 && w <= 4096 && h <= 4096 {
                return Some((w, h));
            }
        }
    }
    None
}

/// Responsiveness instrumentation printed as a single structured serial line.
struct PerfStats {
    input_render_max_ns: u64,
    input_render_total_ns: u64,
    input_render_samples: u64,
    event_queue_max: usize,
    prefill_max_gap_ns: u64,
    decode_max_gap_ns: u64,
    stop_latency_ns: Option<u64>,
    render_calls: u64,
    present_calls: u64,
    render_ns_total: u64,
    gen_render_calls: u64,
    gen_render_ns: u64,
    gen_render_max_ns: u64,
    gen_tokens: u64,
}

impl PerfStats {
    fn new() -> Self {
        Self {
            input_render_max_ns: 0,
            input_render_total_ns: 0,
            input_render_samples: 0,
            event_queue_max: 0,
            prefill_max_gap_ns: 0,
            decode_max_gap_ns: 0,
            stop_latency_ns: None,
            render_calls: 0,
            present_calls: 0,
            render_ns_total: 0,
            gen_render_calls: 0,
            gen_render_ns: 0,
            gen_render_max_ns: 0,
            gen_tokens: 0,
        }
    }

    fn print_line(&self, reason: &str, tokens: u64, ctx: usize) {
        let stop = match self.stop_latency_ns {
            Some(v) => format!("{}", v),
            None => String::from("null"),
        };
        let avg_call = if self.render_calls > 0 {
            self.render_ns_total / self.render_calls
        } else {
            0
        };
        let per_token = if self.gen_tokens > 0 {
            self.gen_render_ns / self.gen_tokens
        } else {
            0
        };
        let input_avg = if self.input_render_samples > 0 {
            self.input_render_total_ns / self.input_render_samples
        } else {
            0
        };
        println!(
            "BMLLM: TUI PERF {{\"reason\":\"{}\",\"tokens\":{},\"ctx_used\":{},\"input_to_render_ns_max\":{},\"input_to_render_ns_avg\":{},\"input_to_render_samples\":{},\"event_queue_depth_max\":{},\"prefill_max_ui_gap_ns\":{},\"decode_max_ui_gap_ns\":{},\"stop_request_latency_ns\":{},\"render_calls\":{},\"present_calls\":{},\"render_ns_total\":{},\"render_ns_per_call_avg\":{},\"gen_render_calls\":{},\"gen_render_ns\":{},\"gen_render_ns_max\":{},\"gen_render_ns_per_token\":{}}}",
            reason,
            tokens,
            ctx,
            self.input_render_max_ns,
            input_avg,
            self.input_render_samples,
            self.event_queue_max,
            self.prefill_max_gap_ns,
            self.decode_max_gap_ns,
            stop,
            self.render_calls,
            self.present_calls,
            self.render_ns_total,
            avg_call,
            self.gen_render_calls,
            self.gen_render_ns,
            self.gen_render_max_ns,
            per_token
        );
    }

    fn reset_generation(&mut self) {
        self.prefill_max_gap_ns = 0;
        self.decode_max_gap_ns = 0;
        self.stop_latency_ns = None;
        self.gen_render_calls = 0;
        self.gen_render_ns = 0;
        self.gen_render_max_ns = 0;
        self.gen_tokens = 0;
    }
}

#[cfg(not(feature = "alioth"))]
#[repr(align(8))]
struct AlignedDma([u8; 48]);

/// Adapter so a platform-provided `&'static dyn ThermalSensor` can be placed
/// in `AppConfig::thermal`.
struct StaticThermal(&'static dyn ThermalSensor);

impl ThermalSensor for StaticThermal {
    fn read_millicelsius(&self) -> Option<i32> {
        self.0.read_millicelsius()
    }
}

/// One 4 KiB page-aligned, identity-mapped DMA block per virtio-input
/// device. Layout offsets: desc 0, avail 1024, used 2048, events 3072 (all
/// required alignments satisfied; block is leaked for `'static` driver DMA).
#[cfg(not(feature = "alioth"))]
fn alloc_input_dma() -> Option<(DmaMemory<'static>, *mut u8, Layout)> {
    const BLOCK: usize = 4096;
    let layout = Layout::from_size_align(BLOCK, 4096).ok()?;
    // SAFETY: zero-sized? no: 4096-byte page-aligned heap allocation; checked
    // for null before any slice is created and leaked on success.
    let ptr = unsafe { alloc_zeroed(layout) };
    if ptr.is_null() {
        return None;
    }
    let (desc_len, avail_len, used_len, events_len) = DmaMemory::required(MAX_QUEUE_SIZE);
    // SAFETY: ptr is page-aligned, valid for BLOCK zeroed bytes and never
    // freed after the driver takes ownership; the four ranges are disjoint
    // and within 4096 bytes (1024+132 <= 1156, 2048+516 <= 2564,
    // 3072+512 <= 3584).
    let dma = unsafe {
        DmaMemory {
            desc: core::slice::from_raw_parts_mut(ptr, desc_len),
            avail: core::slice::from_raw_parts_mut(ptr.add(1024), avail_len),
            used: core::slice::from_raw_parts_mut(ptr.add(2048), used_len),
            events: core::slice::from_raw_parts_mut(ptr.add(3072), events_len),
        }
    };
    Some((dma, ptr, layout))
}

const TUI_INFERENCE_RESERVE: u64 = 64 * 1024 * 1024;

/// Mount the first virtio-blk disk (FAT32 or exFAT auto-detected) for one
/// operation on `dtb`; on alioth there is no writable disk storage, so this
/// always reports `no storage`.
fn with_disk<R>(
    dtb: &'static [u8],
    f: impl FnOnce(&mut dyn FileStore, bool) -> R,
) -> Result<(bool, R), String> {
    #[cfg(not(feature = "alioth"))]
    {
        crate::disk_mode::with_store_kind_dtb(dtb, |store| {
            let read_only = store.kind() == fs_mount::FsKind::ExFat;
            f(store as &mut dyn FileStore, read_only)
        })
        .map(|(kind, result)| (kind == fs_mount::FsKind::ExFat, result))
        .map_err(|error| error.to_string())
    }
    #[cfg(feature = "alioth")]
    {
        let _ = (dtb, f);
        Err(String::from("no storage on alioth"))
    }
}

/// Cheap-info wrapper for persistence operations: `FileStore::info()` must
/// not scan the whole FAT for free space on every settings save (that blocks
/// the TUI event loop for hundreds of ms and caused queued input taps to be
/// lost). Capacity is reported as unknown; read-only is enforced accurately.
struct CheapInfoStore<'a> {
    inner: &'a mut dyn FileStore,
    read_only: bool,
}

impl FileStore for CheapInfoStore<'_> {
    fn info(&mut self) -> StoreInfo {
        StoreInfo {
            total_bytes: None,
            free_bytes: None,
            read_only: self.read_only,
        }
    }
    fn list(
        &mut self,
        dir: &str,
    ) -> Result<alloc::vec::Vec<storage_api::DirEntry>, storage_api::StorageError> {
        self.inner.list(dir)
    }
    fn size(&mut self, path: &str) -> Result<u64, storage_api::StorageError> {
        self.inner.size(path)
    }
    fn read_at(
        &mut self,
        path: &str,
        offset: u64,
        buf: &mut [u8],
    ) -> Result<usize, storage_api::StorageError> {
        self.inner.read_at(path, offset, buf)
    }
    fn write_atomic(&mut self, path: &str, data: &[u8]) -> Result<(), storage_api::StorageError> {
        self.inner.write_atomic(path, data)
    }
    fn remove(&mut self, path: &str) -> Result<(), storage_api::StorageError> {
        self.inner.remove(path)
    }
    fn create_dir_all(&mut self, dir: &str) -> Result<(), storage_api::StorageError> {
        self.inner.create_dir_all(dir)
    }
}

/// Mount the model disk for one operation: virtio-blk FAT32 under QEMU; on
/// alioth the read-only DSU image (`bmllm.models=dsu`). Persistence keeps
/// using `with_disk`, which has no storage on alioth (no bare-metal writes).
#[derive(Clone, Debug)]
enum ModelDiskError {
    /// No model disk present (or DSU image missing); embedded fallback is OK.
    NoDisk(String),
    /// A disk was present but could not be mounted/read; show this error.
    Mount(ModelHostError),
}

fn map_fs_kind(kind: fs_mount::FsKind) -> FilesystemKind {
    match kind {
        fs_mount::FsKind::Fat32 => FilesystemKind::Fat32,
        fs_mount::FsKind::ExFat => FilesystemKind::ExFat,
    }
}

#[cfg(not(feature = "alioth"))]
fn classify_mount_error(error: &fs_mount::MountError) -> ModelHostError {
    let kind = match error {
        fs_mount::MountError::UnknownFilesystem => ModelErrorKind::UnknownFilesystem,
        fs_mount::MountError::Device(_) => ModelErrorKind::Device,
        fs_mount::MountError::Fat32(storage_api::StorageError::Device(_))
        | fs_mount::MountError::ExFat(storage_api::StorageError::Device(_)) => {
            ModelErrorKind::Device
        }
        fs_mount::MountError::Fat32(storage_api::StorageError::Corrupt(_))
        | fs_mount::MountError::ExFat(storage_api::StorageError::Corrupt(_)) => {
            ModelErrorKind::Corrupt
        }
        fs_mount::MountError::Fat32(storage_api::StorageError::Unsupported)
        | fs_mount::MountError::ExFat(storage_api::StorageError::Unsupported) => {
            ModelErrorKind::Unsupported
        }
        fs_mount::MountError::Fat32(_) | fs_mount::MountError::ExFat(_) => ModelErrorKind::Corrupt,
    };
    ModelHostError::new(kind, error.to_string())
}

fn with_model_disk<R>(
    dtb: &'static [u8],
    f: impl FnOnce(&mut dyn FileStore, Option<FilesystemKind>) -> R,
) -> Result<R, ModelDiskError> {
    #[cfg(not(feature = "alioth"))]
    {
        match crate::disk_mode::with_store_kind_dtb(dtb, |store| {
            let kind = map_fs_kind(store.kind());
            f(store as &mut dyn FileStore, Some(kind))
        }) {
            Ok((_, result)) => Ok(result),
            Err(crate::disk_mode::OpenError::NoDevice(reason)) => {
                Err(ModelDiskError::NoDisk(reason))
            }
            Err(crate::disk_mode::OpenError::Mount(error)) => {
                Err(ModelDiskError::Mount(classify_mount_error(&error)))
            }
            Err(crate::disk_mode::OpenError::Other(reason)) => Err(ModelDiskError::Mount(
                ModelHostError::new(ModelErrorKind::Other, reason),
            )),
        }
    }
    #[cfg(feature = "alioth")]
    {
        let _ = dtb;
        platform_alioth::ufs_dsu::with_store(|store| {
            let kind = map_fs_kind(store.kind());
            f(store as &mut dyn FileStore, Some(kind))
        })
        .map_err(|reason| {
            if reason.starts_with("unknown filesystem") {
                ModelDiskError::Mount(ModelHostError::new(
                    ModelErrorKind::UnknownFilesystem,
                    reason,
                ))
            } else if reason.contains("mount failed") {
                ModelDiskError::Mount(ModelHostError::new(ModelErrorKind::Corrupt, reason))
            } else if reason.contains("storage device error") {
                ModelDiskError::Mount(ModelHostError::new(ModelErrorKind::Device, reason))
            } else {
                ModelDiskError::NoDisk(String::from(reason))
            }
        })
    }
}

/// Mount-per-operation persistence host for the TUI. The disk is only mounted
/// while an operation runs; the host logs unavailability once.
struct KernelStoreHost {
    dtb: &'static [u8],
    reported_unavailable: bool,
    reported_read_only: bool,
}

impl KernelStoreHost {
    fn note_read_only(&mut self, read_only: bool) {
        if read_only && !self.reported_read_only {
            self.reported_read_only = true;
            println!("BMLLM: TUI STORAGE read_only=true (persistence keeps FAT32-only writes)");
        }
    }
    fn note_unavailable(&mut self, reason: String) {
        if !self.reported_unavailable {
            self.reported_unavailable = true;
            println!("BMLLM: TUI storage unavailable: {}", reason);
        }
    }
}

impl StoreHost for KernelStoreHost {
    fn with_store(&mut self, f: &mut dyn FnMut(&mut dyn FileStore)) -> bool {
        match with_disk(self.dtb, |store, _read_only| f(store)) {
            Ok((read_only, ())) => {
                self.note_read_only(read_only);
                true
            }
            Err(reason) => {
                self.note_unavailable(reason);
                false
            }
        }
    }

    fn with_store_persist(&mut self, f: &mut dyn FnMut(&mut dyn FileStore)) -> bool {
        match with_disk(self.dtb, |store, read_only| {
            let mut cheap = CheapInfoStore {
                inner: store,
                read_only,
            };
            f(&mut cheap)
        }) {
            Ok((read_only, ())) => {
                self.note_read_only(read_only);
                true
            }
            Err(reason) => {
                self.note_unavailable(reason);
                false
            }
        }
    }
}

/// Model catalogue host over the embedded fallback plus `models/*.gguf` on
/// the virtio-blk FAT32 disk. Runtime selects build a fresh engine/benchmark
/// runner; the old engine is replaced by the App only after this succeeds.
struct KernelModelHost {
    dtb: &'static [u8],
    embedded: Option<&'static dyn platform_api::ModelStore>,
    backend: &'static dyn Backend,
    pool: &'static dyn WorkerPool,
    clock: GenericTimer,
    bench_clock: &'static dyn Clock,
    info: PlatformInfo,
    thermal: Option<&'static dyn ThermalSensor>,
    frequency: Option<&'static dyn CpuFrequency>,
    memory: QemuMemorySource,
    thermal_policy: ThermalPolicy,
    reported_no_disk: bool,
    /// Phase 20 B2 / G4b: repack Q4_0 and Q8_0 weights of disk models at select.
    repack: bool,
    /// Refusals from the contiguous-allocation admission gate in `select`.
    admission_refusals: u32,
    profiler: Profiler,
    /// Result of the last list/inspect pass per catalogue entry. Header
    /// inspection on QEMU/FAT is slow (many small metadata reads through the
    /// per-call directory/chain lookup), so the detail view reuses the
    /// header-only info already gathered by `list()` instead of re-reading
    /// the model header and blocking the event loop for seconds.
    inspect_cache: Vec<InspectedEntry>,
}

struct InspectedEntry {
    entry: CatalogEntry,
    fs: Option<FilesystemKind>,
    /// [`content_token`] of the files when inspected (`None` for embedded).
    token: Option<[u8; 32]>,
    result: Result<ModelInfo, ModelError>,
}

/// Bytes of each shard hashed into [`content_token`] (one read window).
const CONTENT_TOKEN_PREFIX: usize = 64 * 1024;

/// Cheap change token for the inspect cache (Phase 20 A4): SHA-256 over the
/// `.sha256` sidecar (when present) and the first 64 KiB of every shard. A
/// same-size replacement changes the sidecar (required by default) or the
/// GGUF header prefix, so it cannot reuse cached `ModelInfo`. `None` when
/// the token cannot be computed; the caller then re-inspects.
fn content_token(store: &mut dyn FileStore, entry: &CatalogEntry) -> Option<[u8; 32]> {
    let mut hasher = benchmark::sha256::Sha256::new();
    let mut buf: Vec<u8> = Vec::new();
    buf.try_reserve_exact(CONTENT_TOKEN_PREFIX).ok()?;
    buf.resize(CONTENT_TOKEN_PREFIX, 0);
    for path in &entry.shards {
        let mut side = String::from(path.as_str());
        side.push_str(".sha256");
        if storage_api::validate_path(&side).is_ok() {
            if let Ok(size) = store.size(&side) {
                let n = (size as usize).min(buf.len());
                let read = store.read_at(&side, 0, &mut buf[..n]).ok()?;
                hasher.update(b"sidecar");
                hasher.update(&buf[..read]);
            }
        }
        let size = store.size(path).ok()?;
        let n = (size as usize).min(buf.len());
        let read = store.read_at(path, 0, &mut buf[..n]).ok()?;
        hasher.update(b"shard");
        hasher.update(&size.to_le_bytes());
        hasher.update(&buf[..read]);
    }
    Some(hasher.finalize())
}

fn model_error_kind(error: &ModelError) -> ModelErrorKind {
    match error {
        ModelError::Storage(storage_api::StorageError::Device(_)) => ModelErrorKind::Device,
        ModelError::Storage(storage_api::StorageError::Unsupported) => ModelErrorKind::Unsupported,
        ModelError::Storage(storage_api::StorageError::Corrupt(_))
        | ModelError::Storage(storage_api::StorageError::BadPath) => ModelErrorKind::Corrupt,
        ModelError::Storage(storage_api::StorageError::ReadOnly) => ModelErrorKind::Unsupported,
        ModelError::BadMagic
        | ModelError::UnsupportedVersion(_)
        | ModelError::Truncated
        | ModelError::Limit(_)
        | ModelError::InvalidUtf8
        | ModelError::BadValueType(_)
        | ModelError::BadTensor(_)
        | ModelError::Split(_) => ModelErrorKind::Corrupt,
        ModelError::OutOfBudget { .. }
        | ModelError::OutOfBudgetEstimate { .. }
        | ModelError::AllocFailed { .. } => ModelErrorKind::OutOfBudget,
        ModelError::ChecksumMismatch { .. } | ModelError::BadSidecar => {
            ModelErrorKind::ChecksumMismatch
        }
        ModelError::NoFileStore => ModelErrorKind::NoDisk,
        ModelError::Unverified => ModelErrorKind::ChecksumMismatch,
        _ => ModelErrorKind::Other,
    }
}

fn map_model_error(error: ModelError) -> ModelHostError {
    let kind = model_error_kind(&error);
    ModelHostError::new(kind, error.to_string())
}

fn identity_state(identity: &ModelIdentity, integrity: &StoreIntegrity) -> IntegrityState {
    match integrity {
        StoreIntegrity::Verified { .. } => IntegrityState::Verified {
            sha256: identity.as_str().to_string(),
        },
        StoreIntegrity::Unverified { .. } => IntegrityState::Unverified {
            sha256: identity.as_str().to_string(),
        },
        StoreIntegrity::Mismatch { expected, actual } => IntegrityState::Mismatch {
            expected: expected.clone(),
            actual: actual.clone(),
        },
    }
}

/// Aggregate split fingerprint from each shard's size and actual digest.
fn split_identity(
    store: &mut dyn FileStore,
    entry: &CatalogEntry,
    integrities: &[StoreIntegrity],
) -> Result<ModelIdentity, ModelHostError> {
    let mut triples: Vec<(u32, u64, &str)> = Vec::new();
    triples.try_reserve_exact(entry.shards.len()).map_err(|_| {
        ModelHostError::new(
            ModelErrorKind::OutOfBudget,
            "out of memory reserving fingerprint table",
        )
    })?;
    for (i, (path, integrity)) in entry.shards.iter().zip(integrities).enumerate() {
        let index = u32::try_from(i + 1).map_err(|_| {
            ModelHostError::new(ModelErrorKind::Corrupt, "too many split shards")
        })?;
        let size = store
            .size(path)
            .map_err(|error| map_model_error(ModelError::from(error)))?;
        triples.push((index, size, integrity.sha256()));
    }
    let fingerprint = split_fingerprint(&triples).map_err(map_model_error)?;
    Ok(ModelIdentity::Split {
        fingerprint,
        shards: entry.shards.len(),
    })
}

fn source_kind(source: &ModelSource) -> ModelSourceKind {
    match source {
        ModelSource::Embedded { .. } => ModelSourceKind::Embedded,
        ModelSource::File { .. } => ModelSourceKind::Disk,
    }
}

fn model_id_for(entry: &CatalogEntry) -> String {
    match &entry.source {
        ModelSource::Embedded { .. } => entry.name.clone(),
        ModelSource::File { path } => path.clone(),
    }
}

fn model_path_for(entry: &CatalogEntry) -> Option<String> {
    match &entry.source {
        ModelSource::Embedded { .. } => None,
        ModelSource::File { path } => Some(path.clone()),
    }
}

fn row_from_inspect(
    entry: &CatalogEntry,
    result: Result<ModelInfo, ModelError>,
    fs: Option<FilesystemKind>,
) -> TuiModelEntry {
    let (arch, quant, supported, note) = match result {
        Ok(info) => (
            info.arch,
            info.quant,
            info.supported,
            info.unsupported_reason.map(String::from),
        ),
        Err(error) => (None, String::from("?"), false, Some(error.to_string())),
    };
    TuiModelEntry {
        id: entry.id,
        model_id: model_id_for(entry),
        name: entry.name.clone(),
        path: model_path_for(entry),
        arch,
        quant,
        size: entry.size,
        fs,
        shard_count: entry.shard_count.max(1),
        source: source_kind(&entry.source),
        integrity: IntegrityState::Unchecked,
        supported,
        note,
    }
}

fn estimate_error_text(error: EstimateError) -> String {
    match error {
        EstimateError::Missing(key) => format!("missing metadata: {}", key),
        EstimateError::InvalidConfig(key) => format!("invalid geometry: {}", key),
        EstimateError::Overflow => String::from("size overflow"),
    }
}

fn detail_from_inspect(
    entry: &CatalogEntry,
    info: &ModelInfo,
    fs: Option<FilesystemKind>,
    estimate: Option<MemoryEstimateView>,
    estimate_error: Option<String>,
) -> ModelDetails {
    ModelDetails {
        id: entry.id,
        model_id: model_id_for(entry),
        name: entry.name.clone(),
        path: model_path_for(entry),
        source: source_kind(&entry.source),
        fs,
        shard_count: entry.shard_count.max(1),
        size: entry.size,
        gguf_version: info.gguf_version,
        arch: info.arch.clone(),
        quant: info.quant.clone(),
        file_type: info.file_type,
        params: info.params,
        context_len: info.context_len,
        embedding: info.embedding,
        layers: info.layers,
        vocab: info.vocab,
        tokenizer: info.tokenizer.clone(),
        tensor_count: info.tensor_count,
        kv_count: info.kv_count,
        data_offset: info.data_offset,
        supported: info.supported,
        unsupported_reason: info.unsupported_reason.map(String::from),
        integrity: Some(IntegrityState::Unchecked),
        estimate,
        estimate_error,
    }
}

/// Bytes backing a loaded model: embedded static data or owned shard buffers.
enum ModelBytes {
    Embedded(&'static [u8]),
    Owned(LoadedShards),
}

/// Self-referential owner for a loaded model: keeps the backing bytes and the
/// borrowed `Model<'static>` views together on the heap and drops the model
/// (norms/layer descriptors) before the bytes. The engine and benchmark
/// runner reference the model while this owner stays alive in the App.
struct PinnedModel {
    // Declaration order matters: `model` drops before `bytes`.
    model: Option<Model<'static>>,
    bytes: ModelBytes,
}

impl PinnedModel {
    fn new(bytes: ModelBytes) -> Box<Self> {
        Box::new(Self { model: None, bytes })
    }

    /// 'static slices into the owned buffers. Sound because the buffers are
    /// never resized/reallocated and the boxed owner outlives every reference
    /// handed out (dropped after engine/bench in `App`). The slice table is
    /// allocated fallibly; the single `Box<PinnedModel>` itself remains an
    /// accepted OOM residual (no stable fallible Box constructor on this
    /// toolchain, documented in the unsafe inventory/review).
    fn byte_slices(&self) -> Result<Vec<&'static [u8]>, ModelHostError> {
        let count = match &self.bytes {
            ModelBytes::Embedded(_) => 1,
            ModelBytes::Owned(shards) => shards.shards().len(),
        };
        let mut out: Vec<&'static [u8]> = Vec::new();
        out.try_reserve(count).map_err(|_| {
            ModelHostError::new(
                ModelErrorKind::OutOfBudget,
                "out of memory reserving shard slice table",
            )
        })?;
        match &self.bytes {
            ModelBytes::Embedded(bytes) => out.push(*bytes),
            ModelBytes::Owned(shards) => {
                for shard in shards.shards() {
                    let bytes = shard.bytes();
                    // SAFETY: `shard.bytes()` points into a Vec<u8> owned by
                    // this pinned owner; it is never resized or freed until
                    // the owner is dropped after all model references.
                    out.push(unsafe { core::slice::from_raw_parts(bytes.as_ptr(), bytes.len()) });
                }
            }
        }
        Ok(out)
    }

    fn set_model(&mut self, model: Model<'static>) {
        self.model = Some(model);
    }

    fn model_ref(&self) -> Option<&'static Model<'static>> {
        let model = self.model.as_ref()?;
        // SAFETY: the Model lives inside this heap-pinned box. Its lifetime is
        // tied to the owner that SelectedModel/App keep alive alongside (and
        // dropped after) the engine and benchmark runner.
        Some(unsafe { &*(model as *const Model<'static>) })
    }
}

/// Allocation sizes (file bytes plus model-store alignment slack) for each
/// contiguous shard buffer the model loader will allocate for `entry`.
fn shard_allocation_sizes(
    store: &mut dyn FileStore,
    entry: &CatalogEntry,
) -> Result<Vec<u64>, ModelError> {
    if entry.shards.is_empty() {
        return Err(ModelError::Split("no_shards"));
    }
    let slack = model_store::ALIGN as u64 - 1;
    let mut sizes = Vec::new();
    sizes
        .try_reserve_exact(entry.shards.len())
        .map_err(|_| ModelError::AllocFailed {
            needed: (entry.shards.len() as u64)
                .saturating_mul(core::mem::size_of::<u64>() as u64),
        })?;
    for path in &entry.shards {
        let size = store.size(path)?;
        let needed = size
            .checked_add(slack)
            .ok_or(ModelError::AllocFailed { needed: u64::MAX })?;
        sizes.push(needed);
    }
    Ok(sizes)
}

impl KernelModelHost {
    fn build_catalog(&self) -> ModelCatalog {
        let mut catalog = ModelCatalog::new();
        if let Some(embedded) = self.embedded {
            catalog.add_embedded(embedded);
        }
        catalog
    }

    fn memory_budget(&self) -> MemoryBudget {
        let mut breakdown = MemoryBreakdown::default();
        MemorySource::fill_memory(&self.memory, &mut breakdown);
        MemoryBudget::new(
            breakdown.heap_free_bytes.unwrap_or(0),
            TUI_INFERENCE_RESERVE,
        )
    }

    fn estimate_view(&self, info: &ModelInfo) -> Result<MemoryEstimateView, String> {
        let context_len = match info.context_len {
            Some(max) => max.min(2048) as usize,
            None => 2048,
        }
        .max(1);
        let runtime = RuntimeConfig::new(context_len, TUI_INFERENCE_RESERVE);
        let available = self.memory_budget().available;
        let est = estimate(info, &runtime).map_err(estimate_error_text)?;
        Ok(MemoryEstimateView {
            weights: est.weights,
            kv_cache: est.kv_cache,
            runtime_buffers: est.runtime_buffers,
            tokenizer: est.tokenizer,
            temporary: est.temporary,
            platform_reserve: est.platform_reserve,
            total: est.total,
            storage: est.storage,
            context_len,
            available,
            fits: est.total <= available,
        })
    }

    /// Reuses a previous header-only inspection when the catalogue entry
    /// (path, size, shard set, filesystem) is unchanged. A model replaced on
    /// disk with a different size/shard set is re-inspected.
    fn cached_inspection(
        &self,
        entry: &CatalogEntry,
        fs: Option<FilesystemKind>,
        token: Option<[u8; 32]>,
    ) -> Option<Result<ModelInfo, ModelError>> {
        // Disk entries without a token are always re-inspected.
        if fs.is_some() && token.is_none() {
            return None;
        }
        self.inspect_cache
            .iter()
            .find(|cached| {
                cached.fs == fs
                    && cached.token == token
                    && cached.entry.size == entry.size
                    && cached.entry.shard_count == entry.shard_count
                    && cached.entry.shards == entry.shards
                    && model_id_for(&cached.entry) == model_id_for(entry)
            })
            .map(|cached| cached.result.clone())
    }

    fn build_selected(
        &mut self,
        entry: &CatalogEntry,
        bytes: ModelBytes,
        integrity: IntegrityState,
        sha256: String,
        start_ns: u64,
        config: &SelectConfig,
    ) -> Result<SelectedModel, ModelHostError> {
        let mut bytes = bytes;
        // Phase 20 B2 / G4b: interleave Q4_0 and Q8_0 weights of disk models
        // in place (`sha256` above was taken from the file bytes before this).
        let proofs = match &mut bytes {
            ModelBytes::Embedded(_) => None,
            ModelBytes::Owned(shards) => {
                let mut views: Vec<&mut [u8]> = Vec::new();
                views.try_reserve_exact(shards.shards().len()).map_err(|_| {
                    ModelHostError::new(
                        ModelErrorKind::OutOfBudget,
                        "out of memory reserving repack shard table",
                    )
                })?;
                for shard in shards.shards_mut() {
                    views.push(shard.bytes_mut());
                }
                crate::model_store::repack_buffers(self.repack, true, &self.clock, &mut views)
                    .map_err(|e| ModelHostError::new(ModelErrorKind::Corrupt, e))?
            }
        };
        let mut owner = PinnedModel::new(bytes);
        let shard_slices = owner.byte_slices()?;
        let gguf = Gguf::parse_shards(&shard_slices, &Limits::default()).map_err(|e| {
            ModelHostError::new(ModelErrorKind::Corrupt, format!("gguf parse {:?}", e))
        })?;
        let chat_template: Option<String> = match gguf.get("tokenizer.chat_template") {
            Some(MetaValue::Str(s)) => Some(String::from(s)),
            _ => None,
        };
        let model_arch = match gguf.get("general.architecture") {
            Some(MetaValue::Str(s)) => String::from(s),
            _ => String::from("llama"),
        };
        let quant_label = detect_quantization(&gguf);
        let tokenizer = Tokenizer::from_gguf(&gguf).map_err(|e| {
            ModelHostError::new(ModelErrorKind::Corrupt, format!("tokenizer {:?}", e))
        })?;
        let bench_tokenizer = Tokenizer::from_gguf(&gguf).map_err(|e| {
            ModelHostError::new(ModelErrorKind::Corrupt, format!("bench tokenizer {:?}", e))
        })?;
        let mut model = Model::load(&gguf).map_err(|e| {
            ModelHostError::new(ModelErrorKind::Corrupt, format!("model load {:?}", e))
        })?;
        if let Some(proofs) = &proofs {
            if let Some(p) = &proofs.q4_0x4 {
                model.adopt_q4_0x4(p).map_err(|e| {
                    ModelHostError::new(ModelErrorKind::Corrupt, format!("repack adopt {:?}", e))
                })?;
            }
            if let Some(p) = &proofs.q8_0x4 {
                model.adopt_q8_0x4(p).map_err(|e| {
                    ModelHostError::new(ModelErrorKind::Corrupt, format!("repack adopt {:?}", e))
                })?;
            }
        }
        let model_load_ns = self.clock.now_ns().saturating_sub(start_ns);
        // Drop metadata/temporary buffers before creating the session so the
        // heap's small free extents coalesce instead of fragmenting.
        drop(gguf);
        drop(shard_slices);
        owner.set_model(model);
        let Some(model) = owner.model_ref() else {
            return Err(ModelHostError::new(
                ModelErrorKind::Other,
                "model owner missing",
            ));
        };
        // `Model::load` dispatches on the architecture (llama or qwen35) and
        // exposes the shared geometry view in `model.config`.
        let max_seq_len = model.config.max_seq_len.max(1);
        let context_len = config.context_len.clamp(32, 512).min(max_seq_len).max(1);
        let max_new_tokens = config.max_new_tokens.clamp(1, context_len);
        let session_opts = SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len,
            max_bytes: 512 * 1024 * 1024,
        };
        // KV/session admission gate (Phase 20 D1, contract 8): plan every
        // contiguous session buffer without allocating and admit each one
        // against the heap's largest free block and the memory budget before
        // the engine allocates any session state.
        let plan = match Session::plan(model, &session_opts) {
            Ok(plan) => plan,
            Err(error) => {
                let kind = match error {
                    inference_core::InferenceError::OutOfMemoryBudget { .. } => {
                        ModelErrorKind::OutOfBudget
                    }
                    _ => ModelErrorKind::Corrupt,
                };
                return Err(ModelHostError::new(
                    kind,
                    format!("session plan: {:?}", error),
                ));
            }
        };
        let mut plan_sizes: Vec<u64> = Vec::new();
        plan_sizes
            .try_reserve_exact(plan.buffers().len())
            .map_err(|_| {
                ModelHostError::new(ModelErrorKind::OutOfBudget, "out of memory reserving session plan sizes")
            })?;
        for buffer in plan.buffers() {
            plan_sizes.push(buffer.bytes);
        }
        let heap = crate::board::heap::stats();
        let budget_usable = self.memory_budget().usable();
        if let ContiguousAdmission::Refused {
            index,
            bytes,
            largest_free_block,
            budget_headroom,
        } = admit_contiguous(
            &plan_sizes,
            Some(budget_usable),
            Some(heap.largest_free_block),
        ) {
            self.admission_refusals = self.admission_refusals.saturating_add(1);
            let largest = largest_free_block.unwrap_or(0);
            let headroom = budget_headroom.unwrap_or(0);
            let name = plan
                .buffers()
                .get(index)
                .map(|b| b.name)
                .unwrap_or("session-buffer");
            let message = format!(
                "session buffer {} needs {} bytes but largest free block is {} bytes (budget headroom {} bytes, budget usable {} bytes; total free {} bytes is not proof of contiguous space)",
                name,
                bytes,
                largest,
                headroom,
                budget_usable,
                heap.free_bytes,
            );
            println!(
                "BMLLM: TUI MODEL admission refused buffer={} size={} largest_free_block={} budget_headroom={} refusals={}",
                name,
                bytes,
                largest,
                headroom,
                self.admission_refusals
            );
            return Err(ModelHostError::new(ModelErrorKind::OutOfBudget, message));
        }
        let backends: [&'static dyn Backend; 1] = [self.backend];
        let engine = CoreEngine::new(
            model,
            tokenizer,
            &backends,
            0,
            self.pool,
            session_opts,
            config.sampler,
            chat_template.as_deref(),
            max_new_tokens,
            self.clock,
        )
        .map_err(|e| {
            ModelHostError::new(
                ModelErrorKind::Other,
                format!("engine load: {}", e.message()),
            )
        })?
        .with_largest_free_block_fn(|| crate::board::heap::stats().largest_free_block);
        let mut bench = RealBenchRunner::new(self.info, self.bench_clock, self.pool)
            .with_memory_budget(512 * 1024 * 1024)
            .with_thermal_policy(self.thermal_policy);
        if let Some(sensor) = self.thermal {
            bench = bench.with_thermal(sensor);
        }
        if let Some(freq) = self.frequency {
            bench = bench.with_frequency(freq);
        }
        bench.add_backend(self.backend);
        bench.add_model(BenchModel {
            name: entry.name.clone(),
            model,
            tokenizer: bench_tokenizer,
            model_sha256: sha256.clone(),
            model_arch,
            quantization: quant_label.clone(),
            model_load_ns: Some(model_load_ns),
        });
        // SAFETY: `CoreEngine` and `RealBenchRunner` hold references into the
        // `Model` stored in the heap-pinned `Box<PinnedModel>` (`owner`). Its
        // bytes are never resized/reallocated while the slot lives, and
        // `ModelSlot` keeps the owner alongside engine/bench and drops
        // engine, then bench, then owner.
        let slot = unsafe {
            ModelSlot::with_owner(Box::new(engine), Some(Box::new(bench)), owner)
        };
        Ok(SelectedModel::new(
            model_id_for(entry),
            entry.name.clone(),
            quant_label.to_ascii_uppercase(),
            sha256,
            source_kind(&entry.source),
            Some(integrity),
            slot,
        ))
    }
}

impl ModelHost for KernelModelHost {
    fn list(&mut self) -> Result<ModelListing, ModelHostError> {
        let mut catalog = self.build_catalog();
        let mut entries: Vec<TuiModelEntry> = Vec::new();
        let mut disk_available = false;
        let mut disk_error: Option<ModelHostError> = None;
        let mut filesystem: Option<FilesystemKind> = None;
        let mut cache: Vec<InspectedEntry> = Vec::new();
        let mounted = with_model_disk(self.dtb, |store, fs| {
            filesystem = fs;
            if let Err(error) = catalog.discover(store) {
                disk_error = Some(map_model_error(error));
                return;
            }
            disk_available = true;
            let total = catalog.entries().len();
            for id in 0..total {
                let entry = catalog.entries()[id].clone();
                let token = match &entry.source {
                    ModelSource::File { .. } => content_token(&mut *store, &entry),
                    _ => None,
                };
                let result = self.cached_inspection(&entry, fs, token).unwrap_or_else(|| {
                    catalog.inspect(id, Some(&mut *store), &InspectLimits::default())
                });
                cache.push(InspectedEntry {
                    entry: entry.clone(),
                    fs,
                    token,
                    result: result.clone(),
                });
                entries.push(row_from_inspect(&entry, result, fs));
            }
        });
        match mounted {
            Ok(()) => {
                if let Some(error) = disk_error {
                    return Err(error);
                }
            }
            Err(ModelDiskError::Mount(error)) => return Err(error),
            Err(ModelDiskError::NoDisk(reason)) => {
                filesystem = None;
                if !self.reported_no_disk {
                    self.reported_no_disk = true;
                    println!("BMLLM: TUI model disk unavailable: {}", reason);
                }
                let fallback = self.build_catalog();
                let total = fallback.entries().len();
                for id in 0..total {
                    let entry = fallback.entries()[id].clone();
                    let result = self
                        .cached_inspection(&entry, None, None)
                        .unwrap_or_else(|| fallback.inspect(id, None, &InspectLimits::default()));
                    cache.push(InspectedEntry {
                        entry: entry.clone(),
                        fs: None,
                        token: None,
                        result: result.clone(),
                    });
                    entries.push(row_from_inspect(&entry, result, None));
                }
            }
        }
        self.inspect_cache = cache;
        let note = if disk_available {
            None
        } else if entries.is_empty() {
            Some(String::from(
                "no storage: disk unavailable and no embedded model",
            ))
        } else {
            Some(String::from(
                "no storage: disk unavailable (embedded fallback only)",
            ))
        };
        Ok(ModelListing {
            entries,
            disk_available,
            filesystem,
            note,
        })
    }

    fn inspect(&mut self, id: usize) -> Result<ModelDetails, ModelHostError> {
        // Fast path: detail view for a catalogue entry already inspected by
        // the last `list()` call. Re-reading the header here made the tap
        // handler block the event loop for several seconds on QEMU/FAT.
        if let Some(cached) = self.inspect_cache.iter().find(|c| c.entry.id == id) {
            return match &cached.result {
                Ok(info) => {
                    let (est, est_err) = match self.estimate_view(info) {
                        Ok(view) => (Some(view), None),
                        Err(reason) => (None, Some(reason)),
                    };
                    Ok(detail_from_inspect(
                        &cached.entry,
                        info,
                        cached.fs,
                        est,
                        est_err,
                    ))
                }
                Err(error) => Err(map_model_error(error.clone())),
            };
        }
        let mut catalog = self.build_catalog();
        let mut outcome: Option<Result<ModelDetails, ModelHostError>> = None;
        let mounted = with_model_disk(self.dtb, |store, fs| {
            if let Err(error) = catalog.discover(store) {
                outcome = Some(Err(map_model_error(error)));
                return;
            }
            let entry = match catalog.get(id) {
                Ok(entry) => entry.clone(),
                Err(error) => {
                    outcome = Some(Err(map_model_error(error)));
                    return;
                }
            };
            let result = catalog.inspect(id, Some(&mut *store), &InspectLimits::default());
            outcome = Some(match result {
                Ok(info) => {
                    let (est, est_err) = match self.estimate_view(&info) {
                        Ok(view) => (Some(view), None),
                        Err(reason) => (None, Some(reason)),
                    };
                    Ok(detail_from_inspect(&entry, &info, fs, est, est_err))
                }
                Err(error) => Err(map_model_error(error)),
            });
        });
        match mounted {
            Ok(()) => outcome.unwrap_or_else(|| {
                Err(ModelHostError::new(
                    ModelErrorKind::Other,
                    "inspect produced no result",
                ))
            }),
            Err(ModelDiskError::Mount(error)) => Err(error),
            Err(ModelDiskError::NoDisk(_)) => {
                let fallback = self.build_catalog();
                let entry = match fallback.get(id) {
                    Ok(entry) => entry.clone(),
                    Err(_) => {
                        return Err(ModelHostError::new(
                            ModelErrorKind::NoDisk,
                            "disk model detail requires storage",
                        ))
                    }
                };
                fallback
                    .inspect(id, None, &InspectLimits::default())
                    .map(|info| {
                        let (est, est_err) = match self.estimate_view(&info) {
                            Ok(view) => (Some(view), None),
                            Err(reason) => (None, Some(reason)),
                        };
                        detail_from_inspect(&entry, &info, None, est, est_err)
                    })
                    .map_err(map_model_error)
            }
        }
    }

    fn verify(&mut self, id: usize) -> Result<IntegrityState, ModelHostError> {
        let mut catalog = self.build_catalog();
        let mut outcome: Option<Result<IntegrityState, ModelHostError>> = None;
        let mounted = with_model_disk(self.dtb, |store, _fs| {
            if let Err(error) = catalog.discover(store) {
                outcome = Some(Err(map_model_error(error)));
                return;
            }
            outcome = Some(
                catalog
                    .verify_identity_sha256(id, Some(&mut *store))
                    .map(|(identity, integrity)| identity_state(&identity, &integrity))
                    .map_err(map_model_error),
            );
        });
        match mounted {
            Ok(()) => outcome.unwrap_or_else(|| {
                Err(ModelHostError::new(
                    ModelErrorKind::Other,
                    "verify produced no result",
                ))
            }),
            Err(ModelDiskError::Mount(error)) => Err(error),
            Err(ModelDiskError::NoDisk(_)) => {
                let fallback = self.build_catalog();
                if fallback.get(id).is_err() {
                    return Err(ModelHostError::new(
                        ModelErrorKind::NoDisk,
                        "disk model verify requires storage",
                    ));
                }
                fallback
                    .verify_identity_sha256(id, None)
                    .map(|(identity, integrity)| identity_state(&identity, &integrity))
                    .map_err(map_model_error)
            }
        }
    }

    fn select(
        &mut self,
        id: usize,
        config: &SelectConfig,
    ) -> Result<SelectedModel, ModelHostError> {
        let start_ns = self.clock.now_ns();
        let budget = self.memory_budget();
        let mut loaded_disk = false;
        let mut loaded_bytes = 0u64;
        let mut outcome: Result<SelectedModel, ModelHostError> = Err(ModelHostError::new(
            ModelErrorKind::NoDisk,
            "disk model load requires storage",
        ));
        let mounted = with_model_disk(self.dtb, |store, _fs| {
            let mut catalog = self.build_catalog();
            if let Err(error) = catalog.discover(store) {
                outcome = Err(map_model_error(error));
                return;
            }
            let entry = match catalog.get(id) {
                Ok(entry) => entry.clone(),
                Err(error) => {
                    outcome = Err(map_model_error(error));
                    return;
                }
            };
            // Header-only estimator gate: refuse an over-budget model before
            // reading tensor bytes.
            let info = match catalog.inspect(id, Some(&mut *store), &InspectLimits::default()) {
                Ok(info) => info,
                Err(error) => {
                    outcome = Err(map_model_error(error));
                    return;
                }
            };
            match self.estimate_view(&info) {
                Ok(view) if !view.fits => {
                    outcome = Err(ModelHostError::new(
                        ModelErrorKind::OutOfBudget,
                        format!(
                            "estimated memory {} bytes (weights {}, kv {}, runtime {}, tokenizer {}, temporary {}, reserve {}) exceeds {} available (context {})",
                            view.total,
                            view.weights,
                            view.kv_cache,
                            view.runtime_buffers,
                            view.tokenizer,
                            view.temporary,
                            view.platform_reserve,
                            view.available,
                            view.context_len
                        ),
                    ));
                    return;
                }
                Ok(_) => {}
                Err(reason) => {
                    outcome = Err(ModelHostError::new(
                        ModelErrorKind::Corrupt,
                        format!("memory estimate: {}", reason),
                    ));
                    return;
                }
            }
            match &entry.source {
                ModelSource::Embedded { bytes } => {
                    let bytes: &'static [u8] = bytes;
                    loaded_bytes = entry.size;
                    let integrity = match model_store::verify_bytes(bytes, None) {
                        Ok(integrity) => integrity,
                        Err(error) => {
                            outcome = Err(map_model_error(error));
                            return;
                        }
                    };
                    let identity = ModelIdentity::Single {
                        sha256: integrity.sha256().to_string(),
                    };
                    let state = identity_state(&identity, &integrity);
                    let sha256 = identity.as_str().to_string();
                    outcome = self.build_selected(
                        &entry,
                        ModelBytes::Embedded(bytes),
                        state,
                        sha256,
                        start_ns,
                        config,
                    );
                }
                ModelSource::File { path } => {
                    if let Some(reason) = entry.split_error {
                        outcome = Err(map_model_error(ModelError::Split(reason)));
                        return;
                    }
                    loaded_disk = true;
                    loaded_bytes = entry.size;
                    let is_split = entry.shard_count > 1
                        || entry.shards.len() > 1
                        || model_format::parse_shard_file_name(path).is_some();
                    // Contiguous-allocation admission gate: check each shard
                    // buffer against the existing budget and the largest
                    // contiguous heap extent before loading any shard bytes.
                    let shard_sizes = match shard_allocation_sizes(&mut *store, &entry) {
                        Ok(sizes) => sizes,
                        Err(error) => {
                            outcome = Err(map_model_error(error));
                            return;
                        }
                    };
                    let heap = crate::board::heap::stats();
                    let budget_usable = budget.usable();
                    if let ContiguousAdmission::Refused {
                        index,
                        bytes,
                        largest_free_block,
                        budget_headroom,
                    } = admit_contiguous(
                        &shard_sizes,
                        Some(budget_usable),
                        Some(heap.largest_free_block),
                    ) {
                        self.admission_refusals = self.admission_refusals.saturating_add(1);
                        let largest = largest_free_block.unwrap_or(0);
                        let headroom = budget_headroom.unwrap_or(0);
                        let message = format!(
                            "shard {} of {} needs {} bytes but largest free block is {} bytes (budget headroom {} bytes, budget usable {} bytes; total free {} bytes is not proof of contiguous space)",
                            index + 1,
                            shard_sizes.len(),
                            bytes,
                            largest,
                            headroom,
                            budget_usable,
                            heap.free_bytes,
                        );
                        println!(
                            "BMLLM: TUI MODEL admission refused shard={} size={} largest_free_block={} budget_headroom={} refusals={}",
                            index + 1,
                            bytes,
                            largest,
                            headroom,
                            self.admission_refusals
                        );
                        outcome =
                            Err(ModelHostError::new(ModelErrorKind::OutOfBudget, message));
                        return;
                    }
                    if is_split {
                        match catalog.load_shards(id, &mut *store, budget) {
                            Ok((shards, integrities)) => {
                                // Weakest shard wins (Mismatch > Unverified >
                                // Verified), matching ModelCatalog::verify_sha256
                                // (P18-R-13): one unverified shard means the
                                // model is not shown as verified.
                                let all = integrities.as_deref().unwrap_or(&[]);
                                let weakest = all
                                    .iter()
                                    .find(|i| matches!(i, StoreIntegrity::Mismatch { .. }))
                                    .or_else(|| {
                                        all.iter().find(|i| {
                                            matches!(i, StoreIntegrity::Unverified { .. })
                                        })
                                    })
                                    .or_else(|| all.first());
                                let identity = match split_identity(&mut *store, &entry, all) {
                                    Ok(identity) => identity,
                                    Err(error) => {
                                        outcome = Err(error);
                                        return;
                                    }
                                };
                                let state = match weakest {
                                    Some(integrity) => identity_state(&identity, integrity),
                                    None => IntegrityState::Unverified {
                                        sha256: identity.as_str().to_string(),
                                    },
                                };
                                let sha256 = identity.as_str().to_string();
                                outcome = self.build_selected(
                                    &entry,
                                    ModelBytes::Owned(shards),
                                    state,
                                    sha256,
                                    start_ns,
                                    config,
                                );
                            }
                            Err(error) => outcome = Err(map_model_error(error)),
                        }
                    } else {
                        match catalog.load(id, Some(&mut *store), budget) {
                            Ok((loaded, integrity)) => {
                                let (identity, state) = match integrity.as_ref() {
                                    Some(value) => {
                                        let identity = ModelIdentity::Single {
                                            sha256: value.sha256().to_string(),
                                        };
                                        let state = identity_state(&identity, value);
                                        (identity, state)
                                    }
                                    None => {
                                        let identity = ModelIdentity::Single {
                                            sha256: String::new(),
                                        };
                                        let state = IntegrityState::Unverified {
                                            sha256: String::new(),
                                        };
                                        (identity, state)
                                    }
                                };
                                let sha256 = identity.as_str().to_string();
                                outcome = self.build_selected(
                                    &entry,
                                    ModelBytes::Owned(LoadedShards::from_single(loaded)),
                                    state,
                                    sha256,
                                    start_ns,
                                    config,
                                );
                            }
                            Err(error) => outcome = Err(map_model_error(error)),
                        }
                    }
                }
            }
        });
        let result: Result<SelectedModel, ModelHostError> = match mounted {
            Ok(()) => outcome,
            Err(ModelDiskError::Mount(error)) => Err(error),
            Err(ModelDiskError::NoDisk(reason)) => {
                let fallback = self.build_catalog();
                if let Ok(entry) = fallback.get(id).cloned() {
                    match &entry.source {
                        ModelSource::Embedded { bytes } => {
                            let bytes: &'static [u8] = bytes;
                            model_store::verify_bytes(bytes, None)
                                .map_err(map_model_error)
                                .and_then(|integrity| {
                                    let identity = ModelIdentity::Single {
                                        sha256: integrity.sha256().to_string(),
                                    };
                                    let state = identity_state(&identity, &integrity);
                                    let sha256 = identity.as_str().to_string();
                                    loaded_bytes = entry.size;
                                    self.build_selected(
                                        &entry,
                                        ModelBytes::Embedded(bytes),
                                        state,
                                        sha256,
                                        start_ns,
                                        config,
                                    )
                                })
                        }
                        ModelSource::File { .. } => {
                            if !self.reported_no_disk {
                                self.reported_no_disk = true;
                                println!("BMLLM: TUI model disk unavailable: {}", reason);
                            }
                            Err(ModelHostError::new(
                                ModelErrorKind::NoDisk,
                                "disk unavailable",
                            ))
                        }
                    }
                } else {
                    Err(ModelHostError::new(
                        ModelErrorKind::NoDisk,
                        "disk unavailable",
                    ))
                }
            }
        };
        if result.is_ok() {
            let select_ns = self.clock.now_ns().saturating_sub(start_ns);
            // Audit P20-A-06: the TUI select span covers mount, read,
            // verify and model build together; record it only as the load
            // total. Storage rate, mount and discovery stay unrecorded (null)
            // because this span does not measure them separately.
            let _ = loaded_disk;
            self.profiler.record_model_load(loaded_bytes, select_ns);
            self.profiler.record_peak_heap(crate::ALLOC.peak_bytes());
            self.profiler
                .record_alloc_failures(crate::ALLOC.alloc_failures());
        }
        result
    }

    fn profile_snapshot(&mut self) -> telemetry::ProfileSnapshot {
        self.profiler.record_peak_heap(crate::ALLOC.peak_bytes());
        self.profiler
            .record_alloc_failures(crate::ALLOC.alloc_failures());
        self.profiler.snapshot()
    }
}

fn kernel_heap_free(memory: &QemuMemorySource) -> Option<u64> {
    let mut breakdown = MemoryBreakdown::default();
    MemorySource::fill_memory(memory, &mut breakdown);
    breakdown.heap_free_bytes
}

/// QEMU/host lifecycle self-test (`bmllm.tui_model_switch_test=N`): load and
/// drop a model N times through the real catalogue host and assert heap live
/// bytes return exactly to baseline (plus bounded free-list drift), proving
/// the owned model slot drops previous bytes, Model norms and session/KV on
/// every switch.
fn run_model_switch_selftest(host: &mut KernelModelHost, iterations: usize) -> bool {
    let listing = match host.list() {
        Ok(listing) => listing,
        Err(error) => {
            println!(
                "BMLLM: TUI MODEL_SWITCH_TEST FAIL list error={}",
                error.ui_message()
            );
            return false;
        }
    };
    // Only cycle models this engine can run; list the rest so a catalogue
    // that marks an unloadable model as supported is visible in the log.
    let mut loadable = Vec::new();
    for entry in &listing.entries {
        println!(
            "BMLLM: TUI MODEL_SWITCH_TEST entry id={} name={} arch={} supported={}",
            entry.id,
            entry.name,
            entry.arch.as_deref().unwrap_or("-"),
            entry.supported
        );
        if entry.supported {
            loadable.push(entry);
        }
    }
    if loadable.is_empty() || iterations == 0 {
        println!(
            "BMLLM: TUI MODEL_SWITCH_TEST FAIL loadable=0 iterations={}",
            iterations
        );
        return false;
    }
    // Allocated before the baselines so it is part of them.
    let mut history: Vec<u64> = Vec::with_capacity(iterations);
    let Some(baseline) = kernel_heap_free(&host.memory) else {
        println!("BMLLM: TUI MODEL_SWITCH_TEST FAIL no heap stats");
        return false;
    };
    let baseline_live = crate::ALLOC.live_bytes();
    // CountingAlloc live bytes is the authoritative leak check; heap_lost
    // must stay 0. Free bytes: the small-object arenas cost a one-time,
    // bounded amount (arena tails smaller than one chunk) while the first
    // pass through the models warms them up, so (a) the total drift from the
    // boot baseline is bounded and (b) after the first full pass, every
    // cycle must return to the free value of the same model one pass earlier
    // (steady state: any per-cycle leak fails here).
    let warmup_slack: i128 = 1 << 20;
    let steady_slack: i128 = 4096;

    let config = SelectConfig {
        context_len: 64,
        max_new_tokens: 8,
        workers: 1,
        backend: 0,
        sampler: SamplerConfig::GREEDY,
    };
    let mut ok = true;
    for i in 0..iterations {
        let entry = loadable[i % loadable.len()];
        match host.select(entry.id, &config) {
            Ok(selected) => {
                drop(selected);
                let Some(free) = kernel_heap_free(&host.memory) else {
                    println!(
                        "BMLLM: TUI MODEL_SWITCH_TEST FAIL iter={} no heap stats",
                        i + 1
                    );
                    return false;
                };
                let live = crate::ALLOC.live_bytes();
                let free_delta = free as i128 - baseline as i128;
                let lost = crate::board::heap::stats().lost_bytes;
                println!(
                    "BMLLM: TUI MODEL_SWITCH_TEST iter={} model={} free={} baseline={} free_delta={} live={} live_baseline={} heap_lost={}",
                    i + 1,
                    entry.name,
                    free,
                    baseline,
                    free_delta,
                    live,
                    baseline_live,
                    lost
                );
                let steady_drift = if i >= loadable.len() {
                    free as i128 - history[i - loadable.len()] as i128
                } else {
                    0
                };
                history.push(free);
                if live != baseline_live
                    || free_delta.abs() > warmup_slack
                    || steady_drift.abs() > steady_slack
                    || lost != 0
                {
                    println!(
                        "BMLLM: TUI MODEL_SWITCH_TEST iter={} drift={} (steady limit {}, warmup limit {})",
                        i + 1,
                        steady_drift,
                        steady_slack,
                        warmup_slack
                    );
                    ok = false;
                }
            }
            Err(error) => {
                println!(
                    "BMLLM: TUI MODEL_SWITCH_TEST FAIL iter={} error={}",
                    i + 1,
                    error.ui_message()
                );
                return false;
            }
        }
    }
    let final_free = kernel_heap_free(&host.memory).unwrap_or(0);
    let final_live = crate::ALLOC.live_bytes();
    let free_delta = final_free as i128 - baseline as i128;
    let final_lost = crate::board::heap::stats().lost_bytes;
    let passed =
        ok && final_live == baseline_live && free_delta.abs() <= warmup_slack && final_lost == 0;
    println!(
        "BMLLM: TUI MODEL_SWITCH_TEST summary iterations={} entries={} admission_refusals={} free_baseline={} free_final={} free_delta={} live_baseline={} live_final={} heap_lost={} ok={}",
        iterations,
        loadable.len(),
        host.admission_refusals,
        baseline,
        final_free,
        free_delta,
        baseline_live,
        final_live,
        final_lost,
        passed
    );
    passed
}

/// Configures ramfb from the DTB fw_cfg node and runs the TUI event loop.
/// Returns false after printing `BMLLM: TUI FAIL` on setup errors.
pub fn run(platform: &mut KernelPlatform) -> bool {
    let thermal_policy = policy_for_bootargs(platform.bootargs());
    println!(
        "BMLLM: TUI thermal allow_bounded_no_sensor={}",
        thermal_policy.no_sensor.is_allowed()
    );
    #[cfg(feature = "alioth")]
    println!("BMLLM: mode=tui framebuffer=alioth input=usb-serial-diagnostic+ft3658u");
    #[cfg(not(feature = "alioth"))]
    println!("BMLLM: mode=tui input=virtio-input keyboard+tablet (Agent C driver)");
    #[cfg(feature = "alioth")]
    let (fb_width, fb_height) = platform
        .framebuffer
        .as_ref()
        .map(|f| (f.info.width, f.info.height))
        .unwrap_or((crate::board::FB_WIDTH, crate::board::FB_HEIGHT));
    #[cfg(not(feature = "alioth"))]
    let (fb_width, fb_height) =
        parse_fb_size(platform.bootargs()).unwrap_or((DEFAULT_FB_WIDTH, DEFAULT_FB_HEIGHT));
    let Some(fb_stride) = fb_width.checked_mul(4) else {
        println!("BMLLM: TUI FAIL: bad framebuffer width");
        return false;
    };
    let Some(fb_size) = (fb_stride as usize).checked_mul(fb_height as usize) else {
        println!("BMLLM: TUI FAIL: bad framebuffer size");
        return false;
    };
    println!("BMLLM: TUI fb-config {}x{}", fb_width, fb_height);
    let dtb = platform.dtb_slice();
    let clock = platform.clock;
    let info = platform.info;
    let thermal = platform.thermal;
    let frequency = platform.frequency;
    let memory = platform.memory;
    let embedded = platform.model_store();
    let backend: &'static dyn Backend = Box::leak(Box::new(Aarch64::new(info.cpu_features)));
    let backend_name = String::from(backend.name());
    let pool: &'static dyn WorkerPool = Box::leak(Box::new(platform.workers));
    let bench_clock: &'static dyn Clock = Box::leak(Box::new(clock));
    let mut store_host = KernelStoreHost {
        dtb,
        reported_unavailable: false,
        reported_read_only: false,
    };
    let persisted_selection = tui::storage::load_model_selection_with(&mut store_host);
    let mut model_host = KernelModelHost {
        dtb,
        embedded,
        backend,
        pool,
        clock,
        bench_clock,
        info,
        thermal,
        frequency,
        memory,
        thermal_policy,
        reported_no_disk: false,
        repack: crate::model_store::repack_enabled(platform),
        admission_refusals: 0,
        profiler: Profiler::new(crate::infer::profiling_enabled(platform)),
        inspect_cache: Vec::new(),
    };
    if let Some(iterations) = platform
        .bootargs()
        .and_then(|args| {
            args.split_whitespace()
                .find_map(|arg| arg.strip_prefix("bmllm.tui_model_switch_test="))
        })
        .and_then(|value| value.parse::<usize>().ok())
    {
        let ok = run_model_switch_selftest(&mut model_host, iterations);
        println!(
            "BMLLM: TUI MODEL_SWITCH_TEST {}",
            if ok { "PASS" } else { "FAIL" }
        );
        return ok;
    }
    let boot_cfg = SelectConfig {
        context_len: 512,
        max_new_tokens: 64,
        workers: pool.workers().max(1),
        backend: 0,
        sampler: SamplerConfig::GREEDY,
    };
    let bootarg_model = platform
        .bootargs()
        .and_then(|args| {
            args.split_whitespace()
                .find_map(|arg| arg.strip_prefix("bmllm.model="))
        })
        .map(String::from);
    let mut selected: Option<SelectedModel> = None;
    let mut selection_via = "fallback";
    let mut boot_failure: Option<String> = None;
    let listing = match model_host.list() {
        Ok(listing) => Some(listing),
        Err(error) => {
            boot_failure = Some(format!("model catalogue: {}", error.ui_message()));
            None
        }
    };
    if let Some(listing) = listing.as_ref() {
        if let Some(arg) = bootarg_model.as_deref() {
            println!("BMLLM: TUI MODEL bootarg={}", arg);
            if let Some(entry) = listing
                .entries
                .iter()
                .find(|entry| entry.model_id == arg || entry.name == arg)
            {
                match model_host.select(entry.id, &boot_cfg) {
                    Ok(model) => {
                        selected = Some(model);
                        selection_via = "bootarg";
                    }
                    Err(error) => {
                        let reason = error.ui_message();
                        println!(
                            "BMLLM: TUI MODEL bootarg={} unavailable: {}; trying fallback",
                            arg, reason
                        );
                        boot_failure = Some(reason);
                    }
                }
            } else {
                println!(
                    "BMLLM: TUI MODEL bootarg={} not in catalogue; trying fallback",
                    arg
                );
                boot_failure = Some(format!("model not found: {}", arg));
            }
        } else if let Some(selection) = persisted_selection.as_ref() {
            let entry = listing
                .entries
                .iter()
                .find(|entry| entry.model_id == selection.model_id);
            if let Some(entry) = entry {
                match model_host.select(entry.id, &boot_cfg) {
                    Ok(model) => {
                        selected = Some(model);
                        selection_via = "restored";
                    }
                    Err(error) => {
                        let reason = error.ui_message();
                        println!(
                            "BMLLM: TUI MODEL restored={} unavailable: {}; trying embedded",
                            selection.model_id, reason
                        );
                        boot_failure = Some(reason);
                    }
                }
            } else {
                println!(
                    "BMLLM: TUI MODEL restored={} not in catalogue; trying embedded",
                    selection.model_id
                );
                boot_failure = Some(format!("model not found: {}", selection.model_id));
            }
        }
        if selected.is_none() {
            let fallback = listing
                .entries
                .iter()
                .find(|entry| entry.source == ModelSourceKind::Embedded)
                .or_else(|| listing.entries.first());
            if let Some(entry) = fallback {
                match model_host.select(entry.id, &boot_cfg) {
                    Ok(model) => {
                        selected = Some(model);
                        selection_via = "fallback";
                    }
                    Err(error) => {
                        let reason = error.ui_message();
                        println!(
                            "BMLLM: TUI MODEL fallback {} unavailable: {}",
                            entry.model_id, reason
                        );
                        boot_failure = Some(reason);
                    }
                }
            } else if boot_failure.is_none() {
                boot_failure = Some(String::from("no model available"));
            }
        }
    }
    let mut app_cfg = AppConfig::new(
        info,
        Box::new(tui::engine::NullEngine),
        Box::new(tui::engine::NullBenchRunner),
    );
    if let Some(selected) = selected {
        println!(
            "BMLLM: TUI MODEL boot id={} name={} source={} quant={} sha256={} via={}",
            selected.model_id,
            selected.name,
            selected.source.as_str(),
            selected.quant,
            selected.sha256,
            selection_via
        );
        app_cfg.model_name = selected.name.clone();
        app_cfg.model_id = selected.model_id.clone();
        app_cfg.model_quant = Some(selected.quant.clone());
        app_cfg.models.push(selected.name.clone());
        app_cfg.install_selected(selected);
    } else {
        let reason = boot_failure.unwrap_or_else(|| String::from("no model available"));
        println!("BMLLM: TUI MODEL boot state=failed reason={}", reason);
        app_cfg.fail_model_load(reason);
    }
    app_cfg.allow_reboot = cfg!(feature = "alioth");
    app_cfg.result_sink = Some(result_sink::for_boot_env(info.boot_env));
    app_cfg.worker_pool = Some(pool);
    app_cfg.cpu_frequency = frequency;
    // QEMU topology + memory sources are Copy snapshots; leaking them gives
    // the TUI the 'static trait objects it samples on the refresh interval.
    // QemuMemorySource::fill_memory reads live heap counters inside platform.
    app_cfg.cpu_topology = Some(Box::leak(Box::new(platform.topology)));
    app_cfg.memory_source = Some(Box::leak(Box::new(memory)));
    app_cfg.backend_name = backend_name;
    app_cfg.engine_version = String::from("inference-core/bmllm-kernel");
    app_cfg.model_host = Some(Box::new(model_host));
    app_cfg.store_host = Some(Box::new(store_host));
    app_cfg.memory_map.push(format!(
        "RAM {} MiB",
        platform
            .info
            .ram_total_bytes
            .unwrap_or(0)
            .saturating_div(1024 * 1024)
    ));
    if let Some(sensor) = thermal {
        app_cfg.thermal = Some(Box::new(StaticThermal(sensor)));
    }
    #[cfg(feature = "alioth")]
    app_cfg.initial_log.push(String::from(
        "boot: TUI mode on alioth framebuffer (serial diagnostic input)",
    ));
    #[cfg(not(feature = "alioth"))]
    app_cfg
        .initial_log
        .push(String::from("boot: TUI mode on QEMU virt"));
    let mut app = App::new(app_cfg);
    println!("BMLLM: TUI RESTORE {}", app.debug_restore_status());

    #[cfg(feature = "alioth")]
    let fb = {
        let info = platform
            .framebuffer
            .as_ref()
            .map(|f| f.info)
            .unwrap_or_else(crate::board::framebuffer_info);
        let base = platform
            .framebuffer
            .as_ref()
            .map(|f| f.base)
            .unwrap_or(crate::board::CONT_SPLASH_BASE);
        let size = platform
            .framebuffer
            .as_ref()
            .map(|f| f.size)
            .unwrap_or(crate::board::CONT_SPLASH_SIZE);
        let _ = (fb_stride, fb_size);
        println!(
            "BMLLM: TUI alioth fb {}x{} stride={} base=0x{:x} size=0x{:x}",
            info.width, info.height, info.stride_bytes, base, size
        );
        // SAFETY: the alioth stage-2 MMU identity-maps `base..base+size` (the
        // continuous-splash framebuffer region) Normal-NC; this SimpleFb is
        // the sole owner for the rest of this diverging TUI loop and passes
        // noop_cache_clean because Normal-NC needs no cache maintenance.
        match unsafe { SimpleFb::new(base as usize, size as usize, info, noop_cache_clean) } {
            Ok(f) => f,
            Err(e) => {
                println!("BMLLM: TUI FAIL: alioth framebuffer init: {}", e);
                return false;
            }
        }
    };

    #[cfg(not(feature = "alioth"))]
    let mut dma = AlignedDma([0u8; 48]);
    #[cfg(not(feature = "alioth"))]
    let mut fb = {
        let fb_layout = match Layout::from_size_align(fb_size, 4096) {
            Ok(l) => l,
            Err(_) => {
                println!("BMLLM: TUI FAIL: bad framebuffer layout");
                return false;
            }
        };
        // SAFETY: page-aligned zeroed heap allocation of fb_size bytes; it lives
        // for the entire TUI loop (never freed) and is exclusively owned by the
        // framebuffer below.
        let pixels_ptr = unsafe { alloc_zeroed(fb_layout) };
        if pixels_ptr.is_null() {
            println!("BMLLM: TUI FAIL: framebuffer allocation failed");
            return false;
        }
        // SAFETY: pixels_ptr is non-null, page-aligned and valid for fb_size bytes
        // for the rest of this function; Ramfb is the only owner and never frees it.
        let pixels: &'static mut [u8] =
            unsafe { core::slice::from_raw_parts_mut(pixels_ptr, fb_size) };
        let info = FramebufferInfo {
            width: fb_width,
            height: fb_height,
            stride_bytes: fb_stride,
            format: PixelFormat::Xrgb8888,
        };
        let fw_cfg_base = platform
            .fw_cfg()
            .map(|f| f.base as usize)
            .unwrap_or(fb_drivers::QEMU_VIRT_FW_CFG_BASE);
        println!(
            "BMLLM: TUI fb {}x{} stride={} fw_cfg=0x{:x} (source={})",
            fb_width,
            fb_height,
            fb_stride,
            fw_cfg_base,
            if platform.fw_cfg().is_some() {
                "dtb"
            } else {
                "qemu-virt-default"
            }
        );
        // SAFETY: fw_cfg_base comes from the DTB qemu,fw-cfg-mmio node (or QEMU
        // virt default), dma is 8-byte aligned and pixels is identity-mapped RAM;
        // both outlive the returned Ramfb in this function. The pixel buffer is
        // Normal-WB heap RAM, so pass mmu::clean_range as the mandatory clean hook
        // and mmu::clean_invalidate_range as the invalidate hook for the
        // device-written DMA status word (Ramfb cleans descriptors and dirty rows).
        match unsafe {
            Ramfb::new(
                fw_cfg_base,
                &mut dma.0[..],
                pixels,
                info,
                mmu::clean_range,
                mmu::clean_invalidate_range,
            )
        } {
            Ok(r) => r,
            Err(e) => {
                println!("BMLLM: TUI FAIL: ramfb init: {}", e);
                return false;
            }
        }
    };

    #[cfg(feature = "alioth")]
    crate::board::screen::suspend();

    // Keep the UI inside the panel's safe area (rounded corners, curved side
    // edges, punch-hole camera): the same page margins as the boot console.
    #[cfg(feature = "alioth")]
    let insets = tui::inset::Insets {
        left: crate::board::screen::MARGIN_X,
        top: crate::board::screen::MARGIN_TOP,
        right: crate::board::screen::MARGIN_X,
        bottom: crate::board::screen::MARGIN_BOTTOM,
    };
    #[cfg(feature = "alioth")]
    let mut fb = match tui::inset::InsetFramebuffer::new(fb, insets) {
        Ok(f) => f,
        Err(_) => {
            println!("BMLLM: TUI FAIL: safe-area insets leave no drawable area");
            return false;
        }
    };
    // From here on, coordinates are in app (safe-area) space.
    let (fb_width, fb_height) = {
        let info = platform_api::Framebuffer::info(&fb);
        (info.width, info.height)
    };
    #[cfg(feature = "alioth")]
    println!(
        "BMLLM: TUI safe-area insets l={} t={} r={} b={} app={}x{}",
        insets.left, insets.top, insets.right, insets.bottom, fb_width, fb_height
    );

    app.render(&mut fb);
    #[cfg(feature = "alioth")]
    {
        // The TUI is healthy and owns the screen: disarm the deadline /
        // failsafe reset as the chat and hold modes do.
        crate::board::failsafe::mark_done();
    }

    println!(
        "BMLLM: TUI HOME RENDERED screen={} stats_ctx_limit={}",
        app.screen().as_str(),
        app.stats().context_limit
    );
    for line in app.debug_hit_lines() {
        println!("BMLLM: TUI {}", line);
    }

    // ---- input backends -------------------------------------------------
    #[cfg(feature = "alioth")]
    let mut serial = SerialInput::new(UsbBytes, fb_width, fb_height);
    #[cfg(feature = "alioth")]
    let touch: Box<dyn InputBackend> = match crate::board::touch::take_input() {
        Some(source) => Box::new(SourceBackend::new(
            "ft3658u",
            InputOrigin::Touchscreen,
            source,
        )),
        None => {
            println!(
                "BMLLM: TUI touch unavailable: {:?}",
                crate::board::touch::init_state()
            );
            Box::new(UnavailableTouch::new("platform did not initialize FT3658U"))
        }
    };
    #[cfg(feature = "alioth")]
    let mut touch: Box<dyn InputBackend> = Box::new(tui::inset::InsetBackend::new(
        touch, insets, fb_width, fb_height,
    ));
    #[cfg(feature = "alioth")]
    println!(
        "BMLLM: TUI input backends: {} (tap X Y | swipe X1 Y1 X2 Y2 | key TEXT | enter | backspace | cancel | back | up | down | status | reboot [bootloader]); touch: {}",
        serial.name(),
        touch.name(),
    );

    #[cfg(not(feature = "alioth"))]
    let mut devices = {
        // Discover virtio-mmio transports from the DTB and attach the QEMU
        // virtio-input keyboard/tablet devices (Agent C driver).
        let mut mmio_bases = [0u64; 32];
        let n_bases = find_virtio_mmio(platform.dtb_slice(), &mut mmio_bases);
        let mut devices: [Option<VirtioBackend>; 2] = [None, None];
        let mut found = 0usize;
        for &base in &mmio_bases[..n_bases] {
            if found >= devices.len() {
                break;
            }
            let Some((dma, ptr, layout)) = alloc_input_dma() else {
                break;
            };
            // SAFETY: base is a DTB virtio,mmio window mapped Device-nGnRE by the
            // identity MMU; dma is page-aligned identity-mapped heap memory with
            // disjoint ring slices and is leaked on success.
            match unsafe { VirtioInput::new(base as usize, dma) } {
                Ok(mut dev) => {
                    dev.set_transform(qemu_transform(fb_width, fb_height));
                    devices[found] = Some(VirtioBackend(dev));
                    found += 1;
                    println!("BMLLM: TUI virtio-input[{}] base=0x{:x}", found - 1, base);
                }
                Err(_) => {
                    // SAFETY: VirtioInput::new returned Err and dropped its DMA
                    // slices without retaining them; the allocation is ours.
                    unsafe { dealloc(ptr, layout) };
                }
            }
        }
        if found == 0 {
            println!(
            "BMLLM: TUI FAIL: no virtio-input device (use -device virtio-keyboard-device -device virtio-tablet-device)"
        );
            return false;
        }
        devices
    };

    let mut router = InputRouter::new();
    let mut guard = GenGuard::new(thermal_policy, platform.thermal, bench_clock);
    let mut last_screen = app.screen();
    let mut last_tokens = 0usize;
    let mut printed_keycaps = false;
    let mut perf = PerfStats::new();
    let mut pending_input_ns: Option<u64> = None;
    let mut last_ui_ns: Option<u64> = None;
    let mut last_generating = app.is_generating();
    let mut last_bench_status = app.bench_debug_status();
    let mut last_config_epoch = app.reconfig_epoch();
    let mut last_model_epoch = app.model_epoch();
    let mut last_storage_epoch = app.storage_epoch();
    let mut last_hits_epoch = app.hits_epoch();
    let mut last_seen_tokens = app.stats().generated_tokens as u64;
    let mut recorded_tokens_total = 0u64;
    #[cfg(feature = "alioth")]
    let mut last_serial_counts = (0u32, 0u32);
    #[cfg(feature = "alioth")]
    let mut next_touch_poll_ns = 0;
    loop {
        let now = platform.clock.now_ns();
        guard.prepare(&mut app, now);
        // Poll every backend once per loop iteration: one engine step (one
        // decode token, or one 32-token prefill chunk) runs between polls, so
        // Cancel is seen within a step, never after a whole turn.
        let gen_before_input = app.is_generating();
        let mut inp = LoopInput::default();
        #[cfg(feature = "alioth")]
        {
            inp.pump(&mut serial, &mut router, &mut app, now);
            if now >= next_touch_poll_ns {
                inp.pump(touch.as_mut(), &mut router, &mut app, now);
                next_touch_poll_ns = now.saturating_add(8_000_000);
            }
            let counts = (serial.accepted(), serial.rejected());
            if counts != last_serial_counts {
                last_serial_counts = counts;
                if let Some((line, why)) = serial.take_error() {
                    println!(
                        "BMLLM: TUI serial-input REJECT reason={} line={:?}",
                        why.as_str(),
                        line
                    );
                }
                println!(
                    "BMLLM: TUI serial-input accepted={} rejected={}",
                    counts.0, counts.1
                );
            }
        }
        #[cfg(not(feature = "alioth"))]
        for dev in devices.iter_mut().flatten() {
            inp.pump(dev, &mut router, &mut app, now);
        }
        perf.event_queue_max = perf.event_queue_max.max(inp.items);
        if let Some(t) = inp.first_ns {
            if pending_input_ns.is_none() {
                pending_input_ns = Some(t);
            }
        }
        if let Some(req) = inp.system.or_else(|| app.take_system_request()) {
            app.on_action(UiAction::Cancel);
            handle_system_request(platform, req);
        }
        router.tick(&mut app, now);
        if gen_before_input && !app.is_generating() {
            #[cfg(feature = "alioth")]
            println!("BMLLM: TUI CHAT interrupted by input");
            if let Some(t0) = inp.first_ns {
                perf.stop_latency_ns = Some(platform.clock.now_ns().saturating_sub(t0));
            }
        }
        app.tick_with_chat_guard(now, |app| guard.before_step(app, now));
        guard.after_step(&mut app, platform.clock.now_ns());
        // UI update gap while generating: prefill phase is before the first
        // measured decode rate, decode phase afterwards.
        let ui_ns = platform.clock.now_ns();
        let generating_before_render = app.is_generating();
        if generating_before_render {
            if let Some(prev) = last_ui_ns {
                let gap = ui_ns.saturating_sub(prev);
                if app.stats().decode_tok_s.is_none() {
                    perf.prefill_max_gap_ns = perf.prefill_max_gap_ns.max(gap);
                } else {
                    perf.decode_max_gap_ns = perf.decode_max_gap_ns.max(gap);
                }
            }
        }
        last_ui_ns = Some(ui_ns);
        let render_start = platform.clock.now_ns();
        app.render(&mut fb);
        let render_end = platform.clock.now_ns();
        let render_ns = render_end.saturating_sub(render_start);
        perf.render_calls += 1;
        perf.render_ns_total = perf.render_ns_total.saturating_add(render_ns);
        let presents = app.last_present_count();
        #[cfg(feature = "alioth")]
        if serial.take_status_request() {
            println!(
                "BMLLM: TUI STATUS screen={} width={} height={} model={:?}",
                app.screen().as_str(),
                fb_width,
                fb_height,
                app.model_display_name()
            );
            if let Some((rect, prompt, history, scroll)) = app.debug_chat_view() {
                println!(
                    "BMLLM: TUI VIEW {} {} {} {} {} {} {}",
                    rect.x, rect.y, rect.w, rect.h, prompt, history, scroll
                );
            }
            for line in app.debug_hit_lines() {
                println!("BMLLM: TUI {}", line);
            }
            for cap in app.keycaps() {
                println!(
                    "BMLLM: TUI KEYCAP {} {} {} {} {}",
                    cap.label, cap.rect.x, cap.rect.y, cap.rect.w, cap.rect.h
                );
            }
            println!("BMLLM: TUI STATUS END");
        }
        perf.present_calls += presents as u64;
        let cur_tokens = app.stats().generated_tokens as u64;
        if cur_tokens > last_seen_tokens {
            let delta = cur_tokens - last_seen_tokens;
            perf.gen_tokens += delta;
            recorded_tokens_total += delta;
        }
        last_seen_tokens = cur_tokens;
        let generating_after_render = app.is_generating();
        if generating_before_render || generating_after_render {
            perf.gen_render_calls += 1;
            perf.gen_render_ns = perf.gen_render_ns.saturating_add(render_ns);
            perf.gen_render_max_ns = perf.gen_render_max_ns.max(render_ns);
        }
        if presents > 0 {
            if let Some(t0) = pending_input_ns.take() {
                let latency = render_end.saturating_sub(t0);
                perf.input_render_max_ns = perf.input_render_max_ns.max(latency);
                perf.input_render_total_ns = perf.input_render_total_ns.saturating_add(latency);
                perf.input_render_samples += 1;
            }
        } else {
            pending_input_ns = None;
        }
        let screen = app.screen();
        let screen_changed = screen != last_screen;
        if screen_changed {
            println!("BMLLM: TUI screen={}", screen.as_str());
            last_screen = screen;
        }
        if screen_changed || app.hits_epoch() != last_hits_epoch {
            for line in app.debug_hit_lines() {
                println!("BMLLM: TUI {}", line);
            }
            last_hits_epoch = app.hits_epoch();
        }
        if screen == Screen::Chat && !printed_keycaps && !app.keycaps().is_empty() {
            for cap in app.keycaps() {
                println!(
                    "BMLLM: TUI KEYCAP {} {} {} {} {}",
                    cap.label, cap.rect.x, cap.rect.y, cap.rect.w, cap.rect.h
                );
            }
            printed_keycaps = true;
        }
        let stats = app.stats();
        if stats.generated_tokens != last_tokens {
            last_tokens = stats.generated_tokens;
            println!(
                "BMLLM: TUI tokens={} screen={} ttft_ms={:?} decode_tok_s={:?}",
                last_tokens,
                screen.as_str(),
                stats.ttft_ms,
                stats.decode_tok_s
            );
        }
        let generating_now = app.is_generating();
        if last_generating && !generating_now {
            println!(
                "BMLLM: TUI CHAT state=idle ctx={} tokens={}",
                stats.context_used, stats.generated_tokens
            );
            perf.print_line("generation_end", recorded_tokens_total, stats.context_used);
            perf.reset_generation();
        } else if !last_generating && generating_now {
            println!(
                "BMLLM: TUI CHAT state=generating ctx={} tokens={}",
                stats.context_used, stats.generated_tokens
            );
        }
        last_generating = generating_now;
        let bench_status = app.bench_debug_status();
        if bench_status != last_bench_status {
            println!("BMLLM: TUI BENCH {}", bench_status);
            if bench_status.starts_with("finished")
                || bench_status.starts_with("failed")
                || bench_status.starts_with("cancelled")
            {
                perf.print_line("benchmark_end", recorded_tokens_total, stats.context_used);
                perf.reset_generation();
            }
            last_bench_status = bench_status;
        }
        let config_epoch = app.reconfig_epoch();
        if config_epoch != last_config_epoch {
            println!("BMLLM: TUI CONFIG {}", app.reconfig_debug_status());
            last_config_epoch = config_epoch;
        }
        let model_epoch = app.model_epoch();
        if model_epoch != last_model_epoch {
            println!("BMLLM: TUI MODEL {}", app.model_debug_status());
            last_model_epoch = model_epoch;
        }
        let storage_epoch = app.storage_epoch();
        if storage_epoch != last_storage_epoch {
            println!("BMLLM: TUI STORAGE {}", app.storage_debug_status());
            last_storage_epoch = storage_epoch;
        }
        core::hint::spin_loop();
    }
}

/// USB CDC-ACM console as the diagnostic byte source.
#[cfg(feature = "alioth")]
struct UsbBytes;

#[cfg(feature = "alioth")]
impl ByteSource for UsbBytes {
    fn read_byte(&mut self) -> Option<u8> {
        crate::board::read_byte()
    }
}

/// QEMU virtio-input device as an input backend. Keys are physical-keyboard
/// origin (they hide the soft keyboard); the tablet's touches are unaffected.
#[cfg(not(feature = "alioth"))]
struct VirtioBackend(VirtioInput<'static>);

#[cfg(not(feature = "alioth"))]
impl InputBackend for VirtioBackend {
    fn name(&self) -> &'static str {
        "virtio-input"
    }
    fn origin(&self) -> InputOrigin {
        InputOrigin::PhysicalKeyboard
    }
    fn poll(&mut self, now_ns: u64, sink: &mut dyn FnMut(InputItem)) {
        let _ = self.0.poll(now_ns, &mut |event: InputEvent| {
            sink(InputItem::Event(event))
        });
    }
}

/// Per-iteration input bookkeeping.
#[derive(Default)]
struct LoopInput {
    items: usize,
    first_ns: Option<u64>,
    system: Option<SystemRequest>,
}

impl LoopInput {
    fn pump(
        &mut self,
        backend: &mut dyn InputBackend,
        router: &mut InputRouter,
        app: &mut App,
        now: u64,
    ) {
        let origin = backend.origin();
        let (items, first, system) = (&mut self.items, &mut self.first_ns, &mut self.system);
        backend.poll(now, &mut |item| {
            *items += 1;
            if first.is_none() {
                *first = Some(now);
            }
            if let Some(req) = router.dispatch(app, origin, item, now) {
                *system = Some(req);
            }
        });
    }
}

/// Carries out a platform request. alioth: PSCI SYSTEM_RESET through the
/// existing `serial_command` path (no new register writes); QEMU has no
/// reboot target so the request is logged and ignored.
fn handle_system_request(platform: &KernelPlatform, req: SystemRequest) {
    let name = match req {
        SystemRequest::Reboot => "reboot",
        SystemRequest::RebootBootloader => "reboot bootloader",
    };
    println!("BMLLM: TUI system request: {}", name);
    #[cfg(feature = "alioth")]
    {
        let _ = platform.serial_command(name);
    }
    #[cfg(not(feature = "alioth"))]
    {
        let _ = platform;
        println!("BMLLM: TUI system request ignored (no reboot target on QEMU)");
    }
}

/// Thermal admission and cancellation at chat step boundaries, backed by the
/// shared fail-closed `ThermalGuard`.
struct GenGuard {
    guard: ThermalGuard<'static>,
    sensor: Option<&'static dyn ThermalSensor>,
    last_end_ns: Option<u64>,
    next_sample_ns: u64,
    temp_mc: Option<i32>,
    hot: bool,
    stopped_warning: bool,
}

impl GenGuard {
    fn new(
        mut policy: ThermalPolicy,
        sensor: Option<&'static dyn ThermalSensor>,
        clock: &'static dyn Clock,
    ) -> Self {
        // Fixed pacing is a live UI setting. Keep the guard's fault/emergency
        // state across changes and let the app compute the visible delay
        // from its configurable pacing interval; the guard still requires a
        // fresh cool reading before admitting the next turn.
        policy.cool_down_ns = 0;
        #[cfg(feature = "alioth")]
        let mut guard = ThermalGuard::new(policy, sensor, clock);
        #[cfg(not(feature = "alioth"))]
        let guard = ThermalGuard::new(policy, sensor, clock);
        #[cfg(feature = "alioth")]
        guard.set_state_observer(crate::board::cpufreq::set_guard_state);
        Self {
            guard,
            sensor,
            last_end_ns: None,
            next_sample_ns: 0,
            temp_mc: None,
            hot: false,
            stopped_warning: false,
        }
    }

    fn sample(&self) -> Result<i32, SensorError> {
        match self.sensor.and_then(ThermalSensor::read_millicelsius) {
            Some(t) => Ok(t),
            None => Err(SensorError::Unavailable),
        }
    }

    fn prepare(&mut self, app: &mut App, now: u64) {
        let policy = self.guard.policy();
        if now >= self.next_sample_ns {
            self.next_sample_ns = now.saturating_add(policy.poll_interval_ns);
            self.temp_mc = self.sensor.and_then(ThermalSensor::read_millicelsius);
            let warn_at = policy.max_millicelsius - 5_000;
            let hot = self.temp_mc.is_some_and(|t| {
                let margin = if self.hot { 2_000 } else { 0 };
                t >= warn_at - margin
            });
            if self.hot != hot {
                self.hot = hot;
                if !self.stopped_warning {
                    self.show_hot_warning(app);
                }
            }
        }
        self.update_cooldown(app, now);
    }

    fn update_cooldown(&self, app: &mut App, now: u64) {
        let pacing = self.last_end_ns.map_or(0, |end| {
            app.pacing_interval_ns()
                .saturating_sub(now.saturating_sub(end))
        });
        let cooldown = self.guard.cooldown_remaining_ns(now);
        app.set_thermal_cooldown_at(now, pacing.max(cooldown));
    }

    fn before_step(&mut self, app: &mut App, now: u64) {
        if !self.guard.is_active() {
            let requested = app.active_config().map_or(64, |c| c.max_new_tokens);
            let sample = self.sample();
            // `requested_ns = 0`: sensor-backed turns rely on temperature,
            // rise and sensor-loss checks plus token budget; no-sensor policy
            // still applies its own bounded envelope inside the guard.
            match self.guard.begin_at(now, requested, 0, sample) {
                Ok(()) => {
                    self.stopped_warning = false;
                    self.show_hot_warning(app);
                    println!(
                        "BMLLM: TUI thermal armed state={} reason={} no_sensor={} max_tokens={} temp_mc={:?}",
                        self.guard.state().as_str(),
                        self.guard.reason(),
                        self.guard.policy().no_sensor.as_str(),
                        requested,
                        self.guard.last_temperature_mc()
                    );
                }
                Err(refusal) => {
                    self.stop(app, format!("refused: {}", refusal.reason()));
                    return;
                }
            }
        }
        if !self.guard.check_now() {
            self.stop(
                app,
                format!(
                    "generation stopped: {}",
                    self.guard
                        .stop_reason()
                        .map(|reason| reason.as_str())
                        .unwrap_or("Unknown")
                ),
            );
        }
    }

    fn after_step(&mut self, app: &mut App, now: u64) {
        if !self.guard.is_active() {
            return;
        }
        if app.stats().generated_tokens > self.guard.generated_tokens() && !self.guard.note_token()
        {
            self.stop(
                app,
                format!(
                    "generation stopped: {}",
                    self.guard
                        .stop_reason()
                        .map(|reason| reason.as_str())
                        .unwrap_or("Unknown")
                ),
            );
        }
        if !app.is_generating() {
            self.guard.end_run(now);
            self.last_end_ns = Some(now);
            self.update_cooldown(app, now);
        }
    }

    fn stop(&mut self, app: &mut App, warning: String) {
        println!("BMLLM: TUI thermal {}", warning);
        self.stopped_warning = true;
        app.set_thermal_warning(Some(warning));
        app.on_action(UiAction::Cancel);
    }

    fn show_hot_warning(&self, app: &mut App) {
        app.set_thermal_warning(self.temp_mc.filter(|_| self.hot).map(|t| {
            format!(
                "hot {} C (stop at {} C)",
                t / 1000,
                self.guard.policy().max_millicelsius / 1000
            )
        }));
    }
}
