//! Graph nodes and operation payloads.

use crate::graph::BuildError;
use crate::tensor::TensorId;

/// Node index in topological order within a graph.
pub type NodeIndex = u32;

/// Maximum operands (inputs or outputs) declared directly on one node.
pub const MAX_NODE_OPERANDS: usize = 4;
/// Maximum weight matrices sharing one matmul node (fused decode groups:
/// Q/K/V or gate/up).
pub const MAX_MATMUL_WEIGHTS: usize = 4;

/// Execution mode of a matmul node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatMulMode {
    /// Single-token fused matvec path (`matvec_fused` semantics: one
    /// `run_chunked` dispatch over one or more matrices sharing `x`).
    MatVecFused,
    /// Batched matmul path (`matmul_pooled` semantics for one matrix).
    MatMulPooled,
}

/// Payload of a matrix-projection node. The operands are fixed by convention:
/// `inputs[0]` is `x` (F32), `inputs[1]` is the optional quantized activation
/// tensor (`Q8_0` or `Q8_K` rows for the weight types in the bound matrices),
/// `outputs[0]` is `out` (F32). Weights are resolved through the executor's
/// weight bindings (`weights[i]` indexes that slice); rows/cols describe the
/// full bound matrices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatMulOp {
    pub weights: [u16; MAX_MATMUL_WEIGHTS],
    pub rows: [u32; MAX_MATMUL_WEIGHTS],
    pub weight_count: u8,
    pub cols: u32,
    pub mode: MatMulMode,
}

impl MatMulOp {
    /// One-matrix matmul node payload.
    pub fn single(weight: u16, rows: u32, cols: u32, mode: MatMulMode) -> Self {
        Self {
            weights: [weight, 0, 0, 0],
            rows: [rows, 0, 0, 0],
            weight_count: 1,
            cols,
            mode,
        }
    }

    /// Fused group of up to four matrices sharing the same input and columns.
    /// Returns `None` for an empty/mismatched/oversized group or zero cols.
    pub fn group(weights: &[u16], rows: &[u32], cols: u32, mode: MatMulMode) -> Option<Self> {
        if weights.is_empty()
            || weights.len() > MAX_MATMUL_WEIGHTS
            || weights.len() != rows.len()
            || cols == 0
        {
            return None;
        }
        let mut w = [0u16; MAX_MATMUL_WEIGHTS];
        let mut r = [0u32; MAX_MATMUL_WEIGHTS];
        let mut i = 0;
        while i < weights.len() {
            w[i] = weights[i];
            r[i] = rows[i];
            i += 1;
        }
        Some(Self {
            weights: w,
            rows: r,
            weight_count: weights.len() as u8,
            cols,
            mode,
        })
    }
}

/// KV cache storage dtype for KV-store / attention nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KvDType {
    F32,
    F16,
    Q8_0,
}

/// Embedding lookup/dequantisation of one weight row per token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmbeddingOp {
    pub cols: u32,
}

/// RMS norm over `tokens` rows of `cols` values with norm-weight binding slot
/// `weight` (index into the executor's norm bindings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RmsNormOp {
    pub cols: u32,
    pub eps_bits: u32,
    pub weight: u16,
}

/// Row-wise activation quantisation to Q8_0. The node is skipped (and not
/// counted) when none of the referenced weight slots is Q8_0-activated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuantizeRowQ8_0Op {
    pub cols: u32,
    pub required_by: [u16; MAX_MATMUL_WEIGHTS],
    pub required_by_count: u8,
}

/// Row-wise activation quantisation to Q8_K. The node is skipped (and not
/// counted) when none of the referenced weight slots is Q8_K-activated.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuantizeRowQ8_KOp {
    pub cols: u32,
    pub required_by: [u16; MAX_MATMUL_WEIGHTS],
    pub required_by_count: u8,
}

/// RoPE over q/k heads of each token (in place on q and k).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RopeOp {
    pub head_dim: u16,
    pub heads: u16,
    pub kv_heads: u16,
    pub theta_scale_bits: u32,
}

/// Store rotated K/V rows for one layer into the KV cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KvStoreOp {
    pub kv_dtype: KvDType,
    pub kv_heads: u16,
    pub head_dim: u16,
}

/// Causal attention for one layer over `tokens × heads` pairs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttentionHeadOp {
    pub kv_dtype: KvDType,
    pub heads: u16,
    pub kv_heads: u16,
    pub head_dim: u16,
    pub scale_bits: u32,
}

/// Residual `y += alpha * x` over `tokens * cols` values (in place on y).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AxpyOp {
    pub alpha_bits: u32,
    pub cols: u32,
}

/// SwiGLU `gate = silu(gate) * up`; one input means a fused decode gate whose
/// `[gate | up]` halves are concatenated in `gate`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiluMulOp {
    pub cols: u32,
}

/// Element-wise scalar multiply `x *= alpha` over `cols` values per token
/// (in place, one input/output pair). Used for Granite embedding/logit scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScaleOp {
    pub cols: u32,
    pub alpha_bits: u32,
}

/// Mixture-of-Experts FFN over a normed hidden state for every token in the
/// batch: router projection (`n_expert x cols`), gating/top-k selection, then
/// each selected expert's SwiGLU FFN weighted and summed. One input/output
/// pair (in-place on the normed hidden buffer); executor bindings supply the
/// resident router, expert stacks and `MoeConfig` (gating, normalisation,
/// weight scale, optional shared expert).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoeFfnOp {
    pub cols: u32,
    pub n_ff: u32,
    pub n_expert: u16,
    pub n_expert_used: u16,
}

/// Qwen3.5 causal depthwise conv + SiLU over one layer's SSM projection rows.
/// `inputs = [proj, conv_state]`, `outputs = [proj, conv_state]` (both
/// updated in place: the first `channels` columns of each token row and the
/// per-channel history). `weight` indexes the executor's F32 vector bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConvSiluOp {
    pub channels: u32,
    pub kernel: u8,
    pub weight: u16,
}

/// Qwen3.5 per-group L2 normalisation over the q and k regions of one
/// recurrent layer projection (`inputs = [proj]`, `outputs = [proj]` in
/// place).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct L2NormOp {
    pub groups: u16,
    pub state_size: u16,
    pub eps_bits: u32,
}

/// Qwen3.5 Gated DeltaNet recurrence node: runs `v_heads` head groups over
/// all tokens of the layer on the worker pool (or serially when pooling is
/// not worthwhile). `inputs = [proj, ba, rec_state, staging]`, `outputs =
/// [rec_state, staging, mix]`: `rec_state` and `staging` are written in
/// place, `mix` receives the per-token per-head raw outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeltaNetStepOp {
    pub groups: u16,
    pub v_heads: u16,
    pub state_size: u16,
    pub inner: u32,
    pub dt_bias: u16,
    pub ssm_a: u16,
}

/// Per-head RMSNorm over token rows with head stride. `inputs = [x]`,
/// `outputs = [out]`; for in-place use the same tensor id on both sides with
/// `WRITES_IN_PLACE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeadRmsNormOp {
    pub head_size: u16,
    pub heads: u16,
    pub row_stride: u32,
    pub head_stride: u32,
    pub eps_bits: u32,
    pub weight: u16,
}

/// Qwen3.5 gated SSM norm post-multiply: `norm *= silu(z)` over each token
/// and head. `inputs = [norm, z_src]`, `outputs = [norm]` (in place).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GatedSiluOp {
    pub head_size: u16,
    pub heads: u16,
    pub z_offset: u32,
    pub z_row_stride: u32,
}

/// Partial NeoX RoPE over q (interleaved `[q | gate]` heads of the first
/// tensor) and k heads (second tensor), in place on both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartialRopeOp {
    pub head_dim: u16,
    pub rotary_dim: u16,
    pub heads: u16,
    pub kv_heads: u16,
    pub theta_scale_bits: u32,
}

/// Qwen3.5 attention sigmoid gate multiply per token and head:
/// `input *= sigmoid(gate)` where `input` and `gate` come from the packed
/// per-head projections. `inputs = [out, proj]`, `outputs = [out]` (in place).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SigmoidMulOp {
    pub head_size: u16,
    pub heads: u16,
}

/// Node operation payloads. Real op payloads are added one per migration
/// step; `Null` remains for the kernel-free executor and IR tests.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeOp {
    /// No kernel; used by the null executor and IR tests.
    Null,
    /// Matrix projection(s) through the CPU node executor.
    MatMul(MatMulOp),
    /// Embedding dequantisation of one weight row per token.
    Embedding(EmbeddingOp),
    /// RMS norm over token rows.
    RmsNorm(RmsNormOp),
    /// Activation quantisation to Q8_0 rows.
    QuantizeRowQ8_0(QuantizeRowQ8_0Op),
    /// Activation quantisation to Q8_K super-block rows.
    QuantizeRowQ8_K(QuantizeRowQ8_KOp),
    /// Rotary positional embedding (in place on q/k).
    Rope(RopeOp),
    /// KV-cache row store/convert.
    KvStore(KvStoreOp),
    /// Per-layer causal attention (F32/F16/Q8_0 KV).
    AttentionHead(AttentionHeadOp),
    /// Residual add (in place on y).
    Axpy(AxpyOp),
    /// SwiGLU gate multiply (in place on gate).
    SiluMul(SiluMulOp),
    /// Scalar multiply over token rows (in place on x).
    Scale(ScaleOp),
    /// Routed (and optional shared) MoE SwiGLU FFN over token rows.
    MoeFfn(MoeFfnOp),
    /// Qwen3.5 causal depthwise conv + SiLU (in place on proj/history).
    ConvSilu(ConvSiluOp),
    /// Qwen3.5 per-group L2 normalisation (in place on proj).
    L2Norm(L2NormOp),
    /// Qwen3.5 Gated DeltaNet recurrence over head groups.
    DeltaNetStep(DeltaNetStepOp),
    /// Per-head RMSNorm with row/head strides.
    HeadRmsNorm(HeadRmsNormOp),
    /// Qwen3.5 gated SSM norm post-multiply (in place).
    GatedSilu(GatedSiluOp),
    /// Partial NeoX RoPE on q/k heads (in place).
    PartialRope(PartialRopeOp),
    /// Qwen3.5 attention sigmoid gate multiply (in place).
    SigmoidMul(SigmoidMulOp),
}

/// Node flags used by build-time validation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NodeFlags(u16);

impl NodeFlags {
    /// No special behaviour (all inputs/outputs must be disjoint).
    pub const NONE: Self = Self(0);
    /// The node may write an input tensor in place (declared aliasing).
    pub const WRITES_IN_PLACE: Self = Self(1 << 0);

    /// True when every flag in `other` is set.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// True if the node is allowed to declare input/output aliasing.
    pub const fn writes_in_place(self) -> bool {
        self.contains(Self::WRITES_IN_PLACE)
    }

    /// Union of two flag sets.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// One operation node. `inputs`/`outputs` list operand tensor ids; unused
/// slots are `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Node {
    pub op: NodeOp,
    pub inputs: [Option<TensorId>; MAX_NODE_OPERANDS],
    pub outputs: [Option<TensorId>; MAX_NODE_OPERANDS],
    pub layer: u16,
    pub flags: NodeFlags,
}

impl Node {
    /// Builds a `NodeOp::Null` node with disjoint operands and no flags.
    pub fn null(inputs: &[TensorId], outputs: &[TensorId], layer: u16) -> Result<Self, BuildError> {
        Self::null_with_flags(inputs, outputs, layer, NodeFlags::NONE)
    }

    /// Builds a `NodeOp::Null` node with explicit flags.
    pub fn null_with_flags(
        inputs: &[TensorId],
        outputs: &[TensorId],
        layer: u16,
        flags: NodeFlags,
    ) -> Result<Self, BuildError> {
        Self::new(NodeOp::Null, inputs, outputs, layer, flags)
    }

    /// Builds a node with an arbitrary operation payload.
    pub fn new(
        op: NodeOp,
        inputs: &[TensorId],
        outputs: &[TensorId],
        layer: u16,
        flags: NodeFlags,
    ) -> Result<Self, BuildError> {
        if inputs.len() > MAX_NODE_OPERANDS || outputs.len() > MAX_NODE_OPERANDS {
            return Err(BuildError::TooManyOperands {
                inputs: inputs.len(),
                outputs: outputs.len(),
                max: MAX_NODE_OPERANDS,
            });
        }
        let mut ins = [None; MAX_NODE_OPERANDS];
        let mut outs = [None; MAX_NODE_OPERANDS];
        let mut i = 0;
        while i < inputs.len() {
            ins[i] = Some(inputs[i]);
            i += 1;
        }
        let mut i = 0;
        while i < outputs.len() {
            outs[i] = Some(outputs[i]);
            i += 1;
        }
        Ok(Self {
            op,
            inputs: ins,
            outputs: outs,
            layer,
            flags,
        })
    }

    /// Builds a matmul node with operands `(x, q8, out)` using the fixed
    /// convention documented on [`MatMulOp`].
    pub fn matmul(op: MatMulOp, x: TensorId, q8: TensorId, out: TensorId, layer: u16) -> Self {
        let mut ins = [None; MAX_NODE_OPERANDS];
        ins[0] = Some(x);
        ins[1] = Some(q8);
        let mut outs = [None; MAX_NODE_OPERANDS];
        outs[0] = Some(out);
        Self {
            op: NodeOp::MatMul(op),
            inputs: ins,
            outputs: outs,
            layer,
            flags: NodeFlags::NONE,
        }
    }
}
