//! `prism.hadamard.*` parsing: the valid forms and every rejection of
//! `docs/phase24/CONTRACT.md` §2, on both the mapped and header-only paths.

use compute::hadamard::{rotate_row, HeadPerm, Signs};
use model_format::hadamard::{from_gguf, from_header, Hadamard, SignMode};
use model_format::{Gguf, GgufError, Limits, TensorHeader};

#[derive(Clone)]
enum Val {
    U32(u32),
    Bool(bool),
    Str(String),
    I32s(Vec<i32>),
    Strs(Vec<String>),
}

#[derive(Clone)]
struct Model {
    kv: Vec<(String, Val)>,
    /// `(name, dims)`; F32.
    tensors: Vec<(String, Vec<u64>)>,
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u64).to_le_bytes());
    out.extend(s.as_bytes());
}

impl Model {
    fn valid() -> Self {
        let mut m = Model {
            kv: Vec::new(),
            tensors: Vec::new(),
        };
        m.set("general.architecture", s("qwen35"));
        m.set("qwen35.ssm.inner_size", Val::U32(12));
        m.set("qwen35.ssm.group_count", Val::U32(2));
        m.set("qwen35.ssm.time_step_rank", Val::U32(6));
        m.set("prism.hadamard.version", Val::U32(1));
        m.set("prism.hadamard.block_size", Val::U32(4));
        m.set(
            "prism.hadamard.transform",
            s("normalized-sylvester-walsh-hadamard"),
        );
        m.set("prism.hadamard.axis", s("input-last-dimension"));
        m.set("prism.hadamard.sign_mode", s("explicit-post"));
        m.set("prism.hadamard.sign_widths", Val::I32s(vec![8, 12]));
        m.set("prism.hadamard.sign_values", Val::I32s(signs(20)));
        m.set("prism.hadamard.gdn_v_grouped", Val::Bool(true));
        m.names(&[
            "blk.0.ssm_out.weight",
            "output.weight",
            "blk.0.ffn_gate.weight",
        ]);
        for (name, width) in [
            ("blk.0.ffn_gate.weight", 8),
            ("blk.0.ssm_out.weight", 12),
            ("output.weight", 8),
            ("token_embd.weight", 8),
        ] {
            m.tensors.push((name.into(), vec![width, 4]));
        }
        m
    }

    fn set(&mut self, key: &str, value: Val) {
        self.remove(key);
        self.kv.push((key.into(), value));
    }

    fn remove(&mut self, key: &str) {
        self.kv.retain(|(k, _)| k != key);
    }

    fn names(&mut self, names: &[&str]) {
        let names = names.iter().map(|n| n.to_string()).collect();
        self.set("prism.hadamard.weight_names", Val::Strs(names));
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = b"GGUF".to_vec();
        out.extend(3u32.to_le_bytes());
        out.extend((self.tensors.len() as u64).to_le_bytes());
        out.extend((self.kv.len() as u64).to_le_bytes());
        for (key, value) in &self.kv {
            put_str(&mut out, key);
            match value {
                Val::U32(v) => {
                    out.extend(4u32.to_le_bytes());
                    out.extend(v.to_le_bytes());
                }
                Val::Bool(v) => {
                    out.extend(7u32.to_le_bytes());
                    out.push(u8::from(*v));
                }
                Val::Str(v) => {
                    out.extend(8u32.to_le_bytes());
                    put_str(&mut out, v);
                }
                Val::I32s(v) => {
                    out.extend(9u32.to_le_bytes());
                    out.extend(5u32.to_le_bytes());
                    out.extend((v.len() as u64).to_le_bytes());
                    for x in v {
                        out.extend(x.to_le_bytes());
                    }
                }
                Val::Strs(v) => {
                    out.extend(9u32.to_le_bytes());
                    out.extend(8u32.to_le_bytes());
                    out.extend((v.len() as u64).to_le_bytes());
                    for x in v {
                        put_str(&mut out, x);
                    }
                }
            }
        }
        let mut offset = 0u64;
        for (name, dims) in &self.tensors {
            put_str(&mut out, name);
            out.extend((dims.len() as u32).to_le_bytes());
            for d in dims {
                out.extend(d.to_le_bytes());
            }
            out.extend(0u32.to_le_bytes());
            out.extend(offset.to_le_bytes());
            offset += (dims.iter().product::<u64>() * 4).next_multiple_of(32);
        }
        out.resize(out.len().next_multiple_of(32) + offset as usize, 0);
        out
    }
}

fn s(v: &str) -> Val {
    Val::Str(v.into())
}

fn signs(n: usize) -> Vec<i32> {
    (0..n).map(|i| if i % 3 == 0 { -1 } else { 1 }).collect()
}

/// Parses on both paths and checks that they agree.
fn parse(m: &Model) -> Result<Option<Hadamard>, GgufError> {
    let bytes = m.bytes();
    let g = Gguf::parse(&bytes, &Limits::default()).expect("container");
    let headers: Vec<TensorHeader<'_>> = g
        .tensors()
        .iter()
        .map(|t| TensorHeader {
            name: t.name,
            dims: t.dims,
            n_dims: t.n_dims,
        })
        .collect();
    let mapped = from_gguf(&g);
    let header = from_header(g.metadata(), &headers);
    assert_eq!(format!("{mapped:?}"), format!("{header:?}"));
    mapped
}

#[track_caller]
fn rejects(error: GgufError, edit: impl FnOnce(&mut Model)) {
    let mut m = Model::valid();
    edit(&mut m);
    assert_eq!(parse(&m).map(|_| ()), Err(error));
}

#[track_caller]
fn invalid(what: &'static str, edit: impl FnOnce(&mut Model)) {
    rejects(GgufError::InvalidConfig(what), edit);
}

#[test]
fn valid_model_describes_every_rotation() {
    let h = parse(&Model::valid()).unwrap().unwrap();
    assert_eq!(h.block_size(), 4);
    assert_eq!(h.sign_mode(), SignMode::ExplicitPost);
    assert!(h.gdn_v_grouped());
    assert_eq!(h.len(), 3);
    assert!(!h.is_empty());
    assert_eq!(
        h.names().collect::<Vec<_>>(),
        [
            "blk.0.ffn_gate.weight",
            "blk.0.ssm_out.weight",
            "output.weight"
        ]
    );
    let widths: Vec<usize> = h.sign_tables().map(|(w, _)| w).collect();
    assert_eq!(widths, [8, 12]);
    let table: Vec<i8> = signs(20).iter().map(|v| *v as i8).collect();
    assert_eq!(h.sign_table(8), Some(&table[..8]));
    assert_eq!(h.sign_table(12), Some(&table[8..]));
    assert_eq!(h.sign_table(4), None);

    let gate = h.rotation("blk.0.ffn_gate.weight").unwrap();
    assert_eq!(gate.signs, Signs::Post(&table[..8]));
    assert_eq!(gate.perm, None);
    assert_eq!(h.rotation("output.weight"), Some(gate));
    let out = h.rotation("blk.0.ssm_out.weight").unwrap();
    assert_eq!(
        out.perm,
        Some(HeadPerm {
            hd: 2,
            nk: 2,
            rep: 3
        })
    );
    assert!(rotate_row(&[1.0; 12], &mut [0.0; 12], &out));
    assert_eq!(h.rotation("token_embd.weight"), None);
    assert_eq!(h.rotation("blk.1.ffn_gate.weight"), None);
}

#[test]
fn identity_explicit_and_ungrouped() {
    let mut m = Model::valid();
    m.set("prism.hadamard.sign_mode", s("identity"));
    m.remove("prism.hadamard.sign_widths");
    m.remove("prism.hadamard.sign_values");
    m.remove("prism.hadamard.gdn_v_grouped");
    let h = parse(&m).unwrap().unwrap();
    assert!(!h.gdn_v_grouped());
    assert_eq!(h.sign_tables().count(), 0);
    let r = h.rotation("blk.0.ssm_out.weight").unwrap();
    assert_eq!((r.signs, r.perm), (Signs::Identity, None));

    let mut m = Model::valid();
    m.set("prism.hadamard.sign_mode", s("explicit"));
    let h = parse(&m).unwrap().unwrap();
    let r = h.rotation("output.weight").unwrap();
    assert!(matches!(r.signs, Signs::Pre(d) if d.len() == 8));
}

#[test]
fn every_allowed_kind() {
    let mut m = Model::valid();
    let names: Vec<String> = [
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
    ]
    .iter()
    .map(|k| format!("blk.17.{k}.weight"))
    .collect();
    m.tensors = names.iter().map(|n| (n.clone(), vec![8, 4])).collect();
    m.set("prism.hadamard.weight_names", Val::Strs(names));
    assert_eq!(parse(&m).unwrap().unwrap().len(), 10);
}

#[test]
fn no_rotation_keys_is_none_on_any_architecture() {
    for arch in ["qwen35", "llama"] {
        let mut m = Model::valid();
        m.kv.retain(|(k, _)| !k.starts_with("prism.hadamard."));
        m.set("general.architecture", s(arch));
        assert!(parse(&m).unwrap().is_none());
    }
}

#[test]
fn rejects_versions_and_unsupported_keys() {
    for version in [0, 2, 3] {
        invalid("prism.hadamard.version: only 1 is supported", |m| {
            m.set("prism.hadamard.version", Val::U32(version));
        });
    }
    for value in [true, false] {
        invalid("prism.hadamard.tied_output: not supported", |m| {
            m.set("prism.hadamard.tied_output", Val::Bool(value));
        });
    }
    invalid("prism.hadamard.inverse_weight_names: not supported", |m| {
        m.set(
            "prism.hadamard.inverse_weight_names",
            Val::Strs(vec!["token_embd.weight".into()]),
        );
    });
    invalid("prism.hadamard: unknown key", |m| {
        m.set("prism.hadamard.scale", Val::U32(1));
    });
    // A lone unknown key is still rotation metadata.
    invalid("prism.hadamard: unknown key", |m| {
        m.kv.retain(|(k, _)| !k.starts_with("prism.hadamard."));
        m.set("prism.hadamard.other", Val::U32(1));
    });
    invalid("prism.hadamard: unsupported architecture", |m| {
        m.set("general.architecture", s("llama"));
    });
}

#[test]
fn rejects_missing_and_mistyped_keys() {
    for key in [
        "general.architecture",
        "prism.hadamard.version",
        "prism.hadamard.block_size",
        "prism.hadamard.transform",
        "prism.hadamard.axis",
        "prism.hadamard.sign_mode",
        "prism.hadamard.sign_widths",
        "prism.hadamard.sign_values",
        "prism.hadamard.weight_names",
        "qwen35.ssm.inner_size",
        "qwen35.ssm.group_count",
        "qwen35.ssm.time_step_rank",
    ] {
        rejects(GgufError::MissingKey(key), |m| m.remove(key));
    }
    for key in [
        "general.architecture",
        "prism.hadamard.transform",
        "prism.hadamard.axis",
        "prism.hadamard.sign_mode",
        "prism.hadamard.sign_widths",
        "prism.hadamard.sign_values",
        "prism.hadamard.weight_names",
        "prism.hadamard.gdn_v_grouped",
    ] {
        rejects(GgufError::WrongKeyType(key), |m| m.set(key, Val::U32(1)));
    }
}

#[test]
fn rejects_unknown_transform_axis_and_mode() {
    invalid("prism.hadamard.transform: unknown", |m| {
        m.set("prism.hadamard.transform", s("walsh"));
    });
    invalid("prism.hadamard.axis: unknown", |m| {
        m.set("prism.hadamard.axis", s("output"));
    });
    invalid("prism.hadamard.sign_mode: unknown", |m| {
        m.set("prism.hadamard.sign_mode", s("implicit"));
    });
}

#[test]
fn rejects_bad_block_sizes() {
    for block in [0, 3, 12] {
        invalid("prism.hadamard.block_size: not a power of two", |m| {
            m.set("prism.hadamard.block_size", Val::U32(block));
        });
    }
}

#[test]
fn rejects_bad_names() {
    invalid("prism.hadamard.weight_names: empty list", |m| m.names(&[]));
    invalid("prism.hadamard.weight_names: empty name", |m| {
        m.names(&["output.weight", ""]);
    });
    invalid("prism.hadamard.weight_names: duplicate name", |m| {
        m.names(&["output.weight", "blk.0.ffn_gate.weight", "output.weight"]);
    });
    for name in [
        "token_embd.weight",
        "output.bias",
        "blk..ffn_gate.weight",
        "blk.x.ffn_gate.weight",
        "blk.0.ffn_gate.bias",
        "blk.0.ssm_beta.weight",
        "blk.0.ffn_gate_exps.weight",
        "blk.0.a.ffn_gate.weight",
        "ffn_gate.weight",
    ] {
        invalid("prism.hadamard.weight_names: kind not allowed", |m| {
            m.names(&[name]);
        });
    }
    invalid("prism.hadamard.weight_names: missing tensor", |m| {
        m.names(&["blk.1.ffn_gate.weight"]);
    });
}

#[test]
fn rejects_bad_tensor_shapes() {
    invalid("prism.hadamard: rotated tensor is not a matrix", |m| {
        m.tensors[0].1 = vec![8];
    });
    invalid(
        "prism.hadamard: input width not divisible by the block",
        |m| {
            m.tensors[0].1 = vec![6, 4];
        },
    );
    invalid("prism.hadamard: no sign table for an input width", |m| {
        m.tensors[0].1 = vec![16, 4];
    });
}

#[test]
fn rejects_bad_sign_tables() {
    let widths = "prism.hadamard.sign_widths";
    let values = "prism.hadamard.sign_values";
    for mode in ["explicit", "explicit-post"] {
        invalid("prism.hadamard.sign_widths: empty", |m| {
            m.set("prism.hadamard.sign_mode", s(mode));
            m.set(widths, Val::I32s(vec![]));
        });
    }
    invalid("prism.hadamard.sign_widths: duplicate width", |m| {
        m.set(widths, Val::I32s(vec![8, 8]));
        m.set(values, Val::I32s(signs(16)));
    });
    for bad in [0, -8, 6] {
        invalid("prism.hadamard.sign_widths: invalid width", |m| {
            m.set(widths, Val::I32s(vec![8, bad]));
        });
    }
    for bad in [0, 2, -2, 257] {
        invalid("prism.hadamard.sign_values: not +1 or -1", |m| {
            let mut v = signs(20);
            v[19] = bad;
            m.set(values, Val::I32s(v));
        });
    }
    for n in [19, 21, 0] {
        invalid("prism.hadamard.sign_values: length mismatch", |m| {
            m.set(values, Val::I32s(signs(n)));
        });
    }
}

#[test]
fn rejects_bad_grouped_head_geometry() {
    let bad = "prism.hadamard: bad grouped-head geometry";
    for (key, value) in [
        ("qwen35.ssm.inner_size", 0),
        ("qwen35.ssm.group_count", 0),
        ("qwen35.ssm.time_step_rank", 0),
        // inner % v_heads != 0
        ("qwen35.ssm.time_step_rank", 8),
        // v_heads % groups != 0
        ("qwen35.ssm.group_count", 4),
        // inner != ssm_out input width
        ("qwen35.ssm.inner_size", 24),
    ] {
        invalid(bad, |m| m.set(key, Val::U32(value)));
    }
}

#[test]
fn one_head_group_needs_no_permutation() {
    let mut m = Model::valid();
    m.set("qwen35.ssm.group_count", Val::U32(6));
    let h = parse(&m).unwrap().unwrap();
    assert_eq!(h.rotation("blk.0.ssm_out.weight").unwrap().perm, None);
}

/// `(name, dims, n_dims)`.
type Shape = (String, [u64; 4], u32);

/// Minimal GGUF header walk: the file cut after its metadata (with the tensor
/// count zeroed, so it parses alone) and every tensor's shape. It does not
/// depend on the reader knowing the tensor types.
fn split_header(path: &str) -> (Vec<u8>, Vec<Shape>) {
    use std::io::{BufReader, Read};

    struct Walk<R> {
        file: R,
        seen: Vec<u8>,
    }
    impl<R: Read> Walk<R> {
        fn take(&mut self, n: usize) -> &[u8] {
            let start = self.seen.len();
            self.seen.resize(start + n, 0);
            self.file.read_exact(&mut self.seen[start..]).unwrap();
            &self.seen[start..]
        }
        fn u32(&mut self) -> u32 {
            u32::from_le_bytes(self.take(4).try_into().unwrap())
        }
        fn u64(&mut self) -> u64 {
            u64::from_le_bytes(self.take(8).try_into().unwrap())
        }
        fn string(&mut self) -> String {
            let n = self.u64() as usize;
            String::from_utf8(self.take(n).to_vec()).unwrap()
        }
        fn value(&mut self, ty: u32) {
            match ty {
                0 | 1 | 7 => drop(self.take(1)),
                2 | 3 => drop(self.take(2)),
                4..=6 => drop(self.take(4)),
                10..=12 => drop(self.take(8)),
                8 => drop(self.string()),
                9 => {
                    let elem = self.u32();
                    for _ in 0..self.u64() {
                        self.value(elem);
                    }
                }
                _ => panic!("value type {ty}"),
            }
        }
    }

    let mut walk = Walk {
        file: BufReader::new(std::fs::File::open(path).unwrap()),
        seen: Vec::new(),
    };
    walk.take(8);
    let n_tensors = walk.u64();
    for _ in 0..walk.u64() {
        walk.string();
        let ty = walk.u32();
        walk.value(ty);
    }
    let mut metadata = walk.seen.clone();
    metadata[8..16].fill(0);
    let tensors = (0..n_tensors)
        .map(|_| {
            let name = walk.string();
            let n_dims = walk.u32();
            let mut dims = [0; 4];
            for d in dims.iter_mut().take(n_dims as usize) {
                *d = walk.u64();
            }
            walk.u32();
            walk.u64();
            (name, dims, n_dims)
        })
        .collect();
    (metadata, tensors)
}

/// `LOYAL_GGUF=/path/loyal-6gb.gguf cargo test --release -p model-format \
/// --test hadamard_metadata -- --ignored`
#[test]
#[ignore = "needs the Loyal 6GB model (LOYAL_GGUF)"]
fn loyal_header() {
    let path = std::env::var("LOYAL_GGUF").expect("LOYAL_GGUF");
    let (bytes, tensors) = split_header(&path);
    assert_eq!(tensors.len(), 851);
    let headers: Vec<TensorHeader<'_>> = tensors
        .iter()
        .map(|(name, dims, n_dims)| TensorHeader {
            name,
            dims: *dims,
            n_dims: *n_dims,
        })
        .collect();
    let g = Gguf::parse(&bytes, &Limits::default()).unwrap();
    let h = from_header(g.metadata(), &headers)
        .unwrap()
        .expect("rotated model");
    assert_eq!(h.len(), 400);
    assert_eq!(h.block_size(), 1024);
    assert_eq!(h.sign_mode(), SignMode::ExplicitPost);
    assert!(h.gdn_v_grouped());
    let widths: Vec<usize> = h.sign_tables().map(|(w, _)| w).collect();
    assert_eq!(widths, [5120, 6144, 17408]);
    let mut permuted = 0;
    for name in h.names() {
        let rotation = h.rotation(name).unwrap();
        let width = headers.iter().find(|t| t.name == name).unwrap().dims[0] as usize;
        assert!(rotation.fits(width), "{name}");
        if let Some(p) = rotation.perm {
            assert_eq!((p.hd, p.nk, p.rep), (128, 16, 3));
            permuted += 1;
        }
    }
    // ssm_out of the 48 DeltaNet layers (every 4th of 64 is attention).
    assert_eq!(permuted, 48);
}
