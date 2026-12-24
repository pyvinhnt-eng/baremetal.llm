//! Synthetic Qwen3.5 GGUF with `TQ1_0` projections and widths that are
//! multiples of 256, optionally declaring an (identity-sign) Hadamard rotation.
//! Shared by the inference-core and OUNPU adapter tests; std only.

pub const DIM: usize = 256;
const HIDDEN: usize = 256;
const HEAD_DIM: usize = 128;
const STATE: usize = 128;
const GROUPS: usize = 2;
const V_HEADS: usize = 6;
pub const VOCAB: usize = 32;
pub const MAX_SEQ: usize = 64;

const F32: u32 = 0;
const TQ1_0: u32 = 34;
const Q3_K: u32 = 11;

#[derive(Clone, Copy, Debug)]
pub struct Tq1Fixture {
    /// Declare `prism.hadamard.*` over every quantized projection.
    pub rotated: bool,
    /// Store the recurrent input projection as `attn_qkv` + `attn_gate`.
    pub split: bool,
    /// Store `output.weight` as unrotated F32 instead of `TQ1_0`.
    pub f32_output: bool,
}

struct Entry {
    name: String,
    dims: Vec<u64>,
    ty: u32,
    data: Vec<u8>,
}

struct Builder {
    entries: Vec<Entry>,
    seed: u64,
}

impl Builder {
    fn next(&mut self) -> u64 {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.seed >> 33
    }

    fn floats(&mut self, n: usize, scale: f32, bias: f32) -> Vec<u8> {
        (0..n)
            .flat_map(|_| {
                let unit = (self.next() % 20001) as f32 / 10000.0 - 1.0;
                (bias + scale * unit).to_le_bytes()
            })
            .collect()
    }

    fn vector(&mut self, name: String, n: usize, scale: f32, bias: f32) {
        let data = self.floats(n, scale, bias);
        self.entries.push(Entry {
            name,
            dims: vec![n as u64],
            ty: F32,
            data,
        });
    }

    fn matrix(&mut self, name: String, ty: u32, rows: usize, cols: usize) {
        let data = match ty {
            F32 => self.floats(rows * cols, 0.05, 0.0),
            // 48 + 4 trit bytes (any value is valid) and a binary16 scale.
            TQ1_0 => {
                let mut out = Vec::new();
                for _ in 0..rows * cols / 256 {
                    out.extend((0..52).map(|_| (self.next() >> 7) as u8));
                    out.extend_from_slice(&0x2400u16.to_le_bytes()); // 2^-6
                }
                out
            }
            // `hmask`, quants, scales (any value is valid) and a binary16 scale.
            Q3_K => {
                let mut out = Vec::new();
                for _ in 0..rows * cols / 256 {
                    out.extend((0..108).map(|_| (self.next() >> 7) as u8));
                    out.extend_from_slice(&0x1800u16.to_le_bytes()); // 2^-9
                }
                out
            }
            other => panic!("no encoder for type {other}"),
        };
        self.entries.push(Entry {
            name,
            dims: vec![cols as u64, rows as u64],
            ty,
            data,
        });
    }
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

struct Meta {
    bytes: Vec<u8>,
    count: u64,
}

impl Meta {
    fn key(&mut self, key: &str, ty: u32) {
        put_str(&mut self.bytes, key);
        self.bytes.extend_from_slice(&ty.to_le_bytes());
        self.count += 1;
    }
    fn u32(&mut self, key: &str, v: u32) {
        self.key(key, 4);
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, key: &str, v: f32) {
        self.key(key, 6);
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }
    fn string(&mut self, key: &str, v: &str) {
        self.key(key, 8);
        put_str(&mut self.bytes, v);
    }
    fn array(&mut self, key: &str, elem: u32, len: usize) {
        self.key(key, 9);
        self.bytes.extend_from_slice(&elem.to_le_bytes());
        self.bytes.extend_from_slice(&(len as u64).to_le_bytes());
    }
    fn strings(&mut self, key: &str, v: &[String]) {
        self.array(key, 8, v.len());
        for s in v {
            put_str(&mut self.bytes, s);
        }
    }
}

impl Tq1Fixture {
    pub fn build(&self) -> Vec<u8> {
        self.build_with_head(if self.f32_output { F32 } else { TQ1_0 })
    }

    /// The same model with a `Q3_K` output head, as Loyal has.
    #[allow(dead_code)]
    pub fn build_q3_k_head(&self) -> Vec<u8> {
        self.build_with_head(Q3_K)
    }

    fn build_with_head(&self, output_ty: u32) -> Vec<u8> {
        let inner = V_HEADS * STATE;
        let channels = 2 * GROUPS * STATE + inner;
        let mut b = Builder {
            entries: Vec::new(),
            seed: 7,
        };
        let embd = b.floats(VOCAB * DIM, 0.5, 0.0);
        b.entries.push(Entry {
            name: "token_embd.weight".into(),
            dims: vec![DIM as u64, VOCAB as u64],
            ty: F32,
            data: embd,
        });
        b.matrix("output.weight".into(), output_ty, VOCAB, DIM);
        b.vector("output_norm.weight".into(), DIM, 0.1, 1.0);
        for i in 0..2 {
            let p = format!("blk.{i}.");
            b.vector(format!("{p}attn_norm.weight"), DIM, 0.1, 1.0);
            b.vector(format!("{p}post_attention_norm.weight"), DIM, 0.1, 1.0);
            b.matrix(format!("{p}ffn_gate.weight"), TQ1_0, HIDDEN, DIM);
            b.matrix(format!("{p}ffn_up.weight"), TQ1_0, HIDDEN, DIM);
            b.matrix(format!("{p}ffn_down.weight"), TQ1_0, DIM, HIDDEN);
            if i == 0 {
                if self.split {
                    b.matrix(format!("{p}attn_qkv.weight"), TQ1_0, channels, DIM);
                    b.matrix(format!("{p}attn_gate.weight"), TQ1_0, inner, DIM);
                } else {
                    let rows = channels + inner;
                    b.matrix(format!("{p}attn_qkv_gate.weight"), TQ1_0, rows, DIM);
                }
                b.matrix(format!("{p}ssm_beta_alpha.weight"), F32, 2 * V_HEADS, DIM);
                let conv = b.floats(4 * channels, 0.1, 0.0);
                b.entries.push(Entry {
                    name: format!("{p}ssm_conv1d.weight"),
                    dims: vec![4, channels as u64],
                    ty: F32,
                    data: conv,
                });
                b.vector(format!("{p}ssm_a"), V_HEADS, 0.05, -0.5);
                b.vector(format!("{p}ssm_dt.bias"), V_HEADS, 0.1, 0.0);
                b.vector(format!("{p}ssm_norm.weight"), STATE, 0.1, 1.0);
                b.matrix(format!("{p}ssm_out.weight"), TQ1_0, DIM, inner);
            } else {
                let heads = 2 * HEAD_DIM;
                b.matrix(format!("{p}attn_q.weight"), TQ1_0, 2 * heads, DIM);
                b.matrix(format!("{p}attn_k.weight"), TQ1_0, HEAD_DIM, DIM);
                b.matrix(format!("{p}attn_v.weight"), TQ1_0, HEAD_DIM, DIM);
                b.vector(format!("{p}attn_q_norm.weight"), HEAD_DIM, 0.1, 1.0);
                b.vector(format!("{p}attn_k_norm.weight"), HEAD_DIM, 0.1, 1.0);
                b.matrix(format!("{p}attn_output.weight"), TQ1_0, DIM, heads);
            }
        }

        let mut kv = Meta {
            bytes: Vec::new(),
            count: 0,
        };
        kv.string("general.architecture", "qwen35");
        for (key, v) in [
            ("block_count", 2),
            ("nextn_predict_layers", 0),
            ("context_length", MAX_SEQ),
            ("embedding_length", DIM),
            ("feed_forward_length", HIDDEN),
            ("attention.head_count", 2),
            ("attention.head_count_kv", 1),
            ("attention.key_length", HEAD_DIM),
            ("attention.value_length", HEAD_DIM),
            ("rope.dimension_count", 4),
            ("ssm.conv_kernel", 4),
            ("ssm.state_size", STATE),
            ("ssm.group_count", GROUPS),
            ("ssm.time_step_rank", V_HEADS),
            ("ssm.inner_size", inner),
        ] {
            kv.u32(&format!("qwen35.{key}"), v as u32);
        }
        kv.f32("qwen35.attention.layer_norm_rms_epsilon", 1e-5);
        kv.f32("qwen35.rope.freq_base", 10_000.0);
        kv.array("qwen35.rope.dimension_sections", 5, 4);
        for v in [1i32, 1, 0, 0] {
            kv.bytes.extend_from_slice(&v.to_le_bytes());
        }
        kv.array("qwen35.attention.recurrent_layers", 7, 2);
        kv.bytes.extend_from_slice(&[1, 0]);
        let tokens: Vec<String> = (0..VOCAB).map(|i| format!("t{i}")).collect();
        kv.strings("tokenizer.ggml.tokens", &tokens);
        if self.rotated {
            let names: Vec<String> = b
                .entries
                .iter()
                .filter(|e| e.ty == TQ1_0)
                .map(|e| e.name.clone())
                .collect();
            kv.u32("prism.hadamard.version", 1);
            kv.u32("prism.hadamard.block_size", 4);
            kv.string(
                "prism.hadamard.transform",
                "normalized-sylvester-walsh-hadamard",
            );
            kv.string("prism.hadamard.axis", "input-last-dimension");
            kv.string("prism.hadamard.sign_mode", "identity");
            kv.strings("prism.hadamard.weight_names", &names);
        }

        let mut out = Vec::new();
        out.extend_from_slice(b"GGUF");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&(b.entries.len() as u64).to_le_bytes());
        out.extend_from_slice(&kv.count.to_le_bytes());
        out.extend_from_slice(&kv.bytes);
        let mut offset = 0u64;
        for e in &b.entries {
            put_str(&mut out, &e.name);
            out.extend_from_slice(&(e.dims.len() as u32).to_le_bytes());
            for d in &e.dims {
                out.extend_from_slice(&d.to_le_bytes());
            }
            out.extend_from_slice(&e.ty.to_le_bytes());
            out.extend_from_slice(&offset.to_le_bytes());
            offset = (offset + e.data.len() as u64).next_multiple_of(32);
        }
        out.resize(out.len().next_multiple_of(32), 0);
        for e in &b.entries {
            out.extend_from_slice(&e.data);
            out.resize(out.len().next_multiple_of(32), 0);
        }
        out
    }
}
