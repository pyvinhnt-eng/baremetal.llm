//! `prism.hadamard.*` metadata (`docs/phase24/CONTRACT.md` §2): parsing,
//! validation and the per-tensor rotation lookup.
//!
//! Both [`from_gguf`] (mapped file) and [`from_header`] (paged/streaming) run
//! the same validation. A file with no `prism.hadamard.*` key yields `None`;
//! a file with any such key is either fully described or rejected.

use alloc::string::String;
use alloc::vec::Vec;

use compute::hadamard::{HeadPerm, Rotation, Signs};

use crate::{
    meta_u64, Gguf, GgufError, MetaArray, MetaValue, TensorHeader, VALUE_TYPE_INT32,
    VALUE_TYPE_STRING,
};

const PREFIX: &str = "prism.hadamard.";
const VERSION: &str = "prism.hadamard.version";
const BLOCK_SIZE: &str = "prism.hadamard.block_size";
const TRANSFORM: &str = "prism.hadamard.transform";
const AXIS: &str = "prism.hadamard.axis";
const SIGN_MODE: &str = "prism.hadamard.sign_mode";
const SIGN_WIDTHS: &str = "prism.hadamard.sign_widths";
const SIGN_VALUES: &str = "prism.hadamard.sign_values";
const WEIGHT_NAMES: &str = "prism.hadamard.weight_names";
const GDN_V_GROUPED: &str = "prism.hadamard.gdn_v_grouped";

/// Tensor kinds (`blk.N.<kind>.weight`) that may be rotated.
const KINDS: [&str; 11] = [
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

/// `prism.hadamard.sign_mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignMode {
    Identity,
    Explicit,
    ExplicitPost,
}

#[derive(Debug)]
struct Weight {
    name: String,
    width: usize,
    /// Set for `ssm_out` when the file says `gdn_v_grouped`.
    perm: Option<HeadPerm>,
}

/// Validated, owned description of a model's activation rotation.
#[derive(Debug)]
pub struct Hadamard {
    block_size: usize,
    sign_mode: SignMode,
    /// `(width, ±1 table)`; empty in identity mode.
    tables: Vec<(usize, Vec<i8>)>,
    gdn_v_grouped: bool,
    /// Sorted by name.
    weights: Vec<Weight>,
}

impl Hadamard {
    pub fn block_size(&self) -> usize {
        self.block_size
    }

    pub fn sign_mode(&self) -> SignMode {
        self.sign_mode
    }

    pub fn gdn_v_grouped(&self) -> bool {
        self.gdn_v_grouped
    }

    /// `(input width, ±1 table)` in file order; empty in identity mode.
    pub fn sign_tables(&self) -> impl Iterator<Item = (usize, &[i8])> {
        self.tables.iter().map(|(w, t)| (*w, t.as_slice()))
    }

    pub fn sign_table(&self, width: usize) -> Option<&[i8]> {
        self.sign_tables()
            .find(|(w, _)| *w == width)
            .map(|(_, t)| t)
    }

    /// Number of rotated weights.
    pub fn len(&self) -> usize {
        self.weights.len()
    }

    /// Always `false`: an empty name list is rejected.
    pub fn is_empty(&self) -> bool {
        self.weights.is_empty()
    }

    /// Rotated tensor names, sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.weights.iter().map(|w| w.name.as_str())
    }

    /// The rotation of the matmul input of tensor `name`, or `None` if that
    /// tensor is not rotated. O(log n).
    pub fn rotation(&self, name: &str) -> Option<Rotation<'_>> {
        self.rotation_at(self.index_of(name)?)
    }

    /// Position of a rotated tensor for [`Self::rotation_at`]. O(log n).
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.weights
            .binary_search_by(|w| w.name.as_str().cmp(name))
            .ok()
    }

    /// [`Self::rotation`] by [`Self::index_of`] position.
    pub fn rotation_at(&self, index: usize) -> Option<Rotation<'_>> {
        let weight = self.weights.get(index)?;
        let signs = match self.sign_mode {
            SignMode::Identity => Signs::Identity,
            SignMode::Explicit => Signs::Pre(self.sign_table(weight.width)?),
            SignMode::ExplicitPost => Signs::Post(self.sign_table(weight.width)?),
        };
        Some(Rotation {
            block_size: self.block_size,
            signs,
            perm: weight.perm,
        })
    }
}

/// Reads the rotation of a parsed GGUF.
pub fn from_gguf(g: &Gguf<'_>) -> Result<Option<Hadamard>, GgufError> {
    if !is_rotated(g.metadata()) {
        return Ok(None);
    }
    let mut headers = Vec::new();
    headers
        .try_reserve_exact(g.tensors().len())
        .map_err(|_| GgufError::AllocFailed)?;
    headers.extend(g.tensors().iter().map(|t| TensorHeader {
        name: t.name,
        dims: t.dims,
        n_dims: t.n_dims,
    }));
    from_header(g.metadata(), &headers)
}

/// [`from_gguf`] for header-only callers.
pub fn from_header<'a>(
    metadata: &[(&str, MetaValue<'a>)],
    tensors: &[TensorHeader<'_>],
) -> Result<Option<Hadamard>, GgufError> {
    if !is_rotated(metadata) {
        return Ok(None);
    }
    check_keys(metadata)?;
    let get = |key: &str| metadata.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let req = |key: &'static str| get(key).ok_or(GgufError::MissingKey(key));

    match req("general.architecture")? {
        MetaValue::Str("qwen35") => {}
        MetaValue::Str(_) => return Err(invalid("prism.hadamard: unsupported architecture")),
        _ => return Err(GgufError::WrongKeyType("general.architecture")),
    }
    if meta_u64(req(VERSION)?, VERSION)? != 1 {
        return Err(invalid("prism.hadamard.version: only 1 is supported"));
    }
    let block_size = usize::try_from(meta_u64(req(BLOCK_SIZE)?, BLOCK_SIZE)?)
        .ok()
        .filter(|b| b.is_power_of_two())
        .ok_or(invalid("prism.hadamard.block_size: not a power of two"))?;
    let string = |key: &'static str| match req(key)? {
        MetaValue::Str(s) => Ok(s),
        _ => Err(GgufError::WrongKeyType(key)),
    };
    if string(TRANSFORM)? != "normalized-sylvester-walsh-hadamard" {
        return Err(invalid("prism.hadamard.transform: unknown"));
    }
    if string(AXIS)? != "input-last-dimension" {
        return Err(invalid("prism.hadamard.axis: unknown"));
    }
    let sign_mode = match string(SIGN_MODE)? {
        "identity" => SignMode::Identity,
        "explicit" => SignMode::Explicit,
        "explicit-post" => SignMode::ExplicitPost,
        _ => return Err(invalid("prism.hadamard.sign_mode: unknown")),
    };
    let gdn_v_grouped = match get(GDN_V_GROUPED) {
        None => false,
        Some(MetaValue::Bool(b)) => b,
        Some(_) => return Err(GgufError::WrongKeyType(GDN_V_GROUPED)),
    };

    let tables = match sign_mode {
        SignMode::Identity => Vec::new(),
        SignMode::Explicit | SignMode::ExplicitPost => sign_tables(
            array(req(SIGN_WIDTHS)?, SIGN_WIDTHS, VALUE_TYPE_INT32)?,
            array(req(SIGN_VALUES)?, SIGN_VALUES, VALUE_TYPE_INT32)?,
            block_size,
        )?,
    };

    let names = array(req(WEIGHT_NAMES)?, WEIGHT_NAMES, VALUE_TYPE_STRING)?;
    if names.len == 0 {
        return Err(invalid("prism.hadamard.weight_names: empty list"));
    }

    // Sorted tensor table, so the name checks are not quadratic.
    let mut index: Vec<TensorHeader<'_>> = Vec::new();
    index
        .try_reserve_exact(tensors.len())
        .map_err(|_| GgufError::AllocFailed)?;
    index.extend_from_slice(tensors);
    index.sort_unstable_by_key(|t| t.name);

    let mut perm: Option<Option<HeadPerm>> = None;
    let mut weights: Vec<Weight> = Vec::new();
    let strings = names
        .strings()
        .ok_or(GgufError::WrongKeyType(WEIGHT_NAMES))?;
    for name in strings {
        let name = name?;
        if name.is_empty() {
            return Err(invalid("prism.hadamard.weight_names: empty name"));
        }
        let is_ssm_out = allowed_kind(name)
            .ok_or(invalid("prism.hadamard.weight_names: kind not allowed"))?
            == "ssm_out";
        let tensor = index
            .binary_search_by(|t| t.name.cmp(name))
            .map(|i| index[i])
            .map_err(|_| invalid("prism.hadamard.weight_names: missing tensor"))?;
        if tensor.n_dims != 2 {
            return Err(invalid("prism.hadamard: rotated tensor is not a matrix"));
        }
        // GGUF `dims[0]` is the contiguous, i.e. input, dimension.
        let width = usize::try_from(tensor.dims[0])
            .ok()
            .filter(|w| *w != 0 && w.is_multiple_of(block_size))
            .ok_or(invalid(
                "prism.hadamard: input width not divisible by the block",
            ))?;
        if sign_mode != SignMode::Identity && !tables.iter().any(|(w, _)| *w == width) {
            return Err(invalid("prism.hadamard: no sign table for an input width"));
        }
        let weight_perm = if gdn_v_grouped && is_ssm_out {
            let p = match perm {
                Some(p) => p,
                None => {
                    let p = head_perm(&get)?;
                    perm = Some(p);
                    p
                }
            };
            let inner = meta_u64(req(SSM_INNER)?, SSM_INNER)?;
            if inner != width as u64 {
                return Err(invalid("prism.hadamard: bad grouped-head geometry"));
            }
            p
        } else {
            None
        };
        let mut owned = String::new();
        owned
            .try_reserve_exact(name.len())
            .map_err(|_| GgufError::AllocFailed)?;
        owned.push_str(name);
        weights.try_reserve(1).map_err(|_| GgufError::AllocFailed)?;
        weights.push(Weight {
            name: owned,
            width,
            perm: weight_perm,
        });
    }
    weights.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    if weights.windows(2).any(|w| w[0].name == w[1].name) {
        return Err(invalid("prism.hadamard.weight_names: duplicate name"));
    }

    Ok(Some(Hadamard {
        block_size,
        sign_mode,
        tables,
        gdn_v_grouped,
        weights,
    }))
}

const SSM_INNER: &str = "qwen35.ssm.inner_size";
const SSM_GROUPS: &str = "qwen35.ssm.group_count";
const SSM_V_HEADS: &str = "qwen35.ssm.time_step_rank";

fn invalid(what: &'static str) -> GgufError {
    GgufError::InvalidConfig(what)
}

fn is_rotated(metadata: &[(&str, MetaValue<'_>)]) -> bool {
    metadata.iter().any(|(k, _)| k.starts_with(PREFIX))
}

fn check_keys(metadata: &[(&str, MetaValue<'_>)]) -> Result<(), GgufError> {
    for (key, _) in metadata.iter().filter(|(k, _)| k.starts_with(PREFIX)) {
        match *key {
            VERSION | BLOCK_SIZE | TRANSFORM | AXIS | SIGN_MODE | SIGN_WIDTHS | SIGN_VALUES
            | WEIGHT_NAMES | GDN_V_GROUPED => {}
            "prism.hadamard.tied_output" => {
                return Err(invalid("prism.hadamard.tied_output: not supported"))
            }
            "prism.hadamard.inverse_weight_names" => {
                return Err(invalid(
                    "prism.hadamard.inverse_weight_names: not supported",
                ))
            }
            _ => return Err(invalid("prism.hadamard: unknown key")),
        }
    }
    Ok(())
}

fn array<'a>(
    value: MetaValue<'a>,
    key: &'static str,
    elem_type: u32,
) -> Result<MetaArray<'a>, GgufError> {
    match value {
        MetaValue::Array(a) if a.elem_type == elem_type => Ok(a),
        _ => Err(GgufError::WrongKeyType(key)),
    }
}

fn sign_tables(
    widths: MetaArray<'_>,
    values: MetaArray<'_>,
    block_size: usize,
) -> Result<Vec<(usize, Vec<i8>)>, GgufError> {
    if widths.len == 0 {
        return Err(invalid("prism.hadamard.sign_widths: empty"));
    }
    let mut tables: Vec<(usize, Vec<i8>)> = Vec::new();
    let mut offset = 0usize;
    for i in 0..widths.len {
        let width = widths
            .int_at(i)
            .and_then(|w| usize::try_from(w).ok())
            .filter(|w| *w != 0 && w.is_multiple_of(block_size))
            .ok_or(invalid("prism.hadamard.sign_widths: invalid width"))?;
        if tables.iter().any(|(w, _)| *w == width) {
            return Err(invalid("prism.hadamard.sign_widths: duplicate width"));
        }
        let end = offset
            .checked_add(width)
            .filter(|end| *end <= values.len)
            .ok_or(invalid("prism.hadamard.sign_values: length mismatch"))?;
        let mut table = Vec::new();
        table
            .try_reserve_exact(width)
            .map_err(|_| GgufError::AllocFailed)?;
        for j in offset..end {
            table.push(match values.int_at(j) {
                Some(1) => 1i8,
                Some(-1) => -1i8,
                _ => return Err(invalid("prism.hadamard.sign_values: not +1 or -1")),
            });
        }
        offset = end;
        tables.try_reserve(1).map_err(|_| GgufError::AllocFailed)?;
        tables.push((width, table));
    }
    if offset != values.len {
        return Err(invalid("prism.hadamard.sign_values: length mismatch"));
    }
    Ok(tables)
}

/// The kind of an allowed tensor name (`output` for `output.weight`).
fn allowed_kind(name: &str) -> Option<&str> {
    if name == "output.weight" {
        return Some("output");
    }
    let rest = name.strip_prefix("blk.")?.strip_suffix(".weight")?;
    let (layer, kind) = rest.split_once('.')?;
    if layer.is_empty() || !layer.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    KINDS.contains(&kind).then_some(kind)
}

/// Head permutation from the `qwen35.ssm.*` geometry (`None` if `rep == 1`).
fn head_perm<'a>(
    get: &impl Fn(&str) -> Option<MetaValue<'a>>,
) -> Result<Option<HeadPerm>, GgufError> {
    let read = |key: &'static str| -> Result<usize, GgufError> {
        let v = meta_u64(get(key).ok_or(GgufError::MissingKey(key))?, key)?;
        usize::try_from(v)
            .ok()
            .filter(|v| *v != 0)
            .ok_or(invalid("prism.hadamard: bad grouped-head geometry"))
    };
    let inner = read(SSM_INNER)?;
    let groups = read(SSM_GROUPS)?;
    let v_heads = read(SSM_V_HEADS)?;
    if !inner.is_multiple_of(v_heads) || !v_heads.is_multiple_of(groups) {
        return Err(invalid("prism.hadamard: bad grouped-head geometry"));
    }
    let rep = v_heads / groups;
    Ok((rep > 1).then_some(HeadPerm {
        hd: inner / v_heads,
        nk: groups,
        rep,
    }))
}
