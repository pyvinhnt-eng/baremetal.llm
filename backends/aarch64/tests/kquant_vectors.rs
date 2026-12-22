//! Host vector tests for the AArch64 Q8_K quantizer and Q4_K/Q5_K/Q6_K
//! matvec/matmul kernels against the committed llama.cpp oracle
//! (`tests/vectors/kquant_vectors.json`) and the scalar canonical reference.

#[path = "../../../tests/support/json.rs"]
mod json;

use backend_aarch64::Aarch64;
use backend_scalar::Scalar;
use compute::{
    Activation, Backend, GgmlType, WeightMatrix, Q4_K_BLOCK_BYTES, Q5_K_BLOCK_BYTES,
    Q6_K_BLOCK_BYTES, Q8_K_BLOCK_BYTES, QK_K,
};
use json::Json;
use platform_api::CpuFeatures;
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

fn as_u8_vec(v: &Json) -> Vec<u8> {
    v.as_arr()
        .expect("array")
        .iter()
        .map(|x| u8::try_from(as_u64(x)).expect("u8"))
        .collect()
}

fn features(neon: bool, dotprod: bool, fp16: bool) -> CpuFeatures {
    CpuFeatures {
        neon,
        fp16,
        dotprod,
        i8mm: false,
        sve: false,
    }
}

fn paths() -> Vec<(&'static str, Aarch64)> {
    vec![
        ("scalar", Aarch64::new(CpuFeatures::default())),
        ("neon", Aarch64::new(features(true, false, false))),
        ("neon-dotprod", Aarch64::new(features(true, true, false))),
        ("neon-fp16", Aarch64::new(features(true, false, true))),
        (
            "neon-dotprod-fp16",
            Aarch64::new(features(true, true, true)),
        ),
    ]
}

fn host_ok(b: &Aarch64) -> bool {
    #[cfg(target_arch = "aarch64")]
    {
        if b.features.neon
            && b.features.dotprod
            && !std::arch::is_aarch64_feature_detected!("dotprod")
        {
            return false;
        }
        if b.features.neon && b.features.fp16 && !std::arch::is_aarch64_feature_detected!("fp16") {
            return false;
        }
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        let _ = b;
    }
    true
}

#[test]
fn q8_k_quantizer_matches_oracle_and_scalar() {
    let doc = load_vectors();
    let blocks = get(get(&doc, "q8_k"), "blocks")
        .as_arr()
        .expect("q8 blocks");
    let mut all_x = Vec::new();
    let mut all_want = Vec::new();
    let mut zero_seen = false;
    let mut tie_seen = false;
    for b in blocks {
        let name = as_str(get(b, "name"));
        let xbits = as_u32_vec(get(b, "x_bits"));
        assert_eq!(xbits.len(), QK_K);
        let x: Vec<f32> = xbits.iter().map(|&u| f32::from_bits(u)).collect();
        let expected = as_u8_vec(get(b, "raw"));
        assert_eq!(expected.len(), Q8_K_BLOCK_BYTES);
        let mut scalar_out = vec![0u8; expected.len()];
        Scalar.quantize_row_q8_k(&x, &mut scalar_out);
        assert_eq!(scalar_out, expected, "scalar oracle {name}");
        for (label, backend) in paths() {
            if !host_ok(&backend) {
                continue;
            }
            let mut got = vec![0u8; expected.len()];
            backend.quantize_row_q8_k(&x, &mut got);
            assert_eq!(got, expected, "{label} oracle Q8_K {name}");
        }
        zero_seen |= name == "zero";
        tie_seen |= name == "tie";
        all_x.extend_from_slice(&x);
        all_want.extend_from_slice(&expected);
    }
    assert!(zero_seen && tie_seen, "oracle zero/tie blocks present");
    let mut got = vec![0u8; all_want.len()];
    for (label, backend) in paths() {
        if !host_ok(&backend) {
            continue;
        }
        got.fill(0);
        backend.quantize_row_q8_k(&all_x, &mut got);
        assert_eq!(got, all_want, "{label} concatenated oracle blocks");
    }
}

#[test]
fn kquant_oracle_dots_and_extreme_matrices_match_scalar() {
    let doc = load_vectors();
    let mut q8_raw = BTreeMap::new();
    for b in get(get(&doc, "q8_k"), "blocks")
        .as_arr()
        .expect("q8 blocks")
    {
        q8_raw.insert(as_str(get(b, "name")), as_u8_vec(get(b, "raw")));
    }
    let q8_names: Vec<String> = q8_raw.keys().cloned().collect();
    for (key, ty) in [
        ("q4_k", GgmlType::Q4_K),
        ("q5_k", GgmlType::Q5_K),
        ("q6_k", GgmlType::Q6_K),
    ] {
        let section = get(&doc, key);
        let mut weights = BTreeMap::new();
        for case in get(section, "dequant").as_arr().expect("dequant") {
            let name = as_str(get(case, "name"));
            let bytes = as_u8_vec(get(case, "weight_bytes"));
            let want_len = match ty {
                GgmlType::Q4_K => Q4_K_BLOCK_BYTES,
                GgmlType::Q5_K => Q5_K_BLOCK_BYTES,
                _ => Q6_K_BLOCK_BYTES,
            };
            assert_eq!(bytes.len(), want_len, "{key}/{name} block size");
            weights.insert(name, bytes);
        }
        for entry in get(section, "dots").as_arr().expect("dots") {
            let wname = as_str(get(entry, "weight_case"));
            let xname = as_str(get(entry, "x_case"));
            let want_bits = as_u64(get(entry, "canonical_bits")) as u32;
            let wbytes = &weights[&wname];
            let xraw = &q8_raw[&xname];
            let w = WeightMatrix::new(ty, 1, QK_K, wbytes).unwrap();
            let xf = vec![0f32; QK_K];
            let act = Activation {
                f32: &xf,
                q8: None,
                q8_k: Some(xraw),
            };
            let mut scalar_out = [0f32; 1];
            Scalar.matvec(&w, &act, 0..1, &mut scalar_out);
            assert_eq!(
                scalar_out[0].to_bits(),
                want_bits,
                "{key} {wname} x {xname} scalar oracle"
            );
            for (label, backend) in paths() {
                if !host_ok(&backend) {
                    continue;
                }
                let mut out = [0f32; 1];
                backend.matvec(&w, &act, 0..1, &mut out);
                assert_eq!(
                    out[0].to_bits(),
                    want_bits,
                    "{label} {key} {wname} x {xname} matvec oracle"
                );
                // Batched path with two identical tokens.
                let xf2 = vec![0f32; 2 * QK_K];
                let mut xq2 = xraw.clone();
                xq2.extend_from_slice(xraw);
                let mut out2 = [0f32; 2];
                backend.matmul(&w, &xf2, None, Some(&xq2), 2, 0..1, &mut out2);
                assert_eq!(
                    out2[0].to_bits(),
                    want_bits,
                    "{label} {key} {wname} x {xname} matmul token 0 oracle"
                );
                assert_eq!(
                    out2[1].to_bits(),
                    want_bits,
                    "{label} {key} {wname} x {xname} matmul token 1 oracle"
                );
            }
        }

        // Assemble multi-row/multi-token extreme matrices from the oracle
        // blocks so the four-row matvec groups and four-token matmul tiles all
        // see tie/zero/extreme inputs, including two super-blocks per row.
        let wnames: Vec<String> = weights.keys().cloned().collect();
        for &cols in &[QK_K, 2 * QK_K] {
            for &rows in &[5usize, 10] {
                let nb = cols / QK_K;
                let mut data = Vec::new();
                for r in 0..rows {
                    for b in 0..nb {
                        data.extend_from_slice(&weights[&wnames[(r + b) % wnames.len()]]);
                    }
                }
                let w = WeightMatrix::new(ty, rows, cols, &data).unwrap();
                let tokens = 5usize;
                let qrow = nb * Q8_K_BLOCK_BYTES;
                let mut xq = Vec::with_capacity(tokens * qrow);
                for t in 0..tokens {
                    for b in 0..nb {
                        xq.extend_from_slice(&q8_raw[&q8_names[(t + b) % q8_names.len()]]);
                    }
                }
                let xf = vec![0f32; tokens * cols];
                for range in [0..rows, 1..rows, 0..rows.min(4), rows / 2..rows] {
                    let n = range.len();
                    let mut want = vec![0f32; tokens * n];
                    Scalar.matmul(&w, &xf, None, Some(&xq), tokens, range.clone(), &mut want);
                    let want_bits: Vec<u32> = want.iter().map(|v| v.to_bits()).collect();
                    let act = Activation {
                        f32: &xf[..cols],
                        q8: None,
                        q8_k: Some(&xq[..qrow]),
                    };
                    let mut want_mv = vec![0f32; n];
                    Scalar.matvec(&w, &act, range.clone(), &mut want_mv);
                    let want_mv_bits: Vec<u32> = want_mv.iter().map(|v| v.to_bits()).collect();
                    for (label, backend) in paths() {
                        if !host_ok(&backend) {
                            continue;
                        }
                        let mut got = vec![0f32; tokens * n];
                        backend.matmul(&w, &xf, None, Some(&xq), tokens, range.clone(), &mut got);
                        let got_bits: Vec<u32> = got.iter().map(|v| v.to_bits()).collect();
                        assert_eq!(
                            got_bits, want_bits,
                            "{label} {key} extreme matmul rows={rows} cols={cols} tokens={tokens} range={range:?}"
                        );
                        let mut got_mv = vec![0f32; n];
                        backend.matvec(&w, &act, range.clone(), &mut got_mv);
                        assert_eq!(
                            got_mv.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                            want_mv_bits,
                            "{label} {key} extreme matvec rows={rows} cols={cols} range={range:?}"
                        );
                    }
                }
            }
        }
    }
}
