//! The LFM3 speech generator: from the text model's hidden state to twelve
//! codes for each 80 ms, and from all codes to 24 kHz sound.
//!
//! The codes of a frame are found in three passes, four at a time in a random
//! order, by a small model that sees the ones already found. Their embedding is
//! the text model's next input. The decoder turns the codes into spectra.

use alloc::vec::Vec;
use core::f64::consts::PI;

use backend_api::CpuExecutor;
use compute::f16::f16_to_f32;
use compute::math::expf;
use compute::{Backend, GgmlType, WeightMatrix};
use model_format::{Gguf, GgufError, MetaValue};
use platform_api::WorkerPool;

use crate::audio::transform;
use crate::repack::{adopt, Q4x4Repacked};
use crate::vision::{
    add, bad, check_blocks, multiply, number, rope_rows, string, ConvNames, Layer, Op, Run, Shape,
    Work, ROWS,
};
use crate::{alloc_f32, load_matrix, load_norm, math, InferenceError};

/// Samples a second.
pub const RATE: usize = 24_000;
/// Codes of a frame.
pub const CODES: usize = 12;
/// Samples a frame becomes.
pub const FRAME_SAMPLES: usize = STACK * HOP;
/// The longest speech: a minute.
pub const MAX_FRAMES: usize = 60 * RATE / FRAME_SAMPLES;
/// The codes with a sound; one more ends the speech.
const LEVELS: usize = 2016;
const WORDS: usize = LEVELS + 1;
/// Codes found in each pass.
const PASS: usize = 4;
/// Spectra of a frame.
const STACK: usize = 6;
const WINDOW: usize = 1280;
const HOP: usize = 320;
const BINS: usize = WINDOW / 2 + 1;
const DECODER_LAYERS: usize = 8;
const DECODER_ROWS: usize = 30;
const DECODER_TAPS: usize = 7;
const LEVEL_DIM: usize = 4;
const CODE_DIM: usize = 256;

pub type Frame = [u16; CODES];

/// How codes are chosen.
#[derive(Clone, Copy, Debug)]
pub struct Choice {
    /// Zero takes the best.
    pub temperature: f32,
    /// Divides the score of codes used in the last [`Self::recent`] frames.
    pub penalty: f32,
    pub recent: usize,
    /// Of the order in which the codes are found, and their choice.
    pub seed: Option<u64>,
}

pub struct SpeechDecoder<'a> {
    shape: Shape,
    out_dim: usize,
    choice: Choice,
    proj: WeightMatrix<'a>,
    proj_bias: Vec<f32>,
    /// One table for each code of a frame; also the output head.
    words: Vec<WeightMatrix<'a>>,
    head_norms: Vec<f32>,
    mask: Vec<f32>,
    norm: Vec<f32>,
    /// Rows by code, then by its place in the frame.
    feedback: WeightMatrix<'a>,
    layers: Vec<Layer<'a>>,
    decoder: Decoder<'a>,
}

struct Decoder<'a> {
    shape: Shape,
    levels: Vec<f32>,
    join: Vec<f32>,
    join_bias: Vec<f32>,
    input: WeightMatrix<'a>,
    input_bias: Vec<f32>,
    layers: Vec<Layer<'a>>,
    norm: Vec<f32>,
    output: WeightMatrix<'a>,
    output_bias: Vec<f32>,
}

impl core::fmt::Debug for SpeechDecoder<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SpeechDecoder")
            .field("choice", &self.choice)
            .finish_non_exhaustive()
    }
}

/// A small table of real numbers, `[rows][cols]`.
fn table(g: &Gguf<'_>, name: &str, cols: usize, rows: usize) -> Result<Vec<f32>, InferenceError> {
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
    let shape = [t.dims[0], t.dims[1]] == [cols as u64, rows as u64];
    if t.n_dims != 2 || !shape || t.data.len() != cols * rows * width {
        return Err(InferenceError::Model(GgufError::BadTensorShape));
    }
    let mut out = alloc_f32(cols * rows)?;
    for (o, b) in out.iter_mut().zip(t.data.chunks_exact(width)) {
        *o = match *b {
            [a, b, c, d] => f32::from_le_bytes([a, b, c, d]),
            [a, b] => f16_to_f32(u16::from_le_bytes([a, b])),
            _ => 0.0,
        };
    }
    Ok(out)
}

fn layers<'a>(
    g: &Gguf<'a>,
    prefix: &str,
    count: usize,
    shape: Shape,
) -> Result<Vec<Layer<'a>>, InferenceError> {
    let conv = ConvNames {
        in_proj: "conv_pw1",
        out_proj: "conv_pw2",
        kernel: "conv_dw",
        dims: &[DECODER_TAPS, shape.dim],
    };
    let mut out = Vec::new();
    out.try_reserve_exact(count)
        .map_err(|_| InferenceError::AllocFailed)?;
    for l in 0..count {
        out.push(Layer::load(g, prefix, l, shape, &conv)?);
    }
    Ok(out)
}

impl<'a> SpeechDecoder<'a> {
    pub fn load(g: &Gguf<'a>) -> Result<Self, InferenceError> {
        if string(g, "general.architecture") != Some("clip")
            || string(g, "clip.gen.audio.projector_type") != Some("lfm3a_gen")
        {
            return Err(bad("clip.gen.audio.projector_type"));
        }
        let within = |key: &'static str, max: usize| match number(g, key)? {
            v if v == 0 || v > max => Err(bad(key)),
            v => Ok(v),
        };
        let real = |key: &'static str| match g.get(key) {
            Some(MetaValue::F32(v)) if v.is_finite() && v >= 0.0 => Ok(v),
            _ => Err(bad(key)),
        };
        let heads = within("clip.gen.audio.attention.head_count", 64)?;
        let shape = Shape {
            dim: within("clip.gen.audio.embedding_length", 4096)?,
            hidden: within("clip.gen.audio.feed_forward_length", 16384)?,
            heads,
            kv_heads: within("clip.gen.audio.attention.head_count_kv", heads)?,
            eps: real("clip.gen.audio.attention.layer_norm_epsilon")?,
        };
        let dim = shape.dim;
        if !dim.is_multiple_of(heads)
            || !(dim / heads).is_multiple_of(2)
            || !heads.is_multiple_of(shape.kv_heads)
        {
            return Err(bad("clip.gen.audio"));
        }
        let out_dim = within("clip.gen.audio.projection_dim", 16384)?;
        let choice = Choice {
            temperature: real("clip.gen.audio.sampling.temp")?,
            penalty: real("clip.gen.audio.sampling.penalty_repeat")?.max(1.0),
            recent: match g.get("clip.gen.audio.sampling.penalty_last_n") {
                Some(MetaValue::I32(v)) if (0..=4096).contains(&v) => v as usize,
                _ => return Err(bad("clip.gen.audio.sampling.penalty_last_n")),
            },
            seed: Some(0),
        };
        let t = g
            .tensor("a.gen.code.embd.weight")
            .ok_or(InferenceError::Model(GgufError::MissingTensor))?;
        if t.n_dims != 3 || t.dims[..3] != [dim as u64, WORDS as u64, CODES as u64] {
            return Err(InferenceError::Model(GgufError::BadTensorShape));
        }
        let words = t
            .data
            .chunks_exact((t.data.len() / CODES).max(1))
            .map(|data| WeightMatrix::new(t.ty, WORDS, dim, data))
            .collect::<Option<Vec<_>>>()
            .filter(|w| w.len() == CODES)
            .ok_or(InferenceError::Model(GgufError::BadTensorShape))?;
        // The decoder's sizes are the same for every such file.
        let small = Shape {
            dim: 512,
            hidden: 2304,
            heads: 8,
            kv_heads: 2,
            eps: 1e-5,
        };
        let wav = |name: &str| alloc::format!("a.gen.wav.{name}");
        let mut this = Self {
            shape,
            out_dim,
            choice,
            proj: load_matrix(g, "a.gen.code.proj_in.weight", CODES * dim, out_dim)?,
            proj_bias: load_norm(g, "a.gen.code.proj_in.bias", CODES * dim)?,
            words,
            head_norms: table(g, "a.gen.code.head_norm.weight", dim, CODES)?,
            mask: load_norm(g, "a.gen.code.mask_embd", dim)?,
            norm: load_norm(g, "a.gen.code.output_norm.weight", dim)?,
            feedback: load_matrix(g, "a.gen.code.out_embd.weight", CODES * WORDS, out_dim)?,
            layers: layers(
                g,
                "a.gen.code",
                within("clip.gen.audio.block_count", 64)?,
                shape,
            )?,
            decoder: Decoder {
                shape: small,
                levels: table(g, &wav("quant.first.codebook.weight"), LEVEL_DIM, LEVELS)?,
                join: table(
                    g,
                    &wav("quant.first.out_proj.weight"),
                    CODES * LEVEL_DIM,
                    CODE_DIM,
                )?,
                join_bias: load_norm(g, &wav("quant.first.out_proj.bias"), CODE_DIM)?,
                input: load_matrix(g, &wav("tfm.in_proj.weight"), small.dim, CODE_DIM)?,
                input_bias: load_norm(g, &wav("tfm.in_proj.bias"), small.dim)?,
                layers: layers(g, "a.gen.wav.tfm", DECODER_LAYERS, small)?,
                norm: load_norm(g, &wav("tfm.output_norm.weight"), small.dim)?,
                output: load_matrix(g, &wav("tfm.out_proj.weight"), 2 * BINS, small.dim)?,
                output_bias: load_norm(g, &wav("tfm.out_proj.bias"), 2 * BINS)?,
            },
        };
        for m in this.matrices_mut() {
            check_blocks(m)?;
        }
        for m in &this.words {
            check_blocks(m)?;
        }
        Ok(this)
    }

    /// As [`crate::Model::adopt_q4_0x4`].
    pub fn adopt_q4_0x4(&mut self, proof: &Q4x4Repacked) -> Result<(), InferenceError> {
        // The tables of words have three dimensions, and are never rewritten.
        self.matrices_mut().try_for_each(|m| adopt(m, proof))
    }

    fn matrices_mut(&mut self) -> impl Iterator<Item = &mut WeightMatrix<'a>> {
        let d = &mut self.decoder;
        let layers = self.layers.iter_mut().chain(&mut d.layers);
        layers.flat_map(Layer::matrices_mut).chain([
            &mut self.proj,
            &mut self.feedback,
            &mut d.input,
            &mut d.output,
        ])
    }

    /// Length of a hidden state, and of [`Self::feedback`].
    pub fn dim(&self) -> usize {
        self.out_dim
    }

    /// The choice the model asks for.
    pub fn choice(&self) -> Choice {
        self.choice
    }

    /// The scores of every code of a frame, `[CODES][LEVELS + 1]`, with the
    /// ones in `known`.
    fn pass(
        &self,
        run: &mut Run<'_>,
        projected: &[f32],
        known: &[Option<u16>; CODES],
        rope: &[f32],
    ) -> Result<Vec<f32>, InferenceError> {
        let (exec, pool, dim) = (run.exec, run.pool, self.shape.dim);
        let mut x = alloc_f32(CODES * dim)?;
        let mut word = alloc_f32(dim)?;
        x.copy_from_slice(projected);
        for ((row, known), words) in x.chunks_exact_mut(dim).zip(known).zip(&self.words) {
            match known {
                Some(code) => {
                    words.dequantize_row(usize::from(*code), &mut word);
                    add(row, &word);
                }
                None => add(row, &self.mask),
            }
        }
        for layer in &self.layers {
            match &layer.op {
                Op::Conv(_) => return Err(bad("a.gen.code")),
                Op::Attention(a) => run.attend(a, layer.norms(), rope, &mut x, &|_| 0..CODES)?,
            }
            run.feed_forward(layer, &mut x)?;
        }
        let mut scores = alloc_f32(CODES * WORDS)?;
        let w = &mut run.work;
        let rows = x.chunks_exact(dim).zip(self.head_norms.chunks_exact(dim));
        for ((x, norm), (words, scores)) in
            rows.zip(self.words.iter().zip(scores.chunks_exact_mut(WORDS)))
        {
            exec.rmsnorm(&mut word, x, &self.norm, self.shape.eps);
            let input = &mut w.norm[..dim];
            exec.rmsnorm(input, &word, norm, self.shape.eps);
            let to = &mut [(words, scores)];
            multiply(exec, pool, input, 1, to, &mut w.q8, &mut w.q8_k, &w.staging)?;
        }
        Ok(scores)
    }

    /// The next frame after `spoken`, from the text model's hidden state.
    /// `None`: the speech ends.
    pub fn frame(
        &self,
        exec: &CpuExecutor<'_, dyn Backend + '_>,
        pool: &dyn WorkerPool,
        hidden: &[f32],
        spoken: &[Frame],
        choice: Choice,
    ) -> Result<Option<Frame>, InferenceError> {
        let dim = self.shape.dim;
        if hidden.len() != self.out_dim {
            return Err(bad("hidden state"));
        }
        let wide = (CODES * dim).div_ceil(ROWS).max(self.shape.hidden);
        let mut run = Run {
            shape: self.shape,
            exec,
            pool,
            work: Work::new(dim, wide.max(3 * dim).max(WORDS))?,
        };
        let mut projected = alloc_f32(CODES * dim)?;
        let w = &mut run.work;
        let to = &mut [(&self.proj, &mut projected[..])];
        multiply(
            exec,
            pool,
            hidden,
            1,
            to,
            &mut w.q8,
            &mut w.q8_k,
            &w.staging,
        )?;
        add(&mut projected, &self.proj_bias);
        let rope = rope_rows(CODES, dim / self.shape.heads)?;

        let mut random = Random::new(choice.seed, spoken.len());
        let mut order: [usize; CODES] = core::array::from_fn(|i| i);
        if choice.seed.is_some() {
            for i in (1..CODES).rev() {
                order.swap(i, (random.unit() * (i + 1) as f64) as usize % (i + 1));
            }
        }
        let recent = &spoken[spoken.len().saturating_sub(choice.recent)..];
        let mut known = [None; CODES];
        for found in order.chunks(PASS) {
            let mut scores = self.pass(&mut run, &projected, &known, &rope)?;
            for &at in found {
                let scores = &mut scores[at * WORDS..][..WORDS];
                penalize(scores, recent.iter().map(|f| f[at]), choice.penalty);
                known[at] = Some(pick(scores, choice.temperature, &mut random));
            }
        }
        let frame = known.map(|c| c.unwrap_or(LEVELS as u16));
        Ok((!frame.contains(&(LEVELS as u16))).then_some(frame))
    }

    /// The text model's input after `frame`.
    pub fn feedback(&self, frame: &Frame) -> Result<Vec<f32>, InferenceError> {
        let mut out = alloc_f32(self.out_dim)?;
        let mut row = alloc_f32(self.out_dim)?;
        for (at, code) in frame.iter().enumerate() {
            let code = usize::from(*code);
            if code >= WORDS {
                return Err(bad("speech code"));
            }
            self.feedback.dequantize_row(at * WORDS + code, &mut row);
            add(&mut out, &row);
        }
        Ok(out)
    }

    /// The sound of all frames, [`FRAME_SAMPLES`] each. `go_on` is asked
    /// between steps with how many of how many are done.
    pub fn sound(
        &self,
        exec: &CpuExecutor<'_, dyn Backend + '_>,
        pool: &dyn WorkerPool,
        frames: &[Frame],
        go_on: &mut dyn FnMut(usize, usize) -> bool,
    ) -> Result<Vec<f32>, InferenceError> {
        let d = &self.decoder;
        let dim = d.shape.dim;
        let codes = frames.iter().flatten();
        if frames.is_empty()
            || frames.len() > MAX_FRAMES
            || codes.copied().any(|c| usize::from(c) >= LEVELS)
        {
            return Err(bad("speech"));
        }
        let mut run = Run {
            shape: d.shape,
            exec,
            pool,
            work: Work::new(dim, (3 * dim).max(d.shape.hidden).max(2 * BINS))?,
        };
        let n = frames.len() * STACK;
        let mut x = alloc_f32(n * dim)?;
        let mut level = [0.0f32; CODES * LEVEL_DIM];
        let mut code = [0.0f32; CODE_DIM];
        for (frame, x) in frames.iter().zip(x.chunks_exact_mut(STACK * dim)) {
            for (to, c) in level.chunks_exact_mut(LEVEL_DIM).zip(frame) {
                to.copy_from_slice(&d.levels[usize::from(*c) * LEVEL_DIM..][..LEVEL_DIM]);
            }
            let rows = d.join.chunks_exact(level.len()).zip(&d.join_bias);
            for (o, (row, bias)) in code.iter_mut().zip(rows) {
                *o = row.iter().zip(&level).map(|(a, b)| a * b).sum::<f32>() + bias;
            }
            let (first, rest) = x.split_at_mut(dim);
            let w = &mut run.work;
            let to = &mut [(&d.input, &mut *first)];
            multiply(exec, pool, &code, 1, to, &mut w.q8, &mut w.q8_k, &w.staging)?;
            add(first, &d.input_bias);
            for row in rest.chunks_exact_mut(dim) {
                row.copy_from_slice(first);
            }
        }
        let steps = d.layers.len() + 1;
        let rope = rope_rows(n, dim / d.shape.heads)?;
        for (l, layer) in d.layers.iter().enumerate() {
            if !go_on(l, steps) {
                return Err(InferenceError::Cancelled);
            }
            match &layer.op {
                Op::Conv(c) => run.convolve(c, layer.norms(), &mut x, &|i, f| {
                    (i + f).checked_sub(DECODER_TAPS - 1)
                })?,
                Op::Attention(a) => run.attend(a, layer.norms(), &rope, &mut x, &|i| {
                    (i + 1).saturating_sub(DECODER_ROWS)..i + 1
                })?,
            }
            run.feed_forward(layer, &mut x)?;
        }
        if !go_on(steps - 1, steps) {
            return Err(InferenceError::Cancelled);
        }
        let mut polar = alloc_f32(n * 2 * BINS)?;
        let w = &mut run.work;
        for (x, out) in x.chunks(ROWS * dim).zip(polar.chunks_mut(ROWS * 2 * BINS)) {
            let input = &mut w.norm[..x.len()];
            for (o, x) in input.chunks_exact_mut(dim).zip(x.chunks_exact(dim)) {
                exec.rmsnorm(o, x, &d.norm, d.shape.eps);
            }
            let to = &mut [(&d.output, &mut *out)];
            let rows = x.len() / dim;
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
            for row in out.chunks_exact_mut(2 * BINS) {
                add(row, &d.output_bias);
            }
        }
        waves(pool, &polar)
    }
}

/// Spectra, each the logarithms of the magnitudes and then the phases, to
/// overlapping windows, to [`HOP`] samples each.
fn waves(pool: &dyn WorkerPool, polar: &[f32]) -> Result<Vec<f32>, InferenceError> {
    let n = polar.len() / (2 * BINS);
    let mut turn = [(0.0f32, 0.0f32); WINDOW];
    let mut hann = [0.0f32; WINDOW];
    for (i, (t, h)) in turn.iter_mut().zip(&mut hann).enumerate() {
        let (sin, cos) = math::sin_cos_f64(2.0 * PI * i as f64 / WINDOW as f64);
        *t = (sin as f32, cos as f32);
        *h = (0.5 * (1.0 - cos)) as f32;
    }
    let mut windows = alloc_f32(n * WINDOW)?;
    pool.run_chunked(&mut windows, WINDOW, &|i, out| {
        let (size, phase) = polar[i * 2 * BINS..][..2 * BINS].split_at(BINS);
        let (mut re, mut im) = ([0.0f32; WINDOW], [0.0f32; WINDOW]);
        for (k, (size, phase)) in size.iter().zip(phase).enumerate() {
            let size = expf(*size);
            let (sin, cos) = math::sin_cos_f64(f64::from(*phase));
            (re[k], im[k]) = (size * cos as f32, size * sin as f32);
            if (1..BINS - 1).contains(&k) {
                (re[WINDOW - k], im[WINDOW - k]) = (re[k], -im[k]);
            }
        }
        // The first and last have no other half to cancel their imaginary part.
        (im[0], im[BINS - 1]) = (0.0, 0.0);
        let mut pairs = [0.0f32; 2 * WINDOW];
        let mut spare = [0.0f32; 2 * WINDOW];
        transform(&turn, &re, 1, WINDOW, &mut pairs, &mut spare);
        for (o, p) in out.iter_mut().zip(pairs.chunks_exact(2)) {
            *o = p[0];
        }
        transform(&turn, &im, 1, WINDOW, &mut pairs, &mut spare);
        for ((o, p), h) in out.iter_mut().zip(pairs.chunks_exact(2)).zip(&hann) {
            *o = (*o + p[1]) / WINDOW as f32 * h;
        }
    });
    let mut out = alloc_f32(n * HOP)?;
    // The first whole overlap is in the middle of the first window.
    const SKIP: usize = (WINDOW - HOP) / 2;
    for (at, o) in out.iter_mut().enumerate() {
        let at = at + SKIP;
        let first = (at + 1).saturating_sub(WINDOW).div_ceil(HOP);
        let (mut sum, mut weight) = (0.0f32, 0.0f32);
        for w in first..=(at / HOP).min(n - 1) {
            let i = at - w * HOP;
            sum += windows[w * WINDOW + i];
            weight += hann[i] * hann[i];
        }
        *o = if weight > 1e-8 { sum / weight } else { sum };
    }
    Ok(out)
}

/// Makes codes that were used less likely, once each.
fn penalize(scores: &mut [f32], used: impl Iterator<Item = u16>, by: f32) {
    let mut seen = [0u64; WORDS.div_ceil(64)];
    for c in used.map(usize::from).filter(|c| *c < WORDS) {
        let bit = 1 << (c % 64);
        if seen[c / 64] & bit == 0 {
            seen[c / 64] |= bit;
            let s = &mut scores[c];
            *s = if *s > 0.0 { *s / by } else { *s * by };
        }
    }
}

fn pick(scores: &[f32], temperature: f32, random: &mut Random) -> u16 {
    let better = |b: usize, i: usize| if scores[i] > scores[b] { i } else { b };
    let best = (1..scores.len()).fold(0, better);
    if temperature <= 0.0 {
        return best as u16;
    }
    let chance = |s: f32| f64::from(expf((s - scores[best]) / temperature));
    let mut rest = random.unit() * scores.iter().map(|s| chance(*s)).sum::<f64>();
    for (i, s) in scores.iter().enumerate() {
        rest -= chance(*s);
        if rest <= 0.0 {
            return i as u16;
        }
    }
    best as u16
}

/// SplitMix64.
struct Random(u64);

impl Random {
    fn new(seed: Option<u64>, frame: usize) -> Self {
        let frame = (frame as u64 + 1).wrapping_mul(0xd1b5_4a32_d192_ed03);
        Self(seed.unwrap_or(0) ^ frame)
    }

    /// From zero to below one.
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}
