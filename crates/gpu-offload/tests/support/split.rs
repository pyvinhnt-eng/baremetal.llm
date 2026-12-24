//! What the split-load tests share.

use std::time::Duration;

use compute::Backend;
use gpu_offload::{Config, GpuBackend, Loads, Ternary};
use inference_core::{KvType, Model, NoHook, Session, SessionOptions};
use model_store::load::IntegrityPolicy;
use model_store::reader::ReadAt;
use platform_hosted::ThreadPool;
use split_load::load::{self, Error, Header, Loaded, Scratch, Spec, Verify};

use crate::sim::Sim;

pub const PROMPT: [u32; 9] = [1, 5, 9, 2, 7, 3, 11, 4, 6];
pub const STEPS: usize = 6;

pub fn cpu() -> Box<dyn Backend> {
    Box::new(backend_aarch64::Aarch64::new(
        platform_hosted::detect_cpu_features(),
    ))
}

pub fn config(percent: u8, ternary: Ternary, loads: Loads) -> Config {
    Config {
        all_types: true,
        spin: Duration::from_millis(1),
        ternary,
        loads,
        prefill_percent: percent,
        decode_percent: percent,
        ..Config::default()
    }
}

pub fn spec(c: &Config) -> Spec {
    Spec {
        all_types: c.all_types,
        ternary: c.ternary,
        prefill_percent: c.prefill_percent,
        decode_percent: c.decode_percent,
        head_percent: c.head_percent,
        max_words: kgsl::gpu::MAX_WORDS,
    }
}

pub fn generate(model: &Model<'_>, backend: &dyn Backend) -> Vec<u32> {
    let opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: model.config.max_seq_len.min(64),
        max_bytes: u64::MAX,
    };
    let mut session =
        Session::new_with_prefill_batch(model, opts, platform_hosted::HOSTED_PREFILL_BATCH)
            .unwrap();
    let pool = ThreadPool::new(2);
    session
        .prefill(&PROMPT, backend, &pool, &mut NoHook)
        .unwrap();
    let mut logits = Vec::new();
    for _ in 0..STEPS {
        let l = session.logits();
        logits.extend(l.iter().map(|x| x.to_bits()));
        let next = (0..l.len()).max_by(|&a, &b| l[a].total_cmp(&l[b])).unwrap() as u32;
        session.decode(next, backend, &pool, &mut NoHook).unwrap();
    }
    logits
}

/// The CPU's buffers, one a tensor, each with an address of its own.
pub struct Buffers(pub Vec<Vec<u8>>);

impl Buffers {
    pub fn new(header: &Header<'_>) -> Buffers {
        Buffers(
            header
                .tensors
                .iter()
                .map(|t| vec![0xa5; (t.held_bytes() as usize).max(1)])
                .collect(),
        )
    }
}

/// Load `src` split into `gpu`, with `scratch` bytes of working memory.
pub fn split<'a>(
    src: &mut dyn ReadAt,
    header: &Header<'a>,
    buffers: &'a mut Buffers,
    gpu: &GpuBackend<'a, Sim>,
    scratch: usize,
    verify: Verify<'_>,
) -> Result<(Loaded<'a>, gpu_offload::Made<usize>), Error> {
    let mut bytes = vec![0; scratch];
    let mut words = vec![0x5a5a_5a5a; scratch];
    let mut next = buffers.0.iter_mut();
    let mut sink = gpu.split_sink();
    let loaded = load::load(
        src,
        header,
        &mut |t| next.next().map(|b| &mut b[..t.held_bytes() as usize]),
        &mut sink,
        &mut Scratch {
            bytes: &mut bytes,
            words: &mut words,
        },
        verify,
    )?;
    Ok((loaded, sink.finish()))
}

pub const ANY: Verify<'static> = Verify {
    sidecar: None,
    policy: IntegrityPolicy::AllowUnverified,
};

/// The model's matrices, those of the shared inputs included.
pub fn matrices<'a>(model: &Model<'a>) -> Vec<compute::WeightMatrix<'a>> {
    let mut all = Vec::new();
    model
        .for_each_offload_matrix(&mut |m| {
            all.push(*m);
            Ok(())
        })
        .unwrap();
    model.for_each_shared_input(&mut |mats| all.extend(mats.iter().map(|m| **m)));
    all
}
