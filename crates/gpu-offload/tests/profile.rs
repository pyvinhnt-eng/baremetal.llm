//! `gpu_offload::Profile` around the offload backend on the simulated GPU:
//! the same tokens and logits, and lines that say where each matrix ran.
//! HOST TESTED only.

#[path = "support/models.rs"]
#[allow(dead_code)]
mod models;
#[path = "support/sim.rs"]
#[allow(dead_code)]
mod sim;

use compute::{Backend, Phase};
use gpu_offload::{Config, GpuBackend, Profile};
use inference_core::{KvType, Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::WorkerPool;
use platform_hosted::ThreadPool;
use sim::{Fault, Sim};

const PROMPT: [u32; 9] = [1, 5, 9, 2, 7, 3, 11, 4, 6];

fn generate(model: &Model<'_>, backend: &dyn Backend, pool: &dyn WorkerPool) -> Vec<u32> {
    let opts = SessionOptions {
        kv_type: KvType::F32,
        context_len: model.config.max_seq_len.min(64),
        max_bytes: u64::MAX,
    };
    let mut session =
        Session::new_with_prefill_batch(model, opts, platform_hosted::HOSTED_PREFILL_BATCH)
            .unwrap();
    session
        .prefill(&PROMPT, backend, pool, &mut NoHook)
        .unwrap();
    let mut logits = Vec::new();
    for _ in 0..4 {
        let l = session.logits();
        logits.extend(l.iter().map(|v| v.to_bits()));
        let next = (0..l.len()).max_by(|&a, &b| l[a].total_cmp(&l[b])).unwrap() as u32;
        session.decode(next, backend, pool, &mut NoHook).unwrap();
    }
    logits
}

/// The logits and the report with the given shares of prefill and decode.
fn run(bytes: &[u8], prefill: u8, decode: u8, profiled: bool) -> (Vec<u32>, Vec<String>) {
    let gguf = Gguf::parse(bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let cpu = backend_aarch64::Aarch64::new(platform_hosted::detect_cpu_features());
    let config = Config {
        all_types: true,
        spin: std::time::Duration::from_millis(1),
        timestamps: true,
        prefill_percent: prefill,
        decode_percent: decode,
        ..Config::default()
    };
    let gpu = GpuBackend::new(&cpu, Sim::new(Fault::None), config).unwrap();
    platform_hosted::gpu::upload_model(&gpu, &model, |_| {}).unwrap();
    let pool = ThreadPool::new(3);
    if !profiled {
        return (generate(&model, &gpu, &pool), Vec::new());
    }
    let clock = std::time::Instant::now();
    let now = move || clock.elapsed().as_nanos() as u64;
    let stats = || gpu.stats();
    let profile = Profile::new(
        &gpu,
        &now,
        Some(&stats),
        gguf.tensors().iter().map(|t| (t.name, t.data)),
    );
    let logits = generate(&model, &profile, &profile.pool(&pool));
    let mut lines = Vec::new();
    profile.report(
        &[(Phase::Prefill, 9, now()), (Phase::Decode, 4, now())],
        &mut |l| lines.push(l.to_string()),
    );
    (logits, lines)
}

fn value(line: &str, key: &str) -> u64 {
    line.split_whitespace()
        .find_map(|w| w.strip_prefix(key)?.strip_prefix('='))
        .map_or(0, |v| v.parse().unwrap())
}

#[test]
fn a_profile_changes_nothing_and_says_where_each_matrix_ran() {
    let bytes = models::mixed_llama();
    for (prefill, decode) in [(50, 50), (100, 0)] {
        let plain = run(&bytes, prefill, decode, false).0;
        let (logits, lines) = run(&bytes, prefill, decode, true);
        assert_eq!(logits, plain, "{prefill}/{decode}");
        let line = |phase: &str, layer: &str, name: &str| {
            let want = format!("bmprof op phase={phase} layer={layer} name={name} ");
            lines
                .iter()
                .find(|l| l.starts_with(&want))
                .unwrap_or_else(|| panic!("no {want}: {lines:#?}"))
        };
        for layer in ["0", "1"] {
            let gate = line("prefill", layer, "ffn_gate");
            if prefill == 50 {
                for key in ["start_ns", "beside_ns", "finish_ns", "submissions", "bytes"] {
                    assert!(value(gate, key) > 0, "{key}: {gate}");
                }
                assert_eq!(value(gate, "whole_ns"), 0, "{gate}");
            } else {
                assert!(value(gate, "whole_ns") > 0, "{gate}");
                assert!(value(gate, "submissions") > 0, "{gate}");
                assert_eq!(value(gate, "bytes"), 0, "{gate}");
                let decoded = line("decode", layer, "ffn_gate");
                assert!(value(decoded, "wall_ns") > 0, "{decoded}");
                assert!(value(decoded, "bytes") > 0, "{decoded}");
                assert_eq!(value(decoded, "submissions"), 0, "{decoded}");
            }
        }
        assert!(value(line("decode", "-1", "output"), "calls") > 0);
    }
}
