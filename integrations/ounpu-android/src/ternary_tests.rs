//! The real OUNPU CPU backend against the engine's CPU path on synthetic
//! rotated `TQ1_0` models. Needs the `ternary` feature.

#[path = "../../../crates/inference-core/tests/support/tq1_fixture.rs"]
mod tq1_fixture;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use backend_aarch64::Aarch64;
use backend_api::{AcceleratorBackend, FallbackPolicy};
use compute::Backend;
use inference_core::memory::BackendMemory;
use inference_core::{AcceleratorConfig, KvType, Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::InlinePool;
use tq1_fixture::{Tq1Fixture, VOCAB};

use crate::OunpuAndroidAdapter;

#[derive(Debug)]
struct Counted(Arc<AtomicU64>);

impl BackendMemory for Counted {
    fn admit_and_charge(&mut self, bytes: u64) -> bool {
        self.0.fetch_add(bytes, Ordering::Relaxed);
        true
    }
    fn release(&mut self, bytes: u64) {
        self.0.fetch_sub(bytes, Ordering::Relaxed);
    }
}

fn opts() -> SessionOptions {
    SessionOptions {
        context_len: tq1_fixture::MAX_SEQ,
        max_bytes: u64::MAX,
        kv_type: KvType::F32,
    }
}

fn run(session: &mut Session<'_, '_>, cpu: &dyn Backend) -> Vec<u32> {
    let prompt: Vec<u32> = (0..19).map(|i| (i * 7 + 3) % VOCAB as u32).collect();
    session
        .prefill(&prompt, cpu, &InlinePool, &mut NoHook)
        .unwrap();
    let mut out: Vec<u32> = session.logits().iter().map(|v| v.to_bits()).collect();
    for token in [5u32, 11, 2, 30] {
        session
            .decode(token, cpu, &InlinePool, &mut NoHook)
            .unwrap();
        out.extend(session.logits().iter().map(|v| v.to_bits()));
    }
    out
}

#[test]
fn ounpu_cpu_ternary_is_bit_identical_to_the_engine_on_rotated_models() {
    let aarch64 = Aarch64::new(platform_api::CpuFeatures {
        neon: std::arch::is_aarch64_feature_detected!("neon"),
        fp16: std::arch::is_aarch64_feature_detected!("fp16"),
        dotprod: std::arch::is_aarch64_feature_detected!("dotprod"),
        i8mm: std::arch::is_aarch64_feature_detected!("i8mm"),
        sve: std::arch::is_aarch64_feature_detected!("sve"),
    });
    for split in [false, true] {
        for f32_output in [false, true] {
            let fixture = Tq1Fixture {
                rotated: true,
                split,
                f32_output,
            };
            let bytes = fixture.build();
            let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
            let model = Model::load(&gguf).unwrap();
            let expected = run(&mut Session::new(&model, opts()).unwrap(), &aarch64);
            let adapter = OunpuAndroidAdapter::new().unwrap();
            assert!(adapter.tq1_q8_k());
            let charged = Arc::new(AtomicU64::new(0));
            let mut session = Session::new(&model, opts()).unwrap();
            let report = session
                .attach_accelerator(
                    Box::new(adapter),
                    AcceleratorConfig {
                        allow_tq1_q8_k: true,
                        fallback: FallbackPolicy::DISABLED,
                        ..AcceleratorConfig::default()
                    },
                    Box::new(Counted(charged.clone())),
                )
                .unwrap();
            assert!(report.prepared_weights > 0);
            assert!(report.prepared_weight_bytes > 0);
            assert_eq!(run(&mut session, &aarch64), expected, "{fixture:?}");
            // Strict policy and no error: every placed node ran on OUNPU.
            assert_eq!(session.fallback_counts().total(), 0);
            let routed = session.backend_execution_report();
            assert!(routed.matmul_ops_per_backend[1] > 0, "{routed:?}");
            session.detach_accelerator().unwrap();
            assert_eq!(charged.load(Ordering::Relaxed), 0);
        }
    }
}

#[test]
fn default_config_submits_nothing_to_ounpu() {
    let bytes = Tq1Fixture {
        rotated: true,
        split: false,
        f32_output: false,
    }
    .build();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let charged = Arc::new(AtomicU64::new(0));
    let mut session = Session::new(&model, opts()).unwrap();
    let report = session
        .attach_accelerator(
            Box::new(OunpuAndroidAdapter::new().unwrap()),
            AcceleratorConfig::default(),
            Box::new(Counted(charged.clone())),
        )
        .unwrap();
    assert_eq!(report.prepared_weights, 0);
    assert_eq!(charged.load(Ordering::Relaxed), 0);
}
