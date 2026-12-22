//! Synthetic K-quant Llama fixture (Q4_K/Q5_K/Q6_K weights) exercised through
//! `Model::load` / `Session` on the scalar backend and compared against a naive
//! f64 reference that dequantizes each weight row independently and evaluates
//! the decoder math in f64. Also checks that Q8_K scratch is conditional and
//! counted in the session plan/memory.

use backend_scalar::Scalar;
use compute::{dequantize_row, f16::f32_to_f16, GgmlType, Q8_K_BLOCK_BYTES, QK_K};
use inference_core::memory::{fill_session_memory, LEDGER_LEN, SCRATCH};
use inference_core::{Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::InlinePool;

const VOCAB: usize = 32;
const DIM: usize = 256;
const HIDDEN: usize = 512;
const N_LAYERS: usize = 1;
const N_HEADS: usize = 4;
const N_KV_HEADS: usize = 2;
const HEAD_DIM: usize = DIM / N_HEADS;
const KV_DIM: usize = N_KV_HEADS * HEAD_DIM;
const MAX_SEQ: usize = 32;

fn push_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}
fn kv_str(out: &mut Vec<u8>, key: &str, val: &str) {
    push_str(out, key);
    out.extend_from_slice(&8u32.to_le_bytes());
    push_str(out, val);
}
fn kv_u32(out: &mut Vec<u8>, key: &str, val: u32) {
    push_str(out, key);
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&val.to_le_bytes());
}
fn kv_f32(out: &mut Vec<u8>, key: &str, val: f32) {
    push_str(out, key);
    out.extend_from_slice(&6u32.to_le_bytes());
    out.extend_from_slice(&val.to_le_bytes());
}
fn kv_str_array(out: &mut Vec<u8>, key: &str, vals: &[String]) {
    push_str(out, key);
    out.extend_from_slice(&9u32.to_le_bytes());
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
    for v in vals {
        push_str(out, v);
    }
}

fn gen(seed: u64, n: usize, scale: f32, bias: f32) -> Vec<f32> {
    let mut x = seed;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let u = ((x >> 33) as u32) as f32 / (u32::MAX as f32 * 0.5) - 1.0;
        out.push(bias + u * scale);
    }
    out
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }
    fn byte(&mut self) -> u8 {
        (self.next() >> 33) as u8
    }
}

/// Deterministic finite K-quant matrix bytes for `rows × cols` (cols must be a
/// multiple of 256). Scale factors are kept small so the synthetic model
/// produces finite, O(1) activations.
fn k_matrix(ty: GgmlType, rows: usize, cols: usize, seed: u64) -> Vec<u8> {
    let rb = ty.row_bytes(cols).expect("K row shape");
    let mut rng = Rng(seed ^ 0x9e3779b97f4a7c15);
    let mut out = vec![0u8; rows * rb];
    let block_bytes = ty.block_bytes();
    for blk in out.chunks_exact_mut(block_bytes) {
        match ty {
            GgmlType::Q4_K => {
                blk[..2].copy_from_slice(&f32_to_f16(0.0015).to_le_bytes());
                blk[2..4].copy_from_slice(&f32_to_f16(0.0007).to_le_bytes());
                for b in &mut blk[4..] {
                    *b = rng.byte();
                }
            }
            GgmlType::Q5_K => {
                blk[..2].copy_from_slice(&f32_to_f16(0.0012).to_le_bytes());
                blk[2..4].copy_from_slice(&f32_to_f16(0.0006).to_le_bytes());
                for b in &mut blk[4..] {
                    *b = rng.byte();
                }
            }
            GgmlType::Q6_K => {
                for b in &mut blk[..192] {
                    *b = rng.byte();
                }
                for b in &mut blk[192..208] {
                    *b = ((rng.byte() % 63) as i16 - 31) as i8 as u8;
                }
                blk[208..210].copy_from_slice(&f32_to_f16(0.0010).to_le_bytes());
            }
            _ => panic!("not a K type: {ty:?}"),
        }
    }
    out
}

fn f32_vec(n: usize, seed: u64) -> Vec<u8> {
    let mut v = Vec::with_capacity(n * 4);
    for x in gen(seed, n, 0.3, 1.0) {
        v.extend_from_slice(&x.to_le_bytes());
    }
    v
}

struct Tensor {
    name: &'static str,
    dims: Vec<u64>,
    ty: GgmlType,
    data: Vec<u8>,
}

fn build_gguf(ty_override: Option<GgmlType>) -> (Vec<u8>, Vec<Tensor>) {
    let mut tensors = Vec::new();
    let mut add = |name: &'static str, dims: Vec<u64>, ty: GgmlType, seed: u64| {
        let elems: usize = dims.iter().map(|&d| d as usize).product();
        let data = if ty == GgmlType::F32 {
            f32_vec(elems, seed)
        } else {
            let rows = dims[1] as usize;
            let cols = dims[0] as usize;
            k_matrix(ty, rows, cols, seed)
        };
        tensors.push(Tensor {
            name,
            dims,
            ty,
            data,
        });
    };
    let matrix_ty = |fallback: GgmlType| ty_override.unwrap_or(fallback);
    add(
        "token_embd.weight",
        vec![DIM as u64, VOCAB as u64],
        matrix_ty(GgmlType::Q4_K),
        1,
    );
    add(
        "output.weight",
        vec![DIM as u64, VOCAB as u64],
        matrix_ty(GgmlType::Q6_K),
        2,
    );
    add("output_norm.weight", vec![DIM as u64], GgmlType::F32, 3);
    add("blk.0.attn_norm.weight", vec![DIM as u64], GgmlType::F32, 4);
    add("blk.0.ffn_norm.weight", vec![DIM as u64], GgmlType::F32, 5);
    add(
        "blk.0.attn_q.weight",
        vec![DIM as u64, DIM as u64],
        matrix_ty(GgmlType::Q4_K),
        6,
    );
    add(
        "blk.0.attn_k.weight",
        vec![DIM as u64, KV_DIM as u64],
        matrix_ty(GgmlType::Q5_K),
        7,
    );
    add(
        "blk.0.attn_v.weight",
        vec![DIM as u64, KV_DIM as u64],
        matrix_ty(GgmlType::Q6_K),
        8,
    );
    add(
        "blk.0.attn_output.weight",
        vec![DIM as u64, DIM as u64],
        matrix_ty(GgmlType::Q4_K),
        9,
    );
    add(
        "blk.0.ffn_gate.weight",
        vec![DIM as u64, HIDDEN as u64],
        matrix_ty(GgmlType::Q5_K),
        10,
    );
    add(
        "blk.0.ffn_up.weight",
        vec![DIM as u64, HIDDEN as u64],
        matrix_ty(GgmlType::Q6_K),
        11,
    );
    add(
        "blk.0.ffn_down.weight",
        vec![HIDDEN as u64, DIM as u64],
        matrix_ty(GgmlType::Q4_K),
        12,
    );

    let mut kv = Vec::new();
    kv_str(&mut kv, "general.architecture", "llama");
    let tokens: Vec<String> = (0..VOCAB).map(|i| format!("t{i}")).collect();
    kv_str_array(&mut kv, "tokenizer.ggml.tokens", &tokens);
    kv_u32(&mut kv, "llama.embedding_length", DIM as u32);
    kv_u32(&mut kv, "llama.feed_forward_length", HIDDEN as u32);
    kv_u32(&mut kv, "llama.block_count", N_LAYERS as u32);
    kv_u32(&mut kv, "llama.attention.head_count", N_HEADS as u32);
    kv_u32(&mut kv, "llama.attention.head_count_kv", N_KV_HEADS as u32);
    kv_u32(&mut kv, "llama.context_length", MAX_SEQ as u32);
    kv_f32(&mut kv, "llama.rope.freq_base", 10_000.0);
    kv_f32(&mut kv, "llama.attention.layer_norm_rms_epsilon", 1e-5);
    kv_u32(&mut kv, "llama.rope.dimension_count", HEAD_DIM as u32);

    let mut offsets = Vec::with_capacity(tensors.len());
    let mut off = 0u64;
    for t in &tensors {
        offsets.push(off);
        off += t.data.len() as u64;
        off = off.div_ceil(32) * 32;
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    out.extend_from_slice(&11u64.to_le_bytes());
    out.extend_from_slice(&kv);
    for (t, &offset) in tensors.iter().zip(&offsets) {
        push_str(&mut out, t.name);
        out.extend_from_slice(&(t.dims.len() as u32).to_le_bytes());
        for &d in &t.dims {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&t.ty.id().to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
    }
    while !out.len().is_multiple_of(32) {
        out.push(0);
    }
    let data_start = out.len();
    for (t, &offset) in tensors.iter().zip(&offsets) {
        assert_eq!(out.len(), data_start + offset as usize);
        out.extend_from_slice(&t.data);
    }
    (out, tensors)
}

fn dequant_rows(t: &Tensor) -> (usize, usize, Vec<f64>) {
    let rows = t.dims[1] as usize;
    let cols = t.dims[0] as usize;
    let rb = t.ty.row_bytes(cols).unwrap();
    let mut all = Vec::with_capacity(rows * cols);
    let mut row = vec![0f32; cols];
    for r in 0..rows {
        dequantize_row(t.ty, &t.data[r * rb..(r + 1) * rb], &mut row);
        all.extend(row.iter().map(|&v| f64::from(v)));
    }
    (rows, cols, all)
}

fn f32_rows(t: &Tensor) -> (usize, usize, Vec<f64>) {
    let rows = match t.dims.len() {
        1 => 1,
        _ => t.dims[1] as usize,
    };
    let cols = t.dims[0] as usize;
    let vals: Vec<f64> = t
        .data
        .chunks_exact(4)
        .map(|b| f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])))
        .collect();
    (rows, cols, vals)
}

fn matvec_q8_k(m: (usize, usize, &[f64]), x: &[f64], k_quant: bool) -> Vec<f64> {
    let (rows, cols, w) = m;
    assert_eq!(x.len(), cols);
    let xv: Vec<f64> = if k_quant {
        let xf: Vec<f32> = x.iter().map(|&v| v as f32).collect();
        let mut q = vec![0u8; cols / QK_K * Q8_K_BLOCK_BYTES];
        backend_scalar::quantize_row_q8_k(&xf, &mut q);
        let mut out = vec![0f64; cols];
        for (b, blk) in q.chunks_exact(Q8_K_BLOCK_BYTES).enumerate() {
            let d = f64::from(f32::from_le_bytes([blk[0], blk[1], blk[2], blk[3]]));
            for i in 0..QK_K {
                out[b * QK_K + i] = d * f64::from(blk[4 + i] as i8);
            }
        }
        out
    } else {
        x.to_vec()
    };
    (0..rows)
        .map(|r| {
            let row = &w[r * cols..(r + 1) * cols];
            row.iter().zip(&xv).map(|(a, b)| a * b).sum()
        })
        .collect()
}

fn rmsnorm(x: &[f64], w: &[f64], eps: f64) -> Vec<f64> {
    let ss = x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64;
    let scale = 1.0 / (ss + eps).sqrt();
    x.iter().zip(w).map(|(&v, &g)| v * scale * g).collect()
}

fn softmax(x: &mut [f64]) {
    let max = x.iter().fold(f64::NEG_INFINITY, |m, &v| m.max(v));
    let mut sum = 0.0;
    for v in x.iter_mut() {
        *v = (*v - max).exp();
        sum += *v;
    }
    for v in x.iter_mut() {
        *v /= sum;
    }
}

fn rope(v: &mut [f64], pos: usize, head_dim: usize, base: f64) {
    let theta_scale = base.powf(-2.0 / head_dim as f64);
    let mut theta = pos as f64;
    for i in 0..head_dim / 2 {
        let (s, c) = theta.sin_cos();
        let (x0, x1) = (v[2 * i], v[2 * i + 1]);
        v[2 * i] = x0 * c - x1 * s;
        v[2 * i + 1] = x0 * s + x1 * c;
        theta *= theta_scale;
    }
}

struct RefModel {
    mats: Vec<(usize, usize, Vec<f64>)>,
    norms: [Vec<f64>; 3],
    k_quant: bool,
}

fn ref_model(tensors: &[Tensor]) -> RefModel {
    let by_name = |name: &str| tensors.iter().find(|t| t.name == name).unwrap();
    let mat = |name: &str| {
        let t = by_name(name);
        let (r, c, v) = if t.ty == GgmlType::F32 {
            f32_rows(t)
        } else {
            dequant_rows(t)
        };
        (r, c, v)
    };
    let norm = |name: &str| f32_rows(by_name(name)).2;
    RefModel {
        k_quant: by_name("blk.0.attn_q.weight").ty.is_q8_k_activated(),
        mats: vec![
            mat("token_embd.weight"),
            mat("output.weight"),
            mat("blk.0.attn_q.weight"),
            mat("blk.0.attn_k.weight"),
            mat("blk.0.attn_v.weight"),
            mat("blk.0.attn_output.weight"),
            mat("blk.0.ffn_gate.weight"),
            mat("blk.0.ffn_up.weight"),
            mat("blk.0.ffn_down.weight"),
        ],
        norms: [
            norm("blk.0.attn_norm.weight"),
            norm("blk.0.ffn_norm.weight"),
            norm("output_norm.weight"),
        ],
    }
}

fn ref_logits(rm: &RefModel, tokens: &[u32]) -> Vec<f64> {
    let m = |i: usize| {
        let (r, c, ref v) = rm.mats[i];
        (r, c, v.as_slice())
    };
    let group = N_HEADS / N_KV_HEADS;
    let mut hidden: Vec<Vec<f64>> = tokens
        .iter()
        .map(|&tok| {
            let (_, cols, w) = m(0);
            w[tok as usize * cols..(tok as usize + 1) * cols].to_vec()
        })
        .collect();
    let mut k_cache: Vec<Vec<f64>> = Vec::new();
    let mut v_cache: Vec<Vec<f64>> = Vec::new();
    let mut next_hidden: Vec<Vec<f64>> = Vec::with_capacity(tokens.len());
    for (pos, x) in hidden.iter().enumerate() {
        let xb = rmsnorm(x, &rm.norms[0], 1e-5);
        let mut q = matvec_q8_k(m(2), &xb, rm.k_quant);
        let mut k = matvec_q8_k(m(3), &xb, rm.k_quant);
        let v = matvec_q8_k(m(4), &xb, rm.k_quant);
        for h in 0..N_HEADS {
            rope(
                &mut q[h * HEAD_DIM..(h + 1) * HEAD_DIM],
                pos,
                HEAD_DIM,
                10_000.0,
            );
        }
        for h in 0..N_KV_HEADS {
            rope(
                &mut k[h * HEAD_DIM..(h + 1) * HEAD_DIM],
                pos,
                HEAD_DIM,
                10_000.0,
            );
        }
        assert_eq!(k.len(), KV_DIM);
        k_cache.push(k);
        v_cache.push(v);
        let mut attn = vec![0.0f64; DIM];
        for h in 0..N_HEADS {
            let kvh = h / group;
            let mut scores = vec![0.0f64; pos + 1];
            for (t, ks) in k_cache.iter().enumerate().take(pos + 1) {
                let mut s = 0.0f64;
                for j in 0..HEAD_DIM {
                    s += q[h * HEAD_DIM + j] * ks[kvh * HEAD_DIM + j];
                }
                scores[t] = s / (HEAD_DIM as f64).sqrt();
            }
            softmax(&mut scores);
            for t in 0..=pos {
                for j in 0..HEAD_DIM {
                    attn[h * HEAD_DIM + j] += scores[t] * v_cache[t][kvh * HEAD_DIM + j];
                }
            }
        }
        let o = matvec_q8_k(m(5), &attn, rm.k_quant);
        let x1: Vec<f64> = x.iter().zip(&o).map(|(a, b)| a + b).collect();
        let xb2 = rmsnorm(&x1, &rm.norms[1], 1e-5);
        let gate = matvec_q8_k(m(6), &xb2, rm.k_quant);
        let up = matvec_q8_k(m(7), &xb2, rm.k_quant);
        let ff: Vec<f64> = gate
            .iter()
            .zip(&up)
            .map(|(&g, &u)| g / (1.0 + (-g).exp()) * u)
            .collect();
        let down = matvec_q8_k(m(8), &ff, rm.k_quant);
        next_hidden.push(x1.iter().zip(&down).map(|(a, b)| a + b).collect());
    }
    hidden.clear();
    let last = next_hidden.last().unwrap();
    let xb = rmsnorm(last, &rm.norms[2], 1e-5);
    matvec_q8_k(m(1), &xb, rm.k_quant)
}

fn check_forward(ty_override: Option<GgmlType>) {
    let (bytes, tensors) = build_gguf(ty_override);
    let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&g).unwrap();
    let rm = ref_model(&tensors);
    let opts = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len: MAX_SEQ,
        max_bytes: u64::MAX,
    };
    let plan = Session::plan(&model, &opts).unwrap();
    let mut session = Session::new(&model, opts).unwrap();
    assert_eq!(plan.total_bytes(), {
        let mem = session.memory();
        mem.kv_cache_bytes + mem.scratch_bytes
    });
    let bytes_attn = session.memory().kv_cache_bytes;
    let bytes_scratch = session.memory().scratch_bytes;
    let mut ledger = [0u64; LEDGER_LEN];
    fill_session_memory(&session, &mut ledger);
    assert_eq!(ledger[SCRATCH], bytes_scratch);
    if ty_override.is_none() {
        let q8_k = plan
            .buffers()
            .iter()
            .find(|b| b.name == "scratch.q8_k")
            .expect("K model plan must include scratch.q8_k");
        let expected = 16u64 * (HIDDEN.max(DIM).div_ceil(QK_K) as u64) * Q8_K_BLOCK_BYTES as u64;
        assert_eq!(q8_k.bytes, expected);
    } else {
        assert!(
            plan.buffers().iter().all(|b| b.name != "scratch.q8_k"),
            "non-K model must not allocate Q8_K scratch"
        );
    }
    assert!(bytes_attn > 0 && bytes_scratch > 0);
    let backend = Scalar;
    let pool = InlinePool;
    let prompt = [1u32, 5, 3, 9];
    session
        .prefill(&prompt, &backend, &pool, &mut NoHook)
        .unwrap();
    let got = session.logits().to_vec();
    let want = ref_logits(&rm, &prompt);
    let mut max_diff = 0f32;
    for (&a, &b) in got.iter().zip(&want) {
        let d = (f64::from(a) - b).abs();
        max_diff = max_diff.max(d as f32);
        assert!(d < 5e-3, "logit diff {d} got {a} want {b}");
    }
    session.decode(7, &backend, &pool, &mut NoHook).unwrap();
    let mut seq = prompt.to_vec();
    seq.push(7);
    let want = ref_logits(&rm, &seq);
    let mut max_dec = 0f32;
    for (&a, &b) in session.logits().iter().zip(&want) {
        let d = (f64::from(a) - b).abs();
        max_dec = max_dec.max(d as f32);
        assert!(d < 5e-3, "decode logit diff {d} got {a} want {b}");
    }
    eprintln!("synthetic K-quant max_abs_logit_diff prefill={max_diff} decode={max_dec}");
}

#[test]
fn synthetic_kquant_llama_matches_naive_f64_reference() {
    check_forward(None);
}

#[test]
fn q8_k_scratch_is_conditional_on_k_weights() {
    // Non-K F32 model must have no scratch.q8_k buffer.
    check_forward(Some(GgmlType::F32));
}
