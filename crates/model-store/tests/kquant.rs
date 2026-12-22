//! Header inspection accepts GGUF K-quant tensor type ids 12/13/14 and marks
//! `has_k_quant` so the estimator can add the conditional Q8_K scratch term.

use model_store::{inspect_bytes, InspectLimits};

fn push_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn gguf_with_types(tensors: &[(&str, u32, u64, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    out.extend_from_slice(&1u64.to_le_bytes());
    // one metadata key: general.architecture = llama
    push_str(&mut out, "general.architecture");
    out.extend_from_slice(&8u32.to_le_bytes());
    push_str(&mut out, "llama");
    let mut offsets = Vec::new();
    let mut off = 0u64;
    for (_, _, _, data) in tensors {
        offsets.push(off);
        off += data.len() as u64;
        off = off.div_ceil(32) * 32;
    }
    for ((name, ty, dims, _), &off) in tensors.iter().zip(&offsets) {
        push_str(&mut out, name);
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&256u64.to_le_bytes());
        out.extend_from_slice(&dims.to_le_bytes());
        out.extend_from_slice(&ty.to_le_bytes());
        out.extend_from_slice(&off.to_le_bytes());
    }
    while out.len() % 32 != 0 {
        out.push(0);
    }
    let start = out.len();
    for (t, &off) in tensors.iter().zip(&offsets) {
        assert_eq!(out.len(), start + off as usize);
        out.extend_from_slice(t.3);
        while (out.len() - start) % 32 != 0 {
            out.push(0);
        }
    }
    out
}

#[test]
fn inspect_accepts_kquant_ids_12_13_14_and_flags_has_k_quant() {
    let q4 = vec![0u8; 144];
    let q5 = vec![0u8; 176];
    let q6 = vec![0u8; 210];
    let bytes = gguf_with_types(&[
        ("blk.0.a.weight", 12, 1, &q4),
        ("blk.0.b.weight", 13, 1, &q5),
        ("blk.0.c.weight", 14, 1, &q6),
    ]);
    let info = inspect_bytes(&bytes, &InspectLimits::default()).unwrap();
    assert!(info.supported, "reason={:?}", info.unsupported_reason);
    assert!(info.has_k_quant);
    assert_eq!(info.tensor_count, 3);
    assert_eq!(info.quant, "Q6_K");
}

#[test]
fn q8_k_id_15_stays_foreign() {
    let bytes = gguf_with_types(&[("blk.0.a.weight", 15, 1, &vec![0u8; 292])]);
    let info = inspect_bytes(&bytes, &InspectLimits::default()).unwrap();
    assert!(!info.supported);
    assert!(!info.has_k_quant);
    assert_eq!(
        info.unsupported_reason,
        Some("tensor type not supported by this engine")
    );
}

fn gguf_with_shape(name: &str, ty: u32, dims: &[u64], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&1u64.to_le_bytes());
    out.extend_from_slice(&1u64.to_le_bytes());
    push_str(&mut out, "general.architecture");
    out.extend_from_slice(&8u32.to_le_bytes());
    push_str(&mut out, "llama");
    push_str(&mut out, name);
    out.extend_from_slice(&(dims.len() as u32).to_le_bytes());
    for &d in dims {
        out.extend_from_slice(&d.to_le_bytes());
    }
    out.extend_from_slice(&ty.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    while out.len() % 32 != 0 {
        out.push(0);
    }
    out.extend_from_slice(data);
    out
}

#[test]
fn corrupted_or_truncated_k_tensors_give_typed_model_errors() {
    use model_format::{Gguf, GgufError, Limits};
    use model_store::ModelError;
    // Columns not a multiple of 256: typed shape error before any data read.
    let bad_shape = gguf_with_shape("blk.0.a.weight", 12, &[128, 4], &[0u8; 128 * 4]);
    assert_eq!(
        inspect_bytes(&bad_shape, &InspectLimits::default()).unwrap_err(),
        ModelError::BadTensor("row not a multiple of block size")
    );
    assert_eq!(
        Gguf::parse(&bad_shape, &Limits::default()).unwrap_err(),
        GgufError::BadTensorShape
    );

    // Valid K header, payload one byte short: typed truncated-data error.
    for (ty, block_bytes) in [(12u32, 144usize), (13, 176), (14, 210)] {
        let mut bytes =
            gguf_with_shape("blk.0.a.weight", ty, &[256, 2], &vec![0u8; 2 * block_bytes]);
        bytes.pop();
        assert_eq!(
            inspect_bytes(&bytes, &InspectLimits::default()).unwrap_err(),
            ModelError::BadTensor("tensor data beyond end of file")
        );
        assert_eq!(
            Gguf::parse(&bytes, &Limits::default()).unwrap_err(),
            GgufError::TensorOutOfBounds
        );
    }

    // Header cut inside the tensor table: typed Truncated error.
    let valid = gguf_with_shape("blk.0.a.weight", 12, &[256, 1], &[0u8; 144]);
    for cut in [4usize, 8, 16, 24] {
        assert_eq!(
            inspect_bytes(&valid[..cut], &InspectLimits::default()).unwrap_err(),
            ModelError::Truncated
        );
    }
}
