//! Unified memory accounting ledger (Phase 20 frozen contract 5).
//!
//! Everything is fixed-size and allocation-free (`no_std`). All arithmetic is
//! saturating so a corrupt or extreme measurement can never panic or wrap.
//!
//! Admission is deliberately conservative:
//! * `bytes` must fit in the remaining budget headroom when a budget is known;
//! * `bytes` must fit in the largest known contiguous free block when a
//!   largest-free-block measurement is available. Total free memory alone never
//!   proves that a contiguous allocation fits.

/// Accounting category for every byte the engine manages.
///
/// The discriminant order is frozen (Phase 20, Wave 2, contract 5). Repacked
/// weights are reported under [`MemCategory::RepackedWeights`], never
/// double-counted under [`MemCategory::Weights`].
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MemCategory {
    Weights = 0,
    RepackedWeights = 1,
    Tokenizer = 2,
    Metadata = 3,
    KvCache = 4,
    RecurrentState = 5,
    ConvHistory = 6,
    Scratch = 7,
    WorkerLocal = 8,
    BackendBuffers = 9,
    StorageCache = 10,
    Temporary = 11,
}

impl MemCategory {
    /// Number of categories (frozen at 12).
    pub const COUNT: usize = 12;

    /// All categories in frozen order.
    pub const ALL: [MemCategory; Self::COUNT] = [
        MemCategory::Weights,
        MemCategory::RepackedWeights,
        MemCategory::Tokenizer,
        MemCategory::Metadata,
        MemCategory::KvCache,
        MemCategory::RecurrentState,
        MemCategory::ConvHistory,
        MemCategory::Scratch,
        MemCategory::WorkerLocal,
        MemCategory::BackendBuffers,
        MemCategory::StorageCache,
        MemCategory::Temporary,
    ];

    /// Index into [`MemoryLedger::bytes`].
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Human-readable name for display.
    pub const fn name(self) -> &'static str {
        match self {
            MemCategory::Weights => "weights",
            MemCategory::RepackedWeights => "repacked-weights",
            MemCategory::Tokenizer => "tokenizer",
            MemCategory::Metadata => "metadata",
            MemCategory::KvCache => "kv-cache",
            MemCategory::RecurrentState => "recurrent-state",
            MemCategory::ConvHistory => "conv-history",
            MemCategory::Scratch => "scratch",
            MemCategory::WorkerLocal => "worker-local",
            MemCategory::BackendBuffers => "backend-buffers",
            MemCategory::StorageCache => "storage-cache",
            MemCategory::Temporary => "temporary",
        }
    }
}

/// Per-category memory ledger with peak tracking, observed heap facts and an
/// admission check.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryLedger {
    /// Live bytes per [`MemCategory`], indexed by [`MemCategory::index`].
    pub bytes: [u64; MemCategory::COUNT],
    /// Peak of [`Self::live`] observed after any [`Self::add`].
    pub peak_live: u64,
    /// Allocatable heap still free, when measured.
    pub heap_free: Option<u64>,
    /// Largest contiguous free block, when measured.
    pub largest_free_block: Option<u64>,
    /// Bytes lost to fragmentation/allocator overhead, when measured.
    pub lost_bytes: Option<u64>,
    /// Maximum live bytes the engine may hold, when configured.
    pub budget: Option<u64>,
    /// Number of [`Self::admit`] calls refused.
    pub admission_refusals: u32,
}

impl MemoryLedger {
    /// Creates an empty ledger with every observation unset.
    pub const fn new() -> Self {
        Self {
            bytes: [0; MemCategory::COUNT],
            peak_live: 0,
            heap_free: None,
            largest_free_block: None,
            lost_bytes: None,
            budget: None,
            admission_refusals: 0,
        }
    }

    /// Total live bytes across all categories (saturating).
    pub fn live(&self) -> u64 {
        self.bytes
            .iter()
            .fold(0u64, |acc, &b| acc.saturating_add(b))
    }

    /// Live bytes in one category.
    pub fn category(&self, category: MemCategory) -> u64 {
        self.bytes[category.index()]
    }

    /// Adds `bytes` to `category` (saturating) and updates `peak_live`.
    /// Returns the new category total.
    pub fn add(&mut self, category: MemCategory, bytes: u64) -> u64 {
        let idx = category.index();
        self.bytes[idx] = self.bytes[idx].saturating_add(bytes);
        let live = self.live();
        if live > self.peak_live {
            self.peak_live = live;
        }
        self.bytes[idx]
    }

    /// Subtracts `bytes` from `category` (saturating at zero). `peak_live` is
    /// not lowered. Returns the new category total.
    pub fn sub(&mut self, category: MemCategory, bytes: u64) -> u64 {
        let slot = &mut self.bytes[category.index()];
        *slot = slot.saturating_sub(bytes);
        *slot
    }

    /// Admission check for an allocation of `bytes`.
    ///
    /// Refuses when `bytes` exceeds the remaining budget headroom, or when
    /// `bytes` exceeds the largest known contiguous free block. Increments
    /// `admission_refusals` on every refusal.
    pub fn admit(&mut self, bytes: u64) -> bool {
        let over_budget = match self.budget {
            Some(budget) => bytes > budget.saturating_sub(self.live()),
            None => false,
        };
        let fragmented = match self.largest_free_block {
            Some(largest) => bytes > largest,
            None => false,
        };
        if over_budget || fragmented {
            self.admission_refusals = self.admission_refusals.saturating_add(1);
            false
        } else {
            true
        }
    }
}

/// Decision for a sequence of contiguous allocations (for example the shard
/// buffers of a split GGUF model).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContiguousAdmission {
    /// Every allocation fits the budget headroom and the largest free block.
    Admitted,
    /// The allocation at `index` was refused; its byte count and the
    /// observations that caused the refusal are reported.
    Refused {
        index: usize,
        bytes: u64,
        largest_free_block: Option<u64>,
        budget_headroom: Option<u64>,
    },
}

/// Pure admission decision for a list of contiguous allocation sizes.
///
/// Uses a fresh [`MemoryLedger`] configured with `budget` and
/// `largest_free_block`; each allocation is checked with [`MemoryLedger::admit`]
/// and, once admitted, added to the ledger's live total so later allocations
/// see the remaining budget headroom. The first refusal stops the sequence.
/// Total free memory is never an input: without a `largest_free_block`
/// observation only the budget limits admission.
pub fn admit_contiguous(
    sizes: &[u64],
    budget: Option<u64>,
    largest_free_block: Option<u64>,
) -> ContiguousAdmission {
    let mut ledger = MemoryLedger::new();
    ledger.budget = budget;
    ledger.largest_free_block = largest_free_block;
    for (index, &bytes) in sizes.iter().enumerate() {
        if !ledger.admit(bytes) {
            return ContiguousAdmission::Refused {
                index,
                bytes,
                largest_free_block,
                budget_headroom: budget.map(|b| b.saturating_sub(ledger.live())),
            };
        }
        ledger.add(MemCategory::Temporary, bytes);
        // The shard may be carved out of the largest block: only
        // `largest - bytes` of it is known to remain contiguous (other blocks
        // are not tracked), so later shards are checked against that lower
        // bound rather than the same block again.
        ledger.largest_free_block = ledger.largest_free_block.map(|l| l.saturating_sub(bytes));
    }
    ContiguousAdmission::Admitted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admit_contiguous_does_not_reuse_the_largest_block_for_every_shard() {
        // Two 60-byte shards cannot both come out of one 100-byte block.
        assert!(matches!(
            admit_contiguous(&[60, 60], None, Some(100)),
            ContiguousAdmission::Refused { index: 1, .. }
        ));
        assert_eq!(
            admit_contiguous(&[60, 40], None, Some(100)),
            ContiguousAdmission::Admitted
        );
    }

    #[test]
    fn categories_have_frozen_order_and_names() {
        assert_eq!(MemCategory::COUNT, 12);
        assert_eq!(MemCategory::ALL.len(), MemCategory::COUNT);
        for (i, cat) in MemCategory::ALL.iter().enumerate() {
            assert_eq!(cat.index(), i);
            assert!(!cat.name().is_empty());
        }
        assert_eq!(MemCategory::Weights as u8, 0);
        assert_eq!(MemCategory::RepackedWeights as u8, 1);
        assert_eq!(MemCategory::Temporary as u8, 11);
    }

    #[test]
    fn add_and_sub_are_saturating_and_track_peak() {
        let mut l = MemoryLedger::new();
        assert_eq!(l.live(), 0);
        assert_eq!(l.peak_live, 0);

        l.add(MemCategory::Weights, 100);
        l.add(MemCategory::KvCache, 50);
        assert_eq!(l.category(MemCategory::Weights), 100);
        assert_eq!(l.category(MemCategory::KvCache), 50);
        assert_eq!(l.live(), 150);
        assert_eq!(l.peak_live, 150);

        l.sub(MemCategory::KvCache, 30);
        assert_eq!(l.live(), 120);
        assert_eq!(l.peak_live, 150);

        // Sub saturates at zero; peak stays at its high-water mark.
        l.sub(MemCategory::KvCache, 1_000);
        assert_eq!(l.category(MemCategory::KvCache), 0);
        assert_eq!(l.peak_live, 150);

        // Add saturates instead of wrapping.
        l.add(MemCategory::Weights, u64::MAX);
        assert_eq!(l.category(MemCategory::Weights), u64::MAX);
        assert_eq!(l.live(), u64::MAX);
        assert_eq!(l.peak_live, u64::MAX);

        // Sum across categories also saturates.
        l.add(MemCategory::Scratch, u64::MAX);
        assert_eq!(l.live(), u64::MAX);
        assert_eq!(l.peak_live, u64::MAX);
    }

    #[test]
    fn admit_refuses_on_fragmentation_even_when_free_is_enough() {
        let mut l = MemoryLedger::new();
        l.heap_free = Some(64 * 1024);
        l.largest_free_block = Some(4 * 1024);
        l.budget = Some(1024 * 1024);

        // Total free is 64 KiB, but only one contiguous 4 KiB block exists.
        assert!(!l.admit(8 * 1024));
        assert_eq!(l.admission_refusals, 1);
        assert!(l.admit(4 * 1024));
        assert_eq!(l.admission_refusals, 1);
    }

    #[test]
    fn admit_checks_budget_headroom_and_counts_refusals() {
        let mut l = MemoryLedger::new();
        l.budget = Some(100);
        l.add(MemCategory::Weights, 60);

        assert!(l.admit(40));
        assert!(!l.admit(41));
        assert_eq!(l.admission_refusals, 1);

        // Both constraints can refuse; the counter saturates.
        l.largest_free_block = Some(10);
        assert!(!l.admit(20));
        assert_eq!(l.admission_refusals, 2);
        l.admission_refusals = u32::MAX;
        assert!(!l.admit(20));
        assert_eq!(l.admission_refusals, u32::MAX);

        // No budget and no largest-free-block observation: admitted.
        let mut open = MemoryLedger::new();
        assert!(open.admit(u64::MAX));
        assert_eq!(open.admission_refusals, 0);
    }

    #[test]
    fn admit_does_not_consume_budget_by_itself() {
        let mut l = MemoryLedger::new();
        l.budget = Some(100);
        assert!(l.admit(100));
        assert!(l.admit(100));
        assert_eq!(l.live(), 0);
        assert_eq!(l.admission_refusals, 0);
    }

    #[test]
    fn contiguous_admission_checks_each_shard_against_largest_free_block() {
        // Total budget is ample, but the largest contiguous free block is
        // smaller than the second shard; free memory alone must not admit it.
        let decision = admit_contiguous(
            &[4 * 1024, 8 * 1024, 1024],
            Some(1024 * 1024),
            Some(4 * 1024),
        );
        assert_eq!(
            decision,
            ContiguousAdmission::Refused {
                index: 1,
                bytes: 8 * 1024,
                largest_free_block: Some(4 * 1024),
                budget_headroom: Some(1024 * 1024 - 4 * 1024),
            }
        );
    }

    #[test]
    fn contiguous_admission_accounts_for_prior_shards_in_budget_headroom() {
        // Each shard fits alone, but the third exceeds the remaining budget.
        let decision = admit_contiguous(&[40, 40, 30], Some(100), Some(1000));
        assert_eq!(
            decision,
            ContiguousAdmission::Refused {
                index: 2,
                bytes: 30,
                largest_free_block: Some(1000),
                budget_headroom: Some(20),
            }
        );
        assert_eq!(
            admit_contiguous(&[40, 40, 20], Some(100), Some(1000)),
            ContiguousAdmission::Admitted
        );
        assert_eq!(
            admit_contiguous(&[], Some(0), Some(0)),
            ContiguousAdmission::Admitted
        );
    }

    #[test]
    fn contiguous_admission_without_observations_admits_everything() {
        assert_eq!(
            admit_contiguous(&[u64::MAX, u64::MAX], None, None),
            ContiguousAdmission::Admitted
        );
        // A budget still applies even when the largest free block is unknown.
        assert_eq!(
            admit_contiguous(&[10, 10], Some(15), None),
            ContiguousAdmission::Refused {
                index: 1,
                bytes: 10,
                largest_free_block: None,
                budget_headroom: Some(5),
            }
        );
    }
}
