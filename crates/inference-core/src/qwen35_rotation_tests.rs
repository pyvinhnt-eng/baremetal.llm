//! End-to-end proof of the `prism.hadamard.*` wiring on synthetic models.
//!
//! One set of f32 weights is written three ways: F32, quantized, and quantized
//! with every listed weight folded (`W_f = R W`, row by row) so that
//! `W_f · R x = W x` for the orthogonal rotation `R` the file declares. `R` is
//! computed here from a dense Hadamard matrix, independently of
//! `compute::hadamard`.
//!
//! All weights are even multiples of `2^-7` with magnitude at most `14·2^-7`,
//! and `block_size` is 4 (so `H` has entries `±1/2`): both `W` and `R W` are
//! exact in `Q8_0` and `Q6_K`. The only difference between the rotated and the
//! unrotated quantized model is therefore activation quantization, `Q(R x)`
//! against `Q(x)`.

extern crate std;

use crate::{InferenceError, KvType, Model, NoHook, Session, SessionOptions};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use backend_scalar::Scalar;
use compute::{GgmlType, WeightMatrix};
use model_format::{Gguf, GgufError, Limits};
use platform_api::InlinePool;

const BLOCK: usize = 4;
const UNIT: f32 = 1.0 / 128.0;
const MAX_SEQ: usize = 32;
const VOCAB: usize = 32;
const F16_UNIT: u16 = 0x2000; // 2^-7

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Identity,
    Explicit,
    Post,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Quant {
    F32,
    Q8,
    Q6K,
    /// Weights are `R⁻¹ T` for a ternary `T`, so the rotated file stores `T`
    /// exactly as `TQ1_0`. There is no unrotated `TQ1_0` form of these
    /// weights; the F32 writing is the reference.
    Tq1,
}

#[derive(Clone, Copy, Debug)]
struct Geom {
    dim: usize,
    hidden: usize,
    head_dim: usize,
    state: usize,
    groups: usize,
    v_heads: usize,
}

impl Geom {
    fn inner(&self) -> usize {
        self.v_heads * self.state
    }
}

/// Widths that are multiples of 32 (`Q8_0`).
const SMALL: Geom = Geom {
    dim: 32,
    hidden: 64,
    head_dim: 16,
    state: 16,
    groups: 2,
    v_heads: 6,
};
/// Widths that are multiples of 256 (`Q8_K` activations).
const WIDE: Geom = Geom {
    dim: 256,
    hidden: 256,
    head_dim: 128,
    state: 128,
    groups: 2,
    v_heads: 6,
};

/// The rotation used to fold the weights, or declared by the file.
#[derive(Clone, Debug)]
struct Rot {
    mode: Mode,
    /// `gdn_v_grouped`: `ssm_out` also permutes heads.
    grouped: bool,
    names: Vec<String>,
}

#[derive(Clone, Debug)]
struct Spec {
    geom: Geom,
    quant: Quant,
    split: bool,
    /// Adds a complete nextn block (layer 2) with quantized matrices.
    mtp: bool,
    /// Stores these tensors as F32/F16 instead of `quant`.
    keep_float: Vec<(&'static str, bool)>,
    /// An extra tensor the engine never reads.
    extra: Option<(&'static str, usize, usize)>,
    fold: Option<Rot>,
    /// Basis of the `Quant::Tq1` weights.
    ternary: Option<Rot>,
    declare: Option<Rot>,
}

impl Spec {
    fn new(geom: Geom, quant: Quant, split: bool) -> Self {
        Self {
            geom,
            quant,
            split,
            mtp: false,
            keep_float: Vec::new(),
            extra: None,
            fold: None,
            ternary: None,
            declare: None,
        }
    }

    /// Every rotatable weight of the two trunk layers (recurrent, attention)
    /// and the output head.
    fn names(&self) -> Vec<String> {
        let mixer0: &[&str] = if self.split {
            &["attn_qkv", "attn_gate"]
        } else {
            &["attn_qkv_gate"]
        };
        let mut out: Vec<String> = mixer0
            .iter()
            .chain(&["ssm_out", "ffn_gate", "ffn_up", "ffn_down"])
            .map(|k| format!("blk.0.{k}.weight"))
            .collect();
        for k in [
            "attn_q",
            "attn_k",
            "attn_v",
            "attn_output",
            "ffn_gate",
            "ffn_up",
            "ffn_down",
        ] {
            out.push(format!("blk.1.{k}.weight"));
        }
        out.push("output.weight".into());
        out
    }

    /// Folded with and declaring the same rotation.
    fn rotated(mut self, mode: Mode, grouped: bool) -> Self {
        let rot = Rot {
            mode,
            grouped,
            names: self.names(),
        };
        self.fold = Some(rot.clone());
        self.declare = Some(rot);
        self
    }
}

fn sign(width: usize, i: usize) -> i8 {
    let h = (i as u64 + 1)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(width as u64)
        .wrapping_mul(0xbf58_476d_1ce4_e5b9);
    if h >> 63 == 0 {
        1
    } else {
        -1
    }
}

/// `R x`: the head permutation, then `D`, then dense `H`, then `D`.
fn rotate(x: &[f32], mode: Mode, perm: Option<Geom>) -> Vec<f32> {
    let n = x.len();
    let mut v = x.to_vec();
    if let Some(g) = perm {
        let (hd, nk, rep) = (g.inner() / g.v_heads, g.groups, g.v_heads / g.groups);
        for r in 0..rep {
            for k in 0..nk {
                for i in 0..hd {
                    v[(k * rep + r) * hd + i] = x[(r * nk + k) * hd + i];
                }
            }
        }
    }
    let d = |v: &mut [f32]| {
        for (i, x) in v.iter_mut().enumerate() {
            *x *= f32::from(sign(n, i));
        }
    };
    if mode == Mode::Explicit {
        d(&mut v);
    }
    let mut out = vec![0.0f32; n];
    for (vb, ob) in v.chunks(BLOCK).zip(out.chunks_mut(BLOCK)) {
        for (i, o) in ob.iter_mut().enumerate() {
            for (j, &x) in vb.iter().enumerate() {
                let s = if (i & j).count_ones() % 2 == 0 {
                    0.5
                } else {
                    -0.5
                };
                *o += s * x;
            }
        }
    }
    if mode == Mode::Post {
        d(&mut out);
    }
    out
}

/// `R⁻¹ x`: `rotate`'s steps undone in reverse order.
fn unrotate(x: &[f32], mode: Mode, perm: Option<Geom>) -> Vec<f32> {
    // `H` and `D` are their own inverses, so only their order flips.
    let inverse = match mode {
        Mode::Identity => Mode::Identity,
        Mode::Explicit => Mode::Post,
        Mode::Post => Mode::Explicit,
    };
    let v = rotate(x, inverse, None);
    let Some(g) = perm else {
        return v;
    };
    let (hd, nk, rep) = (g.inner() / g.v_heads, g.groups, g.v_heads / g.groups);
    let mut out = v.clone();
    for r in 0..rep {
        for k in 0..nk {
            for i in 0..hd {
                out[(r * nk + k) * hd + i] = v[(k * rep + r) * hd + i];
            }
        }
    }
    out
}

/// Step of the ternary weights: `2^-4`, binary16 `0x2c00`.
const TQ1_STEP: f32 = 1.0 / 16.0;

/// Packs values in `{-TQ1_STEP, 0, TQ1_STEP}` into `TQ1_0` blocks.
fn encode_tq1(values: &[f32]) -> Vec<u8> {
    // Byte `b` yields trit `n` as `((b * 3^n mod 256) * 3 >> 8) - 1`: the
    // base-3 digits `d`, rounded up to the smallest byte with those digits.
    let pack = |trits: &[u32]| {
        let code = trits.iter().fold(0u32, |c, &d| c * 3 + d);
        let span = 3u32.pow(trits.len() as u32);
        u8::try_from((code * 256).div_ceil(span)).unwrap()
    };
    let mut out = Vec::new();
    for block in values.chunks_exact(256) {
        let d: Vec<u32> = block
            .iter()
            .map(|&v| {
                let t = v / TQ1_STEP;
                assert!(t == -1.0 || t == 0.0 || t == 1.0, "not ternary: {v}");
                (t as i32 + 1) as u32
            })
            .collect();
        for r in 0..32 {
            out.push(pack(&[d[r], d[32 + r], d[64 + r], d[96 + r], d[128 + r]]));
        }
        for r in 0..16 {
            let at = |n: usize| d[160 + 16 * n + r];
            out.push(pack(&[at(0), at(1), at(2), at(3), at(4)]));
        }
        for r in 0..4 {
            let at = |n: usize| d[240 + 4 * n + r];
            out.push(pack(&[at(0), at(1), at(2), at(3)]));
        }
        out.extend_from_slice(&0x2c00u16.to_le_bytes());
    }
    out
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
    /// Uniform in `bias ± scale`.
    fn float(&mut self, n: usize, scale: f32, bias: f32) -> Vec<f32> {
        (0..n)
            .map(|_| bias + scale * ((self.next() % 20001) as f32 / 10000.0 - 1.0))
            .collect()
    }
    /// Even multiples of [`UNIT`] up to `±14`.
    fn exact(&mut self, n: usize) -> Vec<f32> {
        (0..n)
            .map(|_| (2 * ((self.next() % 15) as i32 - 7)) as f32 * UNIT)
            .collect()
    }
}

fn steps(value: f32) -> i32 {
    let q = value / UNIT;
    assert_eq!(q, (q as i32) as f32, "weight is not exact: {value}");
    q as i32
}

fn encode(ty: GgmlType, values: &[f32]) -> Vec<u8> {
    let mut out = Vec::new();
    match ty {
        GgmlType::F32 => out.extend(values.iter().flat_map(|v| v.to_le_bytes())),
        GgmlType::F16 => out.extend(
            values
                .iter()
                .flat_map(|&v| compute::f16::f32_to_f16(v).to_le_bytes()),
        ),
        GgmlType::Q8_0 => {
            for block in values.chunks_exact(32) {
                out.extend_from_slice(&F16_UNIT.to_le_bytes());
                out.extend(block.iter().map(|&v| i8::try_from(steps(v)).unwrap() as u8));
            }
        }
        GgmlType::Q6_K => {
            for block in values.chunks_exact(256) {
                let (mut ql, mut qh) = ([0u8; 128], [0u8; 64]);
                for (n, &v) in block.iter().enumerate() {
                    let raw = u8::try_from(steps(v) + 32).unwrap();
                    assert!(raw < 64, "outside Q6_K: {v}");
                    let (half, rest) = (n / 128, n % 128);
                    let (j, l) = (rest / 32, rest % 32);
                    ql[half * 64 + l + 32 * (j % 2)] |= (raw & 15) << (4 * (j / 2));
                    qh[half * 32 + l] |= (raw >> 4) << (2 * j);
                }
                out.extend_from_slice(&ql);
                out.extend_from_slice(&qh);
                out.extend_from_slice(&[1u8; 16]);
                out.extend_from_slice(&F16_UNIT.to_le_bytes());
            }
        }
        other => panic!("no encoder for {other:?}"),
    }
    out
}

struct Tensor {
    name: String,
    dims: Vec<u64>,
    ty: GgmlType,
    data: Vec<u8>,
}

struct Writer<'s> {
    spec: &'s Spec,
    rng: Rng,
    tensors: Vec<Tensor>,
}

impl Writer<'_> {
    fn vector(&mut self, name: &str, n: usize, scale: f32, bias: f32) {
        let data = self.rng.float(n, scale, bias);
        self.tensors.push(Tensor {
            name: name.into(),
            dims: vec![n as u64],
            ty: GgmlType::F32,
            data: encode(GgmlType::F32, &data),
        });
    }

    /// A projection: exact values, folded if listed, stored as `quant`.
    fn matrix(&mut self, name: &str, rows: usize, cols: usize) {
        let mut data = self.rng.exact(rows * cols);
        self.ternary_basis(name, cols, &mut data);
        self.push_matrix(name, rows, cols, &mut data);
    }

    /// For `Quant::Tq1` weights, replaces `data` by `R⁻¹ T` with ternary `T`.
    fn ternary_basis(&mut self, name: &str, cols: usize, data: &mut [f32]) {
        let spec = self.spec;
        let Some(basis) = &spec.ternary else {
            return;
        };
        let listed = basis.names.iter().any(|n| n == name);
        let perm = (basis.grouped && name.contains("ssm_out")).then_some(spec.geom);
        for row in data.chunks_mut(cols) {
            let ternary: Vec<f32> = (0..cols)
                .map(|_| TQ1_STEP * ((self.rng.next() % 3) as i32 - 1) as f32)
                .collect();
            if listed {
                row.copy_from_slice(&unrotate(&ternary, basis.mode, perm));
            } else {
                row.copy_from_slice(&ternary);
            }
        }
    }

    fn push_matrix(&mut self, name: &str, rows: usize, cols: usize, data: &mut [f32]) {
        let spec = self.spec;
        if let Some(fold) = &spec.fold {
            if fold.names.iter().any(|n| n == name) {
                let perm = (fold.grouped && name.contains("ssm_out")).then_some(spec.geom);
                for row in data.chunks_mut(cols) {
                    let folded = rotate(row, fold.mode, perm);
                    row.copy_from_slice(&folded);
                }
            }
        }
        let float = spec.keep_float.iter().find(|(n, _)| *n == name);
        let ty = match (float, spec.quant) {
            (Some(&(_, true)), _) => GgmlType::F16,
            (Some(_), _) | (None, Quant::F32) => GgmlType::F32,
            (None, Quant::Q8) => GgmlType::Q8_0,
            (None, Quant::Q6K) => GgmlType::Q6_K,
            (None, Quant::Tq1) => GgmlType::TQ1_0,
        };
        let data = if ty == GgmlType::TQ1_0 {
            encode_tq1(data)
        } else {
            encode(ty, data)
        };
        // The encoder is checked against the engine's own decoder.
        if ty == GgmlType::TQ1_0 {
            let m = WeightMatrix::new(ty, rows, cols, &data).unwrap();
            let mut row = vec![0.0f32; cols];
            m.dequantize_row(0, &mut row);
            assert!(row.iter().all(|&v| v.abs() == 0.0 || v.abs() == TQ1_STEP));
        }
        if ty == GgmlType::Q6_K {
            let m = WeightMatrix::new(ty, rows, cols, &data).unwrap();
            let mut row = vec![0.0f32; cols];
            m.dequantize_row(0, &mut row);
            assert!(row.iter().all(|&v| steps(v).abs() <= 31));
        }
        self.tensors.push(Tensor {
            name: name.into(),
            dims: vec![cols as u64, rows as u64],
            ty,
            data,
        });
    }

    /// Merged `[head | tail]` rows, or the split pair, from the same numbers.
    fn pair(
        &mut self,
        merged: &str,
        first: &str,
        second: &str,
        head_rows: usize,
        tail_rows: usize,
        float: bool,
    ) {
        let cols = self.spec.geom.dim;
        let mut data = if float {
            self.rng.float((head_rows + tail_rows) * cols, 0.1, 0.0)
        } else {
            self.rng.exact((head_rows + tail_rows) * cols)
        };
        if !float {
            // Both halves are listed or neither is.
            self.ternary_basis(
                if self.spec.split { first } else { merged },
                cols,
                &mut data,
            );
        }
        let parts = if self.spec.split {
            let (head, tail) = data.split_at_mut(head_rows * cols);
            vec![(first, head_rows, head), (second, tail_rows, tail)]
        } else {
            vec![(merged, head_rows + tail_rows, &mut data[..])]
        };
        for (name, rows, part) in parts {
            if float {
                // Folding the merged F32 pair never happens: not listable.
                self.tensors.push(Tensor {
                    name: name.into(),
                    dims: vec![cols as u64, rows as u64],
                    ty: GgmlType::F32,
                    data: encode(GgmlType::F32, part),
                });
            } else {
                self.push_matrix(name, rows, cols, part);
            }
        }
    }
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

struct Meta {
    bytes: Vec<u8>,
    count: u64,
}

impl Meta {
    fn key(&mut self, key: &str, ty: u32) {
        put_str(&mut self.bytes, key);
        self.bytes.extend_from_slice(&ty.to_le_bytes());
        self.count += 1;
    }
    fn u32(&mut self, key: &str, v: u32) {
        self.key(key, 4);
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, key: &str, v: f32) {
        self.key(key, 6);
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }
    fn bool(&mut self, key: &str, v: bool) {
        self.key(key, 7);
        self.bytes.push(u8::from(v));
    }
    fn string(&mut self, key: &str, v: &str) {
        self.key(key, 8);
        put_str(&mut self.bytes, v);
    }
    fn array(&mut self, key: &str, elem: u32, len: usize) {
        self.key(key, 9);
        self.bytes.extend_from_slice(&elem.to_le_bytes());
        self.bytes.extend_from_slice(&(len as u64).to_le_bytes());
    }
    fn i32s(&mut self, key: &str, v: &[i32]) {
        self.array(key, 5, v.len());
        for x in v {
            self.bytes.extend_from_slice(&x.to_le_bytes());
        }
    }
    fn strings(&mut self, key: &str, v: &[String]) {
        self.array(key, 8, v.len());
        for s in v {
            put_str(&mut self.bytes, s);
        }
    }
}

fn build(spec: &Spec) -> Vec<u8> {
    let g = spec.geom;
    let (d, h, inner) = (g.dim, g.hidden, g.inner());
    let heads_dim = 2 * g.head_dim;
    let kv_dim = g.head_dim;
    let channels = 2 * g.groups * g.state + inner;
    let mut w = Writer {
        spec,
        rng: Rng(7),
        tensors: Vec::new(),
    };
    let token_embd = w.rng.float(VOCAB * d, 0.5, 0.0);
    w.tensors.push(Tensor {
        name: "token_embd.weight".into(),
        dims: vec![d as u64, VOCAB as u64],
        ty: GgmlType::F32,
        data: encode(GgmlType::F32, &token_embd),
    });
    w.matrix("output.weight", VOCAB, d);
    w.vector("output_norm.weight", d, 0.1, 1.0);
    let layers = if spec.mtp { 3 } else { 2 };
    for i in 0..layers {
        let p = format!("blk.{i}.");
        w.vector(&format!("{p}attn_norm.weight"), d, 0.1, 1.0);
        w.vector(&format!("{p}post_attention_norm.weight"), d, 0.1, 1.0);
        w.matrix(&format!("{p}ffn_gate.weight"), h, d);
        w.matrix(&format!("{p}ffn_up.weight"), h, d);
        w.matrix(&format!("{p}ffn_down.weight"), d, h);
        if i == 0 {
            w.pair(
                &format!("{p}attn_qkv_gate.weight"),
                &format!("{p}attn_qkv.weight"),
                &format!("{p}attn_gate.weight"),
                channels,
                inner,
                false,
            );
            w.pair(
                &format!("{p}ssm_beta_alpha.weight"),
                &format!("{p}ssm_beta.weight"),
                &format!("{p}ssm_alpha.weight"),
                g.v_heads,
                g.v_heads,
                true,
            );
            let conv = w.rng.float(4 * channels, 0.1, 0.0);
            w.tensors.push(Tensor {
                name: format!("{p}ssm_conv1d.weight"),
                dims: vec![4, channels as u64],
                ty: GgmlType::F32,
                data: encode(GgmlType::F32, &conv),
            });
            w.vector(&format!("{p}ssm_a"), g.v_heads, 0.05, -0.5);
            w.vector(&format!("{p}ssm_dt.bias"), g.v_heads, 0.1, 0.0);
            w.vector(&format!("{p}ssm_norm.weight"), g.state, 0.1, 1.0);
            w.matrix(&format!("{p}ssm_out.weight"), d, inner);
        } else {
            w.matrix(&format!("{p}attn_q.weight"), 2 * heads_dim, d);
            w.matrix(&format!("{p}attn_k.weight"), kv_dim, d);
            w.matrix(&format!("{p}attn_v.weight"), kv_dim, d);
            w.vector(&format!("{p}attn_q_norm.weight"), g.head_dim, 0.1, 1.0);
            w.vector(&format!("{p}attn_k_norm.weight"), g.head_dim, 0.1, 1.0);
            w.matrix(&format!("{p}attn_output.weight"), d, heads_dim);
        }
    }
    if spec.mtp {
        for name in ["enorm", "hnorm"] {
            w.vector(&format!("blk.2.nextn.{name}.weight"), d, 0.1, 1.0);
        }
        w.matrix("blk.2.nextn.eh_proj.weight", d, 2 * d);
    }
    if let Some((name, rows, cols)) = spec.extra {
        w.matrix(name, rows, cols);
    }

    let mut kv = Meta {
        bytes: Vec::new(),
        count: 0,
    };
    kv.string("general.architecture", "qwen35");
    for (key, v) in [
        ("block_count", layers),
        ("nextn_predict_layers", usize::from(spec.mtp)),
        ("context_length", MAX_SEQ),
        ("embedding_length", d),
        ("feed_forward_length", h),
        ("attention.head_count", 2),
        ("attention.head_count_kv", 1),
        ("attention.key_length", g.head_dim),
        ("attention.value_length", g.head_dim),
        ("rope.dimension_count", 4),
        ("ssm.conv_kernel", 4),
        ("ssm.state_size", g.state),
        ("ssm.group_count", g.groups),
        ("ssm.time_step_rank", g.v_heads),
        ("ssm.inner_size", inner),
    ] {
        kv.u32(&format!("qwen35.{key}"), v as u32);
    }
    kv.f32("qwen35.attention.layer_norm_rms_epsilon", 1e-5);
    kv.f32("qwen35.rope.freq_base", 10_000.0);
    kv.i32s("qwen35.rope.dimension_sections", &[1, 1, 0, 0]);
    kv.array("qwen35.attention.recurrent_layers", 7, layers);
    kv.bytes.extend_from_slice(&[1u8, 0, 0][..layers]);
    let tokens: Vec<String> = (0..VOCAB).map(|i| format!("t{i}")).collect();
    kv.strings("tokenizer.ggml.tokens", &tokens);
    if let Some(rot) = &spec.declare {
        kv.u32("prism.hadamard.version", 1);
        kv.u32("prism.hadamard.block_size", BLOCK as u32);
        kv.string(
            "prism.hadamard.transform",
            "normalized-sylvester-walsh-hadamard",
        );
        kv.string("prism.hadamard.axis", "input-last-dimension");
        kv.bool("prism.hadamard.gdn_v_grouped", rot.grouped);
        let mode = match rot.mode {
            Mode::Identity => "identity",
            Mode::Explicit => "explicit",
            Mode::Post => "explicit-post",
        };
        kv.string("prism.hadamard.sign_mode", mode);
        if rot.mode != Mode::Identity {
            let mut widths = vec![d, inner, h, heads_dim, 2 * d];
            widths.sort_unstable();
            widths.dedup();
            let values: Vec<i32> = widths
                .iter()
                .flat_map(|&n| (0..n).map(move |i| i32::from(sign(n, i))))
                .collect();
            let widths: Vec<i32> = widths.iter().map(|&n| n as i32).collect();
            kv.i32s("prism.hadamard.sign_widths", &widths);
            kv.i32s("prism.hadamard.sign_values", &values);
        }
        kv.strings("prism.hadamard.weight_names", &rot.names);
    }

    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(w.tensors.len() as u64).to_le_bytes());
    out.extend_from_slice(&kv.count.to_le_bytes());
    out.extend_from_slice(&kv.bytes);
    let mut offset = 0u64;
    for t in &w.tensors {
        put_str(&mut out, &t.name);
        out.extend_from_slice(&(t.dims.len() as u32).to_le_bytes());
        for d in &t.dims {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&t.ty.id().to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset = (offset + t.data.len() as u64).next_multiple_of(32);
    }
    out.resize(out.len().next_multiple_of(32), 0);
    for t in &w.tensors {
        out.extend_from_slice(&t.data);
        out.resize(out.len().next_multiple_of(32), 0);
    }
    out
}

struct MemShard(Vec<u8>);

impl paged_weights::ShardStore for MemShard {
    fn shard_count(&self) -> u32 {
        1
    }
    fn size(&mut self, _: u32) -> Result<u64, storage_api::StorageError> {
        Ok(self.0.len() as u64)
    }
    fn read_exact_at(
        &mut self,
        _: u32,
        offset: u64,
        buf: &mut [u8],
    ) -> Result<(), storage_api::StorageError> {
        let start = offset as usize;
        let data =
            self.0
                .get(start..start + buf.len())
                .ok_or(storage_api::StorageError::Corrupt(
                    paged_weights::SHORT_READ,
                ))?;
        buf.copy_from_slice(data);
        Ok(())
    }
}

fn open(bytes: &[u8]) -> Result<paged_weights::PagedWeights<'static>, paged_weights::PagedError> {
    paged_weights::PagedWeights::open(
        alloc::boxed::Box::new(MemShard(bytes.to_vec())),
        paged_weights::CacheConfig {
            budget_bytes: 8 << 20,
            max_frame_bytes: 1 << 20,
        },
        &paged_weights::HeaderLimits::default(),
    )
}

fn options() -> SessionOptions {
    SessionOptions {
        kv_type: KvType::F32,
        context_len: MAX_SEQ,
        max_bytes: u64::MAX,
    }
}

/// Logits after a two-chunk prefill and after each of six decodes; resident
/// runs add a five-token verification batch (hidden rows) and its logits.
fn run(bytes: &[u8], paged: bool) -> Vec<f32> {
    let gguf;
    let mut provider = None;
    let model = if paged {
        let p = provider.insert(open(bytes).unwrap());
        Model::load_paged(p).unwrap()
    } else {
        gguf = Gguf::parse(bytes, &Limits::default()).unwrap();
        Model::load(&gguf).unwrap()
    };
    let mut s = Session::new(&model, options()).unwrap();
    let prompt: Vec<u32> = (0..19).map(|i| (i * 7 + 3) % VOCAB as u32).collect();
    match provider.as_mut() {
        Some(p) => s.prefill_paged(&prompt, &Scalar, &InlinePool, &mut NoHook, p),
        None => s.prefill(&prompt, &Scalar, &InlinePool, &mut NoHook),
    }
    .unwrap();
    let mut out = s.logits().to_vec();
    for t in [5u32, 11, 2, 30, 17, 9] {
        match provider.as_mut() {
            Some(p) => s.decode_paged(t, &Scalar, &InlinePool, &mut NoHook, p),
            None => s.decode(t, &Scalar, &InlinePool, &mut NoHook),
        }
        .unwrap();
        out.extend_from_slice(s.logits());
    }
    if provider.is_none() {
        let tokens = [1u32, 8, 21, 4, 13];
        let mut hidden = vec![0.0f32; tokens.len() * model.config.dim];
        let mut argmax = vec![0u32; tokens.len()];
        s.verify_batch(
            &tokens,
            &Scalar,
            &InlinePool,
            &mut NoHook,
            &mut hidden,
            &mut argmax,
        )
        .unwrap();
        out.extend_from_slice(&hidden);
        out.extend_from_slice(s.logits());
    }
    out
}

/// `‖a − b‖ / ‖b‖`.
fn relative(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    let diff: f32 = a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum();
    let norm: f32 = b.iter().map(|b| b * b).sum();
    (diff / norm).sqrt()
}

/// `(bound, wrong)` in relative RMS. A correctly folded rotated model and the
/// unrotated one are the same network up to activation rounding, so `bound`
/// is a few times the unrotated model's own distance to F32 (measured and
/// printed: 0.0031 for `Q8_0`, 0.029 for `Q6_K`, whose `Q8_K` activations
/// round with one step per 256 values instead of per 32). Largest correct
/// distances measured: 0.0049 and 0.039. A deliberately wrong variant must be
/// at least `wrong` away; smallest measured: 0.12 and 0.40.
fn limits(quant: Quant) -> (f32, f32) {
    match quant {
        Quant::Q6K => (0.06, 0.3),
        _ => (0.015, 0.08),
    }
}

fn check_rotations(geom: Geom, quant: Quant) {
    let (bound, _) = limits(quant);
    for split in [false, true] {
        let exact = run(&build(&Spec::new(geom, Quant::F32, split)), false);
        let plain_bytes = build(&Spec::new(geom, quant, split));
        let plain = run(&plain_bytes, false);
        let paged_plain = run(&plain_bytes, true);
        let noise = relative(&plain, &exact);
        std::println!("{quant:?} split={split}: unrotated vs F32 {noise:.5}");
        assert!(noise <= bound);
        for mode in [Mode::Identity, Mode::Explicit, Mode::Post] {
            for grouped in [false, true] {
                let bytes = build(&Spec::new(geom, quant, split).rotated(mode, grouped));
                let got = run(&bytes, false);
                let (to_plain, to_exact) = (relative(&got, &plain), relative(&got, &exact));
                std::println!(
                    "  {mode:?} grouped={grouped}: vs unrotated {to_plain:.5}, vs F32 {to_exact:.5}"
                );
                assert!(to_plain <= bound && to_exact <= bound);
                assert_ne!(got, plain, "activations were not rotated");
                // Paged is the same arithmetic.
                let paged = run(&bytes, true);
                assert_eq!(paged[..], got[..paged.len()]);
                assert!(relative(&paged, &paged_plain) <= bound);
            }
        }
    }
}

#[test]
fn rotated_q8_0_models_match_unrotated() {
    check_rotations(SMALL, Quant::Q8);
}

#[test]
fn rotated_q8_k_models_match_unrotated() {
    check_rotations(WIDE, Quant::Q6K);
}

/// The F32 writing of the ternary weights is the reference for the rotated
/// `TQ1_0` file, resident and paged. Skipping the rotation, or folding it in
/// twice, must land far outside the bound.
#[test]
fn rotated_tq1_0_models_match_f32() {
    for split in [false, true] {
        for mode in [Mode::Identity, Mode::Explicit, Mode::Post] {
            for grouped in [false, true] {
                let spec = |quant| {
                    let mut s = Spec::new(WIDE, quant, split).rotated(mode, grouped);
                    s.ternary = s.fold.clone();
                    s
                };
                let mut float = spec(Quant::F32);
                float.fold = None;
                float.declare = None;
                let exact = run(&build(&float), false);
                let bytes = build(&spec(Quant::Tq1));
                let got = run(&bytes, false);
                let distance = relative(&got, &exact);
                let paged = run(&bytes, true);
                assert_eq!(paged[..], got[..paged.len()], "paged differs");

                // Undeclared: the folded weights read unrotated activations.
                let mut undeclared = spec(Quant::Tq1);
                undeclared.declare = None;
                let skipped = relative(&run(&build(&undeclared), false), &exact);
                std::println!(
                    "split={split} {mode:?} grouped={grouped}: {distance:.5}, skipped {skipped:.4}"
                );
                assert!(distance <= TQ1_BOUND, "{distance}");
                assert!(skipped >= TQ1_WRONG, "{skipped}");
            }
        }
    }
}

const TQ1_BOUND: f32 = 0.06;
const TQ1_WRONG: f32 = 0.3;

/// `name`, then the distance of the wrong file from the unrotated model.
fn wrong_variants(geom: Geom, quant: Quant, split: bool) -> Vec<(String, f32)> {
    let base = || Spec::new(geom, quant, split);
    let plain = run(&build(&base()), false);
    let mut cases: Vec<(String, Spec)> = Vec::new();
    for (label, folded, declared) in [
        ("signs post, folded pre", Mode::Explicit, Mode::Post),
        ("signs pre, folded post", Mode::Post, Mode::Explicit),
        ("signs dropped", Mode::Explicit, Mode::Identity),
    ] {
        let mut s = base().rotated(folded, true);
        s.declare.as_mut().unwrap().mode = declared;
        cases.push((label.into(), s));
    }
    for folded in [true, false] {
        let mut s = base().rotated(Mode::Explicit, folded);
        s.declare.as_mut().unwrap().grouped = !folded;
        let label = if folded {
            "permutation not applied"
        } else {
            "permutation applied to tiled weights"
        };
        cases.push((label.into(), s));
    }
    // One quantize site at a time is folded but not listed. Consumers of one
    // input leave together: a partial list is refused instead.
    let input0: &[&str] = if split {
        &["0.attn_qkv", "0.attn_gate"]
    } else {
        &["0.attn_qkv_gate"]
    };
    let sites: [&[&str]; 9] = [
        input0,
        &["0.ssm_out"],
        &["0.ffn_gate", "0.ffn_up"],
        &["0.ffn_down"],
        &["1.attn_q", "1.attn_k", "1.attn_v"],
        &["1.attn_output"],
        &["1.ffn_gate", "1.ffn_up"],
        &["1.ffn_down"],
        &["output"],
    ];
    for site in sites {
        let mut s = base().rotated(Mode::Explicit, true);
        let names = &mut s.declare.as_mut().unwrap().names;
        let before = names.len();
        names.retain(|n| {
            !site.iter().any(|k| {
                *n == format!("blk.{k}.weight") || (*k == "output" && n == "output.weight")
            })
        });
        assert_eq!(before - names.len(), site.len());
        cases.push((format!("not listed: {}", site.join("+")), s));
    }
    cases
        .into_iter()
        .map(|(label, spec)| (label, relative(&run(&build(&spec), false), &plain)))
        .collect()
}

#[test]
fn wrong_rotations_are_far_outside_the_bound() {
    let mut failed = Vec::new();
    for (geom, quant) in [(SMALL, Quant::Q8), (WIDE, Quant::Q6K)] {
        for split in [false, true] {
            for (label, distance) in wrong_variants(geom, quant, split) {
                std::println!("{quant:?} split={split} {label}: {distance:.4}");
                if distance < limits(quant).1 {
                    failed.push(format!("{quant:?} split={split} {label}: {distance}"));
                }
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// Loads resident and paged and returns both refusals as text.
fn refusals(bytes: &[u8]) -> [String; 2] {
    let text = |e: InferenceError| format!("{e:?}");
    let gguf = Gguf::parse(bytes, &Limits::default()).unwrap();
    let resident = text(Model::load(&gguf).map(|_| ()).unwrap_err());
    let paged = match open(bytes) {
        Ok(mut p) => text(Model::load_paged(&mut p).map(|_| ()).unwrap_err()),
        Err(e) => text(crate::weights::map_paged_error(e)),
    };
    [resident, paged]
}

fn assert_refused(spec: &Spec, what: &str) {
    for got in refusals(&build(spec)) {
        assert!(got.contains(what), "expected `{what}`, got {got}");
    }
}

#[test]
fn unsupported_rotations_are_refused() {
    let base = |split| Spec::new(SMALL, Quant::Q8, split).rotated(Mode::Explicit, true);
    let unlist = |spec: &mut Spec, name: &str| {
        let names = &mut spec.declare.as_mut().unwrap().names;
        names.retain(|n| n != name);
    };
    // Two rotations of one input.
    for (split, name) in [
        (true, "blk.0.attn_gate.weight"),
        (true, "blk.0.attn_qkv.weight"),
        (false, "blk.1.attn_k.weight"),
        (false, "blk.0.ffn_up.weight"),
        (false, "blk.1.ffn_gate.weight"),
    ] {
        let mut s = base(split);
        unlist(&mut s, name);
        assert_refused(&s, "differ in rotation");
    }
    // A listed weight stored as F32 or F16.
    for f16 in [false, true] {
        for name in [
            "blk.0.ffn_down.weight",
            "blk.0.ssm_out.weight",
            "blk.1.attn_q.weight",
            "output.weight",
        ] {
            let mut s = base(false);
            s.keep_float.push((name, f16));
            assert_refused(&s, "rotated weight is not quantized");
        }
    }
    // F32 beta/alpha may not be listed at all.
    for (split, name) in [
        (false, "blk.0.ssm_beta_alpha.weight"),
        (true, "blk.0.ssm_alpha.weight"),
    ] {
        let mut s = base(split);
        s.declare.as_mut().unwrap().names.push(name.to_string());
        assert_refused(&s, "kind not allowed");
    }
    // A listed tensor the engine never multiplies by.
    let mut s = base(false);
    s.extra = Some(("blk.0.attn_q.weight", 32, 32));
    s.declare
        .as_mut()
        .unwrap()
        .names
        .push("blk.0.attn_q.weight".into());
    assert_refused(&s, "not supported by the engine");
    // A listed nextn weight, and a rotated head shared with the MTP block.
    let mut s = base(false);
    s.mtp = true;
    unlist(&mut s, "output.weight");
    s.fold
        .as_mut()
        .unwrap()
        .names
        .retain(|n| n != "output.weight");
    Gguf::parse(&build(&s), &Limits::default())
        .map(|g| assert!(Model::load(&g).unwrap().mtp_weights().is_some()))
        .unwrap();
    s.declare
        .as_mut()
        .unwrap()
        .names
        .push("blk.2.attn_q.weight".into());
    // Paged models never materialize MTP, so both paths must still refuse.
    assert_refused(&s, "not supported by the engine");
    let mut s = base(false);
    s.mtp = true;
    let [resident, paged] = {
        let bytes = build(&s);
        let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
        let resident = Model::load(&gguf).map(|_| ());
        let mut p = open(&bytes).unwrap();
        [resident, Model::load_paged(&mut p).map(|_| ())]
    };
    assert_eq!(
        resident,
        Err(InferenceError::Model(GgufError::InvalidConfig(
            "prism.hadamard: a rotated weight is not supported by the engine"
        )))
    );
    // Without MTP weights the paged head is free to be rotated.
    assert_eq!(paged, Ok(()));
}

#[test]
fn rotation_plans_one_scratch_row_and_unrotated_plans_none() {
    for (geom, quant) in [(SMALL, Quant::Q8), (WIDE, Quant::Q6K)] {
        let plain = build(&Spec::new(geom, quant, true));
        let rotated = build(&Spec::new(geom, quant, true).rotated(Mode::Explicit, true));
        let plan = |bytes: &[u8]| {
            let gguf = Gguf::parse(bytes, &Limits::default()).unwrap();
            let model = Model::load(&gguf).unwrap();
            let plan = Session::plan(&model, &options()).unwrap();
            let session = Session::new(&model, options()).unwrap();
            assert_eq!(
                plan.total_bytes(),
                session.memory().kv_cache_bytes + session.memory().scratch_bytes
            );
            let extra: Vec<u64> = plan
                .buffers()
                .iter()
                .filter(|b| b.name == "scratch.rotated")
                .map(|b| b.bytes)
                .collect();
            (plan.total_bytes(), extra)
        };
        let (plain_total, none) = plan(&plain);
        let (rotated_total, extra) = plan(&rotated);
        let widest = geom.inner().max(geom.hidden).max(2 * geom.head_dim) as u64;
        assert!(none.is_empty());
        assert_eq!(extra, [widest * 4]);
        assert_eq!(rotated_total, plain_total + widest * 4);
    }
}
