//! The LFM3 audio encoder: 16 kHz mono sound in, one embedding of the text
//! model per 80 ms out.
//!
//! The log-mel spectrogram is the reference's. Three convolutions of stride
//! two shorten it eightfold, causal convolution and attention layers follow,
//! and a projector ends it.

use alloc::vec::Vec;
use core::f64::consts::{LN_10, PI};

use backend_api::CpuExecutor;
use compute::math::expf;
use compute::{Backend, WeightMatrix};
use model_format::{Gguf, MetaValue};
use platform_api::WorkerPool;

use crate::repack::{adopt, Q4x4Repacked};
use crate::vision::{
    add, add_filter, bad, bias_gelu, check_blocks, layer_norm, multiply, number, rope_rows, string,
    ConvNames, Layer, Op, Run, Shape, Work, ROWS,
};
use crate::{alloc_f32, load_matrix, load_norm, math, InferenceError};

/// Samples a second.
pub const RATE: usize = 16_000;
/// The longest sound taken.
pub const MAX_SAMPLES: usize = 60 * RATE;
const WINDOW: usize = 400;
const HOP: usize = 160;
const BINS: usize = WINDOW / 2 + 1;
const MELS: usize = 128;
/// Channels of the shortening convolutions.
const CHANNELS: usize = 256;
const FLAT: usize = CHANNELS * MELS / 8;
/// Embeddings shortened at once.
const BATCH: usize = 16;
const PROJECTOR_EPS: f32 = 1e-5;

/// A convolution over every channel alone, then one that mixes them.
struct Shorten {
    /// `[3 bands][3 frames][CHANNELS]`.
    filter: Vec<f32>,
    bias: Vec<f32>,
    /// `[from][to]`.
    mix: Vec<f32>,
    mix_bias: Vec<f32>,
}

/// The audio half of an LFM3 `mmproj` file.
pub struct AudioEncoder<'a> {
    shape: Shape,
    out_dim: usize,
    window: usize,
    first: Vec<f32>,
    first_bias: Vec<f32>,
    shorten: [Shorten; 2],
    flat: WeightMatrix<'a>,
    flat_bias: Vec<f32>,
    layers: Vec<Layer<'a>>,
    norm: Vec<f32>,
    input_norm: Vec<f32>,
    input_bias: Vec<f32>,
    linear: [(WeightMatrix<'a>, Vec<f32>); 2],
}

impl core::fmt::Debug for AudioEncoder<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("AudioEncoder")
            .field("dim", &self.shape.dim)
            .field("layers", &self.layers.len())
            .finish_non_exhaustive()
    }
}

/// A bias stored as `[1, 1, CHANNELS]`.
fn channel_bias(g: &Gguf<'_>, name: &str) -> Result<Vec<f32>, InferenceError> {
    let mut out = alloc_f32(CHANNELS)?;
    add_filter(g, name, &[1, 1, CHANNELS], &mut out)?;
    Ok(out)
}

impl<'a> AudioEncoder<'a> {
    pub fn load(g: &Gguf<'a>) -> Result<Self, InferenceError> {
        if string(g, "general.architecture") != Some("clip")
            || string(g, "clip.audio.projector_type") != Some("lfm3a")
        {
            return Err(bad("clip.audio.projector_type"));
        }
        let within = |key: &'static str, max: usize| match number(g, key)? {
            v if v == 0 || v > max => Err(bad(key)),
            v => Ok(v),
        };
        let eps_key = "clip.audio.attention.layer_norm_epsilon";
        let eps = match g.get(eps_key) {
            Some(MetaValue::F32(v)) if v.is_finite() && v > 0.0 => v,
            _ => return Err(bad(eps_key)),
        };
        let heads = within("clip.audio.attention.head_count", 64)?;
        let shape = Shape {
            dim: within("clip.audio.embedding_length", 4096)?,
            hidden: within("clip.audio.feed_forward_length", 16384)?,
            heads,
            kv_heads: within("clip.audio.attention.head_count_kv", heads)?,
            eps,
        };
        let dim = shape.dim;
        let out_dim = within("clip.audio.projection_dim", 16384)?;
        let window = within("clip.audio.window_size", 4096)?;
        let n_layers = within("clip.audio.block_count", 64)?;
        if number(g, "clip.audio.num_mel_bins")? != MELS
            || !dim.is_multiple_of(heads)
            || !(dim / heads).is_multiple_of(2)
            || !heads.is_multiple_of(shape.kv_heads)
        {
            return Err(bad("clip.audio"));
        }
        let mut first = alloc_f32(9 * CHANNELS)?;
        add_filter(g, "a.conv1d.0.weight", &[3, 3, 1, CHANNELS], &mut first)?;
        let shorten = |a: &str, b: &str| -> Result<Shorten, InferenceError> {
            let mut filter = alloc_f32(9 * CHANNELS)?;
            let mut mix = alloc_f32(CHANNELS * CHANNELS)?;
            let name = |n: &str, part: &str| alloc::format!("a.conv1d.{n}.{part}");
            add_filter(g, &name(a, "weight"), &[3, 3, 1, CHANNELS], &mut filter)?;
            add_filter(g, &name(b, "weight"), &[1, 1, CHANNELS, CHANNELS], &mut mix)?;
            Ok(Shorten {
                filter,
                bias: channel_bias(g, &name(a, "bias"))?,
                mix,
                mix_bias: channel_bias(g, &name(b, "bias"))?,
            })
        };
        let conv = ConvNames {
            in_proj: "conv_pw1",
            out_proj: "conv_pw2",
            kernel: "conv_dw",
            dims: &[3, dim],
        };
        let mut layers = Vec::new();
        layers
            .try_reserve_exact(n_layers)
            .map_err(|_| InferenceError::AllocFailed)?;
        for l in 0..n_layers {
            layers.push(Layer::load(g, "a", l, shape, &conv)?);
        }
        let mut this = Self {
            shape,
            out_dim,
            window,
            first,
            first_bias: channel_bias(g, "a.conv1d.0.bias")?,
            shorten: [shorten("2", "3")?, shorten("5", "6")?],
            flat: load_matrix(g, "a.pre_encode.out.weight", dim, FLAT)?,
            flat_bias: load_norm(g, "a.pre_encode.out.bias", dim)?,
            layers,
            norm: load_norm(g, "a.post_ln.weight", dim)?,
            input_norm: load_norm(g, "mm.a.mlp.0.weight", dim)?,
            input_bias: load_norm(g, "mm.a.mlp.0.bias", dim)?,
            linear: [
                (
                    load_matrix(g, "mm.a.mlp.1.weight", out_dim, dim)?,
                    load_norm(g, "mm.a.mlp.1.bias", out_dim)?,
                ),
                (
                    load_matrix(g, "mm.a.mlp.3.weight", out_dim, out_dim)?,
                    load_norm(g, "mm.a.mlp.3.bias", out_dim)?,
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
        layers
            .chain([&mut self.flat])
            .chain(self.linear.iter_mut().map(|(m, _)| m))
    }

    /// Length of one embedding.
    pub fn out_dim(&self) -> usize {
        self.out_dim
    }

    /// Embeddings that many samples become. `None`: they cannot be taken.
    pub fn tokens(samples: usize) -> Option<usize> {
        (1..=MAX_SAMPLES)
            .contains(&samples)
            .then(|| frames(samples).div_ceil(8))
    }

    /// Encodes samples of [`RATE`]. `go_on` is asked between steps with how
    /// many of how many are done.
    pub fn encode(
        &self,
        exec: &CpuExecutor<'_, dyn Backend + '_>,
        pool: &dyn WorkerPool,
        samples: &[f32],
        go_on: &mut dyn FnMut(usize, usize) -> bool,
    ) -> Result<Vec<f32>, InferenceError> {
        let n = Self::tokens(samples.len()).ok_or(bad("sound length"))?;
        if !samples.iter().all(|v| v.is_finite()) {
            return Err(bad("sound"));
        }
        let steps = self.layers.len() + 2;
        let mel = spectrogram(pool, samples)?;
        if !go_on(0, steps) {
            return Err(InferenceError::Cancelled);
        }
        let Shape {
            dim, heads, eps, ..
        } = self.shape;
        let mut run = Run {
            shape: self.shape,
            exec,
            pool,
            work: Work::new(
                dim.max(FLAT).max(self.out_dim),
                (3 * dim).max(FLAT).max(self.shape.hidden).max(self.out_dim),
            )?,
        };
        let mut x = self.shortened(&mut run, &mel, n)?;
        drop(mel);
        let head = dim / heads;
        let rope = rope_rows(n, head)?;
        for (l, layer) in self.layers.iter().enumerate() {
            if !go_on(l + 1, steps) {
                return Err(InferenceError::Cancelled);
            }
            match &layer.op {
                Op::Conv(c) => {
                    run.convolve(c, layer.norms(), &mut x, &|i, f| (i + f).checked_sub(2))?;
                }
                Op::Attention(a) => run.attend(a, layer.norms(), &rope, &mut x, &|i| {
                    (i + 1).saturating_sub(self.window)..i + 1
                })?,
            }
            run.feed_forward(layer, &mut x)?;
        }
        if !go_on(steps - 1, steps) {
            return Err(InferenceError::Cancelled);
        }
        let mut out = alloc_f32(n * self.out_dim)?;
        let mut normed = alloc_f32(dim)?;
        let [(first, first_bias), (second, second_bias)] = &self.linear;
        let w = &mut run.work;
        for (x, out) in x
            .chunks(ROWS * dim)
            .zip(out.chunks_mut(ROWS * self.out_dim))
        {
            let rows = x.len() / dim;
            let input = &mut w.norm[..x.len()];
            for (o, x) in input.chunks_exact_mut(dim).zip(x.chunks_exact(dim)) {
                exec.rmsnorm(&mut normed, x, &self.norm, eps);
                layer_norm(
                    o,
                    &normed,
                    &self.input_norm,
                    &self.input_bias,
                    PROJECTOR_EPS,
                );
            }
            let hidden = &mut w.a[..rows * self.out_dim];
            let to = &mut [(first, &mut *hidden)];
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
            bias_gelu(hidden, first_bias);
            let to = &mut [(second, &mut *out)];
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
            for row in out.chunks_exact_mut(self.out_dim) {
                add(row, second_bias);
            }
        }
        Ok(out)
    }

    /// The spectrogram through the convolutions, eight frames to a row. Each
    /// row is computed from the 15 frames it depends on.
    fn shortened(
        &self,
        run: &mut Run<'_>,
        mel: &[f32],
        n: usize,
    ) -> Result<Vec<f32>, InferenceError> {
        let (exec, pool, dim) = (run.exec, run.pool, self.shape.dim);
        let frames = mel.len() / MELS;
        let halves = [frames.div_ceil(2), frames.div_ceil(4)];
        let mut x = alloc_f32(n * dim)?;
        // A row, then what it is computed from.
        const A: usize = 7 * MELS / 2 * CHANNELS;
        const B: usize = 3 * MELS / 4 * CHANNELS;
        const SLOT: usize = FLAT + CHANNELS + B + A;
        let mut slots = alloc_f32(BATCH.min(n) * SLOT)?;
        let silu = |v: &mut [f32]| v.iter_mut().for_each(|v| *v /= 1.0 + expf(-*v));
        for (batch, x) in x.chunks_mut(BATCH * dim).enumerate() {
            let rows = x.len() / dim;
            pool.run_chunked(&mut slots[..rows * SLOT], SLOT, &|i, slot| {
                let row = batch * BATCH + i;
                let (out, rest) = slot.split_at_mut(FLAT);
                let (one, rest) = rest.split_at_mut(CHANNELS);
                let (b, a) = rest.split_at_mut(B);
                // Frames 4 row - 3 to 4 row + 3 after the first convolution.
                a.fill(0.0);
                for (at, a) in a.chunks_exact_mut(MELS / 2 * CHANNELS).enumerate() {
                    let Some(t) = (4 * row + at).checked_sub(3).filter(|t| *t < halves[0]) else {
                        continue;
                    };
                    for (band, o) in a.chunks_exact_mut(CHANNELS).enumerate() {
                        o.copy_from_slice(&self.first_bias);
                        for (f, filter) in self.first.chunks_exact(CHANNELS).enumerate() {
                            let from = (2 * t + f % 3).checked_sub(1).filter(|t| *t < frames);
                            let bin = (2 * band + f / 3).checked_sub(1).filter(|b| *b < MELS);
                            if let (Some(t), Some(b)) = (from, bin) {
                                exec.kernel().axpy(mel[t * MELS + b], filter, o);
                            }
                        }
                    }
                    silu(a);
                }
                // Frames 2 row - 1 to 2 row + 1 after the second.
                b.fill(0.0);
                for (at, b) in b.chunks_exact_mut(MELS / 4 * CHANNELS).enumerate() {
                    if (2 * row + at).checked_sub(1).is_some_and(|t| t < halves[1]) {
                        let a = &a[at * 2 * (MELS / 2) * CHANNELS..][..3 * MELS / 2 * CHANNELS];
                        shorten(exec, &self.shorten[0], a, one, b);
                        silu(b);
                    }
                }
                // Bands are next to each other in a row, not channels.
                let mut last = [0.0f32; FLAT];
                shorten(exec, &self.shorten[1], b, one, &mut last);
                silu(&mut last);
                for (band, from) in last.chunks_exact(CHANNELS).enumerate() {
                    for (c, v) in from.iter().enumerate() {
                        out[c * (MELS / 8) + band] = *v;
                    }
                }
            });
            let w = &mut run.work;
            let input = &mut w.norm[..rows * FLAT];
            for (to, slot) in input.chunks_exact_mut(FLAT).zip(slots.chunks_exact(SLOT)) {
                to.copy_from_slice(&slot[..FLAT]);
            }
            let to = &mut [(&self.flat, &mut *x)];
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
            for row in x.chunks_exact_mut(dim) {
                add(row, &self.flat_bias);
            }
        }
        Ok(x)
    }
}

/// One frame of `out`, of half the bands, from the three of `x` around it.
fn shorten(
    exec: &CpuExecutor<'_, dyn Backend + '_>,
    s: &Shorten,
    x: &[f32],
    one: &mut [f32],
    out: &mut [f32],
) {
    let bands = x.len() / 3 / CHANNELS;
    for (band, out) in out.chunks_exact_mut(CHANNELS).enumerate() {
        one.copy_from_slice(&s.bias);
        for (f, filter) in s.filter.chunks_exact(CHANNELS).enumerate() {
            let Some(b) = (2 * band + f / 3).checked_sub(1).filter(|b| *b < bands) else {
                continue;
            };
            let from = &x[(f % 3 * bands + b) * CHANNELS..][..CHANNELS];
            for ((o, a), b) in one.iter_mut().zip(from).zip(filter) {
                *o += a * b;
            }
        }
        out.copy_from_slice(&s.mix_bias);
        for (v, to) in one.iter().zip(s.mix.chunks_exact(CHANNELS)) {
            exec.kernel().axpy(*v, to, out);
        }
    }
}

/// Frames of the spectrogram; the last one is filled up with silence.
fn frames(samples: usize) -> usize {
    1 + samples.saturating_sub(WINDOW).div_ceil(HOP)
}

fn exp(x: f64) -> f64 {
    let x = x / 256.0;
    let mut sum = 1.0;
    for i in (1..12).rev() {
        sum = 1.0 + sum * x / f64::from(i);
    }
    for _ in 0..8 {
        sum *= sum;
    }
    sum
}

/// `[MELS][BINS]`: Slaney's triangles, each of the same area.
fn mel_filters() -> Result<Vec<f32>, InferenceError> {
    const SLOPE: f64 = 3.0 / 200.0;
    const KNEE: f64 = 1000.0 * SLOPE;
    let step = math::ln_f64(6.4) / 27.0;
    let top = KNEE + math::ln_f64(RATE as f64 / 2.0 / 1000.0) / step;
    let hz = |i: usize| {
        let mel = top * (i as f64 / (MELS + 1) as f64);
        if mel < KNEE {
            mel / SLOPE
        } else {
            1000.0 * exp((mel - KNEE) * step)
        }
    };
    let mut out = alloc_f32(MELS * BINS)?;
    for (m, row) in out.chunks_exact_mut(BINS).enumerate() {
        let (left, center, right) = (hz(m), hz(m + 1), hz(m + 2));
        for (k, w) in row.iter_mut().enumerate() {
            let f = k as f64 * RATE as f64 / WINDOW as f64;
            let height = if (left..=center).contains(&f) {
                (f - left) / (center - left)
            } else if f > center && f <= right {
                (right - f) / (right - center)
            } else {
                0.0
            };
            *w = (height * 2.0 / (right - left)) as f32;
        }
    }
    Ok(out)
}

/// The transform of `n` real values `stride` apart, as pairs in `out`. `turn`
/// has the sines and cosines of the parts of a whole turn.
pub(crate) fn transform(
    turn: &[(f32, f32)],
    x: &[f32],
    stride: usize,
    n: usize,
    out: &mut [f32],
    spare: &mut [f32],
) {
    let step = turn.len() / n;
    if n % 2 == 1 {
        for (k, o) in out.chunks_exact_mut(2).enumerate() {
            let (mut re, mut im) = (0.0, 0.0);
            for (i, v) in x.iter().step_by(stride).take(n).enumerate() {
                let (sin, cos) = turn[k * i * step % turn.len()];
                re += v * cos;
                im -= v * sin;
            }
            o.copy_from_slice(&[re, im]);
        }
        return;
    }
    let (even, odd) = spare.split_at_mut(n);
    let (a, b) = out.split_at_mut(n);
    transform(turn, x, 2 * stride, n / 2, even, a);
    transform(turn, &x[stride..], 2 * stride, n / 2, odd, b);
    for k in 0..n / 2 {
        let (sin, cos) = turn[k * step];
        let (re, im) = (odd[2 * k], odd[2 * k + 1]);
        let (re, im) = (cos * re + sin * im, cos * im - sin * re);
        a[2 * k] = even[2 * k] + re;
        a[2 * k + 1] = even[2 * k + 1] + im;
        b[2 * k] = even[2 * k] - re;
        b[2 * k + 1] = even[2 * k + 1] - im;
    }
}

/// `[frame][MELS]`.
fn spectrogram(pool: &dyn WorkerPool, samples: &[f32]) -> Result<Vec<f32>, InferenceError> {
    let filters = mel_filters()?;
    let mut turn = [(0.0f32, 0.0f32); WINDOW];
    let mut hann = [0.0f32; WINDOW];
    for (i, (t, h)) in turn.iter_mut().zip(&mut hann).enumerate() {
        let (sin, cos) = math::sin_cos_f64(2.0 * PI * i as f64 / WINDOW as f64);
        *t = (sin as f32, cos as f32);
        *h = (0.5 * (1.0 - cos)) as f32;
    }
    let mut out = alloc_f32(frames(samples.len()) * MELS)?;
    pool.run_chunked(&mut out, MELS, &|i, out| {
        let mut x = [0.0f32; WINDOW];
        let from = samples.get(i * HOP..).unwrap_or(&[]);
        for ((o, v), h) in x.iter_mut().zip(from).zip(&hann) {
            *o = v * h;
        }
        let (mut bins, mut spare) = ([0.0f32; 2 * WINDOW], [0.0f32; 2 * WINDOW]);
        transform(&turn, &x, 1, WINDOW, &mut bins, &mut spare);
        for (o, filter) in out.iter_mut().zip(filters.chunks_exact(BINS)) {
            let sum: f64 = bins
                .chunks_exact(2)
                .zip(filter)
                .map(|(b, w)| f64::from((b[0] * b[0] + b[1] * b[1]) * w))
                .sum();
            let log = math::ln_f64(sum.max(1e-12)) / LN_10;
            *o = (log as f32 + 4.0) / 4.0;
        }
    });
    Ok(out)
}
