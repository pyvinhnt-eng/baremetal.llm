//! Fixed-capacity ring buffer (no allocation, `Copy` elements).

/// Keeps the most recent `N` values; pushing into a full ring drops the
/// oldest value.
#[derive(Clone, Debug)]
pub struct Ring<T: Copy + Default, const N: usize> {
    buf: [T; N],
    /// Index of the oldest element.
    head: usize,
    len: usize,
}

impl<T: Copy + Default, const N: usize> Default for Ring<T, N> {
    fn default() -> Self {
        Self {
            buf: [T::default(); N],
            head: 0,
            len: 0,
        }
    }
}

impl<T: Copy + Default, const N: usize> Ring<T, N> {
    pub const CAPACITY: usize = N;

    pub fn push(&mut self, v: T) {
        if N == 0 {
            return;
        }
        if self.len < N {
            self.buf[(self.head + self.len) % N] = v;
            self.len += 1;
        } else {
            self.buf[self.head] = v;
            self.head = (self.head + 1) % N;
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    /// The `i`-th value, oldest first.
    pub fn get(&self, i: usize) -> Option<T> {
        (i < self.len).then(|| self.buf[(self.head + i) % N])
    }

    pub fn latest(&self) -> Option<T> {
        self.len.checked_sub(1).and_then(|i| self.get(i))
    }

    /// Iterates oldest to newest.
    pub fn iter(&self) -> impl Iterator<Item = T> + '_ {
        (0..self.len).map(move |i| self.buf[(self.head + i) % N])
    }
}

impl<T: Copy + Default + Ord, const N: usize> Ring<T, N> {
    /// `(min, max)` over the stored values, `None` when empty.
    pub fn min_max(&self) -> Option<(T, T)> {
        let mut it = self.iter();
        let first = it.next()?;
        Some(it.fold((first, first), |(lo, hi), v| (lo.min(v), hi.max(v))))
    }

    /// Nearest-rank percentile over the stored values (`p` in `0..=100`,
    /// clamped). `0` returns the minimum, `100` the maximum, empty -> `None`.
    ///
    /// Rank = ceil(p/100 * n), 1-based. Uses a fixed stack copy of at most `N`
    /// elements (no allocation); `N` is a small compile-time bound in practice.
    pub fn percentile_nearest_rank(&self, p: u8) -> Option<T> {
        let n = self.len();
        if n == 0 {
            return None;
        }
        let p = usize::from(p.min(100));
        let rank = if p == 0 {
            1
        } else {
            (p * n).div_ceil(100).clamp(1, n)
        };
        let mut sorted = [T::default(); N];
        for (i, v) in self.iter().enumerate() {
            sorted[i] = v;
        }
        // Bounded insertion sort over the prefix; N <= HISTORY_LEN in uses.
        for i in 1..n {
            let v = sorted[i];
            let mut j = i;
            while j > 0 && sorted[j - 1] > v {
                sorted[j] = sorted[j - 1];
                j -= 1;
            }
            sorted[j] = v;
        }
        Some(sorted[rank - 1])
    }

    /// Nearest-rank median (50th percentile).
    pub fn median(&self) -> Option<T> {
        self.percentile_nearest_rank(50)
    }
}

#[cfg(test)]
mod tests {
    use super::Ring;

    #[test]
    fn wraps_and_keeps_newest() {
        let mut r: Ring<u32, 3> = Ring::default();
        assert!(r.is_empty());
        assert_eq!(r.min_max(), None);
        for v in 1..=5 {
            r.push(v);
        }
        assert_eq!(r.len(), 3);
        let v: [u32; 3] = [r.get(0).unwrap(), r.get(1).unwrap(), r.get(2).unwrap()];
        assert_eq!(v, [3, 4, 5]);
        assert_eq!(r.latest(), Some(5));
        assert_eq!(r.min_max(), Some((3, 5)));
        assert_eq!(r.get(3), None);
        r.clear();
        assert_eq!(r.latest(), None);
    }

    #[test]
    fn zero_capacity_is_inert() {
        let mut r: Ring<u32, 0> = Ring::default();
        r.push(1);
        assert_eq!(r.len(), 0);
        assert_eq!(r.latest(), None);
    }

    #[test]
    fn percentile_nearest_rank_over_wrapped_ring() {
        let mut r: Ring<u32, 5> = Ring::default();
        // Empty ring has no percentile.
        assert_eq!(r.percentile_nearest_rank(50), None);
        assert_eq!(r.median(), None);
        // Push past capacity: the last five values remain in logical order
        // after wraparound.
        for v in [5u32, 9, 1, 7, 3, 4, 2, 6, 8] {
            r.push(v);
        }
        assert_eq!(r.len(), 5);
        let stored: [u32; 5] = [
            r.get(0).unwrap(),
            r.get(1).unwrap(),
            r.get(2).unwrap(),
            r.get(3).unwrap(),
            r.get(4).unwrap(),
        ];
        assert_eq!(stored, [3, 4, 2, 6, 8]);
        assert_eq!(r.percentile_nearest_rank(0), Some(2));
        assert_eq!(r.percentile_nearest_rank(100), Some(8));
        // rank = ceil(p/100 * 5): p=20 -> 1st, p=21 -> 2nd, p=50 -> 3rd.
        assert_eq!(r.percentile_nearest_rank(20), Some(2));
        assert_eq!(r.percentile_nearest_rank(21), Some(3));
        assert_eq!(r.percentile_nearest_rank(50), Some(4));
        assert_eq!(r.median(), Some(4));
        assert_eq!(r.percentile_nearest_rank(95), Some(8));
        // Values above 100 clamp to the maximum.
        assert_eq!(r.percentile_nearest_rank(200), Some(8));
    }

    #[test]
    fn percentile_handles_extreme_values_and_single_element() {
        let mut r: Ring<u64, 4> = Ring::default();
        r.push(u64::MAX);
        assert_eq!(r.percentile_nearest_rank(0), Some(u64::MAX));
        assert_eq!(r.median(), Some(u64::MAX));
        r.push(0);
        r.push(u64::MAX / 2);
        assert_eq!(r.percentile_nearest_rank(0), Some(0));
        assert_eq!(r.percentile_nearest_rank(100), Some(u64::MAX));
        // rank = ceil(50/100 * 3) = 2 -> middle value.
        assert_eq!(r.median(), Some(u64::MAX / 2));
        // Even count: nearest-rank p50 picks the lower middle element.
        let mut e: Ring<u64, 4> = Ring::default();
        for v in [4u64, 1, 3, 2] {
            e.push(v);
        }
        assert_eq!(e.median(), Some(2));
        assert_eq!(e.percentile_nearest_rank(95), Some(4));
    }
}
