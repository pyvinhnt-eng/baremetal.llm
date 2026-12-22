//! Deterministic prompt construction shared by all editions.

use alloc::vec::Vec;

/// Builds a prompt of exactly `target_len` token ids from a tokenized fixed
/// corpus cycle. When `bos` is `Some` and `target_len > 0`, the BOS id is
/// placed first and the remaining slots are filled by repeating `cycle`.
/// If `cycle` is empty, stops at BOS (callers reject empty corpora).
pub fn build_prompt(cycle: &[u32], bos: Option<u32>, target_len: usize) -> Vec<u32> {
    let mut out = Vec::with_capacity(target_len);
    if target_len == 0 {
        return out;
    }
    if let Some(b) = bos {
        out.push(b);
    }
    if cycle.is_empty() {
        return out;
    }
    let mut i = 0usize;
    while out.len() < target_len {
        out.push(cycle[i]);
        i += 1;
        if i == cycle.len() {
            i = 0;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn repeats_and_truncates() {
        let cycle = [10u32, 20, 30];
        assert_eq!(
            build_prompt(&cycle, None, 8),
            vec![10, 20, 30, 10, 20, 30, 10, 20]
        );
        assert_eq!(build_prompt(&cycle, Some(1), 5), vec![1, 10, 20, 30, 10]);
        assert_eq!(build_prompt(&cycle, Some(1), 1), vec![1]);
        assert!(build_prompt(&cycle, Some(1), 0).is_empty());
    }
}
