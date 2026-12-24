//! The LFM3 image encoder: a picture in, one embedding of the text model per
//! 32x32 pixels out.
//!
//! The picture is raw RGB. Its size is chosen and it is resampled as the
//! reference does (`smart_resize`, then torchvision's antialiased bicubic).
//! 16x16 patches then go through convolution and attention layers, and a
//! projector joins each 2x2 of them.

use alloc::vec::Vec;
use core::sync::atomic::AtomicU32;

use backend_api::CpuExecutor;
use compute::f16::{f16_to_f32, f32_to_f16};
use compute::math::expf;
use compute::{Backend, GgmlType, WeightMatrix, Q8_0_BLOCK_BYTES, Q8_K_BLOCK_BYTES, QK, QK_K};
use model_format::{Gguf, GgufError, MetaValue};
use platform_api::WorkerPool;

use crate::repack::{adopt, Q4x4Repacked};
use crate::{
    alloc_atomics, alloc_f32, alloc_u8, load_matrix, load_norm, math, matmul_pooled, needs_q8,
    needs_q8_k, quantize_activation_rows, InferenceError,
};

const PATCH: usize = 16;
/// Pixels along the side of what becomes one embedding.
pub const CELL: usize = 2 * PATCH;
const RGB: usize = 3;
/// Pixels of the largest picture taken.
pub const MAX_PIXELS: usize = 16 * 1024 * 1024;
/// Rows computed at once; all of them are independent.
pub(crate) const ROWS: usize = 64;
/// Rows of one attention head computed as one task.
const ATTENTION_ROWS: usize = 16;
const ROPE_BASE: f64 = 1_000_000.0;
const PROJECTOR_EPS: f32 = 1e-6;

/// `(width, height)`.
pub type Size = (usize, usize);

pub(crate) fn bad(what: &'static str) -> InferenceError {
    InferenceError::Model(GgufError::InvalidConfig(what))
}

pub(crate) struct Conv<'a> {
    in_proj: WeightMatrix<'a>,
    out_proj: WeightMatrix<'a>,
    /// `[neighbour][dim]`; for a picture the 3x3 in raster order.
    kernel: Vec<f32>,
}

pub(crate) struct Attention<'a> {
    q: WeightMatrix<'a>,
    k: WeightMatrix<'a>,
    v: WeightMatrix<'a>,
    out: WeightMatrix<'a>,
    q_norm: Vec<f32>,
    k_norm: Vec<f32>,
    /// How much of each head is let through.
    gate: Option<WeightMatrix<'a>>,
}

pub(crate) enum Op<'a> {
    Conv(Conv<'a>),
    Attention(Attention<'a>),
}

pub(crate) struct Layer<'a> {
    norm: Vec<f32>,
    ffn_norm: Vec<f32>,
    /// Of what the operator and the feed-forward part give.
    after: Option<[Vec<f32>; 2]>,
    gate: WeightMatrix<'a>,
    up: WeightMatrix<'a>,
    down: WeightMatrix<'a>,
    pub(crate) op: Op<'a>,
}

pub(crate) type Norms<'n> = (&'n [f32], Option<&'n [f32]>);

/// The sizes the layers of an encoder have in common.
#[derive(Clone, Copy)]
pub(crate) struct Shape {
    pub(crate) dim: usize,
    pub(crate) hidden: usize,
    pub(crate) heads: usize,
    pub(crate) kv_heads: usize,
    pub(crate) eps: f32,
}

/// What a file calls the parts of a convolution layer, and the filter's shape.
pub(crate) struct ConvNames<'n> {
    pub(crate) in_proj: &'n str,
    pub(crate) out_proj: &'n str,
    pub(crate) kernel: &'n str,
    pub(crate) dims: &'n [usize],
}

impl<'a> Layer<'a> {
    /// Layer `l` of the encoder whose tensors start with `prefix`.
    pub(crate) fn load(
        g: &Gguf<'a>,
        prefix: &str,
        l: usize,
        shape: Shape,
        conv: &ConvNames<'_>,
    ) -> Result<Self, InferenceError> {
        let Shape {
            dim,
            hidden,
            heads,
            kv_heads,
            ..
        } = shape;
        let head = dim / heads;
        let name = |suffix: &str| alloc::format!("{prefix}.blk.{l}.{suffix}.weight");
        let matrix = |suffix, rows, cols| load_matrix(g, &name(suffix), rows, cols);
        let norm = |suffix, len| load_norm(g, &name(suffix), len);
        let op = if g.tensor(&name(conv.in_proj)).is_some() {
            let mut kernel = alloc_f32(conv.dims.iter().product())?;
            add_filter(g, &name(conv.kernel), conv.dims, &mut kernel)?;
            Op::Conv(Conv {
                in_proj: matrix(conv.in_proj, 3 * dim, dim)?,
                out_proj: matrix(conv.out_proj, dim, dim)?,
                kernel,
            })
        } else {
            Op::Attention(Attention {
                q: matrix("attn_q", dim, dim)?,
                k: matrix("attn_k", kv_heads * head, dim)?,
                v: matrix("attn_v", kv_heads * head, dim)?,
                out: matrix("attn_out", dim, dim)?,
                q_norm: norm("attn_q_norm", head)?,
                k_norm: norm("attn_k_norm", head)?,
                gate: match g.tensor(&name("attn_gate")) {
                    Some(_) => Some(matrix("attn_gate", heads, dim)?),
                    None => None,
                },
            })
        };
        Ok(Layer {
            norm: norm("ln1", dim)?,
            ffn_norm: norm("ln2", dim)?,
            after: match g.tensor(&name("attn_post_norm")) {
                Some(_) => Some([norm("attn_post_norm", dim)?, norm("ffn_post_norm", dim)?]),
                None => None,
            },
            gate: matrix("ffn_gate", hidden, dim)?,
            up: matrix("ffn_up", hidden, dim)?,
            down: matrix("ffn_down", dim, hidden)?,
            op,
        })
    }

    /// Before and after the operator.
    pub(crate) fn norms(&self) -> Norms<'_> {
        (&self.norm, self.after.as_ref().map(|[a, _]| &a[..]))
    }

    pub(crate) fn matrices_mut(&mut self) -> impl Iterator<Item = &mut WeightMatrix<'a>> {
        let op = match &mut self.op {
            Op::Conv(c) => [
                Some(&mut c.in_proj),
                Some(&mut c.out_proj),
                None,
                None,
                None,
            ],
            Op::Attention(a) => [
                Some(&mut a.q),
                Some(&mut a.k),
                Some(&mut a.v),
                Some(&mut a.out),
                a.gate.as_mut(),
            ],
        };
        [&mut self.gate, &mut self.up, &mut self.down]
            .into_iter()
            .chain(op.into_iter().flatten())
    }
}

/// Refuses a matrix whose rows are not whole blocks.
pub(crate) fn check_blocks(m: &WeightMatrix<'_>) -> Result<(), InferenceError> {
    let block = if needs_q8_k(m.ty()) {
        QK_K
    } else if needs_q8(m.ty()) {
        QK
    } else {
        1
    };
    if !m.cols().is_multiple_of(block) {
        return Err(InferenceError::Model(GgufError::BadTensorShape));
    }
    Ok(())
}

/// The image half of an LFM3 `mmproj` file.
pub struct ImageEncoder<'a> {
    shape: Shape,
    out_dim: usize,
    min_pixels: usize,
    max_pixels: usize,
    mean: [f32; RGB],
    std: [f32; RGB],
    /// `[RGB * PATCH * PATCH][dim]`: the sum of the two filters, as a still
    /// picture fills both frames.
    patch: Vec<f32>,
    patch_norm: Vec<f32>,
    layers: Vec<Layer<'a>>,
    input_norm: Vec<f32>,
    input_bias: Vec<f32>,
    linear: [(WeightMatrix<'a>, Vec<f32>); 2],
}

/// Rounds halves to even, as `nearbyint` does.
fn nearest(x: f64) -> f64 {
    let down = x as u64;
    let rest = x - down as f64;
    let up = rest > 0.5 || (rest == 0.5 && down % 2 == 1);
    (down + u64::from(up)) as f64
}

pub(crate) fn sqrt(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + (1023u64 << 51));
    for _ in 0..6 {
        y = 0.5 * (y + x / y);
    }
    y
}

/// The error function, to about 1e-7 (Abramowitz and Stegun 7.1.26).
fn erf(x: f32) -> f32 {
    let z = x.abs();
    if z > 4.0 {
        return 1.0f32.copysign(x);
    }
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let p = [
        1.061_405_4,
        -1.453_152,
        1.421_413_7,
        -0.284_496_74,
        0.254_829_6,
    ];
    let sum = p.iter().fold(0.0, |sum, a| sum * t + a) * t;
    (1.0 - sum * expf(-z * z)).copysign(x)
}

pub(crate) fn string<'g>(g: &Gguf<'g>, key: &str) -> Option<&'g str> {
    match g.get(key) {
        Some(MetaValue::Str(s)) => Some(s),
        _ => None,
    }
}

pub(crate) fn number(g: &Gguf<'_>, key: &'static str) -> Result<usize, InferenceError> {
    match g.get(key) {
        Some(MetaValue::U32(v)) => usize::try_from(v).map_err(|_| bad(key)),
        _ => Err(bad(key)),
    }
}

impl core::fmt::Debug for ImageEncoder<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ImageEncoder")
            .field("dim", &self.shape.dim)
            .field("layers", &self.layers.len())
            .finish_non_exhaustive()
    }
}

impl<'a> ImageEncoder<'a> {
    pub fn load(g: &Gguf<'a>) -> Result<Self, InferenceError> {
        if string(g, "general.architecture") != Some("clip")
            || string(g, "clip.vision.projector_type") != Some("lfm3vl")
        {
            return Err(bad("clip.vision.projector_type"));
        }
        let within = |key: &'static str, max: usize| {
            let v = number(g, key)?;
            if v == 0 || v > max {
                return Err(bad(key));
            }
            Ok(v)
        };
        let dim = within("clip.vision.embedding_length", 4096)?;
        let hidden = within("clip.vision.feed_forward_length", 16384)?;
        let out_dim = within("clip.vision.projection_dim", 16384)?;
        let n_layers = within("clip.vision.block_count", 64)?;
        let heads = within("clip.vision.attention.head_count", 64)?;
        let kv_heads = within("clip.vision.attention.head_count_kv", heads)?;
        let max_pixels = within("clip.vision.image_max_pixels", MAX_PIXELS)?;
        let min_pixels = within("clip.vision.image_min_pixels", max_pixels)?;
        if number(g, "clip.vision.patch_size")? != PATCH
            || number(g, "clip.vision.spatial_merge_size")? != 2
            || string(g, "clip.vision.image_resize_algo") != Some("bicubic")
            || !dim.is_multiple_of(heads)
            || !(dim / heads).is_multiple_of(4)
            || !heads.is_multiple_of(kv_heads)
        {
            return Err(bad("clip.vision"));
        }
        let eps_key = "clip.vision.attention.layer_norm_epsilon";
        let eps = match g.get(eps_key) {
            Some(MetaValue::F32(v)) if v.is_finite() && v > 0.0 => v,
            _ => return Err(bad(eps_key)),
        };
        let rgb = |key: &'static str| -> Result<[f32; RGB], InferenceError> {
            let Some(MetaValue::Array(values)) = g.get(key) else {
                return Err(bad(key));
            };
            let mut out = [0.0; RGB];
            for (i, o) in out.iter_mut().enumerate() {
                *o = values.f32_at(i).ok_or(bad(key))?;
            }
            Ok(out)
        };
        let (mean, std) = (
            rgb("clip.vision.image_mean")?,
            rgb("clip.vision.image_std")?,
        );
        if !(mean.iter().all(|v| v.is_finite()) && std.iter().all(|v| v.is_finite() && *v > 0.0)) {
            return Err(bad("clip.vision.image_std"));
        }

        let mut patch = alloc_f32(RGB * PATCH * PATCH * dim)?;
        for name in ["v.patch_embd.weight", "v.patch_embd.weight.1"] {
            add_filter(g, name, &[PATCH, PATCH, RGB, dim], &mut patch)?;
        }
        let shape = Shape {
            dim,
            hidden,
            heads,
            kv_heads,
            eps,
        };
        let conv = ConvNames {
            in_proj: "conv2d_in_proj",
            out_proj: "conv2d_out_proj",
            kernel: "conv2d_spatial",
            dims: &[3, 3, 1, dim],
        };
        let mut layers = Vec::new();
        layers
            .try_reserve_exact(n_layers)
            .map_err(|_| InferenceError::AllocFailed)?;
        for l in 0..n_layers {
            layers.push(Layer::load(g, "v", l, shape, &conv)?);
        }
        let wide = 4 * dim;
        let mut this = Self {
            shape,
            out_dim,
            min_pixels,
            max_pixels,
            mean,
            std,
            patch,
            patch_norm: load_norm(g, "v.embedding_norm.weight", dim)?,
            layers,
            input_norm: load_norm(g, "mm.input_norm.weight", dim)?,
            input_bias: load_norm(g, "mm.input_norm.bias", dim)?,
            linear: [
                (
                    load_matrix(g, "mm.0.weight", wide, wide)?,
                    load_norm(g, "mm.0.bias", wide)?,
                ),
                (
                    load_matrix(g, "mm.2.weight", out_dim, wide)?,
                    load_norm(g, "mm.2.bias", out_dim)?,
                ),
            ],
        };
        for m in this.matrices_mut() {
            check_blocks(m)?;
        }
        Ok(this)
    }

    /// As [`crate::Model::adopt_q4_0x4`].
    pub fn adopt_q4_0x4(&mut self, proof: &Q4x4Repacked) -> Result<(), InferenceError> {
        self.matrices_mut().try_for_each(|m| adopt(m, proof))
    }

    fn matrices_mut(&mut self) -> impl Iterator<Item = &mut WeightMatrix<'a>> {
        let layers = self.layers.iter_mut().flat_map(Layer::matrices_mut);
        layers.chain(self.linear.iter_mut().map(|(m, _)| m))
    }

    /// Length of one embedding.
    pub fn out_dim(&self) -> usize {
        self.out_dim
    }

    /// The size a picture is resampled to, for at most `max_tokens`
    /// embeddings. `None`: it cannot be taken.
    pub fn target_size(&self, (w, h): Size, max_tokens: usize) -> Option<Size> {
        if w == 0 || h == 0 || w.checked_mul(h)? > MAX_PIXELS {
            return None;
        }
        let cell = CELL as f64;
        let max = self.max_pixels.min(max_tokens.checked_mul(CELL * CELL)?);
        let min = self.min_pixels.min(max);
        let (wf, hf) = (w as f64, h as f64);
        let mut to = [nearest(wf / cell), nearest(hf / cell)];
        let area = to[0] * to[1] * cell * cell;
        if area > max as f64 {
            let beta = sqrt(wf * hf / max as f64);
            to = [wf / beta / cell, hf / beta / cell].map(|v| v as u64 as f64);
        } else if area < min as f64 {
            let beta = sqrt(min as f64 / (wf * hf));
            to = [wf * beta / cell, hf * beta / cell].map(|v| {
                let down = v as u64;
                (down + u64::from(v > down as f64)) as f64
            });
        }
        let [w, h] = to.map(|v| (v as usize).max(1) * CELL);
        // A strip much longer than wide does not fit any size.
        (w * h <= max).then_some((w, h))
    }

    /// Embeddings a picture of [`Self::target_size`] becomes.
    pub fn tokens((w, h): Size) -> usize {
        (w / CELL) * (h / CELL)
    }

    /// Encodes `rgb` of `from` pixels at the size `to`. `go_on` is asked
    /// between steps with how many of how many are done.
    pub fn encode(
        &self,
        exec: &CpuExecutor<'_, dyn Backend + '_>,
        pool: &dyn WorkerPool,
        rgb: &[u8],
        from: Size,
        to: Size,
        go_on: &mut dyn FnMut(usize, usize) -> bool,
    ) -> Result<Vec<f32>, InferenceError> {
        let (w, h) = to;
        if w == 0
            || h == 0
            || !w.is_multiple_of(CELL)
            || !h.is_multiple_of(CELL)
            || w.checked_mul(h).is_none_or(|n| n > self.max_pixels)
            || from
                .0
                .checked_mul(from.1)
                .is_none_or(|n| n == 0 || n > MAX_PIXELS)
            || rgb.len() != from.0 * from.1 * RGB
        {
            return Err(bad("picture size"));
        }
        let pixels = resize(rgb, from, to)?;
        let (gw, gh) = (w / PATCH, h / PATCH);
        let n = gw * gh;
        let dim = self.shape.dim;
        let mut run = Run {
            shape: self.shape,
            exec,
            pool,
            work: Work::new(4 * dim, (4 * dim).max(self.shape.hidden).max(self.out_dim))?,
        };
        let mut x = run.patches(self, &pixels, (gw, gh))?;
        let mut rope = alloc_f32(n * dim / self.shape.heads)?;
        let head = dim / self.shape.heads;
        for (i, row) in rope.chunks_exact_mut(head).enumerate() {
            rope_row(i % gw, i / gw, row);
        }
        for (l, layer) in self.layers.iter().enumerate() {
            if !go_on(l, self.layers.len() + 1) {
                return Err(InferenceError::Cancelled);
            }
            match &layer.op {
                Op::Conv(c) => run.convolve(c, layer.norms(), &mut x, &|i, f| {
                    // One more than the column and row.
                    let (x, y) = (i % gw + f % 3, i / gw + f / 3);
                    let inside = (1..=gw).contains(&x) && (1..=gh).contains(&y);
                    inside.then(|| (y - 1) * gw + x - 1)
                })?,
                Op::Attention(a) => run.attend(a, layer.norms(), &rope, &mut x, &|_| 0..n)?,
            }
            run.feed_forward(layer, &mut x)?;
        }
        if !go_on(self.layers.len(), self.layers.len() + 1) {
            return Err(InferenceError::Cancelled);
        }
        run.project(self, &x, (gw, gh))
    }
}

/// Adds a filter stored `[.., channel]` (fastest first) to `out`, `[..][channel]`.
pub(crate) fn add_filter(
    g: &Gguf<'_>,
    name: &str,
    dims: &[usize],
    out: &mut [f32],
) -> Result<(), InferenceError> {
    let t = g
        .tensor(name)
        .ok_or(InferenceError::Model(GgufError::MissingTensor))?;
    let width = match t.ty {
        GgmlType::F32 => 4,
        GgmlType::F16 => 2,
        ty => {
            return Err(InferenceError::Model(GgufError::UnsupportedTensorType {
                ggml_type: ty.id(),
            }))
        }
    };
    let len: usize = dims.iter().product();
    if t.n_dims as usize != dims.len()
        || t.dims.iter().zip(dims).any(|(a, b)| *a != *b as u64)
        || t.data.len() != len * width
        || out.len() != len
    {
        return Err(InferenceError::Model(GgufError::BadTensorShape));
    }
    let channels = dims.last().copied().unwrap_or(1);
    let inner = len / channels;
    for (i, b) in t.data.chunks_exact(width).enumerate() {
        let v = match *b {
            [a, b, c, d] => f32::from_le_bytes([a, b, c, d]),
            [a, b] => f16_to_f32(u16::from_le_bytes([a, b])),
            _ => 0.0,
        };
        out[(i % inner) * channels + i / inner] += v;
    }
    Ok(())
}

/// Cosines, then sines, of the patch in column `x` of row `y`: the first
/// half of the pairs turns by the row, the second by the column.
fn rope_row(x: usize, y: usize, out: &mut [f32]) {
    let pairs = out.len() / 2;
    let quarter = pairs / 2;
    let (cos, sin) = out.split_at_mut(pairs);
    // base^(-1/quarter)
    let step = expf((-math::ln_f64(ROPE_BASE) / quarter as f64) as f32);
    for (part, at) in [y, x].into_iter().enumerate() {
        let mut theta = at as f32;
        for i in part * quarter..(part + 1) * quarter {
            (sin[i], cos[i]) = math::sin_cos_f32(theta);
            theta *= step;
        }
    }
}

/// Buffers for [`ROWS`] rows.
pub(crate) struct Work {
    pub(crate) norm: Vec<f32>,
    pub(crate) a: Vec<f32>,
    b: Vec<f32>,
    pub(crate) out: Vec<f32>,
    pub(crate) q8: Vec<u8>,
    pub(crate) q8_k: Vec<u8>,
    pub(crate) staging: Vec<AtomicU32>,
}

impl Work {
    /// For inputs of up to `norm` and products of up to `wide` values a row.
    pub(crate) fn new(norm: usize, wide: usize) -> Result<Self, InferenceError> {
        Ok(Self {
            norm: alloc_f32(ROWS * norm)?,
            a: alloc_f32(ROWS * wide)?,
            b: alloc_f32(ROWS * wide)?,
            out: alloc_f32(ROWS * wide)?,
            q8: alloc_u8(ROWS * wide.div_ceil(QK) * Q8_0_BLOCK_BYTES)?,
            q8_k: alloc_u8(ROWS * wide.div_ceil(QK_K) * Q8_K_BLOCK_BYTES)?,
            staging: alloc_atomics(ROWS * wide)?,
        })
    }
}

/// `x` through each of `to`, rows of the same input.
#[allow(clippy::too_many_arguments)]
pub(crate) fn multiply(
    exec: &CpuExecutor<'_, dyn Backend + '_>,
    pool: &dyn WorkerPool,
    x: &[f32],
    rows: usize,
    to: &mut [(&WeightMatrix<'_>, &mut [f32])],
    q8: &mut [u8],
    q8_k: &mut [u8],
    staging: &[AtomicU32],
) -> Result<(), InferenceError> {
    let q = quantize_activation_rows(
        exec,
        x,
        x.len() / rows,
        rows,
        to.iter().any(|(m, _)| needs_q8(m.ty())),
        to.iter().any(|(m, _)| needs_q8_k(m.ty())),
        q8,
        q8_k,
    )?;
    for (m, out) in to {
        let n = m.rows();
        let out = &mut out[..rows * n];
        matmul_pooled(exec, pool, m, x, q.q8, q.q8_k, rows, n, out, staging);
    }
    Ok(())
}

pub(crate) struct Run<'r> {
    pub(crate) shape: Shape,
    pub(crate) exec: &'r CpuExecutor<'r, dyn Backend + 'r>,
    pub(crate) pool: &'r dyn WorkerPool,
    pub(crate) work: Work,
}

impl Run<'_> {
    fn patches(
        &mut self,
        m: &ImageEncoder<'_>,
        pixels: &[u8],
        (gw, gh): Size,
    ) -> Result<Vec<f32>, InferenceError> {
        let Shape { dim, eps, .. } = self.shape;
        let mut x = alloc_f32(gw * gh * dim)?;
        let mut levels = [[0.0f32; 256]; RGB];
        for (c, level) in levels.iter_mut().enumerate() {
            for (v, o) in level.iter_mut().enumerate() {
                // In half precision, as the filter and the reference's input.
                let v = (v as f32 / 255.0 - m.mean[c]) / m.std[c];
                *o = f16_to_f32(f32_to_f16(v));
            }
        }
        let exec = self.exec;
        self.pool.run_chunked(&mut x, dim, &|i, row| {
            let sum = &mut *row;
            let (px, py) = (i % gw * PATCH, i / gw * PATCH);
            for (f, filter) in m.patch.chunks_exact(dim).enumerate() {
                let (c, y, x) = (f / (PATCH * PATCH), f / PATCH % PATCH, f % PATCH);
                let v = pixels[((py + y) * gw * PATCH + px + x) * RGB + c];
                exec.kernel().axpy(levels[c][usize::from(v)], filter, sum);
            }
        });
        for row in x.chunks_exact_mut(dim) {
            let from = &mut self.work.norm[..dim];
            from.copy_from_slice(row);
            exec.rmsnorm(row, from, &m.patch_norm, eps);
        }
        Ok(x)
    }

    pub(crate) fn feed_forward(
        &mut self,
        l: &Layer<'_>,
        x: &mut [f32],
    ) -> Result<(), InferenceError> {
        let (dim, eps, exec, pool) = (self.shape.dim, self.shape.eps, self.exec, self.pool);
        let w = &mut self.work;
        for x in x.chunks_mut(ROWS * dim) {
            let rows = x.len() / dim;
            let norm = &mut w.norm[..x.len()];
            for (o, i) in norm.chunks_exact_mut(dim).zip(x.chunks_exact(dim)) {
                exec.rmsnorm(o, i, &l.ffn_norm, eps);
            }
            let to = &mut [(&l.gate, &mut w.a[..]), (&l.up, &mut w.b[..])];
            multiply(
                exec,
                pool,
                norm,
                rows,
                to,
                &mut w.q8,
                &mut w.q8_k,
                &w.staging,
            )?;
            let len = rows * l.gate.rows();
            exec.silu_mul(&mut w.a[..len], &w.b[..len]);
            let to = &mut [(&l.down, &mut w.out[..])];
            multiply(
                exec,
                pool,
                &w.a[..len],
                rows,
                to,
                &mut w.q8,
                &mut w.q8_k,
                &w.staging,
            )?;
            finish(
                exec,
                x,
                &w.out,
                l.after.as_ref().map(|[_, f]| &f[..]),
                &mut w.norm,
                eps,
            );
        }
        Ok(())
    }

    /// `near(i, f)`: the row that filter tap `f` of row `i` is over, if any.
    pub(crate) fn convolve(
        &mut self,
        c: &Conv<'_>,
        (norm, after): Norms<'_>,
        x: &mut [f32],
        near: &(dyn Fn(usize, usize) -> Option<usize> + Sync),
    ) -> Result<(), InferenceError> {
        let (dim, eps, exec, pool) = (self.shape.dim, self.shape.eps, self.exec, self.pool);
        let w = &mut self.work;
        let mut gated = alloc_f32(x.len())?;
        let mut middle = alloc_f32(x.len())?;
        for (at, x) in x.chunks(ROWS * dim).enumerate() {
            let rows = x.len() / dim;
            let normed = &mut w.norm[..x.len()];
            for (o, i) in normed.chunks_exact_mut(dim).zip(x.chunks_exact(dim)) {
                exec.rmsnorm(o, i, norm, eps);
            }
            // Three times the width: a third of the rows at once.
            for (part, normed) in normed.chunks(ROWS / 4 * dim).enumerate() {
                let n = normed.len() / dim;
                let to = &mut [(&c.in_proj, &mut w.a[..])];
                multiply(
                    exec,
                    pool,
                    normed,
                    n,
                    to,
                    &mut w.q8,
                    &mut w.q8_k,
                    &w.staging,
                )?;
                let first = at * ROWS + part * (ROWS / 4);
                for (r, row) in w.a[..n * 3 * dim].chunks_exact(3 * dim).enumerate() {
                    let span = (first + r) * dim..(first + r + 1) * dim;
                    let (a, rest) = row.split_at(dim);
                    let (b, c) = rest.split_at(dim);
                    middle[span.clone()].copy_from_slice(b);
                    for ((o, a), c) in gated[span].iter_mut().zip(a).zip(c) {
                        *o = a * c;
                    }
                }
            }
            debug_assert!(rows <= ROWS);
        }
        // Each row: the filter over its neighbours, zero outside.
        let mut mixed = alloc_f32(x.len())?;
        pool.run_chunked(&mut mixed, dim, &|i, out| {
            for (f, filter) in c.kernel.chunks_exact(dim).enumerate() {
                if let Some(from) = near(i, f) {
                    let from = &gated[from * dim..][..dim];
                    for ((o, a), b) in out.iter_mut().zip(from).zip(filter) {
                        *o += a * b;
                    }
                }
            }
            for (o, m) in out.iter_mut().zip(&middle[i * dim..]) {
                *o *= m;
            }
        });
        for (x, mixed) in x.chunks_mut(ROWS * dim).zip(mixed.chunks(ROWS * dim)) {
            let to = &mut [(&c.out_proj, &mut w.out[..])];
            let rows = x.len() / dim;
            multiply(
                exec,
                pool,
                mixed,
                rows,
                to,
                &mut w.q8,
                &mut w.q8_k,
                &w.staging,
            )?;
            finish(exec, x, &w.out, after, &mut w.norm, eps);
        }
        Ok(())
    }

    /// `seen(i)`: the rows that row `i` looks at.
    pub(crate) fn attend(
        &mut self,
        a: &Attention<'_>,
        (norm, after): Norms<'_>,
        rope: &[f32],
        x: &mut [f32],
        seen: &(dyn Fn(usize) -> core::ops::Range<usize> + Sync),
    ) -> Result<(), InferenceError> {
        let m = self.shape;
        let (dim, eps, exec, pool) = (m.dim, m.eps, self.exec, self.pool);
        let head = dim / m.heads;
        let n = x.len() / dim;
        let w = &mut self.work;
        // By head, then by patch.
        let mut q = alloc_f32(n * dim)?;
        let mut k = alloc_f32(n * m.kv_heads * head)?;
        let mut v = alloc_f32(n * m.kv_heads * head)?;
        let mut gates = alloc_f32(if a.gate.is_some() { n * m.heads } else { 0 })?;
        let mut normed = [0.0f32; 1024];
        let normed = normed.get_mut(..head).ok_or(bad("clip.vision"))?;
        for (at, x) in x.chunks(ROWS * dim).enumerate() {
            let rows = x.len() / dim;
            let input = &mut w.norm[..x.len()];
            for (o, i) in input.chunks_exact_mut(dim).zip(x.chunks_exact(dim)) {
                exec.rmsnorm(o, i, norm, eps);
            }
            let gated = match a.gate {
                Some(_) => &mut gates[at * ROWS * m.heads..][..rows * m.heads],
                None => &mut [],
            };
            let mut to = [
                (&a.q, &mut w.a[..]),
                (&a.k, &mut w.b[..]),
                (&a.v, &mut w.out[..]),
                (a.gate.as_ref().unwrap_or(&a.q), &mut *gated),
            ];
            let to = &mut to[..3 + usize::from(a.gate.is_some())];
            multiply(
                exec,
                pool,
                input,
                rows,
                to,
                &mut w.q8,
                &mut w.q8_k,
                &w.staging,
            )?;
            gated.iter_mut().for_each(|g| *g = 1.0 / (1.0 + expf(-*g)));
            for r in 0..rows {
                let i = at * ROWS + r;
                let rope = &rope[i * head..(i + 1) * head];
                let mut put = |to: &mut [f32], from: &[f32], heads: usize, norm: Option<&[f32]>| {
                    let row = &from[r * heads * head..(r + 1) * heads * head];
                    for (h, from) in row.chunks_exact(head).enumerate() {
                        let to = &mut to[(h * n + i) * head..][..head];
                        match norm {
                            Some(norm) => {
                                exec.rmsnorm(normed, from, norm, eps);
                                to.copy_from_slice(normed);
                                rotate(to, rope);
                            }
                            None => to.copy_from_slice(from),
                        }
                    }
                };
                put(&mut q, &w.a, m.heads, Some(&a.q_norm));
                put(&mut k, &w.b, m.kv_heads, Some(&a.k_norm));
                put(&mut v, &w.out, m.kv_heads, None);
            }
        }
        let group = m.heads / m.kv_heads;
        let scale = 1.0 / sqrt(head as f64) as f32;
        let tasks_per_head = n.div_ceil(ATTENTION_ROWS);
        // A task's rows, then its scores.
        let slot = ATTENTION_ROWS * head + n;
        let mut mixed = alloc_f32(m.heads * tasks_per_head * slot)?;
        pool.run_chunked(&mut mixed, slot, &|task, out| {
            let (h, first) = (
                task / tasks_per_head,
                task % tasks_per_head * ATTENTION_ROWS,
            );
            let kv = h / group * n * head;
            let (out, scores) = out.split_at_mut(ATTENTION_ROWS * head);
            for (i, out) in (first..n).zip(out.chunks_exact_mut(head)) {
                let seen = seen(i);
                let span = kv + seen.start * head..kv + seen.end * head;
                exec.kernel().attention_head(
                    &q[(h * n + i) * head..][..head],
                    &k[span.clone()],
                    &v[span],
                    seen.len(),
                    head,
                    scale,
                    scores,
                    out,
                );
            }
        });
        for (at, x) in x.chunks_mut(ROWS * dim).enumerate() {
            let rows = x.len() / dim;
            let input = &mut w.norm[..x.len()];
            for (r, row) in input.chunks_exact_mut(dim).enumerate() {
                let i = at * ROWS + r;
                for (h, to) in row.chunks_exact_mut(head).enumerate() {
                    let task = h * tasks_per_head + i / ATTENTION_ROWS;
                    let from = task * slot + i % ATTENTION_ROWS * head;
                    to.copy_from_slice(&mixed[from..from + head]);
                    if let Some(g) = gates.get(i * m.heads + h) {
                        to.iter_mut().for_each(|v| *v *= g);
                    }
                }
            }
            let to = &mut [(&a.out, &mut w.out[..])];
            multiply(
                exec,
                pool,
                input,
                rows,
                to,
                &mut w.q8,
                &mut w.q8_k,
                &w.staging,
            )?;
            finish(exec, x, &w.out, after, &mut w.norm, eps);
        }
        Ok(())
    }

    fn project(
        &mut self,
        m: &ImageEncoder<'_>,
        x: &[f32],
        (gw, gh): Size,
    ) -> Result<Vec<f32>, InferenceError> {
        let (dim, exec, pool) = (self.shape.dim, self.exec, self.pool);
        let w = &mut self.work;
        let wide = 4 * dim;
        let cells = gw / 2 * (gh / 2);
        let mut out = alloc_f32(cells * m.out_dim)?;
        let [(first, first_bias), (second, second_bias)] = &m.linear;
        for (at, out) in out.chunks_mut(ROWS * m.out_dim).enumerate() {
            let rows = out.len() / m.out_dim;
            let input = &mut w.norm[..rows * wide];
            for (r, cell) in input.chunks_exact_mut(wide).enumerate() {
                let i = at * ROWS + r;
                let corner = i / (gw / 2) * 2 * gw + i % (gw / 2) * 2;
                for (p, to) in [0, 1, gw, gw + 1]
                    .into_iter()
                    .zip(cell.chunks_exact_mut(dim))
                {
                    let from = &x[(corner + p) * dim..][..dim];
                    layer_norm(to, from, &m.input_norm, &m.input_bias, PROJECTOR_EPS);
                }
            }
            let to = &mut [(first, &mut w.a[..])];
            multiply(
                exec,
                pool,
                input,
                rows,
                to,
                &mut w.q8,
                &mut w.q8_k,
                &w.staging,
            )?;
            bias_gelu(&mut w.a[..rows * wide], first_bias);
            let to = &mut [(second, &mut *out)];
            let hidden = &w.a[..rows * wide];
            multiply(
                exec,
                pool,
                hidden,
                rows,
                to,
                &mut w.q8,
                &mut w.q8_k,
                &w.staging,
            )?;
            for row in out.chunks_exact_mut(m.out_dim) {
                add(row, second_bias);
            }
        }
        Ok(out)
    }
}

/// Adds `bias` to each row, then the exact GELU.
pub(crate) fn bias_gelu(rows: &mut [f32], bias: &[f32]) {
    for row in rows.chunks_exact_mut(bias.len()) {
        for (v, b) in row.iter_mut().zip(bias) {
            let x = *v + b;
            *v = 0.5 * x * (1.0 + erf(x * core::f32::consts::FRAC_1_SQRT_2));
        }
    }
}

pub(crate) fn add(to: &mut [f32], from: &[f32]) {
    for (a, b) in to.iter_mut().zip(from) {
        *a += b;
    }
}

/// Adds rows to `x`, through a norm if there is one.
fn finish(
    exec: &CpuExecutor<'_, dyn Backend + '_>,
    x: &mut [f32],
    rows: &[f32],
    norm: Option<&[f32]>,
    spare: &mut [f32],
    eps: f32,
) {
    let Some(norm) = norm else {
        return add(x, rows);
    };
    let dim = norm.len();
    for (x, row) in x.chunks_exact_mut(dim).zip(rows.chunks_exact(dim)) {
        exec.rmsnorm(&mut spare[..dim], row, norm, eps);
        add(x, &spare[..dim]);
    }
}

/// Cosines, then sines, of rows `0..n` for heads of `head` values.
pub(crate) fn rope_rows(n: usize, head: usize) -> Result<Vec<f32>, InferenceError> {
    let mut rope = alloc_f32(n * head)?;
    let step = -math::ln_f64(ROPE_BASE) / (head / 2) as f64;
    for (i, row) in rope.chunks_exact_mut(head).enumerate() {
        let (cos, sin) = row.split_at_mut(head / 2);
        for (p, (c, s)) in cos.iter_mut().zip(sin).enumerate() {
            let theta = i as f32 * expf((step * p as f64) as f32);
            (*s, *c) = math::sin_cos_f32(theta);
        }
    }
    Ok(rope)
}

/// Turns the pairs `(i, i + half)`.
pub(crate) fn rotate(v: &mut [f32], rope: &[f32]) {
    let half = v.len() / 2;
    let (cos, sin) = rope.split_at(half);
    let (re, im) = v.split_at_mut(half);
    for (((a, b), c), s) in re.iter_mut().zip(im).zip(cos).zip(sin) {
        (*a, *b) = (*a * c - *b * s, *a * s + *b * c);
    }
}

pub(crate) fn layer_norm(out: &mut [f32], x: &[f32], weight: &[f32], bias: &[f32], eps: f32) {
    let n = x.len() as f64;
    let mean = x.iter().map(|v| f64::from(*v)).sum::<f64>() / n;
    let var = x
        .iter()
        .map(|v| (f64::from(*v) - mean) * (f64::from(*v) - mean));
    let scale = 1.0 / sqrt(var.sum::<f64>() / n + f64::from(eps));
    for (((o, v), w), b) in out.iter_mut().zip(x).zip(weight).zip(bias) {
        *o = ((f64::from(*v) - mean) * scale) as f32 * w + b;
    }
}

const FRACTION_BITS: u32 = 22;

/// For each output pixel, the first input pixel and the weights of it and
/// those after it.
struct Filter {
    first: Vec<usize>,
    count: Vec<usize>,
    size: usize,
    weights: Vec<i32>,
}

/// Bicubic, widened when shrinking, in 16 bits as torchvision has it.
fn filter(from: usize, to: usize) -> Result<Filter, InferenceError> {
    let kernel = |x: f64| {
        const A: f64 = -0.5;
        let x = x.abs();
        if x < 1.0 {
            ((A + 2.0) * x - (A + 3.0)) * x * x + 1.0
        } else if x < 2.0 {
            (((x - 5.0) * x + 8.0) * x - 4.0) * A
        } else {
            0.0
        }
    };
    let scale = from as f64 / to as f64;
    let wide = scale.max(1.0);
    let support = 2.0 * wide;
    let size = {
        let down = support as usize;
        (down + usize::from(support > down as f64)) * 2 + 1
    };
    let len = size.checked_mul(to).ok_or(InferenceError::AllocFailed)?;
    let mut f = Filter {
        first: Vec::new(),
        count: Vec::new(),
        size,
        weights: Vec::new(),
    };
    let mut real: Vec<f64> = Vec::new();
    real.try_reserve_exact(len)
        .and_then(|()| f.weights.try_reserve_exact(len))
        .and_then(|()| f.first.try_reserve_exact(to))
        .and_then(|()| f.count.try_reserve_exact(to))
        .map_err(|_| InferenceError::AllocFailed)?;
    for i in 0..to {
        let center = (i as f64 + 0.5) * scale;
        let first = (center - support + 0.5).max(0.0) as usize;
        let end = ((center + support + 0.5) as usize).min(from);
        let at = real.len();
        real.extend((first..end).map(|p| kernel((p as f64 - center + 0.5) * (1.0 / wide))));
        let sum: f64 = real[at..].iter().sum();
        if sum != 0.0 {
            real[at..].iter_mut().for_each(|w| *w /= sum);
        }
        real.resize(at + size, 0.0);
        f.first.push(first);
        f.count.push(end - first);
    }
    let max = real.iter().copied().fold(f64::MIN, f64::max);
    let mut bits = 0;
    while bits < FRACTION_BITS && ((0.5 + max * f64::from(1u32 << (bits + 1))) as i32) < 1 << 15 {
        bits += 1;
    }
    f.weights.extend(real.iter().map(|w| {
        let half = if *w < 0.0 { -0.5 } else { 0.5 };
        ((w * f64::from(1u32 << bits) + half) as i32) << (FRACTION_BITS - bits)
    }));
    Ok(f)
}

/// Resamples RGB pixels: the rows first, then the columns.
pub fn resize(rgb: &[u8], from: Size, to: Size) -> Result<Vec<u8>, InferenceError> {
    let copy = |v: &[u8]| {
        let mut out = alloc_u8(v.len())?;
        out.copy_from_slice(v);
        Ok(out)
    };
    if from == to {
        return copy(rgb);
    }
    let byte = |sum: i32| (sum >> FRACTION_BITS).clamp(0, 255) as u8;
    let half = 1i32 << (FRACTION_BITS - 1);
    let wide = if from.0 == to.0 {
        copy(rgb)?
    } else {
        let f = filter(from.0, to.0)?;
        let mut out = alloc_u8(to.0 * from.1 * RGB)?;
        let rows = rgb.chunks_exact(from.0 * RGB);
        for (row, out) in rows.zip(out.chunks_exact_mut(to.0 * RGB)) {
            for (i, o) in out.chunks_exact_mut(RGB).enumerate() {
                let weights = &f.weights[i * f.size..][..f.count[i]];
                let mut sum = [half; RGB];
                for (p, w) in row[f.first[i] * RGB..].chunks_exact(RGB).zip(weights) {
                    for (s, v) in sum.iter_mut().zip(p) {
                        *s += i32::from(*v) * w;
                    }
                }
                o.copy_from_slice(&sum.map(byte));
            }
        }
        out
    };
    if from.1 == to.1 {
        return Ok(wide);
    }
    let f = filter(from.1, to.1)?;
    let line = to.0 * RGB;
    let mut out = alloc_u8(line * to.1)?;
    let mut sums: Vec<i32> = Vec::new();
    sums.try_reserve_exact(line)
        .map_err(|_| InferenceError::AllocFailed)?;
    for (i, out) in out.chunks_exact_mut(line).enumerate() {
        sums.clear();
        sums.resize(line, half);
        let weights = &f.weights[i * f.size..][..f.count[i]];
        for (row, w) in wide[f.first[i] * line..].chunks_exact(line).zip(weights) {
            for (s, v) in sums.iter_mut().zip(row) {
                *s += i32::from(*v) * w;
            }
        }
        for (o, s) in out.iter_mut().zip(&sums) {
            *o = byte(*s);
        }
    }
    Ok(out)
}
