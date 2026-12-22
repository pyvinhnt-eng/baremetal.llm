//! Instrumented global allocator wrapper shared by all editions.
//!
//! `CountingAlloc<A>` forwards to `A` and tracks live and peak bytes so the
//! Android, hosted and bare-metal builds report engine-allocated memory the
//! same way. Install with `#[global_allocator]`.

use core::alloc::{GlobalAlloc, Layout};
use core::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug)]
pub struct CountingAlloc<A> {
    inner: A,
    live: AtomicU64,
    peak: AtomicU64,
    alloc_calls: AtomicU64,
    allocated_bytes: AtomicU64,
    alloc_failures: AtomicU64,
}

impl<A> CountingAlloc<A> {
    pub const fn new(inner: A) -> Self {
        Self {
            inner,
            live: AtomicU64::new(0),
            peak: AtomicU64::new(0),
            alloc_calls: AtomicU64::new(0),
            allocated_bytes: AtomicU64::new(0),
            alloc_failures: AtomicU64::new(0),
        }
    }
    pub fn live_bytes(&self) -> u64 {
        self.live.load(Ordering::Relaxed)
    }
    pub fn peak_bytes(&self) -> u64 {
        self.peak.load(Ordering::Relaxed)
    }
    /// Total successful allocation/reallocation calls since start.
    pub fn alloc_calls(&self) -> u64 {
        self.alloc_calls.load(Ordering::Relaxed)
    }
    /// Total requested bytes across successful allocation/reallocation calls.
    pub fn allocated_bytes(&self) -> u64 {
        self.allocated_bytes.load(Ordering::Relaxed)
    }
    /// Total allocation/reallocation calls that returned a null pointer.
    pub fn alloc_failures(&self) -> u64 {
        self.alloc_failures.load(Ordering::Relaxed)
    }
    /// Starts a new measurement window: peak := current live bytes.
    pub fn reset_peak(&self) {
        self.peak
            .store(self.live.load(Ordering::Relaxed), Ordering::Relaxed);
    }
    fn added(&self, n: u64) {
        let now = self.live.fetch_add(n, Ordering::Relaxed) + n;
        self.peak.fetch_max(now, Ordering::Relaxed);
        self.alloc_calls.fetch_add(1, Ordering::Relaxed);
        self.allocated_bytes.fetch_add(n, Ordering::Relaxed);
    }
    fn removed(&self, n: u64) {
        self.live.fetch_sub(n, Ordering::Relaxed);
    }
}

// SAFETY: every method forwards the caller's arguments unchanged to `inner`,
// which upholds `GlobalAlloc`'s contract; the counters are only bookkeeping
// and never influence the returned pointers.
unsafe impl<A: GlobalAlloc> GlobalAlloc for CountingAlloc<A> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarded with the caller's contract (non-zero-size layout).
        let p = unsafe { self.inner.alloc(layout) };
        if !p.is_null() {
            self.added(layout.size() as u64);
        } else {
            self.alloc_failures.fetch_add(1, Ordering::Relaxed);
        }
        p
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: as `alloc`.
        let p = unsafe { self.inner.alloc_zeroed(layout) };
        if !p.is_null() {
            self.added(layout.size() as u64);
        } else {
            self.alloc_failures.fetch_add(1, Ordering::Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: caller guarantees `ptr` came from this allocator with `layout`.
        unsafe { self.inner.dealloc(ptr, layout) };
        self.removed(layout.size() as u64);
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: caller guarantees the `realloc` contract; forwarded as-is.
        let p = unsafe { self.inner.realloc(ptr, layout, new_size) };
        if !p.is_null() {
            self.removed(layout.size() as u64);
            self.added(new_size as u64);
        } else {
            self.alloc_failures.fetch_add(1, Ordering::Relaxed);
        }
        p
    }
}
