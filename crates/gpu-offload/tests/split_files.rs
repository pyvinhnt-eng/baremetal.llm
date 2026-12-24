//! The split load on real files: byte-equal GPU buffers, the same tokens, the
//! peak heap against the plan, and the plan for full Loyal. HOST TESTED only.
//!
//! `cargo test --release -p gpu-offload --test split_files -- --ignored
//! --nocapture --test-threads=1`. The files are read where they are; a missing
//! one is skipped. `LOYAL_GGUF` names the full Loyal file for the plan.

#[path = "support/split.rs"]
#[allow(dead_code)]
mod helpers;
#[path = "support/sim.rs"]
#[allow(dead_code)]
mod sim;

use std::fs::File;
use std::os::unix::fs::FileExt;

use benchmark::alloc_counter::CountingAlloc;
use gpu_offload::{Config, GpuBackend, Loads, Ternary};
use helpers::{config, cpu, generate, spec, split, Buffers, ANY};
use inference_core::{KvType, Model, Session, SessionOptions};
use model_format::{Gguf, Limits};
use model_store::reader::ReadAt;
use model_store::ModelError;
use sim::{Fault, Sim};
use split_load::load;
use split_load::plan::{place, Extent, Kind, Piece};

#[global_allocator]
static HEAP: CountingAlloc<std::alloc::System> = CountingAlloc::new(std::alloc::System);

const MIB: f64 = (1 << 20) as f64;

/// The file a piece at a time, as storage gives it.
struct Disk(File);

impl ReadAt for Disk {
    fn size(&mut self) -> Result<u64, ModelError> {
        Ok(self.0.metadata().map_or(0, |m| m.len()))
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, ModelError> {
        self.0
            .read_at(buf, offset)
            .map_err(|_| ModelError::BadTensor("read failed"))
    }
}

fn repository(path: &str) -> String {
    format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))
}

/// Limits that hold Loyal's and the test models' headers.
const HEADER_ROOM: usize = 32 << 20;
/// Bytes of scratch, and words.
const SCRATCH: usize = 1 << 20;

#[test]
#[ignore = "needs model files; run in release"]
fn real_files_load_split_with_the_same_buffers_tokens_and_planned_memory() {
    for name in [
        "models/stories260K-q4_0.gguf",
        "models/smollm2-135m-q4_0.gguf",
        "models/smollm2-135m-q8_0.gguf",
        "models/qwen3.5-0.8b-q4_0.gguf",
        "models/tinyllama-1.1b-q4_0.gguf",
        "target/loyal-trunc/loyal-6gb-12l.gguf",
    ] {
        let Ok(file) = File::open(repository(name)) else {
            eprintln!("SKIPPED: {name} is absent");
            continue;
        };
        one(name, Disk(file), 0);
        // Loyal's output head is `Q3_K`: the same with a share of it on the GPU.
        if name.contains("loyal") {
            for head in [37, 100] {
                one(name, Disk(File::open(repository(name)).unwrap()), head);
            }
        }
    }
}

fn one(name: &str, mut disk: Disk, head: u8) {
    let cpu = cpu();
    let limits = Limits::default();
    let c = || Config {
        head_percent: head,
        ..config(60, Ternary::T2, Loads::TexelBatches)
    };
    let before = HEAP.live_bytes();
    HEAP.reset_peak();
    let mut header_buffer = vec![0; HEADER_ROOM.min(disk.size().unwrap() as usize)];
    let header = load::read_header(&mut disk, &mut header_buffer, &limits, &spec(&c())).unwrap();
    let mut pieces = Vec::new();
    header.pieces(&mut pieces);
    let header_room = header.bytes.len() as u64;
    let planned: u64 = pieces.iter().map(|p| p.bytes).sum();
    let mut buffers = Buffers::new(&header);
    let gpu = GpuBackend::new(&*cpu, Sim::new(Fault::None), c()).unwrap();
    let (loaded, made) = split(&mut disk, &header, &mut buffers, &gpu, SCRATCH, ANY).unwrap();
    // The test's header buffer is larger than the header; the plan has the
    // header's own size. Scratch is `SCRATCH` bytes and as many words.
    let extra = HEADER_ROOM.min(disk.size().unwrap() as usize) as u64 - header_room;
    let peak = HEAP.peak_bytes() - before - extra;
    let allowed = planned + 5 * SCRATCH as u64;
    eprintln!(
        "{name}: file {:.1} MiB; plan {:.1} MiB (cpu {:.1}, gpu {:.1}); peak heap of the load \
         {:.1} MiB, {:.1} over the plan, of which scratch {:.1}",
        disk.size().unwrap() as f64 / MIB,
        planned as f64 / MIB,
        sum(&pieces, Kind::Cpu) as f64 / MIB,
        sum(&pieces, Kind::Gpu) as f64 / MIB,
        peak as f64 / MIB,
        (peak as f64 - planned as f64) / MIB,
        (5 * SCRATCH) as f64 / MIB,
    );
    // The loader's own tables and the simulator's page of buffers.
    assert!(
        peak <= allowed + (8 << 20),
        "peak {peak}, planned {planned}"
    );

    // The GPU buffers are those `upload` makes of the whole file.
    let mut whole_bytes = vec![0; disk.size().unwrap() as usize];
    disk.0.read_exact_at(&mut whole_bytes, 0).unwrap();
    let whole = Gguf::parse(&whole_bytes, &limits).unwrap();
    let reference = GpuBackend::new(&*cpu, Sim::new(Fault::None), c()).unwrap();
    for t in &header.tensors {
        if t.gpu.is_some() {
            assert!(reference.upload(&whole.tensor(t.name).unwrap().as_matrix().unwrap()));
        }
    }
    reference.with_device(|r| {
        gpu.with_device(|g| assert!(r.contents() == g.contents(), "{name}: buffers differ"));
    });
    let matrix_words: usize = reference.with_device(|d| d.contents().iter().map(Vec::len).sum());
    drop(reference);

    let want = {
        let model = Model::load(&whole).unwrap();
        generate(&model, &*cpu)
    };
    drop(whole);
    drop(whole_bytes);

    let gguf = loaded.gguf(&header, &limits).unwrap();
    let model = Model::load(&gguf).unwrap();
    let matrices = helpers::matrices(&model);
    let lost = loaded.lost.iter().map(|l| l.len).sum::<usize>();
    gpu.adopt(
        &matrices.iter().collect::<Vec<_>>(),
        made,
        &loaded,
        Some(Box::new(|| Err("not in this test".into()))),
        Box::new(|f| panic!("{}", f.why)),
    )
    .unwrap();
    model.for_each_shared_input(&mut |mats| gpu.share_input(mats));
    assert_eq!(generate(&model, &gpu), want, "{name}");
    assert!(!gpu.is_off() && gpu.stats().gpu_calls > 0, "{name}");
    let words: usize = gpu.with_device(|d| d.contents().iter().map(Vec::len).sum());
    eprintln!(
        "{name}, head share {head}: buffers byte-equal, tokens equal; {} matrices on the GPU, {:.1} MiB only there; \
         working buffers {:.1} MiB",
        loaded.gpu.len(),
        lost as f64 / MIB,
        (words - matrix_words) as f64 * 4.0 / MIB,
    );
    gpu.release();
}

fn sum(pieces: &[Piece<'_>], kind: Kind) -> u64 {
    pieces
        .iter()
        .filter(|p| p.kind == kind)
        .map(|p| p.bytes)
        .sum()
}

/// The free heap extents after boot, from
/// `benchmarks/results/alioth-baremetal/phase24-hardware/2026-12-22/loyal-1.log`.
const EXTENTS: [(u64, u64); 12] = [
    (0x8089_4000, 0xc000),
    (0x808a_8000, 0x58000),
    (0x85e0_0000, 0x40_0000),
    (0x8681_c000, 0xe_4000),
    (0x9270_0000, 0x8a4_a000),
    (0x9b14_c000, 0xeb_4000),
    (0x9e40_0000, 0x1c8_0000),
    (0xa17b_5b00, 0xe64_9500),
    (0xafec_d1b3, 0x13_2e4d),
    (0xb140_0000, 0xa70_0000),
    (0xc000_0000, 0x1_c000_0000),
    (0, 0),
];

/// GPU working buffers allowed for, the loader's scratch, and the bare-metal
/// kernel's reserve.
const WORKING: u64 = 64 << 20;
const RESERVE: u64 = 64 << 20;
/// Model copies and tokenizer (`docs/phase26/LOYAL-MEMORY.md`).
const COPIES: u64 = 10_687_882;
const TOKENIZER: u64 = 17_141_878;

#[test]
#[ignore = "needs the full Loyal file in LOYAL_GGUF"]
fn the_plan_for_full_loyal() {
    let Some(path) = std::env::var_os("LOYAL_GGUF") else {
        eprintln!("SKIPPED: LOYAL_GGUF is not set");
        return;
    };
    let mut disk = Disk(File::open(path).unwrap());
    let limits = Limits::default();
    let mut header_buffer = vec![0; HEADER_ROOM];
    let c = config(60, Ternary::T2, Loads::TexelBatches);
    let header = load::read_header(&mut disk, &mut header_buffer, &limits, &spec(&c)).unwrap();

    // A model of zeros, only to ask what a session takes. Untouched pages.
    let zeros = vec![0u8; header.file_len as usize];
    let gguf = Gguf::parse_held(
        header.bytes,
        header.file_len,
        &limits,
        &mut |_, _, _, s, e| Some((&zeros[s as usize..e as usize], 0)),
    )
    .unwrap();
    let model = Model::load(&gguf).unwrap();
    let sessions: Vec<(usize, u64)> = [512, 2048, 8192]
        .map(|context_len| {
            let opts = SessionOptions {
                kv_type: KvType::F32,
                context_len,
                max_bytes: u64::MAX,
            };
            // The bare-metal kernel's `Session::new`.
            let plan = Session::plan(&model, &opts).unwrap();
            (context_len, plan.total_bytes())
        })
        .to_vec();

    for ternary in [Ternary::T2, Ternary::Tq1] {
        for percent in [60, 50, 65, 40] {
            let c = config(percent, ternary, Loads::TexelBatches);
            let mut buffer = vec![0; HEADER_ROOM];
            let header = load::read_header(&mut disk, &mut buffer, &limits, &spec(&c)).unwrap();
            for &(context, session) in &sessions {
                let mut pieces = Vec::new();
                header.pieces(&mut pieces);
                let (cpu, gpu) = (sum(&pieces, Kind::Cpu), sum(&pieces, Kind::Gpu));
                for (name, bytes) in [
                    ("session", session),
                    ("gpu working buffers", WORKING),
                    ("load scratch", 5 * SCRATCH as u64),
                    ("model copies", COPIES),
                    ("tokenizer", TOKENIZER),
                    ("reserve", RESERVE),
                ] {
                    pieces.push(Piece {
                        name,
                        kind: Kind::Other,
                        bytes,
                        align: 4096,
                        at: 0,
                    });
                }
                let total: u64 = pieces.iter().map(|p| p.bytes).sum();
                let mut free = EXTENTS.map(|(base, size)| Extent { base, size });
                let outcome = match place(&mut pieces, &mut free) {
                    Ok(()) => format!(
                        "fits; left {} bytes, the largest extent {}",
                        free.iter().map(|e| e.size).sum::<u64>(),
                        free.iter().map(|e| e.size).max().unwrap(),
                    ),
                    Err(e) => format!("REFUSED: {e}"),
                };
                eprintln!(
                    "{ternary:?} {percent} context {context}: {} pieces; header {}, cpu {cpu}, \
                     gpu {gpu}, session {session}, total {total}; {outcome}",
                    pieces.len(),
                    header.bytes.len(),
                );
            }
        }
    }
}
