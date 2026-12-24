//! LFM3 headers and sessions on a tiny synthetic model, and the memory
//! estimate against the real file when it is there.

mod support;

use backend_scalar::Scalar;
use inference_core::{KvType, Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use model_store::{estimate, inspect_bytes, InspectLimits, RuntimeConfig};
use platform_api::InlinePool;
use support::{synthetic_lfm3, synthetic_lfm3_with, Lfm3Shape};

fn options(context_len: usize, kv_type: KvType) -> SessionOptions {
    SessionOptions {
        kv_type,
        context_len,
        max_bytes: u64::MAX,
    }
}

#[test]
fn the_estimate_is_what_the_session_takes() {
    let real = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../models/lfm3/LFM3-Omni-2B-Q4_0.gguf");
    let mut files = vec![(synthetic_lfm3(), 32)];
    match std::fs::read(&real) {
        Ok(bytes) => files.push((bytes, 2048)),
        Err(_) => println!("skipping the real LFM3 file"),
    }
    for (bytes, ctx) in files {
        let info = inspect_bytes(&bytes, &InspectLimits::default()).unwrap();
        assert!(info.supported, "{:?}", info.unsupported_reason);
        let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
        let model = Model::load(&gguf).unwrap();
        for batch in [16usize, 64] {
            let est =
                estimate(&info, &RuntimeConfig::new(ctx, 0).with_prefill_batch(batch)).unwrap();
            let opts = options(ctx, KvType::F32);
            let plan = Session::plan_with_prefill_batch(&model, &opts, batch).unwrap();
            let memory = Session::new_with_prefill_batch(&model, opts, batch)
                .unwrap()
                .memory();
            assert_eq!(memory.kv_cache_bytes, est.kv_cache);
            assert_eq!(memory.scratch_bytes, est.runtime_buffers);
            assert_eq!(plan.state_bytes(), est.kv_cache);
            assert_eq!(plan.scratch_bytes(), est.runtime_buffers);
        }
    }
}

#[test]
fn chunks_and_cache_types_do_not_change_the_result() {
    let bytes = synthetic_lfm3();
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    // Four windows and more.
    let tokens: Vec<u32> = (0..24).map(|i| (i * 5 + 3) % 8).collect();
    let run = |batch: usize, first: usize, kv: KvType| {
        let mut s = Session::new_with_prefill_batch(&model, options(32, kv), batch).unwrap();
        s.prefill(&tokens[..first], &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        for &t in &tokens[first..] {
            s.decode(t, &Scalar, &InlinePool, &mut NoHook).unwrap();
        }
        s.logits().to_vec()
    };
    let one_by_one = run(16, 1, KvType::F32);
    for (batch, first) in [(16, 24), (16, 7), (64, 24), (64, 17)] {
        assert_eq!(
            run(batch, first, KvType::F32),
            one_by_one,
            "{batch} {first}"
        );
    }
    let f16 = run(16, 24, KvType::F16);
    for (a, b) in f16.iter().zip(&one_by_one) {
        assert!((a - b).abs() < 0.02, "{a} {b}");
    }
}

#[test]
fn a_wrong_header_is_refused_by_the_engine_and_the_inspector() {
    let good = Lfm3Shape::default();
    let bad = [
        // No attention at all; two head counts; negative; not a divisor.
        Lfm3Shape {
            kv_heads: vec![0; 4],
            sliding: vec![false; 4],
            ..good.clone()
        },
        Lfm3Shape {
            kv_heads: vec![0, 1, 0, 2],
            ..good.clone()
        },
        Lfm3Shape {
            kv_heads: vec![0, -1, 0, 1],
            ..good.clone()
        },
        Lfm3Shape {
            kv_heads: vec![0, 3, 0, 3],
            ..good.clone()
        },
        // A sliding convolution; a pattern of another length.
        Lfm3Shape {
            sliding: vec![true, false, false, true],
            ..good.clone()
        },
        Lfm3Shape {
            sliding: vec![false, true],
            ..good.clone()
        },
        Lfm3Shape {
            conv_width: 1,
            ..good.clone()
        },
        Lfm3Shape {
            conv_width: 4096,
            ..good.clone()
        },
        Lfm3Shape {
            window: 0,
            ..good.clone()
        },
        Lfm3Shape {
            heads: 0,
            ..good.clone()
        },
        Lfm3Shape {
            rope_dims: 4,
            ..good.clone()
        },
        Lfm3Shape {
            without: "blk.0.shortconv.conv.weight",
            ..good.clone()
        },
        Lfm3Shape {
            without: "rope_freqs.weight",
            ..good.clone()
        },
        Lfm3Shape {
            misshapen: "blk.1.attn_gate.weight",
            ..good.clone()
        },
        Lfm3Shape {
            misshapen: "blk.2.shortconv.in_proj.weight",
            ..good.clone()
        },
    ];
    for (i, shape) in bad.iter().enumerate() {
        let bytes = synthetic_lfm3_with(shape);
        if let Ok(gguf) = Gguf::parse(&bytes, &Limits::default()) {
            assert!(Model::load(&gguf).is_err(), "engine took case {i}");
        }
        if let Ok(info) = inspect_bytes(&bytes, &InspectLimits::default()) {
            assert!(!info.supported, "inspector took case {i}");
        }
    }
}
