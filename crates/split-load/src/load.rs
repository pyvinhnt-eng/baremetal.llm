//! Read a GGUF file once, front to back, into the planned buffers.
//!
//! Every byte of the file is hashed in that pass, so the sidecar check is the
//! one the whole-file loader makes (`model_store::load_verified_file_with_policy`),
//! over the bytes as they arrive: the rows converted for the GPU are never held
//! in file form, and their RAM copy is not itself hashed. A difference is found
//! after the buffers are filled, as there; the caller then drops them.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use benchmark::sha256::{hex, Sha256};
use model_format::{Gguf, GgufError, Limits, MetaValue};
use model_store::load::IntegrityPolicy;
use model_store::reader::{read_exact_at, ReadAt};

use crate::layout::{self, share_of, Fit, Layout, Ternary, LAYOUTS};
use crate::plan::{Kind, Piece};

/// The token embedding is looked up by row, never multiplied on the GPU.
const LOOKUP: &str = "token_embd.weight";
/// The GPU's buffers, scales and data, each start on a page.
const PAGE: u64 = 4096;
/// Tensor slices need no more than GGUF's own alignment.
const CPU_ALIGN: u64 = 32;

/// What goes where, with the meanings of `gpu-offload`'s `Config`.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub all_types: bool,
    pub ternary: Ternary,
    pub prefill_percent: u8,
    pub decode_percent: u8,
    /// The share of `Q3_K` matrices (the output head), the same in both
    /// phases; 0 keeps them on the CPU.
    pub head_percent: u8,
    /// The most words one GPU buffer holds.
    pub max_words: usize,
}

impl Spec {
    /// The rows of one matrix: what the GPU holds (up to the larger share),
    /// and the first row the CPU holds (the smaller share).
    pub fn split(&self, ty: compute::GgmlType, rows: usize, cols: usize) -> Option<(Fit, usize)> {
        let (least, most) = if ty == compute::GgmlType::Q3_K {
            (self.head_percent, self.head_percent)
        } else {
            let (a, b) = (self.prefill_percent, self.decode_percent);
            (a.min(b), a.max(b))
        };
        let fit = layout::fit(
            ty,
            rows,
            cols,
            self.all_types,
            self.ternary,
            most,
            self.max_words,
        )?;
        Some((fit, share_of(rows, least).min(fit.rows)))
    }
}

/// One tensor of the file.
#[derive(Clone, Copy, Debug)]
pub struct Tensor<'h> {
    pub name: &'h str,
    /// Byte offset and length in the file.
    pub start: u64,
    pub len: u64,
    /// For a matrix the GPU takes part of: what it takes, the first row the
    /// CPU holds, and the bytes of one file row.
    pub gpu: Option<(Fit, usize, usize)>,
}

impl Tensor<'_> {
    /// Bytes of the CPU's copy.
    pub fn held_bytes(&self) -> u64 {
        match self.gpu {
            Some((_, first, row)) => self.len - (first * row) as u64,
            None => self.len,
        }
    }

    /// Bytes of the GPU's memory for this tensor, one piece: the scale words
    /// from its start, the data words from [`Tensor::data_at`]. Never less
    /// than the file rows the CPU does not hold, so those can be read back
    /// into it.
    pub fn gpu_bytes(&self) -> u64 {
        self.gpu.map_or(0, |(fit, ..)| {
            self.data_at() + (fit.data_words() as u64 * 4).next_multiple_of(PAGE)
        })
    }

    /// Where the data words begin in that piece.
    pub fn data_at(&self) -> u64 {
        self.gpu.map_or(0, |(fit, ..)| {
            (fit.scale_words() as u64 * 4).next_multiple_of(PAGE)
        })
    }
}

/// The parsed header of a file, before any weight is read.
#[derive(Debug)]
pub struct Header<'h> {
    /// The file's bytes up to the first tensor.
    pub bytes: &'h [u8],
    pub file_len: u64,
    /// In file order.
    pub tensors: Vec<Tensor<'h>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The header does not parse.
    Header(GgufError),
    /// The header is longer than the buffer for it.
    HeaderTooLong,
    Read(&'static str),
    /// The caller gave no buffer, or one of the wrong length, for a tensor.
    Place(String),
    /// The GPU side refused.
    Gpu(String),
    /// The scratch buffers cannot hold one group of rows of a tensor.
    Scratch(String),
    Sidecar,
    /// No sidecar and the policy requires one.
    Unverified,
    Checksum {
        expected: String,
        actual: String,
    },
    /// The rows read again are not those first loaded.
    Changed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Header(e) => write!(f, "gguf header: {e:?}"),
            Error::HeaderTooLong => f.write_str("the gguf header is longer than its buffer"),
            Error::Read(what) => write!(f, "reading the model failed: {what}"),
            Error::Place(name) => write!(f, "no buffer of the right size for {name}"),
            Error::Gpu(why) => write!(f, "gpu buffers: {why}"),
            Error::Scratch(name) => write!(f, "scratch too small for one row group of {name}"),
            Error::Sidecar => f.write_str("malformed .sha256 sidecar"),
            Error::Unverified => f.write_str("missing .sha256 sidecar (integrity required)"),
            Error::Checksum { expected, actual } => {
                write!(f, "sha256 mismatch: expected {expected}, got {actual}")
            }
            Error::Changed(name) => write!(
                f,
                "the rows of {name} read again from storage differ from those first loaded"
            ),
        }
    }
}

pub(crate) fn read(src: &mut dyn ReadAt, at: u64, into: &mut [u8]) -> Result<(), Error> {
    read_exact_at(src, at, into).map_err(|_| Error::Read("short read or storage error"))
}

/// `block_count - nextn_predict_layers`, where the file declares the latter.
fn layers_run(g: &Gguf<'_>) -> Option<u64> {
    let MetaValue::Str(arch) = g.get("general.architecture")? else {
        return None;
    };
    let number = |key: &str| {
        g.metadata()
            .iter()
            .find(|(k, _)| {
                k.strip_prefix(arch)
                    .is_some_and(|k| k.strip_prefix('.') == Some(key))
            })
            .and_then(|(_, v)| match *v {
                MetaValue::U32(n) => Some(u64::from(n)),
                MetaValue::I32(n) => u64::try_from(n).ok(),
                MetaValue::U64(n) => Some(n),
                _ => None,
            })
    };
    number("block_count")?.checked_sub(number("nextn_predict_layers")?)
}

/// `N` of `blk.N.*`.
fn block(name: &str) -> Option<u64> {
    name.strip_prefix("blk.")?.split('.').next()?.parse().ok()
}

/// Read and parse the header into `buffer`.
pub fn read_header<'h>(
    src: &mut dyn ReadAt,
    buffer: &'h mut [u8],
    limits: &Limits,
    spec: &Spec,
) -> Result<Header<'h>, Error> {
    let file_len = src.size().map_err(|_| Error::Read("no size"))?;
    let have = usize::try_from(file_len).map_or(buffer.len(), |n| n.min(buffer.len()));
    read(src, 0, &mut buffer[..have])?;
    parse_header(&buffer[..have], file_len, limits, spec)
}

/// [`read_header`] of bytes already read: the file's first ones, `file_len`
/// long in all.
pub fn parse_header<'h>(
    buffer: &'h [u8],
    file_len: u64,
    limits: &Limits,
    spec: &Spec,
) -> Result<Header<'h>, Error> {
    let have = buffer.len();
    let mut tensors = Vec::new();
    let gguf = Gguf::parse_held(
        buffer,
        file_len,
        limits,
        &mut |name, dims, ty, start, end| {
            let gpu = match dims {
                [cols, rows] if name != LOOKUP => {
                    let (cols, rows) = (usize::try_from(*cols).ok()?, usize::try_from(*rows).ok()?);
                    spec.split(ty, rows, cols)
                        .and_then(|(fit, first)| Some((fit, first, ty.row_bytes(cols)?)))
                }
                _ => None,
            };
            tensors.push(Tensor {
                name,
                start,
                len: end - start,
                gpu,
            });
            Some((&[][..], 0))
        },
    );
    let gguf = match gguf {
        Ok(g) => g,
        Err(GgufError::Truncated) if (have as u64) < file_len => return Err(Error::HeaderTooLong),
        Err(e) => return Err(Error::Header(e)),
    };
    // The layers the model does not run (`nextn`, used for speculation only)
    // are not in the walk that gives the GPU its matrices: they stay whole.
    if let Some(run) = layers_run(&gguf) {
        for t in &mut tensors {
            if block(t.name).is_some_and(|n| n >= run) {
                t.gpu = None;
            }
        }
    }
    tensors.sort_unstable_by_key(|t| t.start);
    let data_start = tensors.first().map_or(have as u64, |t| t.start);
    let end = usize::try_from(data_start)
        .ok()
        .filter(|&n| n <= have)
        .ok_or(Error::HeaderTooLong)?;
    Ok(Header {
        bytes: &buffer[..end],
        file_len,
        tensors,
    })
}

impl<'h> Header<'h> {
    /// The header, and each tensor's CPU and GPU buffers, for [`crate::plan`].
    /// A piece is never empty, so that each has its own address.
    pub fn pieces(&self, out: &mut Vec<Piece<'h>>) {
        let piece = |name, kind, bytes: u64, align| Piece {
            name,
            kind,
            bytes: bytes.max(1),
            align,
            at: 0,
        };
        out.push(piece(
            "gguf header",
            Kind::Header,
            self.bytes.len() as u64,
            CPU_ALIGN,
        ));
        for t in &self.tensors {
            out.push(piece(t.name, Kind::Cpu, t.held_bytes(), CPU_ALIGN));
            if t.gpu.is_some() {
                out.push(piece(t.name, Kind::Gpu, t.gpu_bytes(), PAGE));
            }
        }
    }
}

/// Where the GPU's buffers are made and filled.
pub trait Sink {
    /// The buffers of the matrix at file offset `start`, of layout
    /// `LAYOUTS[layout]`.
    fn alloc(
        &mut self,
        start: u64,
        layout: usize,
        scale_words: usize,
        data_words: usize,
    ) -> Result<(), String>;
    /// Words of the last allocated matrix.
    fn scale(&mut self, at: usize, words: &[u32]);
    fn data(&mut self, at: usize, words: &[u32]);
}

/// The loader's working memory, of any size that holds one group of rows.
#[derive(Debug)]
pub struct Scratch<'s> {
    pub bytes: &'s mut [u8],
    pub words: &'s mut [u32],
}

/// The `.sha256` sidecar's text, if there is one, and what its absence means.
#[derive(Clone, Copy, Debug)]
pub struct Verify<'a> {
    pub sidecar: Option<&'a [u8]>,
    pub policy: IntegrityPolicy,
}

/// The CPU's buffer of one tensor, filled.
#[derive(Clone, Copy, Debug)]
pub struct Held<'b> {
    pub start: u64,
    /// The first row in `data`; 0 for a whole tensor.
    pub first_row: usize,
    pub data: &'b [u8],
}

/// A matrix the GPU holds part of.
#[derive(Clone, Copy, Debug)]
pub struct OnGpu {
    pub start: u64,
    pub fit: Fit,
    /// File bytes of the rows the GPU holds.
    pub bytes: usize,
}

/// Rows that only the GPU has: to be read again if it fails.
#[derive(Clone, Debug)]
pub struct Lost {
    /// Of the tensor, which the rows begin.
    pub start: u64,
    pub len: usize,
    pub(crate) sha256: [u8; 32],
    pub(crate) name: String,
}

impl Lost {
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// A loaded model: the CPU's buffers in file order, the GPU's matrices and the
/// rows only they hold.
#[derive(Debug)]
pub struct Loaded<'b> {
    pub held: Vec<Held<'b>>,
    pub gpu: Vec<OnGpu>,
    pub lost: Vec<Lost>,
    /// The file's digest, and whether a sidecar matched it.
    pub sha256: String,
    pub verified: bool,
}

impl<'b> Loaded<'b> {
    /// The model's view of the file: each tensor in its buffer.
    pub fn gguf(&self, header: &Header<'b>, limits: &Limits) -> Result<Gguf<'b>, GgufError> {
        Gguf::parse_held(
            header.bytes,
            header.file_len,
            limits,
            &mut |_, _, _, start, _| {
                let at = self.held.binary_search_by_key(&start, |h| h.start).ok()?;
                Some((self.held[at].data, self.held[at].first_row))
            },
        )
    }
}

/// The digest the file must have, if the sidecar gives one.
pub(crate) fn expected(verify: Verify<'_>) -> Result<Option<String>, Error> {
    match verify.sidecar {
        Some(text) => model_store::integrity::parse_sidecar(text)
            .map(Some)
            .map_err(|_| Error::Sidecar),
        None if verify.policy == IntegrityPolicy::RequireSidecar => Err(Error::Unverified),
        None => Ok(None),
    }
}

/// Read the whole file. `place` gives the CPU buffer of each tensor, of
/// exactly its [`Tensor::held_bytes`]; an empty one must still have an address
/// of its own.
pub fn load<'b>(
    src: &mut dyn ReadAt,
    header: &Header<'b>,
    place: &mut dyn FnMut(&Tensor<'b>) -> Option<&'b mut [u8]>,
    gpu: &mut dyn Sink,
    scratch: &mut Scratch<'_>,
    verify: Verify<'_>,
) -> Result<Loaded<'b>, Error> {
    let expected = expected(verify)?;
    if scratch.bytes.is_empty() {
        return Err(Error::Scratch(String::new()));
    }
    let mut hash = Sha256::new();
    hash.update(header.bytes);
    let mut at = header.bytes.len() as u64;
    let mut out = Loaded {
        held: Vec::new(),
        gpu: Vec::new(),
        lost: Vec::new(),
        sha256: String::new(),
        verified: expected.is_some(),
    };
    for t in &header.tensors {
        // The padding before it.
        skip(src, &mut hash, at, t.start, scratch.bytes)?;
        at = t.start + t.len;
        let buffer = place(t)
            .filter(|b| b.len() as u64 == t.held_bytes())
            .ok_or_else(|| Error::Place(t.name.into()))?;
        let first_row = match t.gpu {
            None => {
                for (i, chunk) in buffer.chunks_mut(scratch.bytes.len()).enumerate() {
                    let offset = t.start + (i * scratch.bytes.len()) as u64;
                    read(src, offset, chunk)?;
                    hash.update(chunk);
                }
                0
            }
            Some((fit, first, row)) => {
                let l = &LAYOUTS[fit.layout];
                gpu.alloc(t.start, fit.layout, fit.scale_words(), fit.data_words())
                    .map_err(Error::Gpu)?;
                let lost = split(
                    src,
                    t,
                    l,
                    (fit, first, row),
                    buffer,
                    gpu,
                    scratch,
                    &mut hash,
                )?;
                if first > 0 {
                    out.lost.push(Lost {
                        start: t.start,
                        len: first * row,
                        sha256: lost,
                        name: t.name.into(),
                    });
                }
                out.gpu.push(OnGpu {
                    start: t.start,
                    fit,
                    bytes: fit.rows * row,
                });
                first
            }
        };
        out.held.push(Held {
            start: t.start,
            first_row,
            data: buffer,
        });
    }
    skip(src, &mut hash, at, header.file_len, scratch.bytes)?;
    out.sha256 = hex(&hash.finalize());
    match expected {
        Some(expected) if expected != out.sha256 => Err(Error::Checksum {
            expected,
            actual: out.sha256,
        }),
        _ => Ok(out),
    }
}

/// Hash the file's bytes from `from` to `to`.
fn skip(
    src: &mut dyn ReadAt,
    hash: &mut Sha256,
    mut from: u64,
    to: u64,
    buffer: &mut [u8],
) -> Result<(), Error> {
    while from < to {
        let n = (to - from).min(buffer.len() as u64) as usize;
        read(src, from, &mut buffer[..n])?;
        hash.update(&buffer[..n]);
        from += n as u64;
    }
    Ok(())
}

/// One split matrix, a few groups of rows at a time: the GPU's rows converted
/// into its buffers, the CPU's copied to `buffer`. Returns the digest of the
/// rows before `first`, which only the GPU keeps.
#[allow(clippy::too_many_arguments)]
fn split(
    src: &mut dyn ReadAt,
    t: &Tensor<'_>,
    l: &Layout,
    (fit, first, row): (Fit, usize, usize),
    buffer: &mut [u8],
    gpu: &mut dyn Sink,
    scratch: &mut Scratch<'_>,
    hash: &mut Sha256,
) -> Result<[u8; 32], Error> {
    let rows = (t.len / row as u64) as usize;
    let cols_blocks = row / l.ty.row_bytes(l.block).unwrap_or(row).max(1);
    let mut step = scratch.bytes.len() / row / l.r * l.r;
    while step > 0 && layout::converted_words(l, step, cols_blocks) > scratch.words.len() {
        step -= l.r;
    }
    if step == 0 {
        return Err(Error::Scratch(t.name.into()));
    }
    let mut lost = Sha256::new();
    let mut done = 0;
    while done < rows {
        // No step crosses the end of the GPU's rows.
        let end = if done < fit.rows { fit.rows } else { rows };
        let n = step.min(end - done);
        let chunk = &mut scratch.bytes[..n * row];
        read(src, t.start + (done * row) as u64, chunk)?;
        hash.update(chunk);
        if done < first {
            lost.update(&chunk[..(first - done).min(n) * row]);
        }
        // The CPU's rows of this step.
        let from = first.max(done);
        if from < done + n {
            buffer[(from - first) * row..(done + n - first) * row]
                .copy_from_slice(&chunk[(from - done) * row..]);
        }
        if done < fit.rows {
            let out_blocks = n.next_multiple_of(l.r) * cols_blocks;
            let (scale, rest) = scratch.words.split_at_mut(out_blocks);
            let (data, rest) = rest.split_at_mut(out_blocks * l.data_words);
            let plain_blocks = if l.r > 1 { n * cols_blocks } else { 0 };
            let (s, d) = rest.split_at_mut(plain_blocks);
            layout::convert(l, chunk, cols_blocks, (s, d), scale, data)
                .map_err(|_| Error::Gpu("the rows do not convert".into()))?;
            gpu.scale(done * cols_blocks, scale);
            gpu.data(done * cols_blocks * l.data_words, data);
        }
        done += n;
    }
    Ok(lost.finalize())
}

/// Read the rows only the GPU had into buffers the caller gives (on bare
/// metal, each matrix's GPU piece, [`Tensor::gpu_bytes`], which holds them). Either every one
/// is read and matches what was first loaded, or an error names the matrix.
pub fn reread<'p>(
    src: &mut dyn ReadAt,
    lost: &[Lost],
    place: &mut dyn FnMut(&Lost) -> Option<&'p mut [u8]>,
) -> Result<Vec<(u64, &'p [u8])>, Error> {
    let mut out = Vec::new();
    for l in lost {
        let buffer = place(l)
            .filter(|b| b.len() == l.len)
            .ok_or_else(|| Error::Place(l.name.clone()))?;
        read(src, l.start, buffer)?;
        let mut hash = Sha256::new();
        hash.update(buffer);
        if hash.finalize() != l.sha256 {
            return Err(Error::Changed(l.name.clone()));
        }
        out.push((l.start, &*buffer));
    }
    Ok(out)
}
