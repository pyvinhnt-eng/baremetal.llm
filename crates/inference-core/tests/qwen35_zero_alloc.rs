//! Zero-allocation proof for a synthetic Qwen3.5 decode through exec-graph.
//! Asserts both `alloc_calls` and `live_bytes` are unchanged across prefill and
//! repeated decode after session build + warm-up; uses a synchronous
//! multi-worker pool double that reports 4 workers and allocates nothing.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

use backend_scalar::Scalar;
use inference_core::{Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits, Qwen35Config, Qwen35Ssm};
use platform_api::WorkerPool;

struct CountingAlloc;

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

static ALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
static LIVE_BYTES: AtomicU64 = AtomicU64::new(0);

// SAFETY: every method forwards to `System` with unchanged arguments and only
// updates bookkeeping atomics.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: layout is forwarded unchanged to the system allocator.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        ptr
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: layout is forwarded unchanged to the system allocator.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: ptr/layout come from a matching allocation in this wrapper.
        unsafe { System.dealloc(ptr, layout) };
        LIVE_BYTES.fetch_sub(layout.size() as u64, Ordering::Relaxed);
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: ptr/layout/new_size are forwarded to `System`.
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            LIVE_BYTES.fetch_sub(layout.size() as u64, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        }
        new_ptr
    }
}

/// Sequential multi-worker pool: reports 4 workers and runs tasks serially on
/// the caller, exercising the pooled graph paths without allocating.
struct SeqPool<const N: usize>;
impl<const N: usize> WorkerPool for SeqPool<N> {
    fn workers(&self) -> usize {
        N
    }
    fn run(&self, n_tasks: usize, f: &(dyn Fn(usize) + Sync)) {
        for i in 0..n_tasks {
            f(i);
        }
    }
}

const VOCAB: usize = 8;
const DIM: usize = 16;
const HIDDEN: usize = 24;
const N_LAYERS: usize = 2;
const MAX_SEQ: usize = 32;
const N_HEADS: usize = 2;
const N_KV_HEADS: usize = 1;
const HEAD_DIM: usize = 8;
const ROPE_DIMS: usize = 4;
const CONV_KERNEL: usize = 4;
const STATE: usize = 4;
const GROUPS: usize = 2;
const V_HEADS: usize = 2;
const INNER: usize = V_HEADS * STATE;

fn synthetic_config() -> Qwen35Config {
    let mut recurrent = [false; model_format::QWEN35_MAX_LAYERS];
    recurrent[0] = true;
    recurrent[1] = false;
    Qwen35Config {
        vocab_size: VOCAB,
        dim: DIM,
        hidden_dim: HIDDEN,
        n_layers: N_LAYERS,
        n_layers_all: N_LAYERS,
        n_heads: N_HEADS,
        n_kv_heads: N_KV_HEADS,
        head_dim: HEAD_DIM,
        rope_dims: ROPE_DIMS,
        rope_sections: [1, 1, 0, 0],
        rope_theta: 10_000.0,
        rms_eps: 1e-5,
        max_seq_len: MAX_SEQ,
        ssm: Qwen35Ssm {
            conv_kernel: CONV_KERNEL,
            state_size: STATE,
            groups: GROUPS,
            v_heads: V_HEADS,
            inner: INNER,
        },
        recurrent,
        tied_embeddings: true,
    }
}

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

/// Rotatable weight kinds (`blk.N.<kind>.weight`, plus `output.weight`).
const ROTATABLE: [&str; 11] = [
    "attn_q",
    "attn_k",
    "attn_v",
    "attn_qkv",
    "attn_qkv_gate",
    "attn_gate",
    "attn_output",
    "ffn_gate",
    "ffn_up",
    "ffn_down",
    "ssm_out",
];

fn rotatable(name: &str) -> bool {
    name.split('.')
        .nth(2)
        .is_some_and(|k| ROTATABLE.contains(&k))
}

fn build_synthetic_gguf(cfg: &Qwen35Config) -> Vec<u8> {
    build_synthetic_gguf_with(cfg, false, None)
}

/// `split` stores both projection pairs as two tensors. `rotation` stores the
/// projections as `Q8_0` and, when `true`, declares `prism.hadamard.*` on all
/// of them (numerics only matter for allocation here, so nothing is folded).
fn build_synthetic_gguf_with(cfg: &Qwen35Config, split: bool, rotation: Option<bool>) -> Vec<u8> {
    let mtp_fixture = cfg.n_layers_all > cfg.n_layers;
    let mut entries: Vec<(String, Vec<u64>, Vec<f32>)> = Vec::new();
    let mut seed = 100u64;
    entries.push((
        "token_embd.weight".into(),
        vec![cfg.dim as u64, cfg.vocab_size as u64],
        gen(1, cfg.vocab_size * cfg.dim, 0.2, 0.0),
    ));
    entries.push((
        "output_norm.weight".into(),
        vec![cfg.dim as u64],
        gen(2, cfg.dim, 0.05, 1.0),
    ));
    let key_dim = cfg.ssm.groups * cfg.ssm.state_size;
    let conv_channels = 2 * key_dim + cfg.ssm.inner;
    let qkvz_rows = conv_channels + cfg.ssm.inner;
    let attn_heads_dim = cfg.n_heads * cfg.head_dim;
    let kv_dim = cfg.n_kv_heads * cfg.head_dim;
    let add_mat = |entries: &mut Vec<(String, Vec<u64>, Vec<f32>)>,
                   name: String,
                   rows: usize,
                   cols: usize,
                   seed: &mut u64| {
        *seed += 1;
        entries.push((
            name,
            vec![cols as u64, rows as u64],
            gen(*seed, rows * cols, 0.08, 0.0),
        ));
    };
    for i in 0..cfg.n_layers {
        entries.push((
            format!("blk.{i}.attn_norm.weight"),
            vec![cfg.dim as u64],
            gen(10 + i as u64 * 30 + 1, cfg.dim, 0.05, 1.0),
        ));
        entries.push((
            format!("blk.{i}.post_attention_norm.weight"),
            vec![cfg.dim as u64],
            gen(10 + i as u64 * 30 + 2, cfg.dim, 0.05, 1.0),
        ));
        add_mat(
            &mut entries,
            format!("blk.{i}.ffn_gate.weight"),
            cfg.hidden_dim,
            cfg.dim,
            &mut seed,
        );
        add_mat(
            &mut entries,
            format!("blk.{i}.ffn_up.weight"),
            cfg.hidden_dim,
            cfg.dim,
            &mut seed,
        );
        add_mat(
            &mut entries,
            format!("blk.{i}.ffn_down.weight"),
            cfg.dim,
            cfg.hidden_dim,
            &mut seed,
        );
        if cfg.recurrent[i] {
            add_mat(
                &mut entries,
                format!("blk.{i}.attn_qkv_gate.weight"),
                qkvz_rows,
                cfg.dim,
                &mut seed,
            );
            entries.push((
                format!("blk.{i}.ssm_conv1d.weight"),
                vec![cfg.ssm.conv_kernel as u64, conv_channels as u64],
                gen(
                    100 + i as u64,
                    cfg.ssm.conv_kernel * conv_channels,
                    0.1,
                    0.0,
                ),
            ));
            entries.push((
                format!("blk.{i}.ssm_a"),
                vec![cfg.ssm.v_heads as u64],
                gen(200 + i as u64, cfg.ssm.v_heads, 0.05, -0.5),
            ));
            entries.push((
                format!("blk.{i}.ssm_dt.bias"),
                vec![cfg.ssm.v_heads as u64],
                gen(300 + i as u64, cfg.ssm.v_heads, 0.1, 0.0),
            ));
            add_mat(
                &mut entries,
                format!("blk.{i}.ssm_beta_alpha.weight"),
                cfg.ssm.v_heads * 2,
                cfg.dim,
                &mut seed,
            );
            entries.push((
                format!("blk.{i}.ssm_norm.weight"),
                vec![cfg.ssm.state_size as u64],
                gen(400 + i as u64, cfg.ssm.state_size, 0.05, 1.0),
            ));
            add_mat(
                &mut entries,
                format!("blk.{i}.ssm_out.weight"),
                cfg.dim,
                cfg.ssm.inner,
                &mut seed,
            );
        } else {
            add_mat(
                &mut entries,
                format!("blk.{i}.attn_q.weight"),
                attn_heads_dim * 2,
                cfg.dim,
                &mut seed,
            );
            add_mat(
                &mut entries,
                format!("blk.{i}.attn_k.weight"),
                kv_dim,
                cfg.dim,
                &mut seed,
            );
            add_mat(
                &mut entries,
                format!("blk.{i}.attn_v.weight"),
                kv_dim,
                cfg.dim,
                &mut seed,
            );
            entries.push((
                format!("blk.{i}.attn_q_norm.weight"),
                vec![cfg.head_dim as u64],
                gen(500 + i as u64, cfg.head_dim, 0.05, 1.0),
            ));
            entries.push((
                format!("blk.{i}.attn_k_norm.weight"),
                vec![cfg.head_dim as u64],
                gen(600 + i as u64, cfg.head_dim, 0.05, 1.0),
            ));
            add_mat(
                &mut entries,
                format!("blk.{i}.attn_output.weight"),
                cfg.dim,
                attn_heads_dim,
                &mut seed,
            );
        }
    }

    if cfg.n_layers_all > cfg.n_layers {
        let il = cfg.n_layers;
        for (suffix, seed) in [
            ("attn_norm.weight", 1000),
            ("post_attention_norm.weight", 1001),
            ("nextn.enorm.weight", 1002),
            ("nextn.hnorm.weight", 1003),
            ("nextn.shared_head_norm.weight", 1004),
        ] {
            entries.push((
                format!("blk.{il}.{suffix}"),
                vec![cfg.dim as u64],
                gen(seed, cfg.dim, 0.05, 1.0),
            ));
        }
        for (suffix, seed) in [("attn_q_norm.weight", 1005), ("attn_k_norm.weight", 1006)] {
            entries.push((
                format!("blk.{il}.{suffix}"),
                vec![cfg.head_dim as u64],
                gen(seed, cfg.head_dim, 0.05, 1.0),
            ));
        }
        add_mat(
            &mut entries,
            format!("blk.{il}.nextn.eh_proj.weight"),
            cfg.dim,
            2 * cfg.dim,
            &mut seed,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.attn_q.weight"),
            attn_heads_dim * 2,
            cfg.dim,
            &mut seed,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.attn_k.weight"),
            kv_dim,
            cfg.dim,
            &mut seed,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.attn_v.weight"),
            kv_dim,
            cfg.dim,
            &mut seed,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.attn_output.weight"),
            cfg.dim,
            attn_heads_dim,
            &mut seed,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.ffn_gate.weight"),
            cfg.hidden_dim,
            cfg.dim,
            &mut seed,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.ffn_up.weight"),
            cfg.hidden_dim,
            cfg.dim,
            &mut seed,
        );
        add_mat(
            &mut entries,
            format!("blk.{il}.ffn_down.weight"),
            cfg.dim,
            cfg.hidden_dim,
            &mut seed,
        );
    }

    if mtp_fixture {
        // Deterministic MTP fixture: zero trunk layer transforms preserve
        // the one-hot token embedding, so the target repeats the last
        // input token. The MTP head's eh_proj maps even token c -> c
        // (draft matches target) and odd token c -> (c+1)%VOCAB (first
        // draft mismatches), exercising accepted and rejected drafts
        // deterministically.
        let set = |entries: &mut Vec<(String, Vec<u64>, Vec<f32>)>, name: &str, data: Vec<f32>| {
            let e = entries
                .iter_mut()
                .find(|(n, _, _)| n == name)
                .unwrap_or_else(|| panic!("missing fixture tensor {name}"));
            e.2 = data;
        };
        let mut emb = vec![0f32; cfg.vocab_size * cfg.dim];
        for t in 0..cfg.vocab_size {
            emb[t * cfg.dim + t] = 1.0;
        }
        set(&mut entries, "token_embd.weight", emb);
        set(&mut entries, "output_norm.weight", vec![1.0f32; cfg.dim]);
        let names: Vec<String> = entries.iter().map(|(n, _, _)| n.clone()).collect();
        for name in names {
            if let Some(rest) = name.strip_prefix("blk.") {
                let Some((layers_str, suffix)) = rest.split_once('.') else {
                    continue;
                };
                let Ok(layer_idx) = layers_str.parse::<usize>() else {
                    continue;
                };
                if layer_idx < cfg.n_layers {
                    // Trunk matrices zero; norms stay positive generated.
                    if let Some(e) = entries.iter_mut().find(|(n, _, _)| *n == name) {
                        if e.1.len() == 2 {
                            e.2.fill(0.0);
                        }
                    }
                } else {
                    // MTP block: attention/FFN zero, eh_proj custom,
                    // every norm weight one.
                    if let Some(e) = entries.iter_mut().find(|(n, _, _)| *n == name) {
                        if e.1.len() == 1 {
                            e.2.fill(1.0);
                        } else if suffix == "nextn.eh_proj.weight" {
                            let rows = cfg.dim;
                            let cols = 2 * cfg.dim;
                            let mut w = vec![0f32; rows * cols];
                            for c in 0..cfg.vocab_size {
                                let target = if c % 2 == 0 {
                                    c
                                } else {
                                    (c + 1) % cfg.vocab_size
                                };
                                w[target * cols + c] = 1.0;
                            }
                            e.2 = w;
                        } else {
                            e.2.fill(0.0);
                        }
                    }
                }
            }
        }
    }

    let mut kv = Vec::new();
    kv_str(&mut kv, "general.architecture", "qwen35");
    kv_u32(&mut kv, "qwen35.block_count", cfg.n_layers_all as u32);
    kv_u32(&mut kv, "qwen35.context_length", cfg.max_seq_len as u32);
    kv_u32(&mut kv, "qwen35.embedding_length", cfg.dim as u32);
    kv_u32(&mut kv, "qwen35.feed_forward_length", cfg.hidden_dim as u32);
    kv_u32(&mut kv, "qwen35.attention.head_count", cfg.n_heads as u32);
    kv_u32(
        &mut kv,
        "qwen35.attention.head_count_kv",
        cfg.n_kv_heads as u32,
    );
    kv_u32(&mut kv, "qwen35.attention.key_length", cfg.head_dim as u32);
    kv_u32(
        &mut kv,
        "qwen35.attention.value_length",
        cfg.head_dim as u32,
    );
    kv_u32(
        &mut kv,
        "qwen35.nextn_predict_layers",
        (cfg.n_layers_all - cfg.n_layers) as u32,
    );
    kv_u32(&mut kv, "qwen35.rope.dimension_count", cfg.rope_dims as u32);
    kv_u32(
        &mut kv,
        "qwen35.ssm.conv_kernel",
        cfg.ssm.conv_kernel as u32,
    );
    kv_u32(&mut kv, "qwen35.ssm.state_size", cfg.ssm.state_size as u32);
    kv_u32(&mut kv, "qwen35.ssm.group_count", cfg.ssm.groups as u32);
    kv_u32(&mut kv, "qwen35.ssm.time_step_rank", cfg.ssm.v_heads as u32);
    kv_u32(&mut kv, "qwen35.ssm.inner_size", cfg.ssm.inner as u32);
    kv_f32(
        &mut kv,
        "qwen35.attention.layer_norm_rms_epsilon",
        cfg.rms_eps,
    );
    kv_f32(&mut kv, "qwen35.rope.freq_base", cfg.rope_theta);
    push_str(&mut kv, "qwen35.rope.dimension_sections");
    kv.extend_from_slice(&9u32.to_le_bytes());
    kv.extend_from_slice(&5u32.to_le_bytes());
    kv.extend_from_slice(&4u64.to_le_bytes());
    for &s in &cfg.rope_sections {
        kv.extend_from_slice(&(s as i32).to_le_bytes());
    }
    push_str(&mut kv, "qwen35.attention.recurrent_layers");
    kv.extend_from_slice(&9u32.to_le_bytes());
    kv.extend_from_slice(&7u32.to_le_bytes());
    kv.extend_from_slice(&(cfg.n_layers_all as u64).to_le_bytes());
    for i in 0..cfg.n_layers_all {
        kv.push(u8::from(cfg.recurrent[i]));
    }
    let tokens: Vec<String> = (0..cfg.vocab_size).map(|i| format!("t{i}")).collect();
    kv_str_array(&mut kv, "tokenizer.ggml.tokens", &tokens);
    let mut kv_count = 21u64;

    if split {
        for (merged, first, second, head_rows) in [
            ("attn_qkv_gate", "attn_qkv", "attn_gate", conv_channels),
            ("ssm_beta_alpha", "ssm_beta", "ssm_alpha", cfg.ssm.v_heads),
        ] {
            while let Some(i) = entries.iter().position(|e| e.0.contains(merged)) {
                let (name, dims, data) = entries.remove(i);
                let (head, tail) = data.split_at(head_rows * cfg.dim);
                for (k, (kind, part)) in [(first, head), (second, tail)].into_iter().enumerate() {
                    let rows = (part.len() / cfg.dim) as u64;
                    entries.insert(
                        i + k,
                        (
                            name.replace(merged, kind),
                            vec![dims[0], rows],
                            part.to_vec(),
                        ),
                    );
                }
            }
        }
    }
    // (GGML type id, bytes) per tensor.
    let encoded: Vec<(u32, Vec<u8>)> = entries
        .iter()
        .map(|(name, _, data)| {
            if rotation.is_none() || !rotatable(name) {
                return (0, data.iter().flat_map(|v| v.to_le_bytes()).collect());
            }
            let mut raw = Vec::new();
            for block in data.chunks_exact(32) {
                raw.extend_from_slice(&0x1c00u16.to_le_bytes()); // 2^-8
                raw.extend(block.iter().map(|v| (v * 256.0) as i8 as u8));
            }
            (8, raw)
        })
        .collect();
    if rotation == Some(true) {
        let names: Vec<String> = entries
            .iter()
            .map(|e| e.0.clone())
            .filter(|n| rotatable(n))
            .collect();
        kv_u32(&mut kv, "prism.hadamard.version", 1);
        kv_u32(&mut kv, "prism.hadamard.block_size", 4);
        kv_str(
            &mut kv,
            "prism.hadamard.transform",
            "normalized-sylvester-walsh-hadamard",
        );
        kv_str(&mut kv, "prism.hadamard.axis", "input-last-dimension");
        kv_str(&mut kv, "prism.hadamard.sign_mode", "explicit");
        push_str(&mut kv, "prism.hadamard.gdn_v_grouped");
        kv.extend_from_slice(&7u32.to_le_bytes());
        kv.push(1);
        let mut widths = vec![cfg.dim, cfg.hidden_dim, cfg.ssm.inner, attn_heads_dim];
        widths.sort_unstable();
        widths.dedup();
        for (key, values) in [
            (
                "prism.hadamard.sign_widths",
                widths.iter().map(|&w| w as i32).collect::<Vec<i32>>(),
            ),
            (
                "prism.hadamard.sign_values",
                (0..widths.iter().sum::<usize>())
                    .map(|i| if i % 3 == 0 { -1 } else { 1 })
                    .collect(),
            ),
        ] {
            push_str(&mut kv, key);
            kv.extend_from_slice(&9u32.to_le_bytes());
            kv.extend_from_slice(&5u32.to_le_bytes());
            kv.extend_from_slice(&(values.len() as u64).to_le_bytes());
            for v in values {
                kv.extend_from_slice(&v.to_le_bytes());
            }
        }
        kv_str_array(&mut kv, "prism.hadamard.weight_names", &names);
        kv_count += 9;
    }

    let mut offsets = Vec::new();
    let mut off = 0u64;
    for (_, raw) in &encoded {
        offsets.push(off);
        let bytes = raw.len() as u64;
        off = (off + bytes).div_ceil(32) * 32;
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    out.extend_from_slice(&kv_count.to_le_bytes());
    out.extend_from_slice(&kv);
    for (((name, dims, _), (ty, _)), offset) in entries.iter().zip(&encoded).zip(&offsets) {
        push_str(&mut out, name);
        out.extend_from_slice(&(dims.len() as u32).to_le_bytes());
        for &d in dims {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&ty.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
    }
    while !out.len().is_multiple_of(32) {
        out.push(0);
    }
    let data_start = out.len();
    for ((_, raw), offset) in encoded.iter().zip(offsets.iter()) {
        let want = data_start + *offset as usize;
        if out.len() < want {
            out.resize(want, 0);
        }
        out.extend_from_slice(raw);
    }
    out
}

/// Widths that are multiples of 32 so projections can be `Q8_0`, with
/// `v_heads = 3 * groups`.
fn quantized_config() -> Qwen35Config {
    let mut cfg = synthetic_config();
    cfg.dim = 32;
    cfg.hidden_dim = 32;
    cfg.head_dim = 16;
    cfg.ssm.state_size = 16;
    cfg.ssm.v_heads = 6;
    cfg.ssm.inner = 96;
    cfg
}

/// Session build (live bytes and planned bytes), then allocation-free prefill
/// and decode.
fn check_decode_allocates_nothing(bytes: &[u8]) -> (u64, u64) {
    let g = Gguf::parse(bytes, &Limits::default()).unwrap();
    let model = Model::load(&g).unwrap();
    let options = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len: 16,
        max_bytes: u64::MAX,
    };
    let planned = Session::plan(&model, &options).unwrap().total_bytes();
    let live_unbuilt = LIVE_BYTES.load(Ordering::Relaxed);
    let mut session = Session::new(&model, options).unwrap();
    let built = LIVE_BYTES.load(Ordering::Relaxed) - live_unbuilt;
    let backend = Scalar;
    let pool = SeqPool::<4>;
    let prompt = [1u32, 2, 5];
    // Warm up any lazy state.
    session
        .prefill(&prompt, &backend, &pool, &mut NoHook)
        .unwrap();
    session.decode(3, &backend, &pool, &mut NoHook).unwrap();

    session.reset();
    let live_before = LIVE_BYTES.load(Ordering::Relaxed);
    let calls_before = ALLOC_CALLS.load(Ordering::Relaxed);
    session
        .prefill(&prompt, &backend, &pool, &mut NoHook)
        .unwrap();
    let mut tok = 3u32;
    for _ in 0..8 {
        session.decode(tok, &backend, &pool, &mut NoHook).unwrap();
        tok = (tok + 1) % model.config.vocab_size as u32;
    }
    let live_after = LIVE_BYTES.load(Ordering::Relaxed);
    let calls_after = ALLOC_CALLS.load(Ordering::Relaxed);
    assert_eq!(
        live_before,
        live_after,
        "Qwen3.5 prefill/decode allocated {} net bytes",
        live_after as i128 - live_before as i128
    );
    assert_eq!(
        calls_before,
        calls_after,
        "Qwen3.5 prefill/decode performed {} allocation calls",
        calls_after - calls_before
    );
    (built, planned)
}

#[test]
fn synthetic_qwen35_decode_allocates_nothing() {
    check_decode_allocates_nothing(&build_synthetic_gguf(&synthetic_config()));
    check_decode_allocates_nothing(&build_synthetic_gguf_with(&synthetic_config(), true, None));
    let cfg = quantized_config();
    for split in [false, true] {
        let plain =
            check_decode_allocates_nothing(&build_synthetic_gguf_with(&cfg, split, Some(false)));
        let rotated =
            check_decode_allocates_nothing(&build_synthetic_gguf_with(&cfg, split, Some(true)));
        // One activation row of the widest rotated input, planned and real.
        let row = (cfg.ssm.inner * 4) as u64;
        assert_eq!(rotated.1 - plain.1, row, "planned bytes");
        assert_eq!(rotated.0 - plain.0, row, "allocated bytes");
    }
}
