//! `lfm3_image MMPROJ RGB WIDTH HEIGHT MAX_TOKENS OUT`: writes the embeddings
//! of a raw RGB picture, to compare with `tools/lfm3/mtmd_oracle.cpp`.
use backend_aarch64::Aarch64;
use backend_api::{CpuExecutor, OpCounters};
use inference_core::vision::ImageEncoder;
use model_format::{Gguf, Limits};
use platform_api::{CpuFeatures, InlinePool};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&a[1]).unwrap();
    let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let encoder = ImageEncoder::load(&g).unwrap();
    let rgb = std::fs::read(&a[2]).unwrap();
    let from = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let to = encoder.target_size(from, a[5].parse().unwrap()).unwrap();
    let backend = Aarch64::new(CpuFeatures {
        neon: true,
        dotprod: true,
        ..Default::default()
    });
    let counters = OpCounters::new();
    let exec: CpuExecutor<'_, dyn compute::Backend + '_> = CpuExecutor::new(&backend, &counters);
    let t = std::time::Instant::now();
    let out = encoder
        .encode(&exec, &InlinePool, &rgb, from, to, &mut |_, _| true)
        .unwrap();
    eprintln!(
        "{to:?} {} tokens {:?}",
        ImageEncoder::tokens(to),
        t.elapsed()
    );
    let raw: Vec<u8> = out.iter().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write(&a[6], raw).unwrap();
}
