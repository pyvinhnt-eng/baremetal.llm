//! `lfm3_audio MMPROJ SAMPLES OUT`: writes the embeddings of 16 kHz mono f32
//! sound, to compare with `tools/lfm3/mtmd_oracle.cpp`.
use backend_aarch64::Aarch64;
use backend_api::{CpuExecutor, OpCounters};
use inference_core::audio::AudioEncoder;
use model_format::{Gguf, Limits};
use platform_api::{CpuFeatures, InlinePool};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&a[1]).unwrap();
    let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let encoder = AudioEncoder::load(&g).unwrap();
    let samples: Vec<f32> = std::fs::read(&a[2])
        .unwrap()
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect();
    let backend = Aarch64::new(CpuFeatures {
        neon: true,
        dotprod: true,
        ..Default::default()
    });
    let counters = OpCounters::new();
    let exec: CpuExecutor<'_, dyn compute::Backend + '_> = CpuExecutor::new(&backend, &counters);
    let t = std::time::Instant::now();
    let out = encoder
        .encode(&exec, &InlinePool, &samples, &mut |_, _| true)
        .unwrap();
    eprintln!("{} tokens {:?}", out.len() / encoder.out_dim(), t.elapsed());
    let raw: Vec<u8> = out.iter().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write(&a[3], raw).unwrap();
}
