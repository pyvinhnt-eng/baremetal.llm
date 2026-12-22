//! Core quarantine depot for accelerator teardown (Phase 22 contracts
//! C22-2..C22-6).
//!
//! A [`QuarantineDepot`] is a cheaply cloneable, single-thread (`Rc<RefCell<_>>`)
//! handle to a fixed-capacity set of slots. Every slot is allocated when the
//! depot is created (with fallible allocation), and an attach reserves a slot
//! before it touches the backend. If an [`crate::AcceleratorState`] is dropped
//! with unconfirmed work or a failed free, the whole state — backend box,
//! `BackendMemory` box, handles, staging buffers, paged retained/held
//! destinations and the in-flight table with its pin tokens — moves into that
//! reserved slot without allocating or freeing anything.
//!
//! [`QuarantineDepot::reclaim`] releases an entry only after every active fence
//! polls `Complete`/`Failed` or the backend's `quarantine()` returns `Ok`.
//! `InvalidFence`, timeouts and cancellation prove nothing. Dropping the last
//! depot handle polls once more and deliberately leaks what is still unresolved
//! (`core::mem::forget`), because freeing them could let a live device touch
//! reused memory.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::mem::ManuallyDrop;

use crate::{
    memory, paged_accel, AcceleratorAttachFallback, AcceleratorConfig, AcceleratorState,
    InferenceError, PreparedWeightSlot,
};
use backend_api::{AcceleratorBackend, TensorHandle};

/// Typed refusal from [`QuarantineDepot::reserve`] when every fixed slot is
/// already reserved or occupied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuarantineDepotError {
    /// All `capacity` slots are in use.
    DepotFull { capacity: usize },
}

impl core::fmt::Display for QuarantineDepotError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::DepotFull { capacity } => {
                write!(f, "quarantine depot full (capacity {capacity})")
            }
        }
    }
}

/// Typed error from [`crate::Session::attach_accelerator_with_quarantine_depot`]:
/// either the caller's depot is full (refused before any backend allocation)
/// or the attach failed for the same reasons as the existing attach methods.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuarantineAttachError {
    /// The supplied depot had no free slot; nothing was allocated on the
    /// backend.
    QuarantineDepotFull { capacity: usize },
    /// Existing attach failure (planning, budget, allocation or backend).
    Attach(InferenceError),
}

impl From<InferenceError> for QuarantineAttachError {
    fn from(err: InferenceError) -> Self {
        Self::Attach(err)
    }
}

impl From<QuarantineDepotError> for QuarantineAttachError {
    fn from(err: QuarantineDepotError) -> Self {
        match err {
            QuarantineDepotError::DepotFull { capacity } => Self::QuarantineDepotFull { capacity },
        }
    }
}

impl core::fmt::Display for QuarantineAttachError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::QuarantineDepotFull { capacity } => {
                write!(f, "quarantine depot full (capacity {capacity})")
            }
            Self::Attach(err) => write!(f, "accelerator attach failed: {err:?}"),
        }
    }
}

/// Outcome of [`QuarantineDepot::reclaim`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuarantineReclaimReport {
    /// Number of occupied entries fully released (handles freed, charges
    /// released, backend box dropped) by this call.
    pub released: usize,
    /// Number of occupied entries still held because a fence is unconfirmed,
    /// reset did not confirm the device stopped, or a `free` failed.
    pub retained: usize,
    /// Bytes still charged to `BackendBuffers` by the retained entries.
    pub retained_bytes: u64,
}

/// Everything an attached accelerator state owns. It is moved as one unit
/// into a preallocated depot slot on an unclean drop: no field is freed on
/// that path, and the contained `BackendMemory` keeps its ledger charges until
/// the entry is reclaimed or deliberately leaked.
pub(crate) struct QuarantineEntry {
    pub backend: alloc::boxed::Box<dyn AcceleratorBackend>,
    pub memory: alloc::boxed::Box<dyn memory::BackendMemory>,
    pub config: AcceleratorConfig,
    pub attach_fallback: Option<AcceleratorAttachFallback>,
    pub prepared_class: memory::BackendBufferClass,
    pub breakdown: memory::BackendBufferBreakdown,
    pub inflight_table: memory::InflightSubmissionTable,
    pub prepared: alloc::boxed::Box<[PreparedWeightSlot]>,
    pub paged: paged_accel::PagedAccelState,
    pub activation_input: Option<TensorHandle>,
    pub activation_output: Option<TensorHandle>,
    pub host_input_staging: Vec<u8>,
    pub host_output_staging: Vec<u8>,
    pub prepared_weight_bytes: u64,
    pub prepared_table_bytes: u64,
    pub charged_activation_input: u64,
    pub charged_activation_output: u64,
    pub charged_host_input: u64,
    pub charged_host_output: u64,
    pub device_bytes: u64,
    pub charged_bytes: u64,
    pub poisoned: bool,
    pub cleaned: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SlotState {
    Free,
    Reserved,
    Occupied,
}

struct DepotInner {
    slots: Option<Vec<SlotState>>,
    entries: Option<Vec<Option<QuarantineEntry>>>,
}

/// Frees `entry` if its work is proven stopped, else returns it untouched
/// apart from handles the backend did free. Polls first; `allow_reset` also
/// permits asking the backend for a verified reset.
fn release_if_stopped(entry: QuarantineEntry, allow_reset: bool) -> Option<QuarantineEntry> {
    let mut state = AcceleratorState {
        entry: Some(entry),
        reservation: None,
    };
    let stopped = state.active_inflight_fences_confirmed_stopped()
        || (allow_reset && state.backend.quarantine().is_ok());
    if stopped {
        // Dropping the pin tokens is safe now; no provider is available here
        // and `OwnedPinToken::drop` unpins the frames.
        state.clear_all_inflight_slots_dropping_tokens(true);
        state.paged.confirmed_released = false;
        if state.release_all().is_ok() {
            return None;
        }
    }
    state.entry.take()
}

impl Drop for DepotInner {
    fn drop(&mut self) {
        let Some(entries) = self.entries.take() else {
            return;
        };
        // C22-3: unresolved entries are leaked on purpose, because freeing them
        // could let hardware write into reused memory. `ManuallyDrop` keeps
        // that true when a backend callback panics halfway through.
        let mut entries = ManuallyDrop::new(entries);
        // Work may have finished since the entry was stored. Only poll here:
        // a drop must not reset a device.
        for slot in entries.iter_mut() {
            if let Some(entry) = slot.take() {
                *slot = release_if_stopped(entry, false);
            }
        }
        if entries.iter().all(Option::is_none) {
            drop(ManuallyDrop::into_inner(entries));
        }
    }
}

/// Fixed-capacity, single-thread quarantine depot. Cloning the handle is cheap
/// (`Rc` clone); the slots themselves are allocated once by [`Self::new`].
pub struct QuarantineDepot {
    inner: Rc<RefCell<DepotInner>>,
    capacity: usize,
}

impl Clone for QuarantineDepot {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
            capacity: self.capacity,
        }
    }
}

impl core::fmt::Debug for QuarantineDepot {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("QuarantineDepot")
            .field("capacity", &self.capacity)
            .field("occupied", &self.occupied())
            .finish()
    }
}

impl QuarantineDepot {
    /// Allocates a fixed-capacity depot. Every slot is allocated up front with
    /// fallible allocation (`try_reserve_exact`); a capacity of zero is valid
    /// and refuses every reservation.
    pub fn new(capacity: usize) -> Result<Self, InferenceError> {
        let mut slots = Vec::new();
        slots
            .try_reserve_exact(capacity)
            .map_err(|_| InferenceError::AllocFailed)?;
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(capacity)
            .map_err(|_| InferenceError::AllocFailed)?;
        for _ in 0..capacity {
            slots.push(SlotState::Free);
            entries.push(None);
        }
        Ok(Self {
            inner: Rc::new(RefCell::new(DepotInner {
                slots: Some(slots),
                entries: Some(entries),
            })),
            capacity,
        })
    }

    /// Fixed number of slots.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Number of slots currently reserved or occupied.
    pub fn occupied(&self) -> usize {
        let inner = self.inner.borrow();
        inner.slots.as_ref().map_or(self.capacity, |slots| {
            slots
                .iter()
                .filter(|slot| !matches!(slot, SlotState::Free))
                .count()
        })
    }

    /// Reserves one slot for a future quarantine commit. Dropping an unused
    /// reservation frees the slot; committing moves an entry in without
    /// allocating.
    pub fn reserve(&self) -> Result<QuarantineReservation, QuarantineDepotError> {
        let mut inner = self.inner.borrow_mut();
        if let Some(slots) = inner.slots.as_mut() {
            for (index, slot) in slots.iter_mut().enumerate() {
                if matches!(slot, SlotState::Free) {
                    *slot = SlotState::Reserved;
                    return Ok(QuarantineReservation {
                        depot: self.clone(),
                        index,
                        committed: false,
                    });
                }
            }
        }
        Err(QuarantineDepotError::DepotFull {
            capacity: self.capacity,
        })
    }

    /// Releases every occupied entry that is proven stopped: every active
    /// in-flight fence polls `Complete`/`Failed` or, failing that, the
    /// backend's `quarantine()` returns `Ok`. `InvalidFence` is not proof. Entries whose
    /// `free` fails (or whose release is not proven yet) stay in the depot and
    /// remain charged. The release path itself allocates nothing.
    pub fn reclaim(&self) -> QuarantineReclaimReport {
        let mut report = QuarantineReclaimReport::default();
        for index in 0..self.capacity {
            let entry = {
                let mut inner = match self.inner.try_borrow_mut() {
                    Ok(inner) => inner,
                    Err(_) => break,
                };
                let DepotInner { slots, entries } = &mut *inner;
                let Some(slots) = slots.as_ref() else {
                    break;
                };
                let occupied = slots
                    .get(index)
                    .is_some_and(|slot| matches!(slot, SlotState::Occupied));
                if occupied {
                    entries
                        .as_mut()
                        .and_then(|entries| entries.get_mut(index))
                        .and_then(Option::take)
                } else {
                    None
                }
            };
            let Some(entry) = entry else {
                continue;
            };
            let retained = release_if_stopped(entry, true);
            let Some(entry) = retained else {
                if let Ok(mut inner) = self.inner.try_borrow_mut() {
                    if let Some(slot) = inner.slots.as_mut().and_then(|slots| slots.get_mut(index))
                    {
                        *slot = SlotState::Free;
                    }
                }
                report.released += 1;
                continue;
            };
            let bytes = entry.charged_bytes;
            let mut pending = Some(entry);
            if let Ok(mut inner) = self.inner.try_borrow_mut() {
                let DepotInner { slots, entries } = &mut *inner;
                if let (Some(slots), Some(entries)) = (slots.as_mut(), entries.as_mut()) {
                    if slots.get(index) == Some(&SlotState::Occupied) {
                        if let Some(slot) = entries.get_mut(index) {
                            *slot = pending.take();
                        }
                    }
                }
            }
            if let Some(entry) = pending {
                // Never free an unconfirmed entry if it cannot be stored.
                core::mem::forget(entry);
            }
            report.retained += 1;
            report.retained_bytes = report.retained_bytes.saturating_add(bytes);
        }
        report
    }
}

/// A reserved depot slot. Dropping it unused returns the slot to the depot;
/// [`Self::commit`] moves the owned state into the slot without allocating.
pub struct QuarantineReservation {
    depot: QuarantineDepot,
    index: usize,
    committed: bool,
}

impl core::fmt::Debug for QuarantineReservation {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("QuarantineReservation")
            .field("index", &self.index)
            .field("committed", &self.committed)
            .finish()
    }
}

impl QuarantineReservation {
    /// Moves `entry` into this reservation's preallocated slot. This performs
    /// no allocation, no free and no panic on the normal path. If the depot is
    /// reentrantly borrowed (which no public API permits), the pending entry is
    /// deliberately leaked rather than freed.
    pub(crate) fn commit(mut self, entry: QuarantineEntry) {
        let mut pending = Some(entry);
        let committed = match self.depot.inner.try_borrow_mut() {
            Ok(mut inner) => {
                let DepotInner { slots, entries } = &mut *inner;
                let placed =
                    if let (Some(slots), Some(entries)) = (slots.as_mut(), entries.as_mut()) {
                        if slots.get(self.index) == Some(&SlotState::Reserved) {
                            if let Some(slot) = entries.get_mut(self.index) {
                                *slot = pending.take();
                                if let Some(slot) = slots.get_mut(self.index) {
                                    *slot = SlotState::Occupied;
                                }
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                if placed {
                    self.committed = true;
                }
                placed
            }
            Err(_) => false,
        };
        if !committed {
            if let Some(entry) = pending {
                // Never free unconfirmed state if placement failed.
                core::mem::forget(entry);
            }
        }
    }
}

impl Drop for QuarantineReservation {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        if let Ok(mut inner) = self.depot.inner.try_borrow_mut() {
            if let Some(slot) = inner
                .slots
                .as_mut()
                .and_then(|slots| slots.get_mut(self.index))
            {
                if *slot == SlotState::Reserved {
                    *slot = SlotState::Free;
                }
            }
        }
    }
}
