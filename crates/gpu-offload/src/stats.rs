//! What ran where, by kind of call. A kind is the phase and the matrix's type
//! and shape: the backend does not know the operation's name or layer.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::ops::Range;
use core::time::Duration;

use compute::{Phase, WeightMatrix};

use crate::{share_of, Key, Stats, Times};

/// GPU calls of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuRecord {
    pub phase: Phase,
    /// GGML type id.
    pub ty: u32,
    pub rows: usize,
    pub cols: usize,
    /// One token at a time (the gemv kernel) or several (gemm).
    pub gemm: bool,
    pub calls: u64,
    pub tokens: u64,
    /// The counters' growth during these calls. Matrices that share their
    /// input are computed by the first one's call: its record has their
    /// submissions, theirs only the copy.
    pub stats: Stats,
}

/// CPU calls on matrices of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuRecord {
    pub phase: Phase,
    pub ty: u32,
    pub rows: usize,
    pub cols: usize,
    /// Why the phase's GPU did not get them; empty if the CPU was asked for.
    pub reason: &'static str,
    /// Kernel calls: a matrix split between threads counts once per part.
    pub calls: u64,
    /// Summed over the calling threads; zero unless recorded.
    pub time: Duration,
}

type Kind = (bool, u32, usize, usize, bool);

#[derive(Default)]
pub(crate) struct Gpu(BTreeMap<Kind, GpuRecord>);

macro_rules! grow {
    ($into:expr, $before:expr, $after:expr, $($field:ident).+) => {
        $into.$($field).+ += $after.$($field).+.saturating_sub($before.$($field).+);
    };
}

impl Gpu {
    pub(crate) fn add(
        &mut self,
        key: Key,
        phase: Phase,
        tokens: usize,
        call: bool,
        before: &Stats,
        after: &Stats,
    ) {
        let (ty, rows, cols) = (key.2, key.3, key.4);
        let gemm = tokens > 1;
        let kind = (phase == Phase::Decode, ty, rows, cols, gemm);
        let r = self.0.entry(kind).or_insert(GpuRecord {
            phase,
            ty,
            rows,
            cols,
            gemm,
            calls: 0,
            tokens: 0,
            stats: Stats::default(),
        });
        if call {
            r.calls += 1;
            r.tokens += tokens as u64;
        }
        let into = &mut r.stats;
        grow!(into, before, after, submissions);
        grow!(into, before, after, dispatches);
        grow!(into, before, after, shared_rows);
        grow!(into, before, after, bytes_up);
        grow!(into, before, after, bytes_down);
        grow!(into, before, after, gpu_time);
        let (into, before, after): (&mut Times, _, _) =
            (&mut into.times, before.times, after.times);
        grow!(into, before, after, command);
        grow!(into, before, after, wait);
        grow!(into, before, after, idle);
        grow!(into, before, after, repack);
        grow!(into, before, after, write);
        grow!(into, before, after, read);
        grow!(into, before, after, sibling);
        grow!(into, before, after, heat);
        grow!(into, before, after, busy);
    }

    pub(crate) fn rows(&self) -> Vec<GpuRecord> {
        self.0.values().copied().collect()
    }
}

/// Where a CPU call is to be counted.
pub(crate) type Taken = (bool, u32, usize, usize, &'static str);

pub(crate) struct Cpu {
    record: bool,
    /// Uploaded matrices and their rows on the GPU.
    there: BTreeMap<Key, usize>,
    /// Matrices offered to the GPU and not taken.
    excluded: BTreeMap<Key, &'static str>,
    records: BTreeMap<Taken, CpuRecord>,
}

impl Cpu {
    pub(crate) fn new(record: bool) -> Cpu {
        Cpu {
            record,
            there: BTreeMap::new(),
            excluded: BTreeMap::new(),
            records: BTreeMap::new(),
        }
    }

    pub(crate) fn uploaded(&self, key: &Key) -> bool {
        self.there.contains_key(key)
    }

    pub(crate) fn saw(&mut self, key: Key, rows: Option<usize>, excluded: &'static str) {
        match rows {
            Some(rows) => self.there.insert(key, rows).map(|_| ()),
            None => self.excluded.insert(key, excluded).map(|_| ()),
        };
    }

    /// Count a call for `rows`. `Some`: it should be timed and added.
    pub(crate) fn take(
        &mut self,
        key: Key,
        w: &WeightMatrix<'_>,
        phase: Phase,
        percent: u8,
        off: bool,
        rows: &Range<usize>,
    ) -> Option<Taken> {
        let reason = if percent == 0 {
            ""
        } else if off {
            "the GPU was turned off"
        } else if let Some(&there) = self.there.get(&key) {
            // The CPU's rows of a shared matrix are not a fallback.
            if percent < 100 && (rows.start > 0 || share_of(w.rows(), percent).min(there) == 0) {
                ""
            } else {
                "call the GPU path does not take"
            }
        } else {
            self.excluded
                .get(&key)
                .copied()
                .unwrap_or("not a matrix the model offers for upload")
        };
        if reason.is_empty() && !self.record {
            return None;
        }
        let taken = (phase == Phase::Decode, key.2, key.3, key.4, reason);
        let r = self.records.entry(taken).or_insert(CpuRecord {
            phase,
            ty: key.2,
            rows: key.3,
            cols: key.4,
            reason,
            calls: 0,
            time: Duration::ZERO,
        });
        r.calls += 1;
        self.record.then_some(taken)
    }

    pub(crate) fn add(&mut self, taken: Taken, time: Duration) {
        if let Some(r) = self.records.get_mut(&taken) {
            r.time += time;
        }
    }

    pub(crate) fn rows(&self) -> Vec<CpuRecord> {
        self.records.values().copied().collect()
    }
}
