//! Phase 21 X7: Qwen3.5 projection-only acceleration on the shared dispatch
//! path. Projection MatMul nodes route through `MatMulPrepared`; DeltaNet,
//! conv/recurrent state, attention, norms and MTP remain on the CPU.

use std::cell::RefCell;
use std::rc::Rc;

use backend_api::{
    AcceleratorBackend, BackendError, BufferRequest, Capabilities, DeviceClass, FallbackMode,
    FallbackPolicy, FenceId, FenceState, GraphIo, GraphOp, OpGraph, Submission, TensorHandle,
    Timeout, WeightRequest,
};
use backend_scalar::Scalar;
use inference_core::conversation::{Conversation, Recovery};
use inference_core::memory::BackendMemory;
use inference_core::{
    AcceleratorConfig, AcceleratorDetachOutcome, AcceleratorFailure, AcceleratorFailureReason,
    InferenceError, KvType, Model, NoHook, PlacementMode, PlacementPolicy, Sampler, SamplerConfig,
    Session, SessionOptions,
};
use mock_accel::{MockAccel, MockConfig, MockI8Capabilities};
use model_format::{Gguf, Limits, Qwen35Config, Qwen35Ssm};
use platform_api::InlinePool;

const VOCAB: usize = 16;
const DIM: usize = 32;
const HIDDEN: usize = 32;
const N_LAYERS: usize = 2;
const MAX_SEQ: usize = 32;
const N_HEADS: usize = 2;
const N_KV_HEADS: usize = 1;
const HEAD_DIM: usize = 16;
const ROPE_DIMS: usize = 8;
const CONV_KERNEL: usize = 4;
const STATE: usize = 4;
const GROUPS: usize = 2;
const V_HEADS: usize = 8;
const INNER: usize = V_HEADS * STATE;

#[derive(Clone, Debug, Default)]
struct Control {
    fail_next_submit: bool,
    prepare_calls: u64,
    allocate_calls: u64,
    free_calls: u64,
    live_bytes: u64,
    submitted_ops: u64,
    non_prepared_ops: u64,
}

struct RecordingBackend {
    inner: MockAccel,
    control: Rc<RefCell<Control>>,
}

impl RecordingBackend {
    fn new(config: MockConfig, control: Rc<RefCell<Control>>) -> Self {
        Self {
            inner: MockAccel::new(config),
            control,
        }
    }

    fn refresh(&self) {
        let mut ctl = self.control.borrow_mut();
        ctl.live_bytes = self.inner.live_bytes();
    }
}

impl AcceleratorBackend for RecordingBackend {
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }

    fn device_class(&self) -> DeviceClass {
        AcceleratorBackend::device_class(&self.inner)
    }

    fn allocate(&mut self, request: BufferRequest) -> Result<TensorHandle, BackendError> {
        let result = AcceleratorBackend::allocate(&mut self.inner, request);
        if result.is_ok() {
            self.control.borrow_mut().allocate_calls += 1;
        }
        self.refresh();
        result
    }

    fn free(&mut self, handle: TensorHandle) -> Result<(), BackendError> {
        let result = AcceleratorBackend::free(&mut self.inner, handle);
        if result.is_ok() {
            self.control.borrow_mut().free_calls += 1;
        }
        self.refresh();
        result
    }

    fn write(&mut self, handle: TensorHandle, offset: u64, src: &[u8]) -> Result<(), BackendError> {
        AcceleratorBackend::write(&mut self.inner, handle, offset, src)
    }

    fn read(&self, handle: TensorHandle, offset: u64, dst: &mut [u8]) -> Result<(), BackendError> {
        AcceleratorBackend::read(&self.inner, handle, offset, dst)
    }

    fn submit_graph(
        &mut self,
        graph: &OpGraph<'_>,
        io: &mut dyn GraphIo,
        policy: FallbackPolicy,
    ) -> Result<Submission, BackendError> {
        {
            let mut ctl = self.control.borrow_mut();
            ctl.submitted_ops += graph.len() as u64;
            for op in graph.ops {
                if !matches!(op, GraphOp::MatMulPrepared { .. }) {
                    ctl.non_prepared_ops += 1;
                }
            }
            if ctl.fail_next_submit {
                ctl.fail_next_submit = false;
                return Err(BackendError::Device("injected qwen test failure"));
            }
        }
        AcceleratorBackend::submit_graph(&mut self.inner, graph, io, policy)
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        AcceleratorBackend::poll(&self.inner, fence)
    }

    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError> {
        AcceleratorBackend::wait(&mut self.inner, fence, timeout)
    }

    fn prepared_weight_bytes(&self, request: &WeightRequest) -> Result<u64, BackendError> {
        AcceleratorBackend::prepared_weight_bytes(&self.inner, request)
    }

    fn prepare_weight(
        &mut self,
        request: &WeightRequest,
        data: &[u8],
    ) -> Result<TensorHandle, BackendError> {
        let result = AcceleratorBackend::prepare_weight(&mut self.inner, request, data);
        if result.is_ok() {
            self.control.borrow_mut().prepare_calls += 1;
        }
        self.refresh();
        result
    }
}

struct SimpleMemory {
    charged: Rc<RefCell<u64>>,
}

impl BackendMemory for SimpleMemory {
    fn admit_and_charge(&mut self, bytes: u64) -> bool {
        *self.charged.borrow_mut() += bytes;
        true
    }
    fn release(&mut self, bytes: u64) {
        *self.charged.borrow_mut() -= bytes;
    }
}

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

struct Entry {
    name: String,
    dims: Vec<u64>,
    ty: u32,
    data: Vec<u8>,
}

fn matrix_bytes(ty: u32, rows: usize, cols: usize, seed: u64) -> Vec<u8> {
    if ty == 0 {
        gen(seed, rows * cols, 0.08, 0.0)
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    } else {
        let mut out = vec![0u8; rows * (cols / 32) * 34];
        for row in 0..rows {
            for block in 0..cols / 32 {
                let base = row * (cols / 32) * 34 + block * 34;
                let scale = if (row + block + seed as usize).is_multiple_of(2) {
                    0x3800u16
                } else {
                    0x3400
                };
                out[base..base + 2].copy_from_slice(&scale.to_le_bytes());
                for i in 0..32 {
                    let q = (((row * 5 + block * 3 + i + seed as usize) % 19) as i32 - 9) as i8;
                    out[base + 2 + i] = q as u8;
                }
            }
        }
        out
    }
}

fn build_synthetic_gguf(cfg: &Qwen35Config, projection_ty: u32) -> Vec<u8> {
    build_synthetic_gguf_with(cfg, projection_ty, false, false)
}

/// Rewrites one F32 matrix entry as two, cut after `rows` rows.
fn split_entry(entries: &mut Vec<Entry>, merged: &str, first: &str, second: &str, rows: usize) {
    let i = entries
        .iter()
        .position(|e| e.name.ends_with(merged))
        .unwrap();
    let e = entries.remove(i);
    let cols = e.dims[0] as usize;
    let (head, tail) = e.data.split_at(rows * cols * 4);
    for (k, (suffix, data)) in [(first, head), (second, tail)].into_iter().enumerate() {
        entries.insert(
            i + k,
            Entry {
                name: e.name.replace(merged, suffix),
                dims: vec![cols as u64, (data.len() / 4 / cols) as u64],
                ty: e.ty,
                data: data.to_vec(),
            },
        );
    }
}

/// `rotated` declares an identity `prism.hadamard.*` rotation of every
/// quantized projection (beta/alpha stays F32: it may not be listed).
fn build_synthetic_gguf_with(
    cfg: &Qwen35Config,
    projection_ty: u32,
    split: bool,
    rotated: bool,
) -> Vec<u8> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut seed = 100u64;
    entries.push(Entry {
        name: "token_embd.weight".into(),
        dims: vec![cfg.dim as u64, cfg.vocab_size as u64],
        ty: 0,
        data: gen(1, cfg.vocab_size * cfg.dim, 0.2, 0.0)
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect(),
    });
    entries.push(Entry {
        name: "output_norm.weight".into(),
        dims: vec![cfg.dim as u64],
        ty: 0,
        data: gen(2, cfg.dim, 0.05, 1.0)
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect(),
    });
    let key_dim = cfg.ssm.groups * cfg.ssm.state_size;
    let conv_channels = 2 * key_dim + cfg.ssm.inner;
    let qkvz_rows = conv_channels + cfg.ssm.inner;
    let attn_heads_dim = cfg.n_heads * cfg.head_dim;
    let kv_dim = cfg.n_kv_heads * cfg.head_dim;
    let add_mat = |entries: &mut Vec<Entry>,
                   name: String,
                   rows: usize,
                   cols: usize,
                   ty: u32,
                   seed: &mut u64| {
        *seed += 1;
        entries.push(Entry {
            name,
            dims: vec![cols as u64, rows as u64],
            ty,
            data: matrix_bytes(ty, rows, cols, *seed),
        });
    };
    for i in 0..cfg.n_layers {
        for (suffix, seed_v) in [
            ("attn_norm.weight", 10 + i as u64 * 30 + 1),
            ("post_attention_norm.weight", 10 + i as u64 * 30 + 2),
        ] {
            entries.push(Entry {
                name: format!("blk.{i}.{suffix}"),
                dims: vec![cfg.dim as u64],
                ty: 0,
                data: gen(seed_v, cfg.dim, 0.05, 1.0)
                    .iter()
                    .flat_map(|v| v.to_le_bytes())
                    .collect(),
            });
        }
        add_mat(
            &mut entries,
            format!("blk.{i}.ffn_gate.weight"),
            cfg.hidden_dim,
            cfg.dim,
            projection_ty,
            &mut seed,
        );
        add_mat(
            &mut entries,
            format!("blk.{i}.ffn_up.weight"),
            cfg.hidden_dim,
            cfg.dim,
            projection_ty,
            &mut seed,
        );
        add_mat(
            &mut entries,
            format!("blk.{i}.ffn_down.weight"),
            cfg.dim,
            cfg.hidden_dim,
            projection_ty,
            &mut seed,
        );
        if cfg.recurrent[i] {
            add_mat(
                &mut entries,
                format!("blk.{i}.attn_qkv_gate.weight"),
                qkvz_rows,
                cfg.dim,
                projection_ty,
                &mut seed,
            );
            entries.push(Entry {
                name: format!("blk.{i}.ssm_conv1d.weight"),
                dims: vec![cfg.ssm.conv_kernel as u64, conv_channels as u64],
                ty: 0,
                data: gen(
                    100 + i as u64,
                    cfg.ssm.conv_kernel * conv_channels,
                    0.1,
                    0.0,
                )
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
            });
            entries.push(Entry {
                name: format!("blk.{i}.ssm_a"),
                dims: vec![cfg.ssm.v_heads as u64],
                ty: 0,
                data: gen(200 + i as u64, cfg.ssm.v_heads, 0.05, -0.5)
                    .iter()
                    .flat_map(|v| v.to_le_bytes())
                    .collect(),
            });
            entries.push(Entry {
                name: format!("blk.{i}.ssm_dt.bias"),
                dims: vec![cfg.ssm.v_heads as u64],
                ty: 0,
                data: gen(300 + i as u64, cfg.ssm.v_heads, 0.1, 0.0)
                    .iter()
                    .flat_map(|v| v.to_le_bytes())
                    .collect(),
            });
            add_mat(
                &mut entries,
                format!("blk.{i}.ssm_beta_alpha.weight"),
                cfg.ssm.v_heads * 2,
                cfg.dim,
                projection_ty,
                &mut seed,
            );
            entries.push(Entry {
                name: format!("blk.{i}.ssm_norm.weight"),
                dims: vec![cfg.ssm.state_size as u64],
                ty: 0,
                data: gen(400 + i as u64, cfg.ssm.state_size, 0.05, 1.0)
                    .iter()
                    .flat_map(|v| v.to_le_bytes())
                    .collect(),
            });
            add_mat(
                &mut entries,
                format!("blk.{i}.ssm_out.weight"),
                cfg.dim,
                cfg.ssm.inner,
                projection_ty,
                &mut seed,
            );
        } else {
            add_mat(
                &mut entries,
                format!("blk.{i}.attn_q.weight"),
                attn_heads_dim * 2,
                cfg.dim,
                projection_ty,
                &mut seed,
            );
            add_mat(
                &mut entries,
                format!("blk.{i}.attn_k.weight"),
                kv_dim,
                cfg.dim,
                projection_ty,
                &mut seed,
            );
            add_mat(
                &mut entries,
                format!("blk.{i}.attn_v.weight"),
                kv_dim,
                cfg.dim,
                projection_ty,
                &mut seed,
            );
            for (suffix, seed_v) in [
                ("attn_q_norm.weight", 500 + i as u64),
                ("attn_k_norm.weight", 600 + i as u64),
            ] {
                entries.push(Entry {
                    name: format!("blk.{i}.{suffix}"),
                    dims: vec![cfg.head_dim as u64],
                    ty: 0,
                    data: gen(seed_v, cfg.head_dim, 0.05, 1.0)
                        .iter()
                        .flat_map(|v| v.to_le_bytes())
                        .collect(),
                });
            }
            add_mat(
                &mut entries,
                format!("blk.{i}.attn_output.weight"),
                cfg.dim,
                attn_heads_dim,
                projection_ty,
                &mut seed,
            );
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
        split_entry(
            &mut entries,
            "attn_qkv_gate.weight",
            "attn_qkv.weight",
            "attn_gate.weight",
            conv_channels,
        );
        split_entry(
            &mut entries,
            "ssm_beta_alpha.weight",
            "ssm_beta.weight",
            "ssm_alpha.weight",
            cfg.ssm.v_heads,
        );
    }

    if rotated {
        for e in &mut entries {
            if e.name.contains("ssm_beta_alpha") {
                let (rows, cols) = (e.dims[1] as usize, e.dims[0] as usize);
                e.ty = 0;
                e.data = matrix_bytes(0, rows, cols, 77);
            }
        }
        let names: Vec<String> = entries
            .iter()
            .filter(|e| e.ty == projection_ty && e.name != "token_embd.weight")
            .map(|e| e.name.clone())
            .collect();
        kv_u32(&mut kv, "prism.hadamard.version", 1);
        kv_u32(&mut kv, "prism.hadamard.block_size", 4);
        kv_str(
            &mut kv,
            "prism.hadamard.transform",
            "normalized-sylvester-walsh-hadamard",
        );
        kv_str(&mut kv, "prism.hadamard.axis", "input-last-dimension");
        kv_str(&mut kv, "prism.hadamard.sign_mode", "identity");
        kv_str_array(&mut kv, "prism.hadamard.weight_names", &names);
        kv_count += 6;
    }

    let mut offsets = Vec::new();
    let mut off = 0u64;
    for e in &entries {
        offsets.push(off);
        off = (off + e.data.len() as u64).div_ceil(32) * 32;
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    out.extend_from_slice(&kv_count.to_le_bytes());
    out.extend_from_slice(&kv);
    for (e, offset) in entries.iter().zip(offsets.iter()) {
        push_str(&mut out, &e.name);
        out.extend_from_slice(&(e.dims.len() as u32).to_le_bytes());
        for &d in &e.dims {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&e.ty.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
    }
    while !out.len().is_multiple_of(32) {
        out.push(0);
    }
    let data_start = out.len();
    for (e, offset) in entries.iter().zip(offsets.iter()) {
        let want = data_start + *offset as usize;
        if out.len() < want {
            out.resize(want, 0);
        }
        out.extend_from_slice(&e.data);
    }
    out
}

fn load_qwen(bytes: &[u8]) -> (Gguf<'_>, Qwen35Config, Model<'_>) {
    let cfg = synthetic_config();
    let gguf = Gguf::parse(bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    (gguf, cfg, model)
}

fn mock_config(q8_f32: bool) -> MockConfig {
    MockConfig {
        capabilities: MockI8Capabilities {
            q8_0_f32_activation: q8_f32,
            ..MockI8Capabilities::default()
        },
        ..MockConfig::default()
    }
}

fn opts() -> SessionOptions {
    SessionOptions {
        context_len: MAX_SEQ,
        max_bytes: u64::MAX,
        kv_type: KvType::F32,
    }
}

fn assert_bits_equal(a: &[f32], b: &[f32]) {
    assert_eq!(a.len(), b.len());
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        assert_eq!(x.to_bits(), y.to_bits(), "value {i}: {x} != {y}");
    }
}

fn recurrent_lengths(cfg: &Qwen35Config) -> (usize, usize) {
    let rec_layers = cfg.recurrent[..cfg.n_layers].iter().filter(|r| **r).count();
    let conv_channels = 2 * cfg.ssm.groups * cfg.ssm.state_size + cfg.ssm.inner;
    (
        rec_layers * cfg.ssm.v_heads * cfg.ssm.state_size * cfg.ssm.state_size,
        rec_layers * conv_channels * (cfg.ssm.conv_kernel - 1),
    )
}

#[test]
fn exact_f32_qwen35_projections_match_cpu_logits_and_state_bit_for_bit() {
    let cfg = synthetic_config();
    let bytes = build_synthetic_gguf(&cfg, 0);
    let (_gguf, cfg, model) = load_qwen(&bytes);
    let prompt = [1u32, 2, 3, 5, 7];

    let mut cpu = Session::new(&model, opts()).unwrap();
    cpu.prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let mut logits = vec![cpu.logits().to_vec()];
    let mut tok = argsort_argmax(cpu.logits());
    let mut tokens = vec![tok];
    for _ in 0..4 {
        cpu.decode(tok, &Scalar, &InlinePool, &mut NoHook).unwrap();
        logits.push(cpu.logits().to_vec());
        tok = argsort_argmax(cpu.logits());
        tokens.push(tok);
    }

    let control = Rc::new(RefCell::new(Control::default()));
    let charged = Rc::new(RefCell::new(0u64));
    let backend = RecordingBackend::new(mock_config(false), control.clone());
    let config = AcceleratorConfig {
        allow_f32_matmul: true,
        allow_numeric_change: true,
        fallback: FallbackPolicy::DISABLED,
        ..AcceleratorConfig::default()
    };
    let plan = Session::plan_with_accelerator(&model, &opts(), &backend, &config).unwrap();
    assert_eq!(
        plan.accelerator().prepared_weight_count(),
        14 // 1 recurrent (6) + 1 attention (7) + output (1)
    );
    let mut accel = Session::new(&model, opts()).unwrap();
    let report = accel
        .attach_accelerator(
            Box::new(backend),
            config,
            Box::new(SimpleMemory {
                charged: charged.clone(),
            }),
        )
        .unwrap();
    assert_eq!(report.prepared_weights, 14);
    accel
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_bits_equal(accel.logits(), &logits[0]);
    let mut tok = argsort_argmax(accel.logits());
    assert_eq!(tok, tokens[0]);
    for step in 0..4 {
        accel
            .decode(tok, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        assert_bits_equal(accel.logits(), &logits[step + 1]);
        tok = argsort_argmax(accel.logits());
        assert_eq!(tok, tokens[step + 1]);
    }
    assert_eq!(accel.op_counters(), cpu.op_counters());
    assert_eq!(accel.fallback_counts().total(), 0);
    let sched = accel.schedule_stats();
    assert_eq!(sched.fallback_nodes, 0);
    assert_eq!(sched.placed_nodes, sched.executed_nodes);
    let exec_report = accel.backend_execution_report();
    assert_eq!(exec_report.backend_id, Some(1));
    assert_eq!(
        exec_report.matmul_ops_per_backend[1],
        cpu.op_counters().matmul
    );
    assert_eq!(exec_report.matmul_ops_per_backend[0], 0);
    assert!(exec_report.node_ops_per_backend[0] > 0);
    assert!(exec_report.node_ops_per_backend[1] > 0);
    assert!(control.borrow().submitted_ops > 0);
    assert_eq!(
        control.borrow().non_prepared_ops,
        0,
        "only projection MatMulPrepared ops may reach the accelerator"
    );

    // Recurrent DeltaNet state and causal-conv history are identical; the
    // attention KV cache is exercised through the exact logits above.
    let (rec_len, conv_len) = recurrent_lengths(&cfg);
    let mut cpu_rec = vec![0f32; rec_len];
    let mut cpu_conv = vec![0f32; conv_len];
    let mut acc_rec = vec![0f32; rec_len];
    let mut acc_conv = vec![0f32; conv_len];
    assert!(cpu.copy_qwen35_recurrent_state(&mut cpu_rec, &mut cpu_conv));
    assert!(accel.copy_qwen35_recurrent_state(&mut acc_rec, &mut acc_conv));
    assert_bits_equal(&acc_rec, &cpu_rec);
    assert_bits_equal(&acc_conv, &cpu_conv);
    assert!(cpu_rec.iter().any(|v| *v != 0.0));
    assert!(cpu_conv.iter().any(|v| *v != 0.0));

    let detach = accel.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(detach.freed_handles, 16);
    assert_eq!(detach.released_bytes, report.total_charged_bytes);
    assert_eq!(*charged.borrow(), 0);
    assert_eq!(control.borrow().live_bytes, 0);
}

#[test]
fn rotated_model_with_an_accelerator_stays_on_the_cpu() {
    let cfg = synthetic_config();
    let bytes = build_synthetic_gguf_with(&cfg, 8, false, true);
    let (_gguf, _, model) = load_qwen(&bytes);
    let unrotated = build_synthetic_gguf_with(&cfg, 8, false, false);
    let (_gu, _, unrotated) = load_qwen(&unrotated);
    let prompt = [1u32, 2, 3, 5, 7];
    let run = |session: &mut Session<'_, '_>| {
        session
            .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        let mut logits = session.logits().to_vec();
        for tok in [3u32, 4] {
            session
                .decode(tok, &Scalar, &InlinePool, &mut NoHook)
                .unwrap();
            logits.extend_from_slice(session.logits());
        }
        logits
    };
    let expected = run(&mut Session::new(&model, opts()).unwrap());
    assert_ne!(
        expected,
        run(&mut Session::new(&unrotated, opts()).unwrap()),
        "the fixture's rotation must matter"
    );

    for fallback in [
        FallbackPolicy::DISABLED,
        FallbackPolicy::PER_OP_ALLOW_NUMERIC_CHANGE,
    ] {
        let control = Rc::new(RefCell::new(Control::default()));
        let charged = Rc::new(RefCell::new(0u64));
        let backend = RecordingBackend::new(mock_config(true), control.clone());
        let config = AcceleratorConfig {
            allow_f32_matmul: true,
            allow_q8_0_f32_matmul: true,
            allow_numeric_change: true,
            fallback,
            ..AcceleratorConfig::default()
        };
        let plan = Session::plan_with_accelerator(&model, &opts(), &backend, &config);
        let prepared = plan.map(|p| p.accelerator().prepared_weight_count());
        let mut session = Session::new(&model, opts()).unwrap();
        let attached = session.attach_accelerator(
            Box::new(backend),
            config,
            Box::new(SimpleMemory {
                charged: charged.clone(),
            }),
        );
        println!(
            "{fallback:?}: planned weights {prepared:?}, attach {:?}",
            attached.as_ref().map(|r| r.prepared_weights)
        );
        if let Ok(report) = attached {
            assert_eq!(report.prepared_weights, 0);
        }
        assert_bits_equal(&run(&mut session), &expected);
        assert_eq!(control.borrow().submitted_ops, 0);
    }
}

#[test]
fn split_projections_stay_on_the_cpu_and_match_merged_bit_for_bit() {
    let cfg = synthetic_config();
    let merged = build_synthetic_gguf(&cfg, 0);
    let split = build_synthetic_gguf_with(&cfg, 0, true, false);
    let (_gm, _, merged) = load_qwen(&merged);
    let (_gs, _, split) = load_qwen(&split);
    let prompt = [1u32, 2, 3, 5, 7];
    let run = |session: &mut Session<'_, '_>| {
        session
            .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
            .unwrap();
        let mut logits = vec![session.logits().to_vec()];
        for tok in [3u32, 4] {
            session
                .decode(tok, &Scalar, &InlinePool, &mut NoHook)
                .unwrap();
            logits.push(session.logits().to_vec());
        }
        logits
    };
    let expected = run(&mut Session::new(&merged, opts()).unwrap());

    let control = Rc::new(RefCell::new(Control::default()));
    let charged = Rc::new(RefCell::new(0u64));
    let backend = RecordingBackend::new(mock_config(false), control.clone());
    let config = AcceleratorConfig {
        allow_f32_matmul: true,
        allow_numeric_change: true,
        fallback: FallbackPolicy {
            mode: FallbackMode::PerOp,
            ..FallbackPolicy::DISABLED
        },
        ..AcceleratorConfig::default()
    };
    let plan = Session::plan_with_accelerator(&split, &opts(), &backend, &config).unwrap();
    // The two split pairs of the single recurrent layer are not prepared.
    assert_eq!(plan.accelerator().prepared_weight_count(), 12);
    let mut accel = Session::new(&split, opts()).unwrap();
    accel
        .attach_accelerator(
            Box::new(backend),
            config,
            Box::new(SimpleMemory {
                charged: charged.clone(),
            }),
        )
        .unwrap();
    for (got, want) in run(&mut accel).iter().zip(&expected) {
        assert_bits_equal(got, want);
    }
    assert!(control.borrow().submitted_ops > 0);
    // Two matmul nodes of the recurrent layer are planned on the CPU.
    let report = accel.backend_execution_report();
    assert!(report.matmul_ops_per_backend[0] > 0);
    assert!(report.matmul_ops_per_backend[1] > 0);
}

#[test]
fn qwen35_recurrent_state_never_enters_accelerator_ops_and_stays_bit_identical() {
    let cfg = synthetic_config();
    let bytes = build_synthetic_gguf(&cfg, 0);
    let (_gguf, cfg, model) = load_qwen(&bytes);
    let prompt = [1u32, 2, 3, 4];
    let next = 5u32;

    let mut cpu = Session::new(&model, opts()).unwrap();
    cpu.prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let prefill_logits = cpu.logits().to_vec();
    cpu.decode(next, &Scalar, &InlinePool, &mut NoHook).unwrap();
    let decode_logits = cpu.logits().to_vec();
    let (rec_len, conv_len) = recurrent_lengths(&cfg);
    let mut cpu_rec = vec![0f32; rec_len];
    let mut cpu_conv = vec![0f32; conv_len];
    assert!(cpu.copy_qwen35_recurrent_state(&mut cpu_rec, &mut cpu_conv));

    let control = Rc::new(RefCell::new(Control::default()));
    let charged = Rc::new(RefCell::new(0u64));
    let backend = RecordingBackend::new(mock_config(false), control.clone());
    let config = AcceleratorConfig {
        allow_f32_matmul: true,
        allow_numeric_change: true,
        fallback: FallbackPolicy::DISABLED,
        ..AcceleratorConfig::default()
    };
    let mut accel = Session::new(&model, opts()).unwrap();
    let report = accel
        .attach_accelerator(
            Box::new(backend),
            config,
            Box::new(SimpleMemory {
                charged: charged.clone(),
            }),
        )
        .unwrap();
    assert_eq!(report.prepared_weights, 14);
    accel
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_bits_equal(accel.logits(), &prefill_logits);
    accel
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_bits_equal(accel.logits(), &decode_logits);

    let mut acc_rec = vec![0f32; rec_len];
    let mut acc_conv = vec![0f32; conv_len];
    assert!(accel.copy_qwen35_recurrent_state(&mut acc_rec, &mut acc_conv));
    assert_bits_equal(&acc_rec, &cpu_rec);
    assert_bits_equal(&acc_conv, &cpu_conv);
    assert!(cpu_rec.iter().any(|v| *v != 0.0));
    assert!(cpu_conv.iter().any(|v| *v != 0.0));

    let ctl = control.borrow().clone();
    assert!(ctl.submitted_ops > 0);
    assert_eq!(
        ctl.non_prepared_ops, 0,
        "DeltaNet/Conv/recurrent state and attention ops must stay on CPU"
    );
    assert_eq!(
        ctl.prepare_calls, 14,
        "only projection weights may be prepared"
    );
    assert_eq!(accel.fallback_counts().total(), 0);
    assert_eq!(
        accel.detach_accelerator().unwrap().outcome,
        AcceleratorDetachOutcome::Released
    );
    assert_eq!(*charged.borrow(), 0);
    assert_eq!(control.borrow().live_bytes, 0);
}

#[test]
fn q8_f32_failure_is_typed_and_rolls_back_qwen_conversation() {
    let cfg = synthetic_config();
    let bytes = build_synthetic_gguf(&cfg, 8);
    let (_gguf, cfg, model) = load_qwen(&bytes);
    let control = Rc::new(RefCell::new(Control::default()));
    let charged = Rc::new(RefCell::new(0u64));
    let backend = RecordingBackend::new(mock_config(true), control.clone());
    let config = AcceleratorConfig {
        allow_q8_0_f32_matmul: true,
        allow_numeric_change: true,
        fallback: FallbackPolicy::PER_OP_ALLOW_NUMERIC_CHANGE,
        ..AcceleratorConfig::default()
    };
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator(
            Box::new(backend),
            config,
            Box::new(SimpleMemory {
                charged: charged.clone(),
            }),
        )
        .unwrap();
    let sampler = Sampler::new(SamplerConfig::GREEDY, cfg.vocab_size);
    let mut conv = Conversation::new(session, &Scalar, &InlinePool, sampler, None);
    conv.begin_user_turn(&[1, 2, 3]).unwrap();
    assert_eq!(conv.prefill_step(3).unwrap(), 3);
    conv.finish_turn().unwrap();
    let committed = conv.session().position();
    assert_eq!(committed, 3);
    let (rec_len, conv_len) = recurrent_lengths(&cfg);
    let mut boundary_rec = vec![0f32; rec_len];
    let mut boundary_conv = vec![0f32; conv_len];
    assert!(conv
        .session()
        .copy_qwen35_recurrent_state(&mut boundary_rec, &mut boundary_conv));

    conv.begin_user_turn(&[4]).unwrap();
    assert_eq!(conv.prefill_step(1).unwrap(), 1);
    assert_eq!(conv.session().position(), 4);
    let _first = conv.decode_step().unwrap();
    control.borrow_mut().fail_next_submit = true;
    let err = conv.decode_step().unwrap_err();
    assert_eq!(
        err,
        InferenceError::Accelerator(AcceleratorFailure {
            backend_id: 1,
            reason: AcceleratorFailureReason::NumericalRefusal,
        })
    );
    assert_eq!(conv.session().position(), committed);
    assert_eq!(conv.take_recovery(), Some(Recovery::Recovered));
    assert_eq!(conv.session().fallback_counts().total(), 0);
    let mut restored_rec = vec![0f32; rec_len];
    let mut restored_conv = vec![0f32; conv_len];
    assert!(conv
        .session()
        .copy_qwen35_recurrent_state(&mut restored_rec, &mut restored_conv));
    assert_bits_equal(&restored_rec, &boundary_rec);
    assert_bits_equal(&restored_conv, &boundary_conv);
    assert_eq!(control.borrow().free_calls, 0);
    assert!(*charged.borrow() > 0);
}

fn argsort_argmax(v: &[f32]) -> u32 {
    let mut best = 0usize;
    for i in 1..v.len() {
        if v[i] > v[best] {
            best = i;
        }
    }
    best as u32
}

#[test]
fn policy_prefill_gpu_preferred_decode_cpu_only_is_independent_on_qwen35() {
    let cfg = synthetic_config();
    let bytes = build_synthetic_gguf(&cfg, 0);
    let (_gguf, cfg, model) = load_qwen(&bytes);
    let prompt = [1u32, 2, 3];
    let next = 4u32;
    let mut cpu = Session::new(&model, opts()).unwrap();
    cpu.prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    let prefill_logits = cpu.logits().to_vec();
    cpu.decode(next, &Scalar, &InlinePool, &mut NoHook).unwrap();
    let decode_logits = cpu.logits().to_vec();
    let (rec_len, conv_len) = recurrent_lengths(&cfg);
    let mut cpu_rec = vec![0f32; rec_len];
    let mut cpu_conv = vec![0f32; conv_len];
    assert!(cpu.copy_qwen35_recurrent_state(&mut cpu_rec, &mut cpu_conv));

    let control = Rc::new(RefCell::new(Control::default()));
    let charged = Rc::new(RefCell::new(0u64));
    let config = MockConfig {
        device_class: DeviceClass::Gpu,
        ..mock_config(false)
    };
    let backend = RecordingBackend::new(config, control.clone());
    let accel_config = AcceleratorConfig {
        allow_f32_matmul: true,
        allow_numeric_change: true,
        ..AcceleratorConfig::default()
    };
    let policy = PlacementPolicy::with_modes(PlacementMode::GpuPreferred, PlacementMode::CpuOnly);
    let mut session = Session::new(&model, opts()).unwrap();
    session
        .attach_accelerator_with_policy(
            Box::new(backend),
            accel_config,
            Box::new(SimpleMemory {
                charged: charged.clone(),
            }),
            policy,
        )
        .unwrap();
    session
        .prefill(&prompt, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_bits_equal(session.logits(), &prefill_logits);
    let after_prefill = session.backend_execution_report();
    assert!(after_prefill.matmul_ops_per_backend[1] > 0);
    session
        .decode(next, &Scalar, &InlinePool, &mut NoHook)
        .unwrap();
    assert_bits_equal(session.logits(), &decode_logits);
    let after_decode = session.backend_execution_report();
    assert_eq!(
        after_decode.matmul_ops_per_backend[1], after_prefill.matmul_ops_per_backend[1],
        "decode placement is CPU-only and must add no accelerator matmuls"
    );
    let mut acc_rec = vec![0f32; rec_len];
    let mut acc_conv = vec![0f32; conv_len];
    assert!(session.copy_qwen35_recurrent_state(&mut acc_rec, &mut acc_conv));
    assert_bits_equal(&acc_rec, &cpu_rec);
    assert_bits_equal(&acc_conv, &cpu_conv);
    let detach = session.detach_accelerator().unwrap();
    assert_eq!(detach.outcome, AcceleratorDetachOutcome::Released);
    assert_eq!(*charged.borrow(), 0);
    assert_eq!(control.borrow().live_bytes, 0);
}
