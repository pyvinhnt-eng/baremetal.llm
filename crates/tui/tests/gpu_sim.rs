//! The touch interface's engine and benchmark over the GPU backend, on the
//! simulated GPU of `gpu-offload`. HOST TESTED only: QEMU has no GPU.

#[path = "../../gpu-offload/tests/support/split.rs"]
#[allow(dead_code)]
mod helpers;
#[path = "../../gpu-offload/tests/support/models.rs"]
#[allow(dead_code)]
mod models;
#[path = "../../gpu-offload/tests/support/sim.rs"]
#[allow(dead_code)]
mod sim;

use std::sync::atomic::{AtomicU64, Ordering};

use benchmark::sha256;
use compute::Backend;
use gpu_offload::{load_split, Gate, GpuBackend, Lent, Loading, Loads, Source, Ternary};
use inference_core::{KvType, Model, SamplerConfig, SessionOptions};
use model_format::{Gguf, Limits};
use model_store::load::IntegrityPolicy;
use model_store::reader::SliceRead;
use platform_api::{BootEnvironment, Clock, CpuFeatures, PlatformInfo, WorkerPool};
use platform_hosted::ThreadPool;
use tokenizer::Tokenizer;
use tui::bench::{BenchModel, RealBenchRunner};
use tui::engine::{
    BenchRequest, BenchRunner, BenchStatus, CoreEngine, Engine, EngineError, EngineStep,
};

use sim::{Fault, Sim};

struct Ticks(AtomicU64);
impl Clock for Ticks {
    fn now_ns(&self) -> u64 {
        self.0.fetch_add(25_000, Ordering::Relaxed)
    }
}

fn pool() -> &'static dyn WorkerPool {
    Box::leak(Box::new(ThreadPool::new(2)))
}

/// The tokens of the test model: nine words and the 256 bytes.
const VOCAB: usize = 265;

fn llama() -> Vec<u8> {
    models::mixed_llama_of(VOCAB)
}
fn tokenizer() -> Tokenizer {
    fn text(out: &mut Vec<u8>, s: &str) {
        out.extend_from_slice(&(s.len() as u64).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    fn key(out: &mut Vec<u8>, name: &str, ty: u32) {
        text(out, name);
        out.extend_from_slice(&ty.to_le_bytes());
    }
    fn array(out: &mut Vec<u8>, name: &str, ty: u32, n: usize) {
        key(out, name, 9);
        out.extend_from_slice(&ty.to_le_bytes());
        out.extend_from_slice(&(n as u64).to_le_bytes());
    }
    let mut tokens: Vec<String> = [
        "<unk>",
        "<s>",
        "</s>",
        "\u{2581}",
        "\u{2581}h",
        "\u{2581}he",
        "\u{2581}hel",
        "\u{2581}hell",
        "\u{2581}hello",
    ]
    .map(String::from)
    .to_vec();
    let mut kinds = vec![2i32, 3, 3, 1, 1, 1, 1, 1, 1];
    for b in 0..=255u16 {
        tokens.push(format!("<0x{b:02X}>"));
        kinds.push(6);
    }
    let mut out = b"GGUF".to_vec();
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&4u64.to_le_bytes());
    key(&mut out, "tokenizer.ggml.model", 8);
    text(&mut out, "llama");
    array(&mut out, "tokenizer.ggml.tokens", 8, tokens.len());
    tokens.iter().for_each(|t| text(&mut out, t));
    array(&mut out, "tokenizer.ggml.scores", 6, tokens.len());
    for i in 0..tokens.len() {
        out.extend_from_slice(&(-(i as f32)).to_le_bytes());
    }
    array(&mut out, "tokenizer.ggml.token_type", 5, kinds.len());
    for k in kinds {
        out.extend_from_slice(&k.to_le_bytes());
    }
    Tokenizer::from_gguf(&Gguf::parse(&out, &Limits::default()).unwrap()).unwrap()
}

struct Split {
    model: &'static Model<'static>,
    gpu: &'static GpuBackend<'static, Lent<Sim>>,
}

/// The test Llama split between the CPU and a simulated GPU, as
/// `kernel/src/gpu_mode.rs` loads it.
fn split() -> Split {
    let bytes = llama();
    let mut hash = sha256::Sha256::new();
    hash.update(&bytes);
    let sidecar = sha256::hex(&hash.finalize());
    let config = helpers::config(60, Ternary::T2, Loads::TexelBatches);
    let mut gate = Gate::new(true);
    let device = gate.begin(|| Ok(Sim::new(Fault::None))).unwrap();
    let parts = load_split(
        Box::leak(helpers::cpu()),
        device,
        Source {
            file: &mut SliceRead(&bytes),
            sidecar: Some(sidecar.as_bytes()),
            policy: IntegrityPolicy::RequireSidecar,
        },
        Loading {
            spec: helpers::spec(&config),
            config,
            limits: Limits::default(),
            header_room: 1 << 20,
            scratch: 4096 + bytes.len() / 64,
            words: 4096 + bytes.len() / 64,
            pool: None,
            alloc: &mut |n| Ok(vec![0; n]),
            stop: Box::new(|_| {}),
        },
        &mut |gguf, adopt| {
            let model = Model::load(gguf).map_err(|e| format!("{e:?}"))?;
            adopt(&helpers::matrices(&model).iter().collect::<Vec<_>>())
        },
    )
    .unwrap();
    let (gguf, gpu, _) = parts.commit().unwrap();
    gpu.with_device(|d| d.device().fault = Fault::None);
    let gguf: &'static Gguf<'static> = Box::leak(Box::new(gguf));
    Split {
        model: Box::leak(Box::new(Model::load(gguf).unwrap())),
        gpu: Box::leak(Box::new(gpu)),
    }
}

fn engine(model: &'static Model<'static>, backend: &'static dyn Backend) -> CoreEngine<Ticks> {
    CoreEngine::new(
        model,
        tokenizer(),
        &[backend],
        0,
        pool(),
        SessionOptions {
            kv_type: KvType::F32,
            context_len: 64,
            max_bytes: u64::MAX,
        },
        SamplerConfig::GREEDY,
        None,
        6,
        Ticks(AtomicU64::new(1)),
    )
    .unwrap()
}

/// One turn; the history after it.
fn turn(engine: &mut CoreEngine<Ticks>) -> Result<Vec<u32>, EngineError> {
    engine.start("hello hello", 0)?;
    for now in 0..1_000 {
        match engine.step(now) {
            EngineStep::Done | EngineStep::Idle => return Ok(engine.history_tokens().to_vec()),
            EngineStep::Error(e) => return Err(e),
            EngineStep::Progress | EngineStep::Token(_) => {}
        }
    }
    panic!("the turn did not end");
}

/// The CPU's tokens, from the model read whole.
fn reference() -> Vec<u32> {
    let bytes: &'static [u8] = Box::leak(llama().into_boxed_slice());
    let gguf: &'static Gguf<'static> =
        Box::leak(Box::new(Gguf::parse(bytes, &Limits::default()).unwrap()));
    let model = Box::leak(Box::new(Model::load(gguf).unwrap()));
    turn(&mut engine(model, Box::leak(helpers::cpu()))).unwrap()
}

#[test]
fn the_engine_on_the_gpu_gives_the_cpus_tokens_and_survives_a_fault() {
    let want = reference();
    let split = split();
    let mut engine = engine(split.model, split.gpu);
    assert_eq!(engine.backends(), &["a650-kgsl+cpu"]);
    let before = split.gpu.with_device(|d| d.device().submissions);
    assert_eq!(turn(&mut engine).unwrap(), want);
    assert!(split.gpu.with_device(|d| d.device().submissions) > before);

    // A submission refused while the GPU stays idle: the step fails, the loop
    // goes on, and the next prompt takes the GPU up again.
    engine.reset();
    split.gpu.with_device(|d| {
        let d = d.device();
        d.fault = Fault::Refused(d.submissions + 3);
    });
    assert!(matches!(turn(&mut engine), Err(EngineError::StepFailed(_))));
    assert_eq!(engine.step(1), EngineStep::Idle);
    split.gpu.with_device(|d| d.device().fault = Fault::None);
    assert_eq!(turn(&mut engine).unwrap(), want);
    assert_eq!(engine.active_backend_name(), Some("a650-kgsl+cpu"));
}

#[test]
fn the_benchmark_runs_the_split_model_on_the_gpu_and_says_so() {
    let split = split();
    let info = PlatformInfo {
        device: "test-host",
        boot_env: BootEnvironment::MacosHosted,
        cpu_features: CpuFeatures::default(),
        cpu_count: 2,
        ram_total_bytes: None,
    };
    let clock: &'static dyn Clock = Box::leak(Box::new(Ticks(AtomicU64::new(1))));
    let mut runner = RealBenchRunner::new(info, clock, pool()).with_thermal_policy(
        benchmark::thermal_guard::policy_for_bootargs(Some("bmllm.thermal=allow-nosensor")),
    );
    runner.add_backend(split.gpu);
    runner.add_model(BenchModel {
        name: "split.gguf".into(),
        model: split.model,
        tokenizer: tokenizer(),
        model_sha256: "0".repeat(64),
        model_arch: "llama".into(),
        quantization: "mixed".into(),
        model_load_ns: None,
    });
    let before = split.gpu.with_device(|d| d.device().submissions);
    runner
        .start(&BenchRequest {
            model_name: "split.gguf".into(),
            backend: "a650-kgsl+cpu".into(),
            context_len: 32,
            prompt_tokens: 8,
            output_tokens: 4,
            workers: 2,
            measured_runs: 1,
            warmup_runs: 0,
            stop_at_eos: false,
            ui_enabled: true,
            sampler: SamplerConfig::GREEDY,
        })
        .unwrap();
    let result = loop {
        match runner.step(1) {
            BenchStatus::Running { .. } => {}
            BenchStatus::Finished(result) => break result,
            other => panic!("{other:?}"),
        }
    };
    assert!(split.gpu.with_device(|d| d.device().submissions) > before);
    assert!(
        result.record_json.contains("a650-kgsl+cpu"),
        "{}",
        result.record_json
    );
}
