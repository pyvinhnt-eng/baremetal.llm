//! Scalar `Q2_K` / `Q3_K` / `TQ1_0` dot products and matvec/matmul against
//! llama.cpp's generic reference (`tools/models/phase24_ref.cpp`, compiled
//! with FP contraction off), bit for bit.
//!
//! The `#[ignore]`d test checks real Loyal rows from a local dump:
//! `phase24_ref real loyal-6gb.gguf > rows.json`, then
//! `LOYAL_REF_ROWS=rows.json cargo test --release -p backend-scalar --test
//! kquant2_vectors -- --ignored`.

#[path = "../../../tests/support/json.rs"]
mod json;

use backend_scalar::{
    dot_row_q2_k, dot_row_q3_k, dot_row_tq1_0, matmul, quantize_row_q8_k, Scalar,
};
use compute::{
    dequantize_row, Activation, Backend, GgmlType, WeightMatrix, Q8_K_BLOCK_BYTES, QK_K,
};
use json::Json;
use std::path::PathBuf;

type DotRow = fn(&[u8], &[u8]) -> f32;

const TYPES: [(&str, GgmlType, DotRow); 3] = [
    ("q2_k", GgmlType::Q2_K, dot_row_q2_k),
    ("q3_k", GgmlType::Q3_K, dot_row_q3_k),
    ("tq1_0", GgmlType::TQ1_0, dot_row_tq1_0),
];

fn read_json(path: &PathBuf) -> Json {
    let text = std::fs::read_to_string(path).expect("read vector json");
    json::parse(&text).expect("parse vector json")
}

fn load_vectors() -> Json {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    read_json(&root.join("tests/vectors/kquant2_vectors.json"))
}

fn get<'a>(v: &'a Json, key: &str) -> &'a Json {
    v.get(key)
        .unwrap_or_else(|| panic!("missing json key {key}"))
}

fn arr<'a>(v: &'a Json, key: &str) -> &'a [Json] {
    get(v, key).as_arr().expect("array")
}

fn u32s(v: &Json, key: &str) -> Vec<u32> {
    arr(v, key)
        .iter()
        .map(|x| u32::try_from(x.as_u64().expect("uint")).expect("u32"))
        .collect()
}

fn u8s(v: &Json, key: &str) -> Vec<u8> {
    u32s(v, key)
        .into_iter()
        .map(|x| u8::try_from(x).expect("u8"))
        .collect()
}

fn dot_bits(case: &Json) -> u32 {
    u32::try_from(get(case, "dot_bits").as_u64().expect("uint")).expect("u32")
}

/// Runs one row through the row kernel and the backend matvec.
fn check_dot(ty: GgmlType, dot: DotRow, w: &[u8], xq: &[u8], want: u32, what: &str) {
    assert_eq!(dot(w, xq).to_bits(), want, "{what}: row dot");
    let cols = xq.len() / Q8_K_BLOCK_BYTES * QK_K;
    let m = WeightMatrix::new(ty, 1, cols, w).expect("matrix");
    let f32s = vec![0f32; cols];
    let act = Activation {
        f32: &f32s,
        q8: None,
        q8_k: Some(xq),
    };
    let mut out = [0f32; 1];
    Scalar.matvec(&m, &act, 0..1, &mut out);
    assert_eq!(out[0].to_bits(), want, "{what}: matvec");
}

#[test]
fn q8_k_quantizer_matches_oracle_inputs() {
    let doc = load_vectors();
    for (key, _, _) in TYPES {
        for x in arr(get(&doc, key), "x") {
            let floats: Vec<f32> = u32s(x, "x_bits").into_iter().map(f32::from_bits).collect();
            let mut got = vec![0u8; Q8_K_BLOCK_BYTES];
            quantize_row_q8_k(&floats, &mut got);
            assert_eq!(got, u8s(x, "q8_k_bytes"), "{key}");
        }
    }
}

#[test]
fn block_and_row_dots_bit_exact() {
    let doc = load_vectors();
    for (key, ty, dot) in TYPES {
        let t = get(&doc, key);
        let blocks = arr(t, "blocks");
        let xs = arr(t, "x");
        let want = u32s(t, "block_dot_bits");
        assert_eq!((blocks.len(), xs.len(), want.len()), (7, 5, 35), "{key}");
        for (w, block) in blocks.iter().enumerate() {
            let wb = u8s(block, "weight_bytes");
            for (c, x) in xs.iter().enumerate() {
                let what = format!("{key} weight {w} x {c}");
                check_dot(ty, dot, &wb, &u8s(x, "q8_k_bytes"), want[w * 5 + c], &what);
            }
        }
        let rows = arr(t, "rows");
        assert_eq!(rows.len(), 4, "{key}");
        for (i, row) in rows.iter().enumerate() {
            check_dot(
                ty,
                dot,
                &u8s(row, "weight_bytes"),
                &u8s(row, "q8_k_bytes"),
                dot_bits(row),
                &format!("{key} row {i}"),
            );
        }
    }
    let every = get(get(&doc, "tq1_0"), "every_byte");
    check_dot(
        GgmlType::TQ1_0,
        dot_row_tq1_0,
        &u8s(every, "weight_bytes"),
        &u8s(every, "q8_k_bytes"),
        dot_bits(every),
        "tq1_0 every byte",
    );
}

#[test]
fn matmul_matches_row_dots_over_rows_and_tokens() {
    let doc = load_vectors();
    for (key, ty, dot) in TYPES {
        // The two weight blocks of the two-block row, as two one-block rows
        // and two tokens.
        let row = &arr(get(&doc, key), "rows")[0];
        let w = u8s(row, "weight_bytes");
        let xq = u8s(row, "q8_k_bytes");
        let m = WeightMatrix::new(ty, 2, QK_K, &w).expect("matrix");
        let x = vec![0f32; 2 * QK_K];
        let mut out = [0f32; 4];
        matmul(&m, &x, None, Some(&xq), 2, 0..2, &mut out);
        let mut via_backend = [0f32; 4];
        Scalar.matmul(&m, &x, None, Some(&xq), 2, 0..2, &mut via_backend);
        for t in 0..2 {
            for r in 0..2 {
                let want = dot(
                    &w[r * ty.block_bytes()..(r + 1) * ty.block_bytes()],
                    &xq[t * Q8_K_BLOCK_BYTES..(t + 1) * Q8_K_BLOCK_BYTES],
                );
                assert_eq!(out[t * 2 + r].to_bits(), want.to_bits(), "{key}");
                assert_eq!(via_backend[t * 2 + r].to_bits(), want.to_bits(), "{key}");
            }
        }
    }
}

#[test]
fn truncated_and_mismatched_inputs_are_refused() {
    for (key, ty, dot) in TYPES {
        let w = vec![0u8; ty.block_bytes()];
        let x = vec![0u8; Q8_K_BLOCK_BYTES];
        assert!(
            std::panic::catch_unwind(|| dot(&w[1..], &x)).is_err(),
            "{key} weight"
        );
        assert!(
            std::panic::catch_unwind(|| dot(&w, &x[1..])).is_err(),
            "{key} activation"
        );
    }
}

#[test]
#[ignore = "needs LOYAL_REF_ROWS (phase24_ref real <gguf>)"]
fn real_loyal_rows_bit_exact() {
    let path = PathBuf::from(std::env::var("LOYAL_REF_ROWS").expect("set LOYAL_REF_ROWS"));
    let doc = read_json(&path);
    let rows = arr(&doc, "rows");
    let mut seen = [0usize; 3];
    for entry in rows {
        let id = u32::try_from(get(entry, "type_id").as_u64().expect("uint")).expect("u32");
        let ty = GgmlType::from_id(id).expect("type");
        let i = TYPES.iter().position(|t| t.1 == ty).expect("phase 24 type");
        seen[i] += 1;
        let case = get(entry, "case");
        let name = get(case, "name").as_str().expect("name");
        let w = u8s(case, "weight_bytes");
        let want = u32s(case, "dequant_bits");
        let mut got = vec![0f32; want.len()];
        dequantize_row(ty, &w, &mut got);
        let got: Vec<u32> = got.iter().map(|x| x.to_bits()).collect();
        assert_eq!(got, want, "{name}: dequant");
        check_dot(
            ty,
            TYPES[i].2,
            &w,
            &u8s(case, "q8_k_bytes"),
            dot_bits(case),
            name,
        );
    }
    assert!(seen.iter().all(|&n| n > 0), "all three types: {seen:?}");
    println!("checked rows per type (Q2_K, Q3_K, TQ1_0): {seen:?}");
}
