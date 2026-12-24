//! Checked first-fit free-list heap with coalescing over free RAM from the DTB.
//!
//! The free list is an ordered array of (base, end) extents inside a
//! spinlock-protected static, and every arithmetic operation is checked.
//! Requests of [`LARGE_MIN`] and more are first fit from the bottom of memory,
//! smaller ones last fit from the top, so that the hole a large buffer leaves
//! stays whole. Not the other way round: the phone's memory is in pieces with
//! the largest on top, and loading must fill the lower ones first.
//!
//! Small requests (size <= [`SMALL_MAX`], align <= 16) are served from
//! per-size-class lists carved out of [`ARENA_BYTES`] arenas taken from the
//! main list. A freed small chunk goes back on its class list (the link is
//! stored in the first 8 bytes of the free chunk). Without this, dropping a
//! model's tokenizer (hundreds of thousands of short strings and map nodes)
//! left more non-adjacent holes than the main table can describe, and the
//! overflow was lost (Phase 18 H18-07, ~17 MB per model switch). Arena memory
//! is never returned to the main list; it stays counted as free. Out-of-memory returns null so
//! `try_reserve` reports an error; `alloc_error_handler` handles infallible
//! allocation failure in the kernel crate.

use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::fdt::MemoryRegion;

/// Free-list capacity. Must comfortably exceed the number of free holes that
/// load/unload fragmentation can create: on the phone (alioth) a 64-entry
/// table overflowed while a model was dropped and ~17.8 MB of freed memory
/// was silently lost (Phase 18 H18-07). 4096 entries cost 64 KiB of .bss.
pub const MAX_FREE_BLOCKS: usize = 4096;
const MIN_ALIGN: u64 = 16;
/// Largest request served by the small-object classes.
pub const SMALL_MAX: u64 = 1024;
/// Bytes carved from the main list each time a class needs more chunks.
pub const ARENA_BYTES: u64 = 64 * 1024;
/// Smallest request placed from the bottom of memory up.
pub const LARGE_MIN: u64 = 1 << 20;
const SMALL_CLASSES: usize = (SMALL_MAX / MIN_ALIGN) as usize;

/// One small size class: an intrusive LIFO free list plus a bump region of
/// the class's current arena.
#[derive(Clone, Copy, Debug)]
struct SmallClass {
    free_head: u64,
    bump: u64,
    bump_end: u64,
}

impl SmallClass {
    const EMPTY: Self = Self {
        free_head: 0,
        bump: 0,
        bump_end: 0,
    };
}

#[derive(Clone, Copy, Debug)]
struct State {
    blocks: [(u64, u64); MAX_FREE_BLOCKS],
    count: usize,
    total_bytes: u64,
    /// Bytes that could not be returned to the free list because the table
    /// was full. Never silently dropped: reported through `HeapStats`.
    lost_bytes: u64,
    small: [SmallClass; SMALL_CLASSES],
    /// Bytes held by small classes that are free (lists + unused bump).
    small_free_bytes: u64,
    initialized: bool,
}

impl State {
    const fn new() -> Self {
        Self {
            blocks: [(0, 0); MAX_FREE_BLOCKS],
            count: 0,
            total_bytes: 0,
            lost_bytes: 0,
            small: [SmallClass::EMPTY; SMALL_CLASSES],
            small_free_bytes: 0,
            initialized: false,
        }
    }
}

struct LockedState {
    lock: AtomicBool,
    state: UnsafeCell<State>,
}

// SAFETY: all access to `state` is serialised by `lock`; `with_state` is the
// only place a mutable reference is created and it holds the lock for its
// entire lifetime.
unsafe impl Sync for LockedState {}

static HEAP: LockedState = LockedState {
    lock: AtomicBool::new(false),
    state: UnsafeCell::new(State::new()),
};

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    while HEAP
        .lock
        .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        core::hint::spin_loop();
    }
    // SAFETY: the spinlock is held exclusively; no other thread can access
    // the inner State until we store `false` below. `f` is infallible (does
    // not panic), so the unlock always runs.
    let result = f(unsafe { &mut *HEAP.state.get() });
    HEAP.lock.store(false, Ordering::Release);
    result
}

fn align_up(value: u64, align: u64) -> Option<u64> {
    let mask = align.checked_sub(1)?;
    value.checked_add(mask).map(|v| v & !mask)
}

fn round_size(size: usize) -> Option<u64> {
    let size = u64::try_from(size).ok()?.max(1);
    align_up(size, MIN_ALIGN)
}

/// Inserts `[base, end)` into the sorted free list, merging with immediate
/// neighbours. Returns false if the fixed-size table is full and cannot merge.
fn add_free(state: &mut State, base: u64, end: u64) -> bool {
    if base >= end {
        return true;
    }
    // Find the first block whose base is greater than `base`.
    let mut pos = 0usize;
    while pos < state.count && state.blocks[pos].0 < base {
        pos += 1;
    }
    let merge_left = pos > 0 && state.blocks[pos - 1].1 == base;
    let merge_right = pos < state.count && state.blocks[pos].0 == end;
    match (merge_left, merge_right) {
        (true, true) => {
            state.blocks[pos - 1].1 = state.blocks[pos].1;
            // Remove block at `pos`.
            for i in pos..state.count - 1 {
                state.blocks[i] = state.blocks[i + 1];
            }
            state.count -= 1;
            true
        }
        (true, false) => {
            state.blocks[pos - 1].1 = end;
            true
        }
        (false, true) => {
            state.blocks[pos].0 = base;
            true
        }
        (false, false) => {
            if pos > 0 && state.blocks[pos - 1].1 > base {
                // Overlapping free region (should not happen); ignore to keep
                // the list non-overlapping.
                return false;
            }
            if state.count >= MAX_FREE_BLOCKS {
                state.lost_bytes = state.lost_bytes.saturating_add(end - base);
                return false;
            }
            for i in (pos..state.count).rev() {
                state.blocks[i + 1] = state.blocks[i];
            }
            state.blocks[pos] = (base, end);
            state.count += 1;
            true
        }
    }
}

fn allocate_from(state: &mut State, size: u64, align: u64) -> Option<u64> {
    let align = align.max(MIN_ALIGN);
    if size < LARGE_MIN {
        return allocate_from_top(state, size, align);
    }
    for i in 0..state.count {
        let (base, end) = state.blocks[i];
        let Some(start) = align_up(base, align) else {
            continue;
        };
        let Some(alloc_end) = start.checked_add(size) else {
            continue;
        };
        if alloc_end > end {
            continue;
        }
        // Remove the chosen block and return its remains.
        for j in i..state.count - 1 {
            state.blocks[j] = state.blocks[j + 1];
        }
        state.count -= 1;
        add_free(state, base, start);
        add_free(state, alloc_end, end);
        return Some(start);
    }
    None
}

/// Last fit, at the end of its block.
fn allocate_from_top(state: &mut State, size: u64, align: u64) -> Option<u64> {
    for i in (0..state.count).rev() {
        let (base, end) = state.blocks[i];
        let Some(start) = end.checked_sub(size).map(|s| s & !(align - 1)) else {
            continue;
        };
        if start < base {
            continue;
        }
        for j in i..state.count - 1 {
            state.blocks[j] = state.blocks[j + 1];
        }
        state.count -= 1;
        add_free(state, base, start);
        add_free(state, start + size, end);
        return Some(start);
    }
    None
}

/// Size class index for a rounded size, if it is served by the small classes.
fn small_class(size: u64, align: u64) -> Option<usize> {
    if size == 0 || size > SMALL_MAX || align > MIN_ALIGN {
        return None;
    }
    usize::try_from(size / MIN_ALIGN - 1).ok()
}

/// Pops a chunk of class `c` (chunk size `(c + 1) * 16`), refilling the bump
/// region from the main list when the class is empty.
fn small_alloc(state: &mut State, c: usize) -> Option<u64> {
    let size = (c as u64 + 1) * MIN_ALIGN;
    let head = state.small[c].free_head;
    if head != 0 {
        // SAFETY: `head` is a chunk of this class that was freed by
        // `small_free`, which wrote the next link into its first 8 bytes;
        // chunks are 16-byte aligned, at least 16 bytes long and inside
        // identity-mapped heap RAM owned by the allocator while free.
        let next = unsafe { read_link(head) };
        state.small[c].free_head = next;
        state.small_free_bytes -= size;
        return Some(head);
    }
    let class = state.small[c];
    if class.bump_end - class.bump < size {
        // Fewer than `size` bytes remain in the current arena: they can never
        // be handed out, so stop counting them as free, then take a new arena.
        let waste = class.bump_end - class.bump;
        let arena = allocate_from(state, ARENA_BYTES, MIN_ALIGN)?;
        state.small_free_bytes = state.small_free_bytes - waste + ARENA_BYTES;
        state.small[c].bump = arena;
        state.small[c].bump_end = arena + ARENA_BYTES;
    }
    let class = &mut state.small[c];
    let chunk = class.bump;
    class.bump += size;
    state.small_free_bytes -= size;
    Some(chunk)
}

fn small_free(state: &mut State, c: usize, addr: u64) {
    let size = (c as u64 + 1) * MIN_ALIGN;
    // SAFETY: `addr` came from `small_alloc` for this class (GlobalAlloc
    // contract: same layout -> same class), so it is a 16-byte aligned chunk
    // of at least 16 bytes in heap RAM that the caller no longer uses.
    unsafe { write_link(addr, state.small[c].free_head) };
    state.small[c].free_head = addr;
    state.small_free_bytes += size;
}

/// Reads the free-list link stored at `addr`.
///
/// # Safety
/// `addr` must be an 8-byte aligned, readable chunk owned by the allocator.
unsafe fn read_link(addr: u64) -> u64 {
    // SAFETY: guaranteed by the caller.
    unsafe { ptr::read(ptr::with_exposed_provenance::<u64>(addr as usize)) }
}

/// Writes the free-list link `next` at `addr`.
///
/// # Safety
/// `addr` must be an 8-byte aligned, writable chunk owned by the allocator.
unsafe fn write_link(addr: u64, next: u64) {
    // SAFETY: guaranteed by the caller.
    unsafe { ptr::write(ptr::with_exposed_provenance_mut::<u64>(addr as usize), next) }
}

/// Zero-sized global allocator handle; state lives in this module.
#[derive(Debug, Default, Clone, Copy)]
pub struct HeapAllocator;

impl HeapAllocator {
    pub const fn new() -> Self {
        Self
    }
}

/// Initialises the heap from free regions (already excluding kernel, DTB,
/// reserved-memory and framebuffer). Returns true if at least one block was
/// accepted.
pub fn init(regions: &[MemoryRegion]) -> bool {
    with_state(|state| {
        // Reset in place: `State::new()` would build a 64 KiB temporary on
        // the (small) boot stack.
        state.count = 0;
        state.total_bytes = 0;
        state.lost_bytes = 0;
        state.small = [SmallClass::EMPTY; SMALL_CLASSES];
        state.small_free_bytes = 0;
        state.initialized = true;
        for region in regions {
            let Some(base) = align_up(region.base, MIN_ALIGN) else {
                continue;
            };
            let raw_end = region.base.saturating_add(region.size);
            let end = raw_end & !(MIN_ALIGN - 1);
            if base >= end {
                continue;
            }
            if add_free(state, base, end) {
                state.total_bytes = state.total_bytes.saturating_add(end - base);
            }
        }
        state.count > 0
    })
}

/// Snapshot of heap accounting for diagnostics/self-tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeapStats {
    pub total_bytes: u64,
    pub free_bytes: u64,
    /// Number of entries in the main free table.
    pub blocks: usize,
    /// Freed bytes lost because the free-list table was full (should be 0).
    pub lost_bytes: u64,
    /// Bytes of the largest contiguous free extent: the largest main
    /// free-table entry, a small-class bump tail, or (as a lower bound for a
    /// non-empty class free list) one free chunk of that class.
    pub largest_free_block: u64,
    /// Total number of free blocks: main free-table entries, non-empty
    /// small-class bump tails, and chunks on the small-class free lists.
    pub free_blocks: usize,
    pub initialized: bool,
}

/// Largest contiguous free range and total free-block count derived from the
/// existing free table, small-class free lists and bump regions. Pure over
/// `State`; does not modify allocator state.
fn free_summary(state: &State) -> (u64, usize) {
    let mut largest = 0u64;
    let mut count = state.count;
    for i in 0..state.count {
        let (base, end) = state.blocks[i];
        largest = largest.max(end.saturating_sub(base));
    }
    for (c, class) in state.small.iter().enumerate() {
        let bump_free = class.bump_end.saturating_sub(class.bump);
        if bump_free > 0 {
            largest = largest.max(bump_free);
            count = count.saturating_add(1);
        }
        if class.free_head != 0 {
            largest = largest.max((c as u64 + 1) * MIN_ALIGN);
            let mut chunk = class.free_head;
            while chunk != 0 {
                count = count.saturating_add(1);
                // SAFETY: `chunk` is on this size class's free list, so it is
                // an 8-byte-aligned, readable free chunk whose first 8 bytes
                // hold the next link written by `small_free`.
                chunk = unsafe { read_link(chunk) };
            }
        }
    }
    (largest, count)
}

/// Sizes of the free blocks of at least 64 KiB in the order a large request
/// tries them, as many as `out` holds. Returns how many.
pub fn free_blocks(out: &mut [u64]) -> usize {
    with_state(|state| list_free(state, out))
}

fn list_free(state: &State, out: &mut [u64]) -> usize {
    let mut n = 0;
    for &(base, end) in &state.blocks[..state.count] {
        if end - base >= 64 << 10 && n < out.len() {
            out[n] = end - base;
            n += 1;
        }
    }
    n
}

pub fn stats() -> HeapStats {
    with_state(|state| {
        let mut free = 0u64;
        for i in 0..state.count {
            free = free.saturating_add(state.blocks[i].1 - state.blocks[i].0);
        }
        let (largest_free_block, free_blocks) = free_summary(state);
        HeapStats {
            total_bytes: state.total_bytes,
            free_bytes: free.saturating_add(state.small_free_bytes),
            blocks: state.count,
            lost_bytes: state.lost_bytes,
            largest_free_block,
            free_blocks,
            initialized: state.initialized,
        }
    })
}

// SAFETY: `alloc` returns null on failure and only hands out non-overlapping
// ranges inside identity-mapped RAM with the requested size/alignment; `dealloc`
// returns the matching range derived from the same `Layout` contract. All
// free-list state is protected by the module spinlock.
unsafe impl GlobalAlloc for HeapAllocator {
    // SAFETY: caller passes a valid non-zero-size Layout per GlobalAlloc; this
    // implementation never dereferences the layout and returns null on OOM.
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(size) = round_size(layout.size()) else {
            return ptr::null_mut();
        };
        let align = u64::try_from(layout.align()).unwrap_or(u64::MAX);
        match with_state(|state| {
            if !state.initialized {
                return None;
            }
            match small_class(size, align) {
                Some(c) => small_alloc(state, c),
                None => allocate_from(state, size, align),
            }
        }) {
            Some(addr) => ptr::without_provenance_mut(addr as usize),
            None => ptr::null_mut(),
        }
    }

    // SAFETY: caller guarantees `pointer` came from `alloc` with this exact
    // layout; the range lies inside identity-mapped RAM and is returned to the
    // coalescing free list.
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if pointer.is_null() {
            return;
        }
        let Some(size) = round_size(layout.size()) else {
            return;
        };
        let Some(end) = (pointer as u64).checked_add(size) else {
            return;
        };
        with_state(|state| {
            if state.initialized {
                let align = u64::try_from(layout.align()).unwrap_or(u64::MAX);
                match small_class(size, align) {
                    Some(c) => small_free(state, c, pointer as u64),
                    None => {
                        add_free(state, pointer as u64, end);
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    fn fresh(regions: &[(u64, u64)]) -> State {
        let mut state = State::new();
        state.initialized = true;
        for &(base, end) in regions {
            assert!(add_free(&mut state, base, end));
        }
        state
    }

    #[test]
    fn many_scattered_frees_are_kept_not_lost() {
        // Allocate 2000 small blocks, free every other one (2000/2 holes that
        // cannot coalesce), then free the rest: everything must come back as
        // one block with nothing lost. A 64-entry table lost memory here.
        let mut state = fresh(&[(0x1000, 0x1000 + 0x100_0000)]);
        let mut ptrs = [0u64; 2000];
        for p in ptrs.iter_mut() {
            *p = allocate_from(&mut state, 64, 16).unwrap();
        }
        for p in ptrs.iter().step_by(2) {
            add_free(&mut state, *p, *p + 64);
        }
        assert!(state.count > 64);
        for p in ptrs.iter().skip(1).step_by(2) {
            add_free(&mut state, *p, *p + 64);
        }
        assert_eq!(state.lost_bytes, 0);
        assert_eq!(state.count, 1);
        assert_eq!(state.blocks[0], (0x1000, 0x1000 + 0x100_0000));
    }

    /// Real, 16-byte aligned backing memory for tests that touch chunks.
    fn backing(bytes: usize) -> (std::vec::Vec<u128>, u64, u64) {
        let buf = std::vec![0u128; bytes / 16];
        let base = buf.as_ptr() as u64;
        (buf, base, base + bytes as u64)
    }

    fn free_total(state: &State) -> u64 {
        let main: u64 = state.blocks[..state.count].iter().map(|(b, e)| e - b).sum();
        main + state.small_free_bytes
    }

    #[test]
    fn tokenizer_like_churn_returns_every_byte() {
        // 200k interleaved short strings + medium buffers, freed in a
        // different order (what dropping a model's tokenizer does). Before
        // the small classes, this overflowed the main table and lost memory.
        let (_buf, base, end) = backing(64 << 20);
        let mut state = fresh(&[(base, end)]);
        let before = free_total(&state);
        let mut holes_after_first = 0;
        for round in 0..3 {
            let mut small = std::vec::Vec::new();
            let mut medium = std::vec::Vec::new();
            for i in 0..200_000u64 {
                let size = 16 * (1 + (i * 7 + round) % 8);
                let c = small_class(size, 16).unwrap();
                small.push((c, small_alloc(&mut state, c).unwrap()));
                if i % 50 == 0 {
                    let size = 2048 + (i % 7) * 512;
                    medium.push((allocate_from(&mut state, size, 16).unwrap(), size));
                }
            }
            for (i, (c, p)) in small.iter().enumerate() {
                if i % 2 == 0 {
                    small_free(&mut state, *c, *p);
                }
            }
            for (p, size) in medium.iter().rev() {
                assert!(add_free(&mut state, *p, p + size));
            }
            for (i, (c, p)) in small.iter().enumerate() {
                if i % 2 == 1 {
                    small_free(&mut state, *c, *p);
                }
            }
            assert_eq!(state.lost_bytes, 0, "round {round}");
            let after = free_total(&state);
            // Only arena tails smaller than one chunk may be unaccounted.
            assert!(
                before - after < 8 * SMALL_MAX * SMALL_CLASSES as u64,
                "round {round}"
            );
            // Arenas stay in place, so holes remain between them, but a
            // repeat of the same workload must not fragment further.
            if round == 0 {
                holes_after_first = state.count;
            }
            assert!(
                state.count <= holes_after_first,
                "round {round}: {}",
                state.count
            );
            assert!(state.count < MAX_FREE_BLOCKS / 8);
        }
    }

    #[test]
    fn small_chunks_are_reused_lifo_and_aligned() {
        let (_buf, base, end) = backing(1 << 20);
        let mut state = fresh(&[(base, end)]);
        let c = small_class(48, 16).unwrap();
        let a = small_alloc(&mut state, c).unwrap();
        let b = small_alloc(&mut state, c).unwrap();
        assert_eq!(a % 16, 0);
        assert_eq!(b, a + 48);
        small_free(&mut state, c, a);
        assert_eq!(small_alloc(&mut state, c).unwrap(), a);
        assert_eq!(small_class(SMALL_MAX + 16, 16), None);
        assert_eq!(small_class(64, 32), None);
    }

    #[test]
    fn a_full_table_counts_lost_bytes() {
        let mut state = fresh(&[]);
        for i in 0..MAX_FREE_BLOCKS as u64 {
            assert!(add_free(&mut state, i * 0x100, i * 0x100 + 0x10));
        }
        let base = MAX_FREE_BLOCKS as u64 * 0x100;
        assert!(!add_free(&mut state, base, base + 0x40));
        assert_eq!(state.lost_bytes, 0x40);
    }

    /// The phone's case, on its memory map (2026-12-24) and with buffers of the
    /// size of Loyal's: weights, a chat of 2048 tokens, its cache made smaller,
    /// small buffers meanwhile, a second session, and the old size back.
    #[test]
    fn a_large_hole_stays_whole_while_small_buffers_come_and_go() {
        const MB: u64 = 1 << 20;
        let map = [
            (0x8089_4000, 0xc000),
            (0x808a_8000, 0x5_8000),
            (0x85e0_0000, 0x40_0000),
            (0x8681_c000, 0xe_4000),
            (0x9270_0000, 0x8a4_b000),
            (0x9b14_d000, 0xeb_3000),
            (0x9e40_0000, 0x1c8_0000),
            (0xa187_dbc0, 0xe58_1440),
            (0xb140_0000, 0xa70_0000),
            (0x2_2140_0000, 0x5ec0_0000u64),
        ]
        .map(|(base, size)| (base, base + size));
        let mut state = fresh(&map);
        let take = |state: &mut State, bytes| allocate_from(state, bytes, 16);
        // The CPU's part of the weights and the tokenizer, 1.42 GB.
        for _ in 0..64 {
            take(&mut state, 20 * MB).unwrap();
            for _ in 0..32 {
                take(&mut state, ARENA_BYTES).unwrap();
            }
        }
        let recurrent = take(&mut state, 150 * MB).unwrap();
        let cache = take(&mut state, 256 * MB).unwrap();
        take(&mut state, 150 * MB).unwrap();
        assert_ne!(recurrent, cache);
        add_free(&mut state, cache, cache + 256 * MB);
        let small = take(&mut state, 64 * MB).unwrap();
        for i in 1..40 {
            take(&mut state, i * 16_000).unwrap();
        }
        let second = take(&mut state, 150 * MB).unwrap();
        add_free(&mut state, second, second + 150 * MB);
        add_free(&mut state, small, small + 64 * MB);
        assert_eq!(take(&mut state, 256 * MB), Some(cache));
        assert_eq!(state.lost_bytes, 0);
    }

    #[test]
    fn free_blocks_are_listed_from_the_bottom_without_the_small_ones() {
        let state = fresh(&[
            (0x10_0000, 0x11_0000),
            (0x20_0000, 0x20_1000),
            (0x30_0000, 0x34_0000),
        ]);
        let mut out = [0u64; 4];
        assert_eq!(list_free(&state, &mut out), 2);
        assert_eq!(out[..2], [0x1_0000, 0x4_0000]);
        assert_eq!(list_free(&state, &mut out[..1]), 1);
    }

    #[test]
    fn largest_free_block_tracks_free_table_and_bump_regions() {
        let mut state = fresh(&[(0x1000, 0x1100), (0x2000, 0x2300), (0x3000, 0x3200)]);
        assert_eq!(free_summary(&state), (0x300, 3));
        // A small request takes the last block that holds it, here all of it.
        let p = allocate_from(&mut state, 0x200, 16).unwrap();
        assert_eq!(free_summary(&state), (0x300, 2));
        // Returning it brings the third block back.
        assert!(add_free(&mut state, p, p + 0x200));
        assert_eq!(free_summary(&state), (0x300, 3));

        // A small-class bump tail is itself a contiguous free range.
        let mut bump_state = fresh(&[]);
        bump_state.small[0].bump = 0x8000;
        bump_state.small[0].bump_end = 0x8800;
        bump_state.small_free_bytes = 0x800;
        assert_eq!(free_summary(&bump_state), (0x800, 1));
        // A larger bump tail wins over a smaller main-table extent.
        bump_state.blocks[0] = (0x1000, 0x1200);
        bump_state.count = 1;
        assert_eq!(free_summary(&bump_state), (0x800, 2));
    }
}
