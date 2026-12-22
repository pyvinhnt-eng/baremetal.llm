//! Host vector tests for the scalar K-quant reference: Q8_K quantizer bytes,
//! exact integer partials, canonical dot order and scalar dequant re-exports
//! against the llama.cpp oracle (`tests/vectors/kquant_vectors.json`).

#[path = "../../../tests/support/json.rs"]
mod json;

use backend_scalar::{
    dequantize_row_q4_k, dequantize_row_q5_k, dequantize_row_q6_k, dot_block_q4_k,
    dot_block_q4_k_integers, dot_block_q5_k, dot_block_q5_k_integers, dot_block_q6_k,
    dot_block_q6_k_integers, dot_row_q4_k, dot_row_q5_k, dot_row_q6_k, quantize_row_q8_k,
};
use json::Json;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn load_vectors() -> Json {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("tests/vectors/kquant_vectors.json"))
        .expect("read kquant vector json");
    json::parse(&text).expect("parse kquant vector json")
}

fn get<'a>(v: &'a Json, key: &str) -> &'a Json {
    v.get(key)
        .unwrap_or_else(|| panic!("missing json key {key}"))
}

fn as_str(v: &Json) -> String {
    v.as_str().expect("string").to_string()
}

fn as_u64(v: &Json) -> u64 {
    v.as_u64().expect("uint")
}

fn as_u32_vec(v: &Json) -> Vec<u32> {
    v.as_arr()
        .expect("array")
        .iter()
        .map(|x| u32::try_from(as_u64(x)).expect("u32"))
        .collect()
}

fn as_i32_vec(v: &Json) -> Vec<i32> {
    v.as_arr()
        .expect("array")
        .iter()
        .map(|x| {
            let n = x.as_f64().expect("number");
            let i = n as i64;
            assert_eq!(i as f64, n, "integer");
            i32::try_from(i).expect("i32")
        })
        .collect()
}

fn as_i64_scalar(v: &Json) -> i32 {
    let n = v.as_f64().expect("number");
    let i = n as i64;
    assert_eq!(i as f64, n, "integer");
    i32::try_from(i).expect("i32")
}

fn as_u8_vec(v: &Json) -> Vec<u8> {
    v.as_arr()
        .expect("array")
        .iter()
        .map(|x| u8::try_from(as_u64(x)).expect("u8"))
        .collect()
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn rel_diff_bits(a: u32, b: u32) -> f64 {
    let fa = f32::from_bits(a) as f64;
    let fb = f32::from_bits(b) as f64;
    let denom = fa.abs().max(fb.abs()).max(1e-300);
    (fa - fb).abs() / denom
}

#[test]
fn q8_k_quantizer_bytes_match_vectors_and_ties() {
    let doc = load_vectors();
    let blocks = get(get(&doc, "q8_k"), "blocks")
        .as_arr()
        .expect("q8 blocks");
    let mut expected_by_name = BTreeMap::new();
    let mut x_by_name = BTreeMap::new();
    for b in blocks {
        let name = as_str(get(b, "name"));
        let xbits = as_u32_vec(get(b, "x_bits"));
        assert_eq!(xbits.len(), 256);
        let x: Vec<f32> = xbits.iter().map(|&u| f32::from_bits(u)).collect();
        let expected = as_u8_vec(get(b, "raw"));
        assert_eq!(expected.len(), 292);
        let d = as_u64(get(b, "d_bits")) as u32;
        assert_eq!(
            u32::from_le_bytes([expected[0], expected[1], expected[2], expected[3]]),
            d
        );
        let bsums = as_i32_vec(get(b, "bsums"));
        for (g, &want) in bsums.iter().enumerate() {
            let got = i16::from_le_bytes([expected[260 + 2 * g], expected[260 + 2 * g + 1]]);
            assert_eq!(i32::from(got), want, "oracle bsums {name} {g}");
        }
        let mut got = vec![0u8; 292];
        quantize_row_q8_k(&x, &mut got);
        assert_eq!(got, expected, "Q8_K quantizer {name}");
        expected_by_name.insert(name.clone(), expected);
        x_by_name.insert(name, x);
    }
    let names: Vec<&str> = expected_by_name.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        ["max_extreme", "min_extreme", "random", "tie", "zero"]
    );

    // Zero block: our documented contract writes d=0, qs=0, bsums=0.
    let zero = &expected_by_name["zero"];
    assert!(zero.iter().all(|&b| b == 0));
    let zero_x = vec![0.0f32; 256];
    let mut got_zero = vec![0xffu8; 292];
    quantize_row_q8_k(&zero_x, &mut got_zero);
    assert_eq!(&got_zero, zero);

    // Tie block: explicit ties-to-even spots 0.5->0, 1.5->2, 2.5->2,
    // -1.5->-2, -2.5->-2 with iscale=1.
    let tie = &expected_by_name["tie"];
    let tie_qs = &tie[4..260];
    assert_eq!(tie_qs[0] as i8, -127); // x[0] = -127
    assert_eq!(tie_qs[1], 0u8); // x[1] = 0.5
    assert_eq!(tie_qs[2], 2); // x[2] = 1.5
    assert_eq!(tie_qs[3], 2); // x[3] = 2.5
    assert_eq!(tie_qs[5] as i8, 0); // x[5] = -0.5
    assert_eq!(tie_qs[6] as i8, -2); // x[6] = -1.5
    assert_eq!(tie_qs[7] as i8, -2); // x[7] = -2.5
    assert_eq!(tie_qs[13] as i8, 126); // x[13] = 126.5
    assert_eq!(tie_qs[14] as i8, -126); // x[14] = -126.5
    assert_eq!(&tie[..4], &1.0f32.to_le_bytes());

    // Concatenated blocks process independently.
    let x_random = &x_by_name["random"];
    let x_zero = &x_by_name["zero"];
    let mut both_x = x_random.clone();
    both_x.extend_from_slice(x_zero);
    let mut both_expected = expected_by_name["random"].clone();
    both_expected.extend_from_slice(&expected_by_name["zero"]);
    let mut both_got = vec![0u8; 2 * 292];
    quantize_row_q8_k(&both_x, &mut both_got);
    assert_eq!(both_got, both_expected);
}

#[test]
fn scalar_dequant_reexports_match_vectors() {
    let doc = load_vectors();
    for (key, dequant) in [
        ("q4_k", dequantize_row_q4_k as fn(&[u8], &mut [f32])),
        ("q5_k", dequantize_row_q5_k),
        ("q6_k", dequantize_row_q6_k),
    ] {
        let cases = get(get(&doc, key), "dequant").as_arr().expect("dequant");
        for case in cases {
            let name = as_str(get(case, "name"));
            let bytes = as_u8_vec(get(case, "weight_bytes"));
            let want = as_u32_vec(get(case, "out_bits"));
            let mut out = [0f32; 256];
            dequant(bytes.as_slice(), &mut out);
            assert_eq!(bits(&out), want, "{key}/{name}");
        }
    }
}

#[test]
fn integer_partials_and_dot_vectors_match_canonical_order() {
    let doc = load_vectors();
    let q8_blocks = get(get(&doc, "q8_k"), "blocks")
        .as_arr()
        .expect("q8 blocks");
    let mut q8_raw = BTreeMap::new();
    for b in q8_blocks {
        q8_raw.insert(as_str(get(b, "name")), as_u8_vec(get(b, "raw")));
    }
    let mut max_llama_rel = 0.0f64;
    for key in ["q4_k", "q5_k", "q6_k"] {
        let section = get(&doc, key);
        let mut weights = BTreeMap::new();
        for case in get(section, "dequant").as_arr().expect("dequant") {
            weights.insert(
                as_str(get(case, "name")),
                as_u8_vec(get(case, "weight_bytes")),
            );
        }
        let dots = get(section, "dots").as_arr().expect("dots");
        for entry in dots {
            let name = as_str(get(entry, "name"));
            let w = &weights[&as_str(get(entry, "weight_case"))];
            let x = &q8_raw[&as_str(get(entry, "x_case"))];
            let want_qsum = as_i64_scalar(get(entry, "qsum"));
            let want_bias = as_i64_scalar(get(entry, "bias"));
            let want_bits = as_u64(get(entry, "canonical_bits")) as u32;
            let canon = match key {
                "q4_k" => {
                    assert_eq!(dot_block_q4_k_integers(w, x), (want_qsum, want_bias));
                    dot_block_q4_k(w, x)
                }
                "q5_k" => {
                    assert_eq!(dot_block_q5_k_integers(w, x), (want_qsum, want_bias));
                    dot_block_q5_k(w, x)
                }
                _ => {
                    assert_eq!(dot_block_q6_k_integers(w, x), want_qsum);
                    assert_eq!(want_bias, 0);
                    dot_block_q6_k(w, x)
                }
            };
            assert_eq!(canon.to_bits(), want_bits, "{key}/{name} canonical bits");

            // Single-block row dot has the same canonical order.
            let row = match key {
                "q4_k" => dot_row_q4_k(w, x),
                "q5_k" => dot_row_q5_k(w, x),
                _ => dot_row_q6_k(w, x),
            };
            assert_eq!(row.to_bits(), want_bits, "{key}/{name} row bits");

            let gen = as_u64(get(entry, "llama_generic_bits")) as u32;
            let disp = as_u64(get(entry, "llama_dispatch_bits")) as u32;
            max_llama_rel = max_llama_rel
                .max(rel_diff_bits(want_bits, gen))
                .max(rel_diff_bits(want_bits, disp));
        }

        let row = get(section, "row");
        let w_cases = get(row, "weight_cases").as_arr().expect("weight_cases");
        let x_cases = get(row, "x_cases").as_arr().expect("x_cases");
        assert_eq!(w_cases.len(), 4);
        assert_eq!(x_cases.len(), 4);
        let want_qsum = as_i32_vec(get(row, "qsum"));
        let want_bias = as_i32_vec(get(row, "bias"));
        let want_bits = as_u64(get(row, "canonical_bits")) as u32;
        let mut w_row = Vec::new();
        let mut x_row = Vec::new();
        for b in 0..4 {
            let ws = as_str(&w_cases[b]);
            let xs = as_str(&x_cases[b]);
            let w = &weights[&ws];
            let x = &q8_raw[&xs];
            match key {
                "q4_k" => {
                    assert_eq!(
                        dot_block_q4_k_integers(w, x),
                        (want_qsum[b], want_bias[b]),
                        "{key} row block {b}"
                    );
                }
                "q5_k" => {
                    assert_eq!(
                        dot_block_q5_k_integers(w, x),
                        (want_qsum[b], want_bias[b]),
                        "{key} row block {b}"
                    );
                }
                _ => {
                    assert_eq!(
                        dot_block_q6_k_integers(w, x),
                        want_qsum[b],
                        "{key} row block {b}"
                    );
                    assert_eq!(want_bias[b], 0);
                }
            }
            w_row.extend_from_slice(w);
            x_row.extend_from_slice(x);
        }
        let row_bits = match key {
            "q4_k" => dot_row_q4_k(&w_row, &x_row),
            "q5_k" => dot_row_q5_k(&w_row, &x_row),
            _ => dot_row_q6_k(&w_row, &x_row),
        };
        assert_eq!(row_bits.to_bits(), want_bits, "{key} row canonical bits");
        let gen = as_u64(get(row, "llama_generic_bits")) as u32;
        let disp = as_u64(get(row, "llama_dispatch_bits")) as u32;
        max_llama_rel = max_llama_rel
            .max(rel_diff_bits(want_bits, gen))
            .max(rel_diff_bits(want_bits, disp));
    }
    // llama.cpp generic/NEON use different f32 accumulation orders; only
    // rounding-level differences are expected from the canonical order.
    assert!(
        max_llama_rel < 1e-4,
        "max relative diff vs llama.cpp dot = {max_llama_rel}"
    );
}
