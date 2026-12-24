//! [`crate::load::load`] on several cores: the next chunk of the file is read
//! while other cores hash and convert the last one. Same checks, same bytes in
//! the same buffers. `docs/phase27/LOADING.md`.
//!
//! The file is cut into chunks, each one read. A chunk goes through three
//! stages, one a round:
//!
//! 1. read into one of two byte buffers, on the calling core;
//! 2. hashed, converted into one of two word buffers, and copied to the CPU's
//!    buffers, as tasks for the pool;
//! 3. stored in the GPU's buffers, on the calling core, before its next read.
//!
//! A round ends when all of it is done, so no buffer is in use between rounds
//! or after an error. The file's digest is one task a round and the digests of
//! the GPU-only rows another, each chunk after the one before.

use alloc::vec;
use alloc::vec::Vec;
use core::ops::Range;
use core::sync::atomic::{AtomicBool, Ordering};

use benchmark::sha256::{hex, Sha256};
use model_store::reader::ReadAt;
use platform_api::WorkerPool;
use spin_mutex::Mutex;

use crate::layout::{self, Fit, Layout, LAYOUTS};
use crate::load::{self, Error, Header, Held, Loaded, Lost, OnGpu, Scratch, Sink, Tensor, Verify};

/// The most conversion and copy tasks a chunk is cut into, for each worker.
/// More than one, so that a core that is done takes over from a slow one.
const TASKS_PER_WORKER: usize = 4;

/// What of one tensor a chunk holds: a run of bytes, or of whole rows.
struct Part {
    tensor: usize,
    /// Bytes into the chunk, and length.
    at: usize,
    len: usize,
    /// The first byte of the tensor, or the first row.
    from: usize,
    /// Rows of the GPU's part, from `from`, that this chunk converts.
    converted: usize,
}

struct Chunk {
    /// Where it is in the file.
    at: u64,
    len: usize,
    parts: Range<usize>,
}

/// The shape of one split matrix.
#[derive(Clone, Copy)]
struct Shape {
    l: &'static Layout,
    fit: Fit,
    first: usize,
    row: usize,
    per_row: usize,
}

impl Shape {
    fn of(t: &Tensor<'_>) -> Option<Shape> {
        let (fit, first, row) = t.gpu?;
        let l = &LAYOUTS[fit.layout];
        Some(Shape {
            l,
            fit,
            first,
            row,
            per_row: row / l.ty.row_bytes(l.block).unwrap_or(row).max(1),
        })
    }

    /// Blocks of the GPU buffers that `rows` rows from a group's start fill.
    fn blocks(&self, rows: usize) -> usize {
        rows.next_multiple_of(self.l.r) * self.per_row
    }

    /// Words of the scale and data of one block.
    fn block_words(&self) -> usize {
        1 + self.l.data_words
    }
}

/// Cuts the file after its header into chunks of at most `bytes` bytes, each
/// converting to at most `words` words.
struct Cut {
    bytes: usize,
    words: usize,
    chunks: Vec<Chunk>,
    parts: Vec<Part>,
    /// The chunk being filled.
    at: u64,
    used: usize,
    filled: usize,
    first_part: usize,
}

impl Cut {
    fn close(&mut self) {
        if self.used == 0 {
            return;
        }
        self.chunks.push(Chunk {
            at: self.at,
            len: self.used,
            parts: self.first_part..self.parts.len(),
        });
        self.at += self.used as u64;
        self.used = 0;
        self.filled = 0;
        self.first_part = self.parts.len();
    }

    /// `len` bytes that can be cut anywhere: a tensor the CPU holds whole, or
    /// padding (`tensor` is none).
    fn bytes(&mut self, tensor: Option<usize>, len: u64) {
        let mut done = 0;
        while done < len {
            let n = (len - done).min((self.bytes - self.used) as u64) as usize;
            if n == 0 {
                self.close();
                continue;
            }
            if let Some(tensor) = tensor {
                self.parts.push(Part {
                    tensor,
                    at: self.used,
                    len: n,
                    from: done as usize,
                    converted: 0,
                });
            }
            self.used += n;
            done += n as u64;
        }
    }

    /// The rows of a split matrix. The GPU's are cut between its row groups,
    /// and no step crosses their end.
    fn rows(&mut self, tensor: usize, t: &Tensor<'_>, s: Shape) -> Result<(), Error> {
        let rows = (t.len / s.row as u64) as usize;
        let mut done = 0;
        while done < rows {
            let gpu = done < s.fit.rows;
            let (end, group) = if gpu { (s.fit.rows, s.l.r) } else { (rows, 1) };
            let mut room = (self.bytes - self.used) / s.row;
            if gpu {
                let groups = (self.words - self.filled) / s.blocks(1) / s.block_words();
                room = room.min(groups * s.l.r);
            }
            let n = if room >= end - done {
                end - done
            } else {
                room / group * group
            };
            if n == 0 {
                if self.used == 0 {
                    return Err(Error::Scratch(t.name.into()));
                }
                self.close();
                continue;
            }
            let len = n * s.row;
            if gpu {
                self.filled += s.blocks(n) * s.block_words();
            }
            // One part a tensor in a chunk.
            match self.parts[self.first_part..].last_mut() {
                Some(p) if p.tensor == tensor => {
                    p.len += len;
                    p.converted += if gpu { n } else { 0 };
                }
                _ => self.parts.push(Part {
                    tensor,
                    at: self.used,
                    len,
                    from: done,
                    converted: if gpu { n } else { 0 },
                }),
            }
            self.used += len;
            done += n;
        }
        Ok(())
    }
}

fn cut(header: &Header<'_>, bytes: usize, words: usize) -> Result<(Vec<Chunk>, Vec<Part>), Error> {
    let mut c = Cut {
        bytes,
        words,
        chunks: Vec::new(),
        parts: Vec::new(),
        at: header.bytes.len() as u64,
        used: 0,
        filled: 0,
        first_part: 0,
    };
    let mut at = c.at;
    for (i, t) in header.tensors.iter().enumerate() {
        c.bytes(None, t.start.saturating_sub(at));
        at = t.start + t.len;
        match Shape::of(t) {
            Some(s) => c.rows(i, t, s)?,
            None => c.bytes(Some(i), t.len),
        }
    }
    c.bytes(None, header.file_len.saturating_sub(at));
    c.close();
    Ok((c.chunks, c.parts))
}

/// One task of a round.
enum Job<'a> {
    /// The file's digest.
    File(&'a mut Sha256, &'a [u8]),
    /// The digests of the rows only the GPU will have, one a tensor.
    Lost(&'a mut [Sha256], Vec<(usize, &'a [u8])>),
    Copy(&'a mut [u8], &'a [u8]),
    Convert {
        shape: Shape,
        file: &'a [u8],
        plain: (&'a mut [u32], &'a mut [u32]),
        scale: &'a mut [u32],
        data: &'a mut [u32],
    },
}

impl Job<'_> {
    /// False if the rows do not convert.
    fn run(self) -> bool {
        match self {
            Job::File(hash, bytes) => hash.update(bytes),
            Job::Lost(hashes, rows) => {
                for (tensor, bytes) in rows {
                    hashes[tensor].update(bytes);
                }
            }
            Job::Copy(to, from) => to.copy_from_slice(from),
            Job::Convert {
                shape,
                file,
                plain,
                scale,
                data,
            } => return layout::convert(shape.l, file, shape.per_row, plain, scale, data).is_ok(),
        }
        true
    }
}

fn take<'a>(from: &mut &'a mut [u32], n: usize) -> &'a mut [u32] {
    let (head, tail) = core::mem::take(from).split_at_mut(n);
    *from = tail;
    head
}

/// The buffers one chunk's tasks use.
struct Work<'a, 'b> {
    chunk: &'a [u8],
    parts: &'a [Part],
    tensors: &'a [Tensor<'a>],
    cpu: &'a mut [&'b mut [u8]],
    words: &'a mut [u32],
    plain: &'a mut [u32],
    file: &'a mut Sha256,
    lost: &'a mut [Sha256],
}

impl<'a> Work<'a, '_> {
    /// The chunk's tasks, conversions cut into runs of about `piece` bytes.
    fn jobs(self, piece: usize) -> Vec<Mutex<Option<Job<'a>>>> {
        let Work {
            chunk,
            parts,
            tensors,
            cpu,
            mut words,
            mut plain,
            file,
            lost,
        } = self;
        let mut jobs = vec![Job::File(file, chunk)];
        let mut rows_lost = Vec::new();
        let mut cpu = cpu.iter_mut().enumerate();
        for p in parts {
            let bytes = &chunk[p.at..p.at + p.len];
            let Some((_, to)) = cpu.find(|(i, _)| *i == p.tensor) else {
                continue;
            };
            let Some(s) = Shape::of(&tensors[p.tensor]) else {
                jobs.push(Job::Copy(&mut to[p.from..p.from + p.len], bytes));
                continue;
            };
            let end = p.from + p.len / s.row;
            if p.from < s.first {
                rows_lost.push((p.tensor, &bytes[..(s.first.min(end) - p.from) * s.row]));
            }
            if end > s.first {
                let from = s.first.max(p.from);
                jobs.push(Job::Copy(
                    &mut to[(from - s.first) * s.row..(end - s.first) * s.row],
                    &bytes[(from - p.from) * s.row..],
                ));
            }
            if p.converted == 0 {
                continue;
            }
            let blocks = s.blocks(p.converted);
            let mut scale = take(&mut words, blocks);
            let mut data = take(&mut words, blocks * s.l.data_words);
            let step = (piece / s.row).next_multiple_of(s.l.r).max(s.l.r);
            let mut done = 0;
            while done < p.converted {
                let n = step.min(p.converted - done);
                let out = s.blocks(n);
                let held = if s.l.r > 1 { n * s.per_row } else { 0 };
                jobs.push(Job::Convert {
                    shape: s,
                    file: &bytes[done * s.row..(done + n) * s.row],
                    plain: (
                        take(&mut plain, held),
                        take(&mut plain, held * s.l.data_words),
                    ),
                    scale: take(&mut scale, out),
                    data: take(&mut data, out * s.l.data_words),
                });
                done += n;
            }
        }
        if !rows_lost.is_empty() {
            // Early in the queue: each is one chain that nothing can help with.
            jobs.insert(1, Job::Lost(lost, rows_lost));
        }
        jobs.into_iter().map(|j| Mutex::new(Some(j))).collect()
    }
}

/// Puts a converted chunk into the GPU's buffers, making those of a matrix
/// that begins in it.
fn store(
    gpu: &mut dyn Sink,
    parts: &[Part],
    tensors: &[Tensor<'_>],
    mut words: &[u32],
) -> Result<(), Error> {
    for p in parts {
        let t = &tensors[p.tensor];
        let Some(s) = Shape::of(t) else {
            continue;
        };
        if p.converted == 0 {
            continue;
        }
        if p.from == 0 {
            gpu.alloc(
                t.start,
                s.fit.layout,
                s.fit.scale_words(),
                s.fit.data_words(),
            )
            .map_err(Error::Gpu)?;
        }
        let blocks = s.blocks(p.converted);
        let (scale, rest) = words.split_at(blocks);
        let (data, rest) = rest.split_at(blocks * s.l.data_words);
        words = rest;
        gpu.scale(p.from * s.per_row, scale);
        gpu.data(p.from * s.per_row * s.l.data_words, data);
    }
    Ok(())
}

/// [`crate::load::load`] with the pool's other cores hashing and converting
/// while the calling core reads. `src` and `gpu` are used on the calling core
/// only. With one worker the same steps run one after the other.
///
/// Half of `scratch.bytes` is the most one read asks for. A third of
/// `scratch.words` holds what one read converts to, so as many words as half
/// the bytes are enough, and more are not used. Both must hold one group of
/// rows of every matrix.
///
/// The CPU buffers are all asked for before the first read.
pub fn load<'b>(
    src: &mut dyn ReadAt,
    header: &Header<'b>,
    place: &mut dyn FnMut(&Tensor<'b>) -> Option<&'b mut [u8]>,
    gpu: &mut dyn Sink,
    scratch: &mut Scratch<'_>,
    verify: Verify<'_>,
    pool: &dyn WorkerPool,
) -> Result<Loaded<'b>, Error> {
    let expected = load::expected(verify)?;
    let half = scratch.bytes.len() / 2;
    let third = scratch.words.len() / 3;
    if half == 0 || third == 0 {
        return Err(Error::Scratch(Default::default()));
    }
    let (chunks, parts) = cut(header, half, third)?;
    let mut cpu = Vec::with_capacity(header.tensors.len());
    for t in &header.tensors {
        cpu.push(
            place(t)
                .filter(|b| b.len() as u64 == t.held_bytes())
                .ok_or_else(|| Error::Place(t.name.into()))?,
        );
    }
    let workers = pool.workers().max(1);
    let piece = half / (workers * TASKS_PER_WORKER);

    let (bytes_a, bytes_b) = scratch.bytes.split_at_mut(half);
    let mut bytes = [bytes_a, &mut bytes_b[..half]];
    let (words_a, rest) = scratch.words.split_at_mut(third);
    let (words_b, rest) = rest.split_at_mut(third);
    let mut words = [words_a, words_b];
    let plain = &mut rest[..third];

    let mut file = Sha256::new();
    file.update(header.bytes);
    let mut lost = vec![Sha256::new(); header.tensors.len()];
    let failed = AtomicBool::new(false);

    // Round `k` reads chunk `k`, works on `k - 1` and stores `k - 2`.
    for k in 0..chunks.len() + 2 {
        let [a, b] = &mut bytes;
        let (reading, working): (&mut [u8], &[u8]) = if k % 2 == 0 { (a, b) } else { (b, a) };
        let [a, b] = &mut words;
        // Chunk `k - 1` is converted into the other buffer than `k - 2` is in.
        let (stored, converted): (&[u32], &mut [u32]) = if k % 2 == 0 { (a, b) } else { (b, a) };
        let work = k.checked_sub(1).and_then(|i| chunks.get(i));
        let jobs = work.map_or_else(Vec::new, |c| {
            Work {
                chunk: &working[..c.len],
                parts: &parts[c.parts.clone()],
                tensors: &header.tensors,
                cpu: &mut cpu,
                words: converted,
                plain: &mut *plain,
                file: &mut file,
                lost: &mut lost,
            }
            .jobs(piece)
        });
        let mut outcome = Ok(());
        let mut here = || {
            if let Some(c) = k.checked_sub(2).and_then(|i| chunks.get(i)) {
                outcome = store(gpu, &parts[c.parts.clone()], &header.tensors, stored);
            }
            if let (Ok(()), Some(c)) = (&outcome, chunks.get(k)) {
                outcome = load::read(src, c.at, &mut reading[..c.len]);
            }
        };
        pool.run_beside(
            jobs.len(),
            &|i| {
                let job = jobs.get(i).and_then(|j| j.lock().take());
                if job.is_some_and(|j| !j.run()) {
                    failed.store(true, Ordering::Relaxed);
                }
            },
            &mut here,
        );
        outcome?;
        if failed.load(Ordering::Relaxed) {
            return Err(Error::Gpu("the rows do not convert".into()));
        }
    }

    let sha256 = hex(&file.finalize());
    let mut out = Loaded {
        held: Vec::new(),
        gpu: Vec::new(),
        lost: Vec::new(),
        sha256,
        verified: expected.is_some(),
    };
    for ((t, data), lost) in header.tensors.iter().zip(cpu).zip(lost) {
        let mut first_row = 0;
        if let Some((fit, first, row)) = t.gpu {
            first_row = first;
            if first > 0 {
                out.lost.push(Lost {
                    start: t.start,
                    len: first * row,
                    sha256: lost.finalize(),
                    name: t.name.into(),
                });
            }
            out.gpu.push(OnGpu {
                start: t.start,
                fit,
                bytes: fit.rows * row,
            });
        }
        out.held.push(Held {
            start: t.start,
            first_row,
            data,
        });
    }
    match expected {
        Some(expected) if expected != out.sha256 => Err(Error::Checksum {
            expected,
            actual: out.sha256,
        }),
        _ => Ok(out),
    }
}
