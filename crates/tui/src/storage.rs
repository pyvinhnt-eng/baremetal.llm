//! Storage-management boundary and `crates/persist` bridges for the TUI.
//!
//! [`StoreHost`] gives the TUI synchronous access to a mounted
//! [`storage_api::FileStore`] for the duration of one operation. The kernel
//! mounts/unmounts the FAT32 disk inside each call; host tests back it with a
//! shared in-memory `persist::testing::MemStore`.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use persist::{
    ConversationInfo, ConversationRecord, ModelSelection, Quotas, Store, TuiSettings, BENCH_DIR,
    CONV_DIR, LOG_DIR, MODEL_PATH, PREFS_PATH, QUARANTINE_DIR, ROOT, SETTINGS_PATH,
};
use storage_api::{FileStore, StorageError};

/// Mount-on-demand store access. `with_store` returns `false` when the
/// platform has no storage (and must not invoke `f`).
pub trait StoreHost {
    fn with_store(&mut self, f: &mut dyn FnMut(&mut dyn FileStore)) -> bool;

    /// Whether everything is lost at a restart.
    fn is_volatile(&self) -> bool {
        false
    }

    /// Mount for persistence writes/reads of small records. Hosts may skip
    /// expensive capacity probing in `FileStore::info()` here (FAT32 free
    /// space scans the whole FAT) while keeping read-only enforcement; the
    /// default delegates to `with_store` for simple hosts.
    fn with_store_persist(&mut self, f: &mut dyn FnMut(&mut dyn FileStore)) -> bool {
        self.with_store(f)
    }
}

/// Keeps everything in memory until the restart, for a device whose storage
/// must not be written.
#[derive(Debug)]
pub struct RamHost(persist::RamStore);

impl RamHost {
    /// Room for every category at its quota, and for a second copy of one
    /// chat while it is replaced. Allocated as it is used.
    pub fn new() -> Self {
        let q = Quotas::default();
        let logs = q.log_segments * q.log_segment_bytes;
        Self(persist::RamStore::new(
            q.conversations_total_bytes
                + 2 * q.conversation_bytes
                + q.benchmarks_total_bytes
                + 2 * logs,
        ))
    }
}

impl Default for RamHost {
    fn default() -> Self {
        Self::new()
    }
}

impl StoreHost for RamHost {
    fn with_store(&mut self, f: &mut dyn FnMut(&mut dyn FileStore)) -> bool {
        f(&mut self.0);
        true
    }

    fn is_volatile(&self) -> bool {
        true
    }
}

/// Per-category file count and byte total.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CategoryUsage {
    pub files: u64,
    pub bytes: u64,
}

/// Storage state shown by the Storage screen. Quotas are the `persist`
/// defaults (all explicit); usage is measured from the mounted FileStore.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageSnapshot {
    pub present: bool,
    pub total_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    pub read_only: bool,
    pub quotas: Quotas,
    pub settings_bytes: u64,
    pub prefs_bytes: u64,
    pub model_bytes: u64,
    pub conversations: CategoryUsage,
    pub benchmarks: CategoryUsage,
    pub logs: CategoryUsage,
    pub quarantine: CategoryUsage,
}

fn size_or_zero(store: &mut dyn FileStore, path: &str) -> u64 {
    match store.size(path) {
        Ok(size) => size,
        Err(StorageError::NotFound) => 0,
        Err(_) => 0,
    }
}

fn category_usage(store: &mut dyn FileStore, dir: &str) -> CategoryUsage {
    match store.list(dir) {
        Ok(entries) => {
            let mut usage = CategoryUsage::default();
            for entry in entries {
                if entry.is_dir {
                    continue;
                }
                usage.files = usage.files.saturating_add(1);
                usage.bytes = usage.bytes.saturating_add(entry.size);
            }
            usage
        }
        Err(_) => CategoryUsage::default(),
    }
}

/// Measure disk facts and per-category usage using `crates/persist` paths and
/// quotas.
pub fn storage_snapshot(store: &mut dyn FileStore, quotas: Quotas) -> StorageSnapshot {
    let info = store.info();
    StorageSnapshot {
        present: true,
        total_bytes: info.total_bytes,
        free_bytes: info.free_bytes,
        read_only: info.read_only,
        quotas,
        settings_bytes: size_or_zero(store, SETTINGS_PATH),
        prefs_bytes: size_or_zero(store, PREFS_PATH),
        model_bytes: size_or_zero(store, MODEL_PATH),
        conversations: category_usage(store, CONV_DIR),
        benchmarks: category_usage(store, BENCH_DIR),
        logs: category_usage(store, LOG_DIR),
        quarantine: category_usage(store, QUARANTINE_DIR),
    }
}

fn clear_category(store: &mut dyn FileStore, dir: &str) -> Result<u64, String> {
    let entries = match store.list(dir) {
        Ok(entries) => entries,
        Err(StorageError::NotFound) => return Ok(0),
        Err(error) => return Err(error.to_string()),
    };
    let mut removed = 0u64;
    for entry in entries {
        if entry.is_dir {
            continue;
        }
        let path = format!("{dir}/{}", entry.name);
        if storage_api::validate_path(&path).is_err() {
            continue;
        }
        match store.remove(&path) {
            Ok(()) => removed = removed.saturating_add(1),
            Err(StorageError::NotFound) => {}
            Err(error) => return Err(format!("remove {}: {}", path, error)),
        }
    }
    Ok(removed)
}

/// Remove benchmark-history records only (never conversations).
pub fn clear_benchmarks(store: &mut dyn FileStore) -> Result<u64, String> {
    clear_category(store, BENCH_DIR)
}

/// Remove diagnostic log segments only (never conversations).
pub fn clear_logs(store: &mut dyn FileStore) -> Result<u64, String> {
    clear_category(store, LOG_DIR)
}

/// State restored at application start from `crates/persist`.
#[derive(Clone, Debug, Default)]
pub struct RestoredState {
    /// Merged settings+prefs record when either record was present.
    pub settings: Option<TuiSettings>,
    /// Persisted last model selection, if any.
    pub model: Option<ModelSelection>,
    /// Every loadable saved conversation (corrupt ones are quarantined and
    /// reported in `issues`).
    pub conversations: Vec<ConversationRecord>,
    /// Human-readable load/quarantine/newer-version issues.
    pub issues: Vec<String>,
}

/// Load settings, prefs, model selection and conversations. Missing records
/// are defaults/`None`; corrupt records are quarantined by `persist::Store` and
/// reported in `RestoredState::issues`; a newer-version record is refused and
/// left untouched (also reported).
pub fn restore_state(store: &mut dyn FileStore, quotas: Quotas) -> RestoredState {
    let mut persisted = Store::open(store, quotas);
    let mut issues: Vec<String> = Vec::new();
    let settings = match persisted.load_settings() {
        Ok(v) => v,
        Err(error) => {
            issues.push(format!("settings: {}", error.ui_message()));
            None
        }
    };
    let prefs = match persisted.load_prefs() {
        Ok(v) => v,
        Err(error) => {
            issues.push(format!("prefs: {}", error.ui_message()));
            None
        }
    };
    let model = match persisted.load_model() {
        Ok(v) => v,
        Err(error) => {
            issues.push(format!("model selection: {}", error.ui_message()));
            None
        }
    };
    let merged = if settings.is_some() || prefs.is_some() {
        Some(TuiSettings::from_persisted(settings, prefs))
    } else {
        None
    };
    let mut conversations = Vec::new();
    match persisted.list_conversations() {
        Ok(infos) => {
            for info in infos {
                match persisted.load_conversation(info.id) {
                    Ok(Some(record)) => conversations.push(record),
                    Ok(None) => {}
                    Err(error) => {
                        issues.push(format!("conversation {}: {}", info.id, error.ui_message()))
                    }
                }
            }
        }
        Err(error) => issues.push(format!("conversations: {}", error.ui_message())),
    }
    for issue in persisted.take_issues() {
        issues.push(format!("{}: {}", issue.path, issue.kind.ui_message()));
    }
    RestoredState {
        settings: merged,
        model,
        conversations,
        issues,
    }
}

/// Load only the last model selection (kernel boot restore).
pub fn load_model_selection(store: &mut dyn FileStore) -> Option<ModelSelection> {
    let mut persisted = Store::open(store, Quotas::default());
    persisted.load_model().ok().flatten()
}

/// Convenience wrapper for the kernel boot path and tests.
pub fn load_model_selection_with(host: &mut dyn StoreHost) -> Option<ModelSelection> {
    let mut result = None;
    if host.with_store(&mut |store| {
        result = load_model_selection(store);
    }) {
        result
    } else {
        None
    }
}

fn map_persist(result: Result<(), persist::PersistError>) -> Result<(), String> {
    result.map_err(|error| error.ui_message())
}

/// Save inference settings and UI preferences as two atomic records.
pub fn save_settings(store: &mut dyn FileStore, settings: &TuiSettings) -> Result<(), String> {
    let mut persisted = Store::open(store, Quotas::default());
    let (inference, prefs) = settings.to_persisted();
    map_persist(persisted.save_settings(&inference))?;
    map_persist(persisted.save_prefs(&prefs))
}

/// Save the selected model identity (name/path, quant, source, sha256).
pub fn save_model(store: &mut dyn FileStore, selection: &ModelSelection) -> Result<(), String> {
    let mut persisted = Store::open(store, Quotas::default());
    map_persist(persisted.save_model(selection))
}

/// Allocate the next conversation id.
pub fn next_conversation_id(store: &mut dyn FileStore) -> Result<u32, String> {
    let mut persisted = Store::open(store, Quotas::default());
    persisted
        .next_conversation_id()
        .map_err(|error| error.ui_message())
}

/// Save one conversation atomically (text turns; no KV cache). Over the
/// quota the oldest make way, except `keep`.
pub fn save_conversation(
    store: &mut dyn FileStore,
    record: &ConversationRecord,
    keep: Option<u32>,
) -> Result<(), String> {
    let mut persisted = Store::open(store, Quotas::default());
    map_persist(persisted.save_conversation_keeping(record, keep))
}

/// The saved conversations, by number.
pub fn list_conversations(store: &mut dyn FileStore) -> Result<Vec<ConversationInfo>, String> {
    let mut persisted = Store::open(store, Quotas::default());
    persisted
        .list_conversations()
        .map_err(|error| error.ui_message())
}

pub fn load_conversation(store: &mut dyn FileStore, id: u32) -> Result<ConversationRecord, String> {
    let mut persisted = Store::open(store, Quotas::default());
    match persisted.load_conversation(id) {
        Ok(Some(record)) => Ok(record),
        Ok(None) => Err(String::from("it is gone or damaged")),
        Err(error) => Err(error.ui_message()),
    }
}

pub fn remove_conversation(store: &mut dyn FileStore, id: u32) -> Result<(), String> {
    let mut persisted = Store::open(store, Quotas::default());
    map_persist(persisted.remove_conversation(id))
}

/// Files in the persist root directory (helper for diagnostics/tests).
pub fn root_files(store: &mut dyn FileStore) -> Vec<String> {
    match store.list(ROOT) {
        Ok(entries) => entries
            .into_iter()
            .filter(|entry| !entry.is_dir)
            .map(|entry| entry.name)
            .collect(),
        Err(_) => Vec::new(),
    }
}
