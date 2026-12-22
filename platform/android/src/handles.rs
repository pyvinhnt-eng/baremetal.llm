//! Generation-checked handle tables for the JNI boundary (Phase 23.1, P231-JNI-1).
//!
//! Kotlin holds opaque `jlong` handles. Before Phase 23.1 a handle was a raw
//! `Box` pointer: a stale, forged or twice-freed handle, or a free racing an
//! in-flight call, was undefined behaviour that only the Kotlin owner's
//! discipline prevented. Now a handle is an index into a table of `Arc`s plus
//! a generation counter and a kind tag, so:
//!
//! * unknown, stale (freed), zero and wrong-kind handles are rejected with an
//!   error instead of being dereferenced;
//! * freeing is idempotent: a second free of the same handle is a no-op;
//! * a call in progress holds its own `Arc` clone, so a concurrent free only
//!   removes the table entry and the object is dropped when the last call
//!   returns (no use-after-free, no free while generating).
//!
//! No `unsafe` code. Encoding: `tag << 60 | generation << 32 | (index + 1)`,
//! always positive and non-zero.

use std::sync::{Arc, Mutex};

const INDEX_BITS: u32 = 32;
const GEN_BITS: u32 = 28;
const GEN_MASK: u64 = (1 << GEN_BITS) - 1;
const TAG_SHIFT: u32 = INDEX_BITS + GEN_BITS;

/// Which table a handle belongs to; part of the encoded handle so a model
/// handle is never accepted where a session handle is expected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Model = 1,
    Session = 2,
}

struct Slot<T> {
    generation: u64,
    value: Option<Arc<T>>,
}

/// A table of live objects addressed by generation-checked handles.
pub struct HandleTable<T> {
    kind: Kind,
    inner: Mutex<Inner<T>>,
}

struct Inner<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
}

impl<T> std::fmt::Debug for HandleTable<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HandleTable")
            .field("kind", &self.kind)
            .finish()
    }
}

impl<T> HandleTable<T> {
    pub const fn new(kind: Kind) -> Self {
        Self {
            kind,
            inner: Mutex::new(Inner {
                slots: Vec::new(),
                free: Vec::new(),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner<T>> {
        // A panic while holding the lock cannot leave a slot half-updated
        // (each update is a single assignment), so a poisoned lock is safe
        // to keep using.
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Store `value` and return its new handle.
    pub fn insert(&self, value: Arc<T>) -> Result<i64, String> {
        let mut inner = self.lock();
        let index = match inner.free.pop() {
            Some(i) => i,
            None => {
                let i = u32::try_from(inner.slots.len())
                    .ok()
                    .filter(|&i| i < u32::MAX)
                    .ok_or_else(|| "handle table full".to_string())?;
                inner.slots.push(Slot {
                    generation: 1,
                    value: None,
                });
                i
            }
        };
        let slot = &mut inner.slots[index as usize];
        slot.value = Some(value);
        Ok(encode(self.kind, slot.generation, index))
    }

    /// Clone the `Arc` behind `handle`, or explain why the handle is invalid.
    pub fn get(&self, handle: i64) -> Result<Arc<T>, String> {
        let (generation, index) = self.decode(handle)?;
        let inner = self.lock();
        match inner.slots.get(index as usize) {
            Some(Slot {
                generation: g,
                value: Some(v),
            }) if *g == generation => Ok(Arc::clone(v)),
            _ => Err(format!("stale or unknown {} handle", self.name())),
        }
    }

    /// Remove `handle` from the table. Returns the removed `Arc` (dropped by
    /// the caller, outside the lock) or `None` if it was already freed or
    /// never valid: freeing is idempotent.
    pub fn remove(&self, handle: i64) -> Option<Arc<T>> {
        let (generation, index) = self.decode(handle).ok()?;
        let mut inner = self.lock();
        let slot = inner.slots.get_mut(index as usize)?;
        if slot.generation != generation || slot.value.is_none() {
            return None;
        }
        let value = slot.value.take();
        // Skip 0 so an encoded handle is never all-zero in the low bits.
        slot.generation = (slot.generation % GEN_MASK) + 1;
        inner.free.push(index);
        value
    }

    /// Number of live entries (tests).
    #[cfg(test)]
    pub fn live(&self) -> usize {
        self.lock()
            .slots
            .iter()
            .filter(|s| s.value.is_some())
            .count()
    }

    fn decode(&self, handle: i64) -> Result<(u64, u32), String> {
        if handle == 0 {
            return Err(format!("null {} handle", self.name()));
        }
        let h = handle as u64;
        let tag = h >> TAG_SHIFT;
        let generation = (h >> INDEX_BITS) & GEN_MASK;
        let low = h & u64::from(u32::MAX);
        if handle < 0 || tag != self.kind as u64 || generation == 0 || low == 0 {
            return Err(format!("invalid {} handle", self.name()));
        }
        Ok((generation, (low - 1) as u32))
    }

    fn name(&self) -> &'static str {
        match self.kind {
            Kind::Model => "model",
            Kind::Session => "session",
        }
    }
}

fn encode(kind: Kind, generation: u64, index: u32) -> i64 {
    ((kind as u64) << TAG_SHIFT | (generation & GEN_MASK) << INDEX_BITS | (u64::from(index) + 1))
        as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Probe(Arc<AtomicUsize>);
    impl Drop for Probe {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn insert_get_remove_roundtrip() {
        let t = HandleTable::new(Kind::Session);
        let h = t.insert(Arc::new(7u32)).unwrap();
        assert!(h > 0);
        assert_eq!(*t.get(h).unwrap(), 7);
        assert_eq!(t.live(), 1);
        assert_eq!(t.remove(h).map(|v| *v), Some(7));
        assert_eq!(t.live(), 0);
    }

    #[test]
    fn zero_negative_forged_and_wrong_kind_rejected() {
        let models = HandleTable::new(Kind::Model);
        let sessions = HandleTable::new(Kind::Session);
        let m = models.insert(Arc::new(1u8)).unwrap();
        let s = sessions.insert(Arc::new(2u8)).unwrap();
        assert!(sessions.get(0).is_err());
        assert!(sessions.get(-1).is_err());
        assert!(sessions.get(i64::MAX).is_err());
        assert!(sessions.get(0x1234_5678).is_err());
        assert!(sessions.get(m).is_err(), "model handle accepted as session");
        assert!(models.get(s).is_err(), "session handle accepted as model");
        assert!(sessions.remove(m).is_none());
        assert_eq!(models.live(), 1);
    }

    #[test]
    fn double_free_is_a_noop_and_stale_handle_rejected() {
        let drops = Arc::new(AtomicUsize::new(0));
        let t = HandleTable::new(Kind::Model);
        let h = t.insert(Arc::new(Probe(Arc::clone(&drops)))).unwrap();
        drop(t.remove(h));
        assert_eq!(drops.load(Ordering::SeqCst), 1);
        assert!(t.remove(h).is_none());
        assert!(t.get(h).is_err());
        // Slot reuse gets a new generation: the old handle stays invalid.
        let h2 = t.insert(Arc::new(Probe(Arc::clone(&drops)))).unwrap();
        assert_ne!(h, h2);
        assert!(t.get(h).is_err());
        assert!(t.get(h2).is_ok());
        assert_eq!(drops.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn free_during_use_defers_drop_until_last_user() {
        let drops = Arc::new(AtomicUsize::new(0));
        let t = HandleTable::new(Kind::Session);
        let h = t.insert(Arc::new(Probe(Arc::clone(&drops)))).unwrap();
        let in_use = t.get(h).unwrap();
        drop(t.remove(h));
        assert_eq!(drops.load(Ordering::SeqCst), 0, "dropped while in use");
        assert!(t.get(h).is_err());
        drop(in_use);
        assert_eq!(drops.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn generation_wraps_without_reaching_zero() {
        let t = HandleTable::new(Kind::Session);
        let h = t.insert(Arc::new(0u8)).unwrap();
        drop(t.remove(h));
        t.lock().slots[0].generation = GEN_MASK;
        let h2 = t.insert(Arc::new(1u8)).unwrap();
        assert_eq!(*t.get(h2).unwrap(), 1);
        drop(t.remove(h2));
        assert_eq!(t.lock().slots[0].generation, 1);
        let h3 = t.insert(Arc::new(2u8)).unwrap();
        assert_eq!(*t.get(h3).unwrap(), 2);
        assert!(t.get(h2).is_err());
    }

    #[test]
    fn concurrent_get_and_remove_never_use_freed_value() {
        let drops = Arc::new(AtomicUsize::new(0));
        let t = Arc::new(HandleTable::new(Kind::Session));
        for _ in 0..200 {
            let h = t.insert(Arc::new(Probe(Arc::clone(&drops)))).unwrap();
            let readers: Vec<_> = (0..4)
                .map(|_| {
                    let t = Arc::clone(&t);
                    std::thread::spawn(move || {
                        for _ in 0..50 {
                            if let Ok(v) = t.get(h) {
                                // Holding a clone keeps the value alive.
                                assert!(Arc::strong_count(&v) >= 1);
                            }
                        }
                    })
                })
                .collect();
            let t2 = Arc::clone(&t);
            let freer = std::thread::spawn(move || {
                drop(t2.remove(h));
                drop(t2.remove(h));
            });
            for r in readers {
                r.join().unwrap();
            }
            freer.join().unwrap();
        }
        assert_eq!(drops.load(Ordering::SeqCst), 200);
        assert_eq!(t.live(), 0);
    }
}
