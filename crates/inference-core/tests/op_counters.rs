//! Phase 20 E1: Llama prefill/decode reports logical backend ops through
//! `Session::op_counters()` and `reset_op_counters()` zeroes them.

use backend_aarch64::Aarch64;
use backend_scalar::Scalar;
use inference_core::{Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::{CpuFeatures, InlinePool};

const VOCAB: usize = 16;
const DIM: usize = 64;
const HIDDEN: usize = 96;
const N_LAYERS: usize = 2;
const N_HEADS: usize = 2;
const N_KV_HEADS: usize = 1;
const HEAD_DIM: usize = DIM / N_HEADS;
const MAX_SEQ: usize = 64;
const KV_DIM: usize = N_KV_HEADS * HEAD_DIM;

fn push_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}
fn kv_str(out: &mut Vec<u8>, key: &str, val: &str) {
    push_str(out, key);
    out.extend_from_slice(&8u32.to_le_bytes());
    push_str(out, val);
}
fn kv_u32(out: &mut Vec<u8>, key: &str, val: u32) {
    push_str(out, key);
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&val.to_le_bytes());
}
fn kv_f32(out: &mut Vec<u8>, key: &str, val: f32) {
    push_str(out, key);
    out.extend_from_slice(&6u32.to_le_bytes());
    out.extend_from_slice(&val.to_le_bytes());
}
fn kv_str_array(out: &mut Vec<u8>, key: &str, vals: &[String]) {
    push_str(out, key);
    out.extend_from_slice(&9u32.to_le_bytes());
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
    for v in vals {
        push_str(out, v);
    }
}

fn gen(seed: u64, n: usize, scale: f32, bias: f32) -> Vec<f32> {
    let mut x = seed;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let u = ((x >> 33) as u32) as f32 / (u32::MAX as f32 * 0.5) - 1.0;
        out.push(bias + u * scale);
    }
    out
}

struct LayerW {
    attn_norm: Vec<f32>,
    ffn_norm: Vec<f32>,
    attn_q: Vec<f32>,
    attn_k: Vec<f32>,
    attn_v: Vec<f32>,
    attn_output: Vec<f32>,
    ffn_gate: Vec<f32>,
    ffn_up: Vec<f32>,
    ffn_down: Vec<f32>,
}

fn build_gguf() -> Vec<u8> {
    let mut seed = 10u64;
    let mut next = |n: usize, scale: f32, bias: f32| {
        seed += 1;
        gen(seed, n, scale, bias)
    };
    let token_embd = next(VOCAB * DIM, 0.4, 0.0);
    let output = next(VOCAB * DIM, 0.4, 0.0);
    let output_norm = next(DIM, 0.2, 1.0);
    let mut layers = Vec::new();
    for _ in 0..N_LAYERS {
        layers.push(LayerW {
            attn_norm: next(DIM, 0.2, 1.0),
            ffn_norm: next(DIM, 0.2, 1.0),
            attn_q: next(DIM * DIM, 0.25, 0.0),
            attn_k: next(KV_DIM * DIM, 0.25, 0.0),
            attn_v: next(KV_DIM * DIM, 0.25, 0.0),
            attn_output: next(DIM * DIM, 0.25, 0.0),
            ffn_gate: next(HIDDEN * DIM, 0.25, 0.0),
            ffn_up: next(HIDDEN * DIM, 0.25, 0.0),
            ffn_down: next(DIM * HIDDEN, 0.25, 0.0),
        });
    }
    let mut names: Vec<String> = Vec::new();
    for i in 0..N_LAYERS {
        for s in [
            "attn_norm.weight",
            "ffn_norm.weight",
            "attn_q.weight",
            "attn_k.weight",
            "attn_v.weight",
            "attn_output.weight",
            "ffn_gate.weight",
            "ffn_up.weight",
            "ffn_down.weight",
        ] {
            names.push(format!("blk.{i}.{s}"));
        }
    }
    let mut entries: Vec<(&str, Vec<u64>, &[f32])> = Vec::new();
    entries.push((
        "token_embd.weight",
        vec![DIM as u64, VOCAB as u64],
        &token_embd,
    ));
    entries.push(("output_norm.weight", vec![DIM as u64], &output_norm));
    entries.push(("output.weight", vec![DIM as u64, VOCAB as u64], &output));
    let mut k = 0;
    for l in &layers {
        entries.push((&names[k], vec![DIM as u64], &l.attn_norm));
        k += 1;
        entries.push((&names[k], vec![DIM as u64], &l.ffn_norm));
        k += 1;
        entries.push((&names[k], vec![DIM as u64, DIM as u64], &l.attn_q));
        k += 1;
        entries.push((&names[k], vec![DIM as u64, KV_DIM as u64], &l.attn_k));
        k += 1;
        entries.push((&names[k], vec![DIM as u64, KV_DIM as u64], &l.attn_v));
        k += 1;
        entries.push((&names[k], vec![DIM as u64, DIM as u64], &l.attn_output));
        k += 1;
        entries.push((&names[k], vec![DIM as u64, HIDDEN as u64], &l.ffn_gate));
        k += 1;
        entries.push((&names[k], vec![DIM as u64, HIDDEN as u64], &l.ffn_up));
        k += 1;
        entries.push((&names[k], vec![HIDDEN as u64, DIM as u64], &l.ffn_down));
        k += 1;
    }
    let mut offsets = Vec::with_capacity(entries.len());
    let mut off = 0u64;
    for (_, _, data) in &entries {
        offsets.push(off);
        off += (data.len() * 4) as u64;
        off = off.div_ceil(32) * 32;
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    out.extend_from_slice(&11u64.to_le_bytes());
    let mut kv = Vec::new();
    kv_str(&mut kv, "general.architecture", "llama");
    let tokens: Vec<String> = (0..VOCAB).map(|i| format!("t{i}")).collect();
    kv_str_array(&mut kv, "tokenizer.ggml.tokens", &tokens);
    kv_u32(&mut kv, "llama.embedding_length", DIM as u32);
    kv_u32(&mut kv, "llama.feed_forward_length", HIDDEN as u32);
    kv_u32(&mut kv, "llama.block_count", N_LAYERS as u32);
    kv_u32(&mut kv, "llama.attention.head_count", N_HEADS as u32);
    kv_u32(&mut kv, "llama.attention.head_count_kv", N_KV_HEADS as u32);
    kv_u32(&mut kv, "llama.context_length", MAX_SEQ as u32);
    kv_f32(&mut kv, "llama.rope.freq_base", 10_000.0);
    kv_f32(&mut kv, "llama.attention.layer_norm_rms_epsilon", 1e-5);
    kv_u32(&mut kv, "llama.rope.dimension_count", HEAD_DIM as u32);
    out.extend_from_slice(&kv);
    for ((name, dims, _), offset) in entries.iter().zip(offsets.iter()) {
        push_str(&mut out, name);
        out.extend_from_slice(&(dims.len() as u32).to_le_bytes());
        for &d in dims {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
    }
    while !out.len().is_multiple_of(32) {
        out.push(0);
    }
    let data_start = out.len();
    for ((_, _, data), offset) in entries.iter().zip(offsets.iter()) {
        let want = data_start + *offset as usize;
        assert_eq!(out.len(), want);
        for &v in data.iter() {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

#[test]
fn llama_prefill_decode_counters_and_reset() {
    let bytes = build_gguf();
    let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&g).unwrap();
    let backend = Scalar;
    let pool = InlinePool;
    let mut s = Session::new(
        &model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: MAX_SEQ,
            max_bytes: u64::MAX,
        },
    )
    .unwrap();

    assert_eq!(s.op_counters().total(), 0);
    s.prefill(&[1, 2, 3, 4], &backend, &pool, &mut NoHook)
        .unwrap();
    let prefill = s.op_counters();
    // Per layer: 7 matmul calls (batched over tokens), 2 axpy; per token and
    // layer: 2 rmsnorm, n_heads attention_head, 1 silu_mul; plus the final
    // output rmsnorm and output matmul.
    assert_eq!(prefill.matmul, N_LAYERS as u64 * 7 + 1);
    assert_eq!(prefill.rmsnorm, 4u64 * N_LAYERS as u64 * 2 + 1);
    assert_eq!(
        prefill.attention_head,
        4u64 * N_LAYERS as u64 * N_HEADS as u64
    );
    assert_eq!(prefill.axpy, N_LAYERS as u64 * 2);
    assert_eq!(prefill.silu_mul, 4u64 * N_LAYERS as u64);
    assert_eq!(prefill.quantize_row_q8_0, 0);
    // Newly counted direct-on-CPU kinds (step 4): one embedding per token,
    // one rope and one KV store per token and layer.
    assert_eq!(prefill.embedding, 4);
    assert_eq!(prefill.rope, 4u64 * N_LAYERS as u64);
    assert_eq!(prefill.kv_store, 4u64 * N_LAYERS as u64);
    assert_eq!(prefill.total(), 80);
    assert_eq!(prefill.embedding + prefill.rope + prefill.kv_store, 20);

    s.decode(5, &backend, &pool, &mut NoHook).unwrap();
    let both = s.op_counters();
    assert!(both.matmul > prefill.matmul);
    assert!(both.rmsnorm > prefill.rmsnorm);
    assert!(both.attention_head > prefill.attention_head);

    s.reset_op_counters();
    assert_eq!(s.op_counters().total(), 0);
    s.decode(6, &backend, &pool, &mut NoHook).unwrap();
    let decode = s.op_counters();
    assert_eq!(decode.matmul, N_LAYERS as u64 * 7 + 1);
    assert_eq!(decode.rmsnorm, N_LAYERS as u64 * 2 + 1);
    assert_eq!(decode.attention_head, N_LAYERS as u64 * N_HEADS as u64);
    assert_eq!(decode.axpy, N_LAYERS as u64 * 2);
    assert_eq!(decode.silu_mul, N_LAYERS as u64);
    assert_eq!(decode.embedding, 1);
    assert_eq!(decode.rope, N_LAYERS as u64);
    assert_eq!(decode.kv_store, N_LAYERS as u64);
    assert_eq!(decode.total(), 35);
    assert_eq!(decode.embedding + decode.rope + decode.kv_store, 5);
}

fn qwen35_model(name: &str) -> Option<Vec<u8>> {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let p = [
        root.join("models").join(name),
        root.join("tools/models/.cache/models").join(name),
    ]
    .into_iter()
    .find(|p| p.exists());
    match p {
        Some(p) => Some(std::fs::read(p).unwrap()),
        None => {
            assert!(
                std::env::var_os("BMLLM_REQUIRE_MODELS").is_none(),
                "{name} missing and BMLLM_REQUIRE_MODELS is set"
            );
            println!("skipping: {name} missing");
            None
        }
    }
}

fn argmax(logits: &[f32]) -> u32 {
    let mut best = 0usize;
    for (i, &v) in logits.iter().enumerate().skip(1) {
        if v > logits[best] {
            best = i;
        }
    }
    best as u32
}

fn hex_to_bytes(hex: &str) -> Vec<u8> {
    assert!(hex.len().is_multiple_of(2));
    hex.as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let s = core::str::from_utf8(pair).unwrap();
            u8::from_str_radix(s, 16).unwrap()
        })
        .collect()
}

// Clean pre-step (c037425) Scalar/InlinePool dump: header "LLOG1" +
// 17-token prompt + 8 greedy decodes; each record = 16 f32 logits (LE) + u32
// token id. Regenerated from git archive c037425 with the temporary dumper.
const SYNTHETIC_PRE_STEP_F32: &str = concat!(
    "4c4c4f473111080000c3af304102dc5741e8971f41dd804a41d3122e4102843a41af673f418b7e1a410cc63c41075a24",
    "41741236419fb047412da93d41e6233a41f82e33419eff34410100000038b03041bcdb5741e8981f4164804a413d122e",
    "4157833a419c673f41b37d1a419ac53c41685a244136123641cfaf474108a93d41b9233a41aa2e3341b3ff3441010000",
    "0037b03041badb5741e8981f4164804a413b122e4157833a419a673f41b27d1a419ac53c41685a244135123641ceaf47",
    "4106a93d41b6233a41a92e3341b2ff34410100000037b03041badb5741e8981f4164804a413b122e4157833a419a673f",
    "41b27d1a419ac53c41685a244135123641ceaf474106a93d41b6233a41a92e3341b2ff34410100000037b03041badb57",
    "41e8981f4164804a413b122e4157833a419a673f41b27d1a419ac53c41685a244135123641ceaf474106a93d41b6233a",
    "41a92e3341b2ff34410100000037b03041badb5741e8981f4164804a413b122e4157833a419a673f41b27d1a419ac53c",
    "41685a244135123641ceaf474106a93d41b6233a41a92e3341b2ff34410100000037b03041badb5741e8981f4164804a",
    "413b122e4157833a419a673f41b27d1a419ac53c41685a244135123641ceaf474106a93d41b6233a41a92e3341b2ff34",
    "410100000037b03041badb5741e8981f4164804a413b122e4157833a419a673f41b27d1a419ac53c41685a2441351236",
    "41ceaf474106a93d41b6233a41a92e3341b2ff34410100000037b03041badb5741e8981f4164804a413b122e4157833a",
    "419a673f41b27d1a419ac53c41685a244135123641ceaf474106a93d41b6233a41a92e3341b2ff344101000000"
);
const SYNTHETIC_PRE_STEP_F16: &str = concat!(
    "4c4c4f473111080000c1af3041ffdb5741e6971f41d9804a41cf122e41fc833a41ad673f41897e1a410ac63c41045a24",
    "41701236419fb047412ba93d41e3233a41f62e33419fff34410100000037b03041bcdb5741e8981f4163804a413a122e",
    "4158833a419b673f41b37d1a4197c53c41665a244135123641ceaf474103a93d41b6233a41a82e3341b2ff3441010000",
    "0038b03041bfdb5741ea981f4166804a413d122e415b833a419e673f41b47d1a419cc53c41695a244137123641d1af47",
    "4106a93d41b8233a41a92e3341b3ff34410100000038b03041bcdb5741e8981f4165804a413c122e4159833a419d673f",
    "41b37d1a4199c53c41675a244135123641ceaf474104a93d41b7233a41a92e3341b2ff34410100000038b03041bedb57",
    "41e9981f4165804a413c122e415a833a419d673f41b47d1a419bc53c41685a244136123641d1af474105a93d41b7233a",
    "41a92e3341b3ff34410100000038b03041bedb5741e8981f4165804a413c122e4159833a419d673f41b37d1a4199c53c",
    "41685a244135123641d0af474104a93d41b7233a41a92e3341b2ff34410100000037b03041bcdb5741e8981f4163804a",
    "413a122e4158833a419b673f41b37d1a4197c53c41665a244135123641ceaf474103a93d41b6233a41a82e3341b2ff34",
    "410100000038b03041bedb5741e9981f4165804a413c122e4159833a419d673f41b37d1a4199c53c41685a2441361236",
    "41d1af474105a93d41b7233a41a92e3341b2ff34410100000038b03041bfdb5741e9981f4166804a413c122e4159833a",
    "419e673f41b37d1a419ac53c41685a244136123641d1af474104a93d41b8233a41a92e3341b2ff344101000000"
);
const SYNTHETIC_PRE_STEP_Q8_0: &str = concat!(
    "4c4c4f473111080000beaf304109dc5741ea971f41d0804a41d8122e41fc833a41a5673f41847e1a4102c63c41025a24",
    "4179123641a2b047412da93d41e6233a41e92e3341a1ff34410100000033b03041c0db5741e5981f4159804a4138122e",
    "415b833a419d673f41a87d1a419ac53c41615a244134123641c9af474105a93d41b3233a41a72e3341a6ff3441010000",
    "0033b03041c0db5741e6981f4159804a4139122e415c833a419d673f41a97d1a419ac53c41615a244135123641c9af47",
    "4105a93d41b3233a41a82e3341a7ff34410100000033b03041c1db5741e6981f415a804a4139122e415c833a419e673f",
    "41a87d1a419bc53c41625a244135123641cdaf474106a93d41b4233a41a82e3341a7ff34410100000033b03041c2db57",
    "41e7981f415a804a413a122e415e833a419e673f41ab7d1a419bc53c41625a244136123641cdaf474106a93d41b4233a",
    "41a82e3341a7ff34410100000033b03041c2db5741e6981f415a804a4138122e415c833a419e673f41aa7d1a419bc53c",
    "41615a244136123641cbaf474105a93d41b4233a41a92e3341a7ff34410100000033b03041c2db5741e7981f415a804a",
    "4139122e415c833a419d673f41aa7d1a419bc53c41615a244136123641cbaf474106a93d41b3233a41a82e3341a7ff34",
    "410100000031b03041bedb5741e4981f4157804a4137122e415b833a419d673f41a87d1a4199c53c41605a2441341236",
    "41c8af474104a93d41b2233a41a62e3341a6ff34410100000033b03041c2db5741e8981f415a804a4139122e415c833a",
    "419d673f41aa7d1a419bc53c41615a244136123641cdaf474106a93d41b3233a41a82e3341a7ff344101000000"
);

#[test]
fn synthetic_llama_all_kv_logits_match_pre_step_golden() {
    let bytes = build_gguf();
    let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&g).unwrap();
    let backend = Scalar;
    let pool = InlinePool;
    let prompt: Vec<u32> = (0..17).map(|i| ((i * 7 + 3) % VOCAB) as u32).collect();
    for (kv, golden) in [
        (inference_core::KvType::F32, SYNTHETIC_PRE_STEP_F32),
        (inference_core::KvType::F16, SYNTHETIC_PRE_STEP_F16),
        (inference_core::KvType::Q8_0, SYNTHETIC_PRE_STEP_Q8_0),
    ] {
        let opts = SessionOptions {
            kv_type: kv,
            context_len: MAX_SEQ,
            max_bytes: u64::MAX,
        };
        let mut session = Session::new(&model, opts).unwrap();
        session
            .prefill(&prompt, &backend, &pool, &mut NoHook)
            .unwrap();
        let mut got = Vec::new();
        got.extend_from_slice(b"LLOG1");
        got.extend_from_slice(&[17u8, 8, 0, 0]);
        let dump = |s: &Session<'_, '_>, out: &mut Vec<u8>| -> u32 {
            for &v in s.logits() {
                out.extend_from_slice(&v.to_le_bytes());
            }
            let t = argmax(s.logits());
            out.extend_from_slice(&t.to_le_bytes());
            t
        };
        let mut tok = dump(&session, &mut got);
        for _ in 0..8 {
            session.decode(tok, &backend, &pool, &mut NoHook).unwrap();
            tok = dump(&session, &mut got);
        }
        let want = hex_to_bytes(golden);
        assert_eq!(got.len(), want.len(), "{kv:?} dump length");
        assert_eq!(got, want, "{kv:?} exact logits/token ids vs pre-step");
        let counts = session.op_counters();
        assert_eq!(counts.embedding, 25);
        assert_eq!(counts.rope, 50);
        assert_eq!(counts.kv_store, 50);
        // The real Session path runs through the scheduler as CPU placement:
        // all nodes placed, no fallbacks recorded.
        assert_eq!(session.fallback_counts().total(), 0);
        let sched = session.schedule_stats();
        assert!(sched.executed_nodes > 0);
        assert_eq!(sched.fallback_nodes, 0);
        assert_eq!(sched.placed_nodes, sched.executed_nodes);
    }
}

#[test]
fn scalar_and_aarch64_placements_produce_identical_tokens_on_synthetic_llama() {
    let bytes = build_gguf();
    let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&g).unwrap();
    let opts = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len: MAX_SEQ,
        max_bytes: u64::MAX,
    };
    let scalar = Scalar;
    let aarch64 = Aarch64::new(CpuFeatures {
        neon: cfg!(target_arch = "aarch64"),
        fp16: cfg!(target_arch = "aarch64"),
        dotprod: cfg!(target_arch = "aarch64"),
        i8mm: false,
        sve: false,
    });
    let pool = InlinePool;
    let prompt: Vec<u32> = (0..17).map(|i| ((i * 7 + 3) % VOCAB) as u32).collect();
    let mut sessions = [
        Session::new(&model, opts).unwrap(),
        Session::new(&model, opts).unwrap(),
    ];
    let backends: [&dyn compute::Backend; 2] = [&scalar, &aarch64];
    let mut tokens = [Vec::new(), Vec::new()];
    for (slot, session) in sessions.iter_mut().enumerate() {
        session
            .prefill(&prompt, backends[slot], &pool, &mut NoHook)
            .unwrap();
        let mut tok = argmax(session.logits());
        tokens[slot].push(tok);
        for _ in 0..8 {
            session
                .decode(tok, backends[slot], &pool, &mut NoHook)
                .unwrap();
            tok = argmax(session.logits());
            tokens[slot].push(tok);
        }
        assert_eq!(session.fallback_counts().total(), 0);
        let sched = session.schedule_stats();
        assert!(sched.executed_nodes > 0);
        assert_eq!(sched.fallback_nodes, 0);
        assert_eq!(sched.placed_nodes, sched.executed_nodes);
    }
    assert_eq!(tokens[0], tokens[1]);
}

#[test]
fn qwen35_prefill_decode_counters_and_reset() {
    let Some(bytes) = qwen35_model("qwen3.5-0.8b-q4_0.gguf") else {
        return;
    };
    let gguf = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let mut s = Session::new(
        &model,
        SessionOptions {
            kv_type: inference_core::KvType::F32,
            context_len: 32,
            max_bytes: u64::MAX,
        },
    )
    .unwrap();

    #[cfg(target_arch = "aarch64")]
    let backend = backend_aarch64::Aarch64::new(platform_api::CpuFeatures {
        neon: true,
        fp16: true,
        dotprod: true,
        i8mm: false,
        sve: false,
    });
    #[cfg(not(target_arch = "aarch64"))]
    let backend = backend_scalar::Scalar;
    let pool = InlinePool;

    assert_eq!(s.op_counters().total(), 0);
    s.prefill(&[1, 2, 3, 4], &backend, &pool, &mut NoHook)
        .unwrap();
    let prefill = s.op_counters();
    assert!(prefill.delta_net_step > 0, "prefill: {prefill:?}");
    assert!(prefill.attention_head > 0, "prefill: {prefill:?}");
    assert!(prefill.matmul > 0, "prefill: {prefill:?}");
    assert!(prefill.quantize_row_q8_0 > 0, "prefill: {prefill:?}");
    assert!(prefill.rmsnorm > 0, "prefill: {prefill:?}");
    assert!(prefill.axpy > 0, "prefill: {prefill:?}");
    assert!(prefill.silu_mul > 0, "prefill: {prefill:?}");

    s.decode(5, &backend, &pool, &mut NoHook).unwrap();
    let both = s.op_counters();
    assert!(both.delta_net_step > prefill.delta_net_step);
    assert!(both.attention_head > prefill.attention_head);

    s.reset_op_counters();
    assert_eq!(s.op_counters().total(), 0);
    s.decode(6, &backend, &pool, &mut NoHook).unwrap();
    let decode = s.op_counters();
    assert!(decode.delta_net_step > 0, "decode: {decode:?}");
    assert!(decode.attention_head > 0, "decode: {decode:?}");
    assert!(decode.matmul > 0, "decode: {decode:?}");
}
