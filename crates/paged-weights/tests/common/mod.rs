#![allow(dead_code)]

use compute::GgmlType;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use storage_api::StorageError;

#[derive(Clone, Debug)]
pub enum Val {
    U8(u8),
    I8(i8),
    U32(u32),
    I32(i32),
    U64(u64),
    F32(f32),
    Str(String),
    StrArray(Vec<String>),
    I32Array(Vec<i32>),
    BoolArray(Vec<bool>),
}

pub type Kv = (String, Val);

fn push_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn encode_val(out: &mut Vec<u8>, v: &Val) {
    match v {
        Val::U8(x) => {
            out.extend_from_slice(&0u32.to_le_bytes());
            out.push(*x);
        }
        Val::I8(x) => {
            out.extend_from_slice(&1u32.to_le_bytes());
            out.push(*x as u8);
        }
        Val::U32(x) => {
            out.extend_from_slice(&4u32.to_le_bytes());
            out.extend_from_slice(&x.to_le_bytes());
        }
        Val::I32(x) => {
            out.extend_from_slice(&5u32.to_le_bytes());
            out.extend_from_slice(&x.to_le_bytes());
        }
        Val::U64(x) => {
            out.extend_from_slice(&10u32.to_le_bytes());
            out.extend_from_slice(&x.to_le_bytes());
        }
        Val::F32(x) => {
            out.extend_from_slice(&6u32.to_le_bytes());
            out.extend_from_slice(&x.to_le_bytes());
        }
        Val::Str(s) => {
            out.extend_from_slice(&8u32.to_le_bytes());
            push_str(out, s);
        }
        Val::StrArray(items) => {
            out.extend_from_slice(&9u32.to_le_bytes());
            out.extend_from_slice(&8u32.to_le_bytes());
            out.extend_from_slice(&(items.len() as u64).to_le_bytes());
            for s in items {
                push_str(out, s);
            }
        }
        Val::I32Array(items) => {
            out.extend_from_slice(&9u32.to_le_bytes());
            out.extend_from_slice(&5u32.to_le_bytes());
            out.extend_from_slice(&(items.len() as u64).to_le_bytes());
            for x in items {
                out.extend_from_slice(&x.to_le_bytes());
            }
        }
        Val::BoolArray(items) => {
            out.extend_from_slice(&9u32.to_le_bytes());
            out.extend_from_slice(&7u32.to_le_bytes());
            out.extend_from_slice(&(items.len() as u64).to_le_bytes());
            for x in items {
                out.push(u8::from(*x));
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct TensorSpec {
    pub name: String,
    pub dims: Vec<u64>,
    pub ty_id: u32,
    pub data: Vec<u8>,
    pub rel_offset: Option<u64>,
}

pub fn pattern(seed: u8, len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    let mut x = seed as u32 | 1;
    for _ in 0..len {
        x = x.wrapping_mul(1103515245).wrapping_add(12345);
        out.push((x >> 16) as u8);
    }
    out
}

pub fn tensor(name: &str, dims: &[u64], ty_id: u32, data: Vec<u8>) -> TensorSpec {
    TensorSpec {
        name: name.to_string(),
        dims: dims.to_vec(),
        ty_id,
        data,
        rel_offset: None,
    }
}

fn alignment_of(kvs: &[Kv]) -> u64 {
    for (k, v) in kvs {
        if k == "general.alignment" {
            if let Val::U32(a) = v {
                return *a as u64;
            }
        }
    }
    32
}

fn align_up(v: u64, a: u64) -> u64 {
    (v + a - 1) & !(a - 1)
}

/// Build one GGUF shard with the given KV entries and tensors.
pub fn build_shard(kvs: &[Kv], tensors: &[TensorSpec]) -> Vec<u8> {
    let align = alignment_of(kvs);
    let mut header = Vec::new();
    header.extend_from_slice(b"GGUF");
    header.extend_from_slice(&3u32.to_le_bytes());
    header.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    header.extend_from_slice(&(kvs.len() as u64).to_le_bytes());
    for (k, v) in kvs {
        push_str(&mut header, k);
        encode_val(&mut header, v);
    }
    // Assign offsets.
    let mut offsets = Vec::with_capacity(tensors.len());
    let mut cursor = 0u64;
    for t in tensors {
        let off = match t.rel_offset {
            Some(o) => o,
            None => align_up(cursor, align),
        };
        cursor = cursor.max(off.saturating_add(t.data.len() as u64));
        offsets.push(off);
    }
    for (t, off) in tensors.iter().zip(&offsets) {
        push_str(&mut header, &t.name);
        header.extend_from_slice(&(t.dims.len() as u32).to_le_bytes());
        for d in &t.dims {
            header.extend_from_slice(&d.to_le_bytes());
        }
        header.extend_from_slice(&t.ty_id.to_le_bytes());
        header.extend_from_slice(&off.to_le_bytes());
    }
    let data_start = align_up(header.len() as u64, align) as usize;
    header.resize(data_start, 0);
    let total = data_start + cursor as usize;
    header.resize(total, 0);
    for (t, off) in tensors.iter().zip(&offsets) {
        let at = data_start + *off as usize;
        header[at..at + t.data.len()].copy_from_slice(&t.data);
    }
    header
}

pub fn llama_kvs(
    vocab: usize,
    dim: u32,
    hidden: u32,
    layers: u32,
    heads: u32,
    kv_heads: u32,
) -> Vec<Kv> {
    let mut kvs = vec![
        (
            "general.architecture".to_string(),
            Val::Str("llama".to_string()),
        ),
        (
            "tokenizer.ggml.tokens".to_string(),
            Val::StrArray((0..vocab).map(|i| format!("t{i}")).collect()),
        ),
        ("llama.embedding_length".to_string(), Val::U32(dim)),
        ("llama.feed_forward_length".to_string(), Val::U32(hidden)),
        ("llama.block_count".to_string(), Val::U32(layers)),
        ("llama.attention.head_count".to_string(), Val::U32(heads)),
        (
            "llama.attention.head_count_kv".to_string(),
            Val::U32(kv_heads),
        ),
        ("llama.context_length".to_string(), Val::U32(128)),
        (
            "llama.attention.layer_norm_rms_epsilon".to_string(),
            Val::F32(1e-5),
        ),
    ];
    kvs.push((
        "llama.rope.dimension_count".to_string(),
        Val::U32(dim / heads),
    ));
    kvs
}

pub fn push_split(kvs: &mut Vec<Kv>, no: u16, count: u16, tensor_count: i32) {
    kvs.push(("split.no".to_string(), Val::U32(no as u32)));
    kvs.push(("split.count".to_string(), Val::U32(count as u32)));
    kvs.push(("split.tensors.count".to_string(), Val::I32(tensor_count)));
}

pub fn q4_0_rows(cols: usize, rows: usize, seed: u8) -> Vec<u8> {
    let rb = GgmlType::Q4_0.row_bytes(cols).unwrap();
    pattern(seed, rb * rows)
}

/// Synthetic 3-D expert stack tensor (`dims = [cols, rows, n_expert]`) with
/// deterministic per-expert bytes for the requested GGML element type.
pub fn expert_tensor(
    name: &str,
    n_expert: u32,
    rows: u32,
    cols: u32,
    ty_id: u32,
    seed: u8,
) -> TensorSpec {
    let ty = GgmlType::from_id(ty_id).expect("supported test type");
    let rb = ty.row_bytes(cols as usize).expect("block-aligned cols");
    let len = n_expert as usize * rows as usize * rb;
    tensor(
        name,
        &[cols as u64, rows as u64, n_expert as u64],
        ty_id,
        pattern(seed, len),
    )
}

/// Single-tensor synthetic GGUF containing a 3-D expert stack named "exps".
pub fn expert_gguf(n_expert: u32, rows: u32, cols: u32, ty_id: u32, seed: u8) -> Vec<u8> {
    build_shard(
        &[],
        &[expert_tensor("exps", n_expert, rows, cols, ty_id, seed)],
    )
}

/// Build a small valid llama model with one Q4_0 matrix `m` (rows=8, cols=64)
/// and one F32 vector `v` (len=64).
pub fn small_llama() -> Vec<u8> {
    let kvs = llama_kvs(8, 64, 32, 1, 2, 1);
    let tensors = vec![
        tensor("m", &[64, 8], 2, q4_0_rows(64, 8, 7)),
        tensor("v", &[64], 0, pattern(9, 64 * 4)),
    ];
    build_shard(&kvs, &tensors)
}

pub fn qwen35_kvs() -> Vec<Kv> {
    vec![
        (
            "general.architecture".to_string(),
            Val::Str("qwen35".to_string()),
        ),
        (
            "tokenizer.ggml.tokens".to_string(),
            Val::StrArray(vec!["a".to_string(), "b".to_string(), "c".to_string()]),
        ),
        ("qwen35.block_count".to_string(), Val::U32(1)),
        ("qwen35.nextn_predict_layers".to_string(), Val::U32(0)),
        ("qwen35.embedding_length".to_string(), Val::U32(8)),
        ("qwen35.feed_forward_length".to_string(), Val::U32(16)),
        ("qwen35.attention.head_count".to_string(), Val::U32(1)),
        ("qwen35.attention.head_count_kv".to_string(), Val::U32(1)),
        ("qwen35.attention.key_length".to_string(), Val::U32(8)),
        ("qwen35.attention.value_length".to_string(), Val::U32(8)),
        ("qwen35.rope.dimension_count".to_string(), Val::U32(4)),
        ("qwen35.rope.freq_base".to_string(), Val::F32(10_000_000.0)),
        (
            "qwen35.attention.layer_norm_rms_epsilon".to_string(),
            Val::F32(1e-6),
        ),
        ("qwen35.context_length".to_string(), Val::U32(128)),
        ("qwen35.ssm.conv_kernel".to_string(), Val::U32(4)),
        ("qwen35.ssm.state_size".to_string(), Val::U32(8)),
        ("qwen35.ssm.group_count".to_string(), Val::U32(1)),
        ("qwen35.ssm.time_step_rank".to_string(), Val::U32(1)),
        ("qwen35.ssm.inner_size".to_string(), Val::U32(8)),
        (
            "qwen35.rope.dimension_sections".to_string(),
            Val::I32Array(vec![2, 0, 0, 0]),
        ),
        (
            "qwen35.attention.recurrent_layers".to_string(),
            Val::BoolArray(vec![false]),
        ),
    ]
}

pub fn small_qwen35() -> Vec<u8> {
    let kvs = qwen35_kvs();
    let specs: Vec<(&str, Vec<u64>)> = vec![
        ("blk.0.attn_norm.weight", vec![8]),
        ("blk.0.post_attention_norm.weight", vec![8]),
        ("blk.0.ffn_gate.weight", vec![8, 16]),
        ("blk.0.ffn_up.weight", vec![8, 16]),
        ("blk.0.ffn_down.weight", vec![16, 8]),
        ("blk.0.attn_q.weight", vec![8, 16]),
        ("blk.0.attn_k.weight", vec![8, 8]),
        ("blk.0.attn_v.weight", vec![8, 8]),
        ("blk.0.attn_q_norm.weight", vec![8]),
        ("blk.0.attn_k_norm.weight", vec![8]),
        ("blk.0.attn_output.weight", vec![8, 8]),
    ];
    let mut tensors = Vec::new();
    for (i, (name, dims)) in specs.into_iter().enumerate() {
        let elems: usize = dims.iter().map(|&d| d as usize).product();
        tensors.push(tensor(name, &dims, 0, pattern(i as u8 + 1, elems * 4)));
    }
    build_shard(&kvs, &tensors)
}

/// In-memory shard store with optional read-log, fault injection and size
/// override, shared behind an Arc so tests can inspect it after moving a clone
/// into the provider.
#[derive(Debug)]
pub struct TestStoreState {
    pub shards: Vec<Vec<u8>>,
    pub reads: Vec<(u32, u64, usize)>,
    pub fail_read_number: Option<usize>,
    pub fail_error: Option<StorageError>,
    pub short_read_number: Option<usize>,
    pub size_delta: i64,
}

#[derive(Clone, Debug)]
pub struct SharedStore {
    pub state: Arc<std::sync::Mutex<TestStoreState>>,
}

impl SharedStore {
    pub fn new(shards: Vec<Vec<u8>>) -> Self {
        Self {
            state: Arc::new(std::sync::Mutex::new(TestStoreState {
                shards,
                reads: Vec::new(),
                fail_read_number: None,
                fail_error: None,
                short_read_number: None,
                size_delta: 0,
            })),
        }
    }

    pub fn reads(&self) -> Vec<(u32, u64, usize)> {
        self.state.lock().unwrap().reads.clone()
    }

    pub fn read_count(&self) -> usize {
        self.state.lock().unwrap().reads.len()
    }

    pub fn state(&self) -> std::sync::MutexGuard<'_, TestStoreState> {
        self.state.lock().unwrap()
    }
}

impl paged_weights::ShardStore for SharedStore {
    fn shard_count(&self) -> u32 {
        self.state.lock().unwrap().shards.len() as u32
    }

    fn size(&mut self, shard: u32) -> Result<u64, StorageError> {
        let st = self.state.lock().unwrap();
        let len = st
            .shards
            .get(shard as usize)
            .map(|s| s.len() as i64)
            .ok_or(StorageError::BadPath)?;
        let adj = len.saturating_add(st.size_delta);
        Ok(adj.max(0) as u64)
    }

    fn read_exact_at(
        &mut self,
        shard: u32,
        offset: u64,
        buf: &mut [u8],
    ) -> Result<(), StorageError> {
        let mut st = self.state.lock().unwrap();
        let index = st.reads.len() + 1;
        st.reads.push((shard, offset, buf.len()));
        if st.fail_read_number == Some(index) {
            return Err(st
                .fail_error
                .clone()
                .unwrap_or(StorageError::Device("injected")));
        }
        if st.short_read_number == Some(index) {
            return Err(StorageError::Corrupt(paged_weights::SHORT_READ));
        }
        let data = st.shards.get(shard as usize).ok_or(StorageError::BadPath)?;
        let start = usize::try_from(offset)
            .map_err(|_| StorageError::Corrupt(paged_weights::SHORT_READ))?;
        let end = start
            .checked_add(buf.len())
            .ok_or(StorageError::Corrupt(paged_weights::SHORT_READ))?;
        if end > data.len() {
            return Err(StorageError::Corrupt(paged_weights::SHORT_READ));
        }
        buf.copy_from_slice(&data[start..end]);
        Ok(())
    }
}

pub struct FlipCancel {
    pub flag: Arc<AtomicBool>,
    pub reads_before: AtomicUsize,
    pub store_reads: Arc<AtomicUsize>,
    pub flip_at: usize,
}

impl FlipCancel {
    pub fn new(flag: Arc<AtomicBool>, store_reads: Arc<AtomicUsize>, flip_at: usize) -> Self {
        Self {
            flag,
            reads_before: AtomicUsize::new(0),
            store_reads,
            flip_at,
        }
    }
}

impl paged_weights::CancelToken for FlipCancel {
    fn is_cancelled(&self) -> bool {
        let n = self.store_reads.load(Ordering::SeqCst);
        if n >= self.flip_at {
            self.flag.store(true, Ordering::SeqCst);
        }
        self.reads_before.store(n, Ordering::SeqCst);
        self.flag.load(Ordering::SeqCst)
    }
}
