//! A tiny Llama GGUF with `Q4_0`, `Q8_0` and `F32` matrices mixed.

use compute::GgmlType;

pub const VOCAB: usize = 64;
const DIM: usize = 64;
const HIDDEN: usize = 96;
const HEADS: usize = 4;
const KV_HEADS: usize = 2;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 >> 16
    }

    fn float(&mut self) -> f32 {
        (self.next() % 20001) as f32 / 10000.0 - 1.0
    }
}

/// Weight bytes of a `rows` x `cols` matrix: any quant bytes are valid.
pub fn matrix_bytes(seed: u64, ty: GgmlType, rows: usize, cols: usize) -> Vec<u8> {
    let mut rng = Rng(seed | 1);
    if ty == GgmlType::F32 {
        return (0..rows * cols)
            .flat_map(|_| (rng.float() * 0.05).to_le_bytes())
            .collect();
    }
    let (block, bytes, scale_at, scale) = match ty {
        // Scales 2^-6 to 2^-9 as binary16.
        GgmlType::Q4_0 => (32, 18, 0, 0x2400u16),
        GgmlType::Q8_0 => (32, 34, 0, 0x1c00),
        GgmlType::TQ1_0 => (256, 54, 52, 0x2400),
        other => panic!("no encoder for {other:?}"),
    };
    let mut out = Vec::new();
    for _ in 0..rows * cols / block {
        let mut b: Vec<u8> = (0..bytes).map(|_| rng.next() as u8).collect();
        let s = scale + (rng.next() % 1024) as u16;
        b[scale_at..scale_at + 2].copy_from_slice(&s.to_le_bytes());
        out.extend(b);
    }
    out
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

/// Two layers; each type is used by some matrix, and `F32` by others.
pub fn mixed_llama() -> Vec<u8> {
    mixed_llama_of(VOCAB)
}

/// [`mixed_llama`] with `vocab` tokens, for a caller with a byte tokenizer.
pub fn mixed_llama_of(vocab: usize) -> Vec<u8> {
    use GgmlType::{F32, Q4_0, Q8_0};
    let kv_dim = DIM / HEADS * KV_HEADS;
    // Name, type, rows, columns (1 row: a vector).
    let mut tensors: Vec<(String, GgmlType, usize, usize)> = vec![
        ("token_embd.weight".into(), F32, vocab, DIM),
        ("output.weight".into(), Q8_0, vocab, DIM),
        ("output_norm.weight".into(), F32, 1, DIM),
    ];
    for (i, [qkv, o, gate, down]) in [[Q4_0, Q4_0, Q4_0, Q8_0], [Q8_0, F32, Q4_0, Q4_0]]
        .into_iter()
        .enumerate()
    {
        let p = format!("blk.{i}.");
        tensors.push((format!("{p}attn_norm.weight"), F32, 1, DIM));
        tensors.push((format!("{p}attn_q.weight"), qkv, DIM, DIM));
        tensors.push((format!("{p}attn_k.weight"), qkv, kv_dim, DIM));
        tensors.push((format!("{p}attn_v.weight"), qkv, kv_dim, DIM));
        tensors.push((format!("{p}attn_output.weight"), o, DIM, DIM));
        tensors.push((format!("{p}ffn_norm.weight"), F32, 1, DIM));
        tensors.push((format!("{p}ffn_gate.weight"), gate, HIDDEN, DIM));
        tensors.push((format!("{p}ffn_up.weight"), gate, HIDDEN, DIM));
        tensors.push((format!("{p}ffn_down.weight"), down, DIM, HIDDEN));
    }
    let mut kv = Vec::new();
    let mut count = 0u64;
    let mut key = |kv: &mut Vec<u8>, name: &str, ty: u32| {
        put_str(kv, name);
        kv.extend_from_slice(&ty.to_le_bytes());
        count += 1;
    };
    key(&mut kv, "general.architecture", 8);
    put_str(&mut kv, "llama");
    for (name, v) in [
        ("context_length", 64),
        ("embedding_length", DIM),
        ("block_count", 2),
        ("feed_forward_length", HIDDEN),
        ("attention.head_count", HEADS),
        ("attention.head_count_kv", KV_HEADS),
        ("rope.dimension_count", DIM / HEADS),
    ] {
        key(&mut kv, &format!("llama.{name}"), 4);
        kv.extend_from_slice(&(v as u32).to_le_bytes());
    }
    key(&mut kv, "llama.attention.layer_norm_rms_epsilon", 6);
    kv.extend_from_slice(&1e-5f32.to_le_bytes());
    key(&mut kv, "tokenizer.ggml.tokens", 9);
    kv.extend_from_slice(&8u32.to_le_bytes());
    kv.extend_from_slice(&(vocab as u64).to_le_bytes());
    for i in 0..vocab {
        put_str(&mut kv, &format!("t{i}"));
    }

    let data: Vec<Vec<u8>> = tensors
        .iter()
        .enumerate()
        .map(|(i, &(_, ty, rows, cols))| matrix_bytes(100 + i as u64, ty, rows, cols))
        .collect();
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&kv);
    let mut offset = 0u64;
    for ((name, ty, rows, cols), data) in tensors.iter().zip(&data) {
        put_str(&mut out, name);
        let dims: &[usize] = if *rows == 1 {
            &[*cols]
        } else {
            &[*cols, *rows]
        };
        out.extend_from_slice(&(dims.len() as u32).to_le_bytes());
        for &d in dims {
            out.extend_from_slice(&(d as u64).to_le_bytes());
        }
        out.extend_from_slice(&ty.id().to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset = (offset + data.len() as u64).next_multiple_of(32);
    }
    out.resize(out.len().next_multiple_of(32), 0);
    for d in &data {
        out.extend_from_slice(d);
        out.resize(out.len().next_multiple_of(32), 0);
    }
    out
}
