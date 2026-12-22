//! CPU node executor for `MatMul` nodes over the existing
//! [`backend_api::CpuExecutor`] and `compute::Backend` kernels.
//!
//! The pool-splitting and fused-matvec logic mirrors the pre-graph Llama
//! paths so results and logical op counts stay bit-identical:
//! `MatVecFused` reproduces `matvec_fused` (including its fallback to
//! per-matrix `matmul_pooled` when no common fused chunk exists), and
//! `MatMulPooled` reproduces `matmul_pooled` for one matrix.

use backend_api::{CpuExecutor, OpKind};
use compute::{Backend, WeightMatrix};
use core::sync::atomic::{AtomicU32, Ordering};
use platform_api::WorkerPool;

use crate::exec::{ExecError, NodeExecutor};
use crate::graph::Graph;
use crate::node::{MatMulMode, Node, NodeIndex, NodeOp, MAX_MATMUL_WEIGHTS};

/// Tasks per pool worker in the pooled matmul path (dynamic load balancing).
const TASKS_PER_WORKER: usize = 4;
/// Lower bound on rows per task, so task-claim overhead stays negligible.
const MIN_ROWS_PER_TASK: usize = 16;
/// Row-range alignment for pooled matmul tasks: interleaved `Q4_0x4`
/// kernels work on aligned groups of four rows.
const ROW_GROUP: usize = 4;

/// Per-execution bindings for a graph of `MatMul` plan nodes. All buffers are
/// borrowed host memory (zero-copy); `staging` provides the pool staging slots
/// for `MatMulPooled` and fused fallback paths.
pub struct CpuMatMulCall<'a, 'w> {
    /// Weight matrices indexed by `MatMulOp::weights` slots.
    pub weights: &'a [WeightMatrix<'w>],
    /// F32 activation rows (`tokens × cols`).
    pub x: &'a [f32],
    /// Optional Q8_0 activation rows for legacy quantized weights.
    pub xq: Option<&'a [u8]>,
    /// Optional Q8_K activation rows for K-quant weights.
    pub xq_k: Option<&'a [u8]>,
    /// Output buffer (`tokens × sum(rows)` for fused, `tokens × rows` for
    /// pooled).
    pub out: &'a mut [f32],
    /// Pool staging slots (`Scratch.staging`), used for pooled/fallback paths.
    pub staging: &'a [AtomicU32],
    /// Token batch count (`1` for `MatVecFused`).
    pub tokens: usize,
}

impl core::fmt::Debug for CpuMatMulCall<'_, '_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("CpuMatMulCall")
            .field("weights", &self.weights.len())
            .field("x_len", &self.x.len())
            .field("q8", &self.xq.map(|q| q.len()))
            .field("q8_k", &self.xq_k.map(|q| q.len()))
            .field("out_len", &self.out.len())
            .field("tokens", &self.tokens)
            .finish()
    }
}

/// CPU node executor for graphs of `MatMul` nodes, recording logical
/// `MatMul` counters through the borrowed [`CpuExecutor`] on the dispatch
/// thread exactly once per matrix (never in pool workers).
pub struct CpuMatMulExecutor<'a, 'c, 'w, B: Backend + ?Sized> {
    exec: &'a CpuExecutor<'c, B>,
    pool: &'a dyn WorkerPool,
    call: CpuMatMulCall<'a, 'w>,
}

impl<'a, 'c, 'w, B: Backend + ?Sized> core::fmt::Debug for CpuMatMulExecutor<'a, 'c, 'w, B> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("CpuMatMulExecutor")
            .field("backend", &self.exec.kernel().name())
            .field("call", &self.call)
            .finish()
    }
}

impl<'a, 'c, 'w, B: Backend + ?Sized> CpuMatMulExecutor<'a, 'c, 'w, B> {
    /// Wraps the executor, worker pool and per-execution bindings.
    pub fn new(
        exec: &'a CpuExecutor<'c, B>,
        pool: &'a dyn WorkerPool,
        call: CpuMatMulCall<'a, 'w>,
    ) -> Self {
        Self { exec, pool, call }
    }
}

impl<B: Backend + ?Sized> NodeExecutor for CpuMatMulExecutor<'_, '_, '_, B> {
    fn execute(
        &mut self,
        _graph: &Graph,
        _node_index: NodeIndex,
        node: &Node,
    ) -> Result<(), ExecError> {
        let NodeOp::MatMul(op) = node.op else {
            return Err(ExecError::UnsupportedNode);
        };
        let count = usize::from(op.weight_count);
        if count == 0 || count > MAX_MATMUL_WEIGHTS || op.cols == 0 || self.call.weights.is_empty()
        {
            return Err(ExecError::InvalidBinding);
        }
        let weights = self.call.weights;
        let x = self.call.x;
        let xq = self.call.xq;
        let xq_k = self.call.xq_k;
        let staging = self.call.staging;
        let tokens = self.call.tokens;
        let out = &mut *self.call.out;

        let mut mats = [&weights[0]; MAX_MATMUL_WEIGHTS];
        for (i, slot_ref) in mats.iter_mut().enumerate().take(count) {
            let slot = usize::from(op.weights[i]);
            let Some(w) = weights.get(slot) else {
                return Err(ExecError::InvalidBinding);
            };
            if w.rows() != op.rows[i] as usize || w.cols() != op.cols as usize {
                return Err(ExecError::InvalidBinding);
            }
            *slot_ref = w;
        }

        match op.mode {
            MatMulMode::MatVecFused => {
                if tokens != 1 {
                    return Err(ExecError::InvalidBinding);
                }
                matvec_fused_node(
                    self.exec,
                    self.pool,
                    &mats[..count],
                    x,
                    xq,
                    xq_k,
                    out,
                    staging,
                )
            }
            MatMulMode::MatMulPooled => {
                if count != 1 {
                    return Err(ExecError::InvalidBinding);
                }
                let w = mats[0];
                let rows = w.rows();
                if out.len() != tokens.saturating_mul(rows) {
                    return Err(ExecError::InvalidBinding);
                }
                matmul_pooled_node(
                    self.exec, self.pool, w, x, xq, xq_k, tokens, rows, out, staging,
                );
                Ok(())
            }
        }
    }
}

/// Rows per task for a fused single-token matvec over matrices with `rows`
/// rows each: a divisor of every matrix's row count (so no task straddles two
/// matrices) near `total / (workers * TASKS_PER_WORKER)`.
fn fused_chunk(rows: &[usize], workers: usize) -> Option<usize> {
    fn gcd(a: usize, b: usize) -> usize {
        if b == 0 {
            a
        } else {
            gcd(b, a % b)
        }
    }
    let g = rows.iter().fold(0, |acc, &r| gcd(acc, r));
    let total: usize = rows.iter().sum();
    let target = (total / (workers * TASKS_PER_WORKER)).max(MIN_ROWS_PER_TASK);
    // Prefer chunks that are whole ROW_GROUPs (Q4_0x4 4-row kernels).
    (8..=target.min(g))
        .rev()
        .find(|c| g % c == 0 && c % ROW_GROUP == 0)
        .or_else(|| (8..=target.min(g)).rev().find(|c| g % c == 0))
}

/// Single-token matvec of one or more matrices sharing `x`, reproducing the
/// pre-graph `matvec_fused` pool dispatch and its per-matrix fallback.
#[allow(clippy::too_many_arguments)]
fn matvec_fused_node<B: Backend + ?Sized>(
    exec: &CpuExecutor<'_, B>,
    pool: &dyn WorkerPool,
    mats: &[&WeightMatrix<'_>],
    x: &[f32],
    xq: Option<&[u8]>,
    xq_k: Option<&[u8]>,
    out: &mut [f32],
    staging: &[AtomicU32],
) -> Result<(), ExecError> {
    let n = mats.len();
    if n == 0 || n > MAX_MATMUL_WEIGHTS {
        return Err(ExecError::InvalidBinding);
    }
    let mut rows = [0usize; MAX_MATMUL_WEIGHTS];
    for (r, w) in rows.iter_mut().zip(mats) {
        *r = w.rows();
    }
    let total: usize = rows[..n].iter().sum();
    if out.len() != total {
        return Err(ExecError::InvalidBinding);
    }
    debug_assert_eq!(out.len(), total);
    let workers = pool.workers().max(1);
    if workers <= 1 {
        let mut off = 0;
        for w in mats {
            let r = w.rows();
            exec.matmul(w, x, xq, xq_k, 1, 0..r, &mut out[off..off + r]);
            off += r;
        }
        return Ok(());
    }
    let Some(chunk) = fused_chunk(&rows[..n], workers) else {
        // No common fused chunk: fall back to one pooled matmul per matrix
        // writing its slice of the concatenated output (same values as the
        // pre-graph callers' per-matrix fallback into separate buffers).
        let mut off = 0;
        for w in mats {
            let r = w.rows();
            matmul_pooled_node(
                exec,
                pool,
                w,
                x,
                xq,
                xq_k,
                1,
                r,
                &mut out[off..off + r],
                staging,
            );
            off += r;
        }
        return Ok(());
    };
    // One logical matmul per matrix, recorded on the dispatch thread.
    for _ in 0..n {
        exec.record(OpKind::MatMul);
    }
    let kernel = exec.kernel();
    pool.run_chunked(&mut out[..total], chunk, &|i, slot| {
        let mut row0 = i * chunk;
        for w in mats {
            if row0 < w.rows() {
                kernel.matmul(w, x, xq, xq_k, 1, row0..row0 + chunk, slot);
                return;
            }
            row0 -= w.rows();
        }
    });
    Ok(())
}

/// Batched matmul of one matrix, reproducing the pre-graph `matmul_pooled`
/// inline/pooled split and staging path bit-for-bit.
#[allow(clippy::too_many_arguments)]
fn matmul_pooled_node<B: Backend + ?Sized>(
    exec: &CpuExecutor<'_, B>,
    pool: &dyn WorkerPool,
    w: &WeightMatrix<'_>,
    x: &[f32],
    xq: Option<&[u8]>,
    xq_k: Option<&[u8]>,
    tokens: usize,
    rows: usize,
    out: &mut [f32],
    staging: &[AtomicU32],
) {
    if tokens == 0 || rows == 0 {
        return;
    }
    debug_assert_eq!(out.len(), tokens * rows);
    let workers = pool.workers().max(1);
    let threshold = pool.inline_work_threshold();
    let work = (tokens as u64)
        .saturating_mul(rows as u64)
        .saturating_mul(w.cols() as u64);
    if workers.min(rows) <= 1 || (threshold > 0 && work < threshold) {
        exec.matmul(w, x, xq, xq_k, tokens, 0..rows, out);
        return;
    }
    debug_assert!(tokens * rows <= staging.len());
    // Oversubscribe: pools claim tasks dynamically, so several tasks per
    // worker let fast cores take more rows than slow ones. With one task per
    // worker, a worker on a little core owned an equal share and gated every
    // matvec. Rows are independent, so results are identical for any split.
    //
    // Task and sub-block boundaries fall on whole groups of ROW_GROUP rows,
    // so interleaved Q4_0x4 weights always take the 4-row kernels; the tail
    // rows of a matrix whose row count is not a multiple of ROW_GROUP go to
    // the last task.
    let groups = (rows / ROW_GROUP).max(1);
    let tasks = (workers * TASKS_PER_WORKER)
        .min(rows.div_ceil(MIN_ROWS_PER_TASK))
        .max(workers.min(rows))
        .min(groups);
    let base = groups / tasks;
    let rem = groups % tasks;
    // Keep the worker-local staging buffer at <= 64 f32 on the stack: whole
    // groups when the tile allows (tokens <= 16), else single rows.
    let fit = (64 / tokens).max(1);
    let local_rows = if fit >= ROW_GROUP {
        fit / ROW_GROUP * ROW_GROUP
    } else {
        fit
    };
    // One logical matmul over all rows: count once on the dispatch thread.
    exec.record(OpKind::MatMul);
    let kernel = exec.kernel();
    pool.run(tasks, &|ti| {
        let start = (ti * base + ti.min(rem)) * ROW_GROUP;
        let end = if ti + 1 == tasks {
            rows
        } else {
            (ti * base + ti.min(rem) + base + usize::from(ti < rem)) * ROW_GROUP
        };
        let mut r = start;
        let mut buf = [0.0f32; 64];
        while r < end {
            let n = core::cmp::min(local_rows, end - r);
            let n_elems = tokens * n;
            kernel.matmul(w, x, xq, xq_k, tokens, r..r + n, &mut buf[..n_elems]);
            for t in 0..tokens {
                for i in 0..n {
                    staging[t * rows + r + i].store(buf[t * n + i].to_bits(), Ordering::Relaxed);
                }
            }
            r += n;
        }
    });
    for (i, o) in out.iter_mut().enumerate() {
        *o = f32::from_bits(staging[i].load(Ordering::Relaxed));
    }
}
