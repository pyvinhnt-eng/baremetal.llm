//! Deterministic malformed-input tests for `model_format::Gguf` (Phase 23F,
//! deliverable 2). Every case asserts a typed error, never a panic.
//!
//! `Limits` are enforced before allocation: `Gguf::parse` checks the declared
//! tensor/metadata counts against `Limits` before `try_reserve_exact` for the
//! `kv`, `keys`, `pending`, `tensor_names`, `tensors` and `ranges` vectors,
//! `Reader::string` checks `max_string_len` before `take`, and `read_value`
//! checks `max_array_len` before iterating elements or multiplying by the
//! element size. The tests below use a small `Limits` and oversized declared
//! lengths/counts to exercise those checks.

use model_format::{Gguf, GgufError, Limits, MetaValue};

const V3: u32 = 3;
const TYPE_U32: u32 = 4;
const TYPE_I32: u32 = 5;
const TYPE_F32: u32 = 6;
const TYPE_STRING: u32 = 8;
const TYPE_ARRAY: u32 = 9;
const TYPE_U64: u32 = 10;
const TYPE_F16: u32 = 1;
const TYPE_Q4_0: u32 = 2;
const TYPE_Q8_0: u32 = 8;
const TYPE_Q4_K: u32 = 12;

fn small_limits() -> Limits {
    Limits {
        max_tensors: 4,
        max_metadata_kv: 2,
        max_string_len: 32,
        max_array_len: 4,
        max_dims: 2,
    }
}

fn push_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn header(version: u32, tensor_count: u64, kv_count: u64) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&tensor_count.to_le_bytes());
    out.extend_from_slice(&kv_count.to_le_bytes());
    out
}

fn kv_header(out: &mut Vec<u8>, key: &str, ty: u32) {
    push_str(out, key);
    out.extend_from_slice(&ty.to_le_bytes());
}

fn kv_u32(out: &mut Vec<u8>, key: &str, value: u32) {
    kv_header(out, key, TYPE_U32);
    out.extend_from_slice(&value.to_le_bytes());
}

fn kv_u64(out: &mut Vec<u8>, key: &str, value: u64) {
    kv_header(out, key, TYPE_U64);
    out.extend_from_slice(&value.to_le_bytes());
}

fn kv_i32(out: &mut Vec<u8>, key: &str, value: i32) {
    kv_header(out, key, TYPE_I32);
    out.extend_from_slice(&value.to_le_bytes());
}

fn kv_str(out: &mut Vec<u8>, key: &str, value: &str) {
    kv_header(out, key, TYPE_STRING);
    push_str(out, value);
}

fn kv_bool(out: &mut Vec<u8>, key: &str, value: bool) {
    kv_header(out, key, 7);
    out.push(u8::from(value));
}

fn kv_str_array(out: &mut Vec<u8>, key: &str, values: &[&str]) {
    kv_header(out, key, TYPE_ARRAY);
    out.extend_from_slice(&TYPE_STRING.to_le_bytes());
    out.extend_from_slice(&(values.len() as u64).to_le_bytes());
    for value in values {
        push_str(out, value);
    }
}

fn tensor_info(out: &mut Vec<u8>, name: &str, dims: &[u64], ty: u32, offset: u64) {
    push_str(out, name);
    out.extend_from_slice(&(dims.len() as u32).to_le_bytes());
    for &d in dims {
        out.extend_from_slice(&d.to_le_bytes());
    }
    out.extend_from_slice(&ty.to_le_bytes());
    out.extend_from_slice(&offset.to_le_bytes());
}

fn tensor_info_raw(out: &mut Vec<u8>, name: &str, n_dims: u32, dims: &[u64], ty: u32, offset: u64) {
    push_str(out, name);
    out.extend_from_slice(&n_dims.to_le_bytes());
    for &d in dims {
        out.extend_from_slice(&d.to_le_bytes());
    }
    out.extend_from_slice(&ty.to_le_bytes());
    out.extend_from_slice(&offset.to_le_bytes());
}

fn pad_to(out: &mut Vec<u8>, alignment: usize) {
    while !out.len().is_multiple_of(alignment) {
        out.push(0);
    }
}

/// A valid GGUF v3 file with one F32 `[2, 2]` tensor at offset 0.
fn valid_gguf() -> Vec<u8> {
    let mut out = header(V3, 1, 1);
    kv_str(&mut out, "general.architecture", "llama");
    tensor_info(&mut out, "t", &[2, 2], 0, 0);
    pad_to(&mut out, 32);
    out.extend_from_slice(&[0u8; 16]);
    out
}

/// One tensor with the given shape/type/offset and `data_bytes` of zero
/// payload after the 32-byte alignment padding.
fn one_tensor(dims: &[u64], ty: u32, offset: u64, data_bytes: usize) -> Vec<u8> {
    let mut out = header(V3, 1, 0);
    tensor_info(&mut out, "t", dims, ty, offset);
    pad_to(&mut out, 32);
    out.resize(out.len() + data_bytes, 0);
    out
}

#[test]
fn valid_minimal_file_parses() {
    let bytes = valid_gguf();
    let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
    assert_eq!(g.tensors().len(), 1);
    assert_eq!(g.tensors()[0].data.len(), 16);
    assert_eq!(g.tensors()[0].offset as usize, bytes.len() - 16);
    assert!(matches!(
        g.get("general.architecture"),
        Some(MetaValue::Str("llama"))
    ));
}

#[test]
fn truncated_headers_and_bodies_are_errors() {
    let valid = valid_gguf();
    for len in 0..valid.len() {
        assert!(
            Gguf::parse(&valid[..len], &Limits::default()).is_err(),
            "prefix length {len} must be rejected"
        );
    }
    assert!(Gguf::parse(&valid, &Limits::default()).is_ok());

    // Bad magic / unsupported versions.
    let mut bad = valid.clone();
    bad[0] = b'X';
    assert!(Gguf::parse(&bad, &Limits::default()).is_err());
    for version in [0u32, 1, 4, u32::MAX] {
        let bad = header(version, 0, 0);
        assert_eq!(
            Gguf::parse(&bad, &Limits::default()).unwrap_err(),
            GgufError::UnsupportedVersion(version)
        );
    }
    // Version 2 is accepted.
    assert!(Gguf::parse(&header(2, 0, 0), &Limits::default()).is_ok());
}

#[test]
fn huge_declared_counts_hit_limits_before_allocation() {
    let limits = small_limits();
    for count in [limits.max_tensors + 1, 1 << 20, u64::MAX] {
        let bytes = header(V3, count, 0);
        assert_eq!(
            Gguf::parse(&bytes, &limits).unwrap_err(),
            GgufError::LimitExceeded("tensors")
        );
    }
    for count in [limits.max_metadata_kv + 1, 1 << 20, u64::MAX] {
        let bytes = header(V3, 0, count);
        assert_eq!(
            Gguf::parse(&bytes, &limits).unwrap_err(),
            GgufError::LimitExceeded("metadata_kv")
        );
    }
    // Counts at the limit still parse without reading the table.
    let bytes = header(V3, 0, 0);
    assert!(Gguf::parse(&bytes, &limits).is_ok());
}

#[test]
fn strings_past_end_or_over_limit_are_errors() {
    let limits = small_limits();

    // Key length over max_string_len is rejected before take().
    let mut over = header(V3, 0, 1);
    over.extend_from_slice(&((limits.max_string_len + 1) as u64).to_le_bytes());
    assert_eq!(
        Gguf::parse(&over, &limits).unwrap_err(),
        GgufError::LimitExceeded("string_len")
    );

    // u64::MAX length cannot even fit usize / limit.
    let mut max_len = header(V3, 0, 1);
    max_len.extend_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(
        Gguf::parse(&max_len, &limits).unwrap_err(),
        GgufError::LimitExceeded("string_len")
    );

    // Within the limit but past end of file.
    let mut truncated_key = header(V3, 0, 1);
    truncated_key.extend_from_slice(&10u64.to_le_bytes());
    truncated_key.extend_from_slice(b"abc");
    assert_eq!(
        Gguf::parse(&truncated_key, &limits).unwrap_err(),
        GgufError::Truncated
    );

    let mut truncated_value = header(V3, 0, 1);
    kv_header(&mut truncated_value, "k", TYPE_STRING);
    truncated_value.extend_from_slice(&10u64.to_le_bytes());
    truncated_value.extend_from_slice(b"xy");
    assert_eq!(
        Gguf::parse(&truncated_value, &limits).unwrap_err(),
        GgufError::Truncated
    );

    let mut over_value = header(V3, 0, 1);
    kv_header(&mut over_value, "k", TYPE_STRING);
    over_value.extend_from_slice(&((limits.max_string_len + 1) as u64).to_le_bytes());
    over_value.extend_from_slice(&vec![b'a'; limits.max_string_len as usize + 1]);
    assert_eq!(
        Gguf::parse(&over_value, &limits).unwrap_err(),
        GgufError::LimitExceeded("string_len")
    );

    let mut invalid_utf8 = header(V3, 0, 1);
    kv_header(&mut invalid_utf8, "k", TYPE_STRING);
    invalid_utf8.extend_from_slice(&1u64.to_le_bytes());
    invalid_utf8.push(0xff);
    assert_eq!(
        Gguf::parse(&invalid_utf8, &limits).unwrap_err(),
        GgufError::InvalidUtf8
    );
}

#[test]
fn array_limits_are_checked_before_element_loop() {
    let limits = small_limits();

    // Fixed-size element array: length over max_array_len rejected before
    // checked_mul / take.
    for (elem_type, len) in [
        (TYPE_F32, limits.max_array_len + 1),
        (TYPE_STRING, limits.max_array_len + 1),
        (TYPE_F32, u64::MAX),
    ] {
        let mut bytes = header(V3, 0, 1);
        kv_header(&mut bytes, "a", TYPE_ARRAY);
        bytes.extend_from_slice(&elem_type.to_le_bytes());
        bytes.extend_from_slice(&len.to_le_bytes());
        assert_eq!(
            Gguf::parse(&bytes, &limits).unwrap_err(),
            GgufError::LimitExceeded("array_len")
        );
    }

    // Within the limit but truncated payload.
    let mut truncated = header(V3, 0, 1);
    kv_header(&mut truncated, "a", TYPE_ARRAY);
    truncated.extend_from_slice(&TYPE_F32.to_le_bytes());
    truncated.extend_from_slice(&2u64.to_le_bytes());
    truncated.extend_from_slice(&[0u8; 4]);
    assert_eq!(
        Gguf::parse(&truncated, &limits).unwrap_err(),
        GgufError::Truncated
    );

    // String array with an over-long element is rejected before reading it.
    let mut long_elem = header(V3, 0, 1);
    kv_header(&mut long_elem, "a", TYPE_ARRAY);
    long_elem.extend_from_slice(&TYPE_STRING.to_le_bytes());
    long_elem.extend_from_slice(&1u64.to_le_bytes());
    long_elem.extend_from_slice(&((limits.max_string_len + 1) as u64).to_le_bytes());
    assert_eq!(
        Gguf::parse(&long_elem, &limits).unwrap_err(),
        GgufError::LimitExceeded("string_len")
    );

    // String array cut mid-element.
    let mut cut = header(V3, 0, 1);
    kv_header(&mut cut, "a", TYPE_ARRAY);
    cut.extend_from_slice(&TYPE_STRING.to_le_bytes());
    cut.extend_from_slice(&2u64.to_le_bytes());
    push_str(&mut cut, "ok");
    cut.extend_from_slice(&4u64.to_le_bytes());
    cut.extend_from_slice(b"x");
    assert_eq!(
        Gguf::parse(&cut, &limits).unwrap_err(),
        GgufError::Truncated
    );

    // Nested arrays and unknown element/value types are rejected.
    let mut nested = header(V3, 0, 1);
    kv_header(&mut nested, "a", TYPE_ARRAY);
    nested.extend_from_slice(&TYPE_ARRAY.to_le_bytes());
    nested.extend_from_slice(&0u64.to_le_bytes());
    assert_eq!(
        Gguf::parse(&nested, &limits).unwrap_err(),
        GgufError::BadValueType(TYPE_ARRAY)
    );
    let mut unknown = header(V3, 0, 1);
    kv_header(&mut unknown, "a", 99);
    assert_eq!(
        Gguf::parse(&unknown, &limits).unwrap_err(),
        GgufError::BadValueType(99)
    );
}

#[test]
fn duplicate_metadata_keys_are_rejected() {
    let mut bytes = header(V3, 0, 2);
    kv_u32(&mut bytes, "dup", 1);
    kv_u32(&mut bytes, "dup", 2);
    assert_eq!(
        Gguf::parse(&bytes, &Limits::default()).unwrap_err(),
        GgufError::DuplicateKey
    );
}

#[test]
fn malformed_tensor_shapes_and_overflows_are_rejected() {
    let limits = small_limits();

    // n_dims 0 / > 4 / out of configured max_dims.
    let mut zero_dims = header(V3, 1, 0);
    tensor_info_raw(&mut zero_dims, "t", 0, &[], 0, 0);
    assert_eq!(
        Gguf::parse(&zero_dims, &limits).unwrap_err(),
        GgufError::BadTensorShape
    );
    for n_dims in [5u32, u32::MAX] {
        let mut bytes = header(V3, 1, 0);
        tensor_info_raw(&mut bytes, "t", n_dims, &[1, 1, 1, 1, 1], 0, 0);
        assert_eq!(
            Gguf::parse(&bytes, &limits).unwrap_err(),
            GgufError::BadTensorShape
        );
    }
    let mut too_many_dims = header(V3, 1, 0);
    tensor_info(&mut too_many_dims, "t", &[1, 1, 1], 0, 0);
    assert_eq!(
        Gguf::parse(&too_many_dims, &limits).unwrap_err(),
        GgufError::LimitExceeded("dims")
    );

    // Zero dimension in any position.
    for dims in [&[0u64, 4][..], &[4, 0][..], &[0][..]] {
        let bytes = one_tensor(dims, 0, 0, 64);
        assert_eq!(
            Gguf::parse(&bytes, &limits).unwrap_err(),
            GgufError::BadTensorShape
        );
    }

    // Element count or byte size overflows u64 (checked_mul).
    for (dims, ty) in [
        (&[u64::MAX, 2][..], 0u32),
        (&[1u64 << 32, 1u64 << 32][..], 0),
        (&[1u64 << 63][..], TYPE_F16),
        (&[u64::MAX - 31][..], TYPE_Q8_0),
    ] {
        let bytes = one_tensor(dims, ty, 0, 64);
        assert_eq!(
            Gguf::parse(&bytes, &limits).unwrap_err(),
            GgufError::BadTensorShape,
            "dims {dims:?} type {ty}"
        );
    }

    // 2-D F32 [3, 3] has a consistent row layout and fits the payload.
    let bytes = one_tensor(&[3, 3], 0, 0, 64);
    assert!(Gguf::parse(&bytes, &limits).is_ok());

    // Quantized tensors whose columns are not a multiple of the block size.
    for (dims, ty) in [
        (&[33u64][..], TYPE_Q4_0),
        (&[16][..], TYPE_Q8_0),
        (&[33, 2][..], TYPE_Q4_0),
        (&[255][..], TYPE_Q4_K),
    ] {
        let bytes = one_tensor(dims, ty, 0, 64);
        assert_eq!(
            Gguf::parse(&bytes, &limits).unwrap_err(),
            GgufError::BadTensorShape,
            "dims {dims:?} type {ty}"
        );
    }

    // Unknown GGML type id.
    let bytes = one_tensor(&[4], 99, 0, 64);
    assert_eq!(
        Gguf::parse(&bytes, &limits).unwrap_err(),
        GgufError::UnsupportedTensorType { ggml_type: 99 }
    );
}

#[test]
fn tensor_offsets_bounds_alignment_and_overlap_are_rejected() {
    let limits = Limits::default();

    // Misaligned offsets (default alignment 32).
    for offset in [1u64, 16, 31, 33] {
        let bytes = one_tensor(&[4], 0, offset, 128);
        assert_eq!(
            Gguf::parse(&bytes, &limits).unwrap_err(),
            GgufError::MisalignedTensor,
            "offset {offset}"
        );
    }

    // Offset + size past end of file.
    for (offset, data_bytes) in [(0u64, 8usize), (32, 8), (32, 0)] {
        let bytes = one_tensor(&[4], 0, offset, data_bytes);
        assert_eq!(
            Gguf::parse(&bytes, &limits).unwrap_err(),
            GgufError::TensorOutOfBounds,
            "offset {offset} data {data_bytes}"
        );
    }

    // Offset + size overflow u64 (checked_add).
    let bytes = one_tensor(&[4], 0, u64::MAX - 31, 64);
    assert_eq!(
        Gguf::parse(&bytes, &limits).unwrap_err(),
        GgufError::TensorOutOfBounds
    );
    let bytes = one_tensor(&[4], 0, u64::MAX - 63, 64);
    assert_eq!(
        Gguf::parse(&bytes, &limits).unwrap_err(),
        GgufError::TensorOutOfBounds
    );

    // Data start past end when tensor table has no padding bytes.
    let mut truncated = header(V3, 1, 0);
    tensor_info(&mut truncated, "t", &[4], 0, 0);
    assert_eq!(
        Gguf::parse(&truncated, &limits).unwrap_err(),
        GgufError::Truncated
    );

    // Overlapping tensor ranges (offset 32 overlaps [0, 40)).
    let mut overlap = header(V3, 2, 0);
    tensor_info(&mut overlap, "a", &[10], 0, 0);
    tensor_info(&mut overlap, "b", &[4], 0, 32);
    pad_to(&mut overlap, 32);
    overlap.resize(overlap.len() + 64, 0);
    assert_eq!(
        Gguf::parse(&overlap, &limits).unwrap_err(),
        GgufError::TensorOutOfBounds
    );

    // Same shape at non-overlapping aligned offsets is accepted.
    let mut ok = header(V3, 2, 0);
    tensor_info(&mut ok, "a", &[4], 0, 0);
    tensor_info(&mut ok, "b", &[4], 0, 32);
    pad_to(&mut ok, 32);
    ok.resize(ok.len() + 64, 0);
    assert!(Gguf::parse(&ok, &limits).is_ok());

    // Custom alignment: offset must be a multiple of it.
    let mut bad_align = header(V3, 1, 1);
    kv_u64(&mut bad_align, "general.alignment", 64);
    tensor_info(&mut bad_align, "t", &[4], 0, 32);
    pad_to(&mut bad_align, 64);
    bad_align.resize(bad_align.len() + 64, 0);
    assert_eq!(
        Gguf::parse(&bad_align, &limits).unwrap_err(),
        GgufError::MisalignedTensor
    );

    for alignment in [0u64, 3, 48] {
        let mut bytes = header(V3, 0, 1);
        kv_u64(&mut bytes, "general.alignment", alignment);
        assert_eq!(
            Gguf::parse(&bytes, &limits).unwrap_err(),
            GgufError::InvalidConfig("general.alignment")
        );
    }
}

#[test]
fn duplicate_tensor_names_are_rejected() {
    let mut bytes = header(V3, 2, 0);
    tensor_info(&mut bytes, "dup", &[4], 0, 0);
    tensor_info(&mut bytes, "dup", &[4], 0, 32);
    pad_to(&mut bytes, 32);
    bytes.resize(bytes.len() + 64, 0);
    assert_eq!(
        Gguf::parse(&bytes, &Limits::default()).unwrap_err(),
        GgufError::DuplicateKey
    );
}

// ---------------------------------------------------------------- split GGUF

fn split_shard_full(
    version: u32,
    alignment: u64,
    no: u32,
    count: u32,
    total_tensors: u32,
    tensors: &[(&str, &[u64])],
) -> Vec<u8> {
    let has_alignment = alignment != 32;
    let kv_count = 3 + u64::from(has_alignment);
    let mut out = header(version, tensors.len() as u64, kv_count);
    if has_alignment {
        kv_u64(&mut out, "general.alignment", alignment);
    }
    kv_u32(&mut out, "split.no", no);
    kv_u32(&mut out, "split.count", count);
    kv_u32(&mut out, "split.tensors.count", total_tensors);
    for (i, (name, dims)) in tensors.iter().enumerate() {
        tensor_info(&mut out, name, dims, 0, (i as u64) * 32);
    }
    let align = alignment as usize;
    pad_to(&mut out, align);
    for _ in 0..tensors.len() {
        out.resize(out.len() + 32, 0);
    }
    out
}

fn split_shard(no: u32, count: u32, total_tensors: u32, tensors: &[(&str, &[u64])]) -> Vec<u8> {
    split_shard_full(V3, 32, no, count, total_tensors, tensors)
}

#[test]
fn split_gguf_missing_or_mismatched_shards_are_errors() {
    let limits = Limits::default();
    let a = split_shard(0, 2, 2, &[("a", &[2])]);
    let b = split_shard(1, 2, 2, &[("b", &[2])]);

    // Control: the pair parses and keeps tensor origins.
    let g = Gguf::parse_shards(&[&a, &b], &limits).unwrap();
    assert_eq!(g.tensors().len(), 2);
    assert_eq!(g.tensor_location("a"), Some((0, g.tensors()[0].offset)));
    assert_eq!(g.tensor_location("b"), Some((1, g.tensors()[1].offset)));

    // No shards at all.
    assert_eq!(
        Gguf::parse_shards(&[], &limits).unwrap_err(),
        GgufError::InvalidSplit("no_shards")
    );

    // Missing shard: neither half alone is a valid 1-shard model because its
    // split.count is 2.
    assert_eq!(
        Gguf::parse_shards(&[&a], &limits).unwrap_err(),
        GgufError::InvalidSplit("split_metadata_mismatch")
    );
    assert_eq!(
        Gguf::parse_shards(&[&b], &limits).unwrap_err(),
        GgufError::InvalidSplit("split_metadata_mismatch")
    );

    // Mismatched split.count in one shard.
    let b_bad_count = split_shard(1, 3, 2, &[("b", &[2])]);
    assert_eq!(
        Gguf::parse_shards(&[&a, &b_bad_count], &limits).unwrap_err(),
        GgufError::InvalidSplit("split_count_mismatch")
    );

    // Shards out of order.
    assert_eq!(
        Gguf::parse_shards(&[&b, &a], &limits).unwrap_err(),
        GgufError::InvalidSplit("shard_order")
    );

    // Non-first shard missing split metadata.
    let plain = header(V3, 0, 0);
    assert_eq!(
        Gguf::parse_shards(&[&a, &plain], &limits).unwrap_err(),
        GgufError::InvalidSplit("missing_split_metadata")
    );

    // Incomplete split.* key set.
    let mut partial = header(V3, 0, 1);
    kv_u32(&mut partial, "split.no", 0);
    let g_partial = Gguf::parse(&partial, &limits).unwrap();
    assert_eq!(
        g_partial.split_info().unwrap_err(),
        GgufError::InvalidSplit("missing_split_metadata")
    );

    // Declared total tensor count disagrees with the shard tables.
    let a_wrong_total = split_shard(0, 2, 5, &[("a", &[2])]);
    let b_wrong_total = split_shard(1, 2, 3, &[("b", &[2])]);
    assert_eq!(
        Gguf::parse_shards(&[&a_wrong_total, &b], &limits).unwrap_err(),
        GgufError::InvalidSplit("split_tensor_count_mismatch")
    );
    assert_eq!(
        Gguf::parse_shards(&[&a, &b_wrong_total], &limits).unwrap_err(),
        GgufError::InvalidSplit("split_tensor_count_mismatch")
    );
    // Declared total matches table lengths but shards disagree with each other.
    let b_other_total = split_shard(1, 2, 3, &[("b", &[2])]);
    assert_eq!(
        Gguf::parse_shards(&[&a, &b_other_total], &limits).unwrap_err(),
        GgufError::InvalidSplit("split_tensor_count_mismatch")
    );

    // Duplicate tensor names across shards.
    let b_dup = split_shard(1, 2, 2, &[("a", &[2])]);
    assert_eq!(
        Gguf::parse_shards(&[&a, &b_dup], &limits).unwrap_err(),
        GgufError::InvalidSplit("duplicate_tensor")
    );

    // Version and alignment must agree between shards.
    let b_v2 = split_shard_full(2, 32, 1, 2, 2, &[("b", &[2])]);
    assert_eq!(
        Gguf::parse_shards(&[&a, &b_v2], &limits).unwrap_err(),
        GgufError::InvalidSplit("version_mismatch")
    );
    let b_align64 = split_shard_full(V3, 64, 1, 2, 2, &[("b", &[2])]);
    assert_eq!(
        Gguf::parse_shards(&[&a, &b_align64], &limits).unwrap_err(),
        GgufError::InvalidSplit("alignment_mismatch")
    );

    // A malformed shard's parse error propagates (cut the 32-byte tensor
    // payload down to 7 bytes, one short of the F32 [2] tensor's 8).
    let mut truncated = a.clone();
    truncated.truncate(truncated.len() - 25);
    assert_eq!(
        Gguf::parse_shards(&[&truncated, &b], &limits).unwrap_err(),
        GgufError::TensorOutOfBounds
    );

    // Single-shard split metadata must agree with its own tensor table.
    let one_bad = split_shard(0, 1, 2, &[("a", &[2])]);
    assert_eq!(
        Gguf::parse_shards(&[&one_bad], &limits).unwrap_err(),
        GgufError::InvalidSplit("split_metadata_mismatch")
    );
    let one_ok = split_shard(0, 1, 1, &[("a", &[2])]);
    assert!(Gguf::parse_shards(&[&one_ok], &limits).is_ok());

    // Too many shards is rejected before parsing any of them.
    let many = vec![&a[..]; usize::from(u16::MAX) + 1];
    assert_eq!(
        Gguf::parse_shards(&many, &limits).unwrap_err(),
        GgufError::InvalidSplit("too_many_shards")
    );
}

#[test]
fn scalar_and_string_array_values_parse() {
    let mut bytes = header(V3, 0, 3);
    kv_bool(&mut bytes, "b", true);
    kv_i32(&mut bytes, "i", -1);
    kv_str_array(&mut bytes, "s", &["x", "y"]);
    let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
    assert!(matches!(g.get("b"), Some(MetaValue::Bool(true))));
    assert!(matches!(g.get("i"), Some(MetaValue::I32(-1))));
    let Some(MetaValue::Array(arr)) = g.get("s") else {
        panic!("expected string array");
    };
    assert_eq!(arr.len, 2);
    let strings: Vec<&str> = arr.strings().unwrap().map(|s| s.unwrap()).collect();
    assert_eq!(strings, ["x", "y"]);
}
