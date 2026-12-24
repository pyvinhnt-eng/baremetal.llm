//! Shared-state protocol of the bare-metal fork-join worker pool
//! (`platform/qemu-virt/src/worker.rs`, also used by alioth).
//!
//! The platform owns the threads, the `wfe`/`sev` waiting, the job
//! descriptor and the timeouts. This crate owns the words they agree on, so
//! that the kernel and the loom model in `tests/` run the same code. It is
//! generic over [`Word`] for that reason only.
//!
//! Rules it enforces:
//!
//! * A core reads its starting epoch *before* it announces itself
//!   ([`PoolState::join`]), so no later submission can look already seen.
//! * Epoch and participant mask are one word. A submission's participant set
//!   cannot change after it is published, and a core outside it never
//!   touches the job.
//! * The participant set, the caller and the admitted cores change only
//!   while holding the run lock ([`ConfigLock`]).
//! * A run inside a run is refused at once ([`Busy::Running`]).
#![no_std]
#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU64, Ordering};

/// The atomic operations the protocol needs.
pub trait Word {
    fn load(&self, order: Ordering) -> u64;
    fn store(&self, value: u64, order: Ordering);
    fn fetch_or(&self, value: u64, order: Ordering) -> u64;
    fn compare_exchange(
        &self,
        current: u64,
        new: u64,
        success: Ordering,
        failure: Ordering,
    ) -> Result<u64, u64>;
}

impl Word for AtomicU64 {
    #[inline]
    fn load(&self, order: Ordering) -> u64 {
        AtomicU64::load(self, order)
    }
    #[inline]
    fn store(&self, value: u64, order: Ordering) {
        AtomicU64::store(self, value, order);
    }
    #[inline]
    fn fetch_or(&self, value: u64, order: Ordering) -> u64 {
        AtomicU64::fetch_or(self, value, order)
    }
    #[inline]
    fn compare_exchange(
        &self,
        current: u64,
        new: u64,
        success: Ordering,
        failure: Ordering,
    ) -> Result<u64, u64> {
        AtomicU64::compare_exchange(self, current, new, success, failure)
    }
}

/// Cores are bits 0..8 of every mask.
pub const MAX_CORES: usize = 8;
/// The submission word is `sequence << MASK_BITS | participant mask`.
const MASK_BITS: u32 = 8;
const MASK: u64 = (1 << MASK_BITS) - 1;

const FREE: u64 = 0;
const RUNNING: u64 = 1;
const CONFIGURING: u64 = 2;

/// Why the run lock was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    /// A run is active. Seen by [`PoolState::try_run`] this means a nested or
    /// concurrent run, which waiting would not resolve for a nested one.
    Running,
    /// A short configuration change holds the lock; try again.
    Configuring,
}

/// The pool's shared words.
#[derive(Debug)]
pub struct PoolState<W> {
    lock: W,
    /// Cores that have entered the worker loop (handshake).
    ready: W,
    /// Cores bring-up accepted, core 0 included. A core that becomes ready
    /// after its start timeout is not in here and never takes part.
    admitted: W,
    /// Cores besides the caller that the next submission will include.
    participants: W,
    /// Core that submits runs.
    caller: W,
    submit: W,
    /// Count of submissions, used only by the lock holder. Kept apart so that
    /// [`RunLock::publish`] never reads `submit`: loom remembers only the last
    /// access to a word, and a read there hid the workers' loads from it.
    sequence: W,
    /// Participants that have stopped touching the current job.
    idle: W,
}

impl PoolState<AtomicU64> {
    /// For a `static`.
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self::from_words(
            AtomicU64::new(0),
            AtomicU64::new(0),
            AtomicU64::new(0),
            AtomicU64::new(0),
            AtomicU64::new(0),
            AtomicU64::new(0),
            AtomicU64::new(0),
            AtomicU64::new(0),
        )
    }
}

/// A worker's view of the submissions.
#[derive(Debug)]
pub struct Watcher {
    seen: u64,
}

impl<W: Word> PoolState<W> {
    /// All words must be zero.
    #[allow(clippy::too_many_arguments)]
    pub const fn from_words(
        lock: W,
        ready: W,
        admitted: W,
        participants: W,
        caller: W,
        submit: W,
        sequence: W,
        idle: W,
    ) -> Self {
        Self {
            lock,
            ready,
            admitted,
            participants,
            caller,
            submit,
            sequence,
            idle,
        }
    }

    // ---- worker side ----------------------------------------------------

    /// Start-up handshake: reads the current submission word, *then*
    /// publishes this core as ready.
    pub fn join(&self, core: usize) -> Watcher {
        let watcher = Watcher {
            seen: self.submit.load(Ordering::Acquire),
        };
        self.ready.fetch_or(1 << core, Ordering::Release);
        watcher
    }

    /// `None` while there is no new submission; otherwise whether `core` is
    /// one of its participants. A participant must call [`Self::acknowledge`]
    /// after its last access to the job; anyone else must not touch the job.
    #[inline]
    pub fn poll(&self, watcher: &mut Watcher, core: usize) -> Option<bool> {
        let word = self.submit.load(Ordering::Acquire);
        if word == watcher.seen {
            return None;
        }
        watcher.seen = word;
        Some(word & (1 << core) != 0)
    }

    #[inline]
    pub fn acknowledge(&self, core: usize) {
        self.idle.fetch_or(1 << core, Ordering::Release);
    }

    // ---- readers ---------------------------------------------------------

    pub fn is_ready(&self, core: usize) -> bool {
        self.ready.load(Ordering::Acquire) & (1 << core) != 0
    }

    pub fn admitted(&self) -> u64 {
        self.admitted.load(Ordering::Acquire)
    }

    pub fn participants(&self) -> u64 {
        self.participants.load(Ordering::Acquire)
    }

    pub fn caller(&self) -> usize {
        self.caller.load(Ordering::Acquire) as usize
    }

    /// Whether every core in `mask` has acknowledged the current submission.
    #[inline]
    pub fn all_idle(&self, mask: u64) -> bool {
        self.idle.load(Ordering::Acquire) & mask == mask
    }

    // ---- lock ------------------------------------------------------------

    fn try_lock(&self, kind: u64) -> Result<(), Busy> {
        match self
            .lock
            .compare_exchange(FREE, kind, Ordering::Acquire, Ordering::Relaxed)
        {
            Ok(_) => Ok(()),
            Err(RUNNING) => Err(Busy::Running),
            Err(_) => Err(Busy::Configuring),
        }
    }

    /// One attempt to take the lock for a run.
    #[inline]
    pub fn try_run(&self) -> Result<RunLock<'_, W>, Busy> {
        self.try_lock(RUNNING).map(|()| RunLock { pool: self })
    }

    /// One attempt to take the lock for a configuration change.
    pub fn try_config(&self) -> Result<ConfigLock<'_, W>, Busy> {
        self.try_lock(CONFIGURING)
            .map(|()| ConfigLock { pool: self })
    }
}

/// Exclusive right to submit. Dropping it releases the lock, so drop it only
/// after [`PoolState::all_idle`] for the published mask.
#[derive(Debug)]
pub struct RunLock<'a, W: Word> {
    pool: &'a PoolState<W>,
}

impl<W: Word> RunLock<'_, W> {
    /// The participant set for this submission. It cannot change while the
    /// lock is held.
    #[inline]
    pub fn participants(&self) -> u64 {
        self.pool.participants.load(Ordering::Relaxed)
    }

    /// Publishes a new submission and returns its participant mask. Publish
    /// the job first (release store), then call this, then wake the cores.
    #[inline]
    pub fn publish(&mut self) -> u64 {
        let mask = self.participants() & MASK;
        self.pool.idle.store(0, Ordering::Release);
        let sequence = self.pool.sequence.load(Ordering::Relaxed).wrapping_add(1);
        self.pool.sequence.store(sequence, Ordering::Relaxed);
        let word = (sequence << MASK_BITS) | mask;
        self.pool.submit.store(word, Ordering::Release);
        mask
    }
}

impl<W: Word> Drop for RunLock<'_, W> {
    fn drop(&mut self) {
        self.pool.lock.store(FREE, Ordering::Release);
    }
}

/// Exclusive right to change who takes part. No run is active while held.
#[derive(Debug)]
pub struct ConfigLock<'a, W: Word> {
    pool: &'a PoolState<W>,
}

impl<W: Word> ConfigLock<'_, W> {
    fn set(&self, participants: u64) {
        self.pool
            .participants
            .store(participants, Ordering::Release);
    }

    /// Accepts ready cores (and core 0) into the pool and adds the newly
    /// accepted ones to the participants. Earlier cores are kept.
    pub fn admit(&mut self, mask: u64) {
        let before = self.pool.admitted.load(Ordering::Relaxed);
        let now = before | (mask & MASK);
        self.pool.admitted.store(now, Ordering::Release);
        let fresh = now & !before & !(1 << self.pool.caller());
        self.set(self.pool.participants.load(Ordering::Relaxed) | fresh);
    }

    /// Restricts runs to the caller plus the admitted cores in `mask`.
    /// Returns the participants besides the caller.
    pub fn set_participants(&mut self, mask: u64) -> u64 {
        let parts = mask & self.pool.admitted() & !(1 << self.pool.caller());
        self.set(parts);
        parts
    }

    /// Makes `target` the caller and puts the old caller among the
    /// participants. Returns the old caller's watcher, taken before `target`
    /// can know it is the caller: tell `target` only after this returns.
    /// `None` if `target` is not an admitted core or is already the caller.
    pub fn handoff(&mut self, target: usize) -> Option<Watcher> {
        let old = self.pool.caller();
        if target >= MAX_CORES || target == old || self.pool.admitted() & (1 << target) == 0 {
            return None;
        }
        let watcher = Watcher {
            seen: self.pool.submit.load(Ordering::Acquire),
        };
        let parts = (self.pool.participants.load(Ordering::Relaxed) | (1 << old)) & !(1 << target);
        self.set(parts);
        self.pool.caller.store(target as u64, Ordering::Release);
        Some(watcher)
    }
}

impl<W: Word> Drop for ConfigLock<'_, W> {
    fn drop(&mut self) {
        self.pool.lock.store(FREE, Ordering::Release);
    }
}
