//! `pipeline::load` against `load::load`: the same bytes in the CPU's and the
//! GPU's buffers on any schedule, and a fault at every step. HOST TESTED only.
//!
//! The real files: `BMLLM_MODELS=<dir> cargo test --release -p split-load
//! --test pipeline -- --ignored --nocapture`.

#[path = "../../gpu-offload/tests/support/models.rs"]
mod models;
#[path = "../../inference-core/tests/support/tq1_fixture.rs"]
#[allow(dead_code)]
mod tq1_fixture;

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use benchmark::sha256::{hex, sha256};
use model_format::Limits;
use model_store::load::IntegrityPolicy;
use model_store::reader::{ReadAt, SliceRead};
use model_store::ModelError;
use platform_api::{InlinePool, WorkerPool};
use split_load::layout::Ternary;
use split_load::load::{self, Error, Header, Loaded, Scratch, Sink, Spec, Verify};
use split_load::pipeline;

// ------------------------------------------------------------------ pools

fn jitter(seed: &AtomicU64) {
    let x = seed.fetch_add(0x9e37_79b9_7f4a_7c15, Ordering::Relaxed);
    let x = (x ^ (x >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    std::thread::sleep(Duration::from_micros((x >> 32) % 300));
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Order {
    /// The default `run_beside`: `here`, then the tasks.
    HereFirst,
    /// Every task before `here`, the last one first.
    HereLast,
    /// `here` and the tasks at once, each after a random wait.
    Together,
}

/// Threads started for each run.
struct Pool {
    threads: usize,
    order: Order,
    seed: AtomicU64,
    /// Tasks now running.
    running: AtomicUsize,
}

impl Pool {
    fn new(threads: usize, order: Order, seed: u64) -> Pool {
        Pool {
            threads,
            order,
            seed: AtomicU64::new(seed),
            running: AtomicUsize::new(0),
        }
    }

    fn task(&self, f: &(dyn Fn(usize) + Sync), i: usize) {
        self.running.fetch_add(1, Ordering::SeqCst);
        if self.order == Order::Together {
            jitter(&self.seed);
        }
        f(i);
        self.running.fetch_sub(1, Ordering::SeqCst);
    }
}

impl WorkerPool for Pool {
    fn workers(&self) -> usize {
        self.threads
    }

    fn run(&self, n: usize, f: &(dyn Fn(usize) + Sync)) {
        self.run_beside(n, f, &mut || {});
    }

    fn run_beside(&self, n: usize, f: &(dyn Fn(usize) + Sync), here: &mut dyn FnMut()) {
        match self.order {
            Order::HereFirst => {
                here();
                (0..n).for_each(|i| self.task(f, i));
            }
            Order::HereLast => {
                (0..n).rev().for_each(|i| self.task(f, i));
                here();
            }
            Order::Together => {
                let next = AtomicUsize::new(0);
                std::thread::scope(|s| {
                    for _ in 1..self.threads.max(2) {
                        s.spawn(|| loop {
                            let i = next.fetch_add(1, Ordering::SeqCst);
                            if i >= n {
                                break;
                            }
                            self.task(f, i);
                        });
                    }
                    jitter(&self.seed);
                    here();
                });
            }
        }
    }
}

// --------------------------------------------------------- storage and GPU

/// The file in memory; fails or waits as told.
struct Disk<'a> {
    bytes: &'a [u8],
    reads: usize,
    fail_at: Option<usize>,
    seed: Option<AtomicU64>,
}

impl<'a> Disk<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Disk {
            bytes,
            reads: 0,
            fail_at: None,
            seed: None,
        }
    }
}

impl ReadAt for Disk<'_> {
    fn size(&mut self) -> Result<u64, ModelError> {
        Ok(self.bytes.len() as u64)
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, ModelError> {
        if let Some(seed) = &self.seed {
            jitter(seed);
        }
        self.reads += 1;
        if self.fail_at == Some(self.reads - 1) {
            return Err(ModelError::BadTensor("injected"));
        }
        SliceRead(self.bytes).read_at(offset, buf)
    }
}

/// The GPU's buffers as plain words.
#[derive(Default, PartialEq, Debug)]
struct Matrix {
    start: u64,
    layout: usize,
    scale: Vec<u32>,
    data: Vec<u32>,
}

#[derive(Default)]
struct Words {
    matrices: Vec<Matrix>,
    fail_alloc: Option<usize>,
}

const UNWRITTEN: u32 = 0xdead_beef;

impl Sink for Words {
    fn alloc(
        &mut self,
        start: u64,
        layout: usize,
        scale_words: usize,
        data_words: usize,
    ) -> Result<(), String> {
        if self.fail_alloc == Some(self.matrices.len()) {
            return Err("injected".into());
        }
        self.matrices.push(Matrix {
            start,
            layout,
            scale: vec![UNWRITTEN; scale_words],
            data: vec![UNWRITTEN; data_words],
        });
        Ok(())
    }
    fn scale(&mut self, at: usize, words: &[u32]) {
        let m = self.matrices.last_mut().unwrap();
        m.scale[at..at + words.len()].copy_from_slice(words);
    }
    fn data(&mut self, at: usize, words: &[u32]) {
        let m = self.matrices.last_mut().unwrap();
        m.data[at..at + words.len()].copy_from_slice(words);
    }
}

// ----------------------------------------------------------------- loading

/// All that a load gives.
#[derive(PartialEq)]
struct Outcome {
    held: Vec<(u64, usize, Vec<u8>)>,
    gpu: Vec<Matrix>,
    /// The GPU's matrices and the digests of the rows only it has.
    tables: String,
    sha256: String,
    verified: bool,
}

fn outcome(loaded: &Loaded<'_>, gpu: Words) -> Outcome {
    Outcome {
        held: loaded
            .held
            .iter()
            .map(|h| (h.start, h.first_row, h.data.to_vec()))
            .collect(),
        gpu: gpu.matrices,
        tables: format!("{:?}{:?}", loaded.gpu, loaded.lost),
        sha256: loaded.sha256.clone(),
        verified: loaded.verified,
    }
}

fn header<'h>(bytes: &[u8], room: &'h mut Vec<u8>, spec: &Spec) -> Header<'h> {
    room.resize(bytes.len().min(32 << 20), 0);
    load::read_header(&mut SliceRead(bytes), room, &Limits::default(), spec).unwrap()
}

#[derive(Clone, Copy)]
struct Size {
    bytes: usize,
    words: usize,
}

const ANY: Verify<'static> = Verify {
    sidecar: None,
    policy: IntegrityPolicy::AllowUnverified,
};

/// Load with `pool`, or the one-core loader without.
fn load_with(
    src: &mut dyn ReadAt,
    header: &Header<'_>,
    gpu: &mut Words,
    size: Size,
    verify: Verify<'_>,
    pool: Option<&dyn WorkerPool>,
) -> Result<Outcome, Error> {
    let mut buffers: Vec<Vec<u8>> = header
        .tensors
        .iter()
        .map(|t| vec![0xa5; t.held_bytes() as usize])
        .collect();
    let mut bytes = vec![0x11; size.bytes];
    let mut words = vec![0x2222_2222; size.words];
    let mut scratch = Scratch {
        bytes: &mut bytes,
        words: &mut words,
    };
    let mut next = buffers.iter_mut();
    let mut place = |_: &_| next.next().map(|b| &mut b[..]);
    let loaded = match pool {
        None => load::load(src, header, &mut place, gpu, &mut scratch, verify),
        Some(pool) => pipeline::load(src, header, &mut place, gpu, &mut scratch, verify, pool),
    }?;
    Ok(outcome(&loaded, std::mem::take(gpu)))
}

fn spec(percent: (u8, u8), ternary: Ternary) -> Spec {
    Spec {
        all_types: true,
        ternary,
        prefill_percent: percent.0,
        decode_percent: percent.1,
        head_percent: 0,
        max_words: 1 << 28,
    }
}

fn specs() -> [Spec; 5] {
    [
        spec((60, 60), Ternary::T2),
        spec((80, 80), Ternary::Tq1),
        spec((100, 100), Ternary::T2),
        spec((65, 35), Ternary::T2),
        spec((100, 1), Ternary::T2),
    ]
}

fn small_models() -> Vec<(&'static str, Vec<u8>)> {
    let ternary = tq1_fixture::Tq1Fixture {
        rotated: true,
        split: true,
        f32_output: false,
    }
    .build();
    vec![("llama", models::mixed_llama()), ("qwen35", ternary)]
}

#[test]
fn every_schedule_gives_the_one_core_loaders_bytes() {
    for (name, mut bytes) in small_models() {
        // Bytes after the last tensor are part of the digest.
        bytes.extend([7; 100]);
        for (which, spec) in specs().iter().enumerate() {
            let mut room = Vec::new();
            let header = header(&bytes, &mut room, spec);
            assert!(header.tensors.iter().any(|t| t.gpu.is_some()), "{name}");
            let digest = hex(&sha256(&bytes));
            let verify = Verify {
                sidecar: Some(digest.as_bytes()),
                policy: IntegrityPolicy::RequireSidecar,
            };
            let big = Size {
                bytes: 1 << 20,
                words: 1 << 20,
            };
            let want = load_with(
                &mut Disk::new(&bytes),
                &header,
                &mut Words::default(),
                big,
                verify,
                None,
            )
            .unwrap();
            assert!(!want.gpu.is_empty() && want.verified);
            // From chunks of one row group or two to the whole file in one.
            let sizes = [
                (24 << 10, 24 << 10),
                (40_000, 90_000),
                (1 << 20, 12 << 10),
                (30_000, 1 << 20),
                (1 << 21, 1 << 21),
            ];
            for (i, (b, w)) in sizes.into_iter().enumerate() {
                let size = Size { bytes: b, words: w };
                for (threads, order) in [
                    (1, Order::HereFirst),
                    (4, Order::HereFirst),
                    (4, Order::HereLast),
                    (4, Order::Together),
                    (8, Order::Together),
                ] {
                    let pool = Pool::new(threads, order, (which * 100 + i) as u64);
                    let mut disk = Disk::new(&bytes);
                    if order == Order::Together {
                        disk.seed = Some(AtomicU64::new(i as u64));
                    }
                    let got = load_with(
                        &mut disk,
                        &header,
                        &mut Words::default(),
                        size,
                        verify,
                        Some(&pool),
                    )
                    .unwrap();
                    assert!(
                        got == want,
                        "{name} spec {which} scratch {b}/{w} {threads} {order:?}"
                    );
                }
            }
            let got = load_with(
                &mut Disk::new(&bytes),
                &header,
                &mut Words::default(),
                big,
                verify,
                Some(&InlinePool),
            )
            .unwrap();
            assert!(got == want, "{name} inline");
        }
    }
}

// ------------------------------------------------------------------ faults

const SMALL: Size = Size {
    bytes: 40_000,
    words: 60_000,
};

#[test]
fn a_read_error_at_any_read_stops_the_load() {
    for (name, bytes) in small_models() {
        let mut room = Vec::new();
        let header = header(&bytes, &mut room, &specs()[0]);
        for order in [Order::HereFirst, Order::HereLast, Order::Together] {
            let pool = Pool::new(4, order, 1);
            let mut disk = Disk::new(&bytes);
            load_with(
                &mut disk,
                &header,
                &mut Words::default(),
                SMALL,
                ANY,
                Some(&pool),
            )
            .unwrap();
            let reads = disk.reads;
            assert!(reads > 3, "{name}: {reads} reads");
            for n in 0..reads {
                let mut disk = Disk::new(&bytes);
                disk.fail_at = Some(n);
                let got = load_with(
                    &mut disk,
                    &header,
                    &mut Words::default(),
                    SMALL,
                    ANY,
                    Some(&pool),
                );
                assert!(matches!(got, Err(Error::Read(_))), "{name} read {n}");
                assert_eq!(disk.reads, n + 1, "{name}: no read after the failed one");
                assert_eq!(pool.running.load(Ordering::SeqCst), 0);
            }
        }
    }
}

#[test]
fn a_gpu_refusal_at_any_matrix_stops_the_load() {
    for (name, bytes) in small_models() {
        let mut room = Vec::new();
        let header = header(&bytes, &mut room, &specs()[0]);
        let matrices = header.tensors.iter().filter(|t| t.gpu.is_some()).count();
        for order in [Order::HereFirst, Order::HereLast, Order::Together] {
            let pool = Pool::new(4, order, 2);
            for n in 0..matrices {
                let mut gpu = Words {
                    fail_alloc: Some(n),
                    ..Words::default()
                };
                let mut disk = Disk::new(&bytes);
                let got = load_with(&mut disk, &header, &mut gpu, SMALL, ANY, Some(&pool));
                assert!(matches!(got, Err(Error::Gpu(_))), "{name} matrix {n}");
                assert_eq!(gpu.matrices.len(), n, "{name}");
                assert_eq!(pool.running.load(Ordering::SeqCst), 0);
            }
        }
    }
}

#[test]
fn a_changed_byte_anywhere_fails_the_checksum() {
    let bytes = models::mixed_llama();
    let digest = hex(&sha256(&bytes));
    let mut room = Vec::new();
    let header = header(&bytes, &mut room, &specs()[0]);
    let start = header.bytes.len();
    let verify = Verify {
        sidecar: Some(digest.as_bytes()),
        policy: IntegrityPolicy::RequireSidecar,
    };
    let pool = Pool::new(4, Order::Together, 3);
    // Every tensor's first and last byte: rows of both sides among them.
    let mut places: Vec<usize> = header
        .tensors
        .iter()
        .flat_map(|t| [t.start as usize, (t.start + t.len) as usize - 1])
        .collect();
    places.extend([start, bytes.len() - 1, bytes.len() / 2]);
    for at in places {
        let mut damaged = bytes.clone();
        damaged[at] ^= 0x10;
        let got = load_with(
            &mut Disk::new(&damaged),
            &header,
            &mut Words::default(),
            SMALL,
            verify,
            Some(&pool),
        );
        assert!(matches!(got, Err(Error::Checksum { .. })), "byte {at}");
    }
}

#[test]
fn refusals_come_before_any_weight_is_read() {
    let bytes = models::mixed_llama();
    let mut room = Vec::new();
    let header = header(&bytes, &mut room, &specs()[0]);
    let pool = InlinePool;
    let refused = |size, verify| {
        let mut disk = Disk::new(&bytes);
        let got = load_with(
            &mut disk,
            &header,
            &mut Words::default(),
            size,
            verify,
            Some(&pool),
        );
        assert_eq!(disk.reads, 0);
        got.map(drop).unwrap_err()
    };
    let none = Size { bytes: 1, words: 9 };
    assert!(matches!(refused(none, ANY), Error::Scratch(_)));
    let few_bytes = Size {
        bytes: 100,
        words: 1 << 20,
    };
    assert!(matches!(refused(few_bytes, ANY), Error::Scratch(_)));
    let few_words = Size {
        bytes: 1 << 20,
        words: 30,
    };
    assert!(matches!(refused(few_words, ANY), Error::Scratch(_)));
    let required = Verify {
        sidecar: None,
        policy: IntegrityPolicy::RequireSidecar,
    };
    assert_eq!(refused(SMALL, required), Error::Unverified);
    let malformed = Verify {
        sidecar: Some(b"not a digest"),
        policy: IntegrityPolicy::RequireSidecar,
    };
    assert_eq!(refused(SMALL, malformed), Error::Sidecar);

    // No buffer, and one of the wrong length, for each tensor in turn.
    for n in 0..header.tensors.len() {
        for wrong in [false, true] {
            let mut buffers: Vec<Vec<u8>> = header
                .tensors
                .iter()
                .map(|t| vec![0; t.held_bytes() as usize + usize::from(wrong)])
                .collect();
            let mut next = buffers.iter_mut().enumerate();
            let (mut b, mut w) = (vec![0; SMALL.bytes], vec![0; SMALL.words]);
            let mut disk = Disk::new(&bytes);
            let got = pipeline::load(
                &mut disk,
                &header,
                &mut |t| {
                    let (i, buffer) = next.next()?;
                    let len = t.held_bytes() as usize;
                    match (i == n, wrong) {
                        (true, false) => None,
                        (true, true) => Some(&mut buffer[..]),
                        _ => Some(&mut buffer[..len]),
                    }
                },
                &mut Words::default(),
                &mut Scratch {
                    bytes: &mut b,
                    words: &mut w,
                },
                ANY,
                &pool,
            );
            assert!(matches!(got, Err(Error::Place(_))), "tensor {n}");
            assert_eq!(disk.reads, 0);
        }
    }
}

#[test]
fn a_file_cut_short_fails_to_read() {
    let bytes = models::mixed_llama();
    let mut room = Vec::new();
    let header = header(&bytes, &mut room, &specs()[0]);
    let pool = Pool::new(3, Order::Together, 4);
    let got = load_with(
        &mut Disk::new(&bytes[..bytes.len() - 1]),
        &header,
        &mut Words::default(),
        SMALL,
        ANY,
        Some(&pool),
    );
    assert!(matches!(got, Err(Error::Read(_))));
}

// -------------------------------------------------------------- real files

/// The file a piece at a time.
struct Real(File);

impl ReadAt for Real {
    fn size(&mut self) -> Result<u64, ModelError> {
        Ok(self.0.metadata().map_or(0, |m| m.len()))
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, ModelError> {
        self.0
            .read_at(buf, offset)
            .map_err(|_| ModelError::BadTensor("read failed"))
    }
}

#[test]
#[ignore = "needs model files; run in release"]
fn real_files_give_the_one_core_loaders_bytes() {
    let repository = format!("{}/../..", env!("CARGO_MANIFEST_DIR"));
    let models = std::env::var("BMLLM_MODELS").unwrap_or(format!("{repository}/models"));
    let trunc =
        std::env::var("BMLLM_LOYAL_TRUNC").unwrap_or(format!("{repository}/target/loyal-trunc"));
    for path in [
        format!("{models}/stories260K-q4_0.gguf"),
        format!("{models}/smollm2-135m-q4_0.gguf"),
        format!("{models}/smollm2-135m-q8_0.gguf"),
        format!("{models}/qwen3.5-0.8b-q4_0.gguf"),
        format!("{models}/tinyllama-1.1b-q4_0.gguf"),
        format!("{trunc}/loyal-6gb-12l.gguf"),
    ] {
        let Ok(file) = File::open(&path) else {
            eprintln!("SKIPPED: {path} is absent");
            continue;
        };
        let mut disk = Real(file);
        let spec = spec((80, 80), Ternary::T2);
        let mut room = vec![0; (32 << 20).min(disk.size().unwrap() as usize)];
        let header = load::read_header(&mut disk, &mut room, &Limits::default(), &spec).unwrap();
        let one = Size {
            bytes: 1 << 20,
            words: 1 << 20,
        };
        let want = load_with(&mut disk, &header, &mut Words::default(), one, ANY, None).unwrap();
        let big = Size {
            bytes: 16 << 20,
            words: 8 << 20,
        };
        for (threads, order) in [(1, Order::HereFirst), (4, Order::Together)] {
            let pool = Pool::new(threads, order, 5);
            let got = load_with(
                &mut disk,
                &header,
                &mut Words::default(),
                big,
                ANY,
                Some(&pool),
            )
            .unwrap();
            assert!(got == want, "{path} {threads} {order:?}");
        }
        eprintln!(
            "{path}: {} matrices on the GPU, same bytes, sha256 {}",
            want.gpu.len(),
            want.sha256
        );
    }
}
