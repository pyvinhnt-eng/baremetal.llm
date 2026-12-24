//! Times of the load's steps on this computer. The figures are not the
//! phone's; `docs/phase27/LOADING.md` says how they are used.
//!
//! `LOYAL_GGUF=<full file> LOYAL_TRUNC=<12-layer file> cargo test --release
//! -p split-load --test measure -- --ignored --nocapture`

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use benchmark::sha256::Sha256;
use model_format::Limits;
use model_store::load::IntegrityPolicy;
use model_store::reader::ReadAt;
use model_store::ModelError;
use platform_api::{InlinePool, WorkerPool};
use split_load::layout::{self, Ternary, LAYOUTS};
use split_load::load::{self, Scratch, Sink, Spec, Verify};
use split_load::pipeline;

/// Bare-metal reading speed: 6,163,839,520 bytes in 35.1 s.
const PHONE_READ: f64 = 176e6;

/// The caller and `.0 - 1` threads.
struct Threads(usize);

impl WorkerPool for Threads {
    fn workers(&self) -> usize {
        self.0
    }
    fn run(&self, n: usize, f: &(dyn Fn(usize) + Sync)) {
        self.run_beside(n, f, &mut || {});
    }
    fn run_beside(&self, n: usize, f: &(dyn Fn(usize) + Sync), here: &mut dyn FnMut()) {
        let next = AtomicUsize::new(0);
        let work = || loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= n {
                break;
            }
            f(i);
        };
        std::thread::scope(|s| {
            for _ in 1..self.0 {
                s.spawn(work);
            }
            here();
            work();
        });
    }
}

/// The file, no faster than `rate` bytes a second if one is given. The wait
/// spins, as the phone's storage driver does.
struct Disk {
    file: File,
    rate: Option<f64>,
}

impl ReadAt for Disk {
    fn size(&mut self) -> Result<u64, ModelError> {
        Ok(self.file.metadata().map_or(0, |m| m.len()))
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, ModelError> {
        let start = Instant::now();
        let n = self
            .file
            .read_at(buf, offset)
            .map_err(|_| ModelError::BadTensor("read failed"))?;
        if let Some(rate) = self.rate {
            while start.elapsed() < Duration::from_secs_f64(n as f64 / rate) {
                std::hint::spin_loop();
            }
        }
        Ok(n)
    }
}

#[derive(Default)]
struct Words(Vec<(Vec<u32>, Vec<u32>)>);

impl Sink for Words {
    fn alloc(&mut self, _: u64, _: usize, scale: usize, data: usize) -> Result<(), String> {
        self.0.push((vec![0; scale], vec![0; data]));
        Ok(())
    }
    fn scale(&mut self, at: usize, words: &[u32]) {
        self.0.last_mut().unwrap().0[at..at + words.len()].copy_from_slice(words);
    }
    fn data(&mut self, at: usize, words: &[u32]) {
        self.0.last_mut().unwrap().1[at..at + words.len()].copy_from_slice(words);
    }
}

fn spec() -> Spec {
    Spec {
        all_types: false,
        ternary: Ternary::T2,
        prefill_percent: 80,
        decode_percent: 80,
        head_percent: 0,
        max_words: 1 << 28,
    }
}

fn mb_s(bytes: usize, start: Instant) -> f64 {
    bytes as f64 / start.elapsed().as_secs_f64() / 1e6
}

#[test]
#[ignore = "a measurement; run in release"]
fn single_steps() {
    const PIECE: usize = 8 << 20;
    const ROUNDS: usize = 32;
    let file: Vec<u8> = (0..PIECE).map(|i| (i * 167 % 243) as u8).collect();

    let mut hash = Sha256::new();
    let start = Instant::now();
    for _ in 0..ROUNDS {
        hash.update(&file);
    }
    println!("sha256: {:.0} MB/s", mb_s(PIECE * ROUNDS, start));
    std::hint::black_box(hash.finalize());

    // `TQ1_0` rows of 2560 weights to `t2`, four rows interleaved.
    let l = &LAYOUTS[3];
    let per_row = 10;
    let row = l.ty.row_bytes(per_row * l.block).unwrap();
    let rows = PIECE / row / 4 * 4;
    let blocks = rows * per_row;
    let mut out = vec![0; blocks * 17];
    let mut plain = vec![0; blocks * 17];
    let (scale, data) = out.split_at_mut(blocks);
    let (s, d) = plain.split_at_mut(blocks);
    let start = Instant::now();
    for _ in 0..ROUNDS {
        layout::convert(l, &file[..rows * row], per_row, (s, d), scale, data).unwrap();
    }
    println!("t2: {:.0} MB/s of file", mb_s(rows * row * ROUNDS, start));
    std::hint::black_box(&out);

    let mut to = vec![0; PIECE];
    let start = Instant::now();
    for _ in 0..ROUNDS {
        to.copy_from_slice(std::hint::black_box(&file));
        std::hint::black_box(&mut to);
    }
    println!("copy: {:.0} MB/s", mb_s(PIECE * ROUNDS, start));
}

/// What of the full file each step has to handle.
#[test]
#[ignore = "needs the full Loyal file in LOYAL_GGUF"]
fn the_bytes_of_full_loyal() {
    let Some(path) = std::env::var_os("LOYAL_GGUF") else {
        eprintln!("SKIPPED: LOYAL_GGUF is not set");
        return;
    };
    let mut disk = Disk {
        file: File::open(path).unwrap(),
        rate: None,
    };
    let mut room = vec![0; 32 << 20];
    let header = load::read_header(&mut disk, &mut room, &Limits::default(), &spec()).unwrap();
    let (mut converted, mut words, mut lost, mut cpu) = (0, 0, 0, 0);
    for t in &header.tensors {
        cpu += t.held_bytes();
        if let Some((fit, first, row)) = t.gpu {
            converted += (fit.rows * row) as u64;
            words += (fit.scale_words() + fit.data_words()) as u64 * 4;
            lost += (first * row) as u64;
        }
    }
    println!(
        "file {} converted {converted} gpu_words {words} gpu_only_digest {lost} cpu_copy {cpu}",
        header.file_len
    );
}

#[test]
#[ignore = "needs the 12-layer Loyal file in LOYAL_TRUNC"]
fn the_load_of_the_12_layer_file() {
    let Some(path) = std::env::var_os("LOYAL_TRUNC") else {
        eprintln!("SKIPPED: LOYAL_TRUNC is not set");
        return;
    };
    for rate in [None, Some(PHONE_READ)] {
        for (name, threads) in [("today", 0), ("new", 1), ("new", 2), ("new", 4)] {
            let mut disk = Disk {
                file: File::open(&path).unwrap(),
                rate,
            };
            let size = disk.size().unwrap();
            let mut room = vec![0; 32 << 20];
            let header =
                load::read_header(&mut disk, &mut room, &Limits::default(), &spec()).unwrap();
            let mut buffers: Vec<Vec<u8>> = header
                .tensors
                .iter()
                .map(|t| vec![1; t.held_bytes() as usize])
                .collect();
            let (bytes, words) = if threads == 0 {
                (1 << 20, 1 << 20)
            } else {
                (16 << 20, 8 << 20)
            };
            let (mut bytes, mut words) = (vec![1; bytes], vec![1; words]);
            let mut scratch = Scratch {
                bytes: &mut bytes,
                words: &mut words,
            };
            let mut gpu = Words::default();
            let mut next = buffers.iter_mut();
            let mut place = |_: &_| next.next().map(|b| &mut b[..]);
            let verify = Verify {
                sidecar: None,
                policy: IntegrityPolicy::AllowUnverified,
            };
            let pool: &dyn WorkerPool = match threads {
                0 | 1 => &InlinePool,
                n => &Threads(n),
            };
            let start = Instant::now();
            if threads == 0 {
                load::load(
                    &mut disk,
                    &header,
                    &mut place,
                    &mut gpu,
                    &mut scratch,
                    verify,
                )
                .map(drop)
                .unwrap();
            } else {
                pipeline::load(
                    &mut disk,
                    &header,
                    &mut place,
                    &mut gpu,
                    &mut scratch,
                    verify,
                    pool,
                )
                .map(drop)
                .unwrap();
            }
            println!(
                "{name} workers={} read={} : {:.2} s ({:.0} MB/s), reading alone {:.2} s",
                threads.max(1),
                rate.map_or("page cache".into(), |r| format!("{:.0} MB/s", r / 1e6)),
                start.elapsed().as_secs_f64(),
                mb_s(size as usize, start),
                rate.map_or(0.0, |r| size as f64 / r),
            );
        }
    }
}
