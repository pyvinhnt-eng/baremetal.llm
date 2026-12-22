//! Stable model identity (Phase 20 C4).
//!
//! Single-file models are identified by the SHA-256 hex of their bytes.
//! Split GGUF models are identified by an aggregate fingerprint over every
//! shard's index, size and digest, independent of integrity status.

use crate::ModelError;
use alloc::string::String;
use core::fmt::Write;

/// Prefix of the split-GGUF aggregate fingerprint.
pub const SPLIT_FINGERPRINT_PREFIX: &str = "bmllm-fp-v1:";

/// Identity of a model. Integrity status is tracked separately.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelIdentity {
    /// Single-file (or embedded) model: the plain SHA-256 hex.
    Single { sha256: String },
    /// Split GGUF: aggregate fingerprint `bmllm-fp-v1:<hex>` over all shards.
    Split { fingerprint: String, shards: usize },
}

impl ModelIdentity {
    /// Canonical string form: the SHA-256 hex for a single model, or
    /// `bmllm-fp-v1:<hex>` for a split model.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Single { sha256 } => sha256,
            Self::Split { fingerprint, .. } => fingerprint,
        }
    }
}

fn digits(mut value: u64) -> usize {
    let mut n = 1;
    while value >= 10 {
        value /= 10;
        n += 1;
    }
    n
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Aggregate fingerprint of a split GGUF from `(index from 1, size_bytes,
/// sha256 hex)` triples in index order.
///
/// The hashed text is exactly
/// `"bmllm-model-fp/v1\nshards=<N>\n"` followed, for each shard in index
/// order, by `"<index> <size_bytes> <sha256hex>\n"`.
pub fn split_fingerprint(shards: &[(u32, u64, &str)]) -> Result<String, ModelError> {
    if shards.is_empty() {
        return Err(ModelError::Split("no_shards"));
    }
    for (pos, (index, _, digest)) in shards.iter().enumerate() {
        if *index == 0 || *index as usize != pos + 1 {
            return Err(ModelError::Split("shard_order"));
        }
        if !is_sha256_hex(digest) {
            return Err(ModelError::Split("bad_digest"));
        }
    }
    // "bmllm-model-fp/v1\n" + "shards=<N>\n" + per-shard "<index> <size> <64>\n".
    let mut text_len = 18usize
        .saturating_add(8)
        .saturating_add(digits(shards.len() as u64));
    for &(index, size, _) in shards {
        text_len = text_len
            .saturating_add(digits(index as u64))
            .saturating_add(1)
            .saturating_add(digits(size))
            .saturating_add(1)
            .saturating_add(64)
            .saturating_add(1);
    }
    let mut text = String::new();
    text.try_reserve_exact(text_len)
        .map_err(|_| crate::alloc_failed::<u8>(text_len))?;
    text.push_str("bmllm-model-fp/v1\nshards=");
    let _ = writeln!(&mut text, "{}", shards.len());
    for (index, size, digest) in shards {
        let _ = write!(&mut text, "{index} {size} ");
        for b in digest.bytes() {
            text.push(b.to_ascii_lowercase() as char);
        }
        text.push('\n');
    }
    let digest = benchmark::sha256::sha256(text.as_bytes());
    let hex = benchmark::sha256::hex(&digest);
    let mut out = String::new();
    let len = SPLIT_FINGERPRINT_PREFIX.len() + hex.len();
    out.try_reserve_exact(len)
        .map_err(|_| crate::alloc_failed::<u8>(len))?;
    out.push_str(SPLIT_FINGERPRINT_PREFIX);
    out.push_str(&hex);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use benchmark::sha256::{hex, sha256};

    const H1: &str = "5e5a8dcfb13cdcdc19e7f75b1421e040214ec7790477a742d342d438e4371e97";
    const H2: &str = "0ee30b30b83597614c6e42541fd1bd5b59f368db97dd662a83538e3b3c974083";

    #[test]
    fn split_fingerprint_known_answer() {
        // Expected value computed with python3 hashlib:
        // text = "bmllm-model-fp/v1\nshards=2\n1 100 <H1>\n2 250 <H2>\n"
        let got = split_fingerprint(&[(1, 100, H1), (2, 250, H2)]).unwrap();
        assert_eq!(
            got,
            "bmllm-fp-v1:6104e046af5e6e5cbdf1eb06825254e6d494b77a198a4ef1a43087107dcadee6"
        );
    }

    #[test]
    fn order_size_and_digest_changes_alter_fingerprint() {
        let base = split_fingerprint(&[(1, 100, H1), (2, 250, H2)]).unwrap();
        let size_changed = split_fingerprint(&[(1, 101, H1), (2, 250, H2)]).unwrap();
        let digest_changed = split_fingerprint(&[(1, 100, H1), (2, 250, H1)]).unwrap();
        let three_shards = split_fingerprint(&[(1, 100, H1), (2, 250, H2), (3, 1, H1)]).unwrap();
        assert_ne!(base, size_changed);
        assert_ne!(base, digest_changed);
        assert_ne!(base, three_shards);
        // Reordering the same shards is rejected, not silently accepted.
        assert_eq!(
            split_fingerprint(&[(2, 250, H2), (1, 100, H1)]),
            Err(ModelError::Split("shard_order"))
        );
    }

    #[test]
    fn split_fingerprint_rejects_bad_inputs() {
        assert_eq!(split_fingerprint(&[]), Err(ModelError::Split("no_shards")));
        assert_eq!(
            split_fingerprint(&[(1, 100, H1), (3, 250, H2)]),
            Err(ModelError::Split("shard_order"))
        );
        assert_eq!(
            split_fingerprint(&[(0, 100, H1)]),
            Err(ModelError::Split("shard_order"))
        );
        assert_eq!(
            split_fingerprint(&[(1, 100, "xyz")]),
            Err(ModelError::Split("bad_digest"))
        );
    }

    #[test]
    fn single_identity_is_plain_sha256() {
        let sha = hex(&sha256(b"abc"));
        assert_eq!(
            sha,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let id = ModelIdentity::Single {
            sha256: sha.clone(),
        };
        assert_eq!(id.as_str(), sha);
    }
}
